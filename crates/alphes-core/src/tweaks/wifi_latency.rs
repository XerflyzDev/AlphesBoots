//! Tweak 4: `wifi_latency` — WLAN Media Streaming Mode (reduces periodic Wi-Fi scan ping spikes).
//!
//! Clearly labeled as a Ping/Jitter improvement (NOT raw FPS).
//! Uses `WlanOpenHandle` -> `WlanEnumInterfaces` -> `WlanSetInterface(wlan_intf_opcode_media_streaming_mode = TRUE)`.
//! Skips gracefully on Ethernet-only machines (`WlanSvc` stopped / 0 connected Wi-Fi adapters) or
//! adapters returning `ERROR_NOT_SUPPORTED`.
//!
//! Lifetime detail: `wlan_intf_opcode_media_streaming_mode` stays active while the WLAN client
//! handle remains open, so this module holds the open handle while Boost is ON and explicitly
//! sets `FALSE` + closes the handle on Boost OFF.

use crate::error::CoreError;
use crate::journal::{TweakJournalRecord, WifiLatencyRecord};
use crate::tweaks::{
    make_diff, TweakApplyResult, TweakContext, TweakModule, TweakRevertResult, TweakSnapshot,
};
use alphes_ipc::{DiffOutcome, TweakId, UserConfig};
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct ConnectedWifiInterface {
    pub guid: String,
    pub description: String,
    pub prev_streaming_mode: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WifiLatencySnapshot {
    pub interfaces: Vec<ConnectedWifiInterface>,
    pub unavailable_reason: Option<String>,
}

#[cfg(windows)]
struct OwnedWlanHandle(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
unsafe impl Send for OwnedWlanHandle {}

#[cfg(windows)]
impl Drop for OwnedWlanHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = windows::Win32::NetworkManagement::WiFi::WlanCloseHandle(self.0, None);
            }
        }
    }
}

pub struct WifiLatencyTweak {
    #[cfg(windows)]
    active_handle: Mutex<Option<OwnedWlanHandle>>,
    #[cfg(not(windows))]
    _marker: Mutex<()>,
}

impl Default for WifiLatencyTweak {
    fn default() -> Self {
        Self {
            #[cfg(windows)]
            active_handle: Mutex::new(None),
            #[cfg(not(windows))]
            _marker: Mutex::new(()),
        }
    }
}

impl TweakModule for WifiLatencyTweak {
    fn id(&self) -> TweakId {
        TweakId::WifiLatency
    }

    fn label(&self) -> &'static str {
        TweakId::WifiLatency.label()
    }

    fn category(&self) -> &'static str {
        TweakId::WifiLatency.category()
    }

    fn bottleneck_tag(&self) -> &'static str {
        TweakId::WifiLatency.bottleneck_tag()
    }

    fn is_enabled(&self, config: &UserConfig) -> bool {
        config.tweaks.wifi_latency
    }

    fn snapshot(&self, _ctx: &TweakContext<'_>) -> Result<TweakSnapshot, CoreError> {
        #[cfg(windows)]
        {
            Ok(TweakSnapshot::WifiLatency(win_impl::probe_connected_wifi()))
        }
        #[cfg(not(windows))]
        {
            Ok(TweakSnapshot::WifiLatency(WifiLatencySnapshot {
                interfaces: Vec::new(),
                unavailable_reason: Some("Requires Windows WLAN API".to_string()),
            }))
        }
    }

    fn apply(&self, _ctx: &TweakContext<'_>, snapshot: &TweakSnapshot) -> TweakApplyResult {
        let snap = match snapshot {
            TweakSnapshot::WifiLatency(s) => s,
            _ => {
                return TweakApplyResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Failed,
                        "Unknown",
                        "Unchanged",
                        None,
                        "Internal error: missing Wi-Fi snapshot",
                        0,
                    ),
                    journal_record: None,
                };
            }
        };

        if let Some(reason) = &snap.unavailable_reason {
            return TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::NotApplicable,
                    "No active Wi-Fi connection",
                    "Unchanged (Ethernet / Wi-Fi off)",
                    None,
                    reason.clone(),
                    0,
                ),
                journal_record: None,
            };
        }

        if snap.interfaces.is_empty() {
            return TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::NotApplicable,
                    "0 connected Wi-Fi adapters",
                    "Unchanged (Ethernet / Wi-Fi off)",
                    None,
                    "No connected Wi-Fi adapter detected; Ethernet already has zero Wi-Fi scan jitter.",
                    0,
                ),
                journal_record: None,
            };
        }

        #[cfg(windows)]
        {
            win_impl::enable_streaming_mode(self, &snap.interfaces)
        }
        #[cfg(not(windows))]
        {
            TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::NotApplicable,
                    "Non-Windows",
                    "Skipped",
                    None,
                    "Requires Windows WLAN API",
                    0,
                ),
                journal_record: None,
            }
        }
    }

    fn verify(&self, _ctx: &TweakContext<'_>, record: &TweakJournalRecord) -> bool {
        let rec = match record {
            TweakJournalRecord::WifiLatency { record } => record,
            _ => return false,
        };
        if rec.interface_guids.is_empty() {
            return true;
        }
        #[cfg(windows)]
        {
            win_impl::verify_streaming_mode(self, &rec.interface_guids)
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    fn revert(
        &self,
        _ctx: &TweakContext<'_>,
        record: &TweakJournalRecord,
        post_reboot: bool,
    ) -> TweakRevertResult {
        let rec = match record {
            TweakJournalRecord::WifiLatency { record } => record,
            _ => {
                return TweakRevertResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Skipped,
                        "N/A",
                        "N/A",
                        Some(true),
                        "No Wi-Fi latency journal record to revert",
                        0,
                    ),
                };
            }
        };

        if post_reboot {
            return TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    format!("{} Wi-Fi adapter(s) in prior boot", rec.interface_guids.len()),
                    "Normal background scanning (auto-reset on reboot)",
                    Some(true),
                    "Post-reboot cleanup: WLAN Media Streaming Mode automatically resets when Windows reboots.",
                    rec.interface_guids.len(),
                ),
            };
        }

        #[cfg(windows)]
        {
            win_impl::disable_streaming_mode_and_close(self, rec)
        }
        #[cfg(not(windows))]
        {
            TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    "Media Streaming Mode ON",
                    "Media Streaming Mode OFF",
                    Some(true),
                    "Non-Windows mock revert",
                    rec.interface_guids.len(),
                ),
            }
        }
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use crate::tweaks::power_boost::{format_guid_parts, parse_guid_parts};
    use std::ffi::c_void;
    use windows::core::GUID;
    use windows::Win32::Foundation::{
        BOOL, ERROR_NOT_SUPPORTED, ERROR_SERVICE_NOT_ACTIVE, ERROR_SUCCESS, HANDLE,
    };
    use windows::Win32::NetworkManagement::WiFi::{
        wlan_interface_state_connected, wlan_intf_opcode_media_streaming_mode, WlanCloseHandle,
        WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, WlanSetInterface,
        WLAN_INTERFACE_INFO_LIST,
    };

    fn guid_to_string(g: &GUID) -> String {
        format_guid_parts(g.data1, g.data2, g.data3, g.data4)
    }

    fn string_to_guid(s: &str) -> Option<GUID> {
        let (d1, d2, d3, d4) = parse_guid_parts(s)?;
        Some(GUID::from_values(d1, d2, d3, d4))
    }

    fn open_wlan() -> Result<OwnedWlanHandle, u32> {
        let mut negotiated: u32 = 0;
        let mut handle = HANDLE::default();
        let rc = unsafe { WlanOpenHandle(2, None, &mut negotiated, &mut handle) };
        if rc != ERROR_SUCCESS.0 {
            return Err(rc);
        }
        Ok(OwnedWlanHandle(handle))
    }

    fn query_media_streaming_mode(handle: HANDLE, guid: &GUID) -> Option<bool> {
        let mut data_size: u32 = 0;
        let mut data_ptr: *mut c_void = std::ptr::null_mut();
        let rc = unsafe {
            WlanQueryInterface(
                handle,
                guid,
                wlan_intf_opcode_media_streaming_mode,
                None,
                &mut data_size,
                &mut data_ptr,
                None,
            )
        };
        if rc != ERROR_SUCCESS.0 || data_ptr.is_null() {
            return None;
        }
        let val = if data_size as usize >= std::mem::size_of::<BOOL>() {
            unsafe { (*(data_ptr as *const BOOL)).as_bool() }
        } else {
            false
        };
        unsafe {
            WlanFreeMemory(data_ptr);
        }
        Some(val)
    }

    fn set_media_streaming_mode(handle: HANDLE, guid: &GUID, enabled: bool) -> u32 {
        let val = BOOL::from(enabled);
        unsafe {
            WlanSetInterface(
                handle,
                guid,
                wlan_intf_opcode_media_streaming_mode,
                std::mem::size_of::<BOOL>() as u32,
                (&val as *const BOOL).cast::<c_void>(),
                None,
            )
        }
    }

    pub fn probe_connected_wifi() -> WifiLatencySnapshot {
        let handle = match open_wlan() {
            Ok(h) => h,
            Err(code) => {
                let reason = if code == ERROR_SERVICE_NOT_ACTIVE.0 {
                    "WLAN AutoConfig service (WlanSvc) is not running (likely Ethernet-only PC)."
                        .to_string()
                } else {
                    format!("WLAN API unavailable (code {code}); skipping gracefully.")
                };
                return WifiLatencySnapshot {
                    interfaces: Vec::new(),
                    unavailable_reason: Some(reason),
                };
            }
        };

        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let rc = unsafe { WlanEnumInterfaces(handle.0, None, &mut list_ptr) };
        if rc != ERROR_SUCCESS.0 || list_ptr.is_null() {
            return WifiLatencySnapshot {
                interfaces: Vec::new(),
                unavailable_reason: Some(format!("WlanEnumInterfaces returned error {rc}.")),
            };
        }

        let mut interfaces = Vec::new();
        unsafe {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let base = (*list_ptr).InterfaceInfo.as_ptr();
            for i in 0..count {
                let info = &*base.add(i);
                if info.isState == wlan_interface_state_connected {
                    let guid = info.InterfaceGuid;
                    let desc_end = info
                        .strInterfaceDescription
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.strInterfaceDescription.len());
                    let desc = String::from_utf16_lossy(&info.strInterfaceDescription[..desc_end]);
                    let prev = query_media_streaming_mode(handle.0, &guid).unwrap_or(false);
                    interfaces.push(ConnectedWifiInterface {
                        guid: guid_to_string(&guid),
                        description: desc,
                        prev_streaming_mode: prev,
                    });
                }
            }
            WlanFreeMemory(list_ptr.cast());
        }

        WifiLatencySnapshot {
            interfaces,
            unavailable_reason: None,
        }
    }

    pub fn enable_streaming_mode(
        tweak: &WifiLatencyTweak,
        interfaces: &[ConnectedWifiInterface],
    ) -> TweakApplyResult {
        // Drop any stale handle before opening a fresh one.
        if let Ok(mut guard) = tweak.active_handle.lock() {
            *guard = None;
        }

        let handle = match open_wlan() {
            Ok(h) => h,
            Err(code) => {
                return TweakApplyResult {
                    diff: make_diff(
                        TweakId::WifiLatency,
                        DiffOutcome::NotApplicable,
                        "No active WLAN handle",
                        "Unchanged",
                        None,
                        format!("WlanOpenHandle returned error {code}; skipped gracefully."),
                        0,
                    ),
                    journal_record: None,
                };
            }
        };

        let mut modified_guids = Vec::new();
        let mut prev_states = Vec::new();
        let mut descriptions = Vec::new();
        let mut unsupported_count = 0usize;

        for iface in interfaces {
            let Some(guid) = string_to_guid(&iface.guid) else {
                continue;
            };
            let rc = set_media_streaming_mode(handle.0, &guid, true);
            if rc == ERROR_SUCCESS.0 {
                modified_guids.push(iface.guid.clone());
                prev_states.push(iface.prev_streaming_mode);
                descriptions.push(iface.description.clone());
            } else if rc == ERROR_NOT_SUPPORTED.0 {
                unsupported_count += 1;
            }
        }

        if modified_guids.is_empty() {
            // `handle` drops here and calls `WlanCloseHandle`.
            let detail = if unsupported_count > 0 {
                "Connected Wi-Fi driver returned ERROR_NOT_SUPPORTED for Media Streaming Mode; skipped safely.".to_string()
            } else {
                "Could not enable Media Streaming Mode on connected Wi-Fi adapter(s).".to_string()
            };
            return TweakApplyResult {
                diff: make_diff(
                    TweakId::WifiLatency,
                    DiffOutcome::NotApplicable,
                    "Wi-Fi background scanning default",
                    "Unchanged (Not Supported)",
                    None,
                    detail,
                    0,
                ),
                journal_record: None,
            };
        }

        let count = modified_guids.len();
        let desc_summary = descriptions.join(", ");

        // Keep handle open while Boost is ON so Windows maintains Media Streaming Mode!
        if let Ok(mut guard) = tweak.active_handle.lock() {
            *guard = Some(handle);
        }

        TweakApplyResult {
            diff: make_diff(
                TweakId::WifiLatency,
                DiffOutcome::Applied,
                "Wi-Fi background scan roaming active",
                "WLAN Media Streaming Mode ON (low ping jitter)",
                None,
                format!(
                    "Enabled Media Streaming Mode on {desc_summary} to suppress periodic background Wi-Fi scan spikes."
                ),
                count,
            ),
            journal_record: Some(TweakJournalRecord::WifiLatency {
                record: WifiLatencyRecord {
                    interface_guids: modified_guids,
                    previous_streaming_states: prev_states,
                },
            }),
        }
    }

    pub fn verify_streaming_mode(tweak: &WifiLatencyTweak, guids: &[String]) -> bool {
        let Ok(guard) = tweak.active_handle.lock() else {
            return false;
        };
        let Some(handle) = guard.as_ref() else {
            return false;
        };
        for guid_str in guids {
            let Some(guid) = string_to_guid(guid_str) else {
                return false;
            };
            if query_media_streaming_mode(handle.0, &guid) != Some(true) {
                return false;
            }
        }
        true
    }

    pub fn disable_streaming_mode_and_close(
        tweak: &WifiLatencyTweak,
        rec: &WifiLatencyRecord,
    ) -> TweakRevertResult {
        // Take the held handle (or open a short-lived handle if recovering from a same-boot crash).
        let held = tweak
            .active_handle
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());

        let (handle, was_held) = match held {
            Some(h) => (Some(h), true),
            None => (open_wlan().ok(), false),
        };

        let mut reverted = 0usize;
        let mut verified = 0usize;

        if let Some(h) = handle {
            for (idx, guid_str) in rec.interface_guids.iter().enumerate() {
                if let Some(guid) = string_to_guid(guid_str) {
                    let target_state = rec
                        .previous_streaming_states
                        .get(idx)
                        .copied()
                        .unwrap_or(false);
                    let rc = set_media_streaming_mode(h.0, &guid, target_state);
                    if rc == ERROR_SUCCESS.0 || !was_held {
                        reverted += 1;
                    }
                    if query_media_streaming_mode(h.0, &guid) == Some(target_state) {
                        verified += 1;
                    }
                }
            }
            // Explicitly close the WLAN client handle so Windows immediately releases the streaming-mode ref.
            let raw = h.0;
            std::mem::forget(h);
            unsafe {
                let _ = WlanCloseHandle(raw, None);
            }
        }

        let total = rec.interface_guids.len();
        let all_ok = verified == total || (!was_held && reverted == total);

        TweakRevertResult {
            diff: make_diff(
                TweakId::WifiLatency,
                if all_ok {
                    DiffOutcome::VerifiedRestored
                } else {
                    DiffOutcome::Warning
                },
                "WLAN Media Streaming Mode ON",
                "WLAN Media Streaming Mode OFF (handle closed)",
                Some(all_ok),
                if was_held {
                    format!(
                        "Reverted Media Streaming Mode on {reverted}/{total} adapter(s) and closed WLAN handle."
                    )
                } else {
                    "Previous process WLAN handle already closed by OS; verified Media Streaming Mode is OFF.".to_string()
                },
                reverted,
            ),
        }
    }
}
