import { useEffect, useState } from "react";
import {
  Activity,
  ChartNoAxesCombined,
  ChevronDown,
  CircleHelp,
  Command,
  Gem,
  LayoutDashboard,
  LockKeyhole,
  GlobeLock,
  Search,
  Settings2,
  ShieldCheck,
  Sparkles,
  Star,
  WifiOff,
  Bot,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Component, type ErrorInfo, type ReactNode } from "react";
import CollectionPage from "../features/collection/CollectionPage";
import CollectionSettings from "../features/collection/CollectionSettings";
import AnalyticsPage from "../features/analytics/AnalyticsPage";
import OverviewPage from "../features/dashboard/OverviewPage";
import MarketExplorerPage from "../features/market-explorer/MarketExplorerPage";
import RetentionSettings from "../features/analytics/RetentionSettings";
import ValuationPage from "../features/valuation/ValuationPage";
import SecurityPage from "../features/security/SecurityPage";
import WatchlistsPage from "../features/watchlists/WatchlistsPage";
import { AssistantExperience } from "../features/assistant/AssistantExperience";
import AssistantSettings from "../features/assistant/AssistantSettings";
import AppearanceSettings from "../features/appearance/AppearanceSettings";
import { useTheme } from "../lib/theme/useTheme";

type AppInfo = {
  version: string;
  releaseDesignation: string;
  sourceCommit: string;
  buildDateUtc: string;
  targetArchitecture: string;
  databasePath: string;
  deploymentMode: string;
  logLevel: string;
};

type Setting = { key: string; value: string };

class AppErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) { return { error }; }
  componentDidCatch(error: Error, info: ErrorInfo) { console.error("THOTH render error", error, info.componentStack); }
  render() {
    if (this.state.error) return <main style={{ minHeight: "100vh", padding: 32, background: "var(--background)", color: "var(--text-primary)", fontFamily: "system-ui" }}><h1>THOTH could not render this page</h1><p>The application caught a frontend error. Copy this message when reporting it:</p><pre style={{ whiteSpace: "pre-wrap", color: "var(--danger)" }}>{this.state.error.message}{"\n"}{this.state.error.stack}</pre></main>;
    return this.props.children;
  }
}

const navigation = [
  { label: "Overview", icon: LayoutDashboard },
  { label: "Market explorer", icon: Search },
  { label: "Analytics", icon: ChartNoAxesCombined },
  { label: "Valuation", icon: Gem },
  { label: "Watchlists", icon: Star },
  { label: "Assistant", icon: Bot },
  { label: "Collection", icon: Activity },
  { label: "MCP Management", icon: LockKeyhole },
  { label: "Permissions and Network Access", icon: GlobeLock },
];

function App() {
  return <AppErrorBoundary><AppShell /></AppErrorBoundary>;
}

function AppShell() {
  const [activePage, setActivePage] = useState("Overview");
  const [assistantPanelOpen, setAssistantPanelOpen] = useState(false);
  const [marketExplorerOpened, setMarketExplorerOpened] = useState(false);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Setting[]>([]);
  const [settingsReady, setSettingsReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [leagues, setLeagues] = useState<{ id: string; name: string; active: boolean }[]>([]);
  const [selectedLeague, setSelectedLeague] = useState("");
  const [marketFocus, setMarketFocus] = useState<{ itemId: string; categoryId: string } | null>(null);
  const [pendingWatchlistItem, setPendingWatchlistItem] = useState<{itemId:string;categoryId:string;itemName:string}|null>(null);
  const [unacknowledgedWatchlistAlerts, setUnacknowledgedWatchlistAlerts] = useState(0);

  useTheme(settings, settingsReady);

  useEffect(() => { if (activePage === "Market explorer") setMarketExplorerOpened(true); }, [activePage]);
  useEffect(() => { let mounted=true;void invoke<{acknowledgedAt:string|null}[]>("get_watchlist_alert_events",{watchlistId:null,unacknowledgedOnly:true,limit:500}).then(rows=>{if(mounted)setUnacknowledgedWatchlistAlerts(rows.length);}).catch(()=>{});return()=>{mounted=false;}; }, []);

  useEffect(() => {
    let mounted = true;
    Promise.all([invoke<AppInfo>("get_app_info"), invoke<Setting[]>("get_settings"), invoke<{ id: string; name: string; active: boolean }[]>("get_leagues")])
      .then(([info, initialSettings, initialLeagues]) => {
        if (mounted) { setAppInfo(info); setSettings(initialSettings); setLeagues(initialLeagues); setSelectedLeague((current) => current || initialLeagues.find((league) => league.active)?.id || initialLeagues[0]?.id || ""); setSettingsReady(true); }
      })
      .catch((reason: unknown) => { if (mounted) { setError(reason instanceof Error ? reason.message : String(reason)); setSettingsReady(true); } });
    return () => { mounted = false; };
  }, []);

  const saveSetting = async (key: string, value: string) => {
    try { await invoke("update_setting", { key, value }); const updatedSettings = await invoke<Setting[]>("get_settings"); setSettings(updatedSettings); setError(null); return true; }
    catch (reason) { const message = reason && typeof reason === "object" && "message" in reason ? String(reason.message) : reason instanceof Error ? reason.message : "Setting could not be saved."; setError(message); return false; }
  };

  return (
    <div className="app-shell min-h-screen bg-ink text-paper">
      <aside className="sidebar fixed inset-y-0 left-0 z-10 flex flex-col border-r border-line bg-panel" aria-label="Application sidebar">
        <div className="flex h-[76px] items-center gap-3 border-b border-line px-6">
          <div className="brand-mark grid h-9 w-9 place-items-center rounded-xl border border-moss/25 bg-moss/10 text-moss">
            <Sparkles size={18} strokeWidth={1.8} />
          </div>
          <div className="brand-copy">
            <div className="font-mono text-[13px] font-semibold tracking-[0.2em] text-paper">THOTH</div>
            <div className="mt-0.5 text-[10px] tracking-[0.1em] text-muted">MARKET INTELLIGENCE</div>
          </div>
        </div>

        <div className="px-4 pt-7">
          <div className="sidebar-group-label mb-3 px-3 text-[10px] font-medium uppercase tracking-[0.16em] text-muted">Workspace</div>
          <nav className="space-y-1" aria-label="Main navigation">
            {navigation.map(({ label, icon: Icon }) => {
              const selected = activePage === label;
              return (
                <button
                  key={label}
                  type="button"
                  onClick={() => setActivePage(label)}
                  aria-current={selected ? "page" : undefined}
                  aria-label={label}
                  title={label}
                  className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${selected ? "nav-selected text-paper" : "text-muted hover:bg-[var(--interactive-hover)] hover:text-paper"}`}
                >
                  <Icon size={16} strokeWidth={1.8} className={selected ? "text-moss" : ""} />
                  <span className="nav-label">{label}</span>
                  {label === "Watchlists" && unacknowledgedWatchlistAlerts > 0 && <span aria-label={`${unacknowledgedWatchlistAlerts} unacknowledged alerts`} className="ml-auto rounded-full bg-warning/20 px-1.5 py-0.5 text-[9px] text-warning">{unacknowledgedWatchlistAlerts}</span>}
                  {label === "Overview" && <span className="ml-auto h-1.5 w-1.5 rounded-full bg-moss" />}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="px-4 pt-8">
          <div className="sidebar-group-label mb-3 px-3 text-[10px] font-medium uppercase tracking-[0.16em] text-muted">System</div>
          <button type="button" onClick={() => setActivePage("Settings")} className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${activePage === "Settings" ? "nav-selected text-paper" : "text-muted hover:bg-[var(--interactive-hover)] hover:text-paper"}`}>
            <Settings2 size={16} strokeWidth={1.8} className={activePage === "Settings" ? "text-moss" : ""} />
            <span className="nav-label">Settings</span>
          </button>
          <button type="button" aria-label="AI Settings" onClick={() => setActivePage("AI Settings")} className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${activePage === "AI Settings" ? "nav-selected text-paper" : "text-muted hover:bg-[var(--interactive-hover)] hover:text-paper"}`}>
            <Bot size={16} strokeWidth={1.8} className={activePage === "AI Settings" ? "text-moss" : ""} />
            <span className="nav-label">AI Settings</span>
          </button>
          <button type="button" onClick={() => setActivePage("Help & about")} className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${activePage === "Help & about" ? "nav-selected text-paper" : "text-muted hover:bg-[var(--interactive-hover)] hover:text-paper"}`}>
            <CircleHelp size={16} strokeWidth={1.8} />
            <span className="nav-label">Help &amp; about</span>
          </button>
        </div>

        <div className="mt-auto p-4">
          <div className="sidebar-info rounded-xl border border-line bg-panel p-3.5">
            <div className="flex items-center gap-2 text-[11px] font-medium text-secondary">
              <ShieldCheck size={14} className="text-moss" />
              Local-first mode
            </div>
            <p className="mb-0 mt-2 text-[10px] leading-relaxed text-muted">Your market data stays on this device.</p>
            <div className="mt-3 flex items-center gap-1.5 text-[9px] font-medium uppercase tracking-[0.12em] text-muted">
              <span className="h-1.5 w-1.5 rounded-full bg-moss" />
              Offline ready
            </div>
          </div>
          <div className="mt-3 flex items-center justify-between px-1 text-[9px] text-muted">
            <span>THOTH {appInfo?.releaseDesignation ?? ""}</span>
            <span className="font-mono" title={appInfo?.sourceCommit ?? "Build identity unavailable"}>{appInfo?.sourceCommit?.slice(0, 8) ?? "BUILD —"}</span>
          </div>
        </div>
      </aside>

      <main className="main-content min-h-screen">
        <header className="topbar flex h-[76px] items-center justify-between border-b border-line px-9">
          <div className="flex items-center gap-2 text-[12px] text-muted">
            <span>THOTH</span><span className="text-disabled">/</span><span className="text-paper">{activePage}</span>
          </div>
          <div className="flex items-center gap-3">
            <div className="flex h-8 items-center gap-2 rounded-md border border-line bg-panel px-2.5 text-[10px] text-muted">
              <WifiOff size={12} />
              <span>Offline</span>
            </div>
            <label className="league-select flex h-8 items-center gap-2 rounded-md border border-line bg-panel px-2.5 text-[10px] text-paper hover:border-[var(--border-strong)]">
              <span className="h-1.5 w-1.5 rounded-full bg-warning" />
              <select aria-label="Active league" value={selectedLeague} onChange={(event) => setSelectedLeague(event.target.value)} className="max-w-[150px] cursor-pointer appearance-none bg-transparent text-inherit focus:outline-none" disabled={!leagues.length}>
                {!leagues.length && <option value="">No league available</option>}
                {leagues.map((league) => <option key={league.id} value={league.id}>{league.name}</option>)}
              </select>
              <ChevronDown size={12} className="text-muted" />
            </label>
            <button type="button" aria-label="Command menu" className="grid h-8 w-8 place-items-center rounded-md border border-line text-muted hover:bg-[var(--interactive-hover)]"><Command size={14} /></button>
          </div>
        </header>

        <div className="mx-auto max-w-[1440px] px-9 pb-12 pt-9 content-padding">
          {activePage === "Overview" ? (
            <OverviewPage selectedLeague={selectedLeague} onCollection={() => setActivePage("Collection")} onExplorer={() => setActivePage("Market explorer")} onOpenItem={(itemId, categoryId) => { setMarketFocus({ itemId, categoryId }); setActivePage("Market explorer"); }} />
          ) : activePage === "Settings" && settingsReady ? (
            <SettingsPage appInfo={appInfo} settings={settings} error={error} onSave={saveSetting} />
          ) : activePage === "AI Settings" ? (
            <AssistantSettings />
          ) : activePage === "Help & about" ? (
            <AboutPage appInfo={appInfo} />
          ) : activePage === "Assistant" ? (
            <div className="min-h-[60vh]" />
          ) : activePage === "Analytics" ? (
            <AnalyticsPage selectedLeague={selectedLeague} initialItemId={marketFocus?.itemId} initialCategoryId={marketFocus?.categoryId} />
          ) : activePage === "Valuation" ? (
            <ValuationPage selectedLeague={selectedLeague} preferredCurrency={settings.find((setting) => setting.key === "preferred_display_currency")?.value ?? ""} onSave={saveSetting} initialItemId={marketFocus?.itemId} initialCategoryId={marketFocus?.categoryId} />
          ) : activePage === "Watchlists" ? (
            <WatchlistsPage selectedLeague={selectedLeague} initialItem={pendingWatchlistItem} onConsumed={() => setPendingWatchlistItem(null)} onAlertCount={setUnacknowledgedWatchlistAlerts} />
          ) : activePage === "Collection" ? (
            <CollectionPage />
          ) : activePage === "MCP Management" || activePage === "Permissions and Network Access" ? (
            <SecurityPage section={activePage === "MCP Management" ? "clients" : "network"} />
          ) : activePage === "Market explorer" ? null : (
            <EmptyPage title={activePage} onBack={() => setActivePage("Overview")} />
          )}
          <div className={activePage === "Market explorer" ? "" : "hidden"}>
            {marketExplorerOpened && <MarketExplorerPage selectedLeague={selectedLeague} preferredCurrency={settings.find((setting) => setting.key === "preferred_display_currency")?.value ?? ""} focusItem={marketFocus} onAnalytics={(itemId, categoryId) => { setMarketFocus({ itemId, categoryId }); setActivePage("Analytics"); }} onValuation={(itemId, categoryId) => { setMarketFocus({ itemId, categoryId }); setActivePage("Valuation"); }} onAddToWatchlist={(item)=>{setPendingWatchlistItem(item);setActivePage("Watchlists");}} />}
          </div>
        </div>
      </main>
      <AssistantExperience full={activePage === "Assistant"} visible={activePage === "Assistant" || assistantPanelOpen} onExpand={() => { setAssistantPanelOpen(false); setActivePage("Assistant"); }} onClose={() => { setAssistantPanelOpen(false); if(activePage === "Assistant")setActivePage("Overview"); }} />
      {activePage !== "Assistant" && !assistantPanelOpen && <button type="button" aria-label="Open assistant" onClick={() => setAssistantPanelOpen(true)} className="fixed bottom-5 right-5 z-20 grid h-12 w-12 place-items-center rounded-full border border-moss/40 bg-elevated text-moss shadow-xl hover:bg-[var(--interactive-hover)]"><Bot size={20}/></button>}
    </div>
  );
}

function SettingsPage({
  appInfo,
  settings,
  error,
  onSave,
}: {
  appInfo: AppInfo | null;
  settings: Setting[];
  error: string | null;
  onSave: (key: string, value: string) => Promise<boolean>;
}) {
  const storedLevel = settings.find((setting) => setting.key === "log_level")?.value ?? "info";
  const [logLevel, setLogLevel] = useState(storedLevel);
  const [saved, setSaved] = useState(false);

  useEffect(() => setLogLevel(storedLevel), [storedLevel]);

  const handleSave = async () => {
    setSaved(false);
    setSaved(await onSave("log_level", logLevel));
  };

  return (
    <div className="max-w-[900px]">
      <div className="mb-7 flex items-end justify-between gap-4">
        <div>
          <div className="mb-2 flex items-center gap-2 text-[10px] uppercase tracking-[0.16em] text-muted"><span className="h-px w-5 bg-moss/70" />Workspace preferences</div>
          <h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Settings</h1>
          <p className="mb-0 mt-2 text-[12px] text-muted">Local application preferences and database details.</p>
        </div>
        <span className="rounded-md border border-line px-2.5 py-1.5 font-mono text-[10px] text-secondary">v{appInfo?.version ?? "—"}</span>
      </div>

      <section className="mb-3 rounded-xl border border-line bg-panel">
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Application</h2><p className="mb-0 mt-1 text-[10px] text-muted">Basic behavior for this local installation</p></div>
        <div className="grid gap-5 px-5 py-5 sm:grid-cols-[1fr_1.4fr] sm:items-center">
          <div><label htmlFor="deployment-mode" className="text-[11px] text-paper">Deployment mode</label><p className="mb-0 mt-1 text-[10px] text-muted">Central and hybrid modes will be enabled in a later phase.</p></div>
          <select id="deployment-mode" value={appInfo?.deploymentMode ?? "standalone"} disabled className="h-9 w-full rounded-md border border-line bg-subdued px-3 text-[11px] text-secondary disabled:opacity-80"><option value="standalone">Standalone (local)</option></select>
        </div>
      </section>

      <AppearanceSettings settings={settings} onSave={onSave} />
      <CollectionSettings settings={settings} onSave={onSave} />
      <RetentionSettings onSave={onSave} />
      <section className="mb-3 rounded-xl border border-line bg-panel">
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Logging</h2><p className="mb-0 mt-1 text-[10px] text-muted">Choose the minimum event level for the local backend.</p></div>
        <div className="grid gap-5 px-5 py-5 sm:grid-cols-[1fr_1.4fr] sm:items-end">
          <div><label htmlFor="log-level" className="text-[11px] text-paper">Log level</label><p className="mb-0 mt-1 text-[10px] text-muted">Takes effect after restarting THOTH.</p></div>
          <div className="flex items-center gap-2">
            <select id="log-level" value={logLevel} onChange={(event) => setLogLevel(event.target.value)} className="h-9 min-w-0 flex-1 rounded-md border border-line bg-subdued px-3 text-[11px] text-paper focus:border-[var(--accent-border)] focus:outline-none">
              <option value="error">Error</option><option value="warn">Warning</option><option value="info">Information</option><option value="debug">Debug</option>
            </select>
            <button type="button" onClick={handleSave} className="h-9 shrink-0 rounded-md border border-moss/25 bg-moss/10 px-3 text-[10px] font-medium text-moss hover:bg-moss/15">Save setting</button>
          </div>
          {saved && <div role="status" className="sm:col-start-2 text-[10px] text-moss">Saved locally. Restart THOTH to apply.</div>}
          {error && <div role="alert" className="sm:col-start-2 text-[10px] text-danger">{error}</div>}
        </div>
      </section>

      <section className="rounded-xl border border-line bg-panel">
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Local database</h2><p className="mb-0 mt-1 text-[10px] text-muted">The SQLite database stays on this device.</p></div>
        <div className="px-5 py-5"><div className="mb-2 text-[10px] uppercase tracking-[0.1em] text-muted">Database location</div><div className="break-all rounded-md border border-line bg-subdued px-3 py-2.5 font-mono text-[10px] text-secondary">{appInfo?.databasePath ?? "Preparing…"}</div><p className="mb-0 mt-2 text-[10px] leading-relaxed text-muted">Set <code className="text-secondary">THOTH_DATABASE_PATH</code> before launch to choose another local file. Restart THOTH after changing the environment setting.</p></div>
      </section>
    </div>
  );
}

function AboutPage({ appInfo }: { appInfo: AppInfo | null }) {
  const fields = [
    ["Application version", appInfo?.version],
    ["Release designation", appInfo?.releaseDesignation],
    ["Source commit", appInfo?.sourceCommit],
    ["Build date (UTC)", appInfo?.buildDateUtc],
    ["Target architecture", appInfo?.targetArchitecture],
  ] as const;

  return <div className="max-w-[900px]">
    <div className="mb-7"><div className="mb-2 flex items-center gap-2 text-[10px] uppercase tracking-[0.16em] text-muted"><span className="h-px w-5 bg-moss/70" />Application details</div><h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Help &amp; About</h1><p className="mb-0 mt-2 text-[12px] text-muted">Build identity for confirming that this device runs the intended THOTH release.</p></div>
    <section aria-label="Build information" className="rounded-xl border border-line bg-panel">
      <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Build information</h2><p className="mb-0 mt-1 text-[10px] text-muted">Embedded during compilation; no runtime Git access is used.</p></div>
      <dl className="grid gap-4 px-5 py-5 sm:grid-cols-2">{fields.map(([label, value]) => <div key={label} className="min-w-0"><dt className="text-[10px] uppercase tracking-wide text-muted">{label}</dt><dd className="mb-0 mt-1 break-all font-mono text-[12px] text-paper">{value || "Unavailable"}</dd></div>)}</dl>
    </section>
    <section className="mt-4 rounded-xl border border-line bg-panel px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Remote AI setup</h2><p className="mb-0 mt-2 text-[11px] leading-relaxed text-muted">Open <strong className="text-paper">AI Settings</strong> in the sidebar to select Local or Remote mode. Remote mode connects to a configured THOTH host over verified HTTPS and does not require a local Lemonade server.</p></section>
  </div>;
}

function EmptyPage({ title, onBack }: { title: string; onBack: () => void }) {
  return <div className="flex min-h-[68vh] flex-col items-center justify-center text-center"><div className="mb-4 grid h-12 w-12 place-items-center rounded-2xl border border-line bg-panel text-moss"><Sparkles size={19} /></div><div className="mb-2 text-[10px] uppercase tracking-[0.18em] text-muted">Phase 01 foundation</div><h1 className="m-0 text-2xl font-medium tracking-tight text-paper">{title}</h1><p className="mt-2 max-w-sm text-xs leading-relaxed text-muted">This area is reserved for a later implementation phase. Your local application and settings database are ready.</p><button type="button" onClick={onBack} className="mt-4 rounded-md border border-line px-3 py-2 text-[11px] text-secondary hover:bg-[var(--interactive-hover)]">Back to overview</button></div>;
}

export default App;
