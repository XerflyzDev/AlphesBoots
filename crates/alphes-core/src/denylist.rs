//! Hardcoded immutable Anti-Cheat & Critical OS Denylist + Curated Background Targets.
//!
//! Safety Model ("Invert the Problem"):
//! 1. `background_eco_qos` ONLY considers processes whose image name matches our curated
//!    background hog list (browsers, web helpers, updaters, cloud sync, RGB/Electron bloat)
//!    plus explicit user `extra_background_targets`. It NEVER scans or opens handles to games.
//! 2. Even if a user adds a protected process to `extra_background_targets`, the hardcoded
//!    denylist, Session 0 boundary, self-PID guard, user whitelist, foreground PID guard,
//!    and active WASAPI audio PID guard ALWAYS win unconditionally.

use alphes_ipc::{SessionGuards, UserConfig};

/// Curated default background hogs eligible for safe EcoQoS + IDLE_PRIORITY_CLASS containment.
/// Notice: Games, Discord, OBS, Spotify, anti-cheats, drivers, and OS binaries are NOT in this list.
pub const DEFAULT_BACKGROUND_TARGETS: &[&str] = &[
    // Browsers (any browser process actively playing audio or in foreground is still protected dynamically!)
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "opera_gx.exe",
    "vivaldi.exe",
    "arc.exe",
    // Launcher embedded browser helpers (NEVER game executables or anti-cheat!)
    "steamwebhelper.exe",
    "epicwebhelper.exe",
    // Cloud sync & background updaters
    "onedrive.exe",
    "dropbox.exe",
    "googledrivefs.exe",
    "googleupdate.exe",
    "microsoftedgeupdate.exe",
    "creative cloud.exe",
    "ccxprocess.exe",
    "adobearm.exe",
    // RGB / peripheral / Electron background suites
    "icue.exe",
    "lghub_agent.exe",
    "razercentral.exe",
    "razer synapse 3.exe",
    "armourycrate.exe",
    "nzxt cam.exe",
    "teams.exe",
    "ms-teams.exe",
    "slack.exe",
    "notion.exe",
];

/// Exact executable names permanently protected from ANY process modification.
const HARDCODED_DENYLIST_EXACT: &[&str] = &[
    // Anti-cheat daemons & trays (Vanguard, EAC, BattlEye, Ricochet, FACEIT, EA Javelin, etc.)
    "vgc.exe",
    "vgtray.exe",
    "beservice.exe",
    "bedaisy.exe",
    "faceitclient.exe",
    "faceitservice.exe",
    "gamemon.des",
    "gamemon64.des",
    "pnkbstra.exe",
    "pnkbstrb.exe",
    "xhunter1.exe",
    "xcorona.exe",
    "equ8_anticheat.exe",
    // Windows Defender & Security
    "msmpeng.exe",
    "mpcmdrun.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "smartscreen.exe",
    "sgrmbroker.exe",
    "msseces.exe",
    // Critical Windows OS processes
    "system",
    "registry",
    "idle",
    "memory compression",
    "ntoskrnl.exe",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "dwm.exe",
    "explorer.exe",
    "audiodg.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "ctfmon.exe",
    "conhost.exe",
    "runtimebroker.exe",
    "dllhost.exe",
    "spoolsv.exe",
    "searchindexer.exe",
    "wudfhost.exe",
    "dashost.exe",
    "werfault.exe",
    // GPU drivers & runtime containers (NVIDIA, AMD, Intel)
    "nvdisplay.container.exe",
    "nvcontainer.exe",
    "nvidia share.exe",
    "nvidia web helper.exe",
    "nvtelemetrycontainer.exe",
    "radeonsoftware.exe",
    "amdrsserv.exe",
    "amdrssrcext.exe",
    "atiesrxx.exe",
    "atieclxx.exe",
    "igfxem.exe",
    "igfxcuiservice.exe",
    "igcctray.exe",
    "oneapp.igcc.winservice.exe",
    // Self / AlphesBoots binaries
    "alphesboots.exe",
    "alphes-tray.exe",
    "alphes-ui.exe",
];

/// Lowercase image-name prefixes permanently protected (anti-cheat families & AlphesBoots itself).
const HARDCODED_DENYLIST_PREFIXES: &[&str] = &[
    "vanguard",
    "easyanticheat",
    "battleye",
    "beclient",
    "ricochet",
    "randgrid",
    "faceit",
    "eaanticheat",
    "eajavelin",
    "alphes-",
    "alphesboots",
];

/// Human-readable summary of permanently protected process groups for UI transparency.
pub fn protected_denylist_summary() -> Vec<String> {
    vec![
        "Anti-Cheat: Vanguard (vgc/vgtray), EAC, BattlEye, Ricochet, FACEIT, EA Javelin".to_string(),
        "Windows Security: Defender (MsMpEng), SecurityHealthService, SmartScreen".to_string(),
        "Critical OS & Session 0: csrss, lsass, dwm, explorer, audiodg, svchost, Session 0 PIDs".to_string(),
        "GPU Drivers & Self: NVIDIA / AMD / Intel containers, AlphesBoots.exe, alphes-*".to_string(),
        "Live Session Guards: Active Foreground Window + Active WASAPI Audio Streams".to_string(),
    ]
}

/// Return curated default background hog list as `Vec<String>`.
pub fn default_background_targets() -> Vec<String> {
    DEFAULT_BACKGROUND_TARGETS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// Reason why a process was skipped or allowed for EcoQoS containment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessDecision {
    /// Allowed to apply EcoQoS + IDLE_PRIORITY_CLASS.
    TargetBackgroundHog,
    /// Hard-denied: Session 0 or system pseudo-PID (0 / 4).
    DeniedSessionZero,
    /// Hard-denied: current AlphesBoots process PID.
    DeniedSelfPid,
    /// Hard-denied: immutable anti-cheat / OS / Defender / GPU driver / `alphes-*` denylist.
    DeniedHardcoded,
    /// Protected dynamically: currently focused foreground window PID.
    ProtectedForeground,
    /// Protected dynamically: actively playing WASAPI audio stream (Discord/Spotify/OBS/etc.).
    ProtectedActiveAudio,
    /// Protected by user whitelist in config.json.
    ProtectedUserWhitelist,
    /// Not in default curated background targets or user's extra background targets (e.g. games).
    NotTargeted,
}

/// Check if an executable name matches the immutable anti-cheat / OS / driver denylist.
pub fn is_hardcoded_denied_name(exe_name: &str) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    if HARDCODED_DENYLIST_EXACT.contains(&lower.as_str()) {
        return true;
    }
    HARDCODED_DENYLIST_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// Check if an executable name is in the default curated background targets or user extra targets.
pub fn is_background_hog_target(exe_name: &str, config: &UserConfig) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    if DEFAULT_BACKGROUND_TARGETS.contains(&lower.as_str()) {
        return true;
    }
    config
        .extra_background_targets
        .iter()
        .any(|extra| extra.eq_ignore_ascii_case(&lower))
}

/// Full safety evaluation for a candidate process before opening ANY handle to it.
pub fn evaluate_process_target(
    pid: u32,
    exe_name: &str,
    session_id: Option<u32>,
    own_pid: u32,
    config: &UserConfig,
    guards: &SessionGuards,
) -> ProcessDecision {
    // 1. Never touch System Idle (0), System (4), or Session 0 services.
    if pid == 0 || pid == 4 || matches!(session_id, Some(0)) {
        return ProcessDecision::DeniedSessionZero;
    }

    // 2. Never touch ourselves.
    if pid == own_pid {
        return ProcessDecision::DeniedSelfPid;
    }

    // 3. Hardcoded immutable anti-cheat / OS / Defender / GPU / alphes-* denylist.
    if is_hardcoded_denied_name(exe_name) {
        return ProcessDecision::DeniedHardcoded;
    }

    // 4. Live Session 1+ interactive guards (additive exclusions from alphes-tray).
    if guards.foreground_pid == Some(pid) {
        return ProcessDecision::ProtectedForeground;
    }
    if guards.active_audio_pids.contains(&pid) {
        return ProcessDecision::ProtectedActiveAudio;
    }

    // 5. User whitelist.
    let lower = exe_name.trim().to_ascii_lowercase();
    if config
        .process_whitelist
        .iter()
        .any(|w| w.eq_ignore_ascii_case(&lower))
    {
        return ProcessDecision::ProtectedUserWhitelist;
    }

    // 6. Invert-the-problem allowlist: ONLY target known background hogs + explicit user extras.
    if is_background_hog_target(&lower, config) {
        ProcessDecision::TargetBackgroundHog
    } else {
        ProcessDecision::NotTargeted
    }
}

/// Guard against PID reuse before reverting a snapshotted process.
/// Returns `true` ONLY when the live process creation time matches the snapshotted 100ns timestamp.
pub const fn verify_pid_identity(
    snapshot_creation_time_100ns: u64,
    live_creation_time_100ns: u64,
) -> bool {
    snapshot_creation_time_100ns != 0 && snapshot_creation_time_100ns == live_creation_time_100ns
}
