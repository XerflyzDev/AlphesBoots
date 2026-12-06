//! Comprehensive unit tests for `alphes-core`:
//! - Orchestrator FSM transitions & reverse-order revert
//! - Atomic write-ahead journal & `REG_OPTION_VOLATILE` boot-sentinel recovery (same-boot vs post-reboot)
//! - Immutable anti-cheat & critical OS denylist + PID-reuse guard
//! - Dual-CCD AMD X3D detector & PowerBoost safety bypass
//! - Strict service allowlist & non-admin graceful skip
//! - Config validation, normalization, and corrupt-file recovery
//! - Read-only Setup Advisor & FACEIT AC VBS/HVCI warning

use crate::advisor::run_setup_advisor;
use crate::config::{normalize_exe_name, ConfigStore};
use crate::denylist::{evaluate_process_target, is_hardcoded_denied_name, verify_pid_identity, ProcessDecision};
use crate::error::CoreError;
use crate::hardware::detect_dual_ccd_x3d;
use crate::journal::{
    BootSentinelProvider, JournalPhase, JournalStore, PowerBoostRecord, ProcessEcoRecord,
    RecoveryClassification, ServicePauseRecord, SnapshotJournal, TweakJournalRecord,
    WindowsVolatileBootSentinel,
};
use crate::orchestrator::Orchestrator;
use crate::paths::AppPaths;
use crate::tweaks::power_boost::{
    format_guid_parts, parse_guid_parts, PowerBoostTweak, BEST_PERFORMANCE_OVERLAY_STR,
    HIGH_PERFORMANCE_SCHEME_STR,
};
use crate::tweaks::safe_service_pause::{is_allowlisted_service, SafeServicePauseTweak};
use crate::tweaks::{
    make_diff, TweakApplyResult, TweakContext, TweakModule, TweakRevertResult, TweakSnapshot,
};
use alphes_ipc::{
    BoostState, DiffOutcome, HardwareProfile, PowerTopology, SessionGuards, TweakId, UserConfig,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempAppDir(PathBuf);

impl TempAppDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "alphes_core_test_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn paths(&self) -> AppPaths {
        AppPaths::from_root(self.0.clone())
    }
}

impl Drop for TempAppDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct MockSentinel {
    token: String,
}

impl BootSentinelProvider for MockSentinel {
    fn current_boot_token(&self) -> Result<String, CoreError> {
        Ok(self.token.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MockEvent {
    Apply(TweakId),
    Revert(TweakId, bool), // (id, post_reboot)
}

struct MockTweak {
    id: TweakId,
    events: Arc<Mutex<Vec<MockEvent>>>,
}

impl MockTweak {
    fn new(id: TweakId, events: Arc<Mutex<Vec<MockEvent>>>) -> Self {
        Self { id, events }
    }

    fn sample_record(&self) -> TweakJournalRecord {
        match self.id {
            TweakId::BackgroundEcoQos => TweakJournalRecord::BackgroundEcoQos {
                processes: vec![ProcessEcoRecord {
                    pid: 12345,
                    exe_name: "chrome.exe".to_string(),
                    creation_time_100ns: 999_888_777,
                    prev_priority_class: 0x20,
                }],
            },
            TweakId::PowerBoost => TweakJournalRecord::PowerBoost {
                record: PowerBoostRecord::ClassicS3ClonedScheme {
                    original_scheme_guid: "{381b4222-f694-41f0-9685-ff5bb260df2e}".to_string(),
                    cloned_scheme_guid: "{11111111-2222-3333-4444-555555555555}".to_string(),
                },
            },
            TweakId::SafeServicePause => TweakJournalRecord::SafeServicePause {
                record: ServicePauseRecord {
                    stopped_services: vec!["WSearch".to_string()],
                },
            },
            TweakId::WifiLatency => TweakJournalRecord::WifiLatency {
                record: crate::journal::WifiLatencyRecord {
                    interface_guids: vec!["{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}".to_string()],
                    previous_streaming_states: vec![false],
                },
            },
        }
    }
}

impl TweakModule for MockTweak {
    fn id(&self) -> TweakId {
        self.id
    }
    fn label(&self) -> &'static str {
        self.id.label()
    }
    fn category(&self) -> &'static str {
        self.id.category()
    }
    fn bottleneck_tag(&self) -> &'static str {
        self.id.bottleneck_tag()
    }
    fn is_enabled(&self, config: &UserConfig) -> bool {
        match self.id {
            TweakId::BackgroundEcoQos => config.tweaks.background_eco_qos,
            TweakId::PowerBoost => config.tweaks.power_boost,
            TweakId::SafeServicePause => config.tweaks.safe_service_pause,
            TweakId::WifiLatency => config.tweaks.wifi_latency,
        }
    }
    fn snapshot(&self, _ctx: &TweakContext<'_>) -> Result<TweakSnapshot, CoreError> {
        Ok(TweakSnapshot::None)
    }
    fn apply(&self, _ctx: &TweakContext<'_>, _snapshot: &TweakSnapshot) -> TweakApplyResult {
        self.events.lock().unwrap().push(MockEvent::Apply(self.id));
        TweakApplyResult {
            diff: make_diff(
                self.id,
                DiffOutcome::Applied,
                "Before",
                "After",
                None,
                "Mock applied",
                1,
            ),
            journal_record: Some(self.sample_record()),
        }
    }
    fn verify(&self, _ctx: &TweakContext<'_>, _record: &TweakJournalRecord) -> bool {
        true
    }
    fn revert(
        &self,
        _ctx: &TweakContext<'_>,
        _record: &TweakJournalRecord,
        post_reboot: bool,
    ) -> TweakRevertResult {
        self.events
            .lock()
            .unwrap()
            .push(MockEvent::Revert(self.id, post_reboot));
        TweakRevertResult {
            diff: make_diff(
                self.id,
                DiffOutcome::VerifiedRestored,
                "After",
                "Before",
                Some(true),
                if post_reboot {
                    "Mock post-reboot cleanup"
                } else {
                    "Mock live revert"
                },
                1,
            ),
        }
    }
}

fn mock_orchestrator(
    temp: &TempAppDir,
    boot_token: &str,
    events: Arc<Mutex<Vec<MockEvent>>>,
) -> Orchestrator {
    let paths = temp.paths();
    paths.ensure_dirs().unwrap();
    let modules: Vec<Box<dyn TweakModule>> = TweakId::ALL
        .into_iter()
        .map(|id| Box::new(MockTweak::new(id, Arc::clone(&events))) as Box<dyn TweakModule>)
        .collect();
    Orchestrator::with_components(
        ConfigStore::new(paths.config_path),
        JournalStore::new(paths.journal_path),
        Box::new(MockSentinel {
            token: boot_token.to_string(),
        }),
        HardwareProfile::default(),
        modules,
    )
    .expect("create mock orchestrator")
}

#[test]
fn fsm_apply_toggle_revert_order_and_journal_lifecycle() {
    let temp = TempAppDir::new("fsm");
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut orch = mock_orchestrator(&temp, "boot-session-1", Arc::clone(&events));

    assert_eq!(orch.state(), BoostState::Off);
    assert!(!temp.paths().journal_path.exists());

    // Apply boost -> transitions to On, writes atomic journal with Active phase.
    let status = orch.apply_boost(SessionGuards {
        foreground_pid: Some(4242),
        active_audio_pids: vec![8888],
    });
    assert_eq!(status.state, BoostState::On);
    assert!(status.boost_active);
    assert_eq!(status.diffs.len(), 4);
    assert!(temp.paths().journal_path.exists());

    let loaded_journal = JournalStore::new(temp.paths().journal_path)
        .load()
        .unwrap()
        .expect("journal persisted");
    assert_eq!(loaded_journal.phase, JournalPhase::Active);
    assert_eq!(loaded_journal.boot_sentinel_id, "boot-session-1");
    assert_eq!(loaded_journal.records.len(), 4);

    // Idempotent apply while already On does not double-apply tweaks.
    let before_len = events.lock().unwrap().len();
    let _ = orch.apply_boost(SessionGuards::default());
    assert_eq!(events.lock().unwrap().len(), before_len);

    // Toggle while On -> reverts in reverse order and deletes journal!
    let reverted = orch.toggle_boost(SessionGuards::default());
    assert_eq!(reverted.state, BoostState::Off);
    assert!(!reverted.boost_active);
    assert!(!temp.paths().journal_path.exists());

    let log = events.lock().unwrap().clone();
    assert_eq!(
        log,
        vec![
            MockEvent::Apply(TweakId::BackgroundEcoQos),
            MockEvent::Apply(TweakId::PowerBoost),
            MockEvent::Apply(TweakId::SafeServicePause),
            MockEvent::Apply(TweakId::WifiLatency),
            // Reverse order on revert!
            MockEvent::Revert(TweakId::WifiLatency, false),
            MockEvent::Revert(TweakId::SafeServicePause, false),
            MockEvent::Revert(TweakId::PowerBoost, false),
            MockEvent::Revert(TweakId::BackgroundEcoQos, false),
        ]
    );
}

#[test]
fn disabled_tweaks_are_skipped_without_mutating() {
    let temp = TempAppDir::new("disabled_tweak");
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut orch = mock_orchestrator(&temp, "boot-session-1", Arc::clone(&events));

    let mut cfg = orch.config().clone();
    cfg.tweaks.wifi_latency = false;
    cfg.tweaks.safe_service_pause = false;
    orch.update_config(cfg).expect("save config");

    let status = orch.apply_boost(SessionGuards::default());
    assert_eq!(status.state, BoostState::On);
    assert_eq!(
        events.lock().unwrap().as_slice(),
        &[
            MockEvent::Apply(TweakId::BackgroundEcoQos),
            MockEvent::Apply(TweakId::PowerBoost),
        ]
    );
    let skipped_count = status
        .diffs
        .iter()
        .filter(|d| d.outcome == DiffOutcome::Skipped)
        .count();
    assert_eq!(skipped_count, 2);
}

#[test]
fn startup_recovery_distinguishes_same_boot_crash_from_post_reboot() {
    // Case A: Same-boot crash (volatile boot token matches journal) -> post_reboot == false!
    {
        let temp = TempAppDir::new("same_boot_crash");
        let events1 = Arc::new(Mutex::new(Vec::new()));
        let mut crashed_instance = mock_orchestrator(&temp, "boot-token-AAA", Arc::clone(&events1));
        crashed_instance.apply_boost(SessionGuards::default());
        assert!(temp.paths().journal_path.exists());
        drop(crashed_instance); // Simulated crash without calling revert_boost()!

        let events2 = Arc::new(Mutex::new(Vec::new()));
        let mut restarted = mock_orchestrator(&temp, "boot-token-AAA", Arc::clone(&events2));
        let recovery = restarted.recover_on_startup();
        assert!(recovery.recovered_on_startup);
        assert_eq!(recovery.recovery_kind.as_deref(), Some("same_boot_crash"));
        assert!(!temp.paths().journal_path.exists());
        assert_eq!(restarted.state(), BoostState::Off);

        let log = events2.lock().unwrap().clone();
        assert_eq!(log.len(), 4);
        assert!(log.iter().all(|e| matches!(e, MockEvent::Revert(_, false))));
    }

    // Case B: Post-BSOD / reboot (volatile boot token vanished and rotated) -> post_reboot == true!
    {
        let temp = TempAppDir::new("post_reboot");
        let events1 = Arc::new(Mutex::new(Vec::new()));
        let mut prior_boot = mock_orchestrator(&temp, "boot-token-OLD", Arc::clone(&events1));
        prior_boot.apply_boost(SessionGuards::default());
        drop(prior_boot);

        let events2 = Arc::new(Mutex::new(Vec::new()));
        let mut new_boot = mock_orchestrator(&temp, "boot-token-NEW", Arc::clone(&events2));
        let recovery = new_boot.recover_on_startup();
        assert!(recovery.recovered_on_startup);
        assert_eq!(
            recovery.recovery_kind.as_deref(),
            Some("post_reboot_cleanup")
        );
        assert!(!temp.paths().journal_path.exists());

        let log = events2.lock().unwrap().clone();
        assert_eq!(log.len(), 4);
        assert!(log.iter().all(|e| matches!(e, MockEvent::Revert(_, true))));
    }
}

#[test]
fn panic_restore_cleans_up_stranded_journal_even_when_state_is_off() {
    let temp = TempAppDir::new("panic_restore");
    let events1 = Arc::new(Mutex::new(Vec::new()));
    let mut first = mock_orchestrator(&temp, "boot-token-P", Arc::clone(&events1));
    first.apply_boost(SessionGuards::default());
    drop(first);

    let events2 = Arc::new(Mutex::new(Vec::new()));
    let mut second = mock_orchestrator(&temp, "boot-token-P", Arc::clone(&events2));
    assert_eq!(second.state(), BoostState::Off);
    let status = second.panic_restore();
    assert_eq!(status.state, BoostState::Off);
    assert!(!temp.paths().journal_path.exists());
    assert_eq!(events2.lock().unwrap().len(), 4);
}

#[test]
fn journal_classify_helper_and_real_volatile_sentinel_consistency() {
    let journal = SnapshotJournal::new("tok-123".to_string());
    assert_eq!(
        JournalStore::classify_recovery(&journal, "tok-123"),
        RecoveryClassification::SameBootCrash
    );
    assert_eq!(
        JournalStore::classify_recovery(&journal, "tok-999"),
        RecoveryClassification::PostRebootCleanup
    );

    // Real Windows REG_OPTION_VOLATILE sentinel should persist identically across calls within this boot.
    let sentinel = WindowsVolatileBootSentinel;
    let t1 = sentinel
        .current_boot_token()
        .expect("read/create volatile sentinel");
    let t2 = sentinel
        .current_boot_token()
        .expect("re-read volatile sentinel");
    assert!(!t1.is_empty());
    assert_eq!(t1, t2);
}

#[test]
fn denylist_blocks_all_anticheat_os_defender_drivers_and_cannot_be_bypassed() {
    let mut cfg = UserConfig::default();
    // Even if a user mistakenly adds protected executables to extra_background_targets,
    // the hardcoded denylist MUST unconditionally block them!
    let protected_samples = [
        "vgc.exe",
        "vgtray.exe",
        "vanguard_helper.exe",
        "EasyAntiCheat.exe",
        "EasyAntiCheat_EOS.exe",
        "BEService.exe",
        "BEDaisy.exe",
        "BEClient_x64.exe",
        "ricochet_agent.exe",
        "FACEITClient.exe",
        "FACEITService.exe",
        "EAAntiCheat.GameService.exe",
        "MsMpEng.exe",
        "SecurityHealthService.exe",
        "csrss.exe",
        "lsass.exe",
        "dwm.exe",
        "explorer.exe",
        "audiodg.exe",
        "svchost.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "smss.exe",
        "System",
        "NVDisplay.Container.exe",
        "RadeonSoftware.exe",
        "AlphesBoots.exe",
        "alphesboots.exe",
        "ALPHESBOOTS.EXE",
        "AlphesBoots-v0.1.1.exe",
        "alphes-tray.exe",
        "alphes-ui.exe",
    ];

    cfg.extra_background_targets = protected_samples.iter().map(|s| (*s).to_string()).collect();

    for exe in protected_samples {
        assert!(
            is_hardcoded_denied_name(exe),
            "expected hardcoded denylist to reject {exe}"
        );
        let decision = evaluate_process_target(5000, exe, Some(1), 9999, &cfg, &SessionGuards::default());
        assert_eq!(
            decision,
            ProcessDecision::DeniedHardcoded,
            "expected evaluate_process_target to deny {exe}"
        );
    }
}

#[test]
fn process_guards_protect_session0_self_foreground_audio_whitelist_and_games() {
    let cfg = UserConfig::default();
    let guards = SessionGuards {
        foreground_pid: Some(2001),
        active_audio_pids: vec![2002],
    };

    // Session 0 is always denied even for chrome.exe
    assert_eq!(
        evaluate_process_target(3000, "chrome.exe", Some(0), 9999, &cfg, &guards),
        ProcessDecision::DeniedSessionZero
    );
    // PID 0 / PID 4 denied
    assert_eq!(
        evaluate_process_target(4, "chrome.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::DeniedSessionZero
    );
    // Own PID denied
    assert_eq!(
        evaluate_process_target(9999, "chrome.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::DeniedSelfPid
    );
    // Foreground PID protected even if it's chrome.exe
    assert_eq!(
        evaluate_process_target(2001, "chrome.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::ProtectedForeground
    );
    // Active WASAPI audio PID protected even if it's chrome.exe (e.g., YouTube/Twitch/Spotify web)
    assert_eq!(
        evaluate_process_target(2002, "chrome.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::ProtectedActiveAudio
    );
    // User-whitelisted app protected
    assert_eq!(
        evaluate_process_target(2003, "Discord.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::ProtectedUserWhitelist
    );
    // Games are NEVER targeted (invert-the-problem allowlist)
    assert_eq!(
        evaluate_process_target(
            2004,
            "VALORANT-Win64-Shipping.exe",
            Some(1),
            9999,
            &cfg,
            &guards
        ),
        ProcessDecision::NotTargeted
    );
    assert_eq!(
        evaluate_process_target(2005, "cs2.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::NotTargeted
    );
    // Background hog in Session 1+ without guards IS targeted
    assert_eq!(
        evaluate_process_target(2006, "chrome.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::TargetBackgroundHog
    );
    assert_eq!(
        evaluate_process_target(2007, "steamwebhelper.exe", Some(1), 9999, &cfg, &guards),
        ProcessDecision::TargetBackgroundHog
    );
}

#[test]
fn pid_reuse_identity_guard_rejects_mismatched_or_zero_creation_time() {
    assert!(verify_pid_identity(133_500_000_000_000_000, 133_500_000_000_000_000));
    assert!(!verify_pid_identity(133_500_000_000_000_000, 133_500_000_000_000_001));
    assert!(!verify_pid_identity(0, 0));
    assert!(!verify_pid_identity(0, 12345));
}

#[test]
fn dual_ccd_amd_x3d_detector_accuracy_and_power_boost_bypass() {
    // Dual-CCD X3D CPUs MUST trigger protective bypass
    for brand in [
        "AMD Ryzen 9 7900X3D 12-Core Processor",
        "AMD Ryzen 9 7950X3D 16-Core Processor",
        "AMD Ryzen 9 9900X3D 12-Core Processor",
        "AMD Ryzen 9 9950X3D 16-Core Processor",
        "AMD Ryzen 9 7945HX3D with Radeon Graphics",
    ] {
        assert!(
            detect_dual_ccd_x3d(brand).is_some(),
            "expected Dual-CCD X3D bypass for {brand}"
        );
    }

    // Single-CCD X3D and Intel CPUs must NOT falsely trigger Dual-CCD X3D bypass
    for brand in [
        "AMD Ryzen 7 5800X3D 8-Core Processor",
        "AMD Ryzen 7 7800X3D 8-Core Processor",
        "AMD Ryzen 7 9800X3D 8-Core Processor",
        "13th Gen Intel(R) Core(TM) i7-13700K",
        "Intel(R) Core(TM) Ultra 9 285K",
    ] {
        assert!(
            detect_dual_ccd_x3d(brand).is_none(),
            "did not expect Dual-CCD X3D bypass for {brand}"
        );
    }

    // Verify PowerBoostTweak explicitly reports BypassedSafety on Dual-CCD X3D
    let cfg = UserConfig::default();
    let hw = HardwareProfile {
        cpu_brand: "AMD Ryzen 9 7950X3D 16-Core Processor".to_string(),
        is_dual_ccd_x3d: true,
        x3d_guard_reason: detect_dual_ccd_x3d("AMD Ryzen 9 7950X3D 16-Core Processor"),
        power_topology: PowerTopology::ClassicS3,
        ..Default::default()
    };
    let guards = SessionGuards::default();
    let ctx = TweakContext {
        config: &cfg,
        hardware: &hw,
        guards: &guards,
    };
    let tweak = PowerBoostTweak;
    let snap = tweak.snapshot(&ctx).expect("snapshot");
    let applied = tweak.apply(&ctx, &snap);
    assert_eq!(applied.diff.outcome, DiffOutcome::BypassedSafety);
    assert!(applied.journal_record.is_none());
}

#[test]
fn guid_roundtrip_and_service_allowlist_and_non_admin_skip() {
    for guid in [BEST_PERFORMANCE_OVERLAY_STR, HIGH_PERFORMANCE_SCHEME_STR] {
        let (d1, d2, d3, d4) = parse_guid_parts(guid).expect("parse standard GUID");
        assert_eq!(format_guid_parts(d1, d2, d3, d4), guid);
    }

    // Strict service allowlist check
    assert!(is_allowlisted_service("WSearch"));
    assert!(is_allowlisted_service("BITS"));
    assert!(is_allowlisted_service("Spooler"));
    assert!(is_allowlisted_service("DiagTrack"));
    for forbidden in ["DoSvc", "vgc", "WinDefend", "Audiosrv", "RpcSs", "SysMain"] {
        assert!(!is_allowlisted_service(forbidden));
    }

    // Non-admin SafeServicePause cleanly reports RequiresAdmin without erroring
    let cfg = UserConfig::default();
    let hw = HardwareProfile {
        is_elevated_admin: false,
        ..Default::default()
    };
    let guards = SessionGuards::default();
    let ctx = TweakContext {
        config: &cfg,
        hardware: &hw,
        guards: &guards,
    };
    let svc_tweak = SafeServicePauseTweak;
    let snap = svc_tweak.snapshot(&ctx).expect("snapshot");
    let res = svc_tweak.apply(&ctx, &snap);
    assert_eq!(res.diff.outcome, DiffOutcome::RequiresAdmin);
    assert!(res.journal_record.is_none());
}

#[test]
fn config_store_normalization_validation_and_corrupt_recovery() {
    let temp = TempAppDir::new("config");
    let store = ConfigStore::new(temp.paths().config_path);

    // First load writes defaults cleanly.
    let initial = store.load_or_default().expect("load defaults");
    assert_eq!(initial, UserConfig::default());

    // Normalization trims paths, lowercases, appends .exe when extension absent, deduplicates.
    assert_eq!(
        normalize_exe_name(r#" "C:\Program Files\Discord\Discord.EXE" "#).as_deref(),
        Some("discord.exe")
    );
    assert_eq!(normalize_exe_name("spotify").as_deref(), Some("spotify.exe"));

    let mut updated = initial.clone();
    updated.hotkey = "ctrl+shift+f8".to_string();
    updated.process_whitelist = vec![
        "OBS64.EXE".to_string(),
        r"C:\Apps\obs64.exe".to_string(),
        "spotify".to_string(),
    ];
    let saved = store.validate_and_save(updated).expect("valid config");
    assert_eq!(saved.hotkey, "Ctrl+Shift+F8");
    assert_eq!(
        saved.process_whitelist,
        vec!["obs64.exe".to_string(), "spotify.exe".to_string()]
    );

    // Invalid hotkey (missing modifier) must be rejected.
    let mut bad = saved.clone();
    bad.hotkey = "B".to_string();
    assert!(store.validate_and_save(bad).is_err());

    // Corrupt file on disk triggers clean backup + fallback to defaults.
    fs::write(store.path(), "{ not valid json !!!").unwrap();
    let recovered = store.load_or_default().expect("recover corrupt config");
    assert_eq!(recovered, UserConfig::default());
}

#[test]
fn setup_advisor_reports_all_checks_and_faceit_vbs_warning() {
    let (_hw, items, ts) = run_setup_advisor();
    assert!(ts > 0);
    let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
    assert!(ids.contains(&"monitor_refresh_rate"));
    assert!(ids.contains(&"game_mode"));
    assert!(ids.contains(&"hags"));
    assert!(ids.contains(&"vbs_hvci"));
    assert!(ids.contains(&"gaming_dnd"));
    assert!(ids.contains(&"hardware_topology"));

    let vbs_item = items.iter().find(|i| i.id == "vbs_hvci").unwrap();
    let warning = vbs_item
        .security_or_ac_warning
        .as_deref()
        .expect("VBS/HVCI MUST include explicit FACEIT AC & security warning");
    assert!(warning.contains("FACEIT"));
}
