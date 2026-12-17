//! What a finished `vpnctl` run means, from its exit code and stderr (SRD `03` §3).

/// Exit code of `vpnctl` when the client answered `OK`.
const EXIT_OK: i32 = 0;
/// Exit code of `vpnctl` when the client answered `ERR`.
const EXIT_REFUSED: i32 = 1;
/// Exit code of `vpnctl` when the socket can't be reached or the usage is wrong.
const EXIT_UNREACHABLE: i32 = 2;

/// Prefix `vpnctl` puts in front of every message on stderr.
const STDERR_PREFIX: &str = "vpnctl: ";

/// `strerror` text for `EACCES`: the user may not open the socket.
const NO_ACCESS_TEXT: &str = "Permission denied";
/// `strerror` texts that mean no client is listening on the socket.
const NOT_RUNNING_TEXTS: [&str; 2] = ["No such file or directory", "Connection refused"];

/// Everything a finished `vpnctl` process left behind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawOutput {
    /// The exit code, or `None` when the process was killed by a signal.
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Why a `vpnctl` call did not succeed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VpnctlError {
    /// The client answered `ERR <code> [text]`, for example `invalid` or `no_pending_fingerprint`.
    #[error("the client refused the command: {code} {text}")]
    Refused { code: String, text: String },
    /// No client is listening on the control socket.
    #[error("the client is not running")]
    NotRunning,
    /// The user may not open the control socket (not in group `vpnusers`).
    #[error("no permission to use the client's control socket")]
    NoAccess,
    /// vpnctl is missing, crashed, timed out or printed something the GUI can't read.
    #[error("vpnctl failed: {0}")]
    Broken(String),
}

/// Checks how a `vpnctl` run ended and hands back its stdout when it succeeded.
///
/// # Arguments
/// * `output` - The finished run.
///
/// # Returns
/// The run's stdout when the exit code is 0.
///
/// # Errors
/// * [`VpnctlError::Refused`] for exit code 1, with the code and text from stderr.
/// * [`VpnctlError::NoAccess`] or [`VpnctlError::NotRunning`] for exit code 2, from the socket error.
/// * [`VpnctlError::Broken`] for any other exit code, a signal, or an exit code 1 or 2 whose stderr
///   can't be read.
pub fn successful_stdout(output: &RawOutput) -> Result<&str, VpnctlError> {
    match output.exit_code {
        Some(EXIT_OK) => Ok(&output.stdout),
        Some(EXIT_REFUSED) => Err(refusal_from(&output.stderr)),
        Some(EXIT_UNREACHABLE) => Err(unreachable_from(&output.stderr)),
        Some(other) => Err(VpnctlError::Broken(format!(
            "exit code {other}: {}",
            first_message(&output.stderr)
        ))),
        None => Err(VpnctlError::Broken("killed by a signal".to_owned())),
    }
}

/// Reads the first stderr line without its `vpnctl: ` prefix.
///
/// # Arguments
/// * `stderr` - Everything vpnctl wrote to stderr.
///
/// # Returns
/// The first line, trimmed, without the prefix. Empty when stderr is empty.
///
/// # Errors
/// None: missing prefixes or lines give the text as it is, or an empty string.
fn first_message(stderr: &str) -> &str {
    let first_line = stderr.lines().next().unwrap_or_default().trim();
    first_line.strip_prefix(STDERR_PREFIX).unwrap_or(first_line)
}

/// Turns the stderr of an exit code 1 into a refusal.
///
/// # Arguments
/// * `stderr` - vpnctl's stderr, normally `vpnctl: <code> [text]`.
///
/// # Returns
/// [`VpnctlError::Refused`] with the first word as code and the rest as text, or
/// [`VpnctlError::Broken`] when stderr is empty.
///
/// # Errors
/// None: it always returns an error value, never fails itself.
fn refusal_from(stderr: &str) -> VpnctlError {
    let message = first_message(stderr);
    if message.is_empty() {
        return VpnctlError::Broken("exit code 1 with no message".to_owned());
    }
    let (code, text) = message.split_once(' ').unwrap_or((message, ""));
    VpnctlError::Refused {
        code: code.to_owned(),
        text: text.to_owned(),
    }
}

/// Turns the stderr of an exit code 2 into the reason the socket couldn't be used.
///
/// # Arguments
/// * `stderr` - vpnctl's stderr, normally `vpnctl: can't connect to <path>: <strerror>`.
///
/// # Returns
/// [`VpnctlError::NoAccess`], [`VpnctlError::NotRunning`], or [`VpnctlError::Broken`] with the
/// message for anything else (a usage error included).
///
/// # Errors
/// None: it always returns an error value, never fails itself.
fn unreachable_from(stderr: &str) -> VpnctlError {
    let message = first_message(stderr);
    if message.ends_with(NO_ACCESS_TEXT) {
        return VpnctlError::NoAccess;
    }
    if NOT_RUNNING_TEXTS.iter().any(|text| message.ends_with(text)) {
        return VpnctlError::NotRunning;
    }
    VpnctlError::Broken(format!("exit code 2: {message}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a finished run for a test.
    ///
    /// # Arguments
    /// * `exit_code` - The exit code, or `None` for a signal.
    /// * `stdout`, `stderr` - What the run printed.
    ///
    /// # Returns
    /// The [`RawOutput`] holding those values.
    ///
    /// # Errors
    /// None.
    fn run(exit_code: Option<i32>, stdout: &str, stderr: &str) -> RawOutput {
        RawOutput {
            exit_code,
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
        }
    }

    #[test]
    fn exit_zero_gives_stdout() {
        let output = run(Some(0), "tunnel.kill_switch=true\n", "");
        assert_eq!(successful_stdout(&output), Ok("tunnel.kill_switch=true\n"));
    }

    #[test]
    fn exit_one_gives_code_and_text() {
        let output = run(
            Some(1),
            "",
            "vpnctl: invalid rekey_interval_s out of range\n",
        );
        assert_eq!(
            successful_stdout(&output),
            Err(VpnctlError::Refused {
                code: "invalid".to_owned(),
                text: "rekey_interval_s out of range".to_owned(),
            })
        );
    }

    #[test]
    fn exit_one_with_code_only() {
        let output = run(Some(1), "", "vpnctl: no_pending_fingerprint\n");
        assert_eq!(
            successful_stdout(&output),
            Err(VpnctlError::Refused {
                code: "no_pending_fingerprint".to_owned(),
                text: String::new(),
            })
        );
    }

    #[test]
    fn exit_one_without_message_is_broken() {
        let output = run(Some(1), "", "");
        assert!(matches!(
            successful_stdout(&output),
            Err(VpnctlError::Broken(_))
        ));
    }

    #[test]
    fn exit_two_permission_denied_is_no_access() {
        let output = run(
            Some(2),
            "",
            "vpnctl: can't connect to /run/vpnclient/control.sock: Permission denied\n",
        );
        assert_eq!(successful_stdout(&output), Err(VpnctlError::NoAccess));
    }

    #[test]
    fn exit_two_missing_socket_is_not_running() {
        for strerror in NOT_RUNNING_TEXTS {
            let stderr =
                format!("vpnctl: can't connect to /run/vpnclient/control.sock: {strerror}\n");
            let output = run(Some(2), "", &stderr);
            assert_eq!(
                successful_stdout(&output),
                Err(VpnctlError::NotRunning),
                "{strerror}"
            );
        }
    }

    #[test]
    fn exit_two_usage_is_broken() {
        let output = run(Some(2), "", "usage:\n  vpnctl [-s <socket_path>] status\n");
        assert!(matches!(
            successful_stdout(&output),
            Err(VpnctlError::Broken(_))
        ));
    }

    #[test]
    fn other_exit_code_and_signal_are_broken() {
        assert!(matches!(
            successful_stdout(&run(Some(127), "", "")),
            Err(VpnctlError::Broken(_))
        ));
        assert!(matches!(
            successful_stdout(&run(None, "", "")),
            Err(VpnctlError::Broken(_))
        ));
    }
}
