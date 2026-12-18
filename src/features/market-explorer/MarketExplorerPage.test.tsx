// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import userEvent from "@testing-library/user-event";
import MarketExplorerPage from "./MarketExplorerPage";

const state = vi.hoisted(() => ({ invoke: vi.fn(), items: [] as unknown[] }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: state.invoke }));

describe("MarketExplorerPage denomination-aware sorting", () => {
  afterEach(cleanup);
  beforeEach(() => {
    vi.clearAllMocks();
    state.items = [];
    state.invoke.mockImplementation(async (command: string) => {
      if (command === "get_leagues") return [{ id: "Explorer League", name: "Explorer League", active: true }];
      if (command === "get_market_categories") return [];
      if (command === "get_supported_currencies") return [];
      if (command === "search_market_explorer") return { items: state.items, page: 1, pageSize: 50, totalRecords: state.items.length, totalPages: state.items.length ? 1 : 0, referenceCurrencies: ["divine"] };
      if (command === "get_market_item_attributes") return { itemId: "item-1", itemName: "Dawn Edge", baseType: "Runic Blade", categoryId: "unique_weapons", leagueId: "Explorer League", variant: null, itemCategory: null, corrupted: false, levelRequired: null, implicitModifiers: null, explicitModifiers: [{ text: "Adds 4 to 9 damage" }], grantedSkillModifiers: null, propertyModifiers: null, requirementModifiers: null, utilityModifiers: null, sparkLine: null, limitedTo: null, radius: null, flavourText: null, iconUrl: null, metadataAvailable: true, metadataStatus: "available", sourceId: "poe_ninja", sourceName: "poe.ninja public market API", observedAt: "2026-12-18T10:00:00Z", freshness: "available" };
      return null;
    });
  });

  it("disables valuation sorts without a denomination and preserves other sorts", async () => {
    render(<MarketExplorerPage selectedLeague="Explorer League" preferredCurrency="" focusItem={null} onAnalytics={vi.fn()} onValuation={vi.fn()} />);
    expect(await screen.findByText("No collected items match these filters.")).toBeTruthy();

    const sort = screen.getByRole("combobox", { name: "Explorer sort" }) as HTMLSelectElement;
    expect((screen.getByRole("option", { name: "Lowest valuation" }) as HTMLOptionElement).disabled).toBe(true);
    expect((screen.getByRole("option", { name: "Highest valuation" }) as HTMLOptionElement).disabled).toBe(true);
    expect(screen.getByText("Select a reference currency to filter or sort by valuation.")).toBeTruthy();

    fireEvent.change(sort, { target: { value: "name" } });
    expect(sort.value).toBe("name");
    fireEvent.change(sort, { target: { value: "highestListings" } });
    expect(sort.value).toBe("highestListings");
    fireEvent.change(sort, { target: { value: "lowestListings" } });
    expect(sort.value).toBe("lowestListings");
    fireEvent.change(sort, { target: { value: "recent" } });
    expect(sort.value).toBe("recent");

    const denomination = screen.getByRole("combobox", { name: "Reference currency" });
    fireEvent.change(denomination, { target: { value: "divine" } });
    fireEvent.change(sort, { target: { value: "highestValue" } });
    expect(sort.value).toBe("highestValue");
    fireEvent.change(denomination, { target: { value: "all" } });
    expect(sort.value).toBe("name");
    expect((screen.getByRole("option", { name: "Highest valuation" }) as HTMLOptionElement).disabled).toBe(true);
  });

  it("loads hover metadata lazily and reuses the session cache", async () => {
    state.items = [{ itemId: "item-1", itemName: "Dawn Edge", baseType: "Runic Blade", categoryId: "unique_weapons", categoryName: "Unique Weapons", leagueId: "Explorer League", primaryValue: 1, referenceCurrency: "divine", listingCount: 2, observedAt: 1, freshness: "available" }];
    render(<MarketExplorerPage selectedLeague="Explorer League" preferredCurrency="" focusItem={null} onAnalytics={vi.fn()} onValuation={vi.fn()} />);
    const row = await screen.findByRole("row", { name: "Inspect Dawn Edge" });
    fireEvent.mouseEnter(row);
    expect(await screen.findByText("Adds 4 to 9 damage")).toBeTruthy();
    expect(state.invoke).toHaveBeenCalledWith("get_market_item_attributes", { itemId: "item-1", leagueId: "Explorer League", categoryId: "unique_weapons" });
    fireEvent.mouseLeave(row);
    fireEvent.mouseEnter(row);
    expect(state.invoke.mock.calls.filter(([command]) => command === "get_market_item_attributes")).toHaveLength(1);
    fireEvent.focus(row);
    fireEvent.click(row);
    await waitFor(() => expect(state.invoke).toHaveBeenCalledWith("get_market_item_detail", expect.objectContaining({ itemId: "item-1" })));
  });

  it("ignores a late metadata response after the pointer leaves the item", async () => {
    const first = { itemId: "item-1", itemName: "Dawn Edge", baseType: "Blade", categoryId: "unique_weapons", categoryName: "Unique Weapons", leagueId: "Explorer League", primaryValue: 1, referenceCurrency: "divine", listingCount: 2, observedAt: 1, freshness: "available" };
    state.items = [first];
    const pending: ((value: unknown) => void)[] = [];
    state.invoke.mockImplementation(async (command: string) => {
      if (command === "get_leagues") return [{ id: "Explorer League", name: "Explorer League", active: true }];
      if (command === "get_market_categories" || command === "get_supported_currencies") return [];
      if (command === "search_market_explorer") return { items: state.items, page: 1, pageSize: 50, totalRecords: 1, totalPages: 1, referenceCurrencies: [] };
      if (command === "get_market_item_attributes") return await new Promise((resolve) => pending.push(resolve));
      return null;
    });
    render(<MarketExplorerPage selectedLeague="Explorer League" preferredCurrency="" focusItem={null} onAnalytics={vi.fn()} onValuation={vi.fn()} />);
    expect(await screen.findByText("1 results · database pagination, max 100 per page")).toBeTruthy();
    const firstRow = screen.getAllByRole("row", { name: "Inspect Dawn Edge" }).at(-1)!;
    const user = userEvent.setup();
    await user.hover(firstRow);
    await waitFor(() => expect(state.invoke).toHaveBeenCalledWith("get_market_item_attributes", expect.anything()));
    await waitFor(() => expect(pending).toHaveLength(1));
    await user.unhover(firstRow);
    const result = { itemId: "item-1", itemName: "Dawn Edge", baseType: "Blade", categoryId: "unique_weapons", leagueId: "Explorer League", variant: null, itemCategory: null, corrupted: false, levelRequired: null, implicitModifiers: null, explicitModifiers: [{ text: "Dawn Edge modifier" }], grantedSkillModifiers: null, propertyModifiers: null, requirementModifiers: null, utilityModifiers: null, sparkLine: null, limitedTo: null, radius: null, flavourText: null, iconUrl: null, metadataAvailable: true, metadataStatus: "available", sourceId: "poe_ninja", sourceName: "poe.ninja public market API", observedAt: null, freshness: "available" };
    await act(async () => { pending[0](result); });
    expect(screen.queryByRole("dialog", { name: "Dawn Edge compact attributes" })).toBeNull();
    expect(screen.queryByText("Dawn Edge modifier")).toBeNull();
  });
});
