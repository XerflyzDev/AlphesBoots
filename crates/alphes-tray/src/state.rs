use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;

use alphes_core::Orchestrator;
use alphes_ipc::{
    BoostState, BoostStatus, IpcRequest, IpcResponse, RecoveryInfo,
    PROTOCOL_VERSION,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, MB_ICONASTERISK, MB_OK, WM_APP,
};

/// Custom window message: sync tray icon, tooltip, and registered hotkey on the UI thread.
pub const WM_APP_SYNC_TRAY: u32 = WM_APP + 10;
/// Custom window message: cleanly revert boost and exit the tray message loop.
pub const WM_APP_SHUTDOWN: u32 = WM_APP + 11;

/// Shared application state accessed by both the Win32 tray thread and the
/// Named Pipe server worker threads.
pub struct AppState {
    orchestrator: Mutex<Orchestrator>,
    tray_hwnd: AtomicIsize,
    shutdown_requested: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            orchestrator: Mutex::new(Orchestrator::new()),
            tray_hwnd: AtomicIsize::new(0),
            shutdown_requested: AtomicBool::new(false),
        }
    }

    pub fn set_tray_hwnd(&self, hwnd: HWND) {
        self.tray_hwnd.store(hwnd.0 as isize, Ordering::Release);
    }

    pub fn clear_tray_hwnd(&self) {
        self.tray_hwnd.store(0, Ordering::Release);
    }

    fn post_to_tray(&self, msg: u32) {
        let raw = self.tray_hwnd.load(Ordering::Acquire);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(raw as *mut core::ffi::c_void),
                    msg,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn notify_tray_sync(&self) {
        self.post_to_tray(WM_APP_SYNC_TRAY);
    }

    pub fn request_shutdown(&self) {
        self.shutdown_requested.store(true, Ordering::Release);
        self.post_to_tray(WM_APP_SHUTDOWN);
    }

    pub fn is_shutdown_requested(&self) -> bool {
        self.shutdown_requested.load(Ordering::Acquire)
    }

    pub fn recover_on_startup(&self) -> RecoveryInfo {
        let mut orch = self.lock_orch();
        orch.recover_on_startup()
    }

    pub fn is_boost_active(&self) -> bool {
        let orch = self.lock_orch();
        orch.is_boost_active()
    }

    pub fn tray_visual_snapshot(&self) -> (bool, String) {
        let orch = self.lock_orch();
        (orch.is_boost_active(), orch.config().hotkey.clone())
    }

    pub fn status(&self) -> BoostStatus {
        let orch = self.lock_orch();
        orch.status()
    }

    /// Toggles Boost ON/OFF using live Session 1+ interactive guards collected
    /// outside the orchestrator lock. Optionally plays a gentle `MessageBeep` cue.
    pub fn toggle_boost(&self, play_audio_cue: bool) -> BoostStatus {
        let guards = crate::guards::collect_session_guards();
        let (status, sound_cue_enabled) = {
            let mut orch = self.lock_orch();
            let status = orch.toggle_boost(guards);
            let cue = orch.config().sound_cue;
            (status, cue)
        };

        self.notify_tray_sync();

        if play_audio_cue && sound_cue_enabled {
            play_toggle_beep(status.boost_active);
        }

        status
    }

    pub fn apply_boost(&self) -> BoostStatus {
        let guards = crate::guards::collect_session_guards();
        let status = {
            let mut orch = self.lock_orch();
            orch.apply_boost(guards)
        };
        self.notify_tray_sync();
        status
    }

    pub fn revert_boost(&self) -> BoostStatus {
        let status = {
            let mut orch = self.lock_orch();
            orch.revert_boost()
        };
        self.notify_tray_sync();
        status
    }

    pub fn panic_restore(&self) -> BoostStatus {
        let status = {
            let mut orch = self.lock_orch();
            orch.panic_restore()
        };
        self.notify_tray_sync();
        status
    }

    pub fn on_power_source_changed(&self) {
        {
            let mut orch = self.lock_orch();
            orch.on_power_source_changed();
        }
        self.notify_tray_sync();
    }

    /// Idempotent shutdown/logoff cleanup: guarantees Boost ON -> OFF revert
    /// before tray exits or Windows shuts down.
    pub fn shutdown_cleanup(&self) {
        let mut orch = self.lock_orch();
        if orch.is_boost_active() || orch.state() != BoostState::Off {
            let _ = orch.revert_boost();
        }
    }

    /// Handles a single JSON-RPC request from `alphes-ui.exe`.
    pub fn handle_ipc_request(&self, request: IpcRequest) -> IpcResponse {
        match request {
            IpcRequest::Ping => IpcResponse::Pong {
                protocol_version: PROTOCOL_VERSION,
                tray_pid: std::process::id(),
            },
            IpcRequest::GetStatus => IpcResponse::Status {
                status: self.status(),
            },
            IpcRequest::ToggleBoost => IpcResponse::Status {
                status: self.toggle_boost(false),
            },
            IpcRequest::ApplyBoost => IpcResponse::Status {
                status: self.apply_boost(),
            },
            IpcRequest::RevertBoost => IpcResponse::Status {
                status: self.revert_boost(),
            },
            IpcRequest::PanicRestore => IpcResponse::Status {
                status: self.panic_restore(),
            },
            IpcRequest::UpdateConfig { config } => {
                let result = {
                    let mut orch = self.lock_orch();
                    orch.update_config(config)
                };
                match result {
                    Ok(status) => {
                        self.notify_tray_sync();
                        IpcResponse::Status { status }
                    }
                    Err(err) => IpcResponse::Error {
                        code: "config_update_failed".to_string(),
                        message: err.to_string(),
                    },
                }
            }
            IpcRequest::RunAdvisor => {
                let (hardware, items, generated_at_unix_ms) = {
                    let orch = self.lock_orch();
                    orch.run_advisor()
                };
                IpcResponse::AdvisorReport {
                    hardware,
                    items,
                    generated_at_unix_ms,
                }
            }
            IpcRequest::ShutdownTray => {
                self.request_shutdown();
                IpcResponse::Ack {
                    message: "AlphesBoots tray shutdown initiated".to_string(),
                }
            }
        }
    }

    fn lock_orch(&self) -> std::sync::MutexGuard<'_, Orchestrator> {
        self.orchestrator
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn play_toggle_beep(boost_active: bool) {
    unsafe {
        let style = if boost_active { MB_ICONASTERISK } else { MB_OK };
        let _ = MessageBeep(style);
    }
}
