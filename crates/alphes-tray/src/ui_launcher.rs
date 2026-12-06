use std::path::PathBuf;
use std::process::Command;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
};

struct WindowSearchState {
    self_pid: u32,
    found_hwnd: Option<HWND>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = &mut *(lparam.0 as *mut WindowSearchState);

    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == state.self_pid {
        return BOOL(1);
    }

    let mut buf = [0u16; 256];
    let len = GetWindowTextW(hwnd, &mut buf);
    if len <= 0 {
        return BOOL(1);
    }

    let title = String::from_utf16_lossy(&buf[..len as usize]);
    if title == "AlphesBoots" || title.starts_with("AlphesBoots —") || title.starts_with("AlphesBoots -") {
        state.found_hwnd = Some(hwnd);
        return BOOL(0); // Stop enumeration
    }

    BOOL(1)
}

/// Attempts to locate an already-open `AlphesBoots` dashboard window and bring
/// it to the foreground. Returns `true` if a window was found and focused.
pub fn focus_existing_ui_window() -> bool {
    let mut state = WindowSearchState {
        self_pid: unsafe { GetCurrentProcessId() },
        found_hwnd: None,
    };

    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM((&mut state as *mut WindowSearchState) as isize),
        );
    }

    if let Some(hwnd) = state.found_hwnd {
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        true
    } else {
        false
    }
}

/// Resolves sibling `alphes-ui.exe` next to `alphes-tray.exe`, with dev-workspace
/// fallbacks when launched from Cargo's `target/{debug,release}` directory.
pub fn locate_ui_executable() -> Option<PathBuf> {
    let current_exe = std::env::current_exe().ok()?;
    let exe_dir = current_exe.parent()?;

    // 1. Sibling binary in portable distribution folder (primary path)
    let sibling = exe_dir.join("alphes-ui.exe");
    if sibling.is_file() {
        return Some(sibling);
    }

    // 2. Development workspace fallback:
    //    <workspace>\target\{debug|release}\alphes-tray.exe
    //    -> <workspace>\apps\alphes-ui\src-tauri\target\{debug|release}\alphes-ui.exe
    if let Some(target_dir) = exe_dir.parent() {
        if let Some(workspace_root) = target_dir.parent() {
            let profile_name = exe_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("release");

            let same_profile = workspace_root
                .join("apps")
                .join("alphes-ui")
                .join("src-tauri")
                .join("target")
                .join(profile_name)
                .join("alphes-ui.exe");
            if same_profile.is_file() {
                return Some(same_profile);
            }

            let alt_profile = if profile_name == "debug" {
                "release"
            } else {
                "debug"
            };
            let alt_path = workspace_root
                .join("apps")
                .join("alphes-ui")
                .join("src-tauri")
                .join("target")
                .join(alt_profile)
                .join("alphes-ui.exe");
            if alt_path.is_file() {
                return Some(alt_path);
            }
        }
    }

    None
}

/// Focuses an existing `AlphesBoots` UI window if open; otherwise spawns sibling
/// `alphes-ui.exe` if present. Never fails fatally if the UI binary is absent.
pub fn open_or_focus_ui() -> bool {
    if focus_existing_ui_window() {
        return true;
    }

    if let Some(ui_path) = locate_ui_executable() {
        let mut cmd = Command::new(&ui_path);
        if let Some(parent) = ui_path.parent() {
            cmd.current_dir(parent);
        }
        return cmd.spawn().is_ok();
    }

    false
}
