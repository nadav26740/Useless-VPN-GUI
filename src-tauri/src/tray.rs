//! The tray icon and its menu (SRD `04` §3).

use std::sync::{Arc, Mutex, PoisonError};

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};

use crate::client::{self, Client};
use crate::monitor::Report;
use crate::vpnctl::VpnctlError;

const MAIN_WINDOW: &str = "main";
/// Quit waits up to 10 s for the client to exit after Disconnect.
const QUIT_WAIT_STEPS: u32 = 50;
const QUIT_WAIT_STEP: std::time::Duration = std::time::Duration::from_millis(200);
const ICON_OFF: &[u8] = include_bytes!("../icons/tray/off.png");
const ICON_ON: &[u8] = include_bytes!("../icons/tray/on.png");
const ICON_BUSY: &[u8] = include_bytes!("../icons/tray/busy.png");
const ICON_ALERT: &[u8] = include_bytes!("../icons/tray/alert.png");

/// The tray parts that change with the client's state.
struct TrayParts {
    icon: TrayIcon,
    toggle: MenuItem<Wry>,
    /// Whether a client runs, so the toggle item knows what to do.
    running: Arc<Mutex<bool>>,
}

/// Builds the tray icon with its menu: Open, Connect or Disconnect, Quit ([REQ-041]).
///
/// # Arguments
/// * `app` - The app.
///
/// # Returns
/// Nothing; the tray is kept in the app's state.
///
/// # Errors
/// A Tauri error when the menu or icon can't be built.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open useless-vpn", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Connect", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &separator, &quit])?;
    let running = Arc::new(Mutex::new(false));
    let running_for_menu = Arc::clone(&running);
    let icon = TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(ICON_OFF)?)
        .tooltip("useless-vpn: disconnected")
        .menu(&menu)
        .on_menu_event(move |app, event| on_menu(app, &event, &running_for_menu))
        .build(app)?;
    app.manage(TrayParts {
        icon,
        toggle,
        running,
    });
    Ok(())
}

/// Handles a menu click.
///
/// # Arguments
/// * `app` - The app.
/// * `event` - Which item was clicked.
/// * `running` - Whether a client runs.
fn on_menu(app: &AppHandle, event: &MenuEvent, running: &Mutex<bool>) {
    match event.id().as_ref() {
        "open" => show_window(app),
        "toggle" => toggle_client(app, *running.lock().unwrap_or_else(PoisonError::into_inner)),
        "quit" => quit(app),
        _ => {}
    }
}

/// Connects or disconnects in the background, as the window's main button does.
///
/// # Arguments
/// * `app` - The app.
/// * `running` - Whether a client runs now.
fn toggle_client(app: &AppHandle, running: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = if running {
            client::stop(&app).await
        } else {
            client::start(&app)
        };
        if let Err(error) = result {
            eprintln!("tray: {error:?}");
            show_window(&app);
        }
    });
}

/// Quits the GUI. A client started by this GUI is stopped first: its output goes to this
/// process, so it must not outlive it (G17).
///
/// # Arguments
/// * `app` - The app.
fn quit(app: &AppHandle) {
    if !app.state::<Client>().state().running {
        app.exit(0);
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = client::stop(&app).await {
            eprintln!("can't stop the client before quitting: {error:?}");
            show_window(&app);
            return;
        }
        for _ in 0..QUIT_WAIT_STEPS {
            if !app.state::<Client>().state().running {
                break;
            }
            tokio::time::sleep(QUIT_WAIT_STEP).await;
        }
        app.exit(0);
    });
}

/// Shows the client's state in the tray icon, tooltip and menu ([REQ-013]).
///
/// # Arguments
/// * `app` - The app.
/// * `report` - The latest report.
pub fn show(app: &AppHandle, report: &Report) {
    let Some(parts) = app.try_state::<TrayParts>() else {
        return;
    };
    let (icon, tooltip) = match &report.status {
        Some(status) if status.state == "RUNNING" => match &status.transport {
            Some(transport) => (ICON_ON, format!("connected ({})", transport.to_uppercase())),
            None => (ICON_ON, "connected".to_owned()),
        },
        Some(status) if status.state == "RECONNECTING" => (ICON_BUSY, "reconnecting".to_owned()),
        Some(_) => (ICON_BUSY, "connecting".to_owned()),
        None if needs_attention(report) => (ICON_ALERT, "needs your attention".to_owned()),
        None if report.up => (ICON_BUSY, "connecting".to_owned()),
        None => (ICON_OFF, "disconnected".to_owned()),
    };
    *parts.running.lock().unwrap_or_else(PoisonError::into_inner) = report.up;
    let toggle_text = if report.up { "Disconnect" } else { "Connect" };
    let result = Image::from_bytes(icon)
        .and_then(|image| parts.icon.set_icon(Some(image)))
        .and_then(|()| {
            parts
                .icon
                .set_tooltip(Some(format!("useless-vpn: {tooltip}")))
        })
        .and_then(|()| parts.toggle.set_text(toggle_text));
    if let Err(error) = result {
        eprintln!("can't update the tray: {error}");
    }
}

/// Says whether the user must act: the last run failed, or vpnctl can't be used.
///
/// # Arguments
/// * `report` - The latest report.
///
/// # Returns
/// `true` unless the client simply isn't running.
fn needs_attention(report: &Report) -> bool {
    report.failed
        || report
            .error
            .as_ref()
            .is_some_and(|error| *error != VpnctlError::NotRunning)
}

/// Shows and focuses the main window.
///
/// # Arguments
/// * `app` - The app.
pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        if let Err(error) = window.show().and_then(|()| window.set_focus()) {
            eprintln!("can't show the window: {error}");
        }
    }
}
