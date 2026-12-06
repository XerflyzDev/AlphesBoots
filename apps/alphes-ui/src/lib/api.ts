import { invoke } from "@tauri-apps/api/core";
import type {
  AdvisorReport,
  BoostStatus,
  UserConfig,
} from "../types/ipc";

export function isTauriRuntime(): boolean {
  if (typeof window === "undefined") return false;
  return (
    "__TAURI_INTERNALS__" in window ||
    "__TAURI__" in window
  );
}

// Browser-only preview state (NEVER used inside Tauri desktop builds)
let mockState: BoostStatus = createInitialMockStatus();

function shouldStartMockActive(): boolean {
  if (typeof window === "undefined" || isTauriRuntime()) return false;
  try {
    return new URLSearchParams(window.location.search).get("boost") === "on";
  } catch {
    return false;
  }
}

function createInitialMockStatus(): BoostStatus {
  const now = Date.now();
  const startActive = shouldStartMockActive();
  const baseConfig: UserConfig = {
    schema_version: 1,
    tweaks: {
      background_eco_qos: true,
      power_boost: true,
      power_boost_ac_only: true,
      safe_service_pause: true,
      pause_spooler_when_idle: false,
      pause_diagtrack: false,
      wifi_latency: true,
    },
    hotkey: "Ctrl+Alt+B",
    sound_cue: true,
    process_whitelist: ["discord.exe", "obs64.exe", "spotify.exe"],
    extra_background_targets: ["notion.exe"],
  };

  return {
    protocol_version: 1,
    state: startActive ? "on" : "off",
    boost_active: startActive,
    active_since_unix_ms: startActive ? now - 45_000 : null,
    last_transition_unix_ms: startActive ? now - 45_000 : null,
    hardware: {
      cpu_brand: "AMD Ryzen 9 7950X3D 16-Core Processor",
      logical_cores: 32,
      is_dual_ccd_x3d: true,
      x3d_guard_reason:
        "Dual-CCD AMD X3D detected (7950X3D): keeping Balanced plan + Core Parking active to protect 3D V-Cache scheduling.",
      power_topology: "modern_standby_s0ix",
      on_ac_power: true,
      has_battery: false,
      total_ram_mb: 32768,
      is_elevated_admin: false,
      os_display: "Windows 11 24H2 (Build 26100)",
    },
    config: baseConfig,
    diffs: [
      {
        tweak_id: "background_eco_qos",
        label: "Background App Containment (EcoQoS + Idle)",
        category: "CPU & Scheduling",
        bottleneck_tag: "CPU / 1% Lows",
        outcome: startActive ? "applied" : "verified_restored",
        before: "Normal / OS-Managed (5 procs)",
        after: startActive
          ? "EcoQoS + IDLE_PRIORITY_CLASS (5 procs)"
          : "Normal / OS-Managed (5/5 restored)",
        verified_restored: startActive ? null : true,
        detail: startActive
          ? "Applied to chrome.exe, steamwebhelper.exe, onedrive.exe; discord.exe protected via WASAPI audio guard."
          : "chrome.exe, steamwebhelper.exe, onedrive.exe restored cleanly; discord.exe skipped via WASAPI guard.",
        affected_count: 5,
        timestamp_unix_ms: now - 45_000,
      },
      {
        tweak_id: "power_boost",
        label: "Hardware-Aware Power Boost",
        category: "Power Management",
        bottleneck_tag: "Laptop AC / Clocks",
        outcome: "bypassed_safety",
        before: "Balanced (Core Parking ON)",
        after: "Balanced (Unchanged — X3D Guard)",
        verified_restored: true,
        detail:
          "Dual-CCD AMD X3D Guard active — skipped High Performance to prevent 10–25% FPS regression.",
        affected_count: 0,
        timestamp_unix_ms: now - 45_000,
      },
      {
        tweak_id: "safe_service_pause",
        label: "Safe Background Service Pause",
        category: "Windows Services",
        bottleneck_tag: "Background I/O & CPU",
        outcome: "requires_admin",
        before: "WSearch: Running, BITS: Running",
        after: "Unchanged (Standard User)",
        verified_restored: null,
        detail:
          "Run alphes-tray.exe as Administrator to allow temporary WSearch/BITS pause (StartType never modified).",
        affected_count: 0,
        timestamp_unix_ms: now - 45_000,
      },
      {
        tweak_id: "wifi_latency",
        label: "Wi-Fi Latency Mode (Media Streaming)",
        category: "Network Jitter",
        bottleneck_tag: "Ping Jitter (Not FPS)",
        outcome: startActive ? "applied" : "verified_restored",
        before: "MediaStreaming = Off (Wi-Fi 6E)",
        after: startActive
          ? "MediaStreaming = On (Wi-Fi 6E)"
          : "MediaStreaming = Off (Verified)",
        verified_restored: startActive ? null : true,
        detail: startActive
          ? "Disabled periodic Wi-Fi SSID scan spikes (50–200ms jitter reduction)."
          : "Restored WLAN interface scan behavior cleanly.",
        affected_count: 1,
        timestamp_unix_ms: now - 45_000,
      },
    ],
    last_session_guards: {
      foreground_pid: 12480,
      active_audio_pids: [6120, 9404],
    },
    recovery: {
      recovered_on_startup: false,
      recovery_kind: null,
      summary: null,
    },
    tray_pid: 8824,
    default_background_targets: [
      "chrome.exe",
      "msedge.exe",
      "firefox.exe",
      "brave.exe",
      "opera.exe",
      "steamwebhelper.exe",
      "epicwebhelper.exe",
      "onedrive.exe",
      "dropbox.exe",
      "googledrivesync.exe",
      "adobeipcbroker.exe",
      "ccxprocess.exe",
      "icue.exe",
    ],
    protected_denylist_summary: [
      "Session 0 & PPL System Processes",
      "Foreground Window PID",
      "Active WASAPI Audio PIDs",
      "Anti-Cheat & Game Processes",
    ],
  };
}

function createMockAdvisorReport(): AdvisorReport {
  return {
    hardware: mockState.hardware,
    generated_at_unix_ms: Date.now(),
    items: [
      {
        id: "monitor_refresh_rate",
        title: "Monitor Refresh Rate",
        category: "Display",
        severity: "warning",
        current_value: "60 Hz on Primary Display (supports up to 240 Hz)",
        recommended_value: "240 Hz",
        summary:
          "Primary monitor is currently running at 60 Hz even though 240 Hz is available in EnumDisplaySettingsExW.",
        guidance:
          "Open Settings → System → Display → Advanced display and set Choose a refresh rate to 240 Hz.",
        security_or_ac_warning: null,
        requires_reboot: false,
      },
      {
        id: "windows_game_mode",
        title: "Windows Game Mode",
        category: "OS Scheduling",
        severity: "good",
        current_value: "Enabled (AutoGameModeEnabled = 1)",
        recommended_value: "Enabled",
        summary:
          "Game Mode is enabled. On Dual-CCD AMD X3D processors, Game Mode helps Windows schedule games onto the 3D V-Cache CCD.",
        guidance: "No action needed — keep Windows Game Mode enabled.",
        security_or_ac_warning: null,
        requires_reboot: false,
      },
      {
        id: "hags",
        title: "Hardware-Accelerated GPU Scheduling (HAGS)",
        category: "GPU",
        severity: "info",
        current_value: "Enabled (HwSchMode = 2)",
        recommended_value: "Enabled for DLSS Frame Gen; optional otherwise",
        summary:
          "HAGS offloads GPU frame scheduling from the CPU and is mandatory for NVIDIA DLSS 3/4 Frame Generation.",
        guidance:
          "Settings → System → Display → Graphics → Default graphics settings. Changing requires a reboot.",
        security_or_ac_warning: null,
        requires_reboot: true,
      },
      {
        id: "vbs_hvci",
        title: "VBS / HVCI (Memory Integrity)",
        category: "Security & Anti-Cheat",
        severity: "security_risk",
        current_value: "Enabled (HVCI Running)",
        recommended_value: "Keep ON for FACEIT AC & OS security",
        summary:
          "Virtualization-Based Security and Memory Integrity are active. Disabling can yield 0–5% CPU gains on older systems, but carries serious security and anti-cheat consequences.",
        guidance:
          "Leave Memory Integrity ON if you play FACEIT CS2 or value kernel exploit protection. AlphesBoots never toggles VBS/HVCI.",
        security_or_ac_warning:
          "FACEIT AC & Security Warning: Disabling VBS/HVCI breaks FACEIT Anti-Cheat launch requirements and weakens Windows kernel security against rootkits.",
        requires_reboot: true,
      },
    ],
  };
}

function buildMockDiffs(active: boolean, cfg: UserConfig): BoostStatus["diffs"] {
  const now = Date.now();
  const isX3d = mockState.hardware.is_dual_ccd_x3d;
  const isAdmin = mockState.hardware.is_elevated_admin;

  return [
    {
      tweak_id: "background_eco_qos",
      label: "Background App Containment (EcoQoS + Idle)",
      category: "CPU & Scheduling",
      bottleneck_tag: "CPU / 1% Lows",
      outcome: !cfg.tweaks.background_eco_qos
        ? "skipped"
        : active
          ? "applied"
          : "verified_restored",
      before: "Normal / OS-Managed (5 procs)",
      after: !cfg.tweaks.background_eco_qos
        ? "Disabled in config"
        : active
          ? "EcoQoS + IDLE_PRIORITY_CLASS (5 procs)"
          : "Normal / OS-Managed (5/5 restored)",
      verified_restored: active ? null : true,
      detail: active
        ? "Applied to chrome.exe, steamwebhelper.exe, onedrive.exe. Protected discord.exe & spotify.exe via WASAPI audio guard."
        : "All snapshotted background processes verified back to OS-managed scheduling.",
      affected_count: cfg.tweaks.background_eco_qos ? 5 : 0,
      timestamp_unix_ms: now,
    },
    {
      tweak_id: "power_boost",
      label: "Hardware-Aware Power Boost",
      category: "Power Management",
      bottleneck_tag: "Laptop AC / Clocks",
      outcome: !cfg.tweaks.power_boost
        ? "skipped"
        : isX3d
          ? "bypassed_safety"
          : active
            ? "applied"
            : "verified_restored",
      before: "Balanced (Core Parking ON)",
      after: isX3d
        ? "Balanced (Unchanged — X3D Guard)"
        : active
          ? "Best Performance Overlay (AC)"
          : "Balanced Overlay (Verified)",
      verified_restored: isX3d ? true : active ? null : true,
      detail: isX3d
        ? "Dual-CCD AMD X3D Guard active — skipped High Performance to prevent 10–25% FPS regression."
        : "AC Power Overlay switched cleanly.",
      affected_count: isX3d ? 0 : 1,
      timestamp_unix_ms: now,
    },
    {
      tweak_id: "safe_service_pause",
      label: "Safe Background Service Pause",
      category: "Windows Services",
      bottleneck_tag: "Background I/O & CPU",
      outcome: !cfg.tweaks.safe_service_pause
        ? "skipped"
        : !isAdmin
          ? "requires_admin"
          : active
            ? "applied"
            : "verified_restored",
      before: "WSearch: Running, BITS: Running",
      after: !isAdmin
        ? "Unchanged (Standard User)"
        : active
          ? "Stopped temporarily (StartType untouched)"
          : "WSearch & BITS Running (Verified)",
      verified_restored: !isAdmin ? null : active ? null : true,
      detail: !isAdmin
        ? "Requires Administrator elevation to stop WSearch/BITS temporarily. StartType is never modified."
        : "Strict allowlist only; zero active dependents.",
      affected_count: isAdmin && cfg.tweaks.safe_service_pause ? 2 : 0,
      timestamp_unix_ms: now,
    },
    {
      tweak_id: "wifi_latency",
      label: "Wi-Fi Latency Mode (Media Streaming)",
      category: "Network Jitter",
      bottleneck_tag: "Ping Jitter (Not FPS)",
      outcome: !cfg.tweaks.wifi_latency
        ? "skipped"
        : active
          ? "applied"
          : "verified_restored",
      before: "MediaStreaming = Off (Wi-Fi 6E)",
      after: !cfg.tweaks.wifi_latency
        ? "Disabled in config"
        : active
          ? "MediaStreaming = On (Wi-Fi 6E)"
          : "MediaStreaming = Off (Verified)",
      verified_restored: active ? null : true,
      detail: active
        ? "Disabled background Wi-Fi SSID polling to curb 50–200ms ping spikes."
        : "Restored WLAN adapter polling cleanly.",
      affected_count: cfg.tweaks.wifi_latency ? 1 : 0,
      timestamp_unix_ms: now,
    },
  ];
}

export async function getStatus(): Promise<BoostStatus> {
  if (!isTauriRuntime()) {
    return structuredClone(mockState);
  }
  return invoke<BoostStatus>("get_status");
}

export async function toggleBoost(): Promise<BoostStatus> {
  if (!isTauriRuntime()) {
    const nextActive = !mockState.boost_active;
    const now = Date.now();
    mockState = {
      ...mockState,
      state: nextActive ? "on" : "off",
      boost_active: nextActive,
      active_since_unix_ms: nextActive ? now : null,
      last_transition_unix_ms: now,
      diffs: buildMockDiffs(nextActive, mockState.config),
    };
    return structuredClone(mockState);
  }
  return invoke<BoostStatus>("toggle_boost");
}

export async function panicRestore(): Promise<BoostStatus> {
  if (!isTauriRuntime()) {
    const now = Date.now();
    mockState = {
      ...mockState,
      state: "off",
      boost_active: false,
      active_since_unix_ms: null,
      last_transition_unix_ms: now,
      diffs: buildMockDiffs(false, mockState.config),
    };
    return structuredClone(mockState);
  }
  return invoke<BoostStatus>("panic_restore");
}

export async function updateConfig(config: UserConfig): Promise<BoostStatus> {
  if (!isTauriRuntime()) {
    mockState = {
      ...mockState,
      config: structuredClone(config),
    };
    return structuredClone(mockState);
  }
  return invoke<BoostStatus>("update_config", { config });
}

export async function runAdvisor(): Promise<AdvisorReport> {
  if (!isTauriRuntime()) {
    return createMockAdvisorReport();
  }
  return invoke<AdvisorReport>("run_advisor");
}

export async function ensureTrayAndStatus(): Promise<BoostStatus> {
  if (!isTauriRuntime()) {
    return structuredClone(mockState);
  }
  return invoke<BoostStatus>("ensure_tray_and_status");
}
