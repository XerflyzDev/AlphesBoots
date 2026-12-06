//! Vetted Phase 1 Safe Preset `TweakModule` trait and implementations.
//!
//! Hard Safety Invariants across all tweaks:
//! - ZERO `NtSuspendProcess`
//! - ZERO service `StartType` modifications
//! - ZERO `OpenProcess` handles on games, anti-cheat, Defender, Session 0, or GPU drivers
//! - ZERO `SeDebugPrivilege`
//! - ZERO `GetProcessInformation(ProcessPowerThrottling)` calls (write-only in Win32)

pub mod background_eco_qos;
pub mod power_boost;
pub mod safe_service_pause;
pub mod wifi_latency;

use crate::error::CoreError;
use crate::journal::TweakJournalRecord;
use crate::paths::now_unix_ms;
use alphes_ipc::{
    DiffOutcome, HardwareProfile, SessionGuards, TweakDiffEntry, TweakId, UserConfig,
};

/// Shared read-only context passed to tweak module lifecycle calls.
pub struct TweakContext<'a> {
    pub config: &'a UserConfig,
    pub hardware: &'a HardwareProfile,
    pub guards: &'a SessionGuards,
}

/// Pre-apply snapshot captured before a tweak mutates any OS state.
#[derive(Debug, Clone)]
pub enum TweakSnapshot {
    None,
    BackgroundEcoQos(background_eco_qos::EcoQosSnapshot),
    PowerBoost(power_boost::PowerBoostSnapshot),
    SafeServicePause(safe_service_pause::ServicePauseSnapshot),
    WifiLatency(wifi_latency::WifiLatencySnapshot),
}

/// Result of applying a single tweak module.
#[derive(Debug, Clone)]
pub struct TweakApplyResult {
    pub diff: TweakDiffEntry,
    pub journal_record: Option<TweakJournalRecord>,
}

/// Result of reverting a single tweak module.
#[derive(Debug, Clone)]
pub struct TweakRevertResult {
    pub diff: TweakDiffEntry,
}

/// Unified interface implemented by every reversible tweak module.
pub trait TweakModule: Send + Sync {
    fn id(&self) -> TweakId;
    fn label(&self) -> &'static str;
    fn category(&self) -> &'static str;
    fn bottleneck_tag(&self) -> &'static str;
    fn is_enabled(&self, config: &UserConfig) -> bool;

    /// Capture pre-change OS state without mutating anything.
    fn snapshot(&self, ctx: &TweakContext<'_>) -> Result<TweakSnapshot, CoreError>;

    /// Apply the tweak using the captured pre-change snapshot.
    fn apply(&self, ctx: &TweakContext<'_>, snapshot: &TweakSnapshot) -> TweakApplyResult;

    /// Verify that the applied tweak took effect cleanly.
    fn verify(&self, ctx: &TweakContext<'_>, record: &TweakJournalRecord) -> bool;

    /// Revert the tweak from its persisted journal record and verify restoration.
    /// `post_reboot == true` indicates the volatile boot sentinel changed (BSOD/reboot cleanup).
    fn revert(
        &self,
        ctx: &TweakContext<'_>,
        record: &TweakJournalRecord,
        post_reboot: bool,
    ) -> TweakRevertResult;
}

/// Helper to construct a `TweakDiffEntry` with consistent metadata.
#[allow(clippy::too_many_arguments)]
pub fn make_diff(
    id: TweakId,
    outcome: DiffOutcome,
    before: impl Into<String>,
    after: impl Into<String>,
    verified_restored: Option<bool>,
    detail: impl Into<String>,
    affected_count: usize,
) -> TweakDiffEntry {
    TweakDiffEntry {
        tweak_id: id,
        label: id.label().to_string(),
        category: id.category().to_string(),
        bottleneck_tag: id.bottleneck_tag().to_string(),
        outcome,
        before: before.into(),
        after: after.into(),
        verified_restored,
        detail: detail.into(),
        affected_count,
        timestamp_unix_ms: now_unix_ms(),
    }
}
