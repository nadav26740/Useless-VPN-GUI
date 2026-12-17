//! Read-only view of `client.conf`, for the Settings tab while the client isn't running
//! ([REQ-030]). The GUI never writes this file ([CON-002]).

use std::collections::BTreeMap;

/// Characters that start a comment line in the client's INI files.
const COMMENT_STARTS: [char; 2] = [';', '#'];

/// Reads `client.conf` text into `section.key` → value pairs.
///
/// # Arguments
/// * `text` - The file's content: `[section]` headers, `key = value` lines, comments starting
///   with `;` or `#`, and blank lines.
///
/// # Returns
/// Every key under a section, named `section.key`, with its value trimmed. A repeated key keeps
/// its last value. Keys before the first section header are skipped, since the client has none.
///
/// # Errors
/// None: this is a display aid, not a validator. Lines it can't read are skipped, and the
/// client itself rejects an invalid file at start.
#[must_use]
pub fn read_client_conf(text: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    let mut section: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        if is_blank_or_comment(line) {
            continue;
        }
        if let Some(name) = section_header(line) {
            section = Some(name);
            continue;
        }
        if let (Some(section), Some((key, value))) = (section, line.split_once('=')) {
            values.insert(format!("{section}.{}", key.trim()), value.trim().to_owned());
        }
    }
    values
}

/// Says whether a trimmed line carries nothing to read.
///
/// # Arguments
/// * `line` - A trimmed line.
///
/// # Returns
/// `true` for an empty line or a comment.
///
/// # Errors
/// None.
fn is_blank_or_comment(line: &str) -> bool {
    line.is_empty() || line.starts_with(COMMENT_STARTS)
}

/// Reads a `[section]` header.
///
/// # Arguments
/// * `line` - A trimmed line.
///
/// # Returns
/// The section name, trimmed, or `None` when the line isn't a header.
///
/// # Errors
/// None.
fn section_header(line: &str) -> Option<&str> {
    line.strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLE_CONF: &str = "\
; made by vpnserverctl create_user
[server]
ip = 203.0.113.10
tcp_port = 443
udp_port = 52550
[tunnel]
udp_enabled = true
dns_servers =
# keep it off for now
kill_switch = false

[paths]
client_key = /etc/vpnclient/client_key
";

    #[test]
    fn reads_sections_keys_and_empty_values() {
        let values = read_client_conf(BUNDLE_CONF);
        assert_eq!(
            values.get("server.ip").map(String::as_str),
            Some("203.0.113.10")
        );
        assert_eq!(
            values.get("tunnel.dns_servers").map(String::as_str),
            Some("")
        );
        assert_eq!(
            values.get("tunnel.kill_switch").map(String::as_str),
            Some("false")
        );
        assert_eq!(
            values.get("paths.client_key").map(String::as_str),
            Some("/etc/vpnclient/client_key")
        );
        assert_eq!(values.len(), 7);
    }

    #[test]
    fn skips_lines_it_cannot_read() {
        let values =
            read_client_conf("orphan = 1\n[tunnel]\nnot a pair\n[ broken\nkill_switch=true\n");
        assert_eq!(values.len(), 1);
        assert_eq!(
            values.get("tunnel.kill_switch").map(String::as_str),
            Some("true")
        );
    }
}
