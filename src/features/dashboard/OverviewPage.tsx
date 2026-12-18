import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Activity, ArrowDownRight, ArrowUpRight, CircleAlert, Database, Gem, RefreshCw, Search } from "lucide-react";
import { Bar, BarChart, CartesianGrid, Legend, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";

type Status = "available" | "stale" | "insufficientObservations" | "unavailableSourceData";
type Summary = {
  leagueId: string; itemCount: number; stashCategoryCount: number; latestItemObservationAt: number | null;
  validCurrencyRateCount: number; currencyCategoryCount: number; latestCurrencyObservationAt: number | null;
  priceSnapshotCount: number; currencySnapshotCount: number; historicalItemCount: number;
  latestObservationAt: number | null; observationAgeSeconds: number | null; freshness: Status;
  source: { name: string; enabled: boolean; healthStatus: string; lastSuccessfulCollection: string | null; lastAttemptedCollection: string | null; healthMessage: string | null };
  latestJob: { jobId: number; startedAt: string; completedAt: string | null; status: string; recordsRetrieved: number; recordsStored: number; failureInformation: string | null } | null;
};
type ActivityPoint = { day: string; priceSnapshots: number; currencySnapshots: number };
type Mover = { itemId: string; itemName: string; baseType: string | null; categoryId: string; currentValue: number; baselineValue: number; absoluteChange: number; percentageChange: number; referenceCurrency: string; listingCount: number | null; observedAt: number; baselineObservedAt: number };
type Movers = { windowDays: number; increases: Mover[]; decreases: Mover[] };
type CurrencyRow = { categoryId: string; currentExchangeRate: number | null; referenceCurrency: string; currentPrimaryValue: number; currentVolumePrimaryValue: number | null; currentMaxVolumeCurrency: string | null; currentMaxVolumeRate: number | null; observedAt: number; analytics: { currencyId: string; currencyName: string; absoluteChange: number | null; percentageChange: number | null; dataQuality: { latestObservationAt: number | null; status: Status }; } };

const panel = "rounded-xl border border-line bg-panel";
const stamp = (seconds: number | null | undefined) => seconds == null ? "Unavailable" : new Date(seconds * 1000).toLocaleString();
const amount = (value: number | null | undefined, currency?: string | null) => value == null ? "—" : `${value.toLocaleString(undefined, { maximumFractionDigits: 3 })}${currency ? ` ${currency}` : ""}`;

export default function OverviewPage({ selectedLeague, onCollection, onExplorer, onOpenItem }: { selectedLeague: string; onCollection: () => void; onExplorer: () => void; onOpenItem: (itemId: string, categoryId: string) => void }) {
  const [summary, setSummary] = useState<Summary | null>(null);
  const [activity, setActivity] = useState<ActivityPoint[]>([]);
  const [movers, setMovers] = useState<Movers | null>(null);
  const [currencies, setCurrencies] = useState<CurrencyRow[]>([]);
  const [days, setDays] = useState(7);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);

  useEffect(() => {
    if (!selectedLeague) return;
    let active = true;
    setLoading(true); setError(null);
    void Promise.all([
      invoke<Summary>("get_dashboard_summary", { leagueId: selectedLeague }),
      invoke<CurrencyRow[]>("get_dashboard_currency_summary", { leagueId: selectedLeague }),
    ]).then(([nextSummary, nextCurrencies]) => { if (active) { setSummary(nextSummary); setCurrencies(nextCurrencies); } })
      .catch((reason: unknown) => { if (active) setError(String(reason)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [selectedLeague, refreshKey]);

  useEffect(() => {
    if (!selectedLeague) return;
    let active = true;
    void Promise.all([
      invoke<ActivityPoint[]>("get_dashboard_activity", { leagueId: selectedLeague, days }),
      invoke<Movers>("get_market_movers", { leagueId: selectedLeague, windowDays: days }),
    ]).then(([nextActivity, nextMovers]) => { if (active) { setActivity(nextActivity); setMovers(nextMovers); } })
      .catch((reason: unknown) => { if (active) setError(String(reason)); });
    return () => { active = false; };
  }, [selectedLeague, days, refreshKey]);

  const freshnessText = (status: Status | undefined) => status === "available" ? "Available" : status === "stale" ? "Stale" : status === "insufficientObservations" ? "Insufficient observations" : "Unavailable";
  const categoriesValue = summary ? `${summary.stashCategoryCount} categories` : "—";
  const freshness = summary?.freshness;

  return <div>
    <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
      <div><div className="mb-2 text-[10px] uppercase tracking-[0.16em] text-muted">Market workspace</div><h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Overview</h1><p className="mb-0 mt-2 text-[12px] text-muted">Saved market observations for the selected league.</p></div>
      <div className="flex gap-2"><button type="button" onClick={onExplorer} className="flex h-9 items-center gap-2 rounded-lg border border-line px-3 text-[11px] text-secondary hover:bg-[var(--interactive-hover)]"><Search size={13}/>Explore market</button><button type="button" onClick={onCollection} className="flex h-9 items-center gap-2 rounded-lg border border-line px-3 text-[11px] text-secondary hover:bg-[var(--interactive-hover)]"><Activity size={13}/>Collection status</button><button type="button" aria-label="Refresh dashboard" onClick={() => setRefreshKey((value) => value + 1)} className="grid h-9 w-9 place-items-center rounded-lg border border-line text-muted hover:bg-[var(--interactive-hover)]"><RefreshCw size={13} className={loading ? "animate-spin" : ""}/></button></div>
    </div>
    {error && <div role="alert" className="mb-4 flex items-center gap-2 rounded-lg border border-danger/50 bg-danger/20 p-3 text-[11px] text-danger"><CircleAlert size={14}/>{error}</div>}
    <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
      <Metric label="Market coverage" value={summary?.itemCount.toLocaleString() ?? "—"} detail={`${categoriesValue} with data · latest ${stamp(summary?.latestItemObservationAt)}`} icon={Gem}/>
      <Metric label="Currency rates" value={summary?.validCurrencyRateCount.toLocaleString() ?? "—"} detail={`${summary?.currencyCategoryCount ?? 0} categories · latest ${stamp(summary?.latestCurrencyObservationAt)}`} icon={Activity}/>
      <Metric label="Historical observations" value={summary ? (summary.priceSnapshotCount + summary.currencySnapshotCount).toLocaleString() : "—"} detail={`${summary?.priceSnapshotCount ?? 0} price · ${summary?.currencySnapshotCount ?? 0} currency · ${summary?.historicalItemCount ?? 0} items`} icon={Database}/>
      <Metric label="Data freshness" value={freshnessText(freshness)} detail={`${summary?.observationAgeSeconds == null ? "No market observation" : `${formatAge(summary.observationAgeSeconds)} since observation`} · ${summary?.source.healthStatus ?? "source unknown"}`} icon={freshness === "stale" ? ArrowDownRight : ArrowUpRight} tone={freshness}/>
    </div>

    <div className="mt-4 grid gap-4 2xl:grid-cols-[1.55fr_1fr]">
      <section className={`${panel} min-w-0`}>
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-paper">Collection activity</h2><p className="mb-0 mt-1 text-[10px] text-muted">Saved observations by day, not trading volume.</p></div><select aria-label="Dashboard comparison period" value={days} onChange={(event) => setDays(Number(event.target.value))} className="h-8 rounded-md border border-line bg-subdued px-2 text-[10px] text-paper"><option value={7}>7 days</option><option value={30}>30 days</option></select></div>
        <div className="h-[300px] p-4">{activity.length ? <ResponsiveContainer width="100%" height="100%"><BarChart data={activity} margin={{ top: 8, right: 8, left: -16, bottom: 4 }}><CartesianGrid stroke="var(--chart-grid)" strokeDasharray="3 3" vertical={false}/><XAxis dataKey="day" tick={{ fill: "var(--chart-axis)", fontSize: 9 }} tickFormatter={(day) => new Date(`${day}T00:00:00`).toLocaleDateString(undefined, { month: "short", day: "numeric" })} minTickGap={24}/><YAxis allowDecimals={false} tick={{ fill: "var(--chart-axis)", fontSize: 9 }}/><Tooltip labelFormatter={(day) => String(day)} contentStyle={{ background: "var(--chart-tooltip-background)", border: "1px solid var(--chart-tooltip-border)", borderRadius: "var(--radius-md)", fontSize: 11 }}/><Legend wrapperStyle={{ fontSize: 10 }}/><Bar dataKey="priceSnapshots" name="Price snapshots" stackId="observations" fill="var(--chart-1)" radius={[0,0,0,0]}/><Bar dataKey="currencySnapshots" name="Currency snapshots" stackId="observations" fill="var(--chart-2)" radius={[3,3,0,0]}/></BarChart></ResponsiveContainer> : <Empty loading={loading} text="No saved observations in this period."/>}</div>
      </section>
      <section className={`${panel} min-w-0`}>
        <div className="flex items-center justify-between border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-paper">Market movers</h2><p className="mb-0 mt-1 text-[10px] text-muted">Same item and reference currency, using saved history.</p></div><span className="rounded border border-line px-2 py-1 text-[9px] text-muted">{days} days</span></div>
        <div className="grid gap-3 p-4 md:grid-cols-2 2xl:grid-cols-1">
          <MoverGroup title="Biggest increases" rows={movers?.increases ?? []} positive onOpen={onOpenItem}/>
          <MoverGroup title="Biggest decreases" rows={movers?.decreases ?? []} onOpen={onOpenItem}/>
          {movers && movers.increases.length === 0 && movers.decreases.length === 0 && <p className="mb-0 text-[10px] text-muted">No comparable market observations yet. Movers require a baseline in the same reference currency.</p>}
        </div>
      </section>
    </div>

    <div className="mt-4 grid gap-4 xl:grid-cols-[1.4fr_1fr]">
        <section className={`${panel} min-w-0`}><div className="flex items-center justify-between border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-paper">Currency market</h2><p className="mb-0 mt-1 text-[10px] text-muted">Current collected rates, seven-day history and supplied volume.</p></div></div>{currencies.length ? <div className="overflow-x-auto"><table className="w-full min-w-[620px] text-left text-[10px]"><thead className="text-muted"><tr><th className="px-5 py-3 font-normal">Currency</th><th className="px-3 py-3 font-normal">Rate</th><th className="px-3 py-3 font-normal">7 day</th><th className="px-3 py-3 font-normal">Volume value</th><th className="px-5 py-3 font-normal">Observed</th></tr></thead><tbody>{currencies.map(({ categoryId, currentExchangeRate, referenceCurrency, currentVolumePrimaryValue, currentMaxVolumeCurrency, analytics: row, observedAt }) => <tr key={`${categoryId}:${row.currencyId}`} className="border-t border-line/70"><td className="px-5 py-3 text-paper">{row.currencyName}<span className="ml-2 text-[9px] text-muted">{row.dataQuality.status}</span></td><td className="px-3 py-3 text-paper">{amount(currentExchangeRate, `${row.currencyName} per ${referenceCurrency}`)}</td><td className="px-3 py-3">{movement(row.percentageChange)}</td><td className="px-3 py-3">{amount(currentVolumePrimaryValue, currentMaxVolumeCurrency ?? referenceCurrency)}</td><td className="px-5 py-3 text-muted">{stamp(observedAt)}</td></tr>)}</tbody></table></div> : <div className="px-5 py-8"><Empty loading={loading} text="No valid currency rates collected for this league."/></div>}</section>
      <section className={`${panel} min-w-0`}><div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Collection health</h2><p className="mb-0 mt-1 text-[10px] text-muted">Source and latest job for this league.</p></div><div className="space-y-4 p-5 text-[10px]"><div className="flex justify-between gap-3"><span className="text-muted">Source</span><span className="text-right text-paper">{summary?.source.name ?? "—"} · {summary?.source.enabled ? "enabled" : "disabled"} · {summary?.source.healthStatus ?? "unknown"}</span></div><div className="flex justify-between gap-3"><span className="text-muted">Last successful collection</span><span className="text-right text-paper">{summary?.source.lastSuccessfulCollection ? new Date(summary.source.lastSuccessfulCollection).toLocaleString() : "Unavailable"}</span></div><div className="flex justify-between gap-3"><span className="text-muted">Last attempt</span><span className="text-right text-paper">{summary?.source.lastAttemptedCollection ? new Date(summary.source.lastAttemptedCollection).toLocaleString() : "Unavailable"}</span></div>{summary?.latestJob ? <><div className="border-t border-line pt-3"><div className="flex justify-between"><span className="text-muted">Latest job #{summary.latestJob.jobId}</span><span className="uppercase text-paper">{summary.latestJob.status}</span></div><p className="mb-1 mt-2 text-secondary">{summary.latestJob.recordsRetrieved.toLocaleString()} retrieved · {summary.latestJob.recordsStored.toLocaleString()} stored</p><p className="mb-0 text-muted">{new Date(summary.latestJob.startedAt).toLocaleString()}</p></div>{summary.latestJob.failureInformation && <p role="status" className="mb-0 text-danger">{summary.latestJob.failureInformation}</p>}</> : <p className="mb-0 border-t border-line pt-3 text-muted">No collection job recorded for this league.</p>}{summary?.source.healthMessage && <p className="mb-0 text-warning">{summary.source.healthMessage}</p>}<button type="button" onClick={onCollection} className="rounded-md border border-line px-3 py-2 text-secondary hover:bg-[var(--interactive-hover)]">Open collection status</button></div></section>
    </div>
  </div>;
}

function Metric({ label, value, detail, icon: Icon, tone }: { label: string; value: string; detail: string; icon: typeof Gem; tone?: Status }) {
  const color = tone === "stale" ? "text-warning" : tone === "available" ? "text-moss" : "text-muted";
  return <div className={`${panel} p-4`}><div className="flex items-start justify-between"><span className="text-[10px] text-muted">{label}</span><Icon size={14} className={color}/></div><div className={`mt-3 text-[21px] font-medium tracking-[-0.035em] ${tone === "stale" ? "text-warning" : "text-paper"}`}>{value}</div><div className="mt-1 text-[9px] leading-relaxed text-muted">{detail}</div></div>;
}
function MoverGroup({ title, rows, positive, onOpen }: { title: string; rows: Mover[]; positive?: boolean; onOpen: (itemId: string, categoryId: string) => void }) {
  return <div><h3 className="mb-2 mt-0 text-[10px] font-medium text-secondary">{title}</h3>{rows.length ? <div className="space-y-1">{rows.map((row) => <button type="button" key={row.itemId} onClick={() => onOpen(row.itemId,row.categoryId)} className="flex w-full items-center justify-between gap-3 rounded-md px-2 py-2 text-left hover:bg-[var(--interactive-hover)]"><span className="min-w-0"><span className="block truncate text-[10px] text-paper">{row.itemName}</span><span className="mt-1 block truncate text-[9px] text-muted">{amount(row.currentValue,row.referenceCurrency)} · {row.listingCount == null ? "listings unavailable" : `${row.listingCount.toLocaleString()} listings`} · {stamp(row.observedAt)}</span></span><span className={`shrink-0 text-[10px] ${positive ? "text-moss" : "text-warning"}`}>{positive ? "+" : ""}{row.percentageChange.toFixed(1)}%</span></button>)}</div> : <p className="mb-0 py-3 text-[9px] text-muted">No comparable observations.</p>}</div>;
}
function Empty({ loading, text }: { loading: boolean; text: string }) { return <div className="grid h-full min-h-[110px] place-items-center text-center text-[10px] text-muted">{loading ? "Loading saved market data…" : text}</div>; }
function formatAge(seconds: number) { if (seconds < 3600) return `${Math.floor(seconds / 60)}m`; if (seconds < 86400) return `${Math.floor(seconds / 3600)}h`; return `${Math.floor(seconds / 86400)}d`; }
function movement(value: number | null) { return value == null ? "Insufficient history" : `${value > 0 ? "+" : ""}${value.toFixed(2)}%`; }
