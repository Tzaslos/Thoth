import { adjustForContrast, deriveAccent, mixOklch, readableForeground } from "./themeContrast";
import { getThemePreset } from "./themePresets";
import { readAppearanceSettings, type AppearanceSettings, type StoredSetting } from "./themeTypes";

export type ResolvedTheme = Record<string, string> & {
  scheme: "dark" | "light";
  presetName: string;
  accent: string;
  accentForeground: string;
};

const chartColors = ["#4787C7", "#A271C9", "#D27A43", "#368F80", "#CB5B72", "#A28B34", "#5269B1"];

export function resolveTheme(settings: AppearanceSettings, systemPrefersDark: boolean): ResolvedTheme {
  const dark = settings.mode === "dark" || (settings.mode === "system" && systemPrefersDark);
  const scheme = dark ? "dark" : "light";
  const preset = getThemePreset(settings.preset);
  const defaults = dark ? preset.dark : preset.light;
  const backgroundOverride = dark ? settings.customBackgroundDark : settings.customBackgroundLight;
  const surfaceOverride = dark ? settings.customSurfaceDark : settings.customSurfaceLight;
  const elevatedOverride = dark ? settings.customSurfaceElevatedDark : settings.customSurfaceElevatedLight;
  const borderOverride = dark ? settings.customBorderDark : settings.customBorderLight;
  const background = backgroundOverride || defaults.background;
  const surface = surfaceOverride || defaults.surface;
  const elevated = elevatedOverride || defaults.surfaceElevated;
  const surfaceMuted = mixOklch(surface, background, dark ? 0.62 : 0.34);
  const border = borderOverride || defaults.border;
  const accent = settings.accent || defaults.accent;
  const accentForeground = readableForeground(accent);
  const textPrimary = readableForeground(background);
  const textSecondary = dark ? mixOklch(textPrimary, background, 0.38) : mixOklch(textPrimary, background, 0.48);
  const textMuted = adjustForContrast(dark ? "#919A92" : "#687168", surface, 4.5);
  const chartSeries = [accent, ...chartColors].map((color, index) => index === 0 ? color : deriveAccent(color, dark, dark ? 0.1 : 0.03));
  const tokens: Record<string, string> = {
    "--background": background,
    "--foreground": textPrimary,
    "--surface": surface,
    "--surface-elevated": elevated,
    "--surface-muted": surfaceMuted,
    "--surface-inverted": dark ? "#F5F6F4" : "#141714",
    "--accent": accent,
    "--accent-foreground": accentForeground,
    "--accent-hover": deriveAccent(accent, dark, 0.075),
    "--accent-muted": `color-mix(in srgb, ${accent} ${dark ? "18%" : "12%"}, transparent)`,
    "--accent-border": deriveAccent(accent, dark, 0.14),
    "--text-primary": textPrimary,
    "--text-secondary": textSecondary,
    "--text-muted": textMuted,
    "--text-disabled": mixOklch(textMuted, surface, 0.5),
    "--border": border,
    "--border-subtle": mixOklch(border, surface, 0.36),
    "--border-strong": adjustForContrast(border, surface, 2.4),
    "--focus-ring": accent,
    "--interactive-hover": `color-mix(in srgb, ${accent} ${dark ? "10%" : "8%"}, ${surface})`,
    "--interactive-active": `color-mix(in srgb, ${accent} ${dark ? "18%" : "14%"}, ${surface})`,
    "--interactive-selected": `color-mix(in srgb, ${accent} ${dark ? "16%" : "12%"}, ${surface})`,
    "--chart-grid": mixOklch(border, surface, 0.2),
    "--chart-axis": textMuted,
    "--chart-tooltip-background": elevated,
    "--chart-tooltip-border": border,
    "--success": dark ? "#65C58B" : "#247A48",
    "--warning": dark ? "#E5AD62" : "#8C5300",
    "--danger": dark ? "#F18B8B" : "#A92222",
    "--info": dark ? "#78B8E8" : "#23638F",
  };
  chartSeries.forEach((color, index) => { tokens[`--chart-${index + 1}`] = color; });
  return { ...tokens, scheme, presetName: preset.name, accent, accentForeground };
}

export function applyTheme(settingsOrRows: AppearanceSettings | StoredSetting[], systemPrefersDark = true, root = document.documentElement): ResolvedTheme {
  const settings = Array.isArray(settingsOrRows) ? readAppearanceSettings(settingsOrRows) : settingsOrRows;
  const theme = resolveTheme(settings, systemPrefersDark);
  root.dataset.theme = theme.scheme;
  root.dataset.themePreset = settings.preset;
  root.dataset.density = settings.density;
  root.dataset.radius = settings.radius;
  root.dataset.sidebar = settings.sidebar;
  root.style.colorScheme = theme.scheme;
  for (const [name, value] of Object.entries(theme)) {
    if (name.startsWith("--")) root.style.setProperty(name, value);
  }
  return theme;
}

export function settingRows(settings: AppearanceSettings): StoredSetting[] {
  return Object.entries(settings).map(([key, value]) => ({
    key: `appearance_${key.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`)}`,
    value,
  }));
}
