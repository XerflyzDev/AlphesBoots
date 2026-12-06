//! Tweak 2: `power_boost` — Hardware-Aware Power Boost.
//!
//! Hardware Topology Rules:
//! 1. **Dual-CCD AMD X3D** (`7900X3D`/`7950X3D`/`9900X3D`/`9950X3D`):
//!    AUTOMATICALLY BYPASS! Keep Balanced + Core Parking ON so games stay on the 3D V-Cache CCD.
//! 2. **Modern Standby (S0ix)** (`GetPwrCapabilities().AoAc == true`):
//!    Dynamically load `powrprof.dll` (`PowerGetActualOverlayScheme` / `PowerGetEffectiveOverlayScheme` /
//!    `PowerSetActiveOverlayScheme`) and set Best Performance overlay `{ded574b5-45a0-4f42-8737-46345c09c238}`
//!    (AC-only by default). Tracks AC/DC transitions so unplugging NEVER clobbers the DC overlay!
//! 3. **Classic S3 Desktop (Non-X3D)**:
//!    Clone High Performance via `PowerDuplicateScheme` (NEVER mutates the user's existing plan!),
//!    activate temporary clone, and on revert switch back to original GUID + `PowerDeleteScheme` on clone.

use crate::error::CoreError;
use crate::hardware::query_ac_battery_status;
use crate::journal::{PowerBoostRecord, TweakJournalRecord};
use crate::tweaks::{
    make_diff, TweakApplyResult, TweakContext, TweakModule, TweakRevertResult, TweakSnapshot,
};
use alphes_ipc::{DiffOutcome, PowerTopology, TweakId, UserConfig};

/// Standard Windows Best Performance Power Mode Overlay GUID.
pub const BEST_PERFORMANCE_OVERLAY_STR: &str = "{ded574b5-45a0-4f42-8737-46345c09c238}";
/// Standard Windows Best Power Efficiency Overlay GUID.
pub const BEST_EFFICIENCY_OVERLAY_STR: &str = "{961cc777-2547-4f9d-8174-7d86181b8a7a}";
/// Standard Windows Balanced / Default Overlay GUID.
pub const BALANCED_OVERLAY_STR: &str = "{00000000-0000-0000-0000-000000000000}";
/// Standard Windows High Performance (`GUID_MIN_POWER_SAVINGS`) scheme GUID.
pub const HIGH_PERFORMANCE_SCHEME_STR: &str = "{8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c}";
/// Standard Windows Balanced (`GUID_TYPICAL_POWER_SAVINGS`) scheme GUID.
pub const BALANCED_SCHEME_STR: &str = "{381b4222-f694-41f0-9685-ff5bb260df2e}";

#[derive(Debug, Clone)]
pub enum PowerBoostSnapshot {
    BypassedDualCcdX3d { reason: String },
    SkippedBatteryAcOnly,
    ModernStandbyOverlay {
        original_overlay_guid: String,
        on_ac: bool,
    },
    ClassicS3Scheme {
        original_scheme_guid: String,
    },
    Unavailable { reason: String },
}

#[derive(Debug, Default)]
pub struct PowerBoostTweak;

impl TweakModule for PowerBoostTweak {
    fn id(&self) -> TweakId {
        TweakId::PowerBoost
    }

    fn label(&self) -> &'static str {
        TweakId::PowerBoost.label()
    }

    fn category(&self) -> &'static str {
        TweakId::PowerBoost.category()
    }

    fn bottleneck_tag(&self) -> &'static str {
        TweakId::PowerBoost.bottleneck_tag()
    }

    fn is_enabled(&self, config: &UserConfig) -> bool {
        config.tweaks.power_boost
    }

    fn snapshot(&self, ctx: &TweakContext<'_>) -> Result<TweakSnapshot, CoreError> {
        // Guardrail 1: Dual-CCD AMD X3D MUST stay on Balanced + Core Parking.
        if ctx.hardware.is_dual_ccd_x3d {
            let reason = ctx.hardware.x3d_guard_reason.clone().unwrap_or_else(|| {
                "Dual-CCD AMD X3D detected — keeping Balanced + Core Parking ON".to_string()
            });
            return Ok(TweakSnapshot::PowerBoost(
                PowerBoostSnapshot::BypassedDualCcdX3d { reason },
            ));
        }

        let (live_on_ac, _) = query_ac_battery_status();
        let on_ac = live_on_ac.unwrap_or(true);

        match ctx.hardware.power_topology {
            PowerTopology::ModernStandbyS0ix => {
                if ctx.config.tweaks.power_boost_ac_only && live_on_ac == Some(false) {
                    return Ok(TweakSnapshot::PowerBoost(
                        PowerBoostSnapshot::SkippedBatteryAcOnly,
                    ));
                }
                #[cfg(windows)]
                {
                    match win_impl::get_actual_overlay_guid() {
                        Ok(guid) => Ok(TweakSnapshot::PowerBoost(
                            PowerBoostSnapshot::ModernStandbyOverlay {
                                original_overlay_guid: guid,
                                on_ac,
                            },
                        )),
                        Err(reason) => Ok(TweakSnapshot::PowerBoost(
                            PowerBoostSnapshot::Unavailable { reason },
                        )),
                    }
                }
                #[cfg(not(windows))]
                {
                    Ok(TweakSnapshot::PowerBoost(PowerBoostSnapshot::Unavailable {
                        reason: "Requires Windows".to_string(),
                    }))
                }
            }
            PowerTopology::ClassicS3 | PowerTopology::Unknown => {
                if ctx.config.tweaks.power_boost_ac_only
                    && ctx.hardware.has_battery
                    && live_on_ac == Some(false)
                {
                    return Ok(TweakSnapshot::PowerBoost(
                        PowerBoostSnapshot::SkippedBatteryAcOnly,
                    ));
                }
                #[cfg(windows)]
                {
                    match win_impl::get_active_scheme_guid() {
                        Ok(guid) => Ok(TweakSnapshot::PowerBoost(
                            PowerBoostSnapshot::ClassicS3Scheme {
                                original_scheme_guid: guid,
                            },
                        )),
                        Err(reason) => Ok(TweakSnapshot::PowerBoost(
                            PowerBoostSnapshot::Unavailable { reason },
                        )),
                    }
                }
                #[cfg(not(windows))]
                {
                    Ok(TweakSnapshot::PowerBoost(PowerBoostSnapshot::Unavailable {
                        reason: "Requires Windows".to_string(),
                    }))
                }
            }
        }
    }

    fn apply(&self, _ctx: &TweakContext<'_>, snapshot: &TweakSnapshot) -> TweakApplyResult {
        let snap = match snapshot {
            TweakSnapshot::PowerBoost(s) => s,
            _ => {
                return TweakApplyResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Failed,
                        "Unknown",
                        "Unchanged",
                        None,
                        "Internal error: missing power snapshot",
                        0,
                    ),
                    journal_record: None,
                };
            }
        };

        match snap {
            PowerBoostSnapshot::BypassedDualCcdX3d { reason } => TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::BypassedSafety,
                    "Balanced + Core Parking (X3D Optimal)",
                    "Unchanged (Protected by Dual-CCD X3D Guard)",
                    None,
                    reason.clone(),
                    0,
                ),
                journal_record: None,
            },
            PowerBoostSnapshot::SkippedBatteryAcOnly => TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::Skipped,
                    "Battery Power (DC)",
                    "Unchanged (AC-only setting)",
                    None,
                    "Skipped Power Boost while unplugged on battery to preserve battery life & DC Power Mode.",
                    0,
                ),
                journal_record: None,
            },
            PowerBoostSnapshot::Unavailable { reason } => TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::NotApplicable,
                    "Power API unavailable",
                    "Unchanged",
                    None,
                    reason.clone(),
                    0,
                ),
                journal_record: None,
            },
            PowerBoostSnapshot::ModernStandbyOverlay {
                original_overlay_guid,
                on_ac,
            } => {
                if original_overlay_guid.eq_ignore_ascii_case(BEST_PERFORMANCE_OVERLAY_STR) {
                    return TweakApplyResult {
                        diff: make_diff(
                            self.id(),
                            DiffOutcome::NotApplicable,
                            friendly_overlay_name(original_overlay_guid),
                            "Already Best Performance",
                            None,
                            "Modern Standby (S0ix) Power Mode is already set to Best Performance.",
                            0,
                        ),
                        journal_record: None,
                    };
                }
                #[cfg(windows)]
                {
                    match win_impl::set_active_overlay_guid(BEST_PERFORMANCE_OVERLAY_STR) {
                        Ok(()) => {
                            let effective = win_impl::get_effective_overlay_guid()
                                .unwrap_or_else(|_| BEST_PERFORMANCE_OVERLAY_STR.to_string());
                            let before_label = friendly_overlay_name(original_overlay_guid);
                            let after_label = friendly_overlay_name(&effective);
                            TweakApplyResult {
                                diff: make_diff(
                                    self.id(),
                                    DiffOutcome::Applied,
                                    format!("S0ix Overlay: {before_label}"),
                                    format!("S0ix Overlay: {after_label}"),
                                    None,
                                    format!(
                                        "Modern Standby (S0ix) detected: switched Power Mode Overlay on {} to Best Performance without touching hidden plans.",
                                        if *on_ac { "AC power" } else { "DC power" }
                                    ),
                                    1,
                                ),
                                journal_record: Some(TweakJournalRecord::PowerBoost {
                                    record: PowerBoostRecord::ModernStandbyOverlay {
                                        original_overlay_guid: original_overlay_guid.clone(),
                                        applied_overlay_guid: BEST_PERFORMANCE_OVERLAY_STR
                                            .to_string(),
                                        applied_on_ac: *on_ac,
                                        power_source_changed: false,
                                    },
                                }),
                            }
                        }
                        Err(err) => TweakApplyResult {
                            diff: make_diff(
                                self.id(),
                                DiffOutcome::Failed,
                                friendly_overlay_name(original_overlay_guid),
                                "Unchanged",
                                None,
                                format!("PowerSetActiveOverlayScheme failed: {err}"),
                                0,
                            ),
                            journal_record: None,
                        },
                    }
                }
                #[cfg(not(windows))]
                {
                    let _ = on_ac;
                    TweakApplyResult {
                        diff: make_diff(
                            self.id(),
                            DiffOutcome::NotApplicable,
                            "Non-Windows",
                            "Skipped",
                            None,
                            "Requires Windows",
                            0,
                        ),
                        journal_record: None,
                    }
                }
            }
            PowerBoostSnapshot::ClassicS3Scheme {
                original_scheme_guid,
            } => {
                if original_scheme_guid.eq_ignore_ascii_case(HIGH_PERFORMANCE_SCHEME_STR) {
                    return TweakApplyResult {
                        diff: make_diff(
                            self.id(),
                            DiffOutcome::NotApplicable,
                            friendly_scheme_name(original_scheme_guid),
                            "Already High Performance",
                            None,
                            "Active S3 power plan is already High Performance.",
                            0,
                        ),
                        journal_record: None,
                    };
                }
                #[cfg(windows)]
                {
                    match win_impl::clone_and_activate_high_perf_scheme() {
                        Ok(cloned_guid) => TweakApplyResult {
                            diff: make_diff(
                                self.id(),
                                DiffOutcome::Applied,
                                format!("S3 Plan: {}", friendly_scheme_name(original_scheme_guid)),
                                format!("Cloned Temp High Performance ({cloned_guid})"),
                                None,
                                "Classic S3 Desktop detected: cloned a temporary High Performance plan (your original saved plan was NOT modified).",
                                1,
                            ),
                            journal_record: Some(TweakJournalRecord::PowerBoost {
                                record: PowerBoostRecord::ClassicS3ClonedScheme {
                                    original_scheme_guid: original_scheme_guid.clone(),
                                    cloned_scheme_guid: cloned_guid,
                                },
                            }),
                        },
                        Err(err) => TweakApplyResult {
                            diff: make_diff(
                                self.id(),
                                DiffOutcome::Failed,
                                friendly_scheme_name(original_scheme_guid),
                                "Unchanged",
                                None,
                                format!("Could not clone temporary High Performance scheme: {err}"),
                                0,
                            ),
                            journal_record: None,
                        },
                    }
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
                            "Requires Windows",
                            0,
                        ),
                        journal_record: None,
                    }
                }
            }
        }
    }

    fn verify(&self, _ctx: &TweakContext<'_>, record: &TweakJournalRecord) -> bool {
        let rec = match record {
            TweakJournalRecord::PowerBoost { record } => record,
            _ => return false,
        };
        #[cfg(windows)]
        {
            match rec {
                PowerBoostRecord::ModernStandbyOverlay {
                    applied_overlay_guid,
                    ..
                } => win_impl::get_actual_overlay_guid()
                    .map(|g| g.eq_ignore_ascii_case(applied_overlay_guid))
                    .unwrap_or(false),
                PowerBoostRecord::ClassicS3ClonedScheme {
                    cloned_scheme_guid, ..
                } => win_impl::get_active_scheme_guid()
                    .map(|g| g.eq_ignore_ascii_case(cloned_scheme_guid))
                    .unwrap_or(false),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = rec;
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
            TweakJournalRecord::PowerBoost { record } => record,
            _ => {
                return TweakRevertResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Skipped,
                        "N/A",
                        "N/A",
                        Some(true),
                        "No Power Boost journal record to revert",
                        0,
                    ),
                };
            }
        };

        #[cfg(windows)]
        {
            match rec {
                PowerBoostRecord::ModernStandbyOverlay {
                    original_overlay_guid,
                    applied_overlay_guid,
                    applied_on_ac,
                    power_source_changed,
                } => {
                    let (live_on_ac, _) = query_ac_battery_status();
                    let currently_on_ac = live_on_ac.unwrap_or(*applied_on_ac);

                    // AC vs DC protection: Windows stores ActiveOverlayAcPowerScheme and
                    // ActiveOverlayDcPowerScheme independently. Never write the saved AC overlay
                    // while currently running on DC (or vice versa)!
                    if currently_on_ac != *applied_on_ac {
                        return TweakRevertResult {
                            diff: make_diff(
                                self.id(),
                                DiffOutcome::Warning,
                                format!("S0ix Overlay: {}", friendly_overlay_name(applied_overlay_guid)),
                                format!(
                                    "Preserved current {} overlay (power source switched)",
                                    if currently_on_ac { "AC" } else { "DC" }
                                ),
                                Some(true),
                                format!(
                                    "Power source changed ({} -> {}) while Boost was active; skipped overwriting your {} Power Mode overlay.",
                                    if *applied_on_ac { "AC" } else { "DC" },
                                    if currently_on_ac { "AC" } else { "DC" },
                                    if currently_on_ac { "AC" } else { "DC" },
                                ),
                                0,
                            ),
                        };
                    }

                    match win_impl::set_active_overlay_guid(original_overlay_guid) {
                        Ok(()) => {
                            let verified = win_impl::get_actual_overlay_guid()
                                .map(|g| g.eq_ignore_ascii_case(original_overlay_guid))
                                .unwrap_or(false);
                            let note = if post_reboot {
                                "Post-reboot cleanup restored saved S0ix Power Mode Overlay."
                            } else if *power_source_changed {
                                "AC power returned before revert; restored original S0ix Power Mode Overlay."
                            } else {
                                "Restored original S0ix Power Mode Overlay and verified."
                            };
                            TweakRevertResult {
                                diff: make_diff(
                                    self.id(),
                                    if verified {
                                        DiffOutcome::VerifiedRestored
                                    } else {
                                        DiffOutcome::Warning
                                    },
                                    format!(
                                        "S0ix Overlay: {}",
                                        friendly_overlay_name(applied_overlay_guid)
                                    ),
                                    format!(
                                        "S0ix Overlay: {}",
                                        friendly_overlay_name(original_overlay_guid)
                                    ),
                                    Some(verified),
                                    note,
                                    1,
                                ),
                            }
                        }
                        Err(err) => TweakRevertResult {
                            diff: make_diff(
                                self.id(),
                                DiffOutcome::Failed,
                                friendly_overlay_name(applied_overlay_guid),
                                "Revert failed",
                                Some(false),
                                format!("PowerSetActiveOverlayScheme revert failed: {err}"),
                                0,
                            ),
                        },
                    }
                }
                PowerBoostRecord::ClassicS3ClonedScheme {
                    original_scheme_guid,
                    cloned_scheme_guid,
                } => {
                    let switch_res = win_impl::set_active_scheme_guid(original_scheme_guid);
                    let delete_res = win_impl::delete_scheme_guid(cloned_scheme_guid);
                    let active_now = win_impl::get_active_scheme_guid().unwrap_or_default();
                    let active_verified = active_now.eq_ignore_ascii_case(original_scheme_guid);
                    let ok = switch_res.is_ok() && active_verified;

                    let mut notes = Vec::new();
                    if post_reboot {
                        notes.push("Post-reboot cleanup restored original S3 plan".to_string());
                    } else {
                        notes.push("Switched back to original S3 power plan".to_string());
                    }
                    match &delete_res {
                        Ok(()) => notes.push(format!("deleted temp clone {cloned_scheme_guid}")),
                        Err(e) => notes.push(format!("clone cleanup warning: {e}")),
                    }
                    if let Err(ref e) = switch_res {
                        notes.push(format!("restore error: {e}"));
                    }

                    TweakRevertResult {
                        diff: make_diff(
                            self.id(),
                            if ok && delete_res.is_ok() {
                                DiffOutcome::VerifiedRestored
                            } else if ok {
                                DiffOutcome::Warning
                            } else {
                                DiffOutcome::Failed
                            },
                            format!("Cloned Temp High Performance ({cloned_scheme_guid})"),
                            format!("S3 Plan: {}", friendly_scheme_name(original_scheme_guid)),
                            Some(ok),
                            notes.join("; "),
                            1,
                        ),
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (rec, post_reboot);
            TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    "Boost Power",
                    "Original Power",
                    Some(true),
                    "Non-Windows mock revert",
                    1,
                ),
            }
        }
    }
}

pub fn friendly_overlay_name(guid: &str) -> String {
    match guid.to_ascii_lowercase().as_str() {
        "{ded574b5-45a0-4f42-8737-46345c09c238}" => "Best Performance".to_string(),
        "{961cc777-2547-4f9d-8174-7d86181b8a7a}" => "Best Power Efficiency".to_string(),
        "{00000000-0000-0000-0000-000000000000}" => "Balanced (Default)".to_string(),
        "{3af9b8d9-7c97-431d-ad78-34a8bfea439f}" => "Better Battery".to_string(),
        other => format!("Custom Overlay ({other})"),
    }
}

pub fn friendly_scheme_name(guid: &str) -> String {
    match guid.to_ascii_lowercase().as_str() {
        "{381b4222-f694-41f0-9685-ff5bb260df2e}" => "Balanced".to_string(),
        "{8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c}" => "High Performance".to_string(),
        "{a1841308-3541-4fab-bc81-f71556f20b4a}" => "Power Saver".to_string(),
        "{e9a42b02-d5df-448d-aa00-03f14749eb61}" => "Ultimate Performance".to_string(),
        other => format!("Saved Scheme ({other})"),
    }
}

/// Format a standard 16-byte Windows GUID into lowercase `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}`.
pub fn format_guid_parts(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> String {
    format!(
        "{{{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}}}",
        d1, d2, d3, d4[0], d4[1], d4[2], d4[3], d4[4], d4[5], d4[6], d4[7]
    )
}

/// Parse `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` into `(d1, d2, d3, d4)`.
pub fn parse_guid_parts(s: &str) -> Option<(u32, u16, u16, [u8; 8])> {
    let trimmed = s.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let d1 = u32::from_str_radix(parts[0], 16).ok()?;
    let d2 = u16::from_str_radix(parts[1], 16).ok()?;
    let d3 = u16::from_str_radix(parts[2], 16).ok()?;
    if parts[3].len() != 4 || parts[4].len() != 12 {
        return None;
    }
    let mut d4 = [0u8; 8];
    d4[0] = u8::from_str_radix(&parts[3][0..2], 16).ok()?;
    d4[1] = u8::from_str_radix(&parts[3][2..4], 16).ok()?;
    for i in 0..6 {
        let start = i * 2;
        d4[2 + i] = u8::from_str_radix(&parts[4][start..start + 2], 16).ok()?;
    }
    Some((d1, d2, d3, d4))
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use windows::core::{GUID, PCSTR, PCWSTR};
    use windows::Win32::Foundation::{FreeLibrary, LocalFree, ERROR_SUCCESS, HLOCAL, HMODULE};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::System::Power::{
        PowerDeleteScheme, PowerDuplicateScheme, PowerGetActiveScheme, PowerSetActiveScheme,
        PowerWriteFriendlyName,
    };

    type FnPowerGetOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
    type FnPowerSetOverlay = unsafe extern "system" fn(*const GUID) -> u32;

    struct LibGuard(HMODULE);
    impl Drop for LibGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = FreeLibrary(self.0);
                }
            }
        }
    }

    fn guid_to_string(g: &GUID) -> String {
        format_guid_parts(g.data1, g.data2, g.data3, g.data4)
    }

    fn string_to_guid(s: &str) -> Result<GUID, String> {
        let (d1, d2, d3, d4) =
            parse_guid_parts(s).ok_or_else(|| format!("Invalid GUID format: {s}"))?;
        Ok(GUID::from_values(d1, d2, d3, d4))
    }

    fn load_powrprof() -> Result<LibGuard, String> {
        let name: Vec<u16> = "powrprof.dll"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hmod = unsafe { LoadLibraryW(PCWSTR(name.as_ptr())) }
            .map_err(|e| format!("LoadLibraryW(powrprof.dll) failed: {e}"))?;
        Ok(LibGuard(hmod))
    }

    pub fn get_actual_overlay_guid() -> Result<String, String> {
        let lib = load_powrprof()?;
        let proc_addr =
            unsafe { GetProcAddress(lib.0, PCSTR(b"PowerGetActualOverlayScheme\0".as_ptr())) }
                .ok_or_else(|| {
                    "PowerGetActualOverlayScheme not exported on this Windows build".to_string()
                })?;
        let func: FnPowerGetOverlay = unsafe { std::mem::transmute(proc_addr) };
        let mut guid = GUID::zeroed();
        let rc = unsafe { func(&mut guid) };
        if rc != ERROR_SUCCESS.0 {
            return Err(format!("PowerGetActualOverlayScheme returned error {rc}"));
        }
        Ok(guid_to_string(&guid))
    }

    pub fn get_effective_overlay_guid() -> Result<String, String> {
        let lib = load_powrprof()?;
        let proc_addr =
            unsafe { GetProcAddress(lib.0, PCSTR(b"PowerGetEffectiveOverlayScheme\0".as_ptr())) }
                .ok_or_else(|| {
                    "PowerGetEffectiveOverlayScheme not exported on this Windows build".to_string()
                })?;
        let func: FnPowerGetOverlay = unsafe { std::mem::transmute(proc_addr) };
        let mut guid = GUID::zeroed();
        let rc = unsafe { func(&mut guid) };
        if rc != ERROR_SUCCESS.0 {
            return Err(format!("PowerGetEffectiveOverlayScheme returned error {rc}"));
        }
        Ok(guid_to_string(&guid))
    }

    pub fn set_active_overlay_guid(guid_str: &str) -> Result<(), String> {
        let guid = string_to_guid(guid_str)?;
        let lib = load_powrprof()?;
        let proc_addr =
            unsafe { GetProcAddress(lib.0, PCSTR(b"PowerSetActiveOverlayScheme\0".as_ptr())) }
                .ok_or_else(|| {
                    "PowerSetActiveOverlayScheme not exported on this Windows build".to_string()
                })?;
        let func: FnPowerSetOverlay = unsafe { std::mem::transmute(proc_addr) };
        let rc = unsafe { func(&guid) };
        if rc != ERROR_SUCCESS.0 {
            return Err(format!("PowerSetActiveOverlayScheme returned error {rc}"));
        }
        Ok(())
    }

    pub fn get_active_scheme_guid() -> Result<String, String> {
        let mut ptr: *mut GUID = std::ptr::null_mut();
        let status = unsafe { PowerGetActiveScheme(None, &mut ptr) };
        if status != ERROR_SUCCESS || ptr.is_null() {
            return Err(format!("PowerGetActiveScheme failed: {:?}", status));
        }
        let guid = unsafe { *ptr };
        unsafe {
            let _ = LocalFree(HLOCAL(ptr.cast()));
        }
        Ok(guid_to_string(&guid))
    }

    pub fn set_active_scheme_guid(guid_str: &str) -> Result<(), String> {
        let guid = string_to_guid(guid_str)?;
        let status = unsafe { PowerSetActiveScheme(None, Some(&guid)) };
        if status != ERROR_SUCCESS {
            return Err(format!("PowerSetActiveScheme failed: {:?}", status));
        }
        Ok(())
    }

    pub fn delete_scheme_guid(guid_str: &str) -> Result<(), String> {
        let guid = string_to_guid(guid_str)?;
        let status = unsafe { PowerDeleteScheme(None, &guid) };
        if status != ERROR_SUCCESS {
            return Err(format!("PowerDeleteScheme failed: {:?}", status));
        }
        Ok(())
    }

    pub fn clone_and_activate_high_perf_scheme() -> Result<String, String> {
        let source_guid = string_to_guid(HIGH_PERFORMANCE_SCHEME_STR)?;
        let mut dst_ptr: *mut GUID = std::ptr::null_mut();
        let dup_status = unsafe { PowerDuplicateScheme(None, &source_guid, &mut dst_ptr) };
        if dup_status != ERROR_SUCCESS || dst_ptr.is_null() {
            return Err(format!("PowerDuplicateScheme failed: {:?}", dup_status));
        }
        let cloned_guid = unsafe { *dst_ptr };
        unsafe {
            let _ = LocalFree(HLOCAL(dst_ptr.cast()));
        }

        // Best-effort friendly label so users inspecting Power Options recognize the temp clone.
        let friendly_w: Vec<u16> = "AlphesBoots Temporary Boost Plan"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let friendly_bytes: Vec<u8> = friendly_w.iter().flat_map(|w| w.to_le_bytes()).collect();
        unsafe {
            let _ = PowerWriteFriendlyName(None, &cloned_guid, None, None, &friendly_bytes);
        }

        let activate_status = unsafe { PowerSetActiveScheme(None, Some(&cloned_guid)) };
        if activate_status != ERROR_SUCCESS {
            // Immediately delete orphaned clone if activation failed.
            unsafe {
                let _ = PowerDeleteScheme(None, &cloned_guid);
            }
            return Err(format!(
                "PowerSetActiveScheme(clone) failed: {:?}",
                activate_status
            ));
        }

        Ok(guid_to_string(&cloned_guid))
    }
}
