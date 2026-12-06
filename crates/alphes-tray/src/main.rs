#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

struct LaunchArgs {
    background: bool,
    open_ui: bool,
}

impl LaunchArgs {
    fn from_env() -> Self {
        let mut background = false;
        let mut open_ui = false;

        for arg in std::env::args().skip(1) {
            match arg.as_str() {
                "--background" | "-b" => background = true,
                "--open-ui" | "--ui" => open_ui = true,
                _ => {}
            }
        }

        // Default direct double-click opens the dashboard automatically unless
        // `--background` was explicitly requested (without `--open-ui`).
        let should_open_ui = open_ui || !background;
        Self {
            background,
            open_ui: should_open_ui,
        }
    }
}

fn main() {
    // Enable crisp Per-Monitor V2 HiDPI rendering for the native Win32 context menu.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let args = LaunchArgs::from_env();

    // 1. Single-Instance Guard (`Local\AlphesBoots.Tray.SingleInstance`)
    let _single_instance = match SingleInstanceGuard::try_acquire() {
        Ok(SingleInstanceResult::Acquired(guard)) => guard,
        Ok(SingleInstanceResult::AlreadyRunning) => {
            if args.open_ui || !args.background {
                let _ = ui_launcher::open_or_focus_ui();
            }
            return;
        }
        Err(err) => {
            eprintln!("AlphesBoots tray failed to acquire single-instance mutex: {err}");
            return;
        }
    };

    // 2. Initialize Orchestrator & immediately recover any dirty journal from prior crash/BSOD
    let state = Arc::new(AppState::new());
    let _recovery = state.recover_on_startup();

    // 3. Start hardened Named Pipe server BEFORE opening sibling `alphes-ui.exe`
    let pipe_server = match PipeServer::start(Arc::clone(&state)) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("AlphesBoots tray failed to start Named Pipe server: {err}");
            state.shutdown_cleanup();
            return;
        }
    };

    // 4. Run pure Win32 tray window, RegisterHotKey, power observer, and shutdown handler.
    //    If launched directly (without `--background`), spawn sibling `alphes-ui.exe`
    //    once the tray and Named Pipe server are ready.
    let should_spawn_ui = args.open_ui;
    let tray_result = tray::run_tray_loop(Arc::clone(&state), move || {
        if should_spawn_ui {
            let _ = ui_launcher::open_or_focus_ui();
        }
    });

    // 5. Clean teardown: stop pipe server and guarantee Boost is reverted before exit
    pipe_server.stop();
    state.shutdown_cleanup();

    if let Err(err) = tray_result {
        eprintln!("AlphesBoots tray exited with error: {err}");
    }
}
