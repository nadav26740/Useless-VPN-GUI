//! Generates the Tauri context and one permission per app command, so the capability file lists
//! exactly what the window may call (SRD NFR-009).

/// The app commands. Keep in step with `generate_handler!` in `src/main.rs`.
const COMMANDS: &[&str] = &[
    "status",
    "connect",
    "disconnect",
    "answer_fingerprint",
    "get_setting",
    "set_setting",
    "logs",
    "read_server",
    "list_profiles",
    "pick_bundle",
    "import_bundle",
];

/// Runs the Tauri build step with the app's command list.
///
/// # Errors
/// Stops the build with Tauri's message when the config or capabilities are invalid.
fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    if let Err(error) = tauri_build::try_build(attributes) {
        eprintln!("tauri build failed: {error:#}");
        std::process::exit(1);
    }
}
