import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const appSource = readFileSync(new URL("../../app/App.tsx", import.meta.url), "utf8");
const stylesheet = readFileSync(new URL("../../styles.css", import.meta.url), "utf8");

describe("sidebar layout tokens", () => {
  it("uses the same variable for desktop sidebar width and content offset", () => {
    expect(appSource).not.toMatch(/w-\[248px\]|ml-\[248px\]/);
    expect(stylesheet).toMatch(/\.sidebar\s*\{[^}]*width:\s*var\(--sidebar-width\)/s);
    expect(stylesheet).toMatch(/\.main-content\s*\{[^}]*margin-left:\s*var\(--sidebar-width\)/s);
    expect(stylesheet).toMatch(/html\[data-sidebar="collapsed"\]\s*\{\s*--sidebar-width:\s*76px;/);
  });

  it("keeps the compact sidebar and matching content offset at narrow widths", () => {
    expect(stylesheet).toMatch(/@media\s*\(max-width:\s*800px\)[\s\S]*?--sidebar-width:\s*68px;[\s\S]*?\.main-content\s*\{\s*margin-left:\s*var\(--sidebar-width\)/);
  });
});
