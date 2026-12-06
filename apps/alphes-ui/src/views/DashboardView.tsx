import { useMemo, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Cpu,
  Info,
  Lock,
  Power,
  RotateCcw,
  Shield,
  ShieldAlert,
  ShieldCheck,
  SkipForward,
  Terminal,
  Zap,
} from "lucide-react";
import type { Copy } from "../i18n/strings";
import type {
  BoostStatus,
  DiffOutcome,
  Lang,
  TweakDiffEntry,
} from "../types/ipc";
import { formatRamGb, formatTimestamp } from "../lib/format";
import { isTauriRuntime } from "../lib/api";
import { StatusBadge, type BadgeTone } from "../components/StatusBadge";
import { HeroMatrixBand } from "../components/PixelMatrix";

type DiffFilter = "all" | "applied" | "restored" | "skipped";

interface DashboardViewProps {
  status: BoostStatus | null;
  loading: boolean;
  busyAction: "toggle" | "restore" | null;
  actionError: string | null;
  disabled: boolean;
  lang: Lang;
  copy: Copy;
  onToggleBoost: () => void;
  onPanicRestore: () => void;
}

function outcomeTone(outcome: DiffOutcome): BadgeTone {
  switch (outcome) {
    case "applied":
    case "verified_restored":
      return "cyan";
    case "bypassed_safety":
    case "requires_admin":
    case "warning":
      return "amber";
    case "failed":
      return "crimson";
    case "skipped":
    case "not_applicable":
    default:
      return "neutral";
  }
}

function outcomeIcon(outcome: DiffOutcome) {
  switch (outcome) {
    case "applied":
    case "verified_restored":
      return <CheckCircle2 size={12} strokeWidth={2} />;
    case "bypassed_safety":
      return <ShieldCheck size={12} strokeWidth={2} />;
    case "requires_admin":
      return <Lock size={12} strokeWidth={2} />;
    case "warning":
    case "failed":
      return <AlertCircle size={12} strokeWidth={2} />;
    case "skipped":
    case "not_applicable":
    default:
      return <SkipForward size={12} strokeWidth={2} />;
  }
}

function matchesFilter(entry: TweakDiffEntry, filter: DiffFilter): boolean {
  if (filter === "all") return true;
  if (filter === "applied") return entry.outcome === "applied";
  if (filter === "restored") return entry.outcome === "verified_restored";
  return (
    entry.outcome === "skipped" ||
    entry.outcome === "bypassed_safety" ||
    entry.outcome === "requires_admin" ||
    entry.outcome === "not_applicable" ||
    entry.outcome === "warning" ||
    entry.outcome === "failed"
  );
}

export function DashboardView({
  status,
  loading,
  busyAction,
  actionError,
  disabled,
  lang,
  copy,
  onToggleBoost,
  onPanicRestore,
}: DashboardViewProps) {
  const [filter, setFilter] = useState<DiffFilter>("all");
  const [diffExpanded, setDiffExpanded] = useState<boolean>(() => {
    if (typeof window === "undefined" || isTauriRuntime()) return false;
    try {
      return new URLSearchParams(window.location.search).get("diff") === "open";
    } catch {
      return false;
    }
  });
  const d = copy.dashboard;

  const diffs = status?.diffs ?? [];
  const appliedCount = useMemo(
    () => diffs.filter((item) => item.outcome === "applied").length,
    [diffs]
  );
  const skippedOrWarnCount = useMemo(
    () =>
      diffs.filter(
        (item) =>
          item.outcome === "skipped" ||
          item.outcome === "bypassed_safety" ||
          item.outcome === "requires_admin" ||
          item.outcome === "not_applicable" ||
          item.outcome === "warning"
      ).length,
    [diffs]
  );
  const failedCount = useMemo(
    () => diffs.filter((item) => item.outcome === "failed").length,
    [diffs]
  );
  const filteredDiffs = useMemo(
    () => diffs.filter((entry) => matchesFilter(entry, filter)),
    [diffs, filter]
  );

  if (loading && !status) {
    return (
      <div className="space-y-5">
        <div className="h-[220px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
        <div className="h-[96px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
        <div className="h-[56px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
      </div>
    );
  }

  const boostActive = status?.boost_active ?? false;
  const state = status?.state ?? "off";
  const hw = status?.hardware;
  const hotkey = status?.config.hotkey ?? "Ctrl+Alt+B";
  const isWorking =
    busyAction !== null || state === "applying" || state === "reverting";

  const stateLabel =
    state === "applying"
      ? d.stateApplying
      : state === "reverting"
        ? d.stateReverting
        : boostActive
          ? d.stateActive
          : d.stateIdle;

  const powerTopologyLabel =
    hw?.power_topology === "modern_standby_s0ix"
      ? d.hwModernStandby
      : hw?.power_topology === "classic_s3"
        ? d.hwClassicS3
        : d.hwPowerUnknown;

  const powerSourceLabel = hw?.has_battery
    ? hw.on_ac_power === false
      ? d.hwBatteryPower
      : d.hwAcPower
    : d.hwDesktopAc;

  return (
    <div className="space-y-5">
      {/* Startup Recovery Notice */}
      {status?.recovery.recovered_on_startup && (
        <div
          role="status"
          className="flex items-start gap-3 rounded-[4px] border border-[#1F5B69] bg-[#10262D] px-4 py-3 text-[12px] text-[#CFF8FF]"
        >
          <Info size={16} strokeWidth={1.75} className="mt-0.5 shrink-0 text-[#50EBFF]" />
          <div>
            <div className="font-medium text-[#F5F5F5]">
              {d.recoveryBannerTitle}
            </div>
            {status.recovery.summary && (
              <p className="mt-0.5 text-[#AEEFFF]">{status.recovery.summary}</p>
            )}
          </div>
        </div>
      )}

      {/* Action Error Banner */}
      {actionError && (
        <div
          role="alert"
          className="flex items-start gap-3 rounded-[4px] border border-[#69242D] bg-[#2A1216] px-4 py-3 text-[12px] text-[#FFA1AB]"
        >
          <AlertCircle size={16} strokeWidth={1.75} className="mt-0.5 shrink-0 text-[#FF5C6C]" />
          <div className="min-w-0 break-words">{actionError}</div>
        </div>
      )}

      {/* Spacious Hero Boost Command Canvas */}
      <section
        aria-label={d.title}
        className={`overflow-hidden rounded-[4px] border transition-colors duration-200 ${
          boostActive
            ? "border-[#50EBFF]/70 bg-[#0E1A1F]"
            : "border-[#1C2633] bg-[#11151B]"
        }`}
      >
        <div className="px-7 py-7">
          <div className="flex flex-col gap-6 lg:flex-row lg:items-center lg:justify-between">
            <div className="min-w-0 space-y-2.5">
              <div className="flex flex-wrap items-center gap-3">
                <h1 className="text-[24px] font-medium tracking-[-0.025em] text-[#F5F5F5] leading-tight">
                  {boostActive ? d.heroTitleActive : d.heroTitleIdle}
                </h1>
                <StatusBadge
                  tone={boostActive ? "cyan" : "neutral"}
                  mono
                  icon={
                    <span
                      className={`h-1.5 w-1.5 rounded-full ${
                        boostActive ? "bg-[#50EBFF] live-dot" : "bg-[#7A7A7A]"
                      }`}
                    />
                  }
                >
                  {stateLabel}
                </StatusBadge>
                {status?.active_since_unix_ms && boostActive && (
                  <span className="font-mono text-[11px] text-[#50EBFF] tabular-nums">
                    {formatTimestamp(status.active_since_unix_ms, lang)}
                  </span>
                )}
              </div>

              <p
                className={`max-w-[66ch] text-[13.5px] leading-relaxed ${
                  boostActive ? "text-[#C5E9F0]" : "text-[#A7B0BC]"
                }`}
              >
                {boostActive
                  ? d.heroSubtitleActive(appliedCount, Math.max(diffs.length, 4))
                  : d.heroSubtitleIdle}
              </p>

              {/* Subtle hardware/guard confirmation metadata line */}
              <div className="flex flex-wrap items-center gap-x-4 gap-y-1 pt-1 text-[11.5px] text-[#8C95A2]">
                {status && (
                  <span className="inline-flex items-center gap-1.5">
                    <ShieldCheck
                      size={13}
                      strokeWidth={1.75}
                      className="shrink-0 text-[#50EBFF]"
                    />
                    <span>
                      {d.activeGuardsSummary(
                        status.last_session_guards.active_audio_pids.length,
                        status.last_session_guards.foreground_pid !== null
                      )}
                    </span>
                  </span>
                )}
                {hw?.os_display && (
                  <span className="font-mono text-[11px] text-[#7A7A7A]">
                    {hw.os_display}
                  </span>
                )}
              </div>
            </div>

            {/* Signature High-Contrast Action Pair: Soft White (#F5F5F5) + Electric Cyan (#50EBFF) */}
            <div className="flex flex-wrap items-center gap-3 shrink-0">
              <button
                type="button"
                disabled={disabled || isWorking}
                onClick={onPanicRestore}
                title={d.restoreAllHint}
                className="inline-flex cursor-pointer items-center justify-center gap-2 rounded-[4px] border border-[#F5F5F5] bg-[#F5F5F5] px-4 py-2.5 text-[13px] font-medium text-[#0D0D0D] transition-colors duration-150 hover:bg-[#DFE5EC] hover:border-[#DFE5EC] active:bg-[#CFD7E0] disabled:cursor-not-allowed disabled:opacity-45"
              >
                <RotateCcw
                  size={14}
                  strokeWidth={2}
                  className={busyAction === "restore" ? "animate-spin" : ""}
                />
                <span>
                  {busyAction === "restore" ? d.btnRestoring : d.btnRestoreAll}
                </span>
              </button>

              <button
                type="button"
                disabled={disabled || isWorking}
                onClick={onToggleBoost}
                className={`inline-flex cursor-pointer items-center justify-center gap-2.5 rounded-[4px] border px-5 py-2.5 text-[13.5px] font-semibold transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-50 ${
                  boostActive
                    ? "border-[#50EBFF] bg-[#10262D] text-[#50EBFF] hover:bg-[#163640] active:bg-[#0D2026]"
                    : "border-[#50EBFF] bg-[#50EBFF] text-[#0D0D0D] hover:bg-[#7CF1FF] hover:border-[#7CF1FF] active:bg-[#35DAF0]"
                }`}
              >
                <Power size={15} strokeWidth={2.25} />
                <span>
                  {busyAction === "toggle"
                    ? boostActive
                      ? d.btnReverting
                      : d.btnApplying
                    : boostActive
                      ? d.btnDisableBoost
                      : d.btnEnableBoost}
                </span>
                <kbd
                  className={`rounded-[2px] px-1.5 py-0.5 font-mono text-[10px] font-medium ${
                    boostActive
                      ? "border border-[#2A6F7F] bg-[#0B1C22] text-[#9CF4FF]"
                      : "border border-[#0D0D0D]/25 bg-[#0D0D0D]/12 text-[#0D0D0D]"
                  }`}
                >
                  {hotkey}
                </kbd>
              </button>
            </div>
          </div>
        </div>

        {/* Architectural Pixel-Matrix Footer Band (pure SVG geometry, zero overlap with text) */}
        <HeroMatrixBand active={boostActive} />
      </section>

      {/* 4-Column Hardware & Anti-Cheat Safety Telemetry Strip */}
      <section
        aria-label="Hardware and Safety Telemetry"
        className="grid grid-cols-1 gap-px overflow-hidden rounded-[4px] border border-[#1C2633] bg-[#1C2633] sm:grid-cols-2 lg:grid-cols-[1.3fr_1fr_0.95fr_1.15fr]"
      >
        {/* 1. CPU & X3D Guard */}
        <div className="bg-[#12161C] px-4 py-4 space-y-1.5 min-w-0">
          <div className="flex items-center gap-1.5 text-[11px] font-medium text-[#8C95A2]">
            <Cpu size={13} strokeWidth={1.75} className="shrink-0 text-[#7A7A7A]" />
            <span>{d.hwCpu}</span>
          </div>
          <div
            className="truncate text-[13px] font-medium text-[#F5F5F5]"
            title={hw?.cpu_brand}
          >
            {hw?.cpu_brand || "—"}
          </div>
          <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
            {hw?.is_dual_ccd_x3d ? (
              <StatusBadge tone="amber" icon={<ShieldAlert size={11} />}>
                {d.hwX3dGuardOn}
              </StatusBadge>
            ) : (
              <StatusBadge tone="neutral">{d.hwStandardTopology}</StatusBadge>
            )}
            {hw && hw.total_ram_mb > 0 && (
              <span className="font-mono text-[11px] text-[#8C95A2] tabular-nums whitespace-nowrap">
                {hw.logical_cores}T · {formatRamGb(hw.total_ram_mb)}
              </span>
            )}
          </div>
        </div>

        {/* 2. Power Topology */}
        <div className="bg-[#12161C] px-4 py-4 space-y-1.5 min-w-0">
          <div className="flex items-center gap-1.5 text-[11px] font-medium text-[#8C95A2]">
            <Zap size={13} strokeWidth={1.75} className="shrink-0 text-[#7A7A7A]" />
            <span>{d.hwPower}</span>
          </div>
          <div className="truncate text-[13px] font-medium text-[#F5F5F5]">
            {powerTopologyLabel}
          </div>
          <div className="flex items-center gap-1.5 pt-0.5">
            <StatusBadge
              tone={hw?.on_ac_power === false ? "amber" : "white"}
            >
              {powerSourceLabel}
            </StatusBadge>
          </div>
        </div>

        {/* 3. Privilege Level */}
        <div className="bg-[#12161C] px-4 py-4 space-y-1.5 min-w-0">
          <div className="flex items-center gap-1.5 text-[11px] font-medium text-[#8C95A2]">
            <Lock size={13} strokeWidth={1.75} className="shrink-0 text-[#7A7A7A]" />
            <span>{d.hwPrivilege}</span>
          </div>
          <div className="flex items-center gap-2">
            <StatusBadge tone={hw?.is_elevated_admin ? "cyan" : "amber"}>
              {hw?.is_elevated_admin ? d.hwAdmin : d.hwStandardUser}
            </StatusBadge>
          </div>
          <div className="text-[11px] text-[#8C95A2] leading-snug">
            {hw?.is_elevated_admin ? "WSearch / BITS ready" : d.hwAdminNote}
          </div>
        </div>

        {/* 4. Anti-Cheat Safe */}
        <div className="bg-[#12161C] px-4 py-4 space-y-1.5 min-w-0">
          <div className="flex items-center gap-1.5 text-[11px] font-medium text-[#8C95A2]">
            <Shield size={13} strokeWidth={1.75} className="shrink-0 text-[#50EBFF]" />
            <span>{d.hwAntiCheat}</span>
          </div>
          <div className="font-mono text-[11.5px] font-semibold text-[#50EBFF] tabular-nums whitespace-nowrap">
            {d.hwAntiCheatValue}
          </div>
          <div className="text-[11px] text-[#8C95A2] leading-snug">
            {d.hwAntiCheatDetail}
          </div>
        </div>
      </section>

      {/* Collapsible Exact Changes Diff Accordion (Collapsed by Default for Clean Focus) */}
      <section className="overflow-hidden rounded-[4px] border border-[#1C2633] bg-[#12161C]">
        <button
          type="button"
          aria-expanded={diffExpanded}
          onClick={() => setDiffExpanded((prev) => !prev)}
          className="flex w-full cursor-pointer flex-wrap items-center justify-between gap-3 px-5 py-3.5 text-left transition-colors duration-150 hover:bg-[#161D27]"
        >
          <div className="flex items-center gap-3 min-w-0">
            <Terminal
              size={15}
              strokeWidth={1.75}
              className={boostActive ? "shrink-0 text-[#50EBFF]" : "shrink-0 text-[#8C95A2]"}
            />
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2.5">
                <h2 className="text-[13.5px] font-medium text-[#F5F5F5]">
                  {d.diffHeading}
                </h2>
                <StatusBadge tone={failedCount > 0 ? "crimson" : boostActive ? "cyan" : "neutral"} mono>
                  {boostActive
                    ? d.diffSummaryActive(appliedCount, skippedOrWarnCount, failedCount)
                    : d.diffSummaryIdle(diffs.length)}
                </StatusBadge>
              </div>
            </div>
          </div>

          <span className="inline-flex shrink-0 items-center gap-1.5 rounded-[3px] border border-[#243244] bg-[#161E29] px-2.5 py-1 text-[11.5px] font-medium text-[#D5DCE4]">
            <span>{diffExpanded ? d.diffToggleHide : d.diffToggleShow}</span>
            {diffExpanded ? (
              <ChevronUp size={13} strokeWidth={2} />
            ) : (
              <ChevronDown size={13} strokeWidth={2} />
            )}
          </span>
        </button>

        {diffExpanded && (
          <div className="border-t border-[#1C2633]">
            {/* Filter Controls Bar */}
            <div className="flex flex-col gap-2.5 border-b border-[#1C2633] bg-[#0F1319] px-5 py-2.5 sm:flex-row sm:items-center sm:justify-between">
              <p className="text-[11.5px] text-[#8C95A2]">{d.diffSubtitle}</p>
              <div
                role="group"
                aria-label="Filter diff entries"
                className="inline-flex shrink-0 items-center rounded-[3px] border border-[#1C2633] bg-[#0D0D0D] p-0.5 text-[11px] font-medium"
              >
                {(
                  [
                    ["all", d.filterAll],
                    ["applied", d.filterApplied],
                    ["restored", d.filterRestored],
                    ["skipped", d.filterSkipped],
                  ] as [DiffFilter, string][]
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    onClick={() => setFilter(key)}
                    className={`cursor-pointer rounded-[2px] px-2.5 py-1 transition-colors duration-150 ${
                      filter === key
                        ? "bg-[#1C2633] text-[#F5F5F5]"
                        : "text-[#8C95A2] hover:text-[#F5F5F5]"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div className="overflow-x-auto">
              {diffs.length === 0 ? (
                <div className="px-6 py-9 text-center">
                  <div className="text-[13px] font-medium text-[#D5DCE4]">
                    {d.emptyDiffTitle}
                  </div>
                  <p className="mx-auto mt-1.5 max-w-[54ch] text-[12px] text-[#8C95A2] leading-relaxed">
                    {d.emptyDiffBody}
                  </p>
                </div>
              ) : filteredDiffs.length === 0 ? (
                <div className="px-6 py-7 text-center text-[12px] text-[#8C95A2]">
                  {d.noFilteredDiff}
                </div>
              ) : (
                <table className="w-full border-collapse text-left">
                  <thead>
                    <tr className="border-b border-[#1C2633] bg-[#0F141B] text-[11px] font-medium text-[#8C95A2]">
                      <th className="px-5 py-2.5">{d.colTweak}</th>
                      <th className="px-4 py-2.5">{d.colBefore}</th>
                      <th className="px-4 py-2.5">{d.colAfter}</th>
                      <th className="px-5 py-2.5 text-right">{d.colStatus}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#1A222D] text-[12px]">
                    {filteredDiffs.map((entry) => (
                      <tr
                        key={`${entry.tweak_id}-${entry.timestamp_unix_ms}`}
                        className="transition-colors duration-100 hover:bg-[#161E29]"
                      >
                        <td className="px-5 py-3 align-top">
                          <div className="font-medium text-[#F5F5F5]">
                            {entry.label}
                          </div>
                          <div className="mt-1 flex flex-wrap items-center gap-1.5">
                            <StatusBadge tone="white">{entry.bottleneck_tag}</StatusBadge>
                            {entry.affected_count > 0 && (
                              <span className="font-mono text-[10px] text-[#8C95A2] tabular-nums">
                                ×{entry.affected_count}
                              </span>
                            )}
                          </div>
                          {entry.detail && (
                            <p className="mt-1.5 max-w-[46ch] text-[11px] text-[#8C95A2] leading-relaxed">
                              {entry.detail}
                            </p>
                          )}
                        </td>
                        <td className="px-4 py-3 align-top font-mono text-[11px] text-[#A7B0BC] tabular-nums">
                          {entry.before}
                        </td>
                        <td className="px-4 py-3 align-top font-mono text-[11px] text-[#F5F5F5] tabular-nums">
                          {entry.after}
                        </td>
                        <td className="px-5 py-3 align-top text-right">
                          <StatusBadge
                            tone={outcomeTone(entry.outcome)}
                            icon={outcomeIcon(entry.outcome)}
                          >
                            {copy.outcomes[entry.outcome]}
                          </StatusBadge>
                          <div className="mt-1 font-mono text-[10px] text-[#7A7A7A] tabular-nums">
                            {formatTimestamp(entry.timestamp_unix_ms, lang)}
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
