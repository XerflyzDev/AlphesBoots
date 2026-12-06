//! Persistent `%LOCALAPPDATA%\AlphesBoots\config.json` storage with validation and normalization.

use crate::error::CoreError;
use crate::paths::write_file_atomic;
use alphes_ipc::{parse_hotkey, UserConfig};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Manages reading, validating, and atomically saving `UserConfig`.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load config from disk, or return defaults if the file does not exist yet.
    /// If the existing file is corrupt, backs it up once and falls back to safe defaults.
    pub fn load_or_default(&self) -> Result<UserConfig, CoreError> {
        if !self.path.exists() {
            let defaults = UserConfig::default();
            self.save(&defaults)?;
            return Ok(defaults);
        }

        let raw = fs::read_to_string(&self.path)?;
        match serde_json::from_str::<UserConfig>(&raw) {
            Ok(cfg) => Ok(sanitize_config(cfg)),
            Err(_) => {
                // Preserve corrupt file for debugging and reset safely.
                let backup = self.path.with_extension("json.corrupt.bak");
                let _ = fs::rename(&self.path, backup);
                let defaults = UserConfig::default();
                self.save(&defaults)?;
                Ok(defaults)
            }
        }
    }

    /// Validate, normalize, and atomically persist a user config update.
    pub fn validate_and_save(&self, mut config: UserConfig) -> Result<UserConfig, CoreError> {
        let parsed = parse_hotkey(&config.hotkey).ok_or_else(|| {
            CoreError::InvalidConfig(format!(
                "Invalid hotkey '{}': must include a modifier (Ctrl/Alt/Shift/Win) + key (A-Z, 0-9, F1-F12)",
                config.hotkey
            ))
        })?;
        config.hotkey = parsed.normalized;
        config = sanitize_config(config);
        self.save(&config)?;
        Ok(config)
    }

    pub fn save(&self, config: &UserConfig) -> Result<(), CoreError> {
        let bytes = serde_json::to_vec_pretty(config)?;
        write_file_atomic(&self.path, &bytes)
    }
}

/// Normalize executable lists (lowercase, trimmed, deduplicated) and ensure valid hotkey.
pub fn sanitize_config(mut config: UserConfig) -> UserConfig {
    config.schema_version = 1;
    if let Some(parsed) = parse_hotkey(&config.hotkey) {
        config.hotkey = parsed.normalized;
    } else {
        config.hotkey = alphes_ipc::DEFAULT_HOTKEY.to_string();
    }
    config.process_whitelist = normalize_exe_list(config.process_whitelist);
    config.extra_background_targets = normalize_exe_list(config.extra_background_targets);
    config
}

pub fn normalize_exe_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    // Keep only the basename if a full path was pasted.
    let base = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    if base.is_empty() {
        return None;
    }
    let mut lower = base.to_ascii_lowercase();
    if !lower.ends_with(".exe") && !lower.contains('.') {
        lower.push_str(".exe");
    }
    Some(lower)
}

fn normalize_exe_list(items: Vec<String>) -> Vec<String> {
    let mut unique = BTreeSet::new();
    for item in items {
        if let Some(norm) = normalize_exe_name(&item) {
            unique.insert(norm);
        }
    }
    unique.into_iter().collect()
}
