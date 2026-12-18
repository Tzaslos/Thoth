import { useEffect, useMemo, useState } from "react";
import { applyTheme } from "../../lib/theme/themeEngine";
import { adjustForContrast, contrastRatio, isValidHex } from "../../lib/theme/themeContrast";
import { THEME_PRESETS } from "../../lib/theme/themePresets";
import { APPEARANCE_DEFAULTS, APPEARANCE_KEYS, readAppearanceSettings, type AppearanceSettings, type StoredSetting } from "../../lib/theme/themeTypes";

type Props = { settings: StoredSetting[]; onSave: (key: string, value: string) => Promise<boolean> };
const panel = "rounded-xl border border-line bg-panel";
const control = "h-9 rounded-md border border-line bg-subdued px-3 text-[11px] text-paper";

export default function AppearanceSettings({ settings, onSave }: Props) {
  const saved = useMemo(() => readAppearanceSettings(settings), [settings]);
  const [draft, setDraft] = useState<AppearanceSettings>(saved);
  const [hexInput, setHexInput] = useState(saved.accent || "");
  const [message, setMessage] = useState("");
  const [invalidHex, setInvalidHex] = useState(false);
  const [previewAdjustedAccent, setPreviewAdjustedAccent] = useState(false);
  const [systemPrefersDark, setSystemPrefersDark] = useState(() => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true);

  useEffect(() => { setDraft(saved); setHexInput(saved.accent || ""); }, [saved]);
  useEffect(() => {
    const adjustedDraft = previewAdjustedAccent ? { ...draft, accent: adjustForContrast(accent, currentPalette.surface, 3) } : draft;
    applyTheme(adjustedDraft, systemPrefersDark);
  }, [draft, systemPrefersDark, previewAdjustedAccent]);
  useEffect(() => {
    const preference = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!preference) return;
    const update = () => setSystemPrefersDark(preference.matches);
    update(); preference.addEventListener?.("change", update);
    return () => preference.removeEventListener?.("change", update);
  }, []);

  const persist = async (next: AppearanceSettings, keys: (keyof typeof APPEARANCE_KEYS)[]) => {
    setDraft(next);
    setMessage("");
    for (const key of keys) {
      if (!(await onSave(APPEARANCE_KEYS[key], next[key]))) { setMessage("This appearance change could not be saved."); return; }
    }
    setMessage("Appearance saved.");
  };
  const update = (key: keyof AppearanceSettings, value: string) => {
    const next = { ...draft, [key]: value } as AppearanceSettings;
    void persist(next, [key as keyof typeof APPEARANCE_KEYS]);
  };
  const preset = THEME_PRESETS.find((entry) => entry.id === draft.preset) ?? THEME_PRESETS[0];
  const lightPalette = draft.mode === "light" || (draft.mode === "system" && !systemPrefersDark);
  const currentPalette = lightPalette ? preset.light : preset.dark;
  const accent = draft.accent || currentPalette.accent;
  const accentContrast = contrastRatio(accent, currentPalette.surface);

  const applyPreset = (id: AppearanceSettings["preset"]) => {
    const next = { ...draft, preset: id, accent: "", customBackgroundDark: "", customSurfaceDark: "", customSurfaceElevatedDark: "", customBorderDark: "", customBackgroundLight: "", customSurfaceLight: "", customSurfaceElevatedLight: "", customBorderLight: "" };
    setHexInput(""); setInvalidHex(false);
    void persist(next, ["preset", "accent", "customBackgroundDark", "customSurfaceDark", "customSurfaceElevatedDark", "customBorderDark", "customBackgroundLight", "customSurfaceLight", "customSurfaceElevatedLight", "customBorderLight"]);
  };

  const resetPalette = () => {
    const dark = !lightPalette;
    const fields: (keyof AppearanceSettings)[] = dark
      ? ["accent", "customBackgroundDark", "customSurfaceDark", "customSurfaceElevatedDark", "customBorderDark"]
      : ["accent", "customBackgroundLight", "customSurfaceLight", "customSurfaceElevatedLight", "customBorderLight"];
    const next = { ...draft };
    fields.forEach((key) => { (next as unknown as Record<string, string>)[key] = ""; });
    setHexInput(""); setInvalidHex(false);
    void persist(next, fields as (keyof typeof APPEARANCE_KEYS)[]);
  };
  const resetAll = () => {
    setHexInput(""); setInvalidHex(false);
    void persist({ ...APPEARANCE_DEFAULTS }, Object.keys(APPEARANCE_KEYS) as (keyof typeof APPEARANCE_KEYS)[]);
  };

  const customFields: { title: string; dark: keyof AppearanceSettings; light: keyof AppearanceSettings }[] = [
    { title: "Background", dark: "customBackgroundDark", light: "customBackgroundLight" },
    { title: "Panel", dark: "customSurfaceDark", light: "customSurfaceLight" },
    { title: "Elevated surface", dark: "customSurfaceElevatedDark", light: "customSurfaceElevatedLight" },
    { title: "Border", dark: "customBorderDark", light: "customBorderLight" },
  ];

  return <section className={`${panel} mb-3`}>
    <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-paper">Appearance</h2><p className="mb-0 mt-1 text-[10px] text-muted">Choose a theme and tune the interface. Changes preview immediately and save automatically.</p></div>
    <div className="space-y-6 p-5">
      <div className="grid gap-5 sm:grid-cols-[1fr_1.4fr] sm:items-center"><div><label htmlFor="appearance-mode" className="text-[11px] text-paper">Theme mode</label><p className="mb-0 mt-1 text-[10px] text-muted">Dark and light palettes are saved independently.</p></div><select id="appearance-mode" className={control} value={draft.mode} onChange={(e) => update("mode", e.target.value)}><option value="dark">Dark</option><option value="light">Light</option><option value="system">System</option></select></div>
      <div><h3 className="m-0 mb-3 text-[11px] font-medium text-paper">Preset themes</h3><div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-4">{THEME_PRESETS.map((entry) => <button type="button" key={entry.id} aria-pressed={draft.preset === entry.id} onClick={() => applyPreset(entry.id)} className={`rounded-lg border p-3 text-left transition ${draft.preset === entry.id ? "border-[var(--accent)] bg-[var(--accent-muted)]" : "border-line bg-subdued hover:bg-[var(--interactive-hover)]"}`}><span className="mb-2 flex gap-1.5">{[entry.dark.background, entry.dark.accent, entry.light.background, entry.light.accent].map((color, i) => <i key={i} className="h-3 w-3 rounded-full border border-line" style={{ backgroundColor: color }} />)}</span><strong className="block text-[10px] text-paper">{entry.name}</strong><span className="mt-1 block text-[9px] text-muted">{entry.description}</span></button>)}</div></div>
      <div className="grid gap-5 lg:grid-cols-2">
        <div className={`${panel} p-4`}><h3 className="m-0 mb-3 text-[11px] font-medium text-paper">Accent colour</h3><div className="flex flex-wrap items-center gap-3"><label className="flex items-center gap-2 text-[10px] text-secondary">Picker<input aria-label="Accent colour picker" type="color" value={isValidHex(hexInput) ? hexInput : accent} onChange={(e) => { setHexInput(e.target.value.toUpperCase()); setInvalidHex(false); void persist({ ...draft, accent: e.target.value.toUpperCase() }, ["accent"]); }} className="h-9 w-12 cursor-pointer rounded border border-line bg-subdued p-1" /></label><label className="flex items-center gap-2 text-[10px] text-secondary">HEX<input aria-label="Accent HEX value" value={hexInput} onChange={(e) => { const value = e.target.value; setHexInput(value); const valid = isValidHex(value); setInvalidHex(value.length > 0 && !valid); if (valid) void persist({ ...draft, accent: value.toUpperCase() }, ["accent"]); }} onBlur={() => { if (hexInput && !isValidHex(hexInput)) setHexInput(draft.accent); }} placeholder={accent} className={`${control} w-28 font-mono uppercase`} /></label><div className="flex gap-1.5">{THEME_PRESETS.map((entry) => <button type="button" key={entry.id} aria-label={`${entry.name} accent swatch`} title={entry.name} onClick={() => { setHexInput(entry[lightPalette ? "light" : "dark"].accent); void persist({ ...draft, accent: entry[lightPalette ? "light" : "dark"].accent }, ["accent"]); }} className="h-5 w-5 rounded-full border border-line" style={{ backgroundColor: entry[lightPalette ? "light" : "dark"].accent }} />)}</div></div>{invalidHex && <p role="alert" className="mb-0 mt-2 text-[10px] text-danger">Enter a six-digit HEX colour, such as #557448. Invalid values are not applied or saved.</p>}<p className="mb-0 mt-2 text-[10px] text-muted">Text on accent uses the higher contrast black or white foreground.</p></div>
        <div className={`${panel} p-4`}><div className="mb-3 flex items-start justify-between"><div><h3 className="m-0 text-[11px] font-medium text-paper">Background and surfaces</h3><p className="mb-0 mt-1 text-[9px] text-muted">Custom values are kept separately for dark and light modes.</p></div><button type="button" onClick={resetPalette} className="text-[10px] text-secondary underline">Reset palette</button></div><div className="grid grid-cols-2 gap-3">{customFields.map(({ title, dark, light }) => { const key = lightPalette ? light : dark; const value = draft[key] as string; const baseColor = currentPalette[title === "Background" ? "background" : title === "Panel" ? "surface" : title === "Elevated surface" ? "surfaceElevated" : "border"]; return <ColorSetting key={title} title={title} value={value} fallback={baseColor} onApply={(nextValue) => update(key, nextValue)} />; })}</div></div>
      </div>
      {accentContrast < 3 && <div role="status" className="m-0 flex flex-wrap items-center justify-between gap-2 rounded-md border border-warning/40 bg-warning/10 p-3 text-[10px] text-warning"><span>The accent contrast is {accentContrast.toFixed(1)}:1 against the panel. Preview a derived accent adjusted to 3:1; this preview does not save or replace your chosen color.</span><button type="button" aria-pressed={previewAdjustedAccent} onClick={() => setPreviewAdjustedAccent((value) => !value)} className="rounded border border-warning/50 px-2 py-1 text-warning">{previewAdjustedAccent ? "Show selected accent" : "Preview adjusted accent"}</button></div>}
      <div className="grid gap-5 sm:grid-cols-3"><label className="text-[10px] text-secondary">Interface density<select aria-label="Interface density" className={`${control} mt-1 block w-full`} value={draft.density} onChange={(e) => update("density", e.target.value)}><option value="comfortable">Comfortable</option><option value="compact">Compact</option></select></label><label className="text-[10px] text-secondary">Corner radius<select aria-label="Corner radius" className={`${control} mt-1 block w-full`} value={draft.radius} onChange={(e) => update("radius", e.target.value)}><option value="square">Square</option><option value="slightly-rounded">Slightly rounded</option><option value="rounded">Rounded</option></select></label><label className="text-[10px] text-secondary">Sidebar preference<select aria-label="Sidebar preference" className={`${control} mt-1 block w-full`} value={draft.sidebar} onChange={(e) => update("sidebar", e.target.value)}><option value="expanded">Expanded</option><option value="collapsed">Collapsed</option></select></label></div>
      <div className={`${panel} overflow-hidden`}><div className="border-b border-line px-4 py-3"><h3 className="m-0 text-[11px] font-medium text-paper">Live preview</h3></div><div className="grid gap-4 p-4 lg:grid-cols-[180px_1fr]"><nav aria-label="Preview navigation" className="rounded-lg border border-line bg-subdued p-3"><div className="mb-3 text-[9px] uppercase tracking-wider text-muted">THOTH</div><div className="rounded-md bg-[var(--interactive-selected)] px-2 py-2 text-[10px] text-paper">◆ Overview</div><div className="px-2 py-2 text-[10px] text-secondary">⌕ Market explorer</div><button className="mt-2 w-full rounded-md bg-[var(--accent)] px-2 py-2 text-[10px] font-medium" style={{ color: "var(--accent-foreground)" }}>New watchlist</button></nav><div className="space-y-3"><article className="rounded-lg border border-line bg-panel p-3"><div className="mb-2 flex items-center justify-between"><strong className="text-[10px] text-paper">Market snapshot</strong><span className="rounded-full bg-success/15 px-2 py-1 text-[9px] text-success">Fresh</span></div><p className="mb-3 text-[9px] text-muted">Preview cards, controls, status chips, a table, and chart palette.</p><input aria-label="Preview search input" placeholder="Search items" className="h-8 w-full rounded-md border border-line bg-subdued px-2 text-[10px] text-paper placeholder:text-muted"/><div className="mt-3 overflow-hidden rounded-md border border-line"><table className="w-full text-left text-[9px]"><thead className="bg-subdued text-secondary"><tr><th className="p-2">Item</th><th className="p-2">Value</th><th className="p-2">Status</th></tr></thead><tbody><tr className="border-t border-line"><td className="p-2 text-paper">Sample item</td><td className="p-2 text-secondary">12.4 chaos</td><td className="p-2 text-success">Observed</td></tr></tbody></table></div><div className="mt-3 flex h-12 items-end gap-1 border-b border-line bg-[linear-gradient(to_bottom,var(--chart-grid)_1px,transparent_1px)] bg-[length:100%_12px]">{["var(--chart-1)", "var(--chart-2)", "var(--chart-3)", "var(--chart-4)", "var(--chart-5)"].map((color, i) => <span key={i} className="flex-1 rounded-t" style={{ height: `${34 + ((i * 23) % 56)}%`, backgroundColor: color }} />)}</div></article></div></div></div>
      <div className="flex flex-wrap items-center justify-between gap-3"><button type="button" onClick={resetAll} className="rounded-md border border-line px-3 py-2 text-[10px] text-secondary hover:bg-[var(--interactive-hover)]">Reset all appearance settings</button>{message && <span role="status" className="text-[10px] text-success">{message}</span>}</div>
    </div>
  </section>;
}

function ColorSetting({ title, value, fallback, onApply }: { title: string; value: string; fallback: string; onApply: (value: string) => void }) {
  const [input, setInput] = useState(value);
  const invalid = input !== "" && !isValidHex(input);
  useEffect(() => setInput(value), [value]);
  return <label className="text-[10px] text-secondary">{title}<span className="mt-1 flex items-center gap-2"><input aria-label={`${title} colour picker`} type="color" value={isValidHex(value) ? value : fallback} onChange={(event) => { const next = event.target.value.toUpperCase(); setInput(next); onApply(next); }} className="h-8 w-10 rounded border border-line bg-subdued p-1"/><input aria-label={`${title} HEX value`} value={input} onChange={(event) => { const next = event.target.value; setInput(next); if (next === "" || isValidHex(next)) onApply(next.toUpperCase()); }} onBlur={() => { if (invalid) setInput(value); }} placeholder={fallback} className="h-8 min-w-0 w-full rounded-md border border-line bg-subdued px-2 font-mono text-[9px] uppercase text-paper"/></span>{invalid && <span role="alert" className="mt-1 block text-[9px] text-danger">Use six-digit HEX (for example #557448). This value was not applied or saved.</span>}</label>;
}
