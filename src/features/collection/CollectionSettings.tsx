import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { League, MarketCategory } from "../../lib/marketTypes";

type Setting = { key: string; value: string };
type Save = (key: string, value: string) => Promise<boolean>;

const fields = [
  { key: "source_poe_ninja_enabled", label: "poe.ninja source", description: "Allow requests to the documented public API.", kind: "boolean" },
  { key: "automatic_collection", label: "Automatic collection", description: "Run collection on the configured interval.", kind: "boolean" },
  { key: "collection_interval_minutes", label: "Interval (minutes)", description: "60 to 1440 minutes.", kind: "number" },
  { key: "max_concurrent_requests", label: "Maximum concurrent requests", description: "One or two requests at a time.", kind: "number" },
  { key: "request_timeout_seconds", label: "Request timeout (seconds)", description: "3 to 120 seconds.", kind: "number" },
  { key: "retry_max_attempts", label: "Maximum attempts", description: "1 to 5 attempts with backoff.", kind: "number" },
  { key: "user_agent_contact", label: "Contact information", description: "Optional ASCII contact text included in the HTTP User-Agent.", kind: "text" },
] as const;

export default function CollectionSettings({ settings, onSave }: { settings: Setting[]; onSave: Save }) {
  const [leagues, setLeagues] = useState<League[]>([]);
  const [categories, setCategories] = useState<MarketCategory[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  const [message, setMessage] = useState("");

  useEffect(() => {
    try {
      const value = JSON.parse(settings.find((setting) => setting.key === "selected_leagues")?.value ?? "[]");
      setSelected(Array.isArray(value) ? value.filter((item): item is string => typeof item === "string") : []);
    } catch { setSelected([]); }
  }, [settings]);

  useEffect(() => {
    let mounted = true;
    Promise.all([invoke<League[]>("get_leagues"), invoke<MarketCategory[]>("get_market_categories")])
      .then(([nextLeagues, nextCategories]) => {
        if (mounted) { setLeagues(nextLeagues.filter((league) => league.active)); setCategories(nextCategories); }
      })
      .catch(() => { if (mounted) setMessage("Market options are unavailable until the local database is ready."); });
    return () => { mounted = false; };
  }, []);

  const updateLeague = async (id: string, checked: boolean) => {
    const next = checked ? [...selected, id] : selected.filter((item) => item !== id);
    if (await onSave("selected_leagues", JSON.stringify(next))) { setSelected(next); setMessage("League selection saved locally."); }
  };

  const updateCategory = async (category: MarketCategory, enabled: boolean) => {
    try {
      await invoke("set_market_category_enabled", { categoryId: category.id, enabled });
      setCategories((current) => current.map((item) => item.id === category.id ? { ...item, enabled } : item));
      setMessage("Category selection saved locally.");
    } catch (error) { setMessage(error instanceof Error ? error.message : "Category setting could not be saved."); }
  };

  return <section className="mb-3 rounded-xl border border-line bg-panel">
    <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Market collection</h2><p className="mb-0 mt-1 text-[10px] text-muted">Local scheduling and source controls. Network requests run in Rust.</p></div>
    <div className="divide-y divide-line">
      {fields.map((field) => {
        const value = settings.find((setting) => setting.key === field.key)?.value ?? (field.kind === "boolean" ? "true" : "");
        return <div key={field.key} className="grid gap-3 px-5 py-3 sm:grid-cols-[1fr_1.2fr] sm:items-center">
          <div><div className="text-[11px] text-[#c5cdc6]">{field.label}</div><p className="mb-0 mt-1 text-[10px] text-[#737c75]">{field.description}</p></div>
          {field.kind === "boolean" ? <select aria-label={field.label} value={value} onChange={(event) => void onSave(field.key, event.target.value)} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-[#d5ddd6]"><option value="true">Enabled</option><option value="false">Disabled</option></select> : <input key={`${field.key}:${value}`} aria-label={field.label} type={field.kind === "text" ? "text" : "number"} min={field.kind === "number" ? (field.key === "collection_interval_minutes" ? 60 : field.key === "max_concurrent_requests" ? 1 : field.key === "request_timeout_seconds" ? 3 : 1) : undefined} max={field.kind === "number" ? (field.key === "collection_interval_minutes" ? 1440 : field.key === "max_concurrent_requests" ? 2 : field.key === "request_timeout_seconds" ? 120 : 5) : undefined} maxLength={field.kind === "text" ? 200 : undefined} defaultValue={value} onBlur={(event) => { if (event.target.value !== value) void onSave(field.key, event.target.value); }} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-[#d5ddd6]" />}
        </div>;
      })}
    </div>
    <div className="grid gap-4 border-t border-line px-5 py-4 md:grid-cols-2">
      <div><h3 className="m-0 text-[11px] text-[#c5cdc6]">Leagues</h3><p className="mb-2 mt-1 text-[10px] text-[#737c75]">No selection means the first currently available league.</p>{leagues.length ? <div className="space-y-2">{leagues.map((league) => <label key={league.id} className="flex items-center gap-2 text-[10px] text-[#abb5ac]"><input type="checkbox" checked={selected.includes(league.id)} onChange={(event) => void updateLeague(league.id, event.target.checked)} />{league.name}</label>)}</div> : <p className="text-[10px] text-[#737c75]">No leagues discovered yet. Start collection to discover leagues.</p>}</div>
      <div><h3 className="m-0 text-[11px] text-[#c5cdc6]">Enabled categories</h3><p className="mb-2 mt-1 text-[10px] text-[#737c75]">Exchange valuations and stash item values are stored separately.</p><div className="max-h-56 space-y-2 overflow-y-auto">{categories.map((category) => <label key={category.id} className="flex items-center gap-2 text-[10px] text-[#abb5ac]"><input type="checkbox" checked={category.enabled} onChange={(event) => void updateCategory(category, event.target.checked)} />{category.displayName}<span className="text-[#737c75]">({category.collectionType})</span></label>)}</div></div>
    </div>
    {message && <p role="status" className="mb-0 border-t border-line px-5 py-2 text-[10px] text-[#9eaa9f]">{message}</p>}
  </section>;
}
