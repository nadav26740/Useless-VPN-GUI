//! Why the client stopped or can't be used, as a kind the frontend turns into words
//! (SRD `04` §5, [REQ-022]–[REQ-025]). The words themselves live in `src/strings.ts`.

use serde::Serialize;

/// Text in the client's last log line, and the failure it means. Checked in order.
const CLIENT_MESSAGES: [(&str, FailureKind); 6] = [
    ("HOST KEY CHANGED", FailureKind::HostKeyChanged),
    ("AUTH_FAILED", FailureKind::AuthFailed),
    ("REVOKED", FailureKind::Revoked),
    ("fingerprint rejected", FailureKind::FingerprintRejected),
    ("network setup", FailureKind::NetworkSetup),
    ("requires root or CAP_NET_ADMIN", FailureKind::Privileges),
];

/// The kinds of failure the GUI explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// `known_hosts` has another key for the server.
    HostKeyChanged,
    /// The server doesn't accept this client's key.
    AuthFailed,
    /// The admin removed this user.
    Revoked,
    /// The user rejected the server's fingerprint.
    FingerprintRejected,
    /// The client couldn't create tun0 or change routes, DNS or the firewall.
    NetworkSetup,
    /// The client lacks root or `CAP_NET_ADMIN`.
    Privileges,
    /// The client stopped with an error the GUI doesn't recognise; the detail holds its line.
    Other,
    /// The client stopped with an error, and its log line isn't known (yet, or at all).
    ExitCode,
    /// systemd or polkit refused to start the unit.
    StartRefused,
    /// The unit didn't start within the start timeout.
    StartTimeout,
    /// The unit runs, but the control socket didn't appear within the start timeout.
    SocketTimeout,
    /// The user may not open the control socket (not in `vpnusers`).
    NoAccess,
    /// vpnctl is missing, crashed or printed something unreadable.
    VpnctlBroken,
}

/// A failure as the frontend shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub kind: FailureKind,
    /// The text behind it, verbatim: a client log line, a D-Bus error, a vpnctl message.
    pub detail: Option<String>,
    /// The client's exit code, when the failure is a stopped client.
    pub exit_status: Option<i32>,
}

impl Failure {
    /// Builds a failure with no exit code.
    ///
    /// # Arguments
    /// * `kind` - What went wrong.
    /// * `detail` - The text behind it, if any.
    ///
    /// # Returns
    /// The failure.
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn new(kind: FailureKind, detail: Option<String>) -> Self {
        Self {
            kind,
            detail,
            exit_status: None,
        }
    }

    /// Builds the failure for a client that stopped with an error, before its log line is known.
    ///
    /// # Arguments
    /// * `exit_status` - The client's exit code from systemd, if systemd reported one.
    ///
    /// # Returns
    /// A failure of kind [`FailureKind::ExitCode`].
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn stopped(exit_status: Option<i32>) -> Self {
        Self {
            kind: FailureKind::ExitCode,
            detail: None,
            exit_status,
        }
    }

    /// Adds the client's last log line to a stopped-client failure.
    ///
    /// # Arguments
    /// * `line` - The client's last error or `stopped:` line from the journal.
    ///
    /// # Returns
    /// The same failure with the kind read from the line and the line as detail.
    ///
    /// # Errors
    /// None: an unknown line gives [`FailureKind::Other`].
    #[must_use]
    pub fn with_client_line(self, line: &str) -> Self {
        Self {
            kind: classify_client_line(line),
            detail: Some(line.to_owned()),
            exit_status: self.exit_status,
        }
    }
}

/// Reads which failure a client log line describes.
///
/// # Arguments
/// * `line` - A line the client logged when it stopped.
///
/// # Returns
/// The first matching kind of the client's known messages, or [`FailureKind::Other`].
///
/// # Errors
/// None.
#[must_use]
pub fn classify_client_line(line: &str) -> FailureKind {
    CLIENT_MESSAGES
        .iter()
        .find(|(text, _)| line.contains(text))
        .map_or(FailureKind::Other, |(_, kind)| *kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_lines_of_the_core() {
        let cases = [
            (
                "stopped: HOST KEY CHANGED: the server's key differs from known_hosts",
                FailureKind::HostKeyChanged,
            ),
            (
                "stopped: AUTH_FAILED: the server doesn't accept this client's key",
                FailureKind::AuthFailed,
            ),
            ("fatal: REVOKED", FailureKind::Revoked),
            (
                "stopped: fingerprint rejected",
                FailureKind::FingerprintRejected,
            ),
            ("stopped: network setup failed", FailureKind::NetworkSetup),
            (
                "startup failed: requires root or CAP_NET_ADMIN",
                FailureKind::Privileges,
            ),
            ("stopped: tun0 write error", FailureKind::Other),
        ];
        for (line, kind) in cases {
            assert_eq!(classify_client_line(line), kind, "{line}");
        }
    }

    #[test]
    fn client_line_keeps_exit_status() {
        let failure = Failure::stopped(Some(1)).with_client_line("stopped: fingerprint rejected");
        assert_eq!(failure.kind, FailureKind::FingerprintRejected);
        assert_eq!(failure.exit_status, Some(1));
        assert_eq!(
            failure.detail.as_deref(),
            Some("stopped: fingerprint rejected")
        );
    }
}
