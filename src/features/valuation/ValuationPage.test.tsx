// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import ValuationPage from "./ValuationPage";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("recharts", () => ({ CartesianGrid: () => null, Line: () => null, LineChart: ({ children }: { children: React.ReactNode }) => <div>{children}</div>, ResponsiveContainer: ({ children }: { children: React.ReactNode }) => <div>{children}</div>, Tooltip: () => null, XAxis: () => null, YAxis: () => null }));

const invokeMock = vi.mocked(invoke);

describe("ValuationPage", () => {
  beforeEach(() => invokeMock.mockReset());
  afterEach(() => cleanup());

  it("searches saved items and shows original and converted values from Rust", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "get_leagues") return [{ id: "Standard", name: "Standard", active: true }] as never;
      if (command === "get_market_categories") return [{ id: "unique_weapons", displayName: "Unique Weapons", collectionType: "stash", apiCategory: "UniqueWeapons", enabled: true }] as never;
      if (command === "get_supported_currencies") return [{ currencyId: "chaos", currencyName: "Chaos Orb", referenceCurrency: "divine", exchangeRate: 28.68, observedAt: 2_000_000_000, validityStatus: "valid" }] as never;
      if (command === "search_valuation_items") return [{ itemId: "item-1", itemName: "Ashen Staff", primaryValue: 10, referenceCurrency: "divine", observedAt: "2033-05-18T03:33:20Z" }] as never;
      if (command === "get_item_valuation") return { itemId: "item-1", itemName: "Ashen Staff", originalValue: 10, originalReferenceCurrency: "divine", listingCount: 2, itemObservedAt: 2_000_000_000, conversion: { targetCurrencyId: "chaos", targetCurrencyName: "Chaos Orb", exchangeRate: 28.68, convertedValue: 286.8, exchangeObservedAt: 2_000_000_000, qualityStatus: "available" } } as never;
      if (command === "get_historical_valuations") return [] as never;
      return [] as never;
    });

    render(<ValuationPage selectedLeague="Standard" preferredCurrency="" onSave={vi.fn(async () => true)} />);
    expect(await screen.findByText("Ashen Staff")).toBeTruthy();
    expect(await screen.findByText("286,8 Chaos Orb")).toBeTruthy();
    expect(screen.getByText("10 divine")).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("get_item_valuation", expect.objectContaining({ itemId: "item-1", targetCurrencyId: "chaos" }));
  });

  it("keeps the original valuation visible when conversion is unavailable and saves the preference", async () => {
    const onSave = vi.fn(async () => true);
    invokeMock.mockImplementation(async (command) => {
      if (command === "get_leagues") return [{ id: "Standard", name: "Standard", active: true }] as never;
      if (command === "get_market_categories") return [{ id: "unique_weapons", displayName: "Unique Weapons", collectionType: "stash", apiCategory: "UniqueWeapons", enabled: true }] as never;
      if (command === "get_supported_currencies") return [{ currencyId: "exalted", currencyName: "Exalted Orb", referenceCurrency: "divine", exchangeRate: 2, observedAt: 2_000_000_000, validityStatus: "valid" }] as never;
      if (command === "search_valuation_items") return [{ itemId: "item-1", itemName: "Ashen Staff", primaryValue: 10, referenceCurrency: "divine", observedAt: "2033-05-18T03:33:20Z" }] as never;
      if (command === "get_item_valuation") return { itemId: "item-1", itemName: "Ashen Staff", originalValue: 10, originalReferenceCurrency: "divine", listingCount: 2, itemObservedAt: 2_000_000_000, conversion: { targetCurrencyId: "exalted", targetCurrencyName: null, exchangeRate: null, convertedValue: null, exchangeObservedAt: null, qualityStatus: "unavailableExchangeRate" } } as never;
      if (command === "get_historical_valuations") return [] as never;
      return [] as never;
    });
    render(<ValuationPage selectedLeague="Standard" preferredCurrency="" onSave={onSave} />);
    expect(await screen.findByText(/Conversion is unavailable or stale/)).toBeTruthy();
    expect(screen.getByText("10 divine")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Display currency"), { target: { value: "exalted" } });
    await waitFor(() => expect(onSave).toHaveBeenCalledWith("preferred_display_currency", "exalted"));
  });
});
