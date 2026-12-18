import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, Search, SlidersHorizontal } from "lucide-react";
import { CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import type { League, MarketCategory } from "../../lib/marketTypes";
import ModifierInspector, { type ItemAttributes } from "./ModifierInspector";

type Status = "available" | "stale" | "insufficientObservations" | "unavailableSourceData";
type Row = { itemId: string; itemName: string; baseType: string | null; categoryId: string; categoryName: string; leagueId: string; primaryValue: number; referenceCurrency: string | null; listingCount: number | null; observedAt: number; freshness: "available" | "stale" | "unavailable" };
type PageData = { items: Row[]; page: number; pageSize: number; totalRecords: number; totalPages: number; referenceCurrencies: string[] };
type Currency = { currencyId: string; currencyName: string; referenceCurrency: string; exchangeRate: number | null; observedAt: number; validityStatus: string };
type Conversion = { originalValue: number; originalReferenceCurrency: string | null; targetCurrencyId: string; targetCurrencyName: string | null; exchangeRate: number | null; convertedValue: number | null; exchangeObservedAt: number | null; itemObservedAt: number; matchingMethod: string | null; qualityStatus: string };
type History = { snapshotId: number; observedAt: number; primaryValue: number; referenceCurrency: string | null; listingCount: number | null; conversion: Conversion | null };
type Detail = { itemId: string; itemName: string; baseType: string | null; categoryId: string; categoryName: string; leagueId: string; attributes: ItemAttributes; currentValuation: null | { originalValue: number; originalReferenceCurrency: string | null; listingCount: number | null; itemObservedAt: number; conversion: Conversion | null }; analytics: { latestValue: number | null; referenceCurrency: string | null; sevenDay: { percentageChange: number | null; absoluteChange: number | null }; thirtyDay: { percentageChange: number | null; absoluteChange: number | null }; sevenDayAverage: { value: number | null }; thirtyDayAverage: { value: number | null }; volatility: { value: number | null; status: Status }; dataQuality: { status: Status; latestObservationAt: number | null; observationCount: number }; history: { observedAt: number; average7Day: number | null; average30Day: number | null }[] }; history: History[] };
type FocusItem = { itemId: string; categoryId: string };

const panel = "rounded-xl border border-line bg-panel";
const money = (value: number | null | undefined, currency?: string | null) => value == null ? "—" : `${value.toLocaleString(undefined, { maximumFractionDigits: 3 })}${currency ? ` ${currency}` : ""}`;
const stamp = (seconds: number | null | undefined) => seconds == null ? "Unavailable" : new Date(seconds * 1000).toLocaleString();
const qualityLabel = (status: Status | string) => status === "available" ? "Available" : status === "stale" || status === "staleItemData" || status === "staleExchangeRate" ? "Stale" : status === "insufficientObservations" ? "Insufficient observations" : "Unavailable";

export default function MarketExplorerPage({ selectedLeague, preferredCurrency, focusItem, onAnalytics, onValuation, onAddToWatchlist }: { selectedLeague: string; preferredCurrency: string; focusItem: FocusItem | null; onAnalytics: (itemId: string, categoryId: string) => void; onValuation: (itemId: string, categoryId: string) => void; onAddToWatchlist?: (item: {itemId:string;categoryId:string;itemName:string}) => void }) {
  const [leagues, setLeagues] = useState<League[]>([]);
  const [categories, setCategories] = useState<MarketCategory[]>([]);
  const [league, setLeague] = useState(selectedLeague);
  const [category, setCategory] = useState("all");
  const [search, setSearch] = useState("");
  const [debouncedSearch, setDebouncedSearch] = useState("");
  const [referenceCurrency, setReferenceCurrency] = useState("all");
  const [minimum, setMinimum] = useState("");
  const [maximum, setMaximum] = useState("");
  const [minimumListings, setMinimumListings] = useState("");
  const [freshness, setFreshness] = useState("all");
  const [sortBy, setSortBy] = useState("name");
  const [sortDirection, setSortDirection] = useState("asc");
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(50);
  const [results, setResults] = useState<PageData | null>(null);
  const [selectedItem, setSelectedItem] = useState("");
  const [currencies, setCurrencies] = useState<Currency[]>([]);
  const [currency, setCurrency] = useState(preferredCurrency);
  const [detail, setDetail] = useState<Detail | null>(null);
  const [busy, setBusy] = useState(false);
  const [detailBusy, setDetailBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [attributeCache, setAttributeCache] = useState<Record<string, ItemAttributes | null>>({});
  const [hoverItem, setHoverItem] = useState<Row | null>(null);
  const [hoverLoading, setHoverLoading] = useState(false);
  const requestSequence = useRef(0);
  const inFlightAttributes = useRef(new Set<string>());
  const stashCategories = useMemo(() => categories.filter((row) => row.enabled && row.collectionType === "stash"), [categories]);
  const validCurrencies = useMemo(() => currencies.filter((row) => row.validityStatus === "valid" && row.exchangeRate != null), [currencies]);
  const selectedRow = results?.items.find((row) => row.itemId === selectedItem);
  const detailCategory = category === "all" ? selectedRow?.categoryId : category;
  const loadHoverAttributes = (row: Row) => {
    setHoverItem(row);
    const cacheKey = `${row.leagueId}:${row.categoryId}:${row.itemId}`;
    if (Object.prototype.hasOwnProperty.call(attributeCache, cacheKey)) { setHoverLoading(false); return; }
    if (inFlightAttributes.current.has(cacheKey)) return;
    const request = ++requestSequence.current;
    inFlightAttributes.current.add(cacheKey);
    setHoverLoading(true);
    void invoke<ItemAttributes | null>("get_market_item_attributes", { itemId: row.itemId, leagueId: row.leagueId, categoryId: row.categoryId })
      .then((value) => setAttributeCache((current) => ({ ...current, [cacheKey]: value })))
      .catch(() => setAttributeCache((current) => ({ ...current, [cacheKey]: null })))
      .finally(() => { inFlightAttributes.current.delete(cacheKey); if (request === requestSequence.current) setHoverLoading(false); });
  };

  useEffect(() => { setLeague(selectedLeague); }, [selectedLeague]);
  useEffect(() => { void Promise.all([invoke<League[]>("get_leagues"), invoke<MarketCategory[]>("get_market_categories")]).then(([ls, cs]) => { setLeagues(ls); setCategories(cs); }).catch((reason: unknown) => setError(String(reason))); }, []);
  useEffect(() => { const timer = window.setTimeout(() => setDebouncedSearch(search.trim()), 250); return () => window.clearTimeout(timer); }, [search]);
  useEffect(() => { setPage(1); }, [league,category,debouncedSearch,referenceCurrency,minimum,maximum,minimumListings,freshness,sortBy,sortDirection,pageSize]);

  useEffect(() => {
    if (!focusItem) return;
    setCategory(focusItem.categoryId); setSearch(""); setReferenceCurrency("all"); setMinimum(""); setMaximum(""); setMinimumListings(""); setFreshness("all"); setPage(1); setSelectedItem(focusItem.itemId);
  }, [focusItem?.itemId, focusItem?.categoryId]);

  useEffect(() => {
    if (!league) return;
    let active = true;
    void invoke<Currency[]>("get_supported_currencies", { leagueId: league }).then((rows) => {
      if (!active) return;
      setCurrencies(rows);
      setCurrency((current) => rows.some((row) => row.currencyId === current && row.validityStatus === "valid") ? current : rows.find((row) => row.currencyId === preferredCurrency && row.validityStatus === "valid")?.currencyId ?? rows.find((row) => row.validityStatus === "valid")?.currencyId ?? "");
    }).catch((reason: unknown) => { if (active) setDetailError(String(reason)); });
    return () => { active = false; };
  }, [league,preferredCurrency]);

  useEffect(() => {
    if (!league) return;
    let active = true; setBusy(true); setError(null);
    const value = (raw: string) => raw.trim() === "" ? null : Number(raw);
    void invoke<PageData>("search_market_explorer", { filters: {
      leagueId: league, categoryId: category === "all" ? null : category, referenceCurrency: referenceCurrency === "all" ? null : referenceCurrency,
      search: debouncedSearch || null, minValue: value(minimum), maxValue: value(maximum), minListings: minimumListings.trim() ? Number(minimumListings) : null,
      freshness, sortBy, sortDirection, page, pageSize,
    } }).then((next) => { if (active) { setResults(next); setSelectedItem((current) => next.items.some((row) => row.itemId === current) ? current : next.items[0]?.itemId ?? ""); } })
      .catch((reason: unknown) => { if (active) setError(String(reason)); })
      .finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, [league,category,referenceCurrency,debouncedSearch,minimum,maximum,minimumListings,freshness,sortBy,sortDirection,page,pageSize]);

  useEffect(() => {
    if (!selectedItem || !league || !detailCategory) { setDetail(null); return; }
    let active = true; setDetailBusy(true); setDetailError(null);
    void invoke<Detail | null>("get_market_item_detail", { itemId: selectedItem, leagueId: league, categoryId: detailCategory, targetCurrencyId: currency || null })
      .then((value) => { if (active) setDetail(value); }).catch((reason: unknown) => { if (active) setDetailError(String(reason)); }).finally(() => { if (active) setDetailBusy(false); });
    return () => { active = false; };
  }, [selectedItem,league,detailCategory,currency]);

  const chart = useMemo(() => {
    const averages = new Map(detail?.analytics.history.map((point) => [point.observedAt, point]) ?? []);
    return [...(detail?.history ?? [])].reverse().map((point) => ({ time: stamp(point.observedAt), observed: point.primaryValue, average7Day: averages.get(point.observedAt)?.average7Day ?? null, average30Day: averages.get(point.observedAt)?.average30Day ?? null, converted: point.conversion?.convertedValue ?? null }));
  }, [detail]);
  const updateFilter = (setter: (value: string) => void) => (event: React.ChangeEvent<HTMLInputElement>) => setter(event.target.value);

  return <div>
    <div className="mb-6"><div className="mb-2 text-[10px] uppercase tracking-[0.16em] text-muted">Locally collected market</div><h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Market Explorer</h1><p className="mb-0 mt-2 text-[12px] text-muted">Search and filter saved listings. Search does not make external requests; valuation filters apply only in the selected reference currency.</p></div>
    <section className={`${panel} mb-4 grid gap-3 p-4 sm:grid-cols-2 xl:grid-cols-4`}>
      <Filter label="League"><select aria-label="Explorer league" value={league} onChange={(event) => setLeague(event.target.value)}>{leagues.map((row) => <option key={row.id} value={row.id}>{row.name}</option>)}</select></Filter>
      <Filter label="Stash category"><select aria-label="Explorer category" value={category} onChange={(event) => setCategory(event.target.value)}><option value="all">All stash categories</option>{stashCategories.map((row) => <option key={row.id} value={row.id}>{row.displayName}</option>)}</select></Filter>
      <Filter label="Search item or base type"><span className="relative block"><Search size={13} className="absolute left-2.5 top-3 text-muted"/><input aria-label="Explorer search" value={search} onChange={updateFilter(setSearch)} placeholder="Partial name or base type" className="pl-8"/></span></Filter>
      <Filter label="Reference currency"><select aria-label="Reference currency" value={referenceCurrency} onChange={(event) => { const value = event.target.value; setReferenceCurrency(value); if (value === "all" && (sortBy === "lowestValue" || sortBy === "highestValue")) setSortBy("name"); }}><option value="all">All currencies (no value bounds)</option>{(results?.referenceCurrencies ?? []).map((value) => <option key={value} value={value}>{value}</option>)}</select></Filter>
      <Filter label="Minimum valuation"><input aria-label="Minimum valuation" inputMode="decimal" value={minimum} onChange={updateFilter(setMinimum)} placeholder="0" disabled={referenceCurrency === "all"}/></Filter>
      <Filter label="Maximum valuation"><input aria-label="Maximum valuation" inputMode="decimal" value={maximum} onChange={updateFilter(setMaximum)} placeholder="No maximum" disabled={referenceCurrency === "all"}/></Filter>
      <Filter label="Minimum listings"><input aria-label="Minimum listings" inputMode="numeric" value={minimumListings} onChange={updateFilter(setMinimumListings)} placeholder="Any"/></Filter>
      <Filter label="Freshness"><select aria-label="Explorer freshness" value={freshness} onChange={(event) => setFreshness(event.target.value)}><option value="all">All observations</option><option value="available">Available · under 24h</option><option value="stale">Stale · over 24h</option><option value="unavailable">Unavailable timestamp</option></select></Filter>
      <div><Filter label="Sort by"><select aria-label="Explorer sort" value={sortBy} onChange={(event) => setSortBy(event.target.value)}><option value="name">Item name</option><option value="lowestValue" disabled={referenceCurrency === "all"}>Lowest valuation</option><option value="highestValue" disabled={referenceCurrency === "all"}>Highest valuation</option><option value="highestListings">Highest listing count</option><option value="lowestListings">Lowest listing count</option><option value="recent">Most recently observed</option></select></Filter>{referenceCurrency === "all" && <p className="mb-0 mt-1 text-[9px] text-muted">Select a reference currency to filter or sort by valuation.</p>}</div>
      <Filter label="Sort direction"><select aria-label="Sort direction" value={sortDirection} onChange={(event) => setSortDirection(event.target.value)}><option value="asc">Ascending</option><option value="desc">Descending</option></select></Filter>
      <Filter label="Rows per page"><select aria-label="Rows per page" value={pageSize} onChange={(event) => setPageSize(Number(event.target.value))}><option value={25}>25</option><option value={50}>50</option><option value={100}>100</option></select></Filter>
      <div className="flex items-end text-[10px] text-muted"><SlidersHorizontal size={12} className="mr-2 mb-2"/>{results?.totalRecords.toLocaleString() ?? "0"} matching items</div>
    </section>
    {error && <div role="alert" className="mb-4 rounded-lg border border-danger/50 bg-danger/20 p-3 text-[11px] text-danger">{error}</div>}
    <div className="grid min-w-0 gap-4 2xl:grid-cols-[minmax(0,1.1fr)_minmax(420px,0.9fr)]">
      <section className={`${panel} min-w-0`}><div className="flex items-center justify-between border-b border-line px-4 py-3"><h2 className="m-0 text-[11px] font-medium text-paper">Collected items</h2><span className="text-[9px] text-muted">Page {results?.page ?? page} of {results?.totalPages ?? 0}{busy ? " · updating" : ""}</span></div><div className="max-h-[620px] overflow-auto"><table className="w-full min-w-[740px] text-left text-[10px]"><thead className="sticky top-0 bg-panel text-muted"><tr><th className="px-4 py-3 font-normal">Item</th><th className="px-3 py-3 font-normal">Category</th><th className="px-3 py-3 font-normal">Valuation</th><th className="px-3 py-3 font-normal">Listings</th><th className="px-4 py-3 font-normal">Observed</th></tr></thead><tbody>{results?.items.map((row) => <tr key={row.itemId} tabIndex={0} aria-label={`Inspect ${row.itemName}`} onMouseEnter={() => loadHoverAttributes(row)} onMouseLeave={() => { setHoverItem(null); requestSequence.current++; }} onFocus={() => loadHoverAttributes(row)} onBlur={() => { setHoverItem(null); requestSequence.current++; }} className={`cursor-pointer border-t border-line/70 hover:bg-[var(--interactive-hover)] ${selectedItem === row.itemId ? "bg-moss/[0.07]" : ""}`} onClick={() => { setCategory(row.categoryId); setSelectedItem(row.itemId); }}><td className="max-w-[240px] px-4 py-3"><span className="block truncate text-paper">{row.itemName}</span><span className="mt-1 block truncate text-[9px] text-muted">{row.baseType ?? row.itemId}</span></td><td className="px-3 py-3 text-secondary">{row.categoryName}</td><td className="px-3 py-3 text-paper">{money(row.primaryValue,row.referenceCurrency)}</td><td className="px-3 py-3">{row.listingCount?.toLocaleString() ?? "—"}</td><td className="px-4 py-3"><span className={row.freshness === "stale" ? "text-warning" : row.freshness === "available" ? "text-moss" : "text-muted"}>{qualityLabel(row.freshness)}</span><span className="mt-1 block text-[9px] text-muted">{stamp(row.observedAt)}</span></td></tr>)}</tbody></table>{results?.items.length === 0 && <div className="p-8 text-center text-[11px] text-muted">{busy ? "Searching saved market data…" : "No collected items match these filters."}</div>}</div><div className="flex items-center justify-between border-t border-line px-4 py-3"><span className="text-[9px] text-muted">{results?.totalRecords ?? 0} results · database pagination, max 100 per page</span><div className="flex gap-2"><button type="button" aria-label="Previous page" disabled={page <= 1 || busy} onClick={() => setPage((value) => Math.max(1,value-1))} className="grid h-8 w-8 place-items-center rounded border border-line text-muted disabled:opacity-40"><ChevronLeft size={14}/></button><button type="button" aria-label="Next page" disabled={!results || page >= results.totalPages || busy} onClick={() => setPage((value) => value+1)} className="grid h-8 w-8 place-items-center rounded border border-line text-muted disabled:opacity-40"><ChevronRight size={14}/></button></div></div></section>
      <DetailPanel detail={detail} busy={detailBusy} error={detailError} chart={chart} currency={currency} validCurrencies={validCurrencies} setCurrency={setCurrency} selectedRow={selectedRow} onAnalytics={() => detail && onAnalytics(detail.itemId,detail.categoryId)} onValuation={() => detail && onValuation(detail.itemId,detail.categoryId)} onAddToWatchlist={() => detail && onAddToWatchlist?.({itemId:detail.itemId,categoryId:detail.categoryId,itemName:detail.itemName})}/>
    </div>
    {hoverItem && <div role="dialog" aria-label={`${hoverItem.itemName} compact attributes`} className="pointer-events-none fixed right-4 top-20 z-50 max-h-[70vh] w-[min(360px,calc(100vw-2rem))] overflow-y-auto rounded-xl border border-line bg-panel shadow-xl"><ModifierInspector mode="compact" attributes={attributeCache[`${hoverItem.leagueId}:${hoverItem.categoryId}:${hoverItem.itemId}`] ?? null} loading={hoverLoading && !Object.prototype.hasOwnProperty.call(attributeCache, `${hoverItem.leagueId}:${hoverItem.categoryId}:${hoverItem.itemId}`)}/></div>}
  </div>;
}

function DetailPanel({ detail,busy,error,chart,currency,validCurrencies,setCurrency,selectedRow,onAnalytics,onValuation,onAddToWatchlist }: { detail: Detail | null; busy: boolean; error: string | null; chart: Record<string, string | number | null>[]; currency: string; validCurrencies: Currency[]; setCurrency: (value: string) => void; selectedRow: Row | undefined; onAnalytics: () => void; onValuation: () => void; onAddToWatchlist:()=>void }) {
  const current = detail?.currentValuation;
  const selectedCurrency = validCurrencies.find((row) => row.currencyId === currency);
  return <section className={`${panel} min-w-0 self-start`}><div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-paper">Item detail</h2><p className="mb-0 mt-1 text-[10px] text-muted">Original source values and saved observations.</p></div>{detail && <div className="flex gap-2"><button type="button" onClick={onAddToWatchlist} className="rounded border border-moss/30 px-2.5 py-1.5 text-[9px] text-moss">Track in watchlist</button><button type="button" onClick={onAnalytics} className="rounded border border-line px-2.5 py-1.5 text-[9px] text-secondary">Analytics</button><button type="button" onClick={onValuation} className="rounded border border-line px-2.5 py-1.5 text-[9px] text-secondary">Valuation</button></div>}</div>
    {!detail ? <div className="grid min-h-[360px] place-items-center px-6 text-center text-[10px] text-muted">{busy ? "Loading item detail…" : selectedRow ? "Loading item details and saved history…" : "Select a collected item to view its current value and history."}</div> : <div className="space-y-4 p-4">
      {error && <div role="alert" className="rounded border border-danger/50 p-3 text-[10px] text-danger">{error}</div>}
      <div><h3 className="m-0 text-[15px] text-paper">{detail.itemName}</h3><p className="mb-0 mt-1 break-all text-[9px] text-muted">{detail.baseType ?? "Base type unavailable"} · {detail.categoryName} · {detail.leagueId}</p><p className="mb-0 mt-1 break-all font-mono text-[9px] text-muted">{detail.itemId}</p></div>
      <ModifierInspector attributes={detail.attributes} />
      <div className="grid gap-2 sm:grid-cols-2"><Kpi label={`Original valuation · ${current?.originalReferenceCurrency ?? "reference unavailable"}`} value={money(current?.originalValue,current?.originalReferenceCurrency)}/><Kpi label={`Converted · ${selectedCurrency?.currencyName ?? "select currency"}`} value={money(current?.conversion?.convertedValue,selectedCurrency?.currencyName)}/></div>
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3"><Kpi label="Exchange rate" value={current?.conversion?.exchangeRate == null ? "Unavailable" : `${current.conversion.exchangeRate.toLocaleString(undefined,{maximumFractionDigits:5})} ${selectedCurrency?.currencyName ?? currency} per ${current.originalReferenceCurrency ?? "primary"}`}/><Kpi label="Listings" value={current?.listingCount?.toLocaleString() ?? "Unavailable"}/><Kpi label="Item observed" value={stamp(current?.itemObservedAt)}/></div>
      {current?.conversion && current.conversion.convertedValue == null && <p role="status" className="mb-0 rounded border border-warning/40 bg-warning/15 p-3 text-[9px] text-warning">Conversion is {qualityLabel(current.conversion.qualityStatus)}. The original market value remains shown.</p>}
      <label className="block text-[9px] text-muted">Historical display currency<select aria-label="Historical display currency" value={currency} onChange={(event) => setCurrency(event.target.value)} className="mt-1 h-8 w-full rounded border border-line bg-subdued px-2 text-[10px] text-paper"><option value="">Original reference currency only</option>{validCurrencies.map((row) => <option key={row.currencyId} value={row.currencyId}>{row.currencyName}</option>)}</select></label>
      <div className="grid grid-cols-2 gap-2"><Kpi label="7 day movement" value={movement(detail.analytics.sevenDay.percentageChange,detail.analytics.sevenDay.absoluteChange,current?.originalReferenceCurrency)}/><Kpi label="30 day movement" value={movement(detail.analytics.thirtyDay.percentageChange,detail.analytics.thirtyDay.absoluteChange,current?.originalReferenceCurrency)}/><Kpi label="7 day average" value={money(detail.analytics.sevenDayAverage.value,current?.originalReferenceCurrency)}/><Kpi label="30 day average" value={money(detail.analytics.thirtyDayAverage.value,current?.originalReferenceCurrency)}/><Kpi label="Volatility" value={detail.analytics.volatility.value == null ? qualityLabel(detail.analytics.volatility.status) : `${(detail.analytics.volatility.value*100).toFixed(2)}%`}/><Kpi label="Data quality" value={`${qualityLabel(detail.analytics.dataQuality.status)} · ${detail.analytics.dataQuality.observationCount} observations`}/></div>
      <div><div className="mb-2 flex justify-between"><h3 className="m-0 text-[10px] font-medium text-paper">Historical valuation</h3><span className="text-[9px] text-muted">saved observations only</span></div><div className="h-[230px]">{chart.length ? <ResponsiveContainer width="100%" height="100%"><LineChart data={chart} margin={{top:5,right:8,left:-20,bottom:4}}><CartesianGrid stroke="var(--chart-grid)" strokeDasharray="3 3"/><XAxis dataKey="time" tick={{fill:"var(--chart-axis)",fontSize:8}} minTickGap={32}/><YAxis tick={{fill:"var(--chart-axis)",fontSize:8}}/><Tooltip cursor={{ fill: "var(--interactive-hover)" }} contentStyle={{background:"var(--chart-tooltip-background)",color:"var(--text-primary)",border:"1px solid var(--chart-tooltip-border)",borderRadius:"var(--radius-md)",fontSize:10}} itemStyle={{color:"var(--text-primary)"}} labelStyle={{color:"var(--text-secondary)"}}/><Line type="linear" dataKey="observed" name={`Original (${current?.originalReferenceCurrency ?? "primary"})`} stroke="var(--chart-1)" strokeWidth={1.8} dot={false} connectNulls={false}/><Line type="linear" dataKey="average7Day" name="7 day sample average" stroke="var(--chart-2)" strokeWidth={1.2} dot={false} connectNulls={false}/><Line type="linear" dataKey="average30Day" name="30 day average" stroke="var(--chart-3)" strokeWidth={1.2} dot={false} connectNulls={false}/>{currency && <Line type="linear" dataKey="converted" name={`Converted (${selectedCurrency?.currencyName ?? currency})`} stroke="var(--chart-4)" strokeWidth={1.2} dot={false} connectNulls={false}/>}</LineChart></ResponsiveContainer> : <div className="grid h-full place-items-center text-[10px] text-muted">{busy ? "Loading history…" : "No historical snapshots for this item."}</div>}</div></div>
      <div className="max-h-40 overflow-auto rounded border border-line"><table className="w-full text-left text-[9px]"><thead className="sticky top-0 bg-panel text-muted"><tr><th className="px-2 py-2 font-normal">Observation</th><th className="px-2 py-2 font-normal">Original value</th><th className="px-2 py-2 font-normal">Listings</th><th className="px-2 py-2 font-normal">Converted</th></tr></thead><tbody>{detail.history.map((row) => <tr key={row.snapshotId} className="border-t border-line/60"><td className="px-2 py-2 text-muted">{stamp(row.observedAt)}</td><td className="px-2 py-2">{money(row.primaryValue,row.referenceCurrency)}</td><td className="px-2 py-2">{row.listingCount?.toLocaleString() ?? "—"}</td><td className="px-2 py-2">{money(row.conversion?.convertedValue,selectedCurrency?.currencyName)}</td></tr>)}</tbody></table></div>
    </div>}
  </section>;
}

function Kpi({ label,value }: {label:string;value:string}) { return <div className="rounded-lg border border-line bg-subdued p-3"><div className="text-[9px] text-muted">{label}</div><div className="mt-2 text-[12px] text-paper">{value}</div></div>; }
function Filter({label,children}:{label:string;children:React.ReactNode}) { return <label className="text-[9px] text-muted">{label}<span className="mt-1 block [&>input]:h-9 [&>input]:w-full [&>input]:rounded-md [&>input]:border [&>input]:border-line [&>input]:bg-subdued [&>input]:px-2 [&>input]:text-[10px] [&>input]:text-paper [&>select]:h-9 [&>select]:w-full [&>select]:rounded-md [&>select]:border [&>select]:border-line [&>select]:bg-subdued [&>select]:px-2 [&>select]:text-[10px] [&>select]:text-paper [&>input:disabled]:opacity-40">{children}</span></label>; }
function movement(percentage:number|null,absolute:number|null,currency:string|null|undefined) { if (percentage == null) return "Insufficient history"; return `${percentage > 0 ? "+" : ""}${percentage.toFixed(2)}% (${absolute == null ? "—" : money(absolute,currency)})`; }
