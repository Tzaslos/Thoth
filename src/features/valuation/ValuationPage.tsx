import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import type { AnalyticsItemCandidate, League, MarketCategory } from "../../lib/marketTypes";

type CurrencyOption = { currencyId: string; currencyName: string; referenceCurrency: string; exchangeRate: number | null; observedAt: number; validityStatus: string };
type ItemValuation = { itemId: string; itemName: string; leagueId: string; categoryId: string; originalValue: number; originalReferenceCurrency: string | null; listingCount: number | null; itemObservedAt: number; conversion: null | { targetCurrencyId: string; targetCurrencyName: string | null; exchangeRate: number | null; convertedValue: number | null; exchangeObservedAt: number | null; qualityStatus: string } };
type HistoryRow = { snapshotId: number; originalValue: number; itemObservedAt: number; conversion: ItemValuation["conversion"] };
const panel = "rounded-xl border border-line bg-panel";
const format = (value: number | null | undefined, unit?: string | null) => value == null ? "—" : `${value.toLocaleString(undefined, { maximumFractionDigits: 3 })}${unit ? ` ${unit}` : ""}`;
const stamp = (value: number | null | undefined) => value == null ? "Unavailable" : new Date(value * 1000).toLocaleString();

export default function ValuationPage({ selectedLeague, preferredCurrency, onSave, initialItemId, initialCategoryId }: { selectedLeague: string; preferredCurrency: string; onSave: (key: string, value: string) => Promise<boolean>; initialItemId?: string; initialCategoryId?: string }) {
  const [leagues, setLeagues] = useState<League[]>([]);
  const [categories, setCategories] = useState<MarketCategory[]>([]);
  const [league, setLeague] = useState(selectedLeague);
  const [category, setCategory] = useState("");
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<AnalyticsItemCandidate[]>([]);
  const [selectedItem, setSelectedItem] = useState("");
  const [currencies, setCurrencies] = useState<CurrencyOption[]>([]);
  const [currency, setCurrency] = useState(preferredCurrency);
  const [valuation, setValuation] = useState<ItemValuation | null>(null);
  const [history, setHistory] = useState<HistoryRow[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const stashCategories = useMemo(() => categories.filter((row) => row.collectionType === "stash"), [categories]);
  const validCurrencies = useMemo(() => currencies.filter((row) => row.validityStatus === "valid" && row.exchangeRate != null), [currencies]);
  const selectedCurrency = validCurrencies.find((row) => row.currencyId === currency);

  useEffect(() => { if (selectedLeague) setLeague(selectedLeague); }, [selectedLeague]);
  useEffect(() => {
    void Promise.all([invoke<League[]>("get_leagues"), invoke<MarketCategory[]>("get_market_categories")]).then(([ls, cs]) => {
      setLeagues(ls); setCategories(cs);
      setLeague((current) => current || selectedLeague || ls[0]?.id || "");
      setCategory((current) => initialCategoryId && cs.some((row) => row.id === initialCategoryId && row.collectionType === "stash") ? initialCategoryId : current || cs.find((row) => row.collectionType === "stash")?.id || "");
    }).catch((reason: unknown) => setError(String(reason)));
  }, [selectedLeague]);
  useEffect(() => {
    if (!league) return;
    let active = true;
    void invoke<CurrencyOption[]>("get_supported_currencies", { leagueId: league }).then((rows) => {
      if (!active) return;
      setCurrencies(rows);
      const saved = rows.some((row) => row.currencyId === preferredCurrency && row.validityStatus === "valid");
      setCurrency(saved ? preferredCurrency : rows.find((row) => row.validityStatus === "valid")?.currencyId ?? "");
    }).catch((reason: unknown) => { if (active) setError(String(reason)); });
    return () => { active = false; };
  }, [league, preferredCurrency]);
  useEffect(() => {
    if (!league || !category) return;
    let active = true;
    void invoke<AnalyticsItemCandidate[]>("search_valuation_items", { leagueId: league, categoryId: category, query, limit: 100 }).then((rows) => {
      if (active) { setItems(rows); setSelectedItem((current) => rows.find((row) => row.itemId === initialItemId)?.itemId ?? (rows.some((row) => row.itemId === current) ? current : rows[0]?.itemId ?? "")); }
    }).catch((reason: unknown) => { if (active) setError(String(reason)); });
    return () => { active = false; };
  }, [league, category, query, initialItemId]);
  useEffect(() => {
    if (!league || !category || !selectedItem) { setValuation(null); setHistory([]); return; }
    let active = true;
    setBusy(true); setError(null);
    void Promise.all([
      invoke<ItemValuation | null>("get_item_valuation", { itemId: selectedItem, leagueId: league, categoryId: category, targetCurrencyId: currency || null }),
      currency ? invoke<HistoryRow[]>("get_historical_valuations", { itemId: selectedItem, leagueId: league, categoryId: category, targetCurrencyId: currency, limit: 120, offset: 0 }) : Promise.resolve([]),
    ]).then(([current, historyRows]) => { if (active) { setValuation(current); setHistory(historyRows); } })
      .catch((reason: unknown) => { if (active) setError(String(reason)); })
      .finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, [league, category, selectedItem, currency]);

  const chart = history.slice().reverse().map((row) => ({ time: stamp(row.itemObservedAt), original: row.originalValue, converted: row.conversion?.convertedValue ?? null }));
  const chooseCurrency = async (value: string) => {
    setCurrency(value);
    await onSave("preferred_display_currency", value);
  };
  const conversion = valuation?.conversion;

  return <div>
    <div className="mb-7"><div className="mb-2 text-[10px] uppercase tracking-[0.16em] text-muted">Local market valuation</div><h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Valuation</h1><p className="mb-0 mt-2 text-[12px] text-muted">Search collected items and compare the original price with a currency conversion from saved league exchange data.</p></div>
    <section className={`${panel} mb-4 grid gap-3 p-4 md:grid-cols-4`}>
      <Filter label="League"><select aria-label="Valuation league" value={league} onChange={(event) => setLeague(event.target.value)}>{leagues.map((row) => <option key={row.id} value={row.id}>{row.name}</option>)}</select></Filter>
      <Filter label="Category"><select aria-label="Valuation category" value={category} onChange={(event) => setCategory(event.target.value)}>{stashCategories.map((row) => <option key={row.id} value={row.id}>{row.displayName}</option>)}</select></Filter>
      <Filter label="Search collected items"><input aria-label="Valuation item search" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search item name" /></Filter>
      <Filter label="Display currency"><select aria-label="Display currency" value={currency} onChange={(event) => void chooseCurrency(event.target.value)}><option value="">No valid collected currency</option>{validCurrencies.map((row) => <option key={row.currencyId} value={row.currencyId}>{row.currencyName}</option>)}</select></Filter>
    </section>
    <div className="grid min-w-0 gap-4 xl:grid-cols-[250px_minmax(0,1fr)]">
      <section className={`${panel} min-w-0 p-3`}><h2 className="px-2 py-2 text-[11px] font-medium text-paper">Collected items</h2><div className="max-h-[520px] overflow-auto">{items.map((row) => <button type="button" key={row.itemId} onClick={() => setSelectedItem(row.itemId)} className={`mb-1 w-full rounded-md px-3 py-2 text-left text-[11px] ${selectedItem === row.itemId ? "bg-moss/10 text-paper" : "text-secondary hover:bg-[var(--interactive-hover)]"}`}><span className="block">{row.itemName}</span><span className="mt-1 block text-[9px] text-muted">{format(row.primaryValue, row.referenceCurrency)} · {stamp(Date.parse(row.observedAt) / 1000)}</span></button>)}{items.length === 0 && <p className="px-3 text-[10px] text-muted">No matching locally collected items.</p>}</div></section>
      <div className="min-w-0 space-y-4">
        <section className={`${panel} p-5`}><div className="flex flex-wrap items-start justify-between gap-3"><div><h2 className="m-0 text-[16px] text-paper">{valuation?.itemName ?? "Select a collected item"}</h2><p className="mb-0 mt-1 text-[10px] text-muted">{stashCategories.find((row) => row.id === category)?.displayName ?? "Category"} · {leagues.find((row) => row.id === league)?.name ?? "League"} · {valuation ? stamp(valuation.itemObservedAt) : "No saved valuation"}</p></div><span className="rounded border border-line px-2 py-1 text-[9px] uppercase text-secondary">{busy ? "Loading" : conversion?.qualityStatus ?? "Original valuation"}</span></div>
          <div className="mt-5 grid gap-3 md:grid-cols-2"><Kpi label={`Original valuation · ${valuation?.originalReferenceCurrency ?? "reference unavailable"}`} value={format(valuation?.originalValue, valuation?.originalReferenceCurrency)} /><Kpi label={`Converted valuation · ${selectedCurrency?.currencyName ?? "select currency"}`} value={format(conversion?.convertedValue, conversion?.targetCurrencyName ?? selectedCurrency?.currencyName)} /></div>
          <div className="mt-3 grid gap-3 md:grid-cols-3"><Kpi label="Exchange rate" value={conversion?.exchangeRate == null ? "Unavailable" : `${format(conversion.exchangeRate)} ${selectedCurrency?.currencyName ?? currency} per ${valuation?.originalReferenceCurrency ?? "primary"}`} /><Kpi label="Listings" value={valuation?.listingCount == null ? "—" : valuation.listingCount.toLocaleString()} /><Kpi label="Exchange observation" value={stamp(conversion?.exchangeObservedAt)} /></div>
          {conversion && conversion.convertedValue == null && <p role="status" className="mb-0 mt-4 rounded-md border border-warning/40 bg-warning/15 p-3 text-[10px] text-warning">Conversion is unavailable or stale. The original valuation remains unchanged and is shown above.</p>}
        </section>
        <section className={`${panel} min-w-0 p-4`}><div className="mb-3 flex justify-between"><h2 className="m-0 text-[11px] font-medium text-paper">Historical valuations</h2><span className="text-[9px] text-muted">Original and converted · saved snapshots only</span></div><div className="h-[300px] min-w-0">{chart.length ? <ResponsiveContainer width="100%" height="100%"><LineChart data={chart} margin={{ top: 8, right: 15, left: 0, bottom: 5 }}><CartesianGrid stroke="var(--chart-grid)" strokeDasharray="3 3"/><XAxis dataKey="time" tick={{ fill: "var(--chart-axis)", fontSize: 9 }} minTickGap={40}/><YAxis tick={{ fill: "var(--chart-axis)", fontSize: 9 }} width={58}/><Tooltip contentStyle={{ background: "var(--chart-tooltip-background)", color: "var(--text-primary)", border: "1px solid var(--chart-tooltip-border)", borderRadius: "var(--radius-md)" }} itemStyle={{ color: "var(--text-primary)" }} labelStyle={{ color: "var(--text-secondary)" }}/><Line type="linear" dataKey="original" name={`Original (${valuation?.originalReferenceCurrency ?? "primary"})`} stroke="var(--chart-1)" strokeWidth={2} dot={false} connectNulls={false}/><Line type="linear" dataKey="converted" name={`Converted (${selectedCurrency?.currencyName ?? "target"})`} stroke="var(--chart-2)" strokeWidth={1.5} dot={false} connectNulls={false}/></LineChart></ResponsiveContainer> : <div className="grid h-full place-items-center text-[11px] text-muted">{busy ? "Loading saved history…" : "No matching historical conversions are available."}</div>}</div></section>
        {error && <div role="alert" className="rounded border border-danger/50 p-3 text-[11px] text-danger">{error}</div>}
      </div>
    </div>
  </div>;
}

function Kpi({ label, value }: { label: string; value: string }) { return <div className="rounded-lg border border-line bg-subdued p-3"><div className="text-[9px] text-muted">{label}</div><div className="mt-2 text-[14px] text-paper">{value}</div></div>; }
function Filter({ label, children }: { label: string; children: React.ReactNode }) { return <label className="text-[10px] text-muted">{label}<span className="mt-1 block [&>input]:h-9 [&>input]:w-full [&>input]:rounded-md [&>input]:border [&>input]:border-line [&>input]:bg-subdued [&>input]:px-2 [&>input]:text-[11px] [&>input]:text-paper [&>select]:h-9 [&>select]:w-full [&>select]:rounded-md [&>select]:border [&>select]:border-line [&>select]:bg-subdued [&>select]:px-2 [&>select]:text-[11px] [&>select]:text-paper">{children}</span></label>; }
