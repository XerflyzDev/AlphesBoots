//! Pure Win32 system tray, global hotkey (`RegisterHotKey`), WASAPI active-audio
//! guard, power/shutdown handler, and hardened Named Pipe server for AlphesBoots.
//!
//! Designed to run with **zero GUI framework / zero WebView2** (~1.8 MB private RAM,
//! 0 MB VRAM, ~0% idle CPU), both inside the unified single-file `AlphesBoots.exe --tray`
//! mode and as the standalone `alphes-tray.exe` binary.

mod guards;
mod hotkey;
mod icons;
mod pipe_server;
mod single_instance;
mod state;
mod tray;
mod ui_launcher;

use std::sync::Arc;

use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

use crate::pipe_server::PipeServer;
use crate::single_instance::{SingleInstanceGuard, SingleInstanceResult};
use crate::state::AppState;

pub use single_instance::is_tray_already_running;
pub use ui_launcher::{focus_existing_ui_window, launch_or_focus_ui};

/// Runs the AlphesBoots pure Win32 tray controller, crash-recovery orchestrator,
/// global hotkey, and hardened Named Pipe server until clean exit.
///
/// Returns a process exit code (`0` on clean exit, non-zero on fatal startup failure).
/// When `open_ui_on_start` is `true`, launches/focuses the dashboard UI once the tray
/// and Named Pipe server are live (or immediately if another tray instance is already running).
pub fn run_tray(open_ui_on_start: bool) -> i32 {
    // Enable crisp Per-Monitor V2 HiDPI rendering for the native Win32 context menu.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // 1. Single-Instance Guard (`Local\AlphesBoots.Tray.SingleInstance`)
    let _single_instance = match SingleInstanceGuard::try_acquire() {
        Ok(SingleInstanceResult::Acquired(guard)) => guard,
        Ok(SingleInstanceResult::AlreadyRunning) => {
            if open_ui_on_start {
                let _ = ui_launcher::launch_or_focus_ui();
            }
            return 0;
        }
        Err(err) => {
            eprintln!("AlphesBoots tray failed to acquire single-instance mutex: {err}");
            return 1;
        }
    };

    // 2. Initialize Orchestrator & immediately recover any dirty journal from prior crash/BSOD
    let state = Arc::new(AppState::new());
    let _recovery = state.recover_on_startup();

    // 3. Start hardened Named Pipe server BEFORE opening UI
    let pipe_server = match PipeServer::start(Arc::clone(&state)) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("AlphesBoots tray failed to start Named Pipe server: {err}");
            state.shutdown_cleanup();
            return 1;
        }
    };

    // 4. Run pure Win32 tray window, RegisterHotKey, power observer, and shutdown handler.
    let tray_result = tray::run_tray_loop(Arc::clone(&state), move || {
        if open_ui_on_start {
            let _ = ui_launcher::launch_or_focus_ui();
        }
    });

    // 5. Clean teardown: stop pipe server and guarantee Boost is reverted before exit
    pipe_server.stop();
    state.shutdown_cleanup();

    if let Err(err) = tray_result {
        eprintln!("AlphesBoots tray exited with error: {err}");
        return 1;
    }

    0
}
