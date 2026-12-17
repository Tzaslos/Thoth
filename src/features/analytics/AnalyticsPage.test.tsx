// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import AnalyticsPage from "./AnalyticsPage";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invoke }));
vi.mock("recharts", () => ({ CartesianGrid: () => null, Line: () => null, LineChart: ({ children }: { children: React.ReactNode }) => <div>{children}</div>, ResponsiveContainer: ({ children }: { children: React.ReactNode }) => <div>{children}</div>, Tooltip: () => null, XAxis: () => null, YAxis: () => null }));

afterEach(() => { cleanup(); invoke.mockReset(); });

describe("AnalyticsPage", () => {
  it("shows an empty-history state when backend data has no price observations", async () => {
    invoke.mockImplementation((command: string) => {
      if (command === "get_leagues") return Promise.resolve([{ id: "Standard", name: "Standard", active: true }]);
      if (command === "get_market_categories") return Promise.resolve([{ id: "unique_weapons", displayName: "Unique Weapons", apiCategory: "UniqueWeapons", collectionType: "stash", enabled: true }]);
      if (command === "get_analytics_items") return Promise.resolve([{ itemId: "item-1", itemName: "Test Item", categoryId: "unique_weapons", primaryValue: 4, referenceCurrency: null, listingCount: 1, observedAt: "2026-12-17T00:00:00Z" }]);
      if (command === "get_item_analytics") return Promise.resolve({ itemId: "item-1", itemName: "Test Item", dataQuality: { latestObservationAt: null, observationCount: 0, status: "unavailableSourceData" }, history: [] });
      return Promise.reject(new Error(`Unexpected command: ${command}`));
    });
    render(<AnalyticsPage selectedLeague="Standard" />);
    expect(await screen.findByText("Collect more snapshots to see the historical chart.")).toBeTruthy();
    expect(screen.getByText("24 hour sample average").parentElement?.textContent).toContain("—");
  });
});
