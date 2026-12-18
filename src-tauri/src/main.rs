//! useless-vpn GUI: a small window and tray icon that control the VPN client through its CLI
//! (`vpnctl`, `pkexec`). See `SRD/docs/03-architecture.md`.

mod client;
mod commands;
mod conf;
mod monitor;
mod tray;
mod vpnctl;

use std::sync::Arc;

use tauri::{Manager, WindowEvent};
use tokio::sync::Notify;

/// Starts the GUI and runs it until the user quits from the tray.
///
/// # Errors
/// Prints the error and exits with code 1 when Tauri can't start.
fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let refresh = Arc::new(Notify::new());
            app.manage(commands::Refresh(Arc::clone(&refresh)));
            app.manage(client::Client::default());
            tray::install(app.handle())?;
            monitor::start(app.handle(), refresh);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    eprintln!("can't hide the window: {error}");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::connect,
            commands::disconnect,
            commands::answer_fingerprint,
            commands::get_setting,
            commands::set_setting,
            commands::logs,
            commands::read_server,
            commands::list_profiles,
            commands::pick_bundle,
            commands::import_bundle,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("useless-vpn: can't start: {error}");
        std::process::exit(1);
    }
}
