//! The commands the window may call (SRD `03` §5). Each one runs one CLI program.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tokio::process::Command;
use tokio::sync::Notify;

use crate::client::Client;
use crate::conf::{self, Server};
use crate::vpnctl::{self, Status, VpnctlError};

pub const PKEXEC: &str = "/usr/bin/pkexec";
/// How long the import may take, including the admin password dialog.
const IMPORT_TIMEOUT: Duration = Duration::from_secs(300);
/// pkexec's exit codes when the user dismissed the password dialog ([REQ-037]).
pub const PKEXEC_CANCELLED: [i32; 2] = [126, 127];
/// A control line is at most 1024 bytes; this leaves room for `set <key> `.
const MAX_VALUE_BYTES: usize = 900;

/// Settings the window may change with `vpnctl set` (SRD `04` §4). All others are read-only.
const EDITABLE_KEYS: [&str; 7] = [
    "tunnel.kill_switch",
    "tunnel.udp_enabled",
    "tunnel.dns_servers",
    "tunnel.udp_silent_drop",
    "tunnel.rekey_interval_s",
    "logging.level",
    "logging.file",
];
/// Settings the window may only read.
const READ_ONLY_KEYS: [&str; 9] = [
    "server.ip",
    "server.tcp_port",
    "server.udp_port",
    "tunnel.tun_offload",
    "tunnel.udp_offload",
    "paths.client_key",
    "paths.known_hosts",
    "paths.control_socket",
    "paths.state_file",
];

/// Wakes the status loop so the window sees a change at once.
pub struct Refresh(pub Arc<Notify>);

/// Reads the client's status ([REQ-010]).
///
/// # Returns
/// The status.
///
/// # Errors
/// [`VpnctlError::NotRunning`] when no client runs, or any other vpnctl failure.
#[tauri::command]
pub async fn status() -> Result<Status, VpnctlError> {
    vpnctl::parse_status(&vpnctl::run(&["status"]).await?)
}

/// Writes a changed server address, then starts `vpn-client` as a child through pkexec
/// ([REQ-001]).
///
/// # Arguments
/// * `app` - The app.
/// * `server` - The server fields of the Status tab; `None` keeps the config file as it is.
/// * `debug_logging` - Start with `-v` (the Settings tab's startup option).
/// * `config` - The `-c` config file (also a Settings tab startup option).
///
/// # Returns
/// Nothing once the child is spawned; the window follows the start-up.
///
/// # Errors
/// [`VpnctlError::Refused`] for a bad field or config path, a failed or cancelled write
/// (`cancelled`), when the
/// client already runs, or when pkexec can't be started.
// Must be async: Tauri runs sync commands on the GTK main thread, where there is no Tokio
// runtime, and spawning the child there panics inside WebKit's callback and aborts the app.
#[tauri::command]
pub async fn connect(
    app: AppHandle,
    server: Option<Server>,
    debug_logging: bool,
    config: String,
) -> Result<(), VpnctlError> {
    conf::check_path(&config).await?;
    if let Some(server) = server {
        server.check()?;
        conf::write_server(&config, &server).await?;
    }
    app.state::<Client>().set_startup(debug_logging, config);
    crate::client::start(&app)
}

/// Reads the server address from the config file, for the Status tab.
///
/// # Arguments
/// * `config` - The config file chosen in the Settings tab.
///
/// # Returns
/// The IP and ports; empty fields for missing keys.
///
/// # Errors
/// [`VpnctlError::Refused`] when the path is malformed or the file can't be read.
#[tauri::command]
pub async fn read_server(config: String) -> Result<Server, VpnctlError> {
    conf::check_path(&config).await?;
    conf::read_server(&config).await
}

/// Lists the profiles in `/etc/vpnclient` for the profile menu (owner, 2026-12-18).
///
/// # Returns
/// The absolute paths of its `*.conf` files, sorted.
///
/// # Errors
/// [`VpnctlError::Refused`] when the folder can't be listed.
#[tauri::command]
pub async fn list_profiles() -> Result<Vec<String>, VpnctlError> {
    conf::list_profiles(conf::PROFILE_DIR).await
}

/// Stops the client ([REQ-006], [REQ-007]).
///
/// # Arguments
/// * `app` - The app.
///
/// # Returns
/// Nothing once the client accepted.
///
/// # Errors
/// The vpnctl failure, or a refused or cancelled forced stop.
#[tauri::command]
pub async fn disconnect(app: AppHandle) -> Result<(), VpnctlError> {
    crate::client::stop(&app).await
}

/// Gives the client's output since the GUI started (the Log tab).
///
/// # Arguments
/// * `client` - The child's state.
///
/// # Returns
/// Up to 1000 lines, oldest first.
// Tauri hands command arguments over by value.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn logs(client: State<'_, Client>) -> Vec<String> {
    client.log()
}

/// Answers the unknown-server question ([REQ-018], [REQ-019]).
///
/// # Arguments
/// * `accept` - `true` only after the user pressed "They match".
///
/// # Returns
/// Nothing once the client took the answer.
///
/// # Errors
/// [`VpnctlError::Refused`] with `no_pending_fingerprint` when the question is gone.
#[tauri::command]
pub async fn answer_fingerprint(accept: bool) -> Result<(), VpnctlError> {
    let answer = if accept { "accept" } else { "reject" };
    vpnctl::run(&["fingerprint", answer]).await.map(drop)
}

/// Reads one setting from the running client ([REQ-026]).
///
/// # Arguments
/// * `key` - A key from the settings lists above.
///
/// # Returns
/// The value.
///
/// # Errors
/// [`VpnctlError::Refused`] for an unknown key, or the vpnctl failure.
#[tauri::command]
pub async fn get_setting(key: String) -> Result<String, VpnctlError> {
    if !EDITABLE_KEYS.contains(&key.as_str()) && !READ_ONLY_KEYS.contains(&key.as_str()) {
        return Err(VpnctlError::Refused(format!("unknown setting {key}")));
    }
    vpnctl::parse_get(&vpnctl::run(&["get", &key]).await?, &key)
}

/// Changes one setting; the client checks the value ([REQ-027]–[REQ-029]).
///
/// # Arguments
/// * `key` - An editable key.
/// * `value` - The new value: no spaces, at most 900 bytes.
///
/// # Returns
/// Nothing once the client applied and saved it.
///
/// # Errors
/// [`VpnctlError::Refused`] for a read-only key, a bad value, or the client's refusal.
#[tauri::command]
pub async fn set_setting(key: String, value: String) -> Result<(), VpnctlError> {
    if !EDITABLE_KEYS.contains(&key.as_str()) {
        return Err(VpnctlError::Refused(format!("{key} can't be changed here")));
    }
    let value = value.trim();
    if value.len() > MAX_VALUE_BYTES || value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(VpnctlError::Refused(
            "the value must not contain spaces".to_owned(),
        ));
    }
    vpnctl::run(&["set", &key, value]).await.map(drop)
}

/// Opens the file picker for a bundle ([US-007]).
///
/// # Arguments
/// * `app` - The app, for the dialog.
///
/// # Returns
/// The chosen file's absolute path, or `None` when the user cancelled.
#[tauri::command]
pub async fn pick_bundle(app: AppHandle) -> Option<String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("useless-vpn bundle", &["bundle"])
            .blocking_pick_file()
    })
    .await
    .ok()
    .flatten()?;
    picked
        .into_path()
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
}

/// Installs a bundle with `pkexec vpnctl import` ([REQ-034]–[REQ-037]).
///
/// # Arguments
/// * `path` - The bundle file, absolute.
/// * `force` - Whether to replace an existing setup; only after the user confirmed.
///
/// # Returns
/// vpnctl's message, `imported <name> into <dir>`.
///
/// # Errors
/// [`VpnctlError::Refused`] with `cancelled` when the password dialog was dismissed, or with
/// vpnctl's reason (it contains `use --force` when a setup exists).
#[tauri::command]
pub async fn import_bundle(path: String, force: bool) -> Result<String, VpnctlError> {
    if !Path::new(&path).is_absolute() {
        return Err(VpnctlError::Refused(
            "the bundle path must be absolute".to_owned(),
        ));
    }
    let vpnctl_path = vpnctl::program().to_string_lossy().into_owned();
    let mut args = vec![vpnctl_path.as_str(), "import", path.as_str()];
    if force {
        args.push("--force");
    }
    match run_program(PKEXEC, &args, IMPORT_TIMEOUT).await {
        Err(ProgramError::Exit(code, _)) if PKEXEC_CANCELLED.contains(&code) => {
            Err(VpnctlError::Refused("cancelled".to_owned()))
        }
        other => other.map_err(VpnctlError::from),
    }
}

/// How a program other than vpnctl failed.
#[derive(Debug)]
pub enum ProgramError {
    /// It exited with this code and stderr text.
    Exit(i32, String),
    /// It couldn't start, was killed or timed out.
    Other(String),
}

impl From<ProgramError> for VpnctlError {
    /// Shows a program failure to the window as a refusal with the program's message.
    fn from(error: ProgramError) -> Self {
        match error {
            ProgramError::Exit(_, message) | ProgramError::Other(message) => Self::Refused(message),
        }
    }
}

/// Runs a program with arguments, never through a shell ([NFR-007]).
///
/// # Arguments
/// * `program` - Absolute path of the program.
/// * `args` - Its arguments.
/// * `timeout` - How long to wait.
///
/// # Returns
/// Its stdout when it exits with 0.
///
/// # Errors
/// [`ProgramError::Exit`] with the code and the first stderr line, or [`ProgramError::Other`].
pub async fn run_program(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<String, ProgramError> {
    let child = Command::new(PathBuf::from(program))
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(timeout, child)
        .await
        .map_err(|_| ProgramError::Other(format!("{program} timed out")))?
        .map_err(|error| ProgramError::Other(format!("can't run {program}: {error}")))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr.lines().next().unwrap_or_default().trim();
    let message = message
        .strip_prefix("vpnctl: ")
        .unwrap_or(message)
        .to_owned();
    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned()),
        Some(code) => Err(ProgramError::Exit(code, message)),
        None => Err(ProgramError::Other(format!("{program} was killed"))),
    }
}
