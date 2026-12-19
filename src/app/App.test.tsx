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
      return Promise.resolve({ version: "0.1.1", releaseDesignation: "v0.1.1-beta.1", sourceCommit: "0123456789abcdef", buildDateUtc: "2026-12-18T00:00:00Z", targetArchitecture: "x86_64-pc-windows-msvc", databasePath: "local.sqlite3", deploymentMode: "standalone", logLevel: "info" });
    }
    if (command === "get_settings") return Promise.resolve([...mocks.settings]);
    if (command === "get_leagues") return Promise.resolve([{ id: "Standard", name: "Standard", active: true }]);
    if (command === "assistant_get_settings") return Promise.resolve([]);
    if (command === "assistant_refresh_models") return Promise.resolve([]);
    if (command === "assistant_update_setting") return Promise.resolve();
    if (command === "get_market_categories") return Promise.resolve([{ id: "currency", displayName: "Currency", apiCategory: "Currency", collectionType: "exchange", enabled: true }]);
    if (command === "get_dashboard_summary") return Promise.resolve({ leagueId: "Standard", itemCount: 0, stashCategoryCount: 0, latestItemObservationAt: null, validCurrencyRateCount: 0, currencyCategoryCount: 0, latestCurrencyObservationAt: null, priceSnapshotCount: 0, currencySnapshotCount: 0, historicalItemCount: 0, latestObservationAt: null, observationAgeSeconds: null, freshness: "unavailableSourceData", source: { name: "Public PoE2 market API", enabled: true, healthStatus: "unknown", lastSuccessfulCollection: null, lastAttemptedCollection: null, healthMessage: null }, latestJob: null });
    if (command === "get_dashboard_activity") return Promise.resolve([]);
    if (command === "get_market_movers") return Promise.resolve({ windowDays: 7, increases: [], decreases: [] });
    if (command === "get_dashboard_currency_summary") return Promise.resolve([]);
    if (command === "get_supported_currencies") return Promise.resolve([]);
    if (command === "search_market_explorer") return Promise.resolve({ items: [], page: 1, pageSize: 50, totalRecords: 0, totalPages: 0, referenceCurrencies: [] });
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

    expect(await screen.findByRole("heading", { name: "Overview" })).toBeTruthy();
    expect(screen.getByText("Market coverage")).toBeTruthy();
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

    await screen.findByRole("heading", { name: "Overview" });
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Log level" }), { target: { value: "debug" } });
    fireEvent.click(screen.getByRole("button", { name: "Save setting" }));

    expect((await screen.findByRole("status")).textContent).toBe("Saved locally. Restart THOTH to apply.");
    expect(mocks.invoke).toHaveBeenCalledWith("update_setting", { key: "log_level", value: "debug" });
  });

  it("exposes AI connection settings directly from the sidebar without requiring local Lemonade", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "Overview" });
    fireEvent.click(screen.getByRole("button", { name: "AI Settings" }));

    const mode = await screen.findByRole("combobox", { name: "AI connection mode" });
    expect(screen.getByRole("option", { name: "Remote THOTH AI Host" })).toBeTruthy();
    fireEvent.change(mode, { target: { value: "remote" } });

    expect(await screen.findByRole("textbox", { name: "Remote AI host endpoint" })).toBeTruthy();
    expect(mocks.invoke).toHaveBeenCalledWith("assistant_update_setting", { key: "assistant_ai_connection_mode", value: "remote" });
  });

  it("shows embedded release identity in Help & About", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "Overview" });
    fireEvent.click(screen.getByRole("button", { name: "Help & about" }));

    expect(await screen.findByText("v0.1.1-beta.1")).toBeTruthy();
    expect(screen.getByText("0123456789abcdef")).toBeTruthy();
    expect(screen.getByText("2026-12-18T00:00:00Z")).toBeTruthy();
    expect(screen.getByText("x86_64-pc-windows-msvc")).toBeTruthy();
  });

  it("opens collection status and triggers a manual Rust collection", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "Overview" });
    fireEvent.click(screen.getByRole("button", { name: "Collection" }));
    expect(await screen.findByText("Public PoE2 market API")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Collect now" }));
    expect(mocks.invoke).toHaveBeenCalledWith("start_market_collection", { leagueId: null, categoryId: null });
  });

  it("opens the paginated Market Explorer and renders its empty state", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "Overview" });
    fireEvent.click(screen.getByRole("button", { name: "Market explorer" }));
    expect(await screen.findByRole("heading", { name: "Market Explorer" })).toBeTruthy();
    expect(await screen.findByText("No collected items match these filters.")).toBeTruthy();
    expect(mocks.invoke).toHaveBeenCalledWith("search_market_explorer", expect.objectContaining({ filters: expect.objectContaining({ leagueId: "Standard", page: 1, pageSize: 50 }) }));
  });
});
