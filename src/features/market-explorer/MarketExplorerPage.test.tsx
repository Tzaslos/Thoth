// @vitest-environment jsdom
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import MarketExplorerPage from "./MarketExplorerPage";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === "get_leagues") return [{ id: "Explorer League", name: "Explorer League", active: true }];
    if (command === "get_market_categories") return [];
    if (command === "get_supported_currencies") return [];
    if (command === "search_market_explorer") return { items: [], page: 1, pageSize: 50, totalRecords: 0, totalPages: 0, referenceCurrencies: ["divine"] };
    return null;
  }),
}));

describe("MarketExplorerPage denomination-aware sorting", () => {
  beforeEach(() => vi.clearAllMocks());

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
});
