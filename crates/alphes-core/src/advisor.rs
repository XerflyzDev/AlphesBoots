//! Read-Only Setup Advisor — audits Windows 11 hardware and gaming OS settings
//! without mutating any registry key or system configuration.

use crate::hardware::detect_hardware_profile;
use crate::paths::now_unix_ms;
use alphes_ipc::{AdvisorItem, AdvisorSeverity, HardwareProfile};

/// Run a complete read-only Setup Advisor audit.
pub fn run_setup_advisor() -> (HardwareProfile, Vec<AdvisorItem>, u64) {
    let hardware = detect_hardware_profile();
    let mut items = Vec::with_capacity(6);

    items.push(check_monitor_refresh_rate());
    items.push(check_game_mode(&hardware));
    items.push(check_hags());
    items.push(check_vbs_hvci());
    items.push(check_native_gaming_dnd());
    items.push(check_hardware_topology_and_privileges(&hardware));

    (hardware, items, now_unix_ms())
}

fn check_monitor_refresh_rate() -> AdvisorItem {
    #[cfg(windows)]
    let display = query_primary_display_refresh();
    #[cfg(not(windows))]
    let display: Option<(u32, u32, u32, u32)> = None;

    match display {
        Some((width, height, current_hz, max_hz)) => {
            let current_str = format!("{current_hz} Hz ({width}x{height})");
            let rec_str = format!("{max_hz} Hz (panel maximum)");

            if current_hz <= 60 && max_hz >= 100 {
                AdvisorItem {
                    id: "monitor_refresh_rate".to_string(),
                    title: "Monitor Refresh Rate".to_string(),
                    category: "Display".to_string(),
                    severity: AdvisorSeverity::Warning,
                    current_value: current_str,
                    recommended_value: rec_str,
                    summary: format!(
                        "Primary monitor is running at {current_hz} Hz even though it supports up to {max_hz} Hz!"
                    ),
                    guidance: "Open Windows Settings -> System -> Display -> Advanced display -> Choose a refresh rate and select your monitor's highest Hz.".to_string(),
                    security_or_ac_warning: None,
                    requires_reboot: false,
                }
            } else if max_hz > current_hz {
                AdvisorItem {
                    id: "monitor_refresh_rate".to_string(),
                    title: "Monitor Refresh Rate".to_string(),
                    category: "Display".to_string(),
                    severity: AdvisorSeverity::Advisory,
                    current_value: current_str,
                    recommended_value: rec_str,
                    summary: format!(
                        "Primary display is at {current_hz} Hz; higher {max_hz} Hz mode is available at {width}x{height}."
                    ),
                    guidance: "Check Settings -> System -> Display -> Advanced display if you intended to use your panel's maximum refresh rate.".to_string(),
                    security_or_ac_warning: None,
                    requires_reboot: false,
                }
            } else {
                AdvisorItem {
                    id: "monitor_refresh_rate".to_string(),
                    title: "Monitor Refresh Rate".to_string(),
                    category: "Display".to_string(),
                    severity: AdvisorSeverity::Good,
                    current_value: current_str,
                    recommended_value: rec_str,
                    summary: format!(
                        "Primary monitor is already running at its maximum detected refresh rate ({current_hz} Hz)."
                    ),
                    guidance: "No change needed.".to_string(),
                    security_or_ac_warning: None,
                    requires_reboot: false,
                }
            }
        }
        None => AdvisorItem {
            id: "monitor_refresh_rate".to_string(),
            title: "Monitor Refresh Rate".to_string(),
            category: "Display".to_string(),
            severity: AdvisorSeverity::Info,
            current_value: "Unavailable".to_string(),
            recommended_value: "Highest supported panel Hz".to_string(),
            summary: "Could not read primary display mode via EnumDisplaySettingsExW.".to_string(),
            guidance: "Verify refresh rate manually in Settings -> System -> Display -> Advanced display.".to_string(),
            security_or_ac_warning: None,
            requires_reboot: false,
        },
    }
}

fn check_game_mode(hardware: &HardwareProfile) -> AdvisorItem {
    #[cfg(windows)]
    let raw = crate::hardware::read_reg_dword_hkcu(
        r"Software\Microsoft\GameBar",
        "AutoGameModeEnabled",
    );
    #[cfg(not(windows))]
    let raw: Option<u32> = None;

    // On Windows 11, absent AutoGameModeEnabled defaults to ON (1).
    let enabled = raw.map(|v| v != 0).unwrap_or(true);
    let current_value = match raw {
        Some(1) => "Enabled (1)".to_string(),
        Some(0) => "Disabled (0)".to_string(),
        Some(v) => format!("Enabled ({v})"),
        None => "Enabled (Windows 11 Default)".to_string(),
    };

    if enabled {
        AdvisorItem {
            id: "game_mode".to_string(),
            title: "Windows Game Mode".to_string(),
            category: "Windows Scheduling".to_string(),
            severity: AdvisorSeverity::Good,
            current_value,
            recommended_value: "Enabled".to_string(),
            summary: "Windows Game Mode is active (blocks Windows Update restarts during play and assists CPU scheduling)."
                .to_string(),
            guidance: if hardware.is_dual_ccd_x3d {
                "Keep Game Mode ON — Dual-CCD AMD X3D CPUs rely on Game Mode + Xbox Game Bar to park the non-V-Cache CCD.".to_string()
            } else {
                "No change needed.".to_string()
            },
            security_or_ac_warning: None,
            requires_reboot: false,
        }
    } else {
        AdvisorItem {
            id: "game_mode".to_string(),
            title: "Windows Game Mode".to_string(),
            category: "Windows Scheduling".to_string(),
            severity: if hardware.is_dual_ccd_x3d {
                AdvisorSeverity::Warning
            } else {
                AdvisorSeverity::Advisory
            },
            current_value,
            recommended_value: "Enabled".to_string(),
            summary: if hardware.is_dual_ccd_x3d {
                "Game Mode is OFF on a Dual-CCD AMD X3D CPU — this prevents proper 3D V-Cache CCD scheduling!".to_string()
            } else {
                "Windows Game Mode is disabled.".to_string()
            },
            guidance: "Enable in Settings -> Gaming -> Game Mode. Safe and anti-cheat friendly.".to_string(),
            security_or_ac_warning: None,
            requires_reboot: false,
        }
    }
}

fn check_hags() -> AdvisorItem {
    #[cfg(windows)]
    let raw = crate::hardware::read_reg_dword_hklm(
        r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        "HwSchMode",
    );
    #[cfg(not(windows))]
    let raw: Option<u32> = None;

    let (severity, current_value, summary) = match raw {
        Some(2) => (
            AdvisorSeverity::Good,
            "Enabled (HwSchMode = 2)".to_string(),
            "Hardware-Accelerated GPU Scheduling is ON (required for NVIDIA DLSS Frame Generation).".to_string(),
        ),
        Some(1) => (
            AdvisorSeverity::Info,
            "Disabled (HwSchMode = 1)".to_string(),
            "HAGS is OFF. Turning it ON is required for DLSS Frame Generation; some OBS/capture setups prefer it OFF when VRAM is near 100%.".to_string(),
        ),
        _ => (
            AdvisorSeverity::Info,
            "OS / Driver Default".to_string(),
            "HAGS uses your GPU driver's default state on Windows 11.".to_string(),
        ),
    };

    AdvisorItem {
        id: "hags".to_string(),
        title: "Hardware-Accelerated GPU Scheduling (HAGS)".to_string(),
        category: "GPU & Graphics".to_string(),
        severity,
        current_value,
        recommended_value: "Enabled for DLSS Frame Gen (Informed Tradeoff)".to_string(),
        summary,
        guidance: "Configure in Settings -> System -> Display -> Graphics -> Default graphics settings. Requires a reboot to take effect.".to_string(),
        security_or_ac_warning: None,
        requires_reboot: true,
    }
}

fn check_vbs_hvci() -> AdvisorItem {
    #[cfg(windows)]
    let vbs = crate::hardware::read_reg_dword_hklm(
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard",
        "EnableVirtualizationBasedSecurity",
    );
    #[cfg(not(windows))]
    let vbs: Option<u32> = None;

    #[cfg(windows)]
    let hvci = crate::hardware::read_reg_dword_hklm(
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity",
        "Enabled",
    );
    #[cfg(not(windows))]
    let hvci: Option<u32> = None;

    let vbs_on = vbs == Some(1);
    let hvci_on = hvci == Some(1);

    let current_value = format!(
        "VBS: {} · HVCI (Memory Integrity): {}",
        if vbs_on { "Enabled" } else { "Disabled / Default" },
        if hvci_on { "Enabled" } else { "Disabled / Default" }
    );

    let ac_warning = Some(
        "SECURITY & ANTI-CHEAT WARNING: Disabling VBS/HVCI (Core Isolation -> Memory Integrity) weakens Windows kernel protection against rootkits AND breaks FACEIT Anti-Cheat (which strictly requires HVCI/VBS enabled). AlphesBoots will NEVER disable VBS/HVCI automatically.".to_string(),
    );

    if vbs_on || hvci_on {
        AdvisorItem {
            id: "vbs_hvci".to_string(),
            title: "VBS & Memory Integrity (HVCI)".to_string(),
            category: "Security & Anti-Cheat".to_string(),
            severity: AdvisorSeverity::Info,
            current_value,
            recommended_value: "Keep Enabled for Security & FACEIT AC".to_string(),
            summary: "Kernel security (VBS/HVCI) is active. It can cost ~0-5% CPU in some workloads, but keeps Windows secure and FACEIT AC compatible.".to_string(),
            guidance: "Read-only audit only. If you ever review Core Isolation in Windows Security, weigh security and competitive anti-cheat requirements carefully.".to_string(),
            security_or_ac_warning: ac_warning,
            requires_reboot: true,
        }
    } else {
        AdvisorItem {
            id: "vbs_hvci".to_string(),
            title: "VBS & Memory Integrity (HVCI)".to_string(),
            category: "Security & Anti-Cheat".to_string(),
            severity: AdvisorSeverity::SecurityRisk,
            current_value,
            recommended_value: "Enabled (Required by FACEIT AC)".to_string(),
            summary: "VBS/HVCI appears disabled in registry. While this removes virtualization overhead, it lowers kernel security and blocks FACEIT Anti-Cheat.".to_string(),
            guidance: "To re-enable: Windows Security -> Device security -> Core isolation -> Memory integrity (requires reboot).".to_string(),
            security_or_ac_warning: ac_warning,
            requires_reboot: true,
        }
    }
}

fn check_native_gaming_dnd() -> AdvisorItem {
    AdvisorItem {
        id: "gaming_dnd".to_string(),
        title: "Native Windows 11 Gaming Do Not Disturb".to_string(),
        category: "Notifications".to_string(),
        severity: AdvisorSeverity::Info,
        current_value: "Manual Windows Setting (No Public Win11 API)".to_string(),
        recommended_value: "Auto-DND when playing a game = ON".to_string(),
        summary: "Windows 11 removed public Focus Assist toggle APIs; AlphesBoots intentionally avoids fragile undocumented WNF/CloudStore hacks.".to_string(),
        guidance: "Enable once in Settings -> System -> Notifications -> Turn on do not disturb automatically -> check 'When playing a game'.".to_string(),
        security_or_ac_warning: None,
        requires_reboot: false,
    }
}

fn check_hardware_topology_and_privileges(hardware: &HardwareProfile) -> AdvisorItem {
    let topology_label = match hardware.power_topology {
        alphes_ipc::PowerTopology::ModernStandbyS0ix => "Modern Standby (S0ix)",
        alphes_ipc::PowerTopology::ClassicS3 => "Classic S3 Desktop",
        alphes_ipc::PowerTopology::Unknown => "Unknown",
    };

    let admin_label = if hardware.is_elevated_admin {
        "Administrator (Full MVP tweaks available)"
    } else {
        "Standard User (Service Pause skipped; EcoQoS/Overlay/Wi-Fi active)"
    };

    let ram_gb = (hardware.total_ram_mb as f64 / 1024.0).round() as u64;
    let current_value = format!(
        "{} · {} · {} GB RAM · {}",
        hardware.cpu_brand, topology_label, ram_gb, admin_label
    );

    let mut notes = Vec::new();
    if hardware.is_dual_ccd_x3d {
        notes.push("Dual-CCD AMD X3D Guard is ACTIVE: Power Boost will automatically stay on Balanced + Core Parking to protect gaming FPS.".to_string());
    }
    if ram_gb > 0 && ram_gb <= 16 {
        notes.push(format!(
            "{ram_gb} GB RAM detected: closing heavy browser tabs before gaming yields big 1% / 0.1% low gains alongside Background EcoQoS."
        ));
    }
    if !hardware.is_elevated_admin {
        notes.push("Running as Standard User: Safe Service Pause (WSearch/BITS) requires launching alphes-tray as Administrator, while all other tweaks work normally.".to_string());
    }

    let severity = if !hardware.is_elevated_admin || (ram_gb > 0 && ram_gb <= 16) {
        AdvisorSeverity::Advisory
    } else {
        AdvisorSeverity::Good
    };

    AdvisorItem {
        id: "hardware_topology".to_string(),
        title: "Hardware Topology & Privilege Readiness".to_string(),
        category: "System Profile".to_string(),
        severity,
        current_value,
        recommended_value: "Verified topology-aware profile".to_string(),
        summary: if notes.is_empty() {
            format!(
                "Detected {} ({} logical threads), {}, {} GB RAM — all Safe Preset tweaks are ready.",
                hardware.cpu_brand, hardware.logical_cores, topology_label, ram_gb
            )
        } else {
            notes.join(" ")
        },
        guidance: "AlphesBoots adapts Power Boost automatically for Dual-CCD AMD X3D, Modern Standby (S0ix) laptops, and Classic S3 desktops.".to_string(),
        security_or_ac_warning: None,
        requires_reboot: false,
    }
}

#[cfg(windows)]
fn query_primary_display_refresh() -> Option<(u32, u32, u32, u32)> {
    use windows::Win32::Graphics::Gdi::{
        EnumDisplaySettingsExW, DEVMODEW, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_FLAGS,
        ENUM_DISPLAY_SETTINGS_MODE,
    };

    let mut current = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };

    let ok = unsafe {
        EnumDisplaySettingsExW(
            None,
            ENUM_CURRENT_SETTINGS,
            &mut current,
            ENUM_DISPLAY_SETTINGS_FLAGS(0),
        )
    };
    if !ok.as_bool() || current.dmDisplayFrequency == 0 {
        return None;
    }

    let width = current.dmPelsWidth;
    let height = current.dmPelsHeight;
    let current_hz = current.dmDisplayFrequency;
    let mut max_hz = current_hz;

    let mut mode_idx: u32 = 0;
    loop {
        let mut mode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let more = unsafe {
            EnumDisplaySettingsExW(
                None,
                ENUM_DISPLAY_SETTINGS_MODE(mode_idx),
                &mut mode,
                ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
        };
        if !more.as_bool() {
            break;
        }
        if mode.dmPelsWidth == width && mode.dmPelsHeight == height && mode.dmDisplayFrequency > max_hz
        {
            max_hz = mode.dmDisplayFrequency;
        }
        mode_idx = mode_idx.saturating_add(1);
        if mode_idx > 4096 {
            break;
        }
    }

    Some((width, height, current_hz, max_hz))
}
