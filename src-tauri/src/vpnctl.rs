//! Runs the CLI programs the GUI uses, `vpnctl` and `pkexec`, never through a shell ([NFR-007]),
//! and reads vpnctl's output (SRD `03` §3). The GUI talks to the client only through them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Where the core installs vpnctl.
const VPNCTL: &str = "/usr/local/bin/vpnctl";
/// Debug builds may point at another vpnctl with this variable, for testing.
const VPNCTL_ENV: &str = "VPNCTL";
pub const PKEXEC: &str = "/usr/bin/pkexec";
/// pkexec's exit codes when the user dismissed the password dialog ([REQ-037]).
pub const PKEXEC_CANCELLED: [i32; 2] = [126, 127];
/// The refusal text for a dismissed password dialog; the window looks for it.
pub const CANCELLED: &str = "cancelled";
/// Timeout of every vpnctl call except turning UDP on.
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
/// * `args` - The arguments.
///
/// # Returns
/// The stdout of a run that exited with 0, trimmed.
///
/// # Errors
/// A [`VpnctlError`] from the exit code and stderr, or [`VpnctlError::Broken`] when vpnctl
/// can't start, is killed or takes longer than its timeout (5 s, 30 s for turning UDP on).
pub async fn run(args: &[&str]) -> Result<String, VpnctlError> {
    let timeout = if args.starts_with(&["set", "tunnel.udp_enabled"]) {
        UDP_SWITCH_TIMEOUT
    } else {
        TIMEOUT
    };
    match run_program(&program(), args, None, timeout).await {
        Ok(stdout) => Ok(stdout),
        Err(ProgramError::Exit(code, message)) => Err(classify(code, message)),
        Err(ProgramError::Other(message)) => Err(VpnctlError::Broken(message)),
    }
}

/// Runs `pkexec` with arguments: the admin password dialog, then the program as root.
///
/// # Arguments
/// * `args` - The program to run as root and its arguments.
/// * `input` - Text for the program's stdin, or `None`.
/// * `timeout` - How long to wait, including the password dialog.
///
/// # Returns
/// The program's stdout, trimmed, when it exits with 0.
///
/// # Errors
/// [`VpnctlError::Refused`] with [`CANCELLED`] when the password dialog was dismissed, or with
/// the program's first stderr line.
pub async fn pkexec(
    args: &[&str],
    input: Option<&str>,
    timeout: Duration,
) -> Result<String, VpnctlError> {
    match run_program(Path::new(PKEXEC), args, input, timeout).await {
        Ok(stdout) => Ok(stdout),
        Err(ProgramError::Exit(code, _)) if PKEXEC_CANCELLED.contains(&code) => {
            Err(VpnctlError::Refused(CANCELLED.to_owned()))
        }
        Err(ProgramError::Exit(code, message)) if message.is_empty() => Err(VpnctlError::Refused(
            format!("{} exited with code {code}", args[0]),
        )),
        Err(ProgramError::Exit(_, message) | ProgramError::Other(message)) => {
            Err(VpnctlError::Refused(message))
        }
    }
}

/// How a program failed.
#[derive(Debug)]
enum ProgramError {
    /// It exited with this code and its first stderr line.
    Exit(i32, String),
    /// It couldn't start, was killed or timed out.
    Other(String),
}

/// Runs a program with arguments, never through a shell ([NFR-007]).
///
/// # Arguments
/// * `program` - Absolute path of the program.
/// * `args` - Its arguments.
/// * `input` - Text for its stdin, or `None` for no stdin.
/// * `timeout` - How long to wait.
///
/// # Returns
/// Its stdout, trimmed, when it exits with 0.
///
/// # Errors
/// [`ProgramError::Exit`] with the code and the first stderr line (without a `vpnctl: `
/// prefix), or [`ProgramError::Other`].
async fn run_program(
    program: &Path,
    args: &[&str],
    input: Option<&str>,
    timeout: Duration,
) -> Result<String, ProgramError> {
    let name = program.display();
    let run = async {
        let mut child = Command::new(program)
            .args(args)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let stdin = child.stdin.take();
        let write = async move {
            if let (Some(text), Some(mut stdin)) = (input, stdin) {
                stdin.write_all(text.as_bytes()).await?;
            }
            Ok::<(), std::io::Error>(())
        };
        let (written, output) = tokio::join!(write, child.wait_with_output());
        written.and(output)
    };
    let output = tokio::time::timeout(timeout, run)
        .await
        .map_err(|_| ProgramError::Other(format!("{name} timed out")))?
        .map_err(|error| ProgramError::Other(format!("can't run {name}: {error}")))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr.lines().next().unwrap_or_default().trim();
    let message = message.strip_prefix(STDERR_PREFIX).unwrap_or(message);
    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned()),
        Some(code) => Err(ProgramError::Exit(code, message.to_owned())),
        None => Err(ProgramError::Other(format!("{name} was killed"))),
    }
}

/// Turns a vpnctl exit code other than 0 into the reason it failed.
///
/// # Arguments
/// * `code` - The exit code.
/// * `message` - Its first stderr line, without the `vpnctl: ` prefix.
///
/// # Returns
/// [`VpnctlError::Refused`] for exit 1; [`VpnctlError::NoAccess`] or
/// [`VpnctlError::NotRunning`] for exit 2 with a socket error; [`VpnctlError::Broken`] otherwise.
fn classify(code: i32, message: String) -> VpnctlError {
    match code {
        EXIT_REFUSED => VpnctlError::Refused(message),
        EXIT_UNREACHABLE if message.ends_with("Permission denied") => VpnctlError::NoAccess,
        EXIT_UNREACHABLE
            if message.ends_with("No such file or directory")
                || message.ends_with("Connection refused") =>
        {
            VpnctlError::NotRunning
        }
        _ => VpnctlError::Broken(format!("exit code {code}: {message}")),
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
        assert_eq!(
            classify(1, "invalid out of range".into()),
            VpnctlError::Refused("invalid out of range".into())
        );
        let socket = "can't connect to /run/vpnclient/control.sock: ";
        assert_eq!(
            classify(2, format!("{socket}Permission denied")),
            VpnctlError::NoAccess
        );
        assert_eq!(
            classify(2, format!("{socket}No such file or directory")),
            VpnctlError::NotRunning
        );
        assert!(matches!(
            classify(2, "usage:".into()),
            VpnctlError::Broken(_)
        ));
        assert!(matches!(classify(3, String::new()), VpnctlError::Broken(_)));
    }

    #[tokio::test]
    async fn runs_a_program_with_input() {
        let cat = Path::new("/bin/cat");
        let second = Duration::from_secs(1);
        let echoed = run_program(cat, &[], Some(" hello\n"), second).await;
        assert_eq!(echoed.ok().as_deref(), Some("hello"));
        let failed = run_program(cat, &["/no/such/file"], None, second).await;
        assert!(
            matches!(failed, Err(ProgramError::Exit(1, message)) if message.contains("/no/such/file"))
        );
        let missing = run_program(Path::new("/no/such/program"), &[], None, second).await;
        assert!(matches!(missing, Err(ProgramError::Other(_))));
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
