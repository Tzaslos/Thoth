// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import SecurityPage from "./SecurityPage";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const client = {
  clientId: "client-1", displayName: "Codex", clientType: "stdio", enabled: true,
  registeredAt: "2026-12-17T00:00:00Z", lastConnectedAt: null,
  permissions: [], credentialStatus: "not_required", credentialExpiresAt: null, poeNinjaRefreshApproved: false,
};
const settings = [
  { key: "ai_network_mode", value: "disabled" },
  { key: "security_audit_retention_days", value: "90" },
];

afterEach(() => { cleanup(); invoke.mockReset(); });

describe("SecurityPage", () => {
  it("loads client details and saves local permission changes through Rust", async () => {
    invoke.mockImplementation((command: string) => {
      if (command === "list_mcp_clients") return Promise.resolve([client]);
      if (command === "get_network_approvals" || command === "get_network_audit") return Promise.resolve([]);
      if (command === "get_settings") return Promise.resolve(settings);
      return Promise.resolve();
    });

    render(<SecurityPage section="clients" />);
    expect(await screen.findByText("Codex")).toBeTruthy();
    const currentMarket = screen.getByRole("checkbox", { name: "Current market data" });
    fireEvent.click(currentMarket);
    expect(invoke).toHaveBeenCalledWith("set_mcp_client_permission", {
      clientId: "client-1", permission: "market.read", allowed: true,
    });
  });

  it("saves the Ask policy and shows pending approval actions", async () => {
    invoke.mockImplementation((command: string) => {
      if (command === "list_mcp_clients") return Promise.resolve([]);
      if (command === "get_network_approvals") return Promise.resolve([{
        approvalId: "approval-1", clientId: "client-1", transport: "stdio", sourceId: "poe_ninja",
        operation: "market_refresh", leagueId: "Standard", categoryIds: [], status: "pending",
        requestedAt: "2026-12-17T00:00:00Z", expiresAt: "2026-12-17T00:05:00Z",
      }]);
      if (command === "get_network_audit") return Promise.resolve([]);
      if (command === "get_settings") return Promise.resolve(settings);
      return Promise.resolve();
    });

    render(<SecurityPage section="network" />);
    expect(await screen.findByText("pending · poe_ninja / market_refresh")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Ask/ }));
    expect(invoke).toHaveBeenCalledWith("set_ai_network_mode", { mode: "ask" });
    fireEvent.click(screen.getByRole("button", { name: "Approve network request" }));
    expect(invoke).toHaveBeenCalledWith("decide_network_approval", { approvalId: "approval-1", decision: "approved" });
  });
});
