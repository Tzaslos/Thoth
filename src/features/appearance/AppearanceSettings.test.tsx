// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import AppearanceSettings from "./AppearanceSettings";

afterEach(cleanup);

describe("AppearanceSettings", () => {
  it("previews and persists mode, preset, density, radius, and sidebar changes", async () => {
    const onSave = vi.fn(async () => true);
    render(<AppearanceSettings settings={[]} onSave={onSave} />);
    fireEvent.change(screen.getByLabelText("Theme mode"), { target: { value: "light" } });
    await waitFor(() => expect(onSave).toHaveBeenCalledWith("appearance_mode", "light"));
    fireEvent.click(screen.getAllByRole("button", { name: /Midnight/ })[0]);
    await waitFor(() => expect(onSave).toHaveBeenCalledWith("appearance_preset", "midnight"));
    fireEvent.change(screen.getByLabelText("Interface density"), { target: { value: "compact" } });
    fireEvent.change(screen.getByLabelText("Corner radius"), { target: { value: "rounded" } });
    fireEvent.change(screen.getByLabelText("Sidebar preference"), { target: { value: "collapsed" } });
    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith("appearance_density", "compact");
      expect(onSave).toHaveBeenCalledWith("appearance_radius", "rounded");
      expect(onSave).toHaveBeenCalledWith("appearance_sidebar", "collapsed");
    });
    expect(screen.getByRole("navigation", { name: "Preview navigation" })).toBeTruthy();
    expect(screen.getByRole("table")).toBeTruthy();
  });

  it("rejects malformed accent input without saving it and supports reset", async () => {
    const onSave = vi.fn(async () => true);
    render(<AppearanceSettings settings={[]} onSave={onSave} />);
    fireEvent.change(screen.getByLabelText("Accent HEX value"), { target: { value: "#12G" } });
    expect((await screen.findByRole("alert")).textContent).toContain("six-digit HEX");
    expect(onSave).not.toHaveBeenCalledWith("appearance_accent", "#12G");
    fireEvent.change(screen.getByLabelText("Accent HEX value"), { target: { value: "#336699" } });
    await waitFor(() => expect(onSave).toHaveBeenCalledWith("appearance_accent", "#336699"));
    fireEvent.click(screen.getByRole("button", { name: "Reset all appearance settings" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledWith("appearance_mode", "dark"));
  });
});
