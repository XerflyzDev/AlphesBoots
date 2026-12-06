use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
    if title == "AlphesBoots"
        || title.starts_with("AlphesBoots —")
        || title.starts_with("AlphesBoots -")
    {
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

fn is_standalone_tray_exe(exe_path: &Path) -> bool {
    exe_path
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case("alphes-tray.exe"))
        .unwrap_or(false)
}

/// Determines which executable and arguments should be spawned to open the dashboard UI:
/// - In single-file multi-mode (`AlphesBoots.exe --tray`, i.e., any exe name other than
///   `alphes-tray.exe`): re-spawns `current_exe` with `["--ui"]`.
/// - In standalone `alphes-tray.exe` mode: locates sibling `alphes-ui.exe` (with dev fallback).
fn resolve_ui_launch_target(current_exe: &Path) -> Option<(PathBuf, Vec<&'static str>)> {
    if !is_standalone_tray_exe(current_exe) {
        return Some((current_exe.to_path_buf(), vec!["--ui"]));
    }

    locate_sibling_ui_executable(current_exe).map(|path| (path, Vec::new()))
}

/// Resolves sibling `alphes-ui.exe` next to standalone `alphes-tray.exe`, with
/// dev-workspace fallbacks when launched from Cargo's `target/{debug,release}` directory.
fn locate_sibling_ui_executable(current_exe: &Path) -> Option<PathBuf> {
    let exe_dir = current_exe.parent()?;

    // 1. Sibling binary in portable distribution folder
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

/// Focuses an existing `AlphesBoots` UI window if open; otherwise spawns the UI:
/// - In unified single-file `AlphesBoots.exe` mode: spawns `current_exe() --ui`
///   detached with clean null stdio.
/// - In standalone `alphes-tray.exe` mode: spawns sibling `alphes-ui.exe` if present.
///
/// Never fails fatally if no UI executable is available.
pub fn launch_or_focus_ui() -> bool {
    if focus_existing_ui_window() {
        return true;
    }

    let Ok(current_exe) = std::env::current_exe() else {
        return false;
    };

    let Some((exe_path, args)) = resolve_ui_launch_target(&current_exe) else {
        return false;
    };

    let mut cmd = Command::new(&exe_path);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }

    cmd.spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_single_exe_resolves_to_self_with_ui_flag() {
        let path = PathBuf::from(r"C:\Tools\AlphesBoots.exe");
        let (target, args) =
            resolve_ui_launch_target(&path).expect("single exe should always resolve");
        assert_eq!(target, path);
        assert_eq!(args, vec!["--ui"]);
    }

    #[test]
    fn standalone_tray_exe_is_detected_case_insensitively() {
        assert!(is_standalone_tray_exe(Path::new(r"C:\app\alphes-tray.exe")));
        assert!(is_standalone_tray_exe(Path::new(r"C:\app\ALPHES-TRAY.EXE")));
        assert!(!is_standalone_tray_exe(Path::new(r"C:\app\AlphesBoots.exe")));
    }
}
