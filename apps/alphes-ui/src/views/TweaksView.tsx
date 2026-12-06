import { useEffect, useState, type FormEvent } from "react";
import {
  Check,
  Info,
  Lock,
  Plus,
  Save,
  ShieldCheck,
  Volume2,
  X,
} from "lucide-react";
import type { Copy } from "../i18n/strings";
import type { BoostStatus, UserConfig } from "../types/ipc";
import { normalizeExeInput } from "../lib/format";
import { StatusBadge } from "../components/StatusBadge";
import { SwitchControl } from "../components/SwitchControl";
import { TweakMatrixTile } from "../components/PixelMatrix";

interface TweaksViewProps {
  status: BoostStatus | null;
  disabled: boolean;
  saving: boolean;
  saveError: string | null;
  copy: Copy;
  onSaveConfig: (next: UserConfig) => Promise<boolean>;
}

const HOTKEY_PRESETS = [
  "Ctrl+Alt+B",
  "Ctrl+Alt+G",
  "Ctrl+Shift+B",
  "Ctrl+Shift+F9",
  "Alt+F10",
];

export function TweaksView({
  status,
  disabled,
  saving,
  saveError,
  copy,
  onSaveConfig,
}: TweaksViewProps) {
  const t = copy.tweaks;
  const [draft, setDraft] = useState<UserConfig | null>(
    status?.config ?? null
  );
  const [whitelistInput, setWhitelistInput] = useState("");
  const [whitelistError, setWhitelistError] = useState<string | null>(null);
  const [targetInput, setTargetInput] = useState("");
  const [targetError, setTargetError] = useState<string | null>(null);
  const [savedFeedback, setSavedFeedback] = useState(false);

  const serializedLive = status ? JSON.stringify(status.config) : "";
  const isDirty =
    draft !== null && status !== null && JSON.stringify(draft) !== serializedLive;

  useEffect(() => {
    if (status && !isDirty) {
      setDraft(structuredClone(status.config));
    }
  }, [status, isDirty]);

  if (!status || !draft) {
    return (
      <div className="space-y-4">
        <div className="h-[280px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
        <div className="h-[220px] animate-pulse rounded-[4px] border border-[#1C2633] bg-[#12161C]" />
      </div>
    );
  }

  const updateTweak = <K extends keyof UserConfig["tweaks"]>(
    key: K,
    val: UserConfig["tweaks"][K]
  ) => {
    setDraft((prev) =>
      prev ? { ...prev, tweaks: { ...prev.tweaks, [key]: val } } : prev
    );
    setSavedFeedback(false);
  };

  const handleAddWhitelist = (e: FormEvent) => {
    e.preventDefault();
    const exe = normalizeExeInput(whitelistInput);
    if (!exe) {
      setWhitelistError(t.invalidExeHint);
      return;
    }
    if (draft.process_whitelist.includes(exe)) {
      setWhitelistError(t.duplicateHint);
      return;
    }
    setDraft({
      ...draft,
      process_whitelist: [...draft.process_whitelist, exe],
    });
    setWhitelistInput("");
    setWhitelistError(null);
    setSavedFeedback(false);
  };

  const handleRemoveWhitelist = (exe: string) => {
    setDraft({
      ...draft,
      process_whitelist: draft.process_whitelist.filter((item) => item !== exe),
    });
    setSavedFeedback(false);
  };

  const handleAddTarget = (e: FormEvent) => {
    e.preventDefault();
    const exe = normalizeExeInput(targetInput);
    if (!exe) {
      setTargetError(t.invalidExeHint);
      return;
    }
    if (
      draft.extra_background_targets.includes(exe) ||
      status.default_background_targets.includes(exe)
    ) {
      setTargetError(t.duplicateHint);
      return;
    }
    setDraft({
      ...draft,
      extra_background_targets: [...draft.extra_background_targets, exe],
    });
    setTargetInput("");
    setTargetError(null);
    setSavedFeedback(false);
  };

  const handleRemoveTarget = (exe: string) => {
    setDraft({
      ...draft,
      extra_background_targets: draft.extra_background_targets.filter(
        (item) => item !== exe
      ),
    });
    setSavedFeedback(false);
  };

  const handleSave = async () => {
    const ok = await onSaveConfig(draft);
    if (ok) {
      setSavedFeedback(true);
      setTimeout(() => setSavedFeedback(false), 2600);
    }
  };

  const handleDiscard = () => {
    setDraft(structuredClone(status.config));
    setWhitelistError(null);
    setTargetError(null);
  };

  const isAdmin = status.hardware.is_elevated_admin;
  const isX3d = status.hardware.is_dual_ccd_x3d;

  return (
    <div className="space-y-6">
      {/* Header + Inline Save Bar */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div>
          <h1 className="text-[22px] font-medium tracking-[-0.025em] text-[#F5F5F5]">
            {t.title}
          </h1>
          <p className="mt-1 max-w-[68ch] text-[13px] text-[#A7B0BC]">
            {t.subtitle}
          </p>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {savedFeedback && !isDirty && (
            <StatusBadge tone="cyan" icon={<Check size={12} />}>
              {t.savedToast}
            </StatusBadge>
          )}
          {isDirty && (
            <>
              <button
                type="button"
                disabled={saving}
                onClick={handleDiscard}
                className="cursor-pointer rounded-[4px] border border-[#2B394B] bg-[#151D27] px-3.5 py-1.5 text-[12px] font-medium text-[#D5DCE4] transition-colors duration-150 hover:bg-[#1C2633] disabled:opacity-50"
              >
                {t.discardBtn}
              </button>
              <button
                type="button"
                disabled={disabled || saving}
                onClick={handleSave}
                className="inline-flex cursor-pointer items-center gap-1.5 rounded-[4px] border border-[#50EBFF] bg-[#50EBFF] px-4 py-1.5 text-[12px] font-semibold text-[#0D0D0D] transition-colors duration-150 hover:bg-[#7CF1FF] active:bg-[#35DAF0] disabled:cursor-not-allowed disabled:opacity-50"
              >
                <Save size={13} strokeWidth={2} />
                {saving ? t.savingBtn : t.saveBtn}
              </button>
            </>
          )}
        </div>
      </div>

      {status.boost_active && (
        <div className="flex items-center gap-2.5 rounded-[4px] border border-[#1F5B69] bg-[#10262D] px-3.5 py-2.5 text-[12px] text-[#CFF8FF]">
          <Info size={15} strokeWidth={1.75} className="shrink-0 text-[#50EBFF]" />
          <span>{t.activeNotice}</span>
        </div>
      )}

      {saveError && (
        <div
          role="alert"
          className="rounded-[4px] border border-[#69242D] bg-[#2A1216] px-3.5 py-2.5 text-[12px] text-[#FFA1AB]"
        >
          {saveError}
        </div>
      )}

      {/* Section 1: 4 Numbered Architectural Safe Preset Modules */}
      <section className="space-y-2.5">
        <h2 className="text-[14px] font-medium text-[#F5F5F5]">
          {t.sectionPreset}
        </h2>

        <div className="divide-y divide-[#1C2633] rounded-[4px] border border-[#1C2633] bg-[#12161C]">
          {/* Module 01: EcoQoS Background Containment */}
          <div className="flex items-start gap-4 px-5 py-4">
            <TweakMatrixTile index={1} enabled={draft.tweaks.background_eco_qos} />
            <div className="min-w-0 flex-1 space-y-1.5">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[14px] font-medium text-[#F5F5F5]">
                  {t.ecoQosTitle}
                </span>
                <StatusBadge tone="white">{t.ecoQosTag}</StatusBadge>
              </div>
              <p className="max-w-[70ch] text-[12px] text-[#A7B0BC] leading-relaxed">
                {t.ecoQosDesc}
              </p>
              <p className="text-[11px] text-[#8C95A2]">
                <span className="font-medium text-[#B4BCC6]">
                  {t.revertPrefix}
                </span>{" "}
                {t.ecoQosRevert}
              </p>
            </div>
            <SwitchControl
              checked={draft.tweaks.background_eco_qos}
              onChange={(v) => updateTweak("background_eco_qos", v)}
              disabled={disabled}
              ariaLabel={t.ecoQosTitle}
            />
          </div>

          {/* Module 02: Hardware-Aware Power Boost */}
          <div className="px-5 py-4 space-y-3">
            <div className="flex items-start gap-4">
              <TweakMatrixTile index={2} enabled={draft.tweaks.power_boost} />
              <div className="min-w-0 flex-1 space-y-1.5">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-[14px] font-medium text-[#F5F5F5]">
                    {t.powerTitle}
                  </span>
                  <StatusBadge tone="white">{t.powerTag}</StatusBadge>
                  {isX3d && (
                    <StatusBadge tone="amber">{t.x3dBadge}</StatusBadge>
                  )}
                </div>
                <p className="max-w-[70ch] text-[12px] text-[#A7B0BC] leading-relaxed">
                  {t.powerDesc}
                </p>
                <p className="text-[11px] text-[#8C95A2]">
                  <span className="font-medium text-[#B4BCC6]">
                    {t.revertPrefix}
                  </span>{" "}
                  {t.powerRevert}
                </p>
              </div>
              <SwitchControl
                checked={draft.tweaks.power_boost}
                onChange={(v) => updateTweak("power_boost", v)}
                disabled={disabled}
                ariaLabel={t.powerTitle}
              />
            </div>

            {draft.tweaks.power_boost && (
              <label className="ml-0 flex cursor-pointer items-start gap-2.5 rounded-[3px] border border-[#1C2633] bg-[#0F1319] px-3.5 py-2.5 text-[12px] sm:ml-[72px]">
                <input
                  type="checkbox"
                  checked={draft.tweaks.power_boost_ac_only}
                  disabled={disabled}
                  onChange={(e) =>
                    updateTweak("power_boost_ac_only", e.target.checked)
                  }
                  className="mt-0.5 h-3.5 w-3.5 accent-[#50EBFF]"
                />
                <span>
                  <span className="block font-medium text-[#E5EAF0]">
                    {t.powerAcOnlyLabel}
                  </span>
                  <span className="block text-[11px] text-[#8C95A2]">
                    {t.powerAcOnlyDesc}
                  </span>
                </span>
              </label>
            )}
          </div>

          {/* Module 03: Safe Service Pause */}
          <div className="px-5 py-4 space-y-3">
            <div className="flex items-start gap-4">
              <TweakMatrixTile index={3} enabled={draft.tweaks.safe_service_pause} />
              <div className="min-w-0 flex-1 space-y-1.5">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-[14px] font-medium text-[#F5F5F5]">
                    {t.servicesTitle}
                  </span>
                  <StatusBadge tone="white">{t.servicesTag}</StatusBadge>
                  <StatusBadge
                    tone={isAdmin ? "cyan" : "amber"}
                    icon={<Lock size={11} />}
                  >
                    {t.adminBadge}
                  </StatusBadge>
                </div>
                <p className="max-w-[70ch] text-[12px] text-[#A7B0BC] leading-relaxed">
                  {t.servicesDesc}
                </p>
                <p className="text-[11px] text-[#8C95A2]">
                  <span className="font-medium text-[#B4BCC6]">
                    {t.revertPrefix}
                  </span>{" "}
                  {t.servicesRevert}
                </p>
              </div>
              <SwitchControl
                checked={draft.tweaks.safe_service_pause}
                onChange={(v) => updateTweak("safe_service_pause", v)}
                disabled={disabled}
                ariaLabel={t.servicesTitle}
              />
            </div>

            {draft.tweaks.safe_service_pause && (
              <div className="ml-0 rounded-[3px] border border-[#1C2633] bg-[#0F1319] px-3.5 py-3 space-y-2.5 text-[12px] sm:ml-[72px]">
                <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
                  <span className="font-medium text-[#D5DCE4]">
                    {t.servicesDefaultLabel}
                  </span>
                  <span className="text-[#50EBFF]">
                    {t.servicesStartTypeNote}
                  </span>
                </div>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <label className="flex cursor-pointer items-start gap-2.5 rounded-[3px] border border-[#1C2633] bg-[#12161C] px-3 py-2">
                    <input
                      type="checkbox"
                      checked={draft.tweaks.pause_spooler_when_idle}
                      disabled={disabled}
                      onChange={(e) =>
                        updateTweak(
                          "pause_spooler_when_idle",
                          e.target.checked
                        )
                      }
                      className="mt-0.5 h-3.5 w-3.5 accent-[#50EBFF]"
                    />
                    <span>
                      <span className="block font-mono text-[11px] font-medium text-[#F5F5F5]">
                        {t.servicesSpoolerLabel}
                      </span>
                      <span className="block text-[11px] text-[#8C95A2]">
                        {t.servicesSpoolerDesc}
                      </span>
                    </span>
                  </label>

                  <label className="flex cursor-pointer items-start gap-2.5 rounded-[3px] border border-[#1C2633] bg-[#12161C] px-3 py-2">
                    <input
                      type="checkbox"
                      checked={draft.tweaks.pause_diagtrack}
                      disabled={disabled}
                      onChange={(e) =>
                        updateTweak("pause_diagtrack", e.target.checked)
                      }
                      className="mt-0.5 h-3.5 w-3.5 accent-[#50EBFF]"
                    />
                    <span>
                      <span className="block font-mono text-[11px] font-medium text-[#F5F5F5]">
                        {t.servicesDiagTrackLabel}
                      </span>
                      <span className="block text-[11px] text-[#8C95A2]">
                        {t.servicesDiagTrackDesc}
                      </span>
                    </span>
                  </label>
                </div>
              </div>
            )}
          </div>

          {/* Module 04: Wi-Fi Latency Mode */}
          <div className="flex items-start gap-4 px-5 py-4">
            <TweakMatrixTile index={4} enabled={draft.tweaks.wifi_latency} />
            <div className="min-w-0 flex-1 space-y-1.5">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[14px] font-medium text-[#F5F5F5]">
                  {t.wifiTitle}
                </span>
                <StatusBadge tone="amber">{t.wifiTag}</StatusBadge>
              </div>
              <p className="max-w-[70ch] text-[12px] text-[#A7B0BC] leading-relaxed">
                {t.wifiDesc}
              </p>
              <p className="text-[11px] text-[#8C95A2]">
                <span className="font-medium text-[#B4BCC6]">
                  {t.revertPrefix}
                </span>{" "}
                {t.wifiRevert}
              </p>
            </div>
            <SwitchControl
              checked={draft.tweaks.wifi_latency}
              onChange={(v) => updateTweak("wifi_latency", v)}
              disabled={disabled}
              ariaLabel={t.wifiTitle}
            />
          </div>

          {/* Hotkey & Sound Cue Controls */}
          <div className="grid grid-cols-1 divide-y divide-[#1C2633] bg-[#0F1319] sm:grid-cols-2 sm:divide-x sm:divide-y-0">
            <div className="flex items-center justify-between gap-4 px-5 py-3.5">
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-[#F5F5F5]">
                  {t.hotkeyTitle}
                </div>
                <div className="text-[11px] text-[#8C95A2]">
                  {t.hotkeyDesc}
                </div>
              </div>
              <select
                aria-label={t.hotkeyTitle}
                value={draft.hotkey}
                disabled={disabled}
                onChange={(e) => {
                  setDraft({ ...draft, hotkey: e.target.value });
                  setSavedFeedback(false);
                }}
                className="rounded-[3px] border border-[#2B394B] bg-[#12161C] px-2.5 py-1.5 font-mono text-[12px] text-[#50EBFF]"
              >
                {HOTKEY_PRESETS.map((hk) => (
                  <option key={hk} value={hk}>
                    {hk}
                  </option>
                ))}
                {!HOTKEY_PRESETS.includes(draft.hotkey) && (
                  <option value={draft.hotkey}>{draft.hotkey}</option>
                )}
              </select>
            </div>

            <div className="flex items-center justify-between gap-4 px-5 py-3.5">
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-[#F5F5F5]">
                  {t.soundCueTitle}
                </div>
                <div className="text-[11px] text-[#8C95A2]">
                  {t.soundCueDesc}
                </div>
              </div>
              <SwitchControl
                checked={draft.sound_cue}
                onChange={(v) => {
                  setDraft({ ...draft, sound_cue: v });
                  setSavedFeedback(false);
                }}
                disabled={disabled}
                ariaLabel={t.soundCueTitle}
              />
            </div>
          </div>
        </div>
      </section>

      {/* Section 2: Process Whitelist & Custom Background Targets */}
      <section className="space-y-2.5">
        <h2 className="text-[14px] font-medium text-[#F5F5F5]">
          {t.sectionProcesses}
        </h2>

        <div className="grid grid-cols-1 gap-px overflow-hidden rounded-[4px] border border-[#1C2633] bg-[#1C2633] lg:grid-cols-2">
          {/* Left: Protected Whitelist + Built-in WASAPI Protection */}
          <div className="flex flex-col bg-[#12161C] p-5 space-y-4">
            <div>
              <h3 className="text-[14px] font-medium text-[#F5F5F5]">
                {t.whitelistTitle}
              </h3>
              <p className="mt-0.5 text-[12px] text-[#8C95A2]">
                {t.whitelistDesc}
              </p>
            </div>

            {/* Built-in WASAPI Active Audio Protection Notice */}
            <div className="flex items-start gap-2.5 rounded-[3px] border border-[#1F5B69] bg-[#10262D] px-3.5 py-2.5">
              <Volume2
                size={15}
                strokeWidth={1.75}
                className="mt-0.5 shrink-0 text-[#50EBFF]"
              />
              <div className="min-w-0 text-[12px]">
                <div className="font-medium text-[#F5F5F5]">
                  {t.wasapiTitle}
                </div>
                <p className="mt-0.5 text-[11px] text-[#B8F3FF] leading-relaxed">
                  {t.wasapiDesc(
                    status.last_session_guards.active_audio_pids.length
                  )}
                </p>
              </div>
            </div>

            {/* Add Whitelist Form */}
            <form onSubmit={handleAddWhitelist} className="space-y-1.5">
              <div className="flex gap-2">
                <input
                  type="text"
                  value={whitelistInput}
                  disabled={disabled}
                  onChange={(e) => {
                    setWhitelistInput(e.target.value);
                    setWhitelistError(null);
                  }}
                  placeholder={t.whitelistPlaceholder}
                  className="min-w-0 flex-1 rounded-[3px] border border-[#263344] bg-[#0D0D0D] px-3 py-1.5 font-mono text-[12px] text-[#F5F5F5] placeholder:text-[#7A7A7A] focus:border-[#50EBFF]"
                />
                <button
                  type="submit"
                  disabled={disabled || !whitelistInput.trim()}
                  className="inline-flex cursor-pointer items-center gap-1 rounded-[3px] border border-[#F5F5F5] bg-[#F5F5F5] px-3 py-1.5 text-[12px] font-medium text-[#0D0D0D] transition-colors duration-150 hover:bg-[#DFE5EC] disabled:cursor-not-allowed disabled:opacity-40"
                >
                  <Plus size={14} strokeWidth={2} />
                  {t.addBtn}
                </button>
              </div>
              {whitelistError && (
                <p className="text-[11px] text-[#FFA1AB]">{whitelistError}</p>
              )}
            </form>

            {/* User Whitelist Items */}
            <div className="flex flex-wrap gap-1.5">
              {draft.process_whitelist.length === 0 ? (
                <p className="text-[12px] text-[#8C95A2]">{t.emptyWhitelist}</p>
              ) : (
                draft.process_whitelist.map((exe) => (
                  <span
                    key={exe}
                    className="inline-flex items-center gap-1.5 rounded-[3px] border border-[#243244] bg-[#161E29] px-2.5 py-1 font-mono text-[11px] text-[#F5F5F5]"
                  >
                    <ShieldCheck
                      size={12}
                      strokeWidth={1.75}
                      className="text-[#50EBFF]"
                    />
                    <span>{exe}</span>
                    <button
                      type="button"
                      disabled={disabled}
                      onClick={() => handleRemoveWhitelist(exe)}
                      aria-label={`${t.removeLabel} ${exe}`}
                      className="cursor-pointer rounded p-0.5 text-[#8C95A2] hover:bg-[#263344] hover:text-[#FFA1AB]"
                    >
                      <X size={12} strokeWidth={2} />
                    </button>
                  </span>
                ))
              )}
            </div>
          </div>

          {/* Right: Background Targets (Built-in + User Custom) */}
          <div className="flex flex-col bg-[#12161C] p-5 space-y-4">
            <div>
              <h3 className="text-[14px] font-medium text-[#F5F5F5]">
                {t.targetsTitle}
              </h3>
              <p className="mt-0.5 text-[12px] text-[#8C95A2]">
                {t.targetsDesc}
              </p>
            </div>

            {/* Add Custom Background Target Form */}
            <form onSubmit={handleAddTarget} className="space-y-1.5">
              <div className="flex gap-2">
                <input
                  type="text"
                  value={targetInput}
                  disabled={disabled}
                  onChange={(e) => {
                    setTargetInput(e.target.value);
                    setTargetError(null);
                  }}
                  placeholder={t.targetsPlaceholder}
                  className="min-w-0 flex-1 rounded-[3px] border border-[#263344] bg-[#0D0D0D] px-3 py-1.5 font-mono text-[12px] text-[#F5F5F5] placeholder:text-[#7A7A7A] focus:border-[#50EBFF]"
                />
                <button
                  type="submit"
                  disabled={disabled || !targetInput.trim()}
                  className="inline-flex cursor-pointer items-center gap-1 rounded-[3px] border border-[#F5F5F5] bg-[#F5F5F5] px-3 py-1.5 text-[12px] font-medium text-[#0D0D0D] transition-colors duration-150 hover:bg-[#DFE5EC] disabled:cursor-not-allowed disabled:opacity-40"
                >
                  <Plus size={14} strokeWidth={2} />
                  {t.addBtn}
                </button>
              </div>
              {targetError && (
                <p className="text-[11px] text-[#FFA1AB]">{targetError}</p>
              )}
            </form>

            {/* Custom Extra Targets */}
            <div className="space-y-1.5">
              <div className="text-[11px] font-medium text-[#B4BCC6]">
                {t.targetsCustomHeading}
              </div>
              {draft.extra_background_targets.length === 0 ? (
                <p className="text-[12px] text-[#8C95A2]">
                  {t.emptyCustomTargets}
                </p>
              ) : (
                <div className="flex flex-wrap gap-1.5">
                  {draft.extra_background_targets.map((exe) => (
                    <span
                      key={exe}
                      className="inline-flex items-center gap-1.5 rounded-[3px] border border-[#314155] bg-[#18212E] px-2.5 py-1 font-mono text-[11px] text-[#F5F5F5]"
                    >
                      <span>{exe}</span>
                      <button
                        type="button"
                        disabled={disabled}
                        onClick={() => handleRemoveTarget(exe)}
                        aria-label={`${t.removeLabel} ${exe}`}
                        className="cursor-pointer rounded p-0.5 text-[#8C95A2] hover:bg-[#263344] hover:text-[#FFA1AB]"
                      >
                        <X size={12} strokeWidth={2} />
                      </button>
                    </span>
                  ))}
                </div>
              )}
            </div>

            {/* Built-in Targets */}
            <div className="space-y-1.5 border-t border-[#1C2633] pt-3">
              <div className="text-[11px] font-medium text-[#8C95A2]">
                {t.targetsDefaultHeading}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {status.default_background_targets.map((exe) => (
                  <span
                    key={exe}
                    className="rounded-[2px] border border-[#1C2633] bg-[#0F1319] px-2 py-0.5 font-mono text-[10px] text-[#8C95A2]"
                  >
                    {exe}
                  </span>
                ))}
              </div>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
