export type AppearanceMode = "dark" | "light" | "system";
export type ThemePresetId = "thoth-classic" | "obsidian" | "midnight" | "amethyst" | "ember" | "ivory" | "arctic" | "sandstone";
export type InterfaceDensity = "comfortable" | "compact";
export type CornerRadius = "square" | "slightly-rounded" | "rounded";
export type SidebarPreference = "expanded" | "collapsed";

export type ThemePalette = {
  background: string;
  surface: string;
  surfaceElevated: string;
  surfaceMuted: string;
  border: string;
  accent: string;
};

export type AppearanceSettings = {
  mode: AppearanceMode;
  preset: ThemePresetId;
  accent: string;
  customBackgroundDark: string;
  customSurfaceDark: string;
  customSurfaceElevatedDark: string;
  customBorderDark: string;
  customBackgroundLight: string;
  customSurfaceLight: string;
  customSurfaceElevatedLight: string;
  customBorderLight: string;
  density: InterfaceDensity;
  radius: CornerRadius;
  sidebar: SidebarPreference;
};

export type StoredSetting = { key: string; value: string };

export const APPEARANCE_DEFAULTS: AppearanceSettings = {
  mode: "dark",
  preset: "thoth-classic",
  accent: "",
  customBackgroundDark: "",
  customSurfaceDark: "",
  customSurfaceElevatedDark: "",
  customBorderDark: "",
  customBackgroundLight: "",
  customSurfaceLight: "",
  customSurfaceElevatedLight: "",
  customBorderLight: "",
  density: "comfortable",
  radius: "slightly-rounded",
  sidebar: "expanded",
};

export const APPEARANCE_KEYS = {
  mode: "appearance_mode",
  preset: "appearance_preset",
  accent: "appearance_accent",
  customBackgroundDark: "appearance_custom_background_dark",
  customSurfaceDark: "appearance_custom_surface_dark",
  customSurfaceElevatedDark: "appearance_custom_surface_elevated_dark",
  customBorderDark: "appearance_custom_border_dark",
  customBackgroundLight: "appearance_custom_background_light",
  customSurfaceLight: "appearance_custom_surface_light",
  customSurfaceElevatedLight: "appearance_custom_surface_elevated_light",
  customBorderLight: "appearance_custom_border_light",
  density: "appearance_density",
  radius: "appearance_radius",
  sidebar: "appearance_sidebar",
} as const;

const presetIds: ThemePresetId[] = ["thoth-classic", "obsidian", "midnight", "amethyst", "ember", "ivory", "arctic", "sandstone"];

export function readAppearanceSettings(rows: StoredSetting[]): AppearanceSettings {
  const values = new Map(rows.map(({ key, value }) => [key, value]));
  const get = (name: keyof typeof APPEARANCE_KEYS) => values.get(APPEARANCE_KEYS[name]);
  const color = (name: keyof AppearanceSettings) => {
    const value = values.get(APPEARANCE_KEYS[name as keyof typeof APPEARANCE_KEYS]);
    return value && /^#[\da-fA-F]{6}$/.test(value) ? value.toUpperCase() : "";
  };
  const mode = get("mode");
  const preset = get("preset");
  const density = get("density");
  const radius = get("radius");
  const sidebar = get("sidebar");
  return {
    ...APPEARANCE_DEFAULTS,
    mode: mode === "light" || mode === "system" ? mode : "dark",
    preset: presetIds.includes(preset as ThemePresetId) ? preset as ThemePresetId : "thoth-classic",
    accent: color("accent"),
    customBackgroundDark: color("customBackgroundDark"),
    customSurfaceDark: color("customSurfaceDark"),
    customSurfaceElevatedDark: color("customSurfaceElevatedDark"),
    customBorderDark: color("customBorderDark"),
    customBackgroundLight: color("customBackgroundLight"),
    customSurfaceLight: color("customSurfaceLight"),
    customSurfaceElevatedLight: color("customSurfaceElevatedLight"),
    customBorderLight: color("customBorderLight"),
    density: density === "compact" ? "compact" : "comfortable",
    radius: radius === "square" || radius === "rounded" ? radius : "slightly-rounded",
    sidebar: sidebar === "collapsed" ? "collapsed" : "expanded",
  };
}
