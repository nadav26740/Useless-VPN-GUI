//! Parsing of `vpnctl` stdout into typed values (SRD `03` §3).
//!
//! Every function here is pure: it gets text and returns a value, with no I/O.

use std::collections::HashMap;

use super::exit::VpnctlError;
use super::model::{ClientEvent, ClientState, ClientStatus, Imported, Transport};

/// The word `vpnctl status` prints for an absent address or transport.
const NONE_VALUE: &str = "none";
/// The prefix of a host key fingerprint in a `fingerprint` event.
const FINGERPRINT_PREFIX: &str = "SHA256:";
/// The start of `vpnctl import`'s success line.
const IMPORTED_PREFIX: &str = "imported ";
/// The word between the name and the folder in `vpnctl import`'s success line.
const IMPORTED_SEPARATOR: &str = " into ";

/// vpnctl printed something on success that doesn't match the documented format.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unexpected vpnctl output ({reason}): {text:?}")]
pub struct ParseError {
    /// What was wrong, in a few words.
    pub reason: &'static str,
    /// The text that couldn't be read.
    pub text: String,
}

impl ParseError {
    /// Creates a parse error.
    ///
    /// # Arguments
    /// * `reason` - What was wrong.
    /// * `text` - The text that couldn't be read.
    ///
    /// # Returns
    /// The error value.
    ///
    /// # Errors
    /// None.
    fn new(reason: &'static str, text: &str) -> Self {
        Self {
            reason,
            text: text.to_owned(),
        }
    }
}

impl From<ParseError> for VpnctlError {
    /// Treats unreadable output as a broken vpnctl (SRD [REQ-014]).
    ///
    /// # Arguments
    /// * `error` - The parse error.
    ///
    /// # Returns
    /// [`VpnctlError::Broken`] with the error's description.
    ///
    /// # Errors
    /// None.
    fn from(error: ParseError) -> Self {
        Self::Broken(error.to_string())
    }
}

/// Reads the output of `vpnctl status`: one `key=value` per line.
///
/// # Arguments
/// * `stdout` - The stdout of a successful `vpnctl status`.
///
/// # Returns
/// Every field of the status. Unknown extra keys are ignored, so a later client may add some.
///
/// # Errors
/// [`ParseError`] when a line has no `=`, a required key is missing, the state or transport is
/// unknown, or a counter is not an unsigned number.
pub fn parse_status(stdout: &str) -> Result<ClientStatus, ParseError> {
    let fields = key_value_lines(stdout)?;
    Ok(ClientStatus {
        state: required_state(&fields)?,
        transport: optional_transport(&fields)?,
        tun_ip: optional_text(&fields, "tun_ip")?,
        tun_ip6: optional_text(&fields, "tun_ip6")?,
        server: required(&fields, "server")?.to_owned(),
        rx_packets: required_counter(&fields, "rx_packets")?,
        tx_packets: required_counter(&fields, "tx_packets")?,
        dropped: required_counter(&fields, "dropped")?,
        reconnects: required_counter(&fields, "reconnects")?,
    })
}

/// Reads the output of `vpnctl get <key>`: a single `key=value` line.
///
/// # Arguments
/// * `stdout` - The stdout of a successful `vpnctl get`.
/// * `expected_key` - The key that was asked for, such as `tunnel.kill_switch`.
///
/// # Returns
/// The value, which may be empty (an empty `tunnel.dns_servers`, for example).
///
/// # Errors
/// [`ParseError`] when the output isn't exactly one `key=value` line, or names another key.
pub fn parse_get(stdout: &str, expected_key: &str) -> Result<String, ParseError> {
    let mut lines = stdout.lines().map(str::trim_end);
    let (Some(line), None) = (lines.next(), lines.next()) else {
        return Err(ParseError::new("expected exactly one line", stdout));
    };
    let Some((key, value)) = line.split_once('=') else {
        return Err(ParseError::new("expected key=value", line));
    };
    if key != expected_key {
        return Err(ParseError::new("answer is for another key", line));
    }
    Ok(value.to_owned())
}

/// Reads one line printed by `vpnctl watch`.
///
/// # Arguments
/// * `line` - One event line, without its newline and without the `EVENT ` prefix.
///
/// # Returns
/// The matching event, or [`ClientEvent::Unknown`] holding the line when it doesn't match any
/// known event or a known event's fields are malformed.
///
/// # Errors
/// None: unreadable lines become [`ClientEvent::Unknown`], so a newer client never breaks the GUI.
#[must_use]
pub fn parse_event(line: &str) -> ClientEvent {
    let line = line.trim_end();
    let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
    let known = match kind {
        "state" => state_event(rest),
        "fingerprint" => fingerprint_event(rest),
        "transport" => transport_event(rest),
        "setting" => setting_event(rest),
        "reconnect" => reconnect_event(rest),
        _ => None,
    };
    known.unwrap_or_else(|| ClientEvent::Unknown {
        line: line.to_owned(),
    })
}

/// Reads the output of a successful `vpnctl import`: `imported <name> into <dir>`.
///
/// # Arguments
/// * `stdout` - The stdout of a successful import.
///
/// # Returns
/// The imported user name and the folder it went into.
///
/// # Errors
/// [`ParseError`] when the line doesn't have that shape or the name or folder is empty.
pub fn parse_import(stdout: &str) -> Result<Imported, ParseError> {
    let line = stdout.lines().next().unwrap_or_default().trim_end();
    let parts = line
        .strip_prefix(IMPORTED_PREFIX)
        .and_then(|rest| rest.split_once(IMPORTED_SEPARATOR));
    match parts {
        Some((name, dir)) if !name.is_empty() && !dir.is_empty() => Ok(Imported {
            name: name.to_owned(),
            dir: dir.to_owned(),
        }),
        _ => Err(ParseError::new(
            "expected 'imported <name> into <dir>'",
            line,
        )),
    }
}

/// Splits `key=value` lines into a map, skipping blank lines.
///
/// # Arguments
/// * `text` - The lines to read.
///
/// # Returns
/// A map from key to value. A repeated key keeps its last value.
///
/// # Errors
/// [`ParseError`] for a non-blank line without `=`.
fn key_value_lines(text: &str) -> Result<HashMap<&str, &str>, ParseError> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.split_once('=')
                .ok_or_else(|| ParseError::new("expected key=value", line))
        })
        .collect()
}

/// Looks up a key that must be present.
///
/// # Arguments
/// * `fields` - The parsed `key=value` map.
/// * `key` - The key to find.
///
/// # Returns
/// The key's value.
///
/// # Errors
/// [`ParseError`] when the key is missing.
fn required<'a>(fields: &HashMap<&str, &'a str>, key: &'static str) -> Result<&'a str, ParseError> {
    fields
        .get(key)
        .copied()
        .ok_or_else(|| ParseError::new("missing key", key))
}

/// Looks up the `state` key and reads it as a client state.
///
/// # Arguments
/// * `fields` - The parsed `key=value` map.
///
/// # Returns
/// The client state.
///
/// # Errors
/// [`ParseError`] when `state` is missing or not a known state.
fn required_state(fields: &HashMap<&str, &str>) -> Result<ClientState, ParseError> {
    let name = required(fields, "state")?;
    ClientState::from_wire(name).ok_or_else(|| ParseError::new("unknown state", name))
}

/// Looks up the `transport` key, where `none` means no transport.
///
/// # Arguments
/// * `fields` - The parsed `key=value` map.
///
/// # Returns
/// The transport, or `None` for `none`.
///
/// # Errors
/// [`ParseError`] when `transport` is missing or is neither `tcp`, `udp` nor `none`.
fn optional_transport(fields: &HashMap<&str, &str>) -> Result<Option<Transport>, ParseError> {
    let name = required(fields, "transport")?;
    if name == NONE_VALUE {
        return Ok(None);
    }
    Transport::from_wire(name)
        .map(Some)
        .ok_or_else(|| ParseError::new("unknown transport", name))
}

/// Looks up a key whose value may be `none`.
///
/// # Arguments
/// * `fields` - The parsed `key=value` map.
/// * `key` - The key to find.
///
/// # Returns
/// The value, or `None` when it is `none`.
///
/// # Errors
/// [`ParseError`] when the key is missing.
fn optional_text(
    fields: &HashMap<&str, &str>,
    key: &'static str,
) -> Result<Option<String>, ParseError> {
    let value = required(fields, key)?;
    Ok((value != NONE_VALUE).then(|| value.to_owned()))
}

/// Looks up a key that holds an unsigned counter.
///
/// # Arguments
/// * `fields` - The parsed `key=value` map.
/// * `key` - The key to find.
///
/// # Returns
/// The counter's value.
///
/// # Errors
/// [`ParseError`] when the key is missing or its value isn't an unsigned 64-bit number.
fn required_counter(fields: &HashMap<&str, &str>, key: &'static str) -> Result<u64, ParseError> {
    let value = required(fields, key)?;
    value
        .parse()
        .map_err(|_| ParseError::new("counter is not a number", value))
}

/// Reads the fields of `state <STATE>`.
///
/// # Arguments
/// * `rest` - The text after `state `.
///
/// # Returns
/// The event, or `None` when the state is unknown.
///
/// # Errors
/// None: a malformed event gives `None`.
fn state_event(rest: &str) -> Option<ClientEvent> {
    ClientState::from_wire(rest).map(|state| ClientEvent::State { state })
}

/// Reads the fields of `fingerprint <ip> SHA256:<b64>`.
///
/// # Arguments
/// * `rest` - The text after `fingerprint `.
///
/// # Returns
/// The event, or `None` unless there are exactly two fields and the second is a non-empty
/// `SHA256:` fingerprint.
///
/// # Errors
/// None: a malformed event gives `None`.
fn fingerprint_event(rest: &str) -> Option<ClientEvent> {
    let (server, fingerprint) = rest.split_once(' ')?;
    let digest = fingerprint.strip_prefix(FINGERPRINT_PREFIX)?;
    let is_well_formed = !server.is_empty() && !digest.is_empty() && !digest.contains(' ');
    is_well_formed.then(|| ClientEvent::Fingerprint {
        server: server.to_owned(),
        fingerprint: fingerprint.to_owned(),
    })
}

/// Reads the fields of `transport <tcp|udp> <reason>`.
///
/// # Arguments
/// * `rest` - The text after `transport `. The reason is free text and may be missing.
///
/// # Returns
/// The event, or `None` when the transport is unknown.
///
/// # Errors
/// None: a malformed event gives `None`.
fn transport_event(rest: &str) -> Option<ClientEvent> {
    let (name, reason) = rest.split_once(' ').unwrap_or((rest, ""));
    Transport::from_wire(name).map(|transport| ClientEvent::Transport {
        transport,
        reason: reason.to_owned(),
    })
}

/// Reads the fields of `setting <key> applied` and `setting <key> rejected <reason>`.
///
/// # Arguments
/// * `rest` - The text after `setting `.
///
/// # Returns
/// The applied or rejected event, or `None` for any other shape.
///
/// # Errors
/// None: a malformed event gives `None`.
fn setting_event(rest: &str) -> Option<ClientEvent> {
    let (key, outcome) = rest.split_once(' ')?;
    if key.is_empty() {
        return None;
    }
    if outcome == "applied" {
        return Some(ClientEvent::SettingApplied {
            key: key.to_owned(),
        });
    }
    let (verdict, reason) = outcome.split_once(' ').unwrap_or((outcome, ""));
    (verdict == "rejected").then(|| ClientEvent::SettingRejected {
        key: key.to_owned(),
        reason: reason.to_owned(),
    })
}

/// Reads the fields of `reconnect <delay_ms> <reason>`.
///
/// # Arguments
/// * `rest` - The text after `reconnect `. The reason is free text and may be missing.
///
/// # Returns
/// The event, or `None` when the delay isn't an unsigned number.
///
/// # Errors
/// None: a malformed event gives `None`.
fn reconnect_event(rest: &str) -> Option<ClientEvent> {
    let (delay, reason) = rest.split_once(' ').unwrap_or((rest, ""));
    let delay_ms = delay.parse().ok()?;
    Some(ClientEvent::Reconnect {
        delay_ms,
        reason: reason.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING_STATUS: &str = "state=RUNNING\ntransport=udp\ntun_ip=10.8.0.2/24\ntun_ip6=none\n\
        server=203.0.113.10\nrx_packets=812\ntx_packets=790\ndropped=0\nreconnects=0\n";

    #[test]
    fn status_running() {
        let status = parse_status(RUNNING_STATUS);
        assert_eq!(
            status,
            Ok(ClientStatus {
                state: ClientState::Running,
                transport: Some(Transport::Udp),
                tun_ip: Some("10.8.0.2/24".to_owned()),
                tun_ip6: None,
                server: "203.0.113.10".to_owned(),
                rx_packets: 812,
                tx_packets: 790,
                dropped: 0,
                reconnects: 0,
            })
        );
    }

    #[test]
    fn status_connecting_has_no_transport_or_address() {
        let text =
            "state=CONNECTING\ntransport=none\ntun_ip=none\ntun_ip6=none\nserver=203.0.113.10\n\
            rx_packets=0\ntx_packets=0\ndropped=0\nreconnects=3\n";
        let status = parse_status(text).map(|s| (s.state, s.transport, s.tun_ip, s.reconnects));
        assert_eq!(status, Ok((ClientState::Connecting, None, None, 3)));
    }

    #[test]
    fn status_every_state_name() {
        let names = [
            ("STARTUP", ClientState::Startup),
            ("CONNECTING", ClientState::Connecting),
            ("NETWORK_SETUP", ClientState::NetworkSetup),
            ("RUNNING", ClientState::Running),
            ("RECONNECTING", ClientState::Reconnecting),
            ("TERMINATING", ClientState::Terminating),
        ];
        for (name, state) in names {
            let text = RUNNING_STATUS.replace("state=RUNNING", &format!("state={name}"));
            assert_eq!(parse_status(&text).map(|s| s.state), Ok(state), "{name}");
        }
    }

    #[test]
    fn status_ignores_unknown_keys() {
        let text = format!("{RUNNING_STATUS}rx_bytes=123456\nsince=2026-12-17T14:02:12Z\n");
        assert!(parse_status(&text).is_ok());
    }

    #[test]
    fn status_rejects_bad_input() {
        let cases = [
            ("", "missing key"),
            ("state=RUNNING", "missing key"),
            ("garbage", "expected key=value"),
        ];
        for (text, reason) in cases {
            assert_eq!(
                parse_status(text).map_err(|e| e.reason),
                Err(reason),
                "{text:?}"
            );
        }
        let replacements = [
            ("state=RUNNING", "state=FLYING", "unknown state"),
            ("transport=udp", "transport=quic", "unknown transport"),
            ("dropped=0", "dropped=-1", "counter is not a number"),
            (
                "rx_packets=812",
                "rx_packets=lots",
                "counter is not a number",
            ),
        ];
        for (from, to, reason) in replacements {
            let text = RUNNING_STATUS.replace(from, to);
            assert_eq!(
                parse_status(&text).map_err(|e| e.reason),
                Err(reason),
                "{to}"
            );
        }
    }

    #[test]
    fn get_reads_value() {
        assert_eq!(
            parse_get("tunnel.kill_switch=true\n", "tunnel.kill_switch"),
            Ok("true".to_owned())
        );
        assert_eq!(
            parse_get("tunnel.dns_servers=\n", "tunnel.dns_servers"),
            Ok(String::new())
        );
        assert_eq!(
            parse_get("tunnel.dns_servers=1.1.1.1,9.9.9.9\n", "tunnel.dns_servers"),
            Ok("1.1.1.1,9.9.9.9".to_owned())
        );
    }

    #[test]
    fn get_rejects_bad_input() {
        let cases = [
            ("", "expected exactly one line"),
            ("a=1\nb=2\n", "expected exactly one line"),
            ("true\n", "expected key=value"),
            ("logging.level=info\n", "answer is for another key"),
        ];
        for (text, reason) in cases {
            assert_eq!(
                parse_get(text, "tunnel.kill_switch").map_err(|e| e.reason),
                Err(reason),
                "{text:?}"
            );
        }
    }

    #[test]
    fn events_known() {
        let cases = [
            (
                "state RUNNING",
                ClientEvent::State {
                    state: ClientState::Running,
                },
            ),
            (
                "fingerprint 203.0.113.10 SHA256:q83vEkL2u0Yd7mVQ9cR1pTn4xHzaB6sWfJgK3oNe8Ui",
                ClientEvent::Fingerprint {
                    server: "203.0.113.10".to_owned(),
                    fingerprint: "SHA256:q83vEkL2u0Yd7mVQ9cR1pTn4xHzaB6sWfJgK3oNe8Ui".to_owned(),
                },
            ),
            (
                "transport udp probe ok",
                ClientEvent::Transport {
                    transport: Transport::Udp,
                    reason: "probe ok".to_owned(),
                },
            ),
            (
                "transport tcp",
                ClientEvent::Transport {
                    transport: Transport::Tcp,
                    reason: String::new(),
                },
            ),
            (
                "setting tunnel.kill_switch applied",
                ClientEvent::SettingApplied {
                    key: "tunnel.kill_switch".to_owned(),
                },
            ),
            (
                "setting tunnel.udp_enabled rejected udp probe timed out",
                ClientEvent::SettingRejected {
                    key: "tunnel.udp_enabled".to_owned(),
                    reason: "udp probe timed out".to_owned(),
                },
            ),
            (
                "reconnect 8000 tcp connect timeout",
                ClientEvent::Reconnect {
                    delay_ms: 8000,
                    reason: "tcp connect timeout".to_owned(),
                },
            ),
        ];
        for (line, event) in cases {
            assert_eq!(parse_event(line), event, "{line}");
        }
    }

    #[test]
    fn events_trailing_newline_is_ignored() {
        assert_eq!(
            parse_event("state RECONNECTING\r\n"),
            ClientEvent::State {
                state: ClientState::Reconnecting
            }
        );
    }

    #[test]
    fn events_malformed_become_unknown() {
        let lines = [
            "",
            "hello world",
            "state",
            "state FLYING",
            "fingerprint 203.0.113.10",
            "fingerprint 203.0.113.10 MD5:abc",
            "fingerprint 203.0.113.10 SHA256:",
            "transport quic",
            "setting tunnel.kill_switch",
            "setting tunnel.kill_switch maybe",
            "reconnect soon",
        ];
        for line in lines {
            assert_eq!(
                parse_event(line),
                ClientEvent::Unknown {
                    line: line.to_owned()
                },
                "{line:?}"
            );
        }
    }

    #[test]
    fn import_success_line() {
        assert_eq!(
            parse_import("imported alice into /etc/vpnclient\n"),
            Ok(Imported {
                name: "alice".to_owned(),
                dir: "/etc/vpnclient".to_owned(),
            })
        );
    }

    #[test]
    fn import_rejects_other_text() {
        for text in [
            "",
            "done\n",
            "imported  into /etc/vpnclient\n",
            "imported alice into \n",
        ] {
            assert!(parse_import(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn parse_error_becomes_broken() {
        let error: VpnctlError = ParseError::new("missing key", "state").into();
        assert!(matches!(error, VpnctlError::Broken(_)));
    }

    #[test]
    fn events_serialize_with_kind_tag() -> Result<(), serde_json::Error> {
        let json = serde_json::to_string(&parse_event("state NETWORK_SETUP"))?;
        assert_eq!(json, r#"{"kind":"state","state":"NETWORK_SETUP"}"#);
        Ok(())
    }
}
