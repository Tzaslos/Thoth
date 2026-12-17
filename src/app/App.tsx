import { useEffect, useState } from "react";
import {
  Activity,
  ArrowDownRight,
  ArrowUpRight,
  ChartNoAxesCombined,
  ChevronDown,
  CircleHelp,
  Coins,
  Command,
  Database,
  Gem,
  LayoutDashboard,
  LoaderCircle,
  LockKeyhole,
  GlobeLock,
  Search,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Star,
  WifiOff,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Component, type ErrorInfo, type ReactNode } from "react";
import CollectionPage from "../features/collection/CollectionPage";
import CollectionSettings from "../features/collection/CollectionSettings";
import AnalyticsPage from "../features/analytics/AnalyticsPage";
import RetentionSettings from "../features/analytics/RetentionSettings";
import ValuationPage from "../features/valuation/ValuationPage";
import SecurityPage from "../features/security/SecurityPage";

type AppInfo = {
  version: string;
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
    if (this.state.error) return <main style={{ minHeight: "100vh", padding: 32, background: "#101211", color: "#e9ede8", fontFamily: "system-ui" }}><h1>THOTH could not render this page</h1><p>The application caught a frontend error. Copy this message when reporting it:</p><pre style={{ whiteSpace: "pre-wrap", color: "#ffb4aa" }}>{this.state.error.message}{"\n"}{this.state.error.stack}</pre></main>;
    return this.props.children;
  }
}

const navigation = [
  { label: "Overview", icon: LayoutDashboard },
  { label: "Market explorer", icon: Search },
  { label: "Analytics", icon: ChartNoAxesCombined },
  { label: "Valuation", icon: Gem },
  { label: "Watchlists", icon: Star },
  { label: "Collection", icon: Activity },
  { label: "MCP Management", icon: LockKeyhole },
  { label: "Permissions and Network Access", icon: GlobeLock },
];

function App() {
  return <AppErrorBoundary><AppShell /></AppErrorBoundary>;
}

function AppShell() {
  const [activePage, setActivePage] = useState("Overview");
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Setting[]>([]);
  const [settingsReady, setSettingsReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [leagues, setLeagues] = useState<{ id: string; name: string; active: boolean }[]>([]);
  const [selectedLeague, setSelectedLeague] = useState("");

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
      <aside className="sidebar fixed inset-y-0 left-0 z-10 flex w-[248px] flex-col border-r border-line bg-[#131614]">
        <div className="flex h-[76px] items-center gap-3 border-b border-line px-6">
          <div className="brand-mark grid h-9 w-9 place-items-center rounded-xl border border-moss/25 bg-moss/10 text-moss">
            <Sparkles size={18} strokeWidth={1.8} />
          </div>
          <div>
            <div className="font-mono text-[13px] font-semibold tracking-[0.2em] text-paper">THOTH</div>
            <div className="mt-0.5 text-[10px] tracking-[0.1em] text-muted">MARKET INTELLIGENCE</div>
          </div>
        </div>

        <div className="px-4 pt-7">
          <div className="mb-3 px-3 text-[10px] font-medium uppercase tracking-[0.16em] text-[#68716a]">Workspace</div>
          <nav className="space-y-1" aria-label="Main navigation">
            {navigation.map(({ label, icon: Icon }) => {
              const selected = activePage === label;
              return (
                <button
                  key={label}
                  type="button"
                  onClick={() => setActivePage(label)}
                  aria-current={selected ? "page" : undefined}
                  className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${selected ? "nav-selected text-paper" : "text-[#858e87] hover:bg-white/[0.035] hover:text-paper"}`}
                >
                  <Icon size={16} strokeWidth={1.8} className={selected ? "text-moss" : ""} />
                  <span>{label}</span>
                  {label === "Overview" && <span className="ml-auto h-1.5 w-1.5 rounded-full bg-moss" />}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="px-4 pt-8">
          <div className="mb-3 px-3 text-[10px] font-medium uppercase tracking-[0.16em] text-[#68716a]">System</div>
          <button type="button" onClick={() => setActivePage("Settings")} className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${activePage === "Settings" ? "nav-selected text-paper" : "text-[#858e87] hover:bg-white/[0.035] hover:text-paper"}`}>
            <Settings2 size={16} strokeWidth={1.8} className={activePage === "Settings" ? "text-moss" : ""} />
            Settings
          </button>
          <button type="button" onClick={() => setActivePage("Help & about")} className={`nav-item flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] transition ${activePage === "Help & about" ? "nav-selected text-paper" : "text-[#858e87] hover:bg-white/[0.035] hover:text-paper"}`}>
            <CircleHelp size={16} strokeWidth={1.8} />
            Help &amp; about
          </button>
        </div>

        <div className="mt-auto p-4">
          <div className="rounded-xl border border-line bg-[#171b18] p-3.5">
            <div className="flex items-center gap-2 text-[11px] font-medium text-[#b4bdb6]">
              <ShieldCheck size={14} className="text-moss" />
              Local-first mode
            </div>
            <p className="mb-0 mt-2 text-[10px] leading-relaxed text-[#727b74]">Your market data stays on this device.</p>
            <div className="mt-3 flex items-center gap-1.5 text-[9px] font-medium uppercase tracking-[0.12em] text-[#788179]">
              <span className="h-1.5 w-1.5 rounded-full bg-moss" />
              Offline ready
            </div>
          </div>
          <div className="mt-3 flex items-center justify-between px-1 text-[9px] text-[#59615b]">
            <span>THOTH v{appInfo?.version ?? "—"}</span>
            <span className="font-mono">FOUNDATION</span>
          </div>
        </div>
      </aside>

      <main className="main-content ml-[248px] min-h-screen">
        <header className="topbar flex h-[76px] items-center justify-between border-b border-line px-9">
          <div className="flex items-center gap-2 text-[12px] text-muted">
            <span>THOTH</span><span className="text-[#444b45]">/</span><span className="text-paper">{activePage}</span>
          </div>
          <div className="flex items-center gap-3">
            <div className="flex h-8 items-center gap-2 rounded-md border border-line bg-[#171a18] px-2.5 text-[10px] text-muted">
              <WifiOff size={12} />
              <span>Offline</span>
            </div>
            <label className="league-select flex h-8 items-center gap-2 rounded-md border border-line bg-[#171a18] px-2.5 text-[10px] text-[#c4cbc5] hover:border-[#465047]">
              <span className="h-1.5 w-1.5 rounded-full bg-[#bc8b55]" />
              <select aria-label="Active league" value={selectedLeague} onChange={(event) => setSelectedLeague(event.target.value)} className="max-w-[150px] cursor-pointer appearance-none bg-transparent text-inherit focus:outline-none" disabled={!leagues.length}>
                {!leagues.length && <option value="">No league available</option>}
                {leagues.map((league) => <option key={league.id} value={league.id}>{league.name}</option>)}
              </select>
              <ChevronDown size={12} className="text-muted" />
            </label>
            <button type="button" aria-label="Command menu" className="grid h-8 w-8 place-items-center rounded-md border border-line text-muted hover:bg-white/[0.035]"><Command size={14} /></button>
          </div>
        </header>

        <div className="mx-auto max-w-[1440px] px-9 pb-12 pt-9">
          {activePage === "Overview" ? (
            <Overview appInfo={appInfo} ready={settingsReady} error={error} onCollection={() => setActivePage("Collection")} />
          ) : activePage === "Settings" && settingsReady ? (
            <SettingsPage appInfo={appInfo} settings={settings} error={error} onSave={saveSetting} />
          ) : activePage === "Analytics" ? (
            <AnalyticsPage selectedLeague={selectedLeague} />
          ) : activePage === "Valuation" ? (
            <ValuationPage selectedLeague={selectedLeague} preferredCurrency={settings.find((setting) => setting.key === "preferred_display_currency")?.value ?? ""} onSave={saveSetting} />
          ) : activePage === "Collection" ? (
            <CollectionPage />
          ) : activePage === "MCP Management" || activePage === "Permissions and Network Access" ? (
            <SecurityPage section={activePage === "MCP Management" ? "clients" : "network"} />
          ) : (
            <EmptyPage title={activePage} onBack={() => setActivePage("Overview")} />
          )}
        </div>
      </main>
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
          <div className="mb-2 flex items-center gap-2 text-[10px] uppercase tracking-[0.16em] text-[#79837c]"><span className="h-px w-5 bg-moss/70" />Workspace preferences</div>
          <h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Settings</h1>
          <p className="mb-0 mt-2 text-[12px] text-muted">Local application preferences and database details.</p>
        </div>
        <span className="rounded-md border border-line px-2.5 py-1.5 font-mono text-[10px] text-[#aab5ab]">v{appInfo?.version ?? "—"}</span>
      </div>

      <section className="mb-3 rounded-xl border border-line bg-panel">
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Application</h2><p className="mb-0 mt-1 text-[10px] text-muted">Basic behavior for this local installation</p></div>
        <div className="grid gap-5 px-5 py-5 sm:grid-cols-[1fr_1.4fr] sm:items-center">
          <div><label htmlFor="deployment-mode" className="text-[11px] text-[#c5cdc6]">Deployment mode</label><p className="mb-0 mt-1 text-[10px] text-[#737c75]">Central and hybrid modes will be enabled in a later phase.</p></div>
          <select id="deployment-mode" value={appInfo?.deploymentMode ?? "standalone"} disabled className="h-9 w-full rounded-md border border-line bg-[#121513] px-3 text-[11px] text-[#9ca69d] disabled:opacity-80"><option value="standalone">Standalone (local)</option></select>
        </div>
      </section>

      <CollectionSettings settings={settings} onSave={onSave} />
      <RetentionSettings onSave={onSave} />

      <section className="mb-3 rounded-xl border border-line bg-panel">
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Logging</h2><p className="mb-0 mt-1 text-[10px] text-muted">Choose the minimum event level for the local backend.</p></div>
        <div className="grid gap-5 px-5 py-5 sm:grid-cols-[1fr_1.4fr] sm:items-end">
          <div><label htmlFor="log-level" className="text-[11px] text-[#c5cdc6]">Log level</label><p className="mb-0 mt-1 text-[10px] text-[#737c75]">Takes effect after restarting THOTH.</p></div>
          <div className="flex items-center gap-2">
            <select id="log-level" value={logLevel} onChange={(event) => setLogLevel(event.target.value)} className="h-9 min-w-0 flex-1 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-[#d5ddd6] focus:border-[#788b75] focus:outline-none">
              <option value="error">Error</option><option value="warn">Warning</option><option value="info">Information</option><option value="debug">Debug</option>
            </select>
            <button type="button" onClick={handleSave} className="h-9 shrink-0 rounded-md border border-moss/25 bg-moss/10 px-3 text-[10px] font-medium text-moss hover:bg-moss/15">Save setting</button>
          </div>
          {saved && <div role="status" className="sm:col-start-2 text-[10px] text-moss">Saved locally. Restart THOTH to apply.</div>}
          {error && <div role="alert" className="sm:col-start-2 text-[10px] text-rose-300">{error}</div>}
        </div>
      </section>

      <section className="rounded-xl border border-line bg-panel">
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Local database</h2><p className="mb-0 mt-1 text-[10px] text-muted">The SQLite database stays on this device.</p></div>
        <div className="px-5 py-5"><div className="mb-2 text-[10px] uppercase tracking-[0.1em] text-[#778179]">Database location</div><div className="break-all rounded-md border border-line bg-[#121513] px-3 py-2.5 font-mono text-[10px] text-[#b5c0b6]">{appInfo?.databasePath ?? "Preparing…"}</div><p className="mb-0 mt-2 text-[10px] leading-relaxed text-[#737c75]">Set <code className="text-[#aab5ab]">THOTH_DATABASE_PATH</code> before launch to choose another local file. Restart THOTH after changing the environment setting.</p></div>
      </section>
    </div>
  );
}

function Overview({ appInfo, ready, error, onCollection }: { appInfo: AppInfo | null; ready: boolean; error: string | null; onCollection: () => void }) {
  if (!ready) {
    return <div className="flex min-h-[60vh] items-center justify-center gap-3 text-sm text-muted"><LoaderCircle size={18} className="animate-spin text-moss" />Opening local workspace…</div>;
  }
  if (error) {
    return <div role="alert" className="mx-auto mt-16 max-w-lg rounded-xl border border-rose-900/60 bg-rose-950/20 p-6"><div className="flex items-center gap-2 text-sm font-medium text-rose-200"><Database size={16} /> Local database unavailable</div><p className="mb-0 mt-2 text-xs leading-relaxed text-rose-200/70">{error}</p></div>;
  }

  return (
    <>
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <div className="mb-2 flex items-center gap-2 text-[10px] uppercase tracking-[0.16em] text-[#79837c]"><span className="h-px w-5 bg-moss/70" />Market workspace</div>
          <h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Good to have you back.</h1>
          <p className="mb-0 mt-2 text-[12px] text-muted">Your local market workspace is ready when you are.</p>
        </div>
        <button type="button" onClick={onCollection} className="flex h-9 items-center gap-2 rounded-lg border border-line bg-[#1a1e1b] px-3 text-[11px] text-[#aab5ab] hover:border-[#465047]"><Activity size={13} />Collection status</button>
      </div>

      <div className="mt-8 grid grid-cols-4 gap-3">
        <MetricCard label="Market coverage" value="—" detail="Waiting for first collection" icon={Gem} />
        <MetricCard label="Currency rates" value="—" detail="No league data yet" icon={Coins} />
        <MetricCard label="Tracked assets" value="0" detail="No watchlists created" icon={Star} />
        <MetricCard label="Data freshness" value="—" detail="Collector not configured" icon={Activity} />
      </div>

      <div className="mt-5 grid grid-cols-[1.55fr_1fr] gap-3">
        <section className="surface-card min-h-[330px] rounded-xl border border-line bg-panel">
          <div className="flex items-center justify-between border-b border-line px-5 py-4">
            <div><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Market activity</h2><p className="mb-0 mt-1 text-[10px] text-muted">Price movement across the selected league</p></div>
            <button type="button" disabled className="flex items-center gap-1.5 rounded-md border border-line px-2 py-1.5 text-[9px] text-muted"><SlidersHorizontal size={11} />7 days<ChevronDown size={10} /></button>
          </div>
          <div className="empty-chart flex min-h-[268px] flex-col items-center justify-center px-8 text-center">
            <div className="chart-mark mb-4 grid h-10 w-10 place-items-center rounded-xl border border-line bg-[#1d221e] text-[#86917f]"><ChartNoAxesCombined size={18} strokeWidth={1.6} /></div>
            <div className="text-[12px] font-medium text-[#c1c9c2]">Your market history starts here</div>
            <p className="mb-0 mt-1.5 max-w-[290px] text-[10px] leading-relaxed text-[#737c75]">Once THOTH collects its first market snapshot, price movements will appear in this space.</p>
          </div>
        </section>
        <section className="surface-card rounded-xl border border-line bg-panel">
          <div className="flex items-center justify-between border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Recent movers</h2><p className="mb-0 mt-1 text-[10px] text-muted">Largest changes in your market</p></div><button type="button" disabled className="text-[10px] text-[#89968a]">View all</button></div>
          <div className="flex min-h-[268px] flex-col items-center justify-center px-6 text-center"><div className="mb-3 grid h-9 w-9 place-items-center rounded-full border border-line text-[#778179]"><Search size={15} /></div><div className="text-[11px] text-[#b3bcb5]">No price movements yet</div><p className="mb-0 mt-1 text-[10px] text-[#737c75]">New listings and changes will show here after collection.</p></div>
        </section>
      </div>

      <div className="mt-5 grid grid-cols-[1fr_1fr] gap-3">
        <section className="surface-card rounded-xl border border-line bg-panel">
          <div className="flex items-center justify-between border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Watchlists</h2><p className="mb-0 mt-1 text-[10px] text-muted">Keep an eye on items that matter</p></div><Star size={14} className="text-[#7e897f]" /></div>
          <div className="flex min-h-[116px] items-center gap-3 px-5"><div className="grid h-8 w-8 place-items-center rounded-lg bg-[#202520] text-[#9ca995]"><Star size={14} /></div><div><div className="text-[11px] text-[#c1c9c2]">Your watchlists will live here</div><div className="mt-1 text-[10px] text-[#737c75]">Track prices and follow changes over time.</div></div></div>
        </section>
        <section className="surface-card rounded-xl border border-line bg-panel">
          <div className="flex items-center justify-between border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Local workspace</h2><p className="mb-0 mt-1 text-[10px] text-muted">This installation’s foundation</p></div><Database size={14} className="text-[#7e897f]" /></div>
          <div className="space-y-3 px-5 py-4 text-[10px]">
            <div className="flex items-center justify-between"><span className="text-[#7c857e]">Mode</span><span className="rounded bg-[#202720] px-2 py-1 text-moss">{appInfo?.deploymentMode ?? "standalone"}</span></div>
            <div className="flex items-center justify-between gap-4"><span className="shrink-0 text-[#7c857e]">Database</span><span className="truncate font-mono text-[9px] text-[#a3ada5]" title={appInfo?.databasePath}>{appInfo?.databasePath ?? "Preparing…"}</span></div>
          </div>
        </section>
      </div>
      <div className="mt-5 flex items-center gap-2 rounded-lg border border-[#303930] bg-[#171c18] px-4 py-3 text-[10px] text-[#899489]"><ShieldCheck size={13} className="shrink-0 text-moss" /><span>THOTH stores settings and collected market data locally. MCP access follows registered client permissions.</span></div>
    </>
  );
}

function MetricCard({ label, value, detail, icon: Icon }: { label: string; value: string; detail: string; icon: typeof Gem }) {
  return <div className="metric-card rounded-xl border border-line bg-panel p-4"><div className="flex items-start justify-between"><span className="text-[10px] text-[#89928b]">{label}</span><Icon size={14} className="text-[#818d80]" strokeWidth={1.7} /></div><div className="mt-4 text-[22px] font-medium tracking-[-0.035em] text-[#e0e6e0]">{value}</div><div className="mt-1 flex items-center gap-1 text-[9px] text-[#737c75]">{label === "Data freshness" ? <ArrowDownRight size={11} className="text-[#89928b]" /> : <ArrowUpRight size={11} className="text-[#89928b]" />}{detail}</div></div>;
}

function EmptyPage({ title, onBack }: { title: string; onBack: () => void }) {
  return <div className="flex min-h-[68vh] flex-col items-center justify-center text-center"><div className="mb-4 grid h-12 w-12 place-items-center rounded-2xl border border-line bg-panel text-moss"><Sparkles size={19} /></div><div className="mb-2 text-[10px] uppercase tracking-[0.18em] text-[#7d897e]">Phase 01 foundation</div><h1 className="m-0 text-2xl font-medium tracking-tight text-paper">{title}</h1><p className="mt-2 max-w-sm text-xs leading-relaxed text-muted">This area is reserved for a later implementation phase. Your local application and settings database are ready.</p><button type="button" onClick={onBack} className="mt-4 rounded-md border border-line px-3 py-2 text-[11px] text-[#b5c1b6] hover:bg-white/[0.04]">Back to overview</button></div>;
}

export default App;
