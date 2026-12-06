use std::collections::BTreeSet;

use alphes_ipc::SessionGuards;
use windows::core::Interface;
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_OK};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, AudioSessionStateActive, IAudioSessionControl2,
    IAudioSessionEnumerator, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId,
};

/// Collects Session 1+ interactive safety guards:
/// 1. Currently focused foreground window PID (`GetForegroundWindow` -> `GetWindowThreadProcessId`).
/// 2. All process IDs with active WASAPI audio sessions (`AudioSessionStateActive`)
///    across active render (speakers/headsets/comms) and capture (mic) endpoints so
///    Discord, Spotify, OBS, and browsers playing voice/music are never throttled.
///
/// Gracefully handles headless systems or missing/disabled audio devices without failing.
pub fn collect_session_guards() -> SessionGuards {
    let foreground_pid = get_foreground_pid();
    let active_audio_pids = collect_active_wasapi_pids();

    SessionGuards {
        foreground_pid,
        active_audio_pids,
    }
}

fn get_foreground_pid() -> Option<u32> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            Some(pid)
        } else {
            None
        }
    }
}

/// RAII COM apartment guard. Calls `CoUninitialize()` on drop ONLY if our
/// `CoInitializeEx` call succeeded (never on `RPC_E_CHANGED_MODE`, where the
/// thread already owns an STA apartment).
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn acquire_mta() -> Option<Self> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Some(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            // Thread already initialized COM in another apartment (e.g. STA).
            // WASAPI enumeration still succeeds; do not call CoUninitialize.
            Some(Self {
                should_uninit: false,
            })
        } else {
            None
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn collect_active_wasapi_pids() -> Vec<u32> {
    let Some(_com_guard) = ComGuard::acquire_mta() else {
        return Vec::new();
    };

    // Inner scope guarantees all COM interface pointers drop BEFORE `_com_guard`
    // calls `CoUninitialize()`.
    let pids = {
        let mut pids = BTreeSet::new();
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            (unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) })
        else {
            return Vec::new();
        };

        // Enumerate all active render endpoints (catches default speakers AND
        // separate headset/chat/Discord communication outputs).
        let mut enumerated_any_render = false;
        if let Ok(collection) =
            unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }
        {
            if let Ok(count) = unsafe { collection.GetCount() } {
                for idx in 0..count {
                    if let Ok(device) = unsafe { collection.Item(idx) } {
                        enumerated_any_render = true;
                        collect_active_sessions_from_device(&device, &mut pids);
                    }
                }
            }
        }

        // Fallback to default console render endpoint if endpoint enumeration yielded none.
        if !enumerated_any_render {
            if let Ok(default_device) =
                unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            {
                collect_active_sessions_from_device(&default_device, &mut pids);
            }
        }

        // Also inspect active capture endpoints (protects live microphone users
        // like Discord/OBS/Teams even during momentary render silence).
        if let Ok(collection) =
            unsafe { enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) }
        {
            if let Ok(count) = unsafe { collection.GetCount() } {
                for idx in 0..count {
                    if let Ok(device) = unsafe { collection.Item(idx) } {
                        collect_active_sessions_from_device(&device, &mut pids);
                    }
                }
            }
        }

        pids
    };

    pids.into_iter().collect()
}

fn collect_active_sessions_from_device(device: &IMMDevice, pids: &mut BTreeSet<u32>) {
    let Ok(session_manager): Result<IAudioSessionManager2, _> =
        (unsafe { device.Activate(CLSCTX_ALL, None) })
    else {
        return;
    };

    let Ok(session_enum): Result<IAudioSessionEnumerator, _> =
        (unsafe { session_manager.GetSessionEnumerator() })
    else {
        return;
    };

    let Ok(count) = (unsafe { session_enum.GetCount() }) else {
        return;
    };

    for idx in 0..count {
        let Ok(control) = (unsafe { session_enum.GetSession(idx) }) else {
            continue;
        };

        let Ok(state) = (unsafe { control.GetState() }) else {
            continue;
        };

        if state != AudioSessionStateActive {
            continue;
        }

        let Ok(control2): Result<IAudioSessionControl2, _> = control.cast() else {
            continue;
        };

        // Ignore generic Windows system sounds session
        if unsafe { control2.IsSystemSoundsSession() } == S_OK {
            continue;
        }

        if let Ok(pid) = unsafe { control2.GetProcessId() } {
            if pid != 0 {
                pids.insert(pid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_session_guards_runs_safely_without_zero_pids() {
        let guards = collect_session_guards();
        if let Some(fg) = guards.foreground_pid {
            assert_ne!(fg, 0);
        }
        assert!(guards.active_audio_pids.iter().all(|&pid| pid != 0));
    }
}
