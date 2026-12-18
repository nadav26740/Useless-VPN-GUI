//! Keeps the window and the tray up to date: polls `vpnctl status` and follows `vpnctl watch`
//! (G9, G10).

use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{watch, Notify};

use crate::client::{ChildState, Client, Exit};
use crate::tray;
use crate::vpnctl::{self, Status, VpnctlError};

/// Window event carrying a [`Report`].
const EVENT_STATUS: &str = "status";
/// Window event carrying one line printed by `vpnctl watch`, such as `state RUNNING`.
const EVENT_LINE: &str = "vpn_event";
/// How often the status is read when nothing happens.
const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// Wait before `vpnctl watch` is started again after it ended.
const WATCH_RETRY: Duration = Duration::from_secs(2);

/// What the window and the tray show. `up` and `failed` are worked out here only, so the window
/// and the tray never disagree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// The client's status, while it runs.
    pub status: Option<Status>,
    /// Why there is no status.
    pub error: Option<VpnctlError>,
    /// The child this GUI started, and how its last run ended.
    pub child: ChildState,
    /// A client is up or starting: it answers, this GUI's child runs, or another `vpn-client`
    /// process runs. Disconnect is then the right action.
    pub up: bool,
    /// Nothing runs and the last run ended in an error.
    pub failed: bool,
}

impl Report {
    /// Builds a report and works out `up` and `failed`.
    ///
    /// # Arguments
    /// * `result` - The status, or why there is none.
    /// * `child` - The state of this GUI's child.
    ///
    /// # Returns
    /// The report.
    fn new(result: Result<Status, VpnctlError>, child: ChildState) -> Self {
        let (status, error) = match result {
            Ok(status) => (Some(status), None),
            Err(error) => (None, Some(error)),
        };
        let up = status.is_some() || child.running || child.other_pid.is_some();
        let failed = !up && child.last_exit.as_ref().is_some_and(Exit::failed);
        Self {
            status,
            error,
            child,
            up,
            failed,
        }
    }
}

/// Starts the status loop and the event loop.
///
/// # Arguments
/// * `app` - The app, to emit events and update the tray.
/// * `refresh` - Wakes the status loop early, after a command or an event.
pub fn start(app: &AppHandle, refresh: Arc<Notify>) {
    let (running_tx, running_rx) = watch::channel(false);
    tauri::async_runtime::spawn(status_loop(app.clone(), Arc::clone(&refresh), running_tx));
    tauri::async_runtime::spawn(watch_loop(app.clone(), refresh, running_rx));
}

/// Reads the status every 2 s, or sooner when woken, and publishes it.
///
/// # Arguments
/// * `app` - The app.
/// * `refresh` - Wakes the loop early.
/// * `running` - Tells the event loop whether a client runs.
async fn status_loop(app: AppHandle, refresh: Arc<Notify>, running: watch::Sender<bool>) {
    loop {
        let report = read_report(app.state::<Client>().state()).await;
        running.send_replace(report.status.is_some());
        tray::show(&app, &report);
        if let Err(error) = app.emit(EVENT_STATUS, &report) {
            eprintln!("can't send the status to the window: {error}");
        }
        tokio::select! {
            () = tokio::time::sleep(POLL_INTERVAL) => {}
            () = refresh.notified() => {}
        }
    }
}

/// Reads the client's status.
///
/// # Arguments
/// * `child` - The state of this GUI's child.
///
/// # Returns
/// The report.
async fn read_report(child: ChildState) -> Report {
    let result = vpnctl::run(&["status"])
        .await
        .and_then(|stdout| vpnctl::parse_status(&stdout));
    Report::new(result, child)
}

/// While a client runs, keeps one `vpnctl watch` child and sends each line to the window.
///
/// # Arguments
/// * `app` - The app.
/// * `refresh` - Woken after each line, so the status follows the event at once.
/// * `running` - Whether a client runs; the child is started only then.
async fn watch_loop(app: AppHandle, refresh: Arc<Notify>, mut running: watch::Receiver<bool>) {
    loop {
        if running.wait_for(|is_running| *is_running).await.is_err() {
            return;
        }
        follow_events(&app, &refresh).await;
        tokio::time::sleep(WATCH_RETRY).await;
    }
}

/// Runs `vpnctl watch` until it ends, sending each line to the window.
///
/// # Arguments
/// * `app` - The app.
/// * `refresh` - Woken after each line.
async fn follow_events(app: &AppHandle, refresh: &Notify) {
    let spawned = Command::new(vpnctl::program())
        .arg("watch")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn();
    let Some(stdout) = spawned.ok().and_then(|mut child| {
        let stdout = child.stdout.take();
        tauri::async_runtime::spawn(async move { child.wait().await });
        stdout
    }) else {
        return;
    };
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.starts_with("fingerprint ") {
            tray::show_window(app);
        }
        if let Err(error) = app.emit(EVENT_LINE, &line) {
            eprintln!("can't send an event to the window: {error}");
        }
        refresh.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_and_failed() {
        let exit = |code| Exit {
            code: Some(code),
            cancelled: false,
            reason: None,
        };
        let child = |running, last_exit, other_pid| ChildState {
            running,
            last_exit,
            other_pid,
        };
        let idle = Report::new(Err(VpnctlError::NotRunning), child(false, None, None));
        assert!(!idle.up && !idle.failed);
        let starting = Report::new(Err(VpnctlError::NoAccess), child(true, None, None));
        assert!(starting.up && !starting.failed);
        let elsewhere = Report::new(Err(VpnctlError::NoAccess), child(false, None, Some(7)));
        assert!(elsewhere.up);
        let failed = Report::new(
            Err(VpnctlError::NotRunning),
            child(false, Some(exit(1)), None),
        );
        assert!(!failed.up && failed.failed);
        let clean = Report::new(
            Err(VpnctlError::NotRunning),
            child(false, Some(exit(0)), None),
        );
        assert!(!clean.failed);
    }
}
