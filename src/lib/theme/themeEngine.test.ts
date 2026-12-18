// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { applyTheme, resolveTheme } from "./themeEngine";
import { contrastRatio, isValidHex } from "./themeContrast";
import { APPEARANCE_DEFAULTS, readAppearanceSettings } from "./themeTypes";

describe("theme engine", () => {
  it("loads the eight presets and resolves dark and light palettes", () => {
    expect(["thoth-classic", "obsidian", "midnight", "amethyst", "ember", "ivory", "arctic", "sandstone"].map((preset) => resolveTheme({ ...APPEARANCE_DEFAULTS, preset } as typeof APPEARANCE_DEFAULTS, true).presetName)).toHaveLength(8);
    const dark = resolveTheme(APPEARANCE_DEFAULTS, true);
    const light = resolveTheme({ ...APPEARANCE_DEFAULTS, mode: "light" }, false);
    expect(dark.scheme).toBe("dark");
    expect(light.scheme).toBe("light");
    expect(dark["--background"]).not.toBe(light["--background"]);
  });

  it("honors system preference while preserving accent and custom surfaces", () => {
    const custom = { ...APPEARANCE_DEFAULTS, mode: "system" as const, accent: "#AA33CC", customBackgroundLight: "#FAFAFA" };
    const dark = resolveTheme(custom, true);
    const light = resolveTheme(custom, false);
    expect(dark.scheme).toBe("dark");
    expect(light.scheme).toBe("light");
    expect(dark.accent).toBe("#AA33CC");
    expect(light["--background"]).toBe("#FAFAFA");
  });

  it("derives readable text and themed chart tokens", () => {
    const theme = resolveTheme({ ...APPEARANCE_DEFAULTS, accent: "#FFFF00" }, true);
    expect(contrastRatio(theme.accentForeground, theme.accent)).toBeGreaterThanOrEqual(4.5);
    for (let index = 1; index <= 8; index += 1) expect(theme[`--chart-${index}`]).toMatch(/^#[\da-fA-F]{6}$/);
  });

  it("validates six digit hex and safely falls back on invalid stored settings", () => {
    expect(isValidHex("#12aBcD")).toBe(true);
    expect(isValidHex("#123")).toBe(false);
    const parsed = readAppearanceSettings([{ key: "appearance_mode", value: "nonsense" }, { key: "appearance_preset", value: "missing" }, { key: "appearance_accent", value: "red" }]);
    expect(parsed).toEqual(APPEARANCE_DEFAULTS);
  });

  it("applies startup theme tokens and density, radius, and sidebar settings", () => {
    const root = document.createElement("html");
    applyTheme({ ...APPEARANCE_DEFAULTS, density: "compact", radius: "square", sidebar: "collapsed" }, true, root);
    expect(root.dataset.theme).toBe("dark");
    expect(root.dataset.density).toBe("compact");
    expect(root.dataset.radius).toBe("square");
    expect(root.dataset.sidebar).toBe("collapsed");
    expect(root.style.getPropertyValue("--chart-1")).toBeTruthy();
  });
});
