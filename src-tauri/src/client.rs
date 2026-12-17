//! Runs `vpn-client` as a child of the GUI, through `pkexec` because it needs root (G12). Keeps
//! its output as the log and remembers how its last run ended.

use std::collections::VecDeque;
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;

use crate::commands::{run_program, Refresh, PKEXEC, PKEXEC_CANCELLED};
use crate::vpnctl::{self, VpnctlError};

const VPN_CLIENT: &str = "/usr/local/bin/vpn-client";
const CLIENT_CONF: &str = "/etc/vpnclient/client.conf";
const KILL: &str = "/usr/bin/kill";
/// Window event carrying one line the client printed.
const EVENT_LOG: &str = "log_line";
/// Lines kept for the Log tab.
const MAX_LOG_LINES: usize = 1000;
/// Lines of the current run searched for the reason it stopped.
const MAX_RUN_LINES: usize = 30;
/// The client prefixes its own messages with its name.
const CLIENT_PREFIX: &str = "vpn-client: ";
/// The client's last message before it exits names the reason (core `supervisor.cpp`).
const STOPPED_PREFIX: &str = "stopped: ";
/// How long the forced stop may take, including the password dialog.
const KILL_TIMEOUT: Duration = Duration::from_secs(120);

/// How the last run ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Exit {
    /// The exit code, `None` when killed by a signal.
    pub code: Option<i32>,
    /// The user dismissed the password dialog, so the client never started.
    pub cancelled: bool,
    /// Why it stopped, from its last lines.
    pub reason: Option<String>,
}

impl Exit {
    /// Says whether the run ended in an error.
    ///
    /// # Returns
    /// `true` unless it exited with 0 or the password dialog was dismissed.
    pub fn failed(&self) -> bool {
        !self.cancelled && self.code != Some(0)
    }
}

/// What the GUI knows about its child, sent to the window in every report.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ChildState {
    /// A child started by this GUI is still running (or waiting for the password).
    pub running: bool,
    /// How the last run ended, until the next start.
    pub last_exit: Option<Exit>,
}

/// The child's state and output. One per app, kept in Tauri's state.
#[derive(Default)]
pub struct Client {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    pid: Option<u32>,
    last_exit: Option<Exit>,
    log: VecDeque<String>,
    run_lines: VecDeque<String>,
}

impl Client {
    /// Locks the state, also after a panic in another thread.
    ///
    /// # Returns
    /// The guard.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives the child's state for a report.
    ///
    /// # Returns
    /// Whether it runs and how the last run ended.
    pub fn state(&self) -> ChildState {
        let inner = self.lock();
        ChildState {
            running: inner.pid.is_some(),
            last_exit: inner.last_exit.clone(),
        }
    }

    /// Gives every kept log line, oldest first.
    ///
    /// # Returns
    /// Up to 1000 lines.
    pub fn log(&self) -> Vec<String> {
        self.lock().log.iter().cloned().collect()
    }

    /// Keeps one output line, dropping the oldest past the limits.
    ///
    /// # Arguments
    /// * `line` - The line.
    fn push_line(&self, line: &str) {
        let mut inner = self.lock();
        push_capped(&mut inner.log, line.to_owned(), MAX_LOG_LINES);
        push_capped(&mut inner.run_lines, line.to_owned(), MAX_RUN_LINES);
    }
}

/// Starts `pkexec vpn-client -c /etc/vpnclient/client.conf`. Returns at once; the password
/// dialog and the start-up happen while the window shows "Connecting…".
/// Must run inside the Tokio runtime (an async command or task), because it spawns a
/// `tokio::process` child.
///
/// # Arguments
/// * `app` - The app, holding the [`Client`] state.
///
/// # Returns
/// Nothing once the child is spawned.
///
/// # Errors
/// [`VpnctlError::Refused`] when this GUI's child already runs or pkexec can't be started.
pub fn start(app: &AppHandle) -> Result<(), VpnctlError> {
    let client = app.state::<Client>();
    let mut inner = client.lock();
    if inner.pid.is_some() {
        return Err(VpnctlError::Refused(
            "the client is already running".to_owned(),
        ));
    }
    let mut child = Command::new(PKEXEC)
        .args([VPN_CLIENT, "-c", CLIENT_CONF])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| VpnctlError::Refused(format!("can't run {PKEXEC}: {error}")))?;
    inner.pid = child.id();
    inner.last_exit = None;
    inner.run_lines.clear();
    push_capped(
        &mut inner.log,
        "── starting vpn-client ──".to_owned(),
        MAX_LOG_LINES,
    );
    drop(inner);

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    wake(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let out = tauri::async_runtime::spawn(follow_output(app.clone(), stdout));
        let err = tauri::async_runtime::spawn(follow_output(app.clone(), stderr));
        let status = child.wait().await;
        let _ = (out.await, err.await);
        let code = status.ok().and_then(|status| status.code());
        finish(&app, code);
    });
    Ok(())
}

/// Stops the client: `vpnctl disconnect`, or `pkexec kill -TERM` when this GUI's child runs
/// but its control socket isn't up ([REQ-006], [REQ-007]).
///
/// # Arguments
/// * `app` - The app.
///
/// # Returns
/// Nothing once the client accepted.
///
/// # Errors
/// The vpnctl failure, or [`VpnctlError::Refused`] when the forced stop fails or is cancelled.
pub async fn stop(app: &AppHandle) -> Result<(), VpnctlError> {
    let result = match vpnctl::run(&["disconnect"]).await {
        Err(VpnctlError::NotRunning) => {
            let pid = app.state::<Client>().lock().pid;
            match pid {
                Some(pid) => force_stop(pid).await,
                None => Err(VpnctlError::NotRunning),
            }
        }
        other => other.map(drop),
    };
    wake(app);
    result
}

/// Sends SIGTERM to the root-owned child, which needs the admin password.
///
/// # Arguments
/// * `pid` - The child's process ID (pkexec replaces itself with vpn-client).
///
/// # Returns
/// Nothing once `kill` succeeded.
///
/// # Errors
/// [`VpnctlError::Refused`] with `cancelled` or kill's message.
async fn force_stop(pid: u32) -> Result<(), VpnctlError> {
    let pid = pid.to_string();
    match run_program(PKEXEC, &[KILL, "-TERM", &pid], KILL_TIMEOUT).await {
        Err(crate::commands::ProgramError::Exit(code, _)) if PKEXEC_CANCELLED.contains(&code) => {
            Err(VpnctlError::Refused("cancelled".to_owned()))
        }
        other => other.map(drop).map_err(VpnctlError::from),
    }
}

/// Reads one output stream of the child line by line, keeping and forwarding each line.
///
/// # Arguments
/// * `app` - The app.
/// * `stream` - The child's stdout or stderr; `None` does nothing.
async fn follow_output(app: AppHandle, stream: Option<impl AsyncRead + Unpin>) {
    let Some(stream) = stream else {
        return;
    };
    let mut lines = BufReader::new(stream).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        app.state::<Client>().push_line(&line);
        if let Err(error) = app.emit(EVENT_LOG, &line) {
            eprintln!("can't send a log line to the window: {error}");
        }
    }
}

/// Records how the child ended and wakes the status loop.
///
/// # Arguments
/// * `app` - The app.
/// * `code` - The exit code, `None` when killed by a signal.
fn finish(app: &AppHandle, code: Option<i32>) {
    let client = app.state::<Client>();
    let mut inner = client.lock();
    let cancelled = code.is_some_and(|code| PKEXEC_CANCELLED.contains(&code));
    let reason = pick_reason(inner.run_lines.iter().map(String::as_str));
    let ending = match code {
        Some(code) => format!("── vpn-client exited with code {code} ──"),
        None => "── vpn-client was killed ──".to_owned(),
    };
    push_capped(&mut inner.log, ending, MAX_LOG_LINES);
    inner.pid = None;
    inner.last_exit = Some(Exit {
        code,
        cancelled,
        reason,
    });
    drop(inner);
    wake(app);
}

/// Wakes the status loop so the window sees a change at once.
///
/// # Arguments
/// * `app` - The app, holding the [`Refresh`] state.
fn wake(app: &AppHandle) {
    app.state::<Refresh>().0.notify_one();
}

/// Appends to a bounded list, dropping the oldest entry when it is full.
///
/// # Arguments
/// * `list` - The list.
/// * `line` - The new entry.
/// * `max` - The most entries kept.
fn push_capped(list: &mut VecDeque<String>, line: String, max: usize) {
    if list.len() >= max {
        list.pop_front();
    }
    list.push_back(line);
}

/// Picks the reason a run stopped from its last lines.
///
/// # Arguments
/// * `lines` - The run's output, oldest first.
///
/// # Returns
/// The text after the last `stopped: `, or else the last line, without the `vpn-client: `
/// prefix. `None` when there are no lines.
fn pick_reason<'a>(lines: impl DoubleEndedIterator<Item = &'a str> + Clone) -> Option<String> {
    let messages = lines
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| line.strip_prefix(CLIENT_PREFIX).unwrap_or(line));
    let stopped = messages
        .clone()
        .rev()
        .find_map(|line| line.split_once(STOPPED_PREFIX).map(|(_, reason)| reason));
    let last = messages.clone().next_back();
    stopped.or(last).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_prefers_stopped_line() {
        let lines = [
            "vpn-client: connecting to 203.0.113.10",
            "vpn-client: stopped: HOST KEY CHANGED: run ssh-keygen",
            "vpn-client: bye",
        ];
        assert_eq!(
            pick_reason(lines.into_iter()).as_deref(),
            Some("HOST KEY CHANGED: run ssh-keygen")
        );
    }

    #[test]
    fn reason_falls_back_to_last_line() {
        let lines = ["vpn-client: /etc/vpnclient/client.conf line 1 is not 'key = value'"];
        assert_eq!(
            pick_reason(lines.into_iter()).as_deref(),
            Some("/etc/vpnclient/client.conf line 1 is not 'key = value'")
        );
        assert_eq!(pick_reason([" "].into_iter()), None);
    }

    #[test]
    fn exit_failed() {
        let exit = |code, cancelled| Exit {
            code,
            cancelled,
            reason: None,
        };
        assert!(!exit(Some(0), false).failed());
        assert!(exit(Some(1), false).failed());
        assert!(exit(None, false).failed());
        assert!(!exit(Some(126), true).failed());
    }

    #[test]
    fn capped_list() {
        let mut list = VecDeque::new();
        for n in 0..5 {
            push_capped(&mut list, n.to_string(), 3);
        }
        assert_eq!(list, ["2", "3", "4"]);
    }
}
