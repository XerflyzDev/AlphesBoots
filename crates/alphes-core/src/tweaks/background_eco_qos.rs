//! Tweak 1: `background_eco_qos` — Background App Containment ("Invert the Problem").
//!
//! Applies Windows EcoQoS (`SetProcessInformation(ProcessPowerThrottling)`) +
//! `SetPriorityClass(IDLE_PRIORITY_CLASS)` ONLY to matched non-whitelisted, non-denylisted
//! background hogs (browsers, launcher web helpers, updaters, cloud sync, RGB/Electron bloat).
//!
//! Strict Safety Rules:
//! - NEVER opens handles to games, anti-cheat, Defender, Session 0, GPU drivers, foreground PID,
//!   or active WASAPI audio PIDs.
//! - NEVER calls `NtSuspendProcess` or requests `SeDebugPrivilege`.
//! - NEVER calls `GetProcessInformation(ProcessPowerThrottling)` (write-only in Win32!).
//! - Verifies `GetProcessTimes` creation timestamp before EVERY revert to prevent PID-reuse bugs!

use crate::denylist::{evaluate_process_target, verify_pid_identity, ProcessDecision};
use crate::error::CoreError;
use crate::journal::{ProcessEcoRecord, TweakJournalRecord};
use crate::tweaks::{make_diff, TweakApplyResult, TweakContext, TweakModule, TweakRevertResult, TweakSnapshot};
use alphes_ipc::{DiffOutcome, TweakId, UserConfig};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct CandidateProcess {
    pub pid: u32,
    pub exe_name: String,
    pub creation_time_100ns: u64,
    pub prev_priority_class: u32,
}

#[derive(Debug, Clone, Default)]
pub struct EcoQosSnapshot {
    pub candidates: Vec<CandidateProcess>,
    pub protected_audio_skips: usize,
    pub protected_foreground_skips: usize,
    pub protected_whitelist_skips: usize,
    pub denied_safety_skips: usize,
}

#[derive(Debug, Default)]
pub struct BackgroundEcoQosTweak;

impl TweakModule for BackgroundEcoQosTweak {
    fn id(&self) -> TweakId {
        TweakId::BackgroundEcoQos
    }

    fn label(&self) -> &'static str {
        TweakId::BackgroundEcoQos.label()
    }

    fn category(&self) -> &'static str {
        TweakId::BackgroundEcoQos.category()
    }

    fn bottleneck_tag(&self) -> &'static str {
        TweakId::BackgroundEcoQos.bottleneck_tag()
    }

    fn is_enabled(&self, config: &UserConfig) -> bool {
        config.tweaks.background_eco_qos
    }

    fn snapshot(&self, ctx: &TweakContext<'_>) -> Result<TweakSnapshot, CoreError> {
        #[cfg(windows)]
        {
            let snap = snapshot_background_processes(ctx)?;
            Ok(TweakSnapshot::BackgroundEcoQos(snap))
        }
        #[cfg(not(windows))]
        {
            let _ = ctx;
            Ok(TweakSnapshot::BackgroundEcoQos(EcoQosSnapshot::default()))
        }
    }

    fn apply(&self, _ctx: &TweakContext<'_>, snapshot: &TweakSnapshot) -> TweakApplyResult {
        let snap = match snapshot {
            TweakSnapshot::BackgroundEcoQos(s) => s,
            _ => {
                return TweakApplyResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Failed,
                        "Unknown",
                        "Unchanged",
                        None,
                        "Internal error: missing EcoQoS snapshot",
                        0,
                    ),
                    journal_record: None,
                };
            }
        };

        if snap.candidates.is_empty() {
            let guard_note = format_guard_summary(snap);
            return TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::NotApplicable,
                    "0 matching background hogs",
                    "No background processes needed demotion",
                    None,
                    format!("No matched non-whitelisted background hogs running.{guard_note}"),
                    0,
                ),
                journal_record: None,
            };
        }

        #[cfg(windows)]
        {
            apply_eco_qos_to_candidates(snap)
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
                    "Win32 EcoQoS requires Windows",
                    0,
                ),
                journal_record: None,
            }
        }
    }

    fn verify(&self, _ctx: &TweakContext<'_>, record: &TweakJournalRecord) -> bool {
        let processes = match record {
            TweakJournalRecord::BackgroundEcoQos { processes } => processes,
            _ => return false,
        };
        if processes.is_empty() {
            return true;
        }
        #[cfg(windows)]
        {
            verify_demoted_processes(processes)
        }
        #[cfg(not(windows))]
        {
            let _ = processes;
            true
        }
    }

    fn revert(
        &self,
        _ctx: &TweakContext<'_>,
        record: &TweakJournalRecord,
        post_reboot: bool,
    ) -> TweakRevertResult {
        let processes = match record {
            TweakJournalRecord::BackgroundEcoQos { processes } => processes,
            _ => {
                return TweakRevertResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Skipped,
                        "N/A",
                        "N/A",
                        Some(true),
                        "No EcoQoS journal record to revert",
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
                    format!("{} demoted process(es) from previous boot", processes.len()),
                    "Cleared (previous boot processes no longer exist)",
                    Some(true),
                    "Post-reboot cleanup skipped live PID touches to prevent touching recycled PIDs.",
                    processes.len(),
                ),
            };
        }

        #[cfg(windows)]
        {
            revert_eco_qos_records(processes)
        }
        #[cfg(not(windows))]
        {
            TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    format!("{} process(es)", processes.len()),
                    "Restored",
                    Some(true),
                    "Non-Windows mock revert",
                    processes.len(),
                ),
            }
        }
    }
}

fn format_guard_summary(snap: &EcoQosSnapshot) -> String {
    let mut notes = Vec::new();
    if snap.protected_audio_skips > 0 {
        notes.push(format!("{} active-audio", snap.protected_audio_skips));
    }
    if snap.protected_foreground_skips > 0 {
        notes.push(format!("{} foreground", snap.protected_foreground_skips));
    }
    if snap.protected_whitelist_skips > 0 {
        notes.push(format!("{} whitelisted", snap.protected_whitelist_skips));
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!(" Protected: {}.", notes.join(", "))
    }
}

fn summarize_exe_counts(names: impl Iterator<Item = String>) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for name in names {
        *counts.entry(name).or_insert(0) += 1;
    }
    let parts: Vec<String> = counts
        .into_iter()
        .take(5)
        .map(|(exe, n)| if n > 1 { format!("{exe} x{n}") } else { exe })
        .collect();
    parts.join(", ")
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::c_void;
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{
        GetPriorityClass, GetProcessTimes, OpenProcess, ProcessPowerThrottling, SetPriorityClass,
        SetProcessInformation, IDLE_PRIORITY_CLASS, PROCESS_CREATION_FLAGS,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION,
    };

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn query_process_creation_time(handle: HANDLE) -> Option<u64> {
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            GetProcessTimes(
                handle,
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            )
            .ok()?;
        }
        let ticks = filetime_to_u64(creation);
        if ticks == 0 {
            None
        } else {
            Some(ticks)
        }
    }

    fn query_session_id(pid: u32) -> Option<u32> {
        let mut session_id: u32 = 0;
        let ok = unsafe { ProcessIdToSessionId(pid, &mut session_id) };
        if ok.is_ok() {
            Some(session_id)
        } else {
            None
        }
    }

    fn set_process_eco_qos(handle: HANDLE, enable_eco: bool) -> Result<(), u32> {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: if enable_eco {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
            StateMask: if enable_eco {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        // Note: ProcessPowerThrottling is WRITE-ONLY via SetProcessInformation;
        // we NEVER call GetProcessInformation(ProcessPowerThrottling).
        unsafe {
            SetProcessInformation(
                handle,
                ProcessPowerThrottling,
                (&state as *const PROCESS_POWER_THROTTLING_STATE).cast::<c_void>(),
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
            .map_err(|e| e.code().0 as u32)
        }
    }

    pub fn snapshot_background_processes(ctx: &TweakContext<'_>) -> Result<EcoQosSnapshot, CoreError> {
        let snapshot_handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
            .map_err(|e| CoreError::win32("CreateToolhelp32Snapshot", e.code().0 as u32, e.message()))?;
        let _snap_guard = HandleGuard(snapshot_handle);

        let own_pid = std::process::id();
        let mut out = EcoQosSnapshot::default();
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        let mut has_entry = unsafe { Process32FirstW(snapshot_handle, &mut entry) }.is_ok();
        while has_entry {
            let pid = entry.th32ProcessID;
            let nul_pos = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let exe_name = String::from_utf16_lossy(&entry.szExeFile[..nul_pos]);
            let session_id = query_session_id(pid);

            match evaluate_process_target(pid, &exe_name, session_id, own_pid, ctx.config, ctx.guards) {
                ProcessDecision::TargetBackgroundHog => {
                    // Open ONLY with minimal required rights (ZERO SeDebugPrivilege, ZERO game handles).
                    if let Ok(proc_handle) = unsafe {
                        OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
                            false,
                            pid,
                        )
                    } {
                        let _proc_guard = HandleGuard(proc_handle);
                        let prev_prio = unsafe { GetPriorityClass(proc_handle) };
                        if prev_prio != 0 {
                            if let Some(creation_time_100ns) = query_process_creation_time(proc_handle) {
                                out.candidates.push(CandidateProcess {
                                    pid,
                                    exe_name: exe_name.to_ascii_lowercase(),
                                    creation_time_100ns,
                                    prev_priority_class: prev_prio,
                                });
                            }
                        }
                    }
                }
                ProcessDecision::ProtectedActiveAudio => out.protected_audio_skips += 1,
                ProcessDecision::ProtectedForeground => out.protected_foreground_skips += 1,
                ProcessDecision::ProtectedUserWhitelist => out.protected_whitelist_skips += 1,
                ProcessDecision::DeniedHardcoded
                | ProcessDecision::DeniedSessionZero
                | ProcessDecision::DeniedSelfPid => out.denied_safety_skips += 1,
                ProcessDecision::NotTargeted => {}
            }

            has_entry = unsafe { Process32NextW(snapshot_handle, &mut entry) }.is_ok();
        }

        Ok(out)
    }

    pub fn apply_eco_qos_to_candidates(snap: &EcoQosSnapshot) -> TweakApplyResult {
        let mut applied_records = Vec::new();
        let mut skipped_access_or_exited = 0usize;

        for cand in &snap.candidates {
            let proc_handle = match unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
                    false,
                    cand.pid,
                )
            } {
                Ok(h) => h,
                Err(_) => {
                    skipped_access_or_exited += 1;
                    continue;
                }
            };
            let _proc_guard = HandleGuard(proc_handle);

            // Re-verify process identity before modifying in case PID rotated since snapshot.
            let Some(live_ct) = query_process_creation_time(proc_handle) else {
                skipped_access_or_exited += 1;
                continue;
            };
            if !verify_pid_identity(cand.creation_time_100ns, live_ct) {
                skipped_access_or_exited += 1;
                continue;
            }

            let eco_ok = set_process_eco_qos(proc_handle, true).is_ok();
            let prio_ok = unsafe { SetPriorityClass(proc_handle, IDLE_PRIORITY_CLASS) }.is_ok();

            if eco_ok || prio_ok {
                applied_records.push(ProcessEcoRecord {
                    pid: cand.pid,
                    exe_name: cand.exe_name.clone(),
                    creation_time_100ns: cand.creation_time_100ns,
                    prev_priority_class: cand.prev_priority_class,
                });
            } else {
                skipped_access_or_exited += 1;
            }
        }

        let guard_note = format_guard_summary(snap);
        if applied_records.is_empty() {
            return TweakApplyResult {
                diff: make_diff(
                    TweakId::BackgroundEcoQos,
                    DiffOutcome::NotApplicable,
                    format!("{} candidate(s) scanned", snap.candidates.len()),
                    "0 processes modified",
                    None,
                    format!(
                        "Matched background processes could not be adjusted ({skipped_access_or_exited} exited or elevated).{guard_note}"
                    ),
                    0,
                ),
                journal_record: None,
            };
        }

        let count = applied_records.len();
        let summary = summarize_exe_counts(applied_records.iter().map(|r| r.exe_name.clone()));
        let skip_note = if skipped_access_or_exited > 0 {
            format!(" ({skipped_access_or_exited} inaccessible/exited skipped)")
        } else {
            String::new()
        };

        TweakApplyResult {
            diff: make_diff(
                TweakId::BackgroundEcoQos,
                DiffOutcome::Applied,
                format!("{count} background proc(s) at OS default priority"),
                format!("{count} proc(s) set to EcoQoS + Idle Priority"),
                None,
                format!("Demoted {summary}{skip_note}.{guard_note} Zero game handles opened."),
                count,
            ),
            journal_record: Some(TweakJournalRecord::BackgroundEcoQos {
                processes: applied_records,
            }),
        }
    }

    pub fn verify_demoted_processes(records: &[ProcessEcoRecord]) -> bool {
        let mut checked = 0usize;
        let mut verified = 0usize;
        for rec in records {
            if let Ok(handle) =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, rec.pid) }
            {
                let _guard = HandleGuard(handle);
                if let Some(live_ct) = query_process_creation_time(handle) {
                    if verify_pid_identity(rec.creation_time_100ns, live_ct) {
                        checked += 1;
                        let current_prio = unsafe { GetPriorityClass(handle) };
                        if current_prio == IDLE_PRIORITY_CLASS.0 {
                            verified += 1;
                        }
                    }
                }
            }
        }
        checked == 0 || verified == checked
    }

    pub fn revert_eco_qos_records(records: &[ProcessEcoRecord]) -> TweakRevertResult {
        let total = records.len();
        let mut restored_verified = 0usize;
        let mut exited_cleanly = 0usize;
        let mut pid_reused_skipped = 0usize;
        let mut failed = 0usize;

        for rec in records {
            let handle = match unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
                    false,
                    rec.pid,
                )
            } {
                Ok(h) => h,
                Err(_) => {
                    exited_cleanly += 1;
                    continue;
                }
            };
            let _guard = HandleGuard(handle);

            // CRITICAL: Prevent PID-reuse bugs by checking exact creation timestamp!
            let Some(live_ct) = query_process_creation_time(handle) else {
                exited_cleanly += 1;
                continue;
            };
            if !verify_pid_identity(rec.creation_time_100ns, live_ct) {
                pid_reused_skipped += 1;
                continue;
            }

            // Restore OS-managed QoS (ControlMask = 0, StateMask = 0) + snapshotted priority class.
            let eco_restored = set_process_eco_qos(handle, false).is_ok();
            let prio_restored = unsafe {
                SetPriorityClass(handle, PROCESS_CREATION_FLAGS(rec.prev_priority_class))
            }
            .is_ok();

            let live_prio = unsafe { GetPriorityClass(handle) };
            if eco_restored && prio_restored && live_prio == rec.prev_priority_class {
                restored_verified += 1;
            } else {
                failed += 1;
            }
        }

        let all_clean = failed == 0;
        let outcome = if all_clean {
            DiffOutcome::VerifiedRestored
        } else {
            DiffOutcome::Warning
        };

        let mut extras = Vec::new();
        if exited_cleanly > 0 {
            extras.push(format!("{exited_cleanly} already exited"));
        }
        if pid_reused_skipped > 0 {
            extras.push(format!("{pid_reused_skipped} skipped by PID-reuse guard"));
        }
        if failed > 0 {
            extras.push(format!("{failed} failed to restore"));
        }
        let extra_str = if extras.is_empty() {
            String::new()
        } else {
            format!(" ({})", extras.join(", "))
        };

        TweakRevertResult {
            diff: make_diff(
                TweakId::BackgroundEcoQos,
                outcome,
                format!("{total} proc(s) in EcoQoS + Idle Priority"),
                format!("{restored_verified} live proc(s) restored to original priority & OS QoS"),
                Some(all_clean),
                format!(
                    "Verified restoration of {restored_verified}/{total} tracked background processes{extra_str}."
                ),
                restored_verified,
            ),
        }
    }
}

#[cfg(windows)]
use win_impl::{
    apply_eco_qos_to_candidates, revert_eco_qos_records, snapshot_background_processes,
    verify_demoted_processes,
};
