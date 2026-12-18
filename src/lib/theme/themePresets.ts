import type { ThemePalette, ThemePresetId } from "./themeTypes";

export type ThemePreset = {
  id: ThemePresetId;
  name: string;
  description: string;
  dark: ThemePalette;
  light: ThemePalette;
};

export const THEME_PRESETS: ThemePreset[] = [
  { id: "thoth-classic", name: "THOTH Classic", description: "The familiar forest-green THOTH palette.", dark: { background: "#101211", surface: "#171A18", surfaceElevated: "#1C211E", surfaceMuted: "#121513", border: "#292E2A", accent: "#B5C9A8" }, light: { background: "#F3F5F1", surface: "#FFFFFF", surfaceElevated: "#E9EEE8", surfaceMuted: "#F8FAF7", border: "#D1D9D0", accent: "#557448" } },
  { id: "obsidian", name: "Obsidian", description: "Charcoal surfaces with a quiet silver accent.", dark: { background: "#111214", surface: "#191A1D", surfaceElevated: "#222429", surfaceMuted: "#151619", border: "#34363B", accent: "#B7BCC6" }, light: { background: "#F2F3F5", surface: "#FFFFFF", surfaceElevated: "#E8E9EC", surfaceMuted: "#F8F8FA", border: "#D0D2D7", accent: "#525967" } },
  { id: "midnight", name: "Midnight", description: "Deep navy with a clear blue accent.", dark: { background: "#0E1522", surface: "#151E2E", surfaceElevated: "#1D293C", surfaceMuted: "#111A28", border: "#2B3A50", accent: "#8FB9FF" }, light: { background: "#F0F5FC", surface: "#FFFFFF", surfaceElevated: "#E4ECF7", surfaceMuted: "#F7FAFE", border: "#C9D6E8", accent: "#376DAE" } },
  { id: "amethyst", name: "Amethyst", description: "Dark plum with a soft violet accent.", dark: { background: "#17111B", surface: "#201824", surfaceElevated: "#2B2031", surfaceMuted: "#1A141E", border: "#3B2D43", accent: "#C8A5E8" }, light: { background: "#F6F1F8", surface: "#FFFFFF", surfaceElevated: "#EEE5F2", surfaceMuted: "#FBF8FC", border: "#DCCFE4", accent: "#785294" } },
  { id: "ember", name: "Ember", description: "Warm charcoal with a steady orange accent.", dark: { background: "#171310", surface: "#211A16", surfaceElevated: "#2C211B", surfaceMuted: "#1B1511", border: "#443329", accent: "#F0A36B" }, light: { background: "#FAF2EB", surface: "#FFFFFF", surfaceElevated: "#F2E5D9", surfaceMuted: "#FDF8F3", border: "#E3D2C1", accent: "#A64D1C" } },
  { id: "ivory", name: "Ivory", description: "Warm paper surfaces with muted gold.", dark: { background: "#181713", surface: "#222019", surfaceElevated: "#2E2A20", surfaceMuted: "#1C1B16", border: "#403B2D", accent: "#D7C28E" }, light: { background: "#F8F6EF", surface: "#FFFFFF", surfaceElevated: "#F0EBDD", surfaceMuted: "#FCFAF5", border: "#DDD7C7", accent: "#75623A" } },
  { id: "arctic", name: "Arctic", description: "Cool light surfaces with a crisp blue-grey accent.", dark: { background: "#101820", surface: "#17222C", surfaceElevated: "#202E3A", surfaceMuted: "#131D25", border: "#30414D", accent: "#8EC9E8" }, light: { background: "#F0F6F8", surface: "#FFFFFF", surfaceElevated: "#E4EEF1", surfaceMuted: "#F8FBFC", border: "#C9D9DE", accent: "#3D7185" } },
  { id: "sandstone", name: "Sandstone", description: "Soft warm neutrals with an earthy accent.", dark: { background: "#191612", surface: "#231E18", surfaceElevated: "#30281F", surfaceMuted: "#1D1914", border: "#45392D", accent: "#D4AA79" }, light: { background: "#F7F2E9", surface: "#FFFFFF", surfaceElevated: "#EFE6D8", surfaceMuted: "#FBF8F2", border: "#DDD1BF", accent: "#85613D" } },
];

export function getThemePreset(id: ThemePresetId): ThemePreset {
  return THEME_PRESETS.find((preset) => preset.id === id) ?? THEME_PRESETS[0];
}
