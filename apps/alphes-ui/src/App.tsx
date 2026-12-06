import { useCallback, useEffect, useState } from "react";
import { Info } from "lucide-react";
import { STRINGS } from "./i18n/strings";
import type {
  AdvisorReport,
  AppTab,
  BoostStatus,
  ConnectionMode,
  Lang,
  UserConfig,
} from "./types/ipc";
import {
  ensureTrayAndStatus,
  getStatus,
  isTauriRuntime,
  panicRestore,
  runAdvisor,
  toggleBoost,
  updateConfig,
} from "./lib/api";
import { AppShell } from "./components/AppShell";
import { DisconnectedBanner } from "./components/DisconnectedBanner";
import { DashboardView } from "./views/DashboardView";
import { TweaksView } from "./views/TweaksView";
import { AdvisorView } from "./views/AdvisorView";

function getInitialTab(): AppTab {
  if (typeof window === "undefined" || isTauriRuntime()) return "dashboard";
  try {
    const tab = new URLSearchParams(window.location.search).get("tab");
    if (tab === "tweaks" || tab === "advisor") return tab;
  } catch {
    // ignore URL parse issues
  }
  return "dashboard";
}

export function App() {
  const [activeTab, setActiveTab] = useState<AppTab>(getInitialTab);
  const [lang, setLang] = useState<Lang>(() => {
    try {
      const saved = window.localStorage.getItem("alphes_lang");
      return saved === "en" ? "en" : "th";
    } catch {
      return "th";
    }
  });

  const [connectionMode, setConnectionMode] = useState<ConnectionMode>(() =>
    isTauriRuntime() ? "live" : "browser_preview"
  );
  const [connectionError, setConnectionError] = useState<string | null>(null);
  const [status, setStatus] = useState<BoostStatus | null>(null);
  const [initialLoading, setInitialLoading] = useState(true);
  const [retrying, setRetrying] = useState(false);

  const [busyAction, setBusyAction] = useState<"toggle" | "restore" | null>(
    null
  );
  const [actionError, setActionError] = useState<string | null>(null);

  const [savingConfig, setSavingConfig] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const [advisorReport, setAdvisorReport] = useState<AdvisorReport | null>(
    null
  );
  const [advisorLoading, setAdvisorLoading] = useState(false);
  const [advisorError, setAdvisorError] = useState<string | null>(null);

  const copy = STRINGS[lang];

  const handleChangeLang = (next: Lang) => {
    setLang(next);
    document.documentElement.lang = next;
    try {
      window.localStorage.setItem("alphes_lang", next);
    } catch {
      // ignore storage errors
    }
  };

  const connectAndSync = useCallback(async (allowAutoSpawn: boolean) => {
    if (!isTauriRuntime()) {
      const mock = await getStatus();
      setStatus(mock);
      setConnectionMode("browser_preview");
      setConnectionError(null);
      setInitialLoading(false);
      return;
    }

    try {
      const next = allowAutoSpawn
        ? await ensureTrayAndStatus()
        : await getStatus();
      setStatus(next);
      setConnectionMode("live");
      setConnectionError(null);
    } catch (err) {
      setConnectionMode("disconnected");
      setConnectionError(err instanceof Error ? err.message : String(err));
    } finally {
      setInitialLoading(false);
    }
  }, []);

  // Initial connect (attempts auto-spawning sibling alphes-tray.exe if pipe absent)
  useEffect(() => {
    void connectAndSync(true);
  }, [connectAndSync]);

  // Lightweight live poll while UI window is open (exits completely on window close)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const timer = window.setInterval(() => {
      if (connectionMode === "live" && busyAction === null) {
        void connectAndSync(false);
      }
    }, 3500);
    return () => window.clearInterval(timer);
  }, [connectionMode, busyAction, connectAndSync]);

  const loadAdvisor = useCallback(async () => {
    setAdvisorLoading(true);
    setAdvisorError(null);
    try {
      const report = await runAdvisor();
      setAdvisorReport(report);
    } catch (err) {
      setAdvisorError(err instanceof Error ? err.message : String(err));
    } finally {
      setAdvisorLoading(false);
    }
  }, []);

  // Fetch Setup Advisor report automatically when opening Tab 3 for the first time
  useEffect(() => {
    if (
      activeTab === "advisor" &&
      advisorReport === null &&
      !advisorLoading &&
      connectionMode !== "disconnected"
    ) {
      void loadAdvisor();
    }
  }, [activeTab, advisorReport, advisorLoading, connectionMode, loadAdvisor]);

  const handleRetryConnection = async () => {
    setRetrying(true);
    await connectAndSync(true);
    setRetrying(false);
  };

  const handleToggleBoost = async () => {
    setBusyAction("toggle");
    setActionError(null);
    try {
      const next = await toggleBoost();
      setStatus(next);
      setConnectionMode(isTauriRuntime() ? "live" : "browser_preview");
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setActionError(msg);
      if (isTauriRuntime() && msg.toLowerCase().includes("pipe")) {
        setConnectionMode("disconnected");
        setConnectionError(msg);
      }
    } finally {
      setBusyAction(null);
    }
  };

  const handlePanicRestore = async () => {
    setBusyAction("restore");
    setActionError(null);
    try {
      const next = await panicRestore();
      setStatus(next);
      setConnectionMode(isTauriRuntime() ? "live" : "browser_preview");
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveConfig = async (nextConfig: UserConfig): Promise<boolean> => {
    setSavingConfig(true);
    setSaveError(null);
    try {
      const next = await updateConfig(nextConfig);
      setStatus(next);
      return true;
    } catch (err) {
      setSaveError(err instanceof Error ? err.message : String(err));
      return false;
    } finally {
      setSavingConfig(false);
    }
  };

  const controlsDisabled = connectionMode === "disconnected";

  return (
    <AppShell
      activeTab={activeTab}
      onSelectTab={setActiveTab}
      lang={lang}
      onChangeLang={handleChangeLang}
      copy={copy}
      boostActive={status?.boost_active ?? false}
      hotkey={status?.config.hotkey ?? "Ctrl+Alt+B"}
      connectionMode={connectionMode}
      trayPid={status?.tray_pid ?? null}
      retryingConnection={retrying}
      onRetryConnection={handleRetryConnection}
    >
      {connectionMode === "disconnected" && (
        <DisconnectedBanner
          copy={copy.engine}
          errorDetail={connectionError}
          retrying={retrying}
          onRetry={handleRetryConnection}
        />
      )}

      {connectionMode === "browser_preview" && (
        <div className="flex items-center gap-2 rounded-[4px] border border-[#1C2633] bg-[#12161C] px-3.5 py-2 text-[12px] text-[#B4BCC6]">
          <Info size={14} strokeWidth={1.75} className="shrink-0 text-[#50EBFF]" />
          <span>{copy.engine.previewBanner}</span>
        </div>
      )}

      {activeTab === "dashboard" && (
        <DashboardView
          status={status}
          loading={initialLoading}
          busyAction={busyAction}
          actionError={actionError}
          disabled={controlsDisabled}
          lang={lang}
          copy={copy}
          onToggleBoost={handleToggleBoost}
          onPanicRestore={handlePanicRestore}
        />
      )}

      {activeTab === "tweaks" && (
        <TweaksView
          status={status}
          disabled={controlsDisabled}
          saving={savingConfig}
          saveError={saveError}
          copy={copy}
          onSaveConfig={handleSaveConfig}
        />
      )}

      {activeTab === "advisor" && (
        <AdvisorView
          report={advisorReport}
          loading={advisorLoading}
          error={advisorError}
          disabled={controlsDisabled}
          lang={lang}
          copy={copy}
          onRefresh={loadAdvisor}
        />
      )}
    </AppShell>
  );
}
export default App;
