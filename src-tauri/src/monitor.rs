//! Keeps the window and the tray up to date: polls `vpnctl status` and follows `vpnctl watch`
//! (G9, G10).

use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{watch, Notify};

use crate::commands::UNIT;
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

/// What the window and the tray show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// The client's status, while it runs.
    pub status: Option<Status>,
    /// Why there is no status.
    pub error: Option<VpnctlError>,
    /// The unit's last run ended in an error (`systemctl is-failed`).
    pub unit_failed: bool,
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
        let report = read_report().await;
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

/// Reads the client's status, and whether its unit failed when it doesn't run.
///
/// # Returns
/// The report.
async fn read_report() -> Report {
    let result = match vpnctl::run(&["status"]).await {
        Ok(stdout) => vpnctl::parse_status(&stdout),
        Err(error) => Err(error),
    };
    match result {
        Ok(status) => Report {
            status: Some(status),
            error: None,
            unit_failed: false,
        },
        Err(error) => Report {
            unit_failed: error == VpnctlError::NotRunning && unit_failed().await,
            status: None,
            error: Some(error),
        },
    }
}

/// Asks systemd whether the client's last run failed.
///
/// # Returns
/// `true` when `systemctl is-failed` says so; `false` on any problem.
async fn unit_failed() -> bool {
    Command::new("/usr/bin/systemctl")
        .args(["is-failed", "--quiet", UNIT])
        .stdin(Stdio::null())
        .status()
        .await
        .is_ok_and(|status| status.success())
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
