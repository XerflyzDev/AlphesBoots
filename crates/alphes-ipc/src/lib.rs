//! Shared IPC protocol and domain models for AlphesBoots.
//!
//! Transport: Windows Named Pipe (`PIPE_NAME`) carrying UTF-8 newline-delimited
//! JSON (`\n`) messages (`IpcRequest` -> `IpcResponse`).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Local Named Pipe endpoint hosted by `alphes-tray.exe` and queried by ephemeral `alphes-ui.exe`.
pub const PIPE_NAME: &str = r"\\.\pipe\AlphesBoots.Control.v1";

/// Single-instance mutex name used by `alphes-tray.exe`.
pub const TRAY_MUTEX_NAME: &str = r"Local\AlphesBoots.Tray.SingleInstance";

/// IPC schema protocol version.
pub const PROTOCOL_VERSION: u32 = 1;

/// Default global hotkey string (registered via Win32 `RegisterHotKey`, never `WH_KEYBOARD_LL`).
pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+B";

/// Maximum accepted single JSON line length (1 MiB) to guard against malformed/DoS frames.
pub const MAX_IPC_LINE_BYTES: usize = 1024 * 1024;

/// Boost orchestrator finite-state machine state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoostState {
    Off,
    Applying,
    On,
    Reverting,
}

impl BoostState {
    pub const fn is_active(self) -> bool {
        matches!(self, Self::On | Self::Applying)
    }
}

/// Identifiers for the 4 vetted Phase 1 Safe Preset tweak modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakId {
    BackgroundEcoQos,
    PowerBoost,
    SafeServicePause,
    WifiLatency,
}

impl TweakId {
    pub const ALL: [TweakId; 4] = [
        TweakId::BackgroundEcoQos,
        TweakId::PowerBoost,
        TweakId::SafeServicePause,
        TweakId::WifiLatency,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BackgroundEcoQos => "background_eco_qos",
            Self::PowerBoost => "power_boost",
            Self::SafeServicePause => "safe_service_pause",
            Self::WifiLatency => "wifi_latency",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::BackgroundEcoQos => "Background App Containment (EcoQoS + Idle)",
            Self::PowerBoost => "Hardware-Aware Power Boost",
            Self::SafeServicePause => "Safe Background Service Pause",
            Self::WifiLatency => "Wi-Fi Latency Mode (Media Streaming)",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::BackgroundEcoQos => "CPU & Scheduling",
            Self::PowerBoost => "Power Management",
            Self::SafeServicePause => "Windows Services",
            Self::WifiLatency => "Network Jitter",
        }
    }

    pub const fn bottleneck_tag(self) -> &'static str {
        match self {
            Self::BackgroundEcoQos => "CPU / 1% Lows",
            Self::PowerBoost => "Laptop AC / Clocks",
            Self::SafeServicePause => "Background I/O & CPU",
            Self::WifiLatency => "Ping Jitter (Not FPS)",
        }
    }
}

/// Per-tweak enable/disable flags stored in `%LOCALAPPDATA%\AlphesBoots\config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TweakToggleConfig {
    /// Apply EcoQoS + IDLE_PRIORITY_CLASS to matched non-whitelisted background hogs.
    pub background_eco_qos: bool,
    /// Apply hardware-aware power boost (skips automatically on Dual-CCD AMD X3D).
    pub power_boost: bool,
    /// On laptops / Modern Standby (S0ix), only boost Power Overlay when plugged into AC.
    pub power_boost_ac_only: bool,
    /// Runtime-stop allowlisted services (`WSearch`, `BITS`) without ever touching `StartType`.
    pub safe_service_pause: bool,
    /// Optionally also pause `Spooler` (only when print queue is verified empty).
    pub pause_spooler_when_idle: bool,
    /// Optionally also pause `DiagTrack` telemetry service while boost is active.
    pub pause_diagtrack: bool,
    /// Enable WLAN Media Streaming Mode to reduce periodic Wi-Fi background scan ping spikes.
    pub wifi_latency: bool,
}

impl Default for TweakToggleConfig {
    fn default() -> Self {
        Self {
            background_eco_qos: true,
            power_boost: true,
            power_boost_ac_only: true,
            safe_service_pause: true,
            pause_spooler_when_idle: false,
            pause_diagtrack: false,
            wifi_latency: true,
        }
    }
}

/// Persistent user configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    pub schema_version: u32,
    pub tweaks: TweakToggleConfig,
    /// Hotkey string such as `"Ctrl+Alt+B"`.
    pub hotkey: String,
    /// Play a subtle Win32 beep cue when boost toggles.
    pub sound_cue: bool,
    /// User-protected process executable names (lowercase `.exe`, e.g. `"discord.exe"`).
    /// Note: Active WASAPI audio processes, foreground window, anti-cheat, and critical OS processes
    /// are always protected automatically regardless of this list.
    pub process_whitelist: Vec<String>,
    /// Additional user-selected background hog executable names (e.g. `"notion.exe"`).
    /// Hardcoded anti-cheat / OS denylist always takes precedence and cannot be bypassed.
    pub extra_background_targets: Vec<String>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            tweaks: TweakToggleConfig::default(),
            hotkey: DEFAULT_HOTKEY.to_string(),
            sound_cue: true,
            process_whitelist: vec![
                "discord.exe".to_string(),
                "obs64.exe".to_string(),
                "spotify.exe".to_string(),
            ],
            extra_background_targets: Vec::new(),
        }
    }
}

/// Parsed Win32 hotkey definition suitable for `RegisterHotKey`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedHotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Win32 Virtual-Key code (e.g. `0x42` for `'B'`, `0x70`..=`0x7B` for `F1`..=`F12`).
    pub vk: u32,
    /// Normalized display string, e.g. `"Ctrl+Alt+B"`.
    pub normalized: String,
}

/// Parse a human-readable hotkey like `"Ctrl+Alt+B"` or `"Ctrl+Shift+F9"` into Win32 modifiers + VK.
/// Requires at least one modifier key so normal typing keys cannot be hijacked globally.
pub fn parse_hotkey(input: &str) -> Option<ParsedHotkey> {
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut win = false;
    let mut key_token: Option<&str> = None;

    for raw in input.split('+') {
        let token = raw.trim();
        if token.is_empty() {
            return None;
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "win" | "super" | "meta" => win = true,
            _ => {
                if key_token.is_some() {
                    return None;
                }
                key_token = Some(token);
            }
        }
    }

    if !(ctrl || alt || shift || win) {
        return None;
    }

    let key = key_token?;
    let upper = key.to_ascii_uppercase();
    let (vk, key_label): (u32, String) = if upper.len() == 1 {
        let ch = upper.as_bytes()[0];
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            (u32::from(ch), (ch as char).to_string())
        } else {
            return None;
        }
    } else if let Some(num_str) = upper.strip_prefix('F') {
        let n: u32 = num_str.parse().ok()?;
        if (1..=12).contains(&n) {
            (0x70 + (n - 1), format!("F{n}"))
        } else {
            return None;
        }
    } else {
        match upper.as_str() {
            "SPACE" => (0x20, "Space".to_string()),
            "HOME" => (0x24, "Home".to_string()),
            "END" => (0x23, "End".to_string()),
            "INSERT" | "INS" => (0x2D, "Insert".to_string()),
            "PAUSE" => (0x13, "Pause".to_string()),
            _ => return None,
        }
    };

    let mut parts = Vec::with_capacity(5);
    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    if win {
        parts.push("Win");
    }
    let mut normalized = parts.join("+");
    normalized.push('+');
    normalized.push_str(&key_label);

    Some(ParsedHotkey {
        ctrl,
        alt,
        shift,
        win,
        vk,
        normalized,
    })
}

/// Interactive Session 1+ safety guards gathered by `alphes-tray.exe`.
/// These are strictly additive exclusions — they can NEVER weaken the hardcoded OS/anti-cheat denylist.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionGuards {
    /// PID of the currently focused foreground window (`GetForegroundWindow`).
    pub foreground_pid: Option<u32>,
    /// PIDs currently producing active WASAPI render audio (`AudioSessionStateActive`).
    pub active_audio_pids: Vec<u32>,
}

/// Result status for an individual tweak entry in the Before -> After -> Verified Restored log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffOutcome {
    /// Tweak actively applied.
    Applied,
    /// Tweak reverted and verified back to original state.
    VerifiedRestored,
    /// Disabled by user config or intentionally skipped.
    Skipped,
    /// Automatically skipped by a hardware safety guardrail (e.g., Dual-CCD AMD X3D).
    BypassedSafety,
    /// Skipped cleanly because elevation (Administrator) is required (e.g., SCM service stop).
    RequiresAdmin,
    /// Hardware/environment does not apply (e.g., Ethernet-only for Wi-Fi mode, or 0 hogs running).
    NotApplicable,
    /// Completed with a non-fatal caveat (e.g., target process had already exited before revert).
    Warning,
    /// Operation returned an OS error without crashing or failing other tweaks.
    Failed,
}

/// Transparent audit diff entry displayed in the UI (`Before -> After -> Verified Restored`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakDiffEntry {
    pub tweak_id: TweakId,
    pub label: String,
    pub category: String,
    pub bottleneck_tag: String,
    pub outcome: DiffOutcome,
    pub before: String,
    pub after: String,
    pub verified_restored: Option<bool>,
    pub detail: String,
    pub affected_count: usize,
    pub timestamp_unix_ms: u64,
}

/// Windows power-management topology detected on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerTopology {
    /// Connected / Modern Standby (`AoAc == true`): uses Power Mode Overlays, never classic High Perf plans.
    ModernStandbyS0ix,
    /// Classic S3 desktop power plans: uses cloned temporary High Performance scheme.
    ClassicS3,
    Unknown,
}

/// Hardware & privilege snapshot used for safety guardrails and UI status strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub cpu_brand: String,
    pub logical_cores: u32,
    pub is_dual_ccd_x3d: bool,
    pub x3d_guard_reason: Option<String>,
    pub power_topology: PowerTopology,
    pub on_ac_power: Option<bool>,
    pub has_battery: bool,
    pub total_ram_mb: u64,
    pub is_elevated_admin: bool,
    pub os_display: String,
}

impl Default for HardwareProfile {
    fn default() -> Self {
        Self {
            cpu_brand: "Unknown CPU".to_string(),
            logical_cores: 0,
            is_dual_ccd_x3d: false,
            x3d_guard_reason: None,
            power_topology: PowerTopology::Unknown,
            on_ac_power: None,
            has_battery: false,
            total_ram_mb: 0,
            is_elevated_admin: false,
            os_display: "Windows".to_string(),
        }
    }
}

/// Severity level for read-only Setup Advisor items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvisorSeverity {
    Good,
    Info,
    Advisory,
    Warning,
    SecurityRisk,
}

/// A single read-only system audit item in the Setup Advisor tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvisorItem {
    pub id: String,
    pub title: String,
    pub category: String,
    pub severity: AdvisorSeverity,
    pub current_value: String,
    pub recommended_value: String,
    pub summary: String,
    pub guidance: String,
    pub security_or_ac_warning: Option<String>,
    pub requires_reboot: bool,
}

/// Startup journal recovery status reported in `BoostStatus`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecoveryInfo {
    pub recovered_on_startup: bool,
    /// `"same_boot_crash"` or `"post_reboot_cleanup"` when `recovered_on_startup == true`.
    pub recovery_kind: Option<String>,
    pub summary: Option<String>,
}

/// Complete live snapshot returned to `alphes-ui.exe` by `alphes-tray.exe`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoostStatus {
    pub protocol_version: u32,
    pub state: BoostState,
    pub boost_active: bool,
    pub active_since_unix_ms: Option<u64>,
    pub last_transition_unix_ms: Option<u64>,
    pub hardware: HardwareProfile,
    pub config: UserConfig,
    pub diffs: Vec<TweakDiffEntry>,
    pub last_session_guards: SessionGuards,
    pub recovery: RecoveryInfo,
    pub tray_pid: u32,
    pub default_background_targets: Vec<String>,
    pub protected_denylist_summary: Vec<String>,
}

/// Client -> Tray Named Pipe request (newline-delimited JSON).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcRequest {
    Ping,
    GetStatus,
    ToggleBoost,
    ApplyBoost,
    RevertBoost,
    PanicRestore,
    UpdateConfig { config: UserConfig },
    RunAdvisor,
    ShutdownTray,
}

/// Tray -> Client Named Pipe response (newline-delimited JSON).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcResponse {
    Pong {
        protocol_version: u32,
        tray_pid: u32,
    },
    Status {
        status: BoostStatus,
    },
    AdvisorReport {
        hardware: HardwareProfile,
        items: Vec<AdvisorItem>,
        generated_at_unix_ms: u64,
    },
    Ack {
        message: String,
    },
    Error {
        code: String,
        message: String,
    },
}

/// Serialize a request or response as a single newline-terminated JSON frame.
pub fn encode_json_line<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    let mut json = serde_json::to_string(value)?;
    json.push('\n');
    Ok(json)
}

/// Deserialize a single newline-delimited JSON frame (trims trailing `\r\n`).
pub fn decode_json_line<T: DeserializeOwned>(line: &str) -> Result<T, serde_json::Error> {
    serde_json::from_str(line.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_ipc_request_and_response() {
        let req = IpcRequest::UpdateConfig {
            config: UserConfig::default(),
        };
        let encoded = encode_json_line(&req).expect("serialize request");
        assert!(encoded.ends_with('\n'));
        assert!(encoded.contains("\"type\":\"update_config\""));
        let decoded: IpcRequest = decode_json_line(&encoded).expect("deserialize request");
        assert_eq!(req, decoded);

        let resp = IpcResponse::Pong {
            protocol_version: PROTOCOL_VERSION,
            tray_pid: 4242,
        };
        let encoded_resp = encode_json_line(&resp).expect("serialize response");
        assert!(encoded_resp.contains("\"type\":\"pong\""));
        let decoded_resp: IpcResponse =
            decode_json_line(&encoded_resp).expect("deserialize response");
        assert_eq!(resp, decoded_resp);
    }

    #[test]
    fn parse_hotkey_valid_and_invalid() {
        let parsed = parse_hotkey("ctrl+alt+b").expect("valid Ctrl+Alt+B");
        assert!(parsed.ctrl && parsed.alt && !parsed.shift && !parsed.win);
        assert_eq!(parsed.vk, u32::from(b'B'));
        assert_eq!(parsed.normalized, "Ctrl+Alt+B");

        let f_key = parse_hotkey("Ctrl+Shift+F9").expect("valid Ctrl+Shift+F9");
        assert!(f_key.ctrl && f_key.shift && !f_key.alt);
        assert_eq!(f_key.vk, 0x78);
        assert_eq!(f_key.normalized, "Ctrl+Shift+F9");

        // Must require at least one modifier
        assert!(parse_hotkey("B").is_none());
        assert!(parse_hotkey("Ctrl+").is_none());
        assert!(parse_hotkey("Ctrl+Alt+F13").is_none());
        assert!(parse_hotkey("Ctrl+A+B").is_none());
    }

    #[test]
    fn user_config_defaults_deserialize_from_empty_json() {
        let cfg: UserConfig = serde_json::from_str("{}").expect("empty object uses defaults");
        assert_eq!(cfg, UserConfig::default());
        assert_eq!(cfg.hotkey, DEFAULT_HOTKEY);
        assert!(cfg.tweaks.background_eco_qos);
        assert!(cfg.tweaks.power_boost);
        assert!(cfg.tweaks.power_boost_ac_only);
        assert!(cfg.tweaks.safe_service_pause);
        assert!(!cfg.tweaks.pause_spooler_when_idle);
        assert!(!cfg.tweaks.pause_diagtrack);
        assert!(cfg.tweaks.wifi_latency);
    }
}
