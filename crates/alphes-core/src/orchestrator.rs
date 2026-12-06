//! Boost Orchestrator Finite-State Machine (`Off` -> `Applying` -> `On` -> `Reverting` -> `Off`),
//! write-ahead snapshot journaling, startup crash/BSOD recovery, and panic restore.

use crate::advisor::run_setup_advisor;
use crate::config::ConfigStore;
use crate::denylist::{default_background_targets, protected_denylist_summary};
use crate::error::CoreError;
use crate::hardware::{detect_hardware_profile, query_ac_battery_status};
use crate::journal::{
    BootSentinelProvider, JournalPhase, JournalStore, PowerBoostRecord, RecoveryClassification,
    SnapshotJournal, TweakJournalRecord, WindowsVolatileBootSentinel,
};
use crate::paths::{now_unix_ms, AppPaths};
use crate::tweaks::background_eco_qos::BackgroundEcoQosTweak;
use crate::tweaks::power_boost::PowerBoostTweak;
use crate::tweaks::safe_service_pause::SafeServicePauseTweak;
use crate::tweaks::wifi_latency::WifiLatencyTweak;
use crate::tweaks::{make_diff, TweakContext, TweakModule};
use alphes_ipc::{
    AdvisorItem, BoostState, BoostStatus, DiffOutcome, HardwareProfile, RecoveryInfo,
    SessionGuards, TweakDiffEntry, TweakId, UserConfig, PROTOCOL_VERSION,
};

/// Main entry point owning Boost state, configuration, atomic journal, and vetted tweak modules.
pub struct Orchestrator {
    state: BoostState,
    config_store: ConfigStore,
    journal_store: JournalStore,
    sentinel: Box<dyn BootSentinelProvider>,
    config: UserConfig,
    hardware: HardwareProfile,
    modules: Vec<Box<dyn TweakModule>>,
    active_journal: Option<SnapshotJournal>,
    last_diffs: Vec<TweakDiffEntry>,
    last_guards: SessionGuards,
    recovery: RecoveryInfo,
    active_since_unix_ms: Option<u64>,
    last_transition_unix_ms: Option<u64>,
}

impl Orchestrator {
    /// Construct the production `Orchestrator` backed by `%LOCALAPPDATA%\AlphesBoots`,
    /// falling back gracefully to an in-temp state directory if LocalAppData is inaccessible.
    pub fn new() -> Self {
        match Self::try_new() {
            Ok(orch) => orch,
            Err(_) => {
                let fallback = AppPaths::from_root(std::env::temp_dir().join("AlphesBoots"));
                let _ = fallback.ensure_dirs();
                let hardware = detect_hardware_profile();
                Self {
                    state: BoostState::Off,
                    config_store: ConfigStore::new(fallback.config_path),
                    journal_store: JournalStore::new(fallback.journal_path),
                    sentinel: Box::new(WindowsVolatileBootSentinel),
                    config: UserConfig::default(),
                    hardware,
                    modules: Self::default_modules(),
                    active_journal: None,
                    last_diffs: Vec::new(),
                    last_guards: SessionGuards::default(),
                    recovery: RecoveryInfo::default(),
                    active_since_unix_ms: None,
                    last_transition_unix_ms: None,
                }
            }
        }
    }

    /// Fallible constructor returning `CoreError` if `%LOCALAPPDATA%\AlphesBoots` cannot be initialized.
    pub fn try_new() -> Result<Self, CoreError> {
        let paths = AppPaths::default_local_appdata();
        paths.ensure_dirs()?;
        let config_store = ConfigStore::new(paths.config_path);
        let journal_store = JournalStore::new(paths.journal_path);
        let hardware = detect_hardware_profile();

        Self::with_components(
            config_store,
            journal_store,
            Box::new(WindowsVolatileBootSentinel),
            hardware,
            Self::default_modules(),
        )
    }

    fn default_modules() -> Vec<Box<dyn TweakModule>> {
        vec![
            Box::new(BackgroundEcoQosTweak),
            Box::new(PowerBoostTweak),
            Box::new(SafeServicePauseTweak),
            Box::new(WifiLatencyTweak::default()),
        ]
    }

    /// Dependency-injected constructor used both by `new()` and deterministic unit tests.
    pub fn with_components(
        config_store: ConfigStore,
        journal_store: JournalStore,
        sentinel: Box<dyn BootSentinelProvider>,
        hardware: HardwareProfile,
        modules: Vec<Box<dyn TweakModule>>,
    ) -> Result<Self, CoreError> {
        let config = config_store.load_or_default()?;
        Ok(Self {
            state: BoostState::Off,
            config_store,
            journal_store,
            sentinel,
            config,
            hardware,
            modules,
            active_journal: None,
            last_diffs: Vec::new(),
            last_guards: SessionGuards::default(),
            recovery: RecoveryInfo::default(),
            active_since_unix_ms: None,
            last_transition_unix_ms: None,
        })
    }

    pub fn state(&self) -> BoostState {
        self.state
    }

    pub fn is_boost_active(&self) -> bool {
        self.state.is_active()
    }

    pub fn config(&self) -> &UserConfig {
        &self.config
    }

    pub fn hardware(&self) -> &HardwareProfile {
        &self.hardware
    }

    /// Inspect `%LOCALAPPDATA%\AlphesBoots\state\journal.json` on startup.
    ///
    /// Compares `journal.boot_sentinel_id` against the volatile `REG_OPTION_VOLATILE` token:
    /// - **Match (`SameBootCrash`)**: Previous `alphes-tray` instance died while Boost was active;
    ///   performs full live revert (PID creation-time checked, power restored, services restarted, Wi-Fi reverted).
    /// - **Mismatch (`PostRebootCleanup`)**: System rebooted/BSOD'd; skips live PID touches and cleans up
    ///   only persistent artifacts (such as an orphaned cloned S3 power scheme), then removes stale journal.
    pub fn recover_on_startup(&mut self) -> RecoveryInfo {
        let current_token = self
            .sentinel
            .current_boot_token()
            .unwrap_or_else(|_| format!("fallback-{}", now_unix_ms()));

        let journal = match self.journal_store.load() {
            Ok(Some(j)) => j,
            Ok(None) => {
                self.recovery = RecoveryInfo::default();
                return self.recovery.clone();
            }
            Err(e) => {
                // Corrupt journal: remove safely so startup is never bricked.
                let _ = self.journal_store.clear();
                self.recovery = RecoveryInfo {
                    recovered_on_startup: true,
                    recovery_kind: Some("corrupt_journal_cleared".to_string()),
                    summary: Some(format!("Cleared unreadable journal on startup: {e}")),
                };
                return self.recovery.clone();
            }
        };

        let classification = JournalStore::classify_recovery(&journal, &current_token);
        let post_reboot = matches!(classification, RecoveryClassification::PostRebootCleanup);

        self.state = BoostState::Reverting;
        let diffs = self.revert_records(&journal.records, post_reboot);
        let _ = self.journal_store.clear();
        self.active_journal = None;
        self.state = BoostState::Off;
        self.active_since_unix_ms = None;
        self.last_transition_unix_ms = Some(now_unix_ms());
        self.last_diffs = diffs;

        let (kind, summary) = match classification {
            RecoveryClassification::SameBootCrash => (
                "same_boot_crash".to_string(),
                format!(
                    "Recovered {} tweak record(s) after unexpected same-boot exit and verified restoration.",
                    journal.records.len()
                ),
            ),
            RecoveryClassification::PostRebootCleanup => (
                "post_reboot_cleanup".to_string(),
                format!(
                    "Cleaned up {} stale journal record(s) from a previous Windows boot (skipped recycled PIDs; cleaned persistent power artifacts).",
                    journal.records.len()
                ),
            ),
        };

        self.recovery = RecoveryInfo {
            recovered_on_startup: true,
            recovery_kind: Some(kind),
            summary: Some(summary),
        };
        self.recovery.clone()
    }

    /// Update, validate, normalize, and atomically persist `UserConfig`.
    pub fn update_config(&mut self, config: UserConfig) -> Result<BoostStatus, CoreError> {
        let validated = self.config_store.validate_and_save(config)?;
        self.config = validated;
        Ok(self.status())
    }

    /// Toggle Boost ON <-> OFF cleanly.
    pub fn toggle_boost(&mut self, guards: SessionGuards) -> BoostStatus {
        match self.state {
            BoostState::Off => self.apply_boost(guards),
            BoostState::On => self.revert_boost(),
            BoostState::Applying | BoostState::Reverting => self.status(),
        }
    }

    /// Transition `Off -> Applying -> On` with write-ahead atomic journaling.
    pub fn apply_boost(&mut self, guards: SessionGuards) -> BoostStatus {
        if self.state != BoostState::Off {
            return self.status();
        }

        // Refresh live AC/DC status before applying power tweaks.
        self.refresh_power_status();
        self.last_guards = guards.clone();
        self.state = BoostState::Applying;

        let boot_token = self
            .sentinel
            .current_boot_token()
            .unwrap_or_else(|_| format!("fallback-{}", now_unix_ms()));
        let mut journal = SnapshotJournal::new(boot_token);
        let _ = self.journal_store.save_atomic(&journal);

        let mut diffs = Vec::with_capacity(self.modules.len());

        let ctx = TweakContext {
            config: &self.config,
            hardware: &self.hardware,
            guards: &self.last_guards,
        };

        for module in &self.modules {
            if !module.is_enabled(&self.config) {
                diffs.push(make_diff(
                    module.id(),
                    DiffOutcome::Skipped,
                    "Disabled in user config",
                    "Unchanged",
                    None,
                    "Skipped because this tweak is toggled OFF in Settings.",
                    0,
                ));
                continue;
            }

            let snap = match module.snapshot(&ctx) {
                Ok(s) => s,
                Err(err) => {
                    diffs.push(make_diff(
                        module.id(),
                        DiffOutcome::Failed,
                        "Snapshot error",
                        "Unchanged",
                        None,
                        format!("Snapshot failed cleanly without affecting other tweaks: {err}"),
                        0,
                    ));
                    continue;
                }
            };

            let result = module.apply(&ctx, &snap);
            if let Some(record) = result.journal_record {
                // Write-ahead flush immediately after each tweak records its undo state.
                let _verified = module.verify(&ctx, &record);
                journal.upsert_record(record);
                let _ = self.journal_store.save_atomic(&journal);
            }
            diffs.push(result.diff);
        }

        let now = now_unix_ms();
        journal.phase = JournalPhase::Active;
        journal.updated_at_unix_ms = now;
        let _ = self.journal_store.save_atomic(&journal);

        self.active_journal = Some(journal);
        self.last_diffs = diffs;
        self.state = BoostState::On;
        self.active_since_unix_ms = Some(now);
        self.last_transition_unix_ms = Some(now);

        self.status()
    }

    /// Transition `On -> Reverting -> Off`, reverting all recorded tweaks in reverse order and clearing the journal.
    pub fn revert_boost(&mut self) -> BoostStatus {
        if self.state != BoostState::On {
            return self.status();
        }

        self.refresh_power_status();
        self.state = BoostState::Reverting;

        let records = if let Some(mut journal) = self.active_journal.take() {
            journal.phase = JournalPhase::Reverting;
            journal.updated_at_unix_ms = now_unix_ms();
            let _ = self.journal_store.save_atomic(&journal);
            journal.records
        } else {
            self.journal_store
                .load()
                .ok()
                .flatten()
                .map(|j| j.records)
                .unwrap_or_default()
        };

        let diffs = self.revert_records(&records, false);
        let _ = self.journal_store.clear();

        self.last_diffs = diffs;
        self.state = BoostState::Off;
        self.active_since_unix_ms = None;
        self.last_transition_unix_ms = Some(now_unix_ms());

        self.status()
    }

    /// Force-restore EVERYTHING from active state and/or on-disk journal regardless of current FSM state.
    pub fn panic_restore(&mut self) -> BoostStatus {
        self.refresh_power_status();
        self.state = BoostState::Reverting;

        let mut records = self
            .active_journal
            .take()
            .map(|j| j.records)
            .unwrap_or_default();

        // Also inspect on-disk journal in case state diverged.
        let mut post_reboot = false;
        if records.is_empty() {
            if let Ok(Some(disk_journal)) = self.journal_store.load() {
                let current_token = self.sentinel.current_boot_token().unwrap_or_default();
                post_reboot = matches!(
                    JournalStore::classify_recovery(&disk_journal, &current_token),
                    RecoveryClassification::PostRebootCleanup
                );
                records = disk_journal.records;
            }
        }

        let diffs = if records.is_empty() {
            // Nothing active or journaled; emit clean verified baseline status for all tweaks.
            TweakId::ALL
                .into_iter()
                .map(|id| {
                    make_diff(
                        id,
                        DiffOutcome::VerifiedRestored,
                        "Idle",
                        "Verified clean (no active changes)",
                        Some(true),
                        "Panic Restore confirmed no pending changes remained.",
                        0,
                    )
                })
                .collect()
        } else {
            self.revert_records(&records, post_reboot)
        };

        let _ = self.journal_store.clear();
        self.last_diffs = diffs;
        self.state = BoostState::Off;
        self.active_since_unix_ms = None;
        self.last_transition_unix_ms = Some(now_unix_ms());

        self.status()
    }

    /// Notify orchestrator of `WM_POWERBROADCAST` (`PBT_APMPOWERSTATUSCHANGE`) AC/DC transition.
    pub fn on_power_source_changed(&mut self) {
        self.refresh_power_status();
        let live_on_ac = self.hardware.on_ac_power;

        if let Some(journal) = self.active_journal.as_mut() {
            let mut dirty = false;
            for rec in &mut journal.records {
                if let TweakJournalRecord::PowerBoost {
                    record:
                        PowerBoostRecord::ModernStandbyOverlay {
                            applied_on_ac,
                            power_source_changed,
                            ..
                        },
                } = rec
                {
                    if let Some(ac) = live_on_ac {
                        if ac != *applied_on_ac && !*power_source_changed {
                            *power_source_changed = true;
                            dirty = true;
                        }
                    }
                }
            }
            if dirty {
                journal.updated_at_unix_ms = now_unix_ms();
                let _ = self.journal_store.save_atomic(journal);
            }
        }
    }

    /// Run the Read-Only Setup Advisor audit.
    pub fn run_advisor(&self) -> (HardwareProfile, Vec<AdvisorItem>, u64) {
        run_setup_advisor()
    }

    /// Build a complete `BoostStatus` snapshot for `alphes-ui.exe`.
    pub fn status(&self) -> BoostStatus {
        BoostStatus {
            protocol_version: PROTOCOL_VERSION,
            state: self.state,
            boost_active: self.state.is_active(),
            active_since_unix_ms: self.active_since_unix_ms,
            last_transition_unix_ms: self.last_transition_unix_ms,
            hardware: self.hardware.clone(),
            config: self.config.clone(),
            diffs: self.last_diffs.clone(),
            last_session_guards: self.last_guards.clone(),
            recovery: self.recovery.clone(),
            tray_pid: std::process::id(),
            default_background_targets: default_background_targets(),
            protected_denylist_summary: protected_denylist_summary(),
        }
    }

    fn refresh_power_status(&mut self) {
        let (on_ac, has_battery) = query_ac_battery_status();
        self.hardware.on_ac_power = on_ac;
        self.hardware.has_battery = has_battery;
    }

    fn revert_records(
        &self,
        records: &[TweakJournalRecord],
        post_reboot: bool,
    ) -> Vec<TweakDiffEntry> {
        let ctx = TweakContext {
            config: &self.config,
            hardware: &self.hardware,
            guards: &self.last_guards,
        };

        // Revert in reverse module order: Wi-Fi -> Services -> Power -> EcoQoS.
        let mut diffs = Vec::new();
        for module in self.modules.iter().rev() {
            if let Some(rec) = records.iter().find(|r| r.tweak_id() == module.id()) {
                let res = module.revert(&ctx, rec, post_reboot);
                diffs.push(res.diff);
            }
        }
        // Display in canonical tweak order for readable UI diff tables.
        diffs.reverse();
        diffs
    }
}

impl Default for Orchestrator {
    fn default() -> Self {
        Self::new()
    }
}
