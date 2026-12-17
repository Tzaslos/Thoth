// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import App from "./App";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  settings: [] as { key: string; value: string }[],
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));

afterEach(cleanup);

beforeEach(() => {
  mocks.settings.splice(
    0,
    mocks.settings.length,
    { key: "deployment_mode", value: "standalone" },
    { key: "log_level", value: "info" },
  );
  mocks.invoke.mockImplementation((command: string, args?: { key: string; value: string }) => {
    if (command === "get_app_info") {
      return Promise.resolve({ version: "0.1.0", databasePath: "local.sqlite3", deploymentMode: "standalone", logLevel: "info" });
    }
    if (command === "get_settings") return Promise.resolve([...mocks.settings]);
    if (command === "get_leagues") return Promise.resolve([{ id: "Standard", name: "Standard", active: true }]);
    if (command === "get_market_categories") return Promise.resolve([{ id: "currency", displayName: "Currency", apiCategory: "Currency", collectionType: "exchange", enabled: true }]);
    if (command === "get_collection_status") return Promise.resolve({ source: { sourceId: "poe_ninja", name: "poe.ninja", enabled: true, healthStatus: "unknown", lastSuccessfulCollection: null, lastAttemptedCollection: null, healthMessage: null }, jobs: [], recentLogs: [] });
    if (command === "start_market_collection") return Promise.resolve("manual-test-1");
    if (command === "set_market_category_enabled") return Promise.resolve();
    if (command === "update_setting" && args) {
      const setting = mocks.settings.find((item) => item.key === args.key);
      if (setting) setting.value = args.value;
      return Promise.resolve();
    }
    return Promise.reject(new Error(`Unexpected command: ${command}`));
  });
});

describe("application shell", () => {
  it("loads local workspace and changes pages through navigation", async () => {
    render(<App />);

    expect(await screen.findByText("Good to have you back.")).toBeTruthy();
    expect(screen.getByText("local.sqlite3")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Analytics" }));

    expect(screen.getByRole("heading", { name: "Analytics" })).toBeTruthy();
    expect(screen.getByText("Historical market data")).toBeTruthy();
    expect(screen.getByRole("navigation", { name: "Main navigation" })).toBeTruthy();
    const leagueSelector = screen.getByRole("combobox", { name: "Active league" }) as HTMLSelectElement;
    expect(leagueSelector.value).toBe("Standard");
    expect(leagueSelector.disabled).toBe(false);
    fireEvent.change(leagueSelector, { target: { value: "Standard" } });
    expect((await screen.findByRole("combobox", { name: "League" }) as HTMLSelectElement).value).toBe("Standard");
  });

  it("keeps local preferences accessible and saves the selected log level", async () => {
    render(<App />);

    await screen.findByText("Good to have you back.");
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Log level" }), { target: { value: "debug" } });
    fireEvent.click(screen.getByRole("button", { name: "Save setting" }));

    expect((await screen.findByRole("status")).textContent).toBe("Saved locally. Restart THOTH to apply.");
    expect(mocks.invoke).toHaveBeenCalledWith("update_setting", { key: "log_level", value: "debug" });
  });

  it("opens collection status and triggers a manual Rust collection", async () => {
    render(<App />);
    await screen.findByText("Good to have you back.");
    fireEvent.click(screen.getByRole("button", { name: "Collection" }));
    expect(await screen.findByText("Public PoE2 market API")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Collect now" }));
    expect(mocks.invoke).toHaveBeenCalledWith("start_market_collection", { leagueId: null, categoryId: null });
  });
});
