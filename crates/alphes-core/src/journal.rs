//! Atomic Write-Ahead Snapshot Journal + `REG_OPTION_VOLATILE` boot-session sentinel.
//!
//! Why `REG_OPTION_VOLATILE`?
//! A volatile registry key (`HKCU\Software\AlphesBoots\BootSentinel`) exists ONLY in kernel
//! memory for the lifetime of the current Windows boot / user session and disappears
//! automatically on reboot, BSOD, or power loss — eliminating clock-drift and uptime bugs when
//! deciding whether an unclean journal came from a same-boot crash vs a previous boot.

use crate::error::CoreError;
use crate::paths::{now_unix_ms, write_file_atomic};
use alphes_ipc::TweakId;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Registry subkey path under `HKEY_CURRENT_USER` created with `REG_OPTION_VOLATILE`.
pub const BOOT_SENTINEL_SUBKEY: &str = r"Software\AlphesBoots\BootSentinel";
pub const BOOT_SENTINEL_VALUE: &str = "SessionToken";

/// Write-ahead journal lifecycle phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalPhase {
    Applying,
    Active,
    Reverting,
}

/// Captured snapshot of a single background process demoted by `background_eco_qos`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessEcoRecord {
    pub pid: u32,
    pub exe_name: String,
    /// Exact `GetProcessTimes` creation time in 100ns ticks — verified before revert to prevent PID-reuse bugs!
    pub creation_time_100ns: u64,
    /// Original `GetPriorityClass` return value (e.g., `NORMAL_PRIORITY_CLASS = 0x20`).
    pub prev_priority_class: u32,
}

/// Captured snapshot of `power_boost` changes (either S0ix Overlay or S3 Cloned Plan).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PowerBoostRecord {
    ModernStandbyOverlay {
        /// Original user overlay GUID read from `PowerGetActualOverlayScheme` before boost.
        original_overlay_guid: String,
        /// Overlay GUID applied during boost (`Best Performance`).
        applied_overlay_guid: String,
        /// Whether system was on AC power when the overlay was applied.
        applied_on_ac: bool,
        /// Set to true if AC/DC power source changed while boost was active.
        power_source_changed: bool,
    },
    ClassicS3ClonedScheme {
        /// User's active power scheme GUID before boost (never mutated).
        original_scheme_guid: String,
        /// Temporary cloned High Performance scheme GUID created via `PowerDuplicateScheme`.
        cloned_scheme_guid: String,
    },
}

/// Captured snapshot of `safe_service_pause` changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicePauseRecord {
    /// Strict allowlisted service names that WE actually transitioned from Running -> Stopped.
    pub stopped_services: Vec<String>,
}

/// Captured snapshot of `wifi_latency` changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiLatencyRecord {
    /// WLAN interface GUIDs where `wlan_intf_opcode_media_streaming_mode` was enabled.
    pub interface_guids: Vec<String>,
    /// Previous boolean state for each GUID (same index order).
    pub previous_streaming_states: Vec<bool>,
}

/// Per-tweak persisted undo record stored inside `journal.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TweakJournalRecord {
    BackgroundEcoQos {
        processes: Vec<ProcessEcoRecord>,
    },
    PowerBoost {
        record: PowerBoostRecord,
    },
    SafeServicePause {
        record: ServicePauseRecord,
    },
    WifiLatency {
        record: WifiLatencyRecord,
    },
}

impl TweakJournalRecord {
    pub const fn tweak_id(&self) -> TweakId {
        match self {
            Self::BackgroundEcoQos { .. } => TweakId::BackgroundEcoQos,
            Self::PowerBoost { .. } => TweakId::PowerBoost,
            Self::SafeServicePause { .. } => TweakId::SafeServicePause,
            Self::WifiLatency { .. } => TweakId::WifiLatency,
        }
    }
}

/// Complete on-disk write-ahead snapshot journal (`%LOCALAPPDATA%\AlphesBoots\state\journal.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotJournal {
    pub schema_version: u32,
    /// Value of `HKCU\Software\AlphesBoots\BootSentinel\SessionToken` when boost began.
    pub boot_sentinel_id: String,
    pub phase: JournalPhase,
    pub started_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    pub records: Vec<TweakJournalRecord>,
}

impl SnapshotJournal {
    pub fn new(boot_sentinel_id: String) -> Self {
        let now = now_unix_ms();
        Self {
            schema_version: 1,
            boot_sentinel_id,
            phase: JournalPhase::Applying,
            started_at_unix_ms: now,
            updated_at_unix_ms: now,
            records: Vec::new(),
        }
    }

    pub fn upsert_record(&mut self, record: TweakJournalRecord) {
        let id = record.tweak_id();
        self.records.retain(|r| r.tweak_id() != id);
        self.records.push(record);
        self.updated_at_unix_ms = now_unix_ms();
    }
}

/// Classification when recovering an existing journal on startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryClassification {
    /// Same boot session: `alphes-tray` crashed or was force-killed while Boost was active.
    /// Must perform full live revert (processes with creation-time check, power, services, Wi-Fi).
    SameBootCrash,
    /// Different boot session: Windows rebooted or BSOD'd (`REG_OPTION_VOLATILE` key vanished).
    /// Must NOT touch recycled PIDs; clean up persistent artifacts (cloned power scheme) only.
    PostRebootCleanup,
}

/// Abstraction over the `REG_OPTION_VOLATILE` boot-session sentinel (mockable in tests).
pub trait BootSentinelProvider: Send + Sync {
    /// Obtain or create the volatile session token for the current Windows boot session.
    fn current_boot_token(&self) -> Result<String, CoreError>;
}

/// Real Windows `REG_OPTION_VOLATILE` registry sentinel (`HKCU\Software\AlphesBoots\BootSentinel`).
#[derive(Debug, Default, Clone)]
pub struct WindowsVolatileBootSentinel;

impl BootSentinelProvider for WindowsVolatileBootSentinel {
    fn current_boot_token(&self) -> Result<String, CoreError> {
        #[cfg(windows)]
        {
            get_or_create_volatile_registry_token()
        }
        #[cfg(not(windows))]
        {
            Ok(format!("nonwin-{}", std::process::id()))
        }
    }
}

#[cfg(windows)]
fn get_or_create_volatile_registry_token() -> Result<String, CoreError> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_OPTION_VOLATILE, REG_SZ, REG_VALUE_TYPE,
    };

    struct HkeyGuard(HKEY);
    impl Drop for HkeyGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    // Ensure parent key HKCU\Software\AlphesBoots exists as non-volatile so only
    // the child BootSentinel key is volatile (avoids ERROR_CHILD_MUST_BE_VOLATILE).
    let parent_wide: Vec<u16> = r"Software\AlphesBoots"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let child_wide: Vec<u16> = "BootSentinel"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let val_wide: Vec<u16> = BOOT_SENTINEL_VALUE
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut parent_hkey = HKEY::default();
    let parent_status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(parent_wide.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_WRITE,
            None,
            &mut parent_hkey,
            None,
        )
    };
    if parent_status != ERROR_SUCCESS {
        return Err(CoreError::win32(
            "RegCreateKeyExW(Software\\AlphesBoots)",
            parent_status.0,
            format!("Failed to open parent registry key: {:?}", parent_status),
        ));
    }
    let _parent_guard = HkeyGuard(parent_hkey);

    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            parent_hkey,
            PCWSTR(child_wide.as_ptr()),
            0,
            None,
            REG_OPTION_VOLATILE,
            KEY_READ | KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(CoreError::win32(
            "RegCreateKeyExW(REG_OPTION_VOLATILE)",
            status.0,
            format!("Failed to create volatile boot sentinel key: {:?}", status),
        ));
    }
    let _guard = HkeyGuard(hkey);

    // Check if a volatile SessionToken already exists in this boot session.
    let mut value_type = REG_VALUE_TYPE(0);
    let mut byte_len: u32 = 0;
    let query_len = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_wide.as_ptr()),
            None,
            Some(&mut value_type),
            None,
            Some(&mut byte_len),
        )
    };

    if query_len == ERROR_SUCCESS && value_type == REG_SZ && byte_len >= 2 {
        let mut buf = vec![0u8; byte_len as usize];
        let query_data = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(val_wide.as_ptr()),
                None,
                Some(&mut value_type),
                Some(buf.as_mut_ptr()),
                Some(&mut byte_len),
            )
        };
        if query_data == ERROR_SUCCESS {
            let u16s: Vec<u16> = buf
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let trimmed = u16s
                .iter()
                .position(|&c| c == 0)
                .map(|idx| &u16s[..idx])
                .unwrap_or(&u16s);
            let existing = String::from_utf16_lossy(trimmed);
            if !existing.is_empty() {
                return Ok(existing);
            }
        }
    }

    // Create a fresh unique token for this boot session.
    let token = format!("boot-{}-pid-{}", now_unix_ms(), std::process::id());
    let token_wide: Vec<u16> = token.encode_utf16().chain(std::iter::once(0)).collect();
    let token_bytes: Vec<u8> = token_wide
        .iter()
        .flat_map(|&w| w.to_le_bytes())
        .collect();

    let set_status = unsafe {
        RegSetValueExW(
            hkey,
            PCWSTR(val_wide.as_ptr()),
            0,
            REG_SZ,
            Some(&token_bytes),
        )
    };
    if set_status != ERROR_SUCCESS {
        return Err(CoreError::win32(
            "RegSetValueExW(BootSentinel)",
            set_status.0,
            format!("Failed to write volatile boot sentinel token: {:?}", set_status),
        ));
    }

    Ok(token)
}

/// Atomic file-backed journal persistence manager.
#[derive(Debug, Clone)]
pub struct JournalStore {
    path: PathBuf,
}

impl JournalStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Atomically persist journal (`write temp + sync_all + atomic replace`).
    pub fn save_atomic(&self, journal: &SnapshotJournal) -> Result<(), CoreError> {
        let bytes = serde_json::to_vec_pretty(journal)?;
        write_file_atomic(&self.path, &bytes)
    }

    /// Load existing journal if present.
    pub fn load(&self) -> Result<Option<SnapshotJournal>, CoreError> {
        if !self.path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&self.path)?;
        let journal: SnapshotJournal = serde_json::from_str(&raw)?;
        Ok(Some(journal))
    }

    /// Remove journal after verified restoration or post-reboot cleanup.
    pub fn clear(&self) -> Result<(), CoreError> {
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        Ok(())
    }

    /// Compare a dirty journal's boot sentinel against the live volatile sentinel.
    pub fn classify_recovery(
        journal: &SnapshotJournal,
        current_boot_token: &str,
    ) -> RecoveryClassification {
        if journal.boot_sentinel_id == current_boot_token {
            RecoveryClassification::SameBootCrash
        } else {
            RecoveryClassification::PostRebootCleanup
        }
    }
}
