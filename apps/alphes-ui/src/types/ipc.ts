export type BoostState = "off" | "applying" | "on" | "reverting";

export type TweakId =
  | "background_eco_qos"
  | "power_boost"
  | "safe_service_pause"
  | "wifi_latency";

export interface TweakToggleConfig {
  background_eco_qos: boolean;
  power_boost: boolean;
  power_boost_ac_only: boolean;
  safe_service_pause: boolean;
  pause_spooler_when_idle: boolean;
  pause_diagtrack: boolean;
  wifi_latency: boolean;
}

export interface UserConfig {
  schema_version: number;
  tweaks: TweakToggleConfig;
  hotkey: string;
  sound_cue: boolean;
  process_whitelist: string[];
  extra_background_targets: string[];
}

export interface SessionGuards {
  foreground_pid: number | null;
  active_audio_pids: number[];
}

export type DiffOutcome =
  | "applied"
  | "verified_restored"
  | "skipped"
  | "bypassed_safety"
  | "requires_admin"
  | "not_applicable"
  | "warning"
  | "failed";

export interface TweakDiffEntry {
  tweak_id: TweakId;
  label: string;
  category: string;
  bottleneck_tag: string;
  outcome: DiffOutcome;
  before: string;
  after: string;
  verified_restored: boolean | null;
  detail: string;
  affected_count: number;
  timestamp_unix_ms: number;
}

export type PowerTopology = "modern_standby_s0ix" | "classic_s3" | "unknown";

export interface HardwareProfile {
  cpu_brand: string;
  logical_cores: number;
  is_dual_ccd_x3d: boolean;
  x3d_guard_reason: string | null;
  power_topology: PowerTopology;
  on_ac_power: boolean | null;
  has_battery: boolean;
  total_ram_mb: number;
  is_elevated_admin: boolean;
  os_display: string;
}

export type AdvisorSeverity =
  | "good"
  | "info"
  | "advisory"
  | "warning"
  | "security_risk";

export interface AdvisorItem {
  id: string;
  title: string;
  category: string;
  severity: AdvisorSeverity;
  current_value: string;
  recommended_value: string;
  summary: string;
  guidance: string;
  security_or_ac_warning: string | null;
  requires_reboot: boolean;
}

export interface AdvisorReport {
  hardware: HardwareProfile;
  items: AdvisorItem[];
  generated_at_unix_ms: number;
}

export interface RecoveryInfo {
  recovered_on_startup: boolean;
  recovery_kind: string | null;
  summary: string | null;
}

export interface BoostStatus {
  protocol_version: number;
  state: BoostState;
  boost_active: boolean;
  active_since_unix_ms: number | null;
  last_transition_unix_ms: number | null;
  hardware: HardwareProfile;
  config: UserConfig;
  diffs: TweakDiffEntry[];
  last_session_guards: SessionGuards;
  recovery: RecoveryInfo;
  tray_pid: number;
  default_background_targets: string[];
  protected_denylist_summary: string[];
}

export type ConnectionMode = "live" | "disconnected" | "browser_preview";

export type AppTab = "dashboard" | "tweaks" | "advisor";
export type Lang = "th" | "en";
