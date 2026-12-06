//! Hardware topology, Dual-CCD AMD X3D detection, Modern Standby (S0ix) vs S3 detection,
//! AC/DC power status, and token elevation inspection (zero `SeDebugPrivilege`).

use alphes_ipc::{HardwareProfile, PowerTopology};

/// Detect Dual-CCD AMD Ryzen X3D CPUs whose asymmetric 3D V-Cache scheduling relies on
/// Windows Balanced plan + Core Parking + Game Mode (switching to High Performance causes
/// -10% to -25% FPS loss!).
///
/// Single-CCD X3D CPUs (5700X3D, 5800X3D, 7800X3D, 9800X3D) do NOT require this bypass.
pub fn detect_dual_ccd_x3d(cpu_brand: &str) -> Option<String> {
    let upper = cpu_brand.to_ascii_uppercase();
    // Dual-CCD Ryzen 9 X3D SKUs (desktop & mobile HX3D asymmetric dual-CCD parts)
    const DUAL_CCD_X3D_MODELS: &[&str] = &[
        "7900X3D",
        "7950X3D",
        "9900X3D",
        "9950X3D",
        "7945HX3D",
        "9955HX3D",
    ];

    for model in DUAL_CCD_X3D_MODELS {
        if upper.contains(model) {
            return Some(format!(
                "Dual-CCD AMD {model} detected: Windows Balanced + Core Parking must stay active so games schedule onto the 3D V-Cache CCD (High Performance can drop FPS by 10-25%)."
            ));
        }
    }
    None
}

/// Query full live hardware, power topology, and privilege profile.
pub fn detect_hardware_profile() -> HardwareProfile {
    let cpu_brand = read_cpu_brand_string();
    let x3d_guard_reason = detect_dual_ccd_x3d(&cpu_brand);
    let is_dual_ccd_x3d = x3d_guard_reason.is_some();
    let logical_cores = detect_logical_cores();
    let power_topology = detect_power_topology();
    let (on_ac_power, has_battery) = query_ac_battery_status();
    let total_ram_mb = detect_total_ram_mb();
    let is_elevated_admin = is_process_elevated();
    let os_display = read_os_display_string();

    HardwareProfile {
        cpu_brand,
        logical_cores,
        is_dual_ccd_x3d,
        x3d_guard_reason,
        power_topology,
        on_ac_power,
        has_battery,
        total_ram_mb,
        is_elevated_admin,
        os_display,
    }
}

/// Query current AC/DC power status (`(on_ac_power, has_battery)`).
pub fn query_ac_battery_status() -> (Option<bool>, bool) {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut status = SYSTEM_POWER_STATUS::default();
        let ok = unsafe { GetSystemPowerStatus(&mut status) }.is_ok();
        if !ok {
            return (None, false);
        }
        let on_ac = match status.ACLineStatus {
            1 => Some(true),
            0 => Some(false),
            _ => None,
        };
        // Bit 7 (128) = No system battery; 255 = Unknown status
        let has_battery = status.BatteryFlag != 255 && (status.BatteryFlag & 128) == 0;
        (on_ac, has_battery)
    }
    #[cfg(not(windows))]
    {
        (Some(true), false)
    }
}

fn detect_logical_cores() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1)
}

fn detect_power_topology() -> PowerTopology {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES};
        let mut caps = SYSTEM_POWER_CAPABILITIES::default();
        let ok = unsafe { GetPwrCapabilities(&mut caps) };
        if ok.as_bool() {
            if caps.AoAc.as_bool() {
                PowerTopology::ModernStandbyS0ix
            } else {
                PowerTopology::ClassicS3
            }
        } else {
            PowerTopology::Unknown
        }
    }
    #[cfg(not(windows))]
    {
        PowerTopology::Unknown
    }
}

fn detect_total_ram_mb() -> u64 {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            return mem.ullTotalPhys / (1024 * 1024);
        }
        0
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Check whether the current process token is elevated (Administrator) using read-only `TOKEN_QUERY`.
pub fn is_process_elevated() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        let mut token = HANDLE::default();
        let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
        if opened.is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len: u32 = 0;
        let ok = unsafe {
            GetTokenInformation(
                token,
                TokenElevation,
                Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            )
        };
        unsafe {
            let _ = CloseHandle(token);
        }
        ok.is_ok() && elevation.TokenIsElevated != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn read_cpu_brand_string() -> String {
    #[cfg(windows)]
    {
        read_reg_sz_hklm(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string())
    }
    #[cfg(not(windows))]
    {
        "Unknown CPU".to_string()
    }
}

fn read_os_display_string() -> String {
    #[cfg(windows)]
    {
        let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let display_ver = read_reg_sz_hklm(key, "DisplayVersion").unwrap_or_default();
        let build_str = read_reg_sz_hklm(key, "CurrentBuildNumber").unwrap_or_default();
        let build_num: u32 = build_str.trim().parse().unwrap_or(0);
        let family = if build_num >= 22000 {
            "Windows 11"
        } else if build_num > 0 {
            "Windows 10"
        } else {
            "Windows"
        };
        match (display_ver.trim().is_empty(), build_num > 0) {
            (false, true) => format!("{family} {display_ver} (Build {build_num})"),
            (true, true) => format!("{family} (Build {build_num})"),
            _ => family.to_string(),
        }
    }
    #[cfg(not(windows))]
    {
        "Non-Windows".to_string()
    }
}

#[cfg(windows)]
pub(crate) fn read_reg_sz_hklm(subkey: &str, value_name: &str) -> Option<String> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    read_reg_sz(HKEY_LOCAL_MACHINE, subkey, value_name)
}

#[cfg(windows)]
pub(crate) fn read_reg_dword_hklm(subkey: &str, value_name: &str) -> Option<u32> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    read_reg_dword(HKEY_LOCAL_MACHINE, subkey, value_name)
}

#[cfg(windows)]
pub(crate) fn read_reg_dword_hkcu(subkey: &str, value_name: &str) -> Option<u32> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    read_reg_dword(HKEY_CURRENT_USER, subkey, value_name)
}

#[cfg(windows)]
fn read_reg_sz(
    root: windows::Win32::System::Registry::HKEY,
    subkey: &str,
    value_name: &str,
) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_SZ, REG_VALUE_TYPE,
    };

    let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let val_w: Vec<u16> = value_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return None;
    }

    let mut vtype = REG_VALUE_TYPE(0);
    let mut len: u32 = 0;
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut vtype),
            None,
            Some(&mut len),
        )
    };
    if res != ERROR_SUCCESS || vtype != REG_SZ || len < 2 {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return None;
    }

    let mut buf = vec![0u8; len as usize];
    let res2 = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut vtype),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if res2 != ERROR_SUCCESS {
        return None;
    }

    let u16s: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
    Some(String::from_utf16_lossy(&u16s[..end]))
}

#[cfg(windows)]
fn read_reg_dword(
    root: windows::Win32::System::Registry::HKEY,
    subkey: &str,
    value_name: &str,
) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_DWORD, REG_VALUE_TYPE,
    };

    let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let val_w: Vec<u16> = value_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return None;
    }

    let mut vtype = REG_VALUE_TYPE(0);
    let mut data: u32 = 0;
    let mut len: u32 = std::mem::size_of::<u32>() as u32;
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut vtype),
            Some((&mut data as *mut u32).cast()),
            Some(&mut len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if res == ERROR_SUCCESS && vtype == REG_DWORD {
        Some(data)
    } else {
        None
    }
}
