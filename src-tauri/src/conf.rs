//! The `[server]` section of `/etc/vpnclient/client.conf`: read it for the Status tab, and write a
//! changed server address before Connect (owner, 2026-12-17). The file is world-readable; writing
//! it needs root, so it goes through `pkexec tee`.

use std::net::Ipv4Addr;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::commands::{PKEXEC, PKEXEC_CANCELLED};
use crate::vpnctl::VpnctlError;

/// The config file when the Settings tab names no other (`vpn-client -c`).
pub const DEFAULT_CONF: &str = "/etc/vpnclient/client.conf";
/// Where the profiles are: every `*.conf` file in it (owner, 2026-12-18).
pub const PROFILE_DIR: &str = "/etc/vpnclient";
const PROFILE_SUFFIX: &str = ".conf";
/// Linux's longest path.
const MAX_PATH_BYTES: usize = 4096;
const TEE: &str = "/usr/bin/tee";
const SECTION: &str = "[server]";
const KEY_IP: &str = "ip";
const KEY_TCP: &str = "tcp_port";
const KEY_UDP: &str = "udp_port";
/// How long the write may take, including the password dialog.
const WRITE_TIMEOUT: Duration = Duration::from_secs(120);

/// The server address the client connects to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub ip: String,
    pub tcp_port: String,
    pub udp_port: String,
}

impl Server {
    /// Checks the values the way the client would read them.
    ///
    /// # Returns
    /// Nothing when the IP is IPv4 and both ports are 1–65535.
    ///
    /// # Errors
    /// [`VpnctlError::Refused`] naming the first bad field.
    pub fn check(&self) -> Result<(), VpnctlError> {
        if self.ip.trim().parse::<Ipv4Addr>().is_err() {
            return Err(refused(
                "the server IP must be an IPv4 address, like 203.0.113.10",
            ));
        }
        let is_port = |text: &str| text.trim().parse::<u16>().is_ok_and(|port| port != 0);
        if !is_port(&self.tcp_port) || !is_port(&self.udp_port) {
            return Err(refused("ports must be numbers from 1 to 65535"));
        }
        Ok(())
    }
}

/// Checks the config file chosen in the Settings tab (G25) before the client or tee gets it.
///
/// # Arguments
/// * `path` - The path as typed.
///
/// # Returns
/// Nothing when it is an absolute path, without spaces or control characters, of an existing
/// regular file.
///
/// # Errors
/// [`VpnctlError::Refused`] saying what is wrong.
pub async fn check_path(path: &str) -> Result<(), VpnctlError> {
    let well_formed = path.starts_with('/')
        && path.len() <= MAX_PATH_BYTES
        && !path.chars().any(|c| c.is_whitespace() || c.is_control());
    if !well_formed {
        return Err(refused(
            "the config file must be an absolute path without spaces",
        ));
    }
    match tokio::fs::metadata(path).await {
        Ok(found) if found.is_file() => Ok(()),
        Ok(_) => Err(refused(&format!("{path} is not a file"))),
        Err(error) => Err(refused(&format!("can't use {path}: {error}"))),
    }
}

/// Lists the profiles: the `*.conf` files of a folder, by name only. Their contents, and the key
/// files next to them, are never opened (G14).
///
/// # Arguments
/// * `dir` - The folder, normally [`PROFILE_DIR`].
///
/// # Returns
/// The absolute paths, sorted. Names with spaces or control characters are left out, since
/// [`check_path`] would refuse them.
///
/// # Errors
/// [`VpnctlError::Refused`] when the folder can't be listed.
pub async fn list_profiles(dir: &str) -> Result<Vec<String>, VpnctlError> {
    let cant = |error: std::io::Error| refused(&format!("can't list {dir}: {error}"));
    let mut entries = tokio::fs::read_dir(dir).await.map_err(cant)?;
    let mut profiles = Vec::new();
    while let Some(entry) = entries.next_entry().await.map_err(cant)? {
        let path = entry.path().to_string_lossy().into_owned();
        let name = entry.file_name().to_string_lossy().into_owned();
        let usable = name.ends_with(PROFILE_SUFFIX)
            && name.len() > PROFILE_SUFFIX.len()
            && !name.chars().any(|c| c.is_whitespace() || c.is_control());
        if usable && check_path(&path).await.is_ok() {
            profiles.push(path);
        }
    }
    profiles.sort();
    Ok(profiles)
}

/// Reads the server address from a config file.
///
/// # Arguments
/// * `path` - The config file, already checked.
///
/// # Returns
/// The values; fields missing from the file stay empty.
///
/// # Errors
/// [`VpnctlError::Refused`] when the file can't be read (it doesn't exist before an import).
pub async fn read_server(path: &str) -> Result<Server, VpnctlError> {
    let text = tokio::fs::read_to_string(path)
        .await
        .map_err(|error| refused(&format!("can't read {path}: {error}")))?;
    Ok(parse_server(&text))
}

/// Writes a changed server address into the config file, keeping every other line.
///
/// # Arguments
/// * `path` - The config file, already checked.
/// * `server` - The new values, already checked.
///
/// # Returns
/// Nothing; also when the values equal the file's, which writes nothing.
///
/// # Errors
/// [`VpnctlError::Refused`] when the file can't be read, the password dialog was dismissed
/// (`cancelled`) or `tee` fails.
pub async fn write_server(path: &str, server: &Server) -> Result<(), VpnctlError> {
    let text = tokio::fs::read_to_string(path)
        .await
        .map_err(|error| refused(&format!("can't read {path}: {error}")))?;
    if parse_server(&text) == trimmed(server) {
        return Ok(());
    }
    write_as_root(path, &with_server(&text, server)).await
}

/// Replaces the config file's content through `pkexec tee`, never a shell ([NFR-007]).
///
/// # Arguments
/// * `path` - The config file, already checked.
/// * `content` - The whole new file.
///
/// # Returns
/// Nothing once tee exited with 0.
///
/// # Errors
/// [`VpnctlError::Refused`] with `cancelled`, tee's exit code, or the I/O error.
async fn write_as_root(path: &str, content: &str) -> Result<(), VpnctlError> {
    let mut child = Command::new(PKEXEC)
        .args([TEE, path])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| refused(&format!("can't run {PKEXEC}: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|error| refused(&format!("can't write the config: {error}")))?;
    }
    let status = tokio::time::timeout(WRITE_TIMEOUT, child.wait())
        .await
        .map_err(|_| refused("writing the config timed out"))?
        .map_err(|error| refused(&format!("can't write the config: {error}")))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(code) if PKEXEC_CANCELLED.contains(&code) => Err(refused("cancelled")),
        code => Err(refused(&format!(
            "can't write the config (exit code {code:?})"
        ))),
    }
}

/// Reads the `[server]` values from config text.
///
/// # Arguments
/// * `text` - The file's content.
///
/// # Returns
/// The values; missing keys stay empty.
fn parse_server(text: &str) -> Server {
    let mut server = Server::default();
    let mut in_server = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_server = line == SECTION;
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_server) else {
            continue;
        };
        let field = match key.trim() {
            KEY_IP => &mut server.ip,
            KEY_TCP => &mut server.tcp_port,
            KEY_UDP => &mut server.udp_port,
            _ => continue,
        };
        value.trim().clone_into(field);
    }
    server
}

/// Gives the values without surrounding blanks.
///
/// # Arguments
/// * `server` - The values as typed.
///
/// # Returns
/// The trimmed values.
fn trimmed(server: &Server) -> Server {
    Server {
        ip: server.ip.trim().to_owned(),
        tcp_port: server.tcp_port.trim().to_owned(),
        udp_port: server.udp_port.trim().to_owned(),
    }
}

/// Puts new `[server]` values into config text, keeping every other line as it was. Keys the
/// section lacks are added right after its header; a missing section is added at the top.
///
/// # Arguments
/// * `text` - The file's content.
/// * `server` - The new values.
///
/// # Returns
/// The new content, ending with a newline.
fn with_server(text: &str, server: &Server) -> String {
    let server = trimmed(server);
    let wanted = [
        (KEY_IP, server.ip.as_str()),
        (KEY_TCP, server.tcp_port.as_str()),
        (KEY_UDP, server.udp_port.as_str()),
    ];
    let entry = |key: &str, value: &str| format!("{key} = {value}");
    let mut written = [false; 3];
    let mut out: Vec<String> = Vec::new();
    let mut in_server = false;
    let mut header_at = None;
    for line in text.lines() {
        let trimmed_line = line.trim();
        if trimmed_line.starts_with('[') {
            in_server = trimmed_line == SECTION;
            if in_server {
                header_at = Some(out.len());
            }
            out.push(line.to_owned());
            continue;
        }
        let known = trimmed_line
            .split_once('=')
            .filter(|_| in_server)
            .and_then(|(key, _)| wanted.iter().position(|(name, _)| *name == key.trim()));
        match known {
            Some(index) => {
                out.push(entry(wanted[index].0, wanted[index].1));
                written[index] = true;
            }
            None => out.push(line.to_owned()),
        }
    }
    let missing: Vec<String> = wanted
        .iter()
        .zip(written)
        .filter(|(_, done)| !done)
        .map(|((key, value), _)| entry(key, value))
        .collect();
    match header_at {
        Some(header) => {
            let after = header + 1;
            out.splice(after..after, missing).for_each(drop);
        }
        None => out
            .splice(0..0, std::iter::once(SECTION.to_owned()).chain(missing))
            .for_each(drop),
    }
    out.join("\n") + "\n"
}

/// Builds a refusal with a message for the user.
///
/// # Arguments
/// * `message` - What went wrong.
///
/// # Returns
/// The error.
fn refused(message: &str) -> VpnctlError {
    VpnctlError::Refused(message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONF: &str = "; vpn-client configuration\n[server]\nip = 203.0.113.10\ntcp_port = 443\n\
                        udp_port = 52550\n\n[tunnel]\nkill_switch = true\n";

    fn server(ip: &str, tcp: &str, udp: &str) -> Server {
        Server {
            ip: ip.into(),
            tcp_port: tcp.into(),
            udp_port: udp.into(),
        }
    }

    #[test]
    fn reads_the_server_section_only() {
        assert_eq!(parse_server(CONF), server("203.0.113.10", "443", "52550"));
        assert_eq!(parse_server("[tunnel]\nip = 1.2.3.4\n"), Server::default());
    }

    #[test]
    fn rewrites_only_the_server_values() {
        let new = with_server(CONF, &server(" 198.51.100.7 ", "8443", "52550"));
        assert_eq!(
            new,
            "; vpn-client configuration\n[server]\nip = 198.51.100.7\ntcp_port = 8443\n\
             udp_port = 52550\n\n[tunnel]\nkill_switch = true\n"
        );
    }

    #[test]
    fn adds_missing_keys_and_section() {
        let new = with_server(
            "[server]\nip = 1.2.3.4\n",
            &server("1.2.3.4", "443", "52550"),
        );
        assert_eq!(
            new,
            "[server]\ntcp_port = 443\nudp_port = 52550\nip = 1.2.3.4\n"
        );
        let new = with_server(
            "[tunnel]\nkill_switch = true\n",
            &server("1.2.3.4", "1", "2"),
        );
        assert_eq!(
            new,
            "[server]\nip = 1.2.3.4\ntcp_port = 1\nudp_port = 2\n[tunnel]\nkill_switch = true\n"
        );
    }

    #[tokio::test]
    async fn checks_the_config_path() {
        let file = std::env::temp_dir().join(format!("gui-conf-test-{}", std::process::id()));
        std::fs::write(&file, "[server]\n").ok();
        let path = file.to_string_lossy().into_owned();
        assert!(check_path(&path).await.is_ok());
        assert!(check_path("client.conf").await.is_err());
        assert!(check_path("/etc/vpn client.conf").await.is_err());
        assert!(check_path("/tmp").await.is_err());
        std::fs::remove_file(&file).ok();
        assert!(check_path(&path).await.is_err());
    }

    #[tokio::test]
    async fn lists_profiles() {
        let dir = std::env::temp_dir().join(format!("gui-profiles-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder.conf")).ok();
        for name in [
            "work.conf",
            "client.conf",
            "client_key",
            "known_hosts",
            "my home.conf",
            ".conf",
        ] {
            std::fs::write(dir.join(name), "").ok();
        }
        let root = dir.to_string_lossy().into_owned();
        let found = list_profiles(&root).await;
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            found,
            Ok(vec![
                format!("{root}/client.conf"),
                format!("{root}/work.conf")
            ])
        );
        assert!(list_profiles(&root).await.is_err());
    }

    #[test]
    fn checks_values() {
        assert!(server("203.0.113.10", "443", "52550").check().is_ok());
        assert!(server("example.com", "443", "52550").check().is_err());
        assert!(server("203.0.113.10", "0", "52550").check().is_err());
        assert!(server("203.0.113.10", "443", "70000").check().is_err());
    }
}
