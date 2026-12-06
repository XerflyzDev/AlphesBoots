use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::{w, Error, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::System::Console::{
    SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT,
    CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
    HPOWERNOTIFY,
};
use windows::Win32::System::Shutdown::{
    ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy,
};
use windows::Win32::System::SystemServices::GUID_ACDC_POWER_SOURCE;
use windows::Win32::System::Threading::SetProcessShutdownParameters;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW,
    TrackPopupMenu, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT,
    DEVICE_NOTIFY_WINDOW_HANDLE, GWLP_USERDATA, MF_CHECKED, MF_SEPARATOR,
    MF_STRING, MF_UNCHECKED, MSG, PBT_APMPOWERSTATUSCHANGE,
    PBT_POWERSETTINGCHANGE, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WM_APP, WM_CONTEXTMENU, WM_DESTROY,
    WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE,
    WM_NCDESTROY, WM_NULL, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    WM_RBUTTONUP, WNDCLASSEXW, WS_OVERLAPPED,
};

use crate::hotkey::Win32Hotkey;
use crate::icons::TrayIcons;
use crate::state::{AppState, WM_APP_SHUTDOWN, WM_APP_SYNC_TRAY};
use crate::ui_launcher;

const TRAY_ICON_ID: u32 = 1;
const HOTKEY_ID_TOGGLE: i32 = 1;
const WM_APP_TRAY_ICON: u32 = WM_APP + 1;

const IDM_TOGGLE_BOOST: usize = 1001;
const IDM_OPEN_DASHBOARD: usize = 1002;
const IDM_PANIC_RESTORE: usize = 1003;
const IDM_EXIT: usize = 1004;

const UI_LAUNCH_DEBOUNCE: Duration = Duration::from_millis(550);

static CONSOLE_SHUTDOWN_HWND: AtomicIsize = AtomicIsize::new(0);
static SHUTDOWN_COMPLETE: AtomicBool = AtomicBool::new(false);

struct TrayContext {
    state: Arc<AppState>,
    icons: TrayIcons,
    taskbar_created_msg: u32,
    icon_added: bool,
    registered_hotkey: Option<String>,
    power_notify: Option<HPOWERNOTIFY>,
    last_ui_launch: Option<Instant>,
}

impl TrayContext {
    fn sync_tray_icon(&mut self, hwnd: HWND) {
        let (boost_active, _hotkey) = self.state.tray_visual_snapshot();
        let tooltip = if boost_active {
            "AlphesBoots — BOOST ON"
        } else {
            "AlphesBoots — Idle"
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY_ICON,
            hIcon: if boost_active {
                self.icons.active
            } else {
                self.icons.idle
            },
            ..Default::default()
        };
        write_wide_buf(&mut nid.szTip, tooltip);

        unsafe {
            let cmd = if self.icon_added { NIM_MODIFY } else { NIM_ADD };
            if Shell_NotifyIconW(cmd, &nid).as_bool() {
                self.icon_added = true;
            } else if self.icon_added {
                // Retry NIM_ADD in case explorer shell dropped the icon silently
                self.icon_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
            }
        }
    }

    fn remove_tray_icon(&mut self, hwnd: HWND) {
        if !self.icon_added {
            return;
        }
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.icon_added = false;
    }

    /// Registers or re-registers the global hotkey via Win32 `RegisterHotKey`
    /// (NEVER `WH_KEYBOARD_LL`). Must be called on the tray window's thread.
    fn sync_hotkey(&mut self, hwnd: HWND) {
        let (_boost_active, desired_spec) = self.state.tray_visual_snapshot();
        let parsed = Win32Hotkey::parse(&desired_spec)
            .unwrap_or_else(Win32Hotkey::default_toggle);

        if self.registered_hotkey.as_deref() == Some(parsed.display.as_str()) {
            return;
        }

        if self.registered_hotkey.is_some() {
            unsafe {
                let _ = UnregisterHotKey(hwnd, HOTKEY_ID_TOGGLE);
            }
            self.registered_hotkey = None;
        }

        unsafe {
            if RegisterHotKey(hwnd, HOTKEY_ID_TOGGLE, parsed.modifiers, parsed.vk).is_ok() {
                self.registered_hotkey = Some(parsed.display);
            }
        }
    }

    fn unregister_hotkey(&mut self, hwnd: HWND) {
        if self.registered_hotkey.take().is_some() {
            unsafe {
                let _ = UnregisterHotKey(hwnd, HOTKEY_ID_TOGGLE);
            }
        }
    }

    fn unregister_power_notify(&mut self) {
        if let Some(handle) = self.power_notify.take() {
            unsafe {
                let _ = UnregisterPowerSettingNotification(handle);
            }
        }
    }

    fn open_dashboard_debounced(&mut self) {
        let now = Instant::now();
        if let Some(prev) = self.last_ui_launch {
            if now.duration_since(prev) < UI_LAUNCH_DEBOUNCE {
                return;
            }
        }
        self.last_ui_launch = Some(now);
        let _ = ui_launcher::launch_or_focus_ui();
    }

    fn show_context_menu(&mut self, hwnd: HWND) {
        let (boost_active, hotkey_spec) = self.state.tray_visual_snapshot();
        let display_hotkey = Win32Hotkey::parse(&hotkey_spec)
            .map(|h| h.display)
            .unwrap_or(hotkey_spec);

        let toggle_label = format!("Toggle Boost ({display_hotkey})");
        let toggle_wide = to_wide_null(&toggle_label);
        let open_wide = to_wide_null("Open Dashboard");
        let panic_wide = to_wide_null("Restore All (Panic Reset)");
        let exit_wide = to_wide_null("Exit");

        unsafe {
            let Ok(hmenu) = CreatePopupMenu() else {
                return;
            };

            let toggle_flags = MF_STRING
                | if boost_active {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let _ = AppendMenuW(
                hmenu,
                toggle_flags,
                IDM_TOGGLE_BOOST,
                PCWSTR(toggle_wide.as_ptr()),
            );
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                IDM_OPEN_DASHBOARD,
                PCWSTR(open_wide.as_ptr()),
            );
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                IDM_PANIC_RESTORE,
                PCWSTR(panic_wide.as_ptr()),
            );
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                IDM_EXIT,
                PCWSTR(exit_wide.as_ptr()),
            );

            // Standard MSDN KB135788 idiom so clicking outside closes the popup cleanly
            let _ = SetForegroundWindow(hwnd);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let selected = TrackPopupMenu(
                hmenu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(hmenu);
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));

            match selected.0 as usize {
                IDM_TOGGLE_BOOST => {
                    let _ = self.state.toggle_boost(false);
                    self.sync_tray_icon(hwnd);
                }
                IDM_OPEN_DASHBOARD => {
                    self.open_dashboard_debounced();
                }
                IDM_PANIC_RESTORE => {
                    let _ = self.state.panic_restore();
                    self.sync_tray_icon(hwnd);
                }
                IDM_EXIT => {
                    self.perform_clean_exit(hwnd);
                }
                _ => {}
            }
        }
    }

    fn perform_clean_exit(&mut self, hwnd: HWND) {
        self.state.shutdown_cleanup();
        self.remove_tray_icon(hwnd);
        self.unregister_hotkey(hwnd);
        self.unregister_power_notify();
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Runs the pure Win32 tray window, global hotkey, power observer, shutdown handler,
/// and blocking message loop on the calling thread.
///
/// Calls `on_ready()` right after the hidden top-level window, tray icon, and hotkey
/// are initialized (before entering `GetMessageW`) so callers can launch `alphes-ui.exe`
/// or start services cleanly.
pub fn run_tray_loop<F>(state: Arc<AppState>, on_ready: F) -> Result<(), String>
where
    F: FnOnce(),
{
    SHUTDOWN_COMPLETE.store(false, Ordering::Release);

    let icons =
        TrayIcons::create().map_err(|e| format!("Failed to create Win32 tray icons: {e}"))?;

    unsafe {
        let _ = SetProcessShutdownParameters(0x280, 0);
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
    }

    let hmodule = unsafe { GetModuleHandleW(None) }
        .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
    let hinstance = HINSTANCE(hmodule.0);

    let class_name = w!("AlphesBootsTrayWindowClass");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinstance,
        lpszClassName: class_name,
        ..Default::default()
    };

    unsafe {
        if RegisterClassExW(&wc) == 0 {
            let err = Error::from_win32();
            // Ignore ERROR_CLASS_ALREADY_EXISTS if ever re-entered
            if err.code().0 != 0x8007_0582u32 as i32 {
                return Err(format!("RegisterClassExW failed: {err}"));
            }
        }
    }

    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

    let mut ctx = Box::new(TrayContext {
        state: Arc::clone(&state),
        icons,
        taskbar_created_msg,
        icon_added: false,
        registered_hotkey: None,
        power_notify: None,
        last_ui_launch: None,
    });

    // IMPORTANT: Must be a top-level hidden window (parent = None, NOT HWND_MESSAGE),
    // because HWND_MESSAGE windows never receive broadcast messages like
    // WM_QUERYENDSESSION, WM_ENDSESSION, WM_POWERBROADCAST, or TaskbarCreated!
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("AlphesBoots Tray Controller"),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            hinstance,
            Some((ctx.as_mut() as *mut TrayContext) as *const c_void),
        )
    }
    .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

    state.set_tray_hwnd(hwnd);
    CONSOLE_SHUTDOWN_HWND.store(hwnd.0 as isize, Ordering::Release);
    if state.is_shutdown_requested() {
        state.request_shutdown();
    }

    // Subscribe to Modern Standby / laptop AC-DC power source transitions
    unsafe {
        if let Ok(power_notify) = RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_ACDC_POWER_SOURCE,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        ) {
            ctx.power_notify = Some(power_notify);
        }
    }

    ctx.sync_tray_icon(hwnd);
    ctx.sync_hotkey(hwnd);

    // Notify caller that tray window + hotkey are live (e.g. spawn sibling alphes-ui.exe)
    on_ready();

    // Pure Win32 blocking message loop (~0% idle CPU, 0 MB VRAM)
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Final idempotent safety cleanup after loop exits
    CONSOLE_SHUTDOWN_HWND.store(0, Ordering::Release);
    state.clear_tray_hwnd();
    ctx.remove_tray_icon(hwnd);
    ctx.unregister_hotkey(hwnd);
    ctx.unregister_power_notify();
    state.shutdown_cleanup();
    SHUTDOWN_COMPLETE.store(true, Ordering::Release);

    unsafe {
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), false);
    }

    Ok(())
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    match ctrl_type {
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT
        | CTRL_SHUTDOWN_EVENT => {
            let raw_hwnd = CONSOLE_SHUTDOWN_HWND.load(Ordering::Acquire);
            if raw_hwnd != 0 {
                let _ = PostMessageW(
                    HWND(raw_hwnd as *mut c_void),
                    WM_APP_SHUTDOWN,
                    WPARAM(0),
                    LPARAM(0),
                );

                // Give the message loop a short bounded window to revert Boost cleanly
                for _ in 0..120 {
                    if SHUTDOWN_COMPLETE.load(Ordering::Acquire) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
            BOOL(1)
        }
        _ => BOOL(0),
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ctx_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;
    if ctx_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ctx = &mut *ctx_ptr;

    if msg == ctx.taskbar_created_msg && ctx.taskbar_created_msg != 0 {
        ctx.icon_added = false;
        ctx.sync_tray_icon(hwnd);
        return LRESULT(0);
    }

    match msg {
        WM_APP_TRAY_ICON => {
            let event = (lparam.0 as u32) & 0xFFFF;
            match event {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    ctx.open_dashboard_debounced();
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    ctx.show_context_menu(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_ID_TOGGLE {
                // Play optional gentle MessageBeep cue when toggled via global hotkey
                let _ = ctx.state.toggle_boost(true);
                ctx.sync_tray_icon(hwnd);
            }
            LRESULT(0)
        }
        WM_APP_SYNC_TRAY => {
            ctx.sync_tray_icon(hwnd);
            ctx.sync_hotkey(hwnd);
            LRESULT(0)
        }
        WM_APP_SHUTDOWN => {
            ctx.perform_clean_exit(hwnd);
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            let power_event = wparam.0 as u32;
            if power_event == PBT_APMPOWERSTATUSCHANGE
                || power_event == PBT_POWERSETTINGCHANGE
            {
                ctx.state.on_power_source_changed();
                ctx.sync_tray_icon(hwnd);
            }
            LRESULT(1)
        }
        WM_QUERYENDSESSION => {
            // Cleanly revert Boost ON -> OFF before Windows shuts down or logs off
            if ctx.state.is_boost_active() {
                let _ = ShutdownBlockReasonCreate(
                    hwnd,
                    w!("AlphesBoots is restoring Windows power and background settings..."),
                );
                ctx.state.shutdown_cleanup();
                ctx.sync_tray_icon(hwnd);
                let _ = ShutdownBlockReasonDestroy(hwnd);
            }
            // Return TRUE to allow Windows shutdown/logoff to proceed
            LRESULT(1)
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                // Idempotent safety net if session is ending now
                ctx.state.shutdown_cleanup();
                ctx.remove_tray_icon(hwnd);
                ctx.unregister_hotkey(hwnd);
                ctx.unregister_power_notify();
                SHUTDOWN_COMPLETE.store(true, Ordering::Release);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            ctx.remove_tray_icon(hwnd);
            ctx.unregister_hotkey(hwnd);
            ctx.unregister_power_notify();
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn write_wide_buf(dest: &mut [u16], text: &str) {
    dest.fill(0);
    if dest.is_empty() {
        return;
    }
    let max_chars = dest.len() - 1;
    for (slot, unit) in dest[..max_chars].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}
