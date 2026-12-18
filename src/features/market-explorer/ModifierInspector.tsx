import type { ReactNode } from "react";

export type ItemAttributes = {
  itemId: string;
  itemName: string;
  baseType: string | null;
  categoryId: string;
  leagueId: string;
  variant: unknown | null;
  itemCategory: unknown | null;
  corrupted: boolean | null;
  levelRequired: unknown | null;
  implicitModifiers: unknown | null;
  explicitModifiers: unknown | null;
  grantedSkillModifiers: unknown | null;
  propertyModifiers: unknown | null;
  requirementModifiers: unknown | null;
  utilityModifiers: unknown | null;
  sparkLine: unknown | null;
  limitedTo: unknown | null;
  radius: unknown | null;
  flavourText: string | null;
  iconUrl: string | null;
  metadataAvailable: boolean;
  metadataStatus: string;
  sourceId: string | null;
  sourceName: string;
  observedAt: string | null;
  freshness: string;
};

const unavailable = "No item attributes available from the collected source data.";
const groups: [keyof ItemAttributes, string][] = [
  ["implicitModifiers", "Implicit modifiers"],
  ["explicitModifiers", "Explicit modifiers"],
  ["grantedSkillModifiers", "Granted skills"],
  ["propertyModifiers", "Properties"],
  ["requirementModifiers", "Requirements"],
  ["utilityModifiers", "Utility modifiers"],
];

export default function ModifierInspector({ attributes, mode = "full", loading = false }: { attributes: ItemAttributes | null; mode?: "compact" | "full"; loading?: boolean }) {
  if (loading) return <div role="status" className="p-3 text-xs text-muted">Loading collected item attributes…</div>;
  if (!attributes) return <div role="status" className="p-3 text-xs text-muted">{unavailable}</div>;
  const compact = mode === "compact";
  if (!attributes.metadataAvailable) return <section aria-label="Item attributes" className="min-w-0 rounded-lg border border-line bg-panel p-3 text-paper"><h3 className="m-0 break-words text-sm font-medium">{attributes.itemName}</h3><p className="mb-2 mt-1 break-words text-[10px] text-muted">{attributes.baseType ?? "Base type unavailable"}</p><p role="status" className="mb-0 text-xs text-muted">{unavailable}</p></section>;
  return <section aria-label="Item attributes" className="min-w-0 rounded-lg border border-line bg-panel p-3 text-paper">
    <header className="mb-2 min-w-0">
      <h3 className="m-0 break-words text-sm font-medium">{attributes.itemName}</h3>
      <p className="mb-0 mt-1 break-words text-[10px] text-muted">{attributes.baseType ?? "Base type unavailable"}{attributes.variant != null ? ` · ${display(attributes.variant)}` : ""}{attributes.corrupted === true ? " · Corrupted" : attributes.corrupted === false ? " · Not corrupted" : ""}</p>
    </header>
    {compact ? <>
      <Group title="Properties" values={attributes.propertyModifiers} />
      <Group title="Implicit modifiers" values={attributes.implicitModifiers} />
      <Group title="Explicit modifiers" values={attributes.explicitModifiers} />
      {!hasValues(attributes.propertyModifiers) && !hasValues(attributes.implicitModifiers) && !hasValues(attributes.explicitModifiers) && <p className="text-[10px] text-muted">No compact modifier groups are available.</p>}
    </> : <>
      <dl className="grid grid-cols-2 gap-x-3 gap-y-1 text-[10px]"><Meta label="Category" value={attributes.itemCategory}/><Meta label="Level requirement" value={attributes.levelRequired}/><Meta label="Limited to" value={attributes.limitedTo}/><Meta label="Radius" value={attributes.radius}/><Meta label="Source" value={attributes.sourceName}/><Meta label="Observed" value={attributes.observedAt ? new Date(attributes.observedAt).toLocaleString() : null}/><Meta label="Freshness" value={attributes.freshness}/><Meta label="Availability" value={attributes.metadataStatus}/></dl>
      <div className="mt-3 space-y-1">{groups.map(([key, title]) => <Group key={key} title={title} values={attributes[key] as unknown[] | null} />)}</div>
      {attributes.flavourText && <blockquote className="mt-3 border-l-2 border-line pl-3 text-xs italic text-muted">{attributes.flavourText}</blockquote>}
      <p className="mb-0 mt-3 text-[9px] text-muted">Public market API metadata; it does not represent the random rolls on an individual trade listing.</p>
    </>}
  </section>;
}

function Group({ title, values }: { title: string; values: unknown }) {
  const items = Array.isArray(values) ? values : values == null ? [] : [values];
  if (!items.length) return null;
  return <details open className="min-w-0 border-t border-line/70 py-1.5"><summary className="cursor-pointer text-[10px] font-medium">{title} <span className="text-muted">({items.length})</span></summary><ul className="mb-0 mt-2 list-none space-y-1 p-0">{items.map((value, index) => <li key={index} className="break-words text-[10px] leading-relaxed">{displayModifier(value)}</li>)}</ul></details>;
}
function hasValues(values: unknown) { return Array.isArray(values) ? values.length > 0 : values != null; }

function displayModifier(value: unknown): ReactNode {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    const record = value as Record<string, unknown>;
    if (typeof record.text === "string") return <>{record.text}{Object.entries(record).filter(([key, val]) => key !== "text" && isSimple(val)).map(([key, val]) => <span key={key} className="ml-1 text-muted">{key}: {display(val)}</span>)}</>;
  }
  return display(value);
}

function display(value: unknown): string {
  if (value == null) return "Unavailable";
  if (typeof value === "string" || typeof value === "number" || typeof value === "boolean") return String(value);
  return JSON.stringify(value);
}
function isSimple(value: unknown) { return value == null || ["string", "number", "boolean"].includes(typeof value); }
function Meta({ label, value }: { label: string; value: unknown }) { return <div className="min-w-0"><dt className="text-muted">{label}</dt><dd className="m-0 break-words">{display(value)}</dd></div>; }
