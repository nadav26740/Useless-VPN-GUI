//! The client settings the GUI knows, who may change them and when, and the check each new
//! value must pass before `vpnctl set` runs (SRD `04` §4, [REQ-027], [REQ-031], [REQ-032]).

use std::net::Ipv4Addr;

use serde::Serialize;

use crate::vpnctl::ClientState;

/// The most DNS servers the client accepts in `tunnel.dns_servers`.
const MAX_DNS_SERVERS: usize = 3;
/// Bounds of `tunnel.rekey_interval_s`, in seconds.
const REKEY_MIN_SECONDS: u32 = 60;
const REKEY_MAX_SECONDS: u32 = 3600;
/// Longest `logging.file` path accepted. The control socket's lines are at most 1024 bytes,
/// and `set logging.file ` plus the newline take 18 of them.
const MAX_LOG_FILE_BYTES: usize = 1000;
/// The log levels the client knows.
const LOG_LEVELS: [&str; 4] = ["error", "warn", "info", "debug"];

/// The shape a setting's value must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueRule {
    /// `true` or `false`.
    Bool,
    /// Zero to three IPv4 addresses, comma separated.
    DnsList,
    /// Whole seconds from 60 to 3600.
    RekeySeconds,
    /// One of `error`, `warn`, `info`, `debug`.
    LogLevel,
    /// Empty, or an absolute path with no whitespace.
    LogFile,
    /// Shown only: the GUI never sends a value.
    Text,
}

/// When the user may change a setting from the GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Editability {
    /// Whenever the client runs.
    WhileClientRuns,
    /// Only while the client state is `RUNNING` (`tunnel.udp_enabled`).
    OnlyWhenRunning,
    /// Never: it needs a `client.conf` edit and a restart ([OOS-005]).
    ReadOnly,
}

/// One row of the settings catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SettingSpec {
    /// The key as `vpnctl` names it, `section.key`.
    pub key: &'static str,
    pub rule: ValueRule,
    pub editability: Editability,
}

/// Every setting shown in the Settings tab, in display order (SRD `04` §4).
pub const CATALOG: [SettingSpec; 16] = [
    editable("tunnel.kill_switch", ValueRule::Bool),
    SettingSpec {
        key: "tunnel.udp_enabled",
        rule: ValueRule::Bool,
        editability: Editability::OnlyWhenRunning,
    },
    editable("tunnel.dns_servers", ValueRule::DnsList),
    editable("tunnel.udp_silent_drop", ValueRule::Bool),
    editable("tunnel.rekey_interval_s", ValueRule::RekeySeconds),
    editable("logging.level", ValueRule::LogLevel),
    editable("logging.file", ValueRule::LogFile),
    read_only("server.ip", ValueRule::Text),
    read_only("server.tcp_port", ValueRule::Text),
    read_only("server.udp_port", ValueRule::Text),
    read_only("tunnel.tun_offload", ValueRule::Bool),
    read_only("tunnel.udp_offload", ValueRule::Bool),
    read_only("paths.client_key", ValueRule::Text),
    read_only("paths.known_hosts", ValueRule::Text),
    read_only("paths.control_socket", ValueRule::Text),
    read_only("paths.state_file", ValueRule::Text),
];

/// Why a setting change was refused before `vpnctl` ran.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    #[error("unknown setting {0}")]
    UnknownKey(String),
    #[error("{0} can't be changed here: edit client.conf and restart the client")]
    ReadOnly(&'static str),
    #[error("{0} can be changed only while connected")]
    NotNow(&'static str),
    #[error("{key}: {reason}")]
    Invalid { key: &'static str, reason: String },
}

/// Builds a catalog row the user may change whenever the client runs.
///
/// # Arguments
/// * `key` - The setting's key.
/// * `rule` - The shape its value must have.
///
/// # Returns
/// The catalog row.
///
/// # Errors
/// None.
const fn editable(key: &'static str, rule: ValueRule) -> SettingSpec {
    SettingSpec {
        key,
        rule,
        editability: Editability::WhileClientRuns,
    }
}

/// Builds a catalog row the GUI only shows.
///
/// # Arguments
/// * `key` - The setting's key.
/// * `rule` - The shape its value has, used to pick the control that shows it.
///
/// # Returns
/// The catalog row.
///
/// # Errors
/// None.
const fn read_only(key: &'static str, rule: ValueRule) -> SettingSpec {
    SettingSpec {
        key,
        rule,
        editability: Editability::ReadOnly,
    }
}

/// Finds a setting in the catalog.
///
/// # Arguments
/// * `key` - The key, such as `tunnel.kill_switch`.
///
/// # Returns
/// The catalog row, or `None` when the GUI doesn't know the key.
///
/// # Errors
/// None.
#[must_use]
pub fn spec_for(key: &str) -> Option<&'static SettingSpec> {
    CATALOG.iter().find(|spec| spec.key == key)
}

impl SettingSpec {
    /// Says whether the user may change this setting now.
    ///
    /// # Arguments
    /// * `client_state` - The client's state, or `None` when the client isn't running.
    ///
    /// # Returns
    /// `true` when the GUI may send a new value now.
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn is_editable_in(&self, client_state: Option<ClientState>) -> bool {
        match self.editability {
            Editability::WhileClientRuns => client_state.is_some(),
            Editability::OnlyWhenRunning => client_state == Some(ClientState::Running),
            Editability::ReadOnly => false,
        }
    }
}

/// Checks a new value for a setting and returns it in the form `vpnctl set` should get.
///
/// # Arguments
/// * `key` - The setting's key.
/// * `value` - The value the user entered.
/// * `client_state` - The client's state, or `None` when the client isn't running.
///
/// # Returns
/// The catalog row and the value to send, normalized: trimmed, lower-case words, DNS list
/// without spaces, the number without leading zeros.
///
/// # Errors
/// * [`SettingError::UnknownKey`] for a key not in [`CATALOG`].
/// * [`SettingError::ReadOnly`] for a read-only key.
/// * [`SettingError::NotNow`] when the key can't change in this client state.
/// * [`SettingError::Invalid`] when the value breaks the key's rule.
pub fn checked_change(
    key: &str,
    value: &str,
    client_state: Option<ClientState>,
) -> Result<(&'static SettingSpec, String), SettingError> {
    let spec = spec_for(key).ok_or_else(|| SettingError::UnknownKey(key.to_owned()))?;
    if spec.editability == Editability::ReadOnly {
        return Err(SettingError::ReadOnly(spec.key));
    }
    if !spec.is_editable_in(client_state) {
        return Err(SettingError::NotNow(spec.key));
    }
    let normalized =
        normalize(spec.rule, value.trim()).map_err(|reason| SettingError::Invalid {
            key: spec.key,
            reason,
        })?;
    Ok((spec, normalized))
}

/// Applies a value rule to a trimmed value.
///
/// # Arguments
/// * `rule` - The rule to apply.
/// * `value` - The trimmed value.
///
/// # Returns
/// The normalized value.
///
/// # Errors
/// A short reason when the value breaks the rule. [`ValueRule::Text`] always fails, since such
/// keys are never sent.
fn normalize(rule: ValueRule, value: &str) -> Result<String, String> {
    match rule {
        ValueRule::Bool => normalize_bool(value),
        ValueRule::DnsList => normalize_dns_list(value),
        ValueRule::RekeySeconds => normalize_rekey(value),
        ValueRule::LogLevel => normalize_log_level(value),
        ValueRule::LogFile => normalize_log_file(value),
        ValueRule::Text => Err("this setting is shown only".to_owned()),
    }
}

/// Accepts `true` or `false` in any letter case.
///
/// # Arguments
/// * `value` - The trimmed value.
///
/// # Returns
/// `true` or `false` in lower case.
///
/// # Errors
/// A reason for any other text.
fn normalize_bool(value: &str) -> Result<String, String> {
    let lower = value.to_ascii_lowercase();
    match lower.as_str() {
        "true" | "false" => Ok(lower),
        _ => Err("must be true or false".to_owned()),
    }
}

/// Accepts zero to three IPv4 addresses separated by commas and optional spaces.
///
/// # Arguments
/// * `value` - The trimmed value. Empty means "use the servers the VPN server pushes".
///
/// # Returns
/// The addresses joined by commas with no spaces, or an empty string.
///
/// # Errors
/// A reason for more than three entries, an empty entry or an entry that isn't an IPv4 address.
fn normalize_dns_list(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let entries: Vec<&str> = value.split(',').map(str::trim).collect();
    if entries.len() > MAX_DNS_SERVERS {
        return Err(format!("at most {MAX_DNS_SERVERS} DNS servers"));
    }
    let addresses = entries
        .iter()
        .map(|entry| {
            entry
                .parse::<Ipv4Addr>()
                .map_err(|_| format!("{entry:?} is not an IPv4 address"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(addresses
        .iter()
        .map(Ipv4Addr::to_string)
        .collect::<Vec<_>>()
        .join(","))
}

/// Accepts a whole number of seconds from 60 to 3600.
///
/// # Arguments
/// * `value` - The trimmed value.
///
/// # Returns
/// The number in decimal without leading zeros.
///
/// # Errors
/// A reason when it isn't a whole number or is out of range.
fn normalize_rekey(value: &str) -> Result<String, String> {
    let range_reason =
        format!("must be a whole number from {REKEY_MIN_SECONDS} to {REKEY_MAX_SECONDS}");
    let seconds: u32 = value.parse().map_err(|_| range_reason.clone())?;
    if (REKEY_MIN_SECONDS..=REKEY_MAX_SECONDS).contains(&seconds) {
        Ok(seconds.to_string())
    } else {
        Err(range_reason)
    }
}

/// Accepts one of the client's log levels in any letter case.
///
/// # Arguments
/// * `value` - The trimmed value.
///
/// # Returns
/// The level in lower case.
///
/// # Errors
/// A reason for an unknown level.
fn normalize_log_level(value: &str) -> Result<String, String> {
    let lower = value.to_ascii_lowercase();
    if LOG_LEVELS.contains(&lower.as_str()) {
        Ok(lower)
    } else {
        Err(format!("must be one of {}", LOG_LEVELS.join(", ")))
    }
}

/// Accepts an empty value (log to stderr) or an absolute path with no whitespace.
///
/// # Arguments
/// * `value` - The trimmed value.
///
/// # Returns
/// The path unchanged, or an empty string.
///
/// # Errors
/// A reason for a relative path, whitespace or control characters, or a path over
/// 1000 bytes.
fn normalize_log_file(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    if !value.starts_with('/') {
        return Err("must be an absolute path".to_owned());
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("must not contain spaces or control characters".to_owned());
    }
    if value.len() > MAX_LOG_FILE_BYTES {
        return Err(format!("must be at most {MAX_LOG_FILE_BYTES} bytes"));
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING: Option<ClientState> = Some(ClientState::Running);

    #[test]
    fn catalog_keys_are_unique() {
        for (index, spec) in CATALOG.iter().enumerate() {
            assert!(
                CATALOG[index + 1..]
                    .iter()
                    .all(|other| other.key != spec.key),
                "{} twice",
                spec.key
            );
        }
    }

    #[test]
    fn editability_by_state() {
        let kill_switch = spec_for("tunnel.kill_switch");
        let udp = spec_for("tunnel.udp_enabled");
        let server = spec_for("server.ip");
        let reconnecting = Some(ClientState::Reconnecting);
        assert_eq!(
            kill_switch.map(|s| s.is_editable_in(reconnecting)),
            Some(true)
        );
        assert_eq!(kill_switch.map(|s| s.is_editable_in(None)), Some(false));
        assert_eq!(udp.map(|s| s.is_editable_in(RUNNING)), Some(true));
        assert_eq!(udp.map(|s| s.is_editable_in(reconnecting)), Some(false));
        assert_eq!(server.map(|s| s.is_editable_in(RUNNING)), Some(false));
    }

    #[test]
    fn refusals_before_the_value_is_checked() {
        assert_eq!(
            checked_change("tunnel.mtu", "1400", RUNNING),
            Err(SettingError::UnknownKey("tunnel.mtu".to_owned()))
        );
        assert_eq!(
            checked_change("server.ip", "198.51.100.1", RUNNING),
            Err(SettingError::ReadOnly("server.ip"))
        );
        assert_eq!(
            checked_change("tunnel.udp_enabled", "true", Some(ClientState::Connecting)),
            Err(SettingError::NotNow("tunnel.udp_enabled"))
        );
        assert_eq!(
            checked_change("tunnel.kill_switch", "true", None),
            Err(SettingError::NotNow("tunnel.kill_switch"))
        );
    }

    /// Runs a change while the client is `RUNNING` and keeps only the value or the error reason.
    ///
    /// # Arguments
    /// * `key`, `value` - The change to check.
    ///
    /// # Returns
    /// The normalized value, or the refusal as text.
    ///
    /// # Errors
    /// None: the refusal is returned as the `Err` text.
    fn change(key: &str, value: &str) -> Result<String, String> {
        checked_change(key, value, RUNNING)
            .map(|(_, normalized)| normalized)
            .map_err(|error| error.to_string())
    }

    #[test]
    fn bool_values() {
        assert_eq!(
            change("tunnel.kill_switch", " TRUE "),
            Ok("true".to_owned())
        );
        assert_eq!(
            change("tunnel.udp_silent_drop", "false"),
            Ok("false".to_owned())
        );
        assert!(change("tunnel.kill_switch", "yes").is_err());
        assert!(change("tunnel.kill_switch", "").is_err());
    }

    #[test]
    fn dns_values() {
        assert_eq!(change("tunnel.dns_servers", ""), Ok(String::new()));
        assert_eq!(
            change("tunnel.dns_servers", "1.1.1.1, 9.9.9.9"),
            Ok("1.1.1.1,9.9.9.9".to_owned())
        );
        assert_eq!(
            change("tunnel.dns_servers", "1.1.1.1,8.8.8.8,9.9.9.9"),
            Ok("1.1.1.1,8.8.8.8,9.9.9.9".to_owned())
        );
        for bad in [
            "1.1.1.1,8.8.8.8,9.9.9.9,8.8.4.4",
            "1.1.1.1,",
            "dns.google",
            "2606:4700::1111",
            "1.1.1.256",
        ] {
            assert!(change("tunnel.dns_servers", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rekey_values() {
        assert_eq!(change("tunnel.rekey_interval_s", "60"), Ok("60".to_owned()));
        assert_eq!(
            change("tunnel.rekey_interval_s", "3600"),
            Ok("3600".to_owned())
        );
        assert_eq!(
            change("tunnel.rekey_interval_s", "0300"),
            Ok("300".to_owned())
        );
        for bad in ["59", "3601", "-60", "300s", "", "1e3"] {
            assert!(change("tunnel.rekey_interval_s", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn log_values() {
        assert_eq!(change("logging.level", "Debug"), Ok("debug".to_owned()));
        assert!(change("logging.level", "trace").is_err());
        assert_eq!(change("logging.file", ""), Ok(String::new()));
        assert_eq!(
            change("logging.file", "/var/log/vpn-client.log"),
            Ok("/var/log/vpn-client.log".to_owned())
        );
        let too_long = format!("/{}", "a".repeat(MAX_LOG_FILE_BYTES));
        for bad in [
            "vpn.log",
            "/var/log/my vpn.log",
            "/var/log/\tx",
            too_long.as_str(),
        ] {
            assert!(change("logging.file", bad).is_err(), "{bad:?}");
        }
    }
}
