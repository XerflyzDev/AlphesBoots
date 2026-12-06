#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Single-file multi-mode entrypoint for `AlphesBoots.exe`:
/// - `--tray`: Runs ONLY the pure Win32 System Tray + Named Pipe daemon (~2 MB RAM, 0 MB VRAM)
///             without ever initializing Tauri or WebView2.
/// - `--ui`:   Focuses an existing `AlphesBoots` window if open; otherwise runs the ephemeral
///             Tauri v2 dashboard (exiting WebView2 completely on window close -> 0 MB VRAM).
/// - Default (no args): Ensures `--tray` is running in the background, focuses any existing
///             dashboard window, or opens a fresh ephemeral Tauri v2 dashboard.
fn main() {
    let mut is_tray_mode = false;
    let mut is_ui_mode = false;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--tray" | "--background" => is_tray_mode = true,
            "--ui" => is_ui_mode = true,
            _ => {}
        }
    }

    if is_tray_mode {
        // CRITICAL: Never initialize Tauri or WebView2 in tray mode (0 MB VRAM, ~2 MB RAM).
        std::process::exit(alphes_tray::run_tray(false));
    }

    if is_ui_mode {
        if alphes_tray::focus_existing_ui_window() {
            std::process::exit(0);
        }
        alphes_ui_lib::run();
        return;
    }

    // Default user double-click on AlphesBoots.exe:
    // 1. Ensure background `--tray` daemon is running (detached, CREATE_NO_WINDOW).
    if !alphes_tray::is_tray_already_running() {
        let _ = alphes_ui_lib::spawn_self_tray();
    }

    // 2. If dashboard window is already open, focus it and exit cleanly (no duplicates).
    if alphes_tray::focus_existing_ui_window() {
        std::process::exit(0);
    }

    // 3. Otherwise launch the ephemeral Tauri v2 UI (connects over Named Pipe to `--tray`).
    alphes_ui_lib::run();
}
