//! Tweak 3: `safe_service_pause` — Runtime-Only Allowlisted Background Service Pause.
//!
//! Golden Service Rule:
//! - Strict hardcoded allowlist ONLY: `WSearch`, `BITS`, optional `Spooler` (ONLY if print queue is
//!   verified empty), optional `DiagTrack`.
//! - NEVER modifies `StartType` (`ChangeServiceConfigW` is never used or requested!).
//! - Checks active dependents via `EnumDependentServicesW` before calling `ControlService(SERVICE_CONTROL_STOP)`.
//! - Tracks ONLY services that WE actually stopped, and restarts them via `StartServiceW` on revert.
//! - If running without Administrator elevation (`ERROR_ACCESS_DENIED`), reports
//!   `DiffOutcome::RequiresAdmin` cleanly without failing the rest of the boost.

use crate::error::CoreError;
use crate::journal::{ServicePauseRecord, TweakJournalRecord};
use crate::tweaks::{
    make_diff, TweakApplyResult, TweakContext, TweakModule, TweakRevertResult, TweakSnapshot,
};
use alphes_ipc::{DiffOutcome, TweakId, UserConfig};

/// Hardcoded immutable service allowlist. No user input can ever expand this list.
pub const ALLOWED_SERVICES: &[&str] = &["WSearch", "BITS", "Spooler", "DiagTrack"];

#[derive(Debug, Clone)]
pub enum ServicePauseSnapshot {
    RequiresAdmin,
    Candidates {
        /// Allowlisted services enabled by config that are currently running and safe to stop.
        targets: Vec<String>,
        /// Diagnostic notes about allowlisted services skipped during pre-check.
        skipped_notes: Vec<String>,
    },
}

#[derive(Debug, Default)]
pub struct SafeServicePauseTweak;

/// Compute which allowlisted services are enabled in `UserConfig`.
pub fn selected_allowlisted_services(config: &UserConfig) -> Vec<&'static str> {
    let mut list = vec!["WSearch", "BITS"];
    if config.tweaks.pause_spooler_when_idle {
        list.push("Spooler");
    }
    if config.tweaks.pause_diagtrack {
        list.push("DiagTrack");
    }
    list
}

/// Strictly verify a service name belongs to the immutable allowlist.
pub fn is_allowlisted_service(name: &str) -> bool {
    ALLOWED_SERVICES
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(name))
}

impl TweakModule for SafeServicePauseTweak {
    fn id(&self) -> TweakId {
        TweakId::SafeServicePause
    }

    fn label(&self) -> &'static str {
        TweakId::SafeServicePause.label()
    }

    fn category(&self) -> &'static str {
        TweakId::SafeServicePause.category()
    }

    fn bottleneck_tag(&self) -> &'static str {
        TweakId::SafeServicePause.bottleneck_tag()
    }

    fn is_enabled(&self, config: &UserConfig) -> bool {
        config.tweaks.safe_service_pause
    }

    fn snapshot(&self, ctx: &TweakContext<'_>) -> Result<TweakSnapshot, CoreError> {
        if !ctx.hardware.is_elevated_admin {
            return Ok(TweakSnapshot::SafeServicePause(
                ServicePauseSnapshot::RequiresAdmin,
            ));
        }

        #[cfg(windows)]
        {
            let selected = selected_allowlisted_services(ctx.config);
            Ok(TweakSnapshot::SafeServicePause(
                win_impl::inspect_allowlisted_services(&selected),
            ))
        }
        #[cfg(not(windows))]
        {
            Ok(TweakSnapshot::SafeServicePause(
                ServicePauseSnapshot::Candidates {
                    targets: Vec::new(),
                    skipped_notes: vec!["Non-Windows".to_string()],
                },
            ))
        }
    }

    fn apply(&self, _ctx: &TweakContext<'_>, snapshot: &TweakSnapshot) -> TweakApplyResult {
        let snap = match snapshot {
            TweakSnapshot::SafeServicePause(s) => s,
            _ => {
                return TweakApplyResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Failed,
                        "Unknown",
                        "Unchanged",
                        None,
                        "Internal error: missing service pause snapshot",
                        0,
                    ),
                    journal_record: None,
                };
            }
        };

        match snap {
            ServicePauseSnapshot::RequiresAdmin => TweakApplyResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::RequiresAdmin,
                    "Standard User (Not Elevated)",
                    "Skipped (Requires Administrator)",
                    None,
                    "Skipped cleanly: pausing WSearch/BITS requires Administrator elevation. All non-admin tweaks still ran.",
                    0,
                ),
                journal_record: None,
            },
            ServicePauseSnapshot::Candidates {
                targets,
                skipped_notes,
            } => {
                if targets.is_empty() {
                    let note = if skipped_notes.is_empty() {
                        "No enabled allowlisted services were running.".to_string()
                    } else {
                        format!(
                            "No allowlisted services needed pausing ({}).",
                            skipped_notes.join("; ")
                        )
                    };
                    return TweakApplyResult {
                        diff: make_diff(
                            self.id(),
                            DiffOutcome::NotApplicable,
                            "Allowlisted services already stopped/busy",
                            "Unchanged",
                            None,
                            note,
                            0,
                        ),
                        journal_record: None,
                    };
                }

                #[cfg(windows)]
                {
                    win_impl::stop_selected_services(targets, skipped_notes)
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
                            "Requires Windows SCM",
                            0,
                        ),
                        journal_record: None,
                    }
                }
            }
        }
    }

    fn verify(&self, _ctx: &TweakContext<'_>, record: &TweakJournalRecord) -> bool {
        let stopped = match record {
            TweakJournalRecord::SafeServicePause { record } => &record.stopped_services,
            _ => return false,
        };
        if stopped.is_empty() {
            return true;
        }
        #[cfg(windows)]
        {
            win_impl::verify_services_stopped(stopped)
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
        let stopped = match record {
            TweakJournalRecord::SafeServicePause { record } => &record.stopped_services,
            _ => {
                return TweakRevertResult {
                    diff: make_diff(
                        self.id(),
                        DiffOutcome::Skipped,
                        "N/A",
                        "N/A",
                        Some(true),
                        "No paused services to restore",
                        0,
                    ),
                };
            }
        };

        if stopped.is_empty() {
            return TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    "0 services paused",
                    "No services needed restart",
                    Some(true),
                    "No services had been paused.",
                    0,
                ),
            };
        }

        if post_reboot {
            return TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    format!("Paused in prior boot: {}", stopped.join(", ")),
                    "Managed automatically by Windows on boot",
                    Some(true),
                    "Post-reboot cleanup: service StartType was NEVER modified, so Windows restored normal startup automatically.",
                    stopped.len(),
                ),
            };
        }

        #[cfg(windows)]
        {
            win_impl::restart_stopped_services(stopped)
        }
        #[cfg(not(windows))]
        {
            TweakRevertResult {
                diff: make_diff(
                    self.id(),
                    DiffOutcome::VerifiedRestored,
                    format!("Paused: {}", stopped.join(", ")),
                    "Restarted",
                    Some(true),
                    "Non-Windows mock revert",
                    stopped.len(),
                ),
            }
        }
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, ERROR_MORE_DATA,
        ERROR_SERVICE_ALREADY_RUNNING,
    };
    use windows::Win32::Graphics::Printing::{EnumPrintersW, PRINTER_ENUM_LOCAL, PRINTER_INFO_2W};
    use windows::Win32::System::Services::{
        CloseServiceHandle, ControlService, EnumDependentServicesW, OpenSCManagerW, OpenServiceW,
        QueryServiceStatusEx, StartServiceW, ENUM_SERVICE_STATUSW, SC_HANDLE, SC_MANAGER_CONNECT,
        SC_STATUS_PROCESS_INFO, SERVICE_ACTIVE, SERVICE_CONTROL_STOP, SERVICE_ENUMERATE_DEPENDENTS,
        SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START, SERVICE_START_PENDING, SERVICE_STATUS,
        SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED,
    };

    struct ScGuard(SC_HANDLE);
    impl Drop for ScGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseServiceHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn query_service_state(svc: SC_HANDLE) -> Option<u32> {
        let mut status = SERVICE_STATUS_PROCESS::default();
        let mut bytes_needed: u32 = 0;
        let buf = unsafe {
            std::slice::from_raw_parts_mut(
                (&mut status as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
            )
        };
        unsafe {
            QueryServiceStatusEx(svc, SC_STATUS_PROCESS_INFO, Some(buf), &mut bytes_needed).ok()?;
        }
        Some(status.dwCurrentState.0)
    }

    /// Check if the service currently has any active dependent services (`EnumDependentServicesW`).
    fn has_active_dependents(svc: SC_HANDLE) -> Result<bool, u32> {
        let mut bytes_needed: u32 = 0;
        let mut services_returned: u32 = 0;
        let first = unsafe {
            EnumDependentServicesW(
                svc,
                SERVICE_ACTIVE,
                None,
                0,
                &mut bytes_needed,
                &mut services_returned,
            )
        };
        match first {
            Ok(()) => Ok(services_returned > 0),
            Err(e) => {
                let code = e.code().0 as u32 & 0xFFFF;
                if code == ERROR_MORE_DATA.0 && bytes_needed > 0 {
                    // Allocate buffer and verify count > 0.
                    let mut buf = vec![0u8; bytes_needed as usize];
                    let second = unsafe {
                        EnumDependentServicesW(
                            svc,
                            SERVICE_ACTIVE,
                            Some(buf.as_mut_ptr().cast::<ENUM_SERVICE_STATUSW>()),
                            bytes_needed,
                            &mut bytes_needed,
                            &mut services_returned,
                        )
                    };
                    if second.is_ok() {
                        Ok(services_returned > 0)
                    } else {
                        // Conservative: if we couldn't verify dependents, assume active dependents exist.
                        Ok(true)
                    }
                } else {
                    Err(code)
                }
            }
        }
    }

    /// Returns `true` ONLY when all local printers report `cJobs == 0`.
    fn is_print_queue_empty() -> bool {
        let mut needed: u32 = 0;
        let mut returned: u32 = 0;
        let _ = unsafe {
            EnumPrintersW(
                PRINTER_ENUM_LOCAL,
                None,
                2,
                None,
                &mut needed,
                &mut returned,
            )
        };
        if needed == 0 {
            return true;
        }
        let mut buf = vec![0u8; needed as usize];
        let ok = unsafe {
            EnumPrintersW(
                PRINTER_ENUM_LOCAL,
                None,
                2,
                Some(buf.as_mut_slice()),
                &mut needed,
                &mut returned,
            )
        };
        if ok.is_err() {
            // If we cannot prove the print queue is empty, refuse to pause Spooler.
            let err_code = ok.err().map(|e| e.code().0 as u32 & 0xFFFF).unwrap_or(0);
            if err_code == ERROR_INSUFFICIENT_BUFFER.0 {
                return false;
            }
            return false;
        }

        let infos = unsafe {
            std::slice::from_raw_parts(buf.as_ptr().cast::<PRINTER_INFO_2W>(), returned as usize)
        };
        infos.iter().all(|p| p.cJobs == 0)
    }

    pub fn inspect_allowlisted_services(selected: &[&str]) -> ServicePauseSnapshot {
        let scm = match unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT) } {
            Ok(h) => h,
            Err(e) => {
                let code = e.code().0 as u32 & 0xFFFF;
                if code == ERROR_ACCESS_DENIED.0 {
                    return ServicePauseSnapshot::RequiresAdmin;
                }
                return ServicePauseSnapshot::Candidates {
                    targets: Vec::new(),
                    skipped_notes: vec![format!("OpenSCManagerW error: {e}")],
                };
            }
        };
        let _scm_guard = ScGuard(scm);

        let mut targets = Vec::new();
        let mut skipped_notes = Vec::new();
        let mut access_denied_count = 0usize;

        for &svc_name in selected {
            if !is_allowlisted_service(svc_name) {
                continue;
            }
            let wide = to_wide(svc_name);
            // Notice: NEVER request SERVICE_CHANGE_CONFIG! StartType is strictly untouchable.
            let svc = match unsafe {
                OpenServiceW(
                    scm,
                    PCWSTR(wide.as_ptr()),
                    SERVICE_QUERY_STATUS | SERVICE_ENUMERATE_DEPENDENTS | SERVICE_STOP | SERVICE_START,
                )
            } {
                Ok(h) => h,
                Err(e) => {
                    let code = e.code().0 as u32 & 0xFFFF;
                    if code == ERROR_ACCESS_DENIED.0 {
                        access_denied_count += 1;
                    } else {
                        skipped_notes.push(format!("{svc_name}: unavailable"));
                    }
                    continue;
                }
            };
            let _svc_guard = ScGuard(svc);

            match query_service_state(svc) {
                Some(state) if state == SERVICE_RUNNING.0 => {}
                Some(_) => {
                    skipped_notes.push(format!("{svc_name}: already stopped"));
                    continue;
                }
                None => {
                    skipped_notes.push(format!("{svc_name}: status unreadable"));
                    continue;
                }
            }

            if matches!(has_active_dependents(svc), Ok(true) | Err(_)) {
                skipped_notes.push(format!("{svc_name}: has active dependents"));
                continue;
            }

            if svc_name.eq_ignore_ascii_case("Spooler") && !is_print_queue_empty() {
                skipped_notes.push("Spooler: active print jobs detected".to_string());
                continue;
            }

            targets.push(svc_name.to_string());
        }

        if targets.is_empty() && access_denied_count == selected.len() {
            return ServicePauseSnapshot::RequiresAdmin;
        }

        ServicePauseSnapshot::Candidates {
            targets,
            skipped_notes,
        }
    }

    pub fn stop_selected_services(
        targets: &[String],
        skipped_notes: &[String],
    ) -> TweakApplyResult {
        let scm = match unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT) } {
            Ok(h) => h,
            Err(e) => {
                let code = e.code().0 as u32 & 0xFFFF;
                let outcome = if code == ERROR_ACCESS_DENIED.0 {
                    DiffOutcome::RequiresAdmin
                } else {
                    DiffOutcome::Failed
                };
                return TweakApplyResult {
                    diff: make_diff(
                        TweakId::SafeServicePause,
                        outcome,
                        "Running",
                        "Unchanged",
                        None,
                        format!("OpenSCManagerW failed: {e}"),
                        0,
                    ),
                    journal_record: None,
                };
            }
        };
        let _scm_guard = ScGuard(scm);

        let mut stopped = Vec::new();
        let mut notes = skipped_notes.to_vec();
        let mut saw_access_denied = false;

        for svc_name in targets {
            if !is_allowlisted_service(svc_name) {
                continue;
            }
            let wide = to_wide(svc_name);
            let svc = match unsafe {
                OpenServiceW(
                    scm,
                    PCWSTR(wide.as_ptr()),
                    SERVICE_QUERY_STATUS | SERVICE_ENUMERATE_DEPENDENTS | SERVICE_STOP,
                )
            } {
                Ok(h) => h,
                Err(e) => {
                    let code = e.code().0 as u32 & 0xFFFF;
                    if code == ERROR_ACCESS_DENIED.0 {
                        saw_access_denied = true;
                    }
                    notes.push(format!("{svc_name}: open failed"));
                    continue;
                }
            };
            let _svc_guard = ScGuard(svc);

            // Re-check running state + active dependents right before stopping.
            if query_service_state(svc) != Some(SERVICE_RUNNING.0) {
                notes.push(format!("{svc_name}: no longer running"));
                continue;
            }
            if matches!(has_active_dependents(svc), Ok(true) | Err(_)) {
                notes.push(format!("{svc_name}: active dependent appeared"));
                continue;
            }

            let mut status = SERVICE_STATUS::default();
            if let Err(e) = unsafe { ControlService(svc, SERVICE_CONTROL_STOP, &mut status) } {
                let code = e.code().0 as u32 & 0xFFFF;
                if code == ERROR_ACCESS_DENIED.0 {
                    saw_access_denied = true;
                }
                notes.push(format!("{svc_name}: stop denied/failed"));
                continue;
            }

            // Wait up to 3s for service to reach SERVICE_STOPPED.
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                if query_service_state(svc) == Some(SERVICE_STOPPED.0) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            // Record any service we issued SERVICE_CONTROL_STOP on so revert always restarts it!
            stopped.push(svc_name.clone());
        }

        if stopped.is_empty() {
            let outcome = if saw_access_denied {
                DiffOutcome::RequiresAdmin
            } else {
                DiffOutcome::NotApplicable
            };
            return TweakApplyResult {
                diff: make_diff(
                    TweakId::SafeServicePause,
                    outcome,
                    "Allowlisted services unchanged",
                    if saw_access_denied {
                        "Skipped (Requires Administrator)"
                    } else {
                        "Unchanged"
                    },
                    None,
                    if notes.is_empty() {
                        "No services were paused.".to_string()
                    } else {
                        notes.join("; ")
                    },
                    0,
                ),
                journal_record: None,
            };
        }

        let count = stopped.len();
        let list = stopped.join(", ");
        let extra = if notes.is_empty() {
            String::new()
        } else {
            format!(" Skipped: {}.", notes.join("; "))
        };

        TweakApplyResult {
            diff: make_diff(
                TweakId::SafeServicePause,
                DiffOutcome::Applied,
                format!("Running: {list}"),
                format!("Paused (runtime only): {list}"),
                None,
                format!(
                    "Stopped {list} via SERVICE_CONTROL_STOP (StartType untouched).{extra}"
                ),
                count,
            ),
            journal_record: Some(TweakJournalRecord::SafeServicePause {
                record: ServicePauseRecord {
                    stopped_services: stopped,
                },
            }),
        }
    }

    pub fn verify_services_stopped(services: &[String]) -> bool {
        let Ok(scm) = (unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT) }) else {
            return false;
        };
        let _scm_guard = ScGuard(scm);
        for svc_name in services {
            let wide = to_wide(svc_name);
            let Ok(svc) =
                (unsafe { OpenServiceW(scm, PCWSTR(wide.as_ptr()), SERVICE_QUERY_STATUS) })
            else {
                return false;
            };
            let _svc_guard = ScGuard(svc);
            if query_service_state(svc) != Some(SERVICE_STOPPED.0) {
                return false;
            }
        }
        true
    }

    pub fn restart_stopped_services(services: &[String]) -> TweakRevertResult {
        let scm = match unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT) } {
            Ok(h) => h,
            Err(e) => {
                return TweakRevertResult {
                    diff: make_diff(
                        TweakId::SafeServicePause,
                        DiffOutcome::Failed,
                        format!("Paused: {}", services.join(", ")),
                        "Restart failed",
                        Some(false),
                        format!("OpenSCManagerW failed during revert: {e}"),
                        0,
                    ),
                };
            }
        };
        let _scm_guard = ScGuard(scm);

        let mut restarted = Vec::new();
        let mut failed = Vec::new();

        for svc_name in services.iter().rev() {
            if !is_allowlisted_service(svc_name) {
                continue;
            }
            let wide = to_wide(svc_name);
            let svc = match unsafe {
                OpenServiceW(
                    scm,
                    PCWSTR(wide.as_ptr()),
                    SERVICE_START | SERVICE_QUERY_STATUS,
                )
            } {
                Ok(h) => h,
                Err(e) => {
                    failed.push(format!("{svc_name} ({e})"));
                    continue;
                }
            };
            let _svc_guard = ScGuard(svc);

            let start_res = unsafe { StartServiceW(svc, None) };
            let accepted = match start_res {
                Ok(()) => true,
                Err(e) => (e.code().0 as u32 & 0xFFFF) == ERROR_SERVICE_ALREADY_RUNNING.0,
            };

            if !accepted {
                failed.push(format!("{svc_name} (StartServiceW error)"));
                continue;
            }

            // Wait briefly for RUNNING or START_PENDING confirmation.
            let deadline = Instant::now() + Duration::from_secs(3);
            let mut confirmed = false;
            while Instant::now() < deadline {
                match query_service_state(svc) {
                    Some(s) if s == SERVICE_RUNNING.0 => {
                        confirmed = true;
                        break;
                    }
                    Some(s) if s == SERVICE_START_PENDING.0 => {
                        confirmed = true;
                        thread::sleep(Duration::from_millis(100));
                    }
                    _ => thread::sleep(Duration::from_millis(100)),
                }
            }

            if confirmed {
                restarted.push(svc_name.clone());
            } else {
                failed.push(format!("{svc_name} (did not confirm running)"));
            }
        }

        let all_ok = failed.is_empty();
        let detail = if all_ok {
            format!(
                "Restarted and verified all paused services: {}.",
                restarted.join(", ")
            )
        } else {
            format!(
                "Restarted: [{}]; Failed: [{}].",
                restarted.join(", "),
                failed.join(", ")
            )
        };

        TweakRevertResult {
            diff: make_diff(
                TweakId::SafeServicePause,
                if all_ok {
                    DiffOutcome::VerifiedRestored
                } else {
                    DiffOutcome::Warning
                },
                format!("Paused: {}", services.join(", ")),
                format!("Running: {}", restarted.join(", ")),
                Some(all_ok),
                detail,
                restarted.len(),
            ),
        }
    }
}
