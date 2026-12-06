import { useState } from "react";
import {
  AlertTriangle,
  BellOff,
  Check,
  CheckCircle2,
  Copy as CopyIcon,
  Eye,
  Info,
  RefreshCw,
  RotateCw,
  ShieldAlert,
} from "lucide-react";
import type { Copy } from "../i18n/strings";
import type { AdvisorReport, AdvisorSeverity, Lang } from "../types/ipc";
import { formatTimestamp } from "../lib/format";
import { StatusBadge, type BadgeTone } from "../components/StatusBadge";

interface AdvisorViewProps {
  report: AdvisorReport | null;
  loading: boolean;
  error: string | null;
  disabled: boolean;
  lang: Lang;
  copy: Copy;
  onRefresh: () => void;
}

function severityTone(severity: AdvisorSeverity): BadgeTone {
  switch (severity) {
    case "good":
      return "cyan";
    case "warning":
    case "advisory":
      return "amber";
    case "security_risk":
      return "crimson";
    case "info":
    default:
      return "white";
  }
}

function severityIcon(severity: AdvisorSeverity) {
  switch (severity) {
    case "good":
      return <CheckCircle2 size={12} strokeWidth={2} />;
    case "warning":
    case "advisory":
      return <AlertTriangle size={12} strokeWidth={2} />;
    case "security_risk":
      return <ShieldAlert size={12} strokeWidth={2} />;
    case "info":
    default:
      return <Info size={12} strokeWidth={2} />;
  }
}

export function AdvisorView({
  report,
  loading,
  error,
  disabled,
  lang,
  copy,
  onRefresh,
}: AdvisorViewProps) {
  const a = copy.advisor;
  const [copiedPath, setCopiedPath] = useState(false);

  const handleCopySettingsUri = async () => {
    try {
      await navigator.clipboard.writeText(a.dndSettingsPath);
      setCopiedPath(true);
      setTimeout(() => setCopiedPath(false), 2000);
    } catch {
      // Clipboard may be restricted in certain contexts; fail silently.
    }
  };

  return (
    <div className="space-y-5">
      {/* Header Row with High-Contrast Soft White Refresh Action */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-[22px] font-medium tracking-[-0.025em] text-[#F5F5F5]">
              {a.title}
            </h1>
            <StatusBadge tone="neutral" icon={<Eye size={11} />}>
              {a.readOnlyBadge}
            </StatusBadge>
          </div>
          <p className="mt-1 max-w-[70ch] text-[13px] text-[#A7B0BC]">
            {a.subtitle}
          </p>
        </div>

        <div className="flex items-center gap-3 shrink-0">
          {report && (
            <span className="font-mono text-[11px] text-[#8C95A2] tabular-nums">
              {a.lastChecked}: {formatTimestamp(report.generated_at_unix_ms, lang)}
            </span>
          )}
          <button
            type="button"
            disabled={disabled || loading}
            onClick={onRefresh}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-[4px] border border-[#F5F5F5] bg-[#F5F5F5] px-3.5 py-2 text-[12px] font-medium text-[#0D0D0D] transition-colors duration-150 hover:bg-[#DFE5EC] active:bg-[#CFD7E0] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <RefreshCw
              size={13}
              strokeWidth={1.9}
              className={loading ? "animate-spin" : ""}
            />
            <span>{loading ? a.refreshingBtn : a.refreshBtn}</span>
          </button>
        </div>
      </div>

      {error && (
        <div
          role="alert"
          className="rounded-[4px] border border-[#69242D] bg-[#2A1216] px-4 py-3 text-[12px] text-[#FFA1AB]"
        >
          {error}
        </div>
      )}

      {/* Diagnostic Audit List */}
      {loading && !report ? (
        <div className="space-y-3">
          <div className="h-[104px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
          <div className="h-[104px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
          <div className="h-[132px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
        </div>
      ) : (
        <div className="divide-y divide-[#1C2633] rounded-[4px] border border-[#1C2633] bg-[#12161C]">
          {(report?.items ?? []).map((item) => (
            <article key={item.id} className="px-5 py-4 space-y-3">
              <div className="flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="text-[14px] font-medium text-[#F5F5F5]">
                      {item.title}
                    </h2>
                    <StatusBadge
                      tone={severityTone(item.severity)}
                      icon={severityIcon(item.severity)}
                    >
                      {a.severityLabels[item.severity]}
                    </StatusBadge>
                    {item.requires_reboot && (
                      <StatusBadge tone="neutral" icon={<RotateCw size={11} />}>
                        {a.rebootBadge}
                      </StatusBadge>
                    )}
                  </div>
                  <p className="max-w-[72ch] text-[12px] text-[#A7B0BC] leading-relaxed">
                    {item.summary}
                  </p>
                </div>
                <span className="shrink-0 font-mono text-[11px] text-[#7A7A7A]">
                  {item.category}
                </span>
              </div>

              {/* Current vs Recommended Values */}
              <div className="grid grid-cols-1 gap-2 rounded-[3px] border border-[#1C2633] bg-[#0F1319] px-3.5 py-2.5 text-[12px] sm:grid-cols-2">
                <div>
                  <div className="text-[11px] text-[#8C95A2]">
                    {a.currentLabel}
                  </div>
                  <div className="mt-0.5 font-mono text-[12px] font-medium text-[#F5F5F5] tabular-nums">
                    {item.current_value}
                  </div>
                </div>
                <div>
                  <div className="text-[11px] text-[#8C95A2]">
                    {a.recommendedLabel}
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#D5DCE4]">
                    {item.recommended_value}
                  </div>
                </div>
              </div>

              {/* Guidance Step */}
              <p className="text-[12px] text-[#A7B0BC] leading-relaxed">
                {item.guidance}
              </p>

              {/* Prominent FACEIT AC & Security Warning when present */}
              {item.security_or_ac_warning && (
                <div
                  role="note"
                  className="flex items-start gap-2.5 rounded-[3px] border border-[#69242D] bg-[#2A1216] px-3.5 py-2.5 text-[12px]"
                >
                  <ShieldAlert
                    size={16}
                    strokeWidth={1.85}
                    className="mt-0.5 shrink-0 text-[#FF5C6C]"
                  />
                  <div>
                    <div className="font-medium text-[#FFD0D5]">
                      {a.faceitWarningTitle}
                    </div>
                    <p className="mt-0.5 text-[#FFA1AB] leading-relaxed">
                      {item.security_or_ac_warning}
                    </p>
                  </div>
                </div>
              )}
            </article>
          ))}
        </div>
      )}

      {/* Native Windows 11 Gaming DND Guide */}
      <section className="rounded-[4px] border border-[#1C2633] bg-[#12161C] px-5 py-4 space-y-3">
        <div className="flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
          <div className="flex items-start gap-2.5">
            <BellOff
              size={16}
              strokeWidth={1.75}
              className="mt-0.5 shrink-0 text-[#50EBFF]"
            />
            <div>
              <h2 className="text-[14px] font-medium text-[#F5F5F5]">
                {a.dndTitle}
              </h2>
              <p className="mt-0.5 max-w-[68ch] text-[12px] text-[#A7B0BC] leading-relaxed">
                {a.dndSubtitle}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={handleCopySettingsUri}
            className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-[3px] border border-[#2B394B] bg-[#161E29] px-3 py-1.5 text-[11px] font-medium text-[#F5F5F5] transition-colors duration-150 hover:bg-[#1C2633]"
          >
            {copiedPath ? (
              <Check size={12} strokeWidth={2} className="text-[#50EBFF]" />
            ) : (
              <CopyIcon size={12} strokeWidth={1.75} />
            )}
            <span>{copiedPath ? a.copiedPathBtn : a.copyPathBtn}</span>
          </button>
        </div>

        <ol className="list-decimal space-y-1.5 pl-5 text-[12px] text-[#D5DCE4]">
          {a.dndSteps.map((step) => (
            <li key={step} className="leading-relaxed">
              {step}
            </li>
          ))}
        </ol>

        <div className="inline-flex items-center gap-2 rounded-[3px] border border-[#1C2633] bg-[#0F1319] px-2.5 py-1 font-mono text-[11px] text-[#50EBFF]">
          <span>{a.dndSettingsPath}</span>
        </div>
      </section>
    </div>
  );
}
