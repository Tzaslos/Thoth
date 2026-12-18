import { useEffect } from "react";
import { applyTheme } from "./themeEngine";
import { readAppearanceSettings, type StoredSetting } from "./themeTypes";

export function useTheme(rows: StoredSetting[], enabled = true): void {
  useEffect(() => {
    if (!enabled) return;
    if (typeof window === "undefined" || !window.matchMedia) {
      applyTheme(rows, true);
      return;
    }
    const preference = window.matchMedia("(prefers-color-scheme: dark)");
    const settings = readAppearanceSettings(rows);
    const update = () => { applyTheme(rows, preference.matches); };
    update();
    if (settings.mode !== "system") return;
    preference.addEventListener?.("change", update);
    return () => preference.removeEventListener?.("change", update);
  }, [rows, enabled]);
}
