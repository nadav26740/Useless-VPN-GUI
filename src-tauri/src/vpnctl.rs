//! Runs the `vpnctl` CLI and reads its output (SRD `03` §3). The GUI talks to the client only
//! through this file, `systemctl` and `pkexec`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::process::Command;

/// Where the core installs vpnctl.
const VPNCTL: &str = "/usr/local/bin/vpnctl";
/// Debug builds may point at another vpnctl with this variable, for testing.
const VPNCTL_ENV: &str = "VPNCTL";
/// Timeout of every call except turning UDP on.
const TIMEOUT: Duration = Duration::from_secs(5);
/// `set tunnel.udp_enabled` replies only after the UDP switch, which can take this long.
const UDP_SWITCH_TIMEOUT: Duration = Duration::from_secs(30);

const EXIT_REFUSED: i32 = 1;
const EXIT_UNREACHABLE: i32 = 2;
const STDERR_PREFIX: &str = "vpnctl: ";

/// Why a vpnctl call failed. Sent to the window as `{ kind, message }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum VpnctlError {
    /// The client or vpnctl refused, with its reason (exit code 1).
    Refused(String),
    /// No client listens on the control socket.
    NotRunning,
    /// The user may not open the socket (not in group `vpnusers`).
    NoAccess,
    /// vpnctl is missing, timed out or printed something unreadable.
    Broken(String),
}

/// One answer of `vpnctl status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    pub state: String,
    /// `None` for `transport=none`.
    pub transport: Option<String>,
    pub tun_ip: Option<String>,
    pub tun_ip6: Option<String>,
    pub server: String,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub dropped: u64,
    pub reconnects: u64,
    /// IP bytes received and sent since the client started (core CC5).
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

/// Gives the vpnctl binary to run.
///
/// # Returns
/// `/usr/local/bin/vpnctl`, or `$VPNCTL` in debug builds when it is set.
pub fn program() -> PathBuf {
    let override_path = cfg!(debug_assertions)
        .then(|| std::env::var_os(VPNCTL_ENV))
        .flatten();
    override_path.map_or_else(|| PathBuf::from(VPNCTL), PathBuf::from)
}

/// Runs `vpnctl` with arguments and returns its stdout.
///
/// # Arguments
/// * `args` - The arguments, passed as an argument vector, never through a shell ([NFR-007]).
///
/// # Returns
/// The stdout of a run that exited with 0.
///
/// # Errors
/// A [`VpnctlError`] from the exit code and stderr, or [`VpnctlError::Broken`] when vpnctl
/// can't start or takes longer than its timeout (5 s, 30 s for turning UDP on).
pub async fn run(args: &[&str]) -> Result<String, VpnctlError> {
    let timeout = if args.starts_with(&["set", "tunnel.udp_enabled"]) {
        UDP_SWITCH_TIMEOUT
    } else {
        TIMEOUT
    };
    let child = Command::new(program())
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(timeout, child)
        .await
        .map_err(|_| VpnctlError::Broken("vpnctl timed out".to_owned()))?
        .map_err(|error| VpnctlError::Broken(format!("can't run vpnctl: {error}")))?;
    classify(
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        &String::from_utf8_lossy(&output.stderr),
    )
}

/// Turns a finished run into its stdout or the reason it failed.
///
/// # Arguments
/// * `code` - The exit code, `None` when killed by a signal.
/// * `stdout`, `stderr` - What it printed.
///
/// # Returns
/// The stdout for exit code 0.
///
/// # Errors
/// [`VpnctlError::Refused`] for exit 1; [`VpnctlError::NoAccess`] or
/// [`VpnctlError::NotRunning`] for exit 2 with a socket error; [`VpnctlError::Broken`] otherwise.
fn classify(code: Option<i32>, stdout: String, stderr: &str) -> Result<String, VpnctlError> {
    let message = stderr.lines().next().unwrap_or_default().trim();
    let message = message.strip_prefix(STDERR_PREFIX).unwrap_or(message);
    match code {
        Some(0) => Ok(stdout),
        Some(EXIT_REFUSED) => Err(VpnctlError::Refused(message.to_owned())),
        Some(EXIT_UNREACHABLE) if message.ends_with("Permission denied") => {
            Err(VpnctlError::NoAccess)
        }
        Some(EXIT_UNREACHABLE)
            if message.ends_with("No such file or directory")
                || message.ends_with("Connection refused") =>
        {
            Err(VpnctlError::NotRunning)
        }
        _ => Err(VpnctlError::Broken(format!(
            "exit code {code:?}: {message}"
        ))),
    }
}

/// Reads `vpnctl status` output: one `key=value` per line.
///
/// # Arguments
/// * `stdout` - The output.
///
/// # Returns
/// The status. Unknown extra keys are ignored.
///
/// # Errors
/// [`VpnctlError::Broken`] when a line has no `=`, a key is missing or a counter isn't a number.
pub fn parse_status(stdout: &str) -> Result<Status, VpnctlError> {
    let fields: HashMap<&str, &str> = stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.split_once('=')
                .ok_or_else(|| broken("not key=value", line))
        })
        .collect::<Result<_, _>>()?;
    let text = |key: &str| {
        fields
            .get(key)
            .map(|value| (*value).to_owned())
            .ok_or_else(|| broken("missing key", key))
    };
    let optional = |key: &str| text(key).map(|value| (value != "none").then_some(value));
    let counter = |key: &str| {
        text(key)?
            .parse::<u64>()
            .map_err(|_| broken("not a number", key))
    };
    Ok(Status {
        state: text("state")?,
        transport: optional("transport")?,
        tun_ip: optional("tun_ip")?,
        tun_ip6: optional("tun_ip6")?,
        server: text("server")?,
        rx_packets: counter("rx_packets")?,
        tx_packets: counter("tx_packets")?,
        dropped: counter("dropped")?,
        reconnects: counter("reconnects")?,
        rx_bytes: counter("rx_bytes")?,
        tx_bytes: counter("tx_bytes")?,
    })
}

/// Reads `vpnctl get <key>` output: a single `key=value` line.
///
/// # Arguments
/// * `stdout` - The output.
/// * `key` - The key that was asked for.
///
/// # Returns
/// The value, possibly empty.
///
/// # Errors
/// [`VpnctlError::Broken`] when the line isn't `key=value` for that key.
pub fn parse_get(stdout: &str, key: &str) -> Result<String, VpnctlError> {
    let line = stdout.trim_end();
    match line.split_once('=') {
        Some((found, value)) if found == key => Ok(value.to_owned()),
        _ => Err(broken("unexpected get output", line)),
    }
}

/// Builds a [`VpnctlError::Broken`] for unreadable output.
///
/// # Arguments
/// * `reason` - What was wrong.
/// * `text` - The text in question.
///
/// # Returns
/// The error.
fn broken(reason: &str, text: &str) -> VpnctlError {
    VpnctlError::Broken(format!("{reason}: {text:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING: &str = "state=RUNNING\ntransport=udp\ntun_ip=10.8.0.2/24\ntun_ip6=none\n\
        server=203.0.113.10\nrx_packets=812\ntx_packets=790\ndropped=0\nreconnects=0\n\
        rx_bytes=1200000\ntx_bytes=98000\nsince=2026-12-18T09:30:05Z\n";

    #[test]
    fn exit_codes() {
        assert_eq!(classify(Some(0), "x\n".into(), ""), Ok("x\n".into()));
        assert_eq!(
            classify(Some(1), String::new(), "vpnctl: invalid out of range\n"),
            Err(VpnctlError::Refused("invalid out of range".into()))
        );
        let socket = "vpnctl: can't connect to /run/vpnclient/control.sock: ";
        assert_eq!(
            classify(
                Some(2),
                String::new(),
                &format!("{socket}Permission denied")
            ),
            Err(VpnctlError::NoAccess)
        );
        assert_eq!(
            classify(
                Some(2),
                String::new(),
                &format!("{socket}No such file or directory")
            ),
            Err(VpnctlError::NotRunning)
        );
        assert!(matches!(
            classify(Some(2), String::new(), "usage:"),
            Err(VpnctlError::Broken(_))
        ));
        assert!(matches!(
            classify(None, String::new(), ""),
            Err(VpnctlError::Broken(_))
        ));
    }

    #[test]
    fn status_running() {
        let status = parse_status(RUNNING);
        assert_eq!(
            status,
            Ok(Status {
                state: "RUNNING".into(),
                transport: Some("udp".into()),
                tun_ip: Some("10.8.0.2/24".into()),
                tun_ip6: None,
                server: "203.0.113.10".into(),
                rx_packets: 812,
                tx_packets: 790,
                dropped: 0,
                reconnects: 0,
                rx_bytes: 1_200_000,
                tx_bytes: 98_000,
            })
        );
    }

    #[test]
    fn status_bad_output() {
        assert!(parse_status("garbage").is_err());
        assert!(parse_status("state=RUNNING").is_err());
        assert!(parse_status(&RUNNING.replace("dropped=0", "dropped=-1")).is_err());
        assert!(parse_status(&RUNNING.replace("tx_bytes=98000\n", "")).is_err());
        assert!(parse_status(&format!("{RUNNING}later_key=5\n")).is_ok());
    }

    #[test]
    fn get_output() {
        assert_eq!(
            parse_get("tunnel.kill_switch=true\n", "tunnel.kill_switch"),
            Ok("true".into())
        );
        assert_eq!(
            parse_get("tunnel.dns_servers=\n", "tunnel.dns_servers"),
            Ok(String::new())
        );
        assert!(parse_get("logging.level=info\n", "tunnel.kill_switch").is_err());
    }
}
