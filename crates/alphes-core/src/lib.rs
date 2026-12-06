//! `alphes-core` — Reversible, anti-cheat-safe Windows 11 game boost engine.

pub mod advisor;
pub mod config;
pub mod denylist;
pub mod error;
pub mod hardware;
pub mod journal;
pub mod orchestrator;
pub mod paths;
pub mod tweaks;

pub use advisor::run_setup_advisor;
pub use config::{normalize_exe_name, sanitize_config, ConfigStore};
pub use denylist::{
    default_background_targets, evaluate_process_target, is_background_hog_target,
    is_hardcoded_denied_name, protected_denylist_summary, verify_pid_identity, ProcessDecision,
    DEFAULT_BACKGROUND_TARGETS,
};
pub use error::CoreError;
pub use hardware::{detect_dual_ccd_x3d, detect_hardware_profile, is_process_elevated};
pub use journal::{
    BootSentinelProvider, JournalPhase, JournalStore, PowerBoostRecord, ProcessEcoRecord,
    RecoveryClassification, ServicePauseRecord, SnapshotJournal, TweakJournalRecord,
    WifiLatencyRecord, WindowsVolatileBootSentinel, BOOT_SENTINEL_SUBKEY, BOOT_SENTINEL_VALUE,
};
pub use orchestrator::Orchestrator;
pub use paths::{now_unix_ms, write_file_atomic, AppPaths};
pub use tweaks::{TweakApplyResult, TweakContext, TweakModule, TweakRevertResult, TweakSnapshot};

#[cfg(test)]
mod tests;
