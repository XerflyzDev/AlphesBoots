import type { ReactNode } from "react";
import {
  Activity,
  Gauge,
  PowerOff,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-react";
import type { Copy } from "../i18n/strings";
import type { AppTab, ConnectionMode, Lang } from "../types/ipc";
import { BrandMark } from "./BrandMark";

interface AppShellProps {
  activeTab: AppTab;
  onSelectTab: (tab: AppTab) => void;
  lang: Lang;
  onChangeLang: (lang: Lang) => void;
  copy: Copy;
  boostActive: boolean;
  hotkey: string;
  connectionMode: ConnectionMode;
  trayPid: number | null;
  retryingConnection: boolean;
  onRetryConnection: () => void;
  children: ReactNode;
}

export function AppShell({
  activeTab,
  onSelectTab,
  lang,
  onChangeLang,
  copy,
  boostActive,
  hotkey,
  connectionMode,
  trayPid,
  retryingConnection,
  onRetryConnection,
  children,
}: AppShellProps) {
  const navItems: { id: AppTab; label: string; icon: ReactNode }[] = [
    {
      id: "dashboard",
      label: copy.nav.dashboard,
      icon: <Gauge size={14} strokeWidth={1.75} />,
    },
    {
      id: "tweaks",
      label: copy.nav.tweaks,
      icon: <SlidersHorizontal size={14} strokeWidth={1.75} />,
    },
    {
      id: "advisor",
      label: copy.nav.advisor,
      icon: <ShieldCheck size={14} strokeWidth={1.75} />,
    },
  ];

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[#0D0D0D] text-[#F5F5F5]">
      {/* Editorial Horizontal Top Navigation Bar (Native Dark Windows Titlebar above) */}
      <header className="flex h-[54px] shrink-0 items-center justify-between gap-4 border-b border-[#1C2633] bg-[#0D0D0D] px-5">
        {/* Left: Brand Identity + Horizontal Navigation */}
        <div className="flex h-full items-center gap-6 min-w-0">
          <div className="flex items-center gap-2.5 shrink-0">
            <BrandMark active={boostActive} size={26} />
            <div className="flex items-baseline gap-2">
              <span className="text-[15px] font-medium tracking-[-0.02em] text-[#F5F5F5]">
                AlphesBoots
              </span>
              <span className="hidden sm:inline font-mono text-[10.5px] text-[#7A7A7A] tabular-nums">
                v0.1
              </span>
            </div>
          </div>

          <div className="h-5 w-px bg-[#1C2633] shrink-0" aria-hidden="true" />

          <nav
            aria-label="Primary Navigation"
            className="flex h-full items-stretch gap-1"
          >
            {navItems.map((item) => {
              const isSelected = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelectTab(item.id)}
                  aria-current={isSelected ? "page" : undefined}
                  className={`relative flex cursor-pointer items-center gap-2 px-3.5 text-[13px] font-medium transition-colors duration-150 ${
                    isSelected
                      ? "bg-[#141B24] text-[#F5F5F5]"
                      : "text-[#8C95A2] hover:bg-[#11161E] hover:text-[#E5E9F0]"
                  }`}
                >
                  <span
                    className={isSelected ? "text-[#50EBFF]" : "text-[#7A7A7A]"}
                  >
                    {item.icon}
                  </span>
                  <span className="whitespace-nowrap">{item.label}</span>
                  {item.id === "dashboard" && boostActive && (
                    <span
                      title={copy.dashboard.stateActive}
                      className="h-1.5 w-1.5 shrink-0 rounded-full bg-[#50EBFF] live-dot"
                    />
                  )}
                  {isSelected && (
                    <span
                      aria-hidden="true"
                      className="absolute inset-x-0 bottom-0 h-[2px] bg-[#50EBFF]"
                    />
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Right: Compact Pipe Status Pill + TH / EN Switcher */}
        <div className="flex items-center gap-2.5 shrink-0">
          <div
            title={
              connectionMode === "live"
                ? copy.engine.connected
                : connectionMode === "browser_preview"
                  ? copy.engine.preview
                  : copy.engine.disconnected
            }
            className="flex items-center gap-2 rounded-[3px] border border-[#1C2633] bg-[#12161C] px-2.5 py-1 text-[11px]"
          >
            <span
              className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                connectionMode === "live"
                  ? "bg-[#50EBFF]"
                  : connectionMode === "browser_preview"
                    ? "bg-[#F5F5F5]"
                    : "bg-[#F5B749]"
              }`}
            />
            <span className="font-mono text-[10.5px] text-[#B4BCC6] tabular-nums whitespace-nowrap">
              {connectionMode === "live"
                ? `PIPE · ${trayPid ?? "OK"}`
                : connectionMode === "browser_preview"
                  ? "PREVIEW"
                  : "OFFLINE"}
            </span>
            {connectionMode === "disconnected" && (
              <button
                type="button"
                disabled={retryingConnection}
                onClick={onRetryConnection}
                title={copy.engine.retry}
                className="cursor-pointer rounded p-0.5 text-[#F5B749] hover:bg-[#261C0E] disabled:opacity-50"
              >
                <RefreshCw
                  size={11}
                  strokeWidth={1.85}
                  className={retryingConnection ? "animate-spin" : ""}
                />
              </button>
            )}
          </div>

          <div
            role="group"
            aria-label="Language"
            className="inline-flex rounded-[3px] border border-[#1C2633] bg-[#12161C] p-0.5 text-[11px] font-medium"
          >
            <button
              type="button"
              onClick={() => onChangeLang("th")}
              className={`cursor-pointer rounded-[2px] px-2.5 py-0.5 transition-colors duration-150 ${
                lang === "th"
                  ? "bg-[#1C2633] text-[#F5F5F5]"
                  : "text-[#8C95A2] hover:text-[#F5F5F5]"
              }`}
            >
              ไทย
            </button>
            <button
              type="button"
              onClick={() => onChangeLang("en")}
              className={`cursor-pointer rounded-[2px] px-2.5 py-0.5 transition-colors duration-150 ${
                lang === "en"
                  ? "bg-[#1C2633] text-[#F5F5F5]"
                  : "text-[#8C95A2] hover:text-[#F5F5F5]"
              }`}
            >
              EN
            </button>
          </div>
        </div>
      </header>

      {/* Full-Width Uncluttered Workspace Canvas */}
      <main className="flex-1 overflow-y-auto bg-[#0D0D0D] px-6 py-6">
        <div className="mx-auto w-full max-w-[1000px] space-y-5">
          {children}
        </div>
      </main>

      {/* Persistent Ephemeral UI Zero-Footprint Footer */}
      <footer className="flex shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-1 border-t border-[#1C2633] bg-[#0D0D0D] px-6 py-2.5 text-[11px] text-[#8C95A2]">
        <div className="flex items-center gap-2 min-w-0">
          <PowerOff
            size={13}
            strokeWidth={1.75}
            className="shrink-0 text-[#50EBFF]"
          />
          <span className="truncate font-medium text-[#D5DCE4]">
            {copy.footer.ephemeralNotice}
          </span>
        </div>
        <div className="flex items-center gap-3.5 shrink-0">
          <span className="hidden sm:inline-flex items-center gap-1.5 text-[#8C95A2]">
            <Activity size={12} strokeWidth={1.75} className="text-[#7A7A7A]" />
            {copy.footer.trayStatus}
          </span>
          <span className="inline-flex items-center gap-1.5 text-[#8C95A2] whitespace-nowrap">
            <span>{copy.footer.hotkeyLabel}</span>
            <kbd className="rounded-[2px] border border-[#2A384A] bg-[#151D27] px-1.5 py-0.5 font-mono text-[10px] font-medium text-[#50EBFF]">
              {hotkey}
            </kbd>
          </span>
        </div>
      </footer>
    </div>
  );
}
