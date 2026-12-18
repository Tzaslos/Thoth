// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import ModifierInspector, { type ItemAttributes } from "./ModifierInspector";

const metadata: ItemAttributes = {
  itemId: "item-1", itemName: "Dawn Edge", baseType: "Runic Blade", categoryId: "unique_weapons", leagueId: "Standard",
  variant: "Dusk", itemCategory: "weapon", corrupted: true, levelRequired: 82,
  implicitModifiers: [{ text: "Source says +10%" }], explicitModifiers: [{ text: "Adds 4 to 9 damage", value: [4, 9] }],
  grantedSkillModifiers: null, propertyModifiers: [{ text: "Physical Damage", values: [[4, 9]] }], requirementModifiers: null, utilityModifiers: null,
  flavourText: "A source quote.", iconUrl: null, sparkLine: null, limitedTo: null, radius: null, metadataAvailable: true, metadataStatus: "available", sourceId: "poe_ninja",
  sourceName: "poe.ninja public market API", observedAt: "2026-12-18T10:00:00Z", freshness: "available",
};

describe("ModifierInspector", () => {
  afterEach(cleanup);
  it("renders compact identity and unmodified source text", () => {
    render(<ModifierInspector attributes={metadata} mode="compact"/>);
    expect(screen.getByText("Dawn Edge")).toBeTruthy();
    expect(screen.getByText("Source says +10%")).toBeTruthy();
    expect(screen.getByText(/Corrupted/)).toBeTruthy();
    expect(screen.queryByText("A source quote.")).toBeNull();
  });

  it("renders full modifier groups and provenance", () => {
    render(<ModifierInspector attributes={metadata}/>);
    expect(screen.getByText("Adds 4 to 9 damage")).toBeTruthy();
    expect(screen.getByText("A source quote.")).toBeTruthy();
    expect(screen.getByText("poe.ninja public market API")).toBeTruthy();
    expect(screen.getByText(/does not represent the random rolls/)).toBeTruthy();
  });

  it("reports absent metadata without inventing attributes", () => {
    render(<ModifierInspector attributes={{ ...metadata, metadataAvailable: false, metadataStatus: "unavailable" }}/>);
    expect(screen.getByText("No item attributes available from the collected source data.")).toBeTruthy();
    expect(screen.getByText("Dawn Edge")).toBeTruthy();
  });
});
