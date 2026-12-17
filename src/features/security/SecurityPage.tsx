import { useCallback, useEffect, useState } from "react";
import { Check, KeyRound, RefreshCw, Shield, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";

type Permission = { permission: string; allowed: boolean };
type Client = {
  clientId: string; displayName: string; clientType: "stdio" | "http"; enabled: boolean;
  registeredAt: string; lastConnectedAt: string | null; permissions: Permission[];
  credentialStatus: string; poeNinjaRefreshApproved: boolean;
  credentialExpiresAt: string | null;
};
type Approval = {
  approvalId: string; clientId: string; transport: string; sourceId: string; operation: string;
  leagueId: string; categoryIds: string[]; status: string; requestedAt: string; expiresAt: string;
};
type Audit = {
  auditId: number; clientId: string | null; transport: string; operation: string;
  sourceId: string | null; leagueId: string | null; decision: string; approvalId: string | null;
  httpStatus: number | null; durationMs: number | null; failureClassification: string | null; recordedAt: string;
};
type Setting = { key: string; value: string };

const permissionNames = [
  ["market.read", "Current market data"],
  ["market.history.read", "Price and currency history"],
  ["market.analytics.read", "Market analytics"],
  ["market.refresh", "Request market refreshes"],
  ["sources.read", "Data source status"],
  ["collection.status.read", "Collection status"],
] as const;
const panel = "rounded-xl border border-line bg-panel";
const button = "rounded-md border border-line px-3 py-2 text-[10px] text-[#c9d2ca] hover:bg-white/[0.04] disabled:opacity-40";

export default function SecurityPage({ section }: { section: "clients" | "network" }) {
  const [clients, setClients] = useState<Client[]>([]);
  const [approvals, setApprovals] = useState<Approval[]>([]);
  const [audit, setAudit] = useState<Audit[]>([]);
  const [mode, setMode] = useState("disabled");
  const [retentionDays, setRetentionDays] = useState("90");
  const [name, setName] = useState("");
  const [clientType, setClientType] = useState<"stdio" | "http">("stdio");
  const [credentialExpiryDays, setCredentialExpiryDays] = useState("90");
  const [newToken, setNewToken] = useState<string | null>(null);
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async () => {
    const [nextClients, nextApprovals, nextAudit, settings] = await Promise.all([
      invoke<Client[]>("list_mcp_clients"), invoke<Approval[]>("get_network_approvals"),
      invoke<Audit[]>("get_network_audit"), invoke<Setting[]>("get_settings"),
    ]);
    setClients(nextClients); setApprovals(nextApprovals); setAudit(nextAudit);
    setMode(settings.find((setting) => setting.key === "ai_network_mode")?.value ?? "disabled");
    setRetentionDays(settings.find((setting) => setting.key === "security_audit_retention_days")?.value ?? "90");
  }, []);

  useEffect(() => { void refresh().catch((error) => setMessage(String(error))); }, [refresh]);

  const run = async (action: () => Promise<unknown>, success: string) => {
    setBusy(true); setMessage("");
    try { await action(); await refresh(); setMessage(success); }
    catch (error) { setMessage(String(error)); }
    finally { setBusy(false); }
  };

  const createClient = () => run(async () => {
    await invoke<Client>("register_mcp_client", { displayName: name, clientType }); setName("");
  }, "MCP client registered with no permissions.");

  const generateCredential = (clientId: string, rotate: boolean) => run(async () => {
    const token = await invoke<string>(rotate ? "rotate_mcp_credential" : "issue_mcp_credential", { clientId, expiresInDays: credentialExpiryDays === "never" ? null : Number(credentialExpiryDays) });
    setNewToken(token);
  }, rotate ? "Credential rotated. Copy the new token now." : "Credential created. Copy the token now.");

  const title = section === "clients" ? "MCP Management" : "Permissions and Network Access";
  return <div className="max-w-[1080px]">
    <div className="mb-7 flex items-end justify-between gap-4">
      <div>
        <div className="mb-2 flex items-center gap-2 text-[10px] uppercase tracking-[0.16em] text-[#79837c]"><span className="h-px w-5 bg-moss/70" />Security controls</div>
        <h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">{title}</h1>
        <p className="mb-0 mt-2 text-[12px] text-muted">Local database permissions are separate from AI initiated internet access.</p>
      </div>
      <button className={button} onClick={() => void refresh()}><span className="flex items-center gap-2"><RefreshCw size={12} />Refresh</span></button>
    </div>

    {message && <div role="status" className="mb-4 rounded-md border border-line bg-panel px-4 py-3 text-[11px] text-[#cbd5cc]">{message}</div>}
    {newToken && <section className={`${panel} mb-4 border-moss/40 p-5`}>
      <div className="flex items-start justify-between gap-4"><div><h2 className="m-0 text-[13px] text-paper">New bearer token</h2><p className="mb-3 mt-1 text-[10px] text-[#aeb8b0]">This secret is shown once. Store it in your MCP host now.</p><code className="block break-all rounded-md border border-line bg-[#101311] p-3 text-[11px] text-moss">{newToken}</code></div><button className={button} onClick={() => setNewToken(null)} aria-label="Dismiss token"><X size={14} /></button></div>
    </section>}

    {section === "clients" ? <>
      <section className={`${panel} mb-4 p-5`}>
        <h2 className="m-0 text-[13px] font-medium text-paper">Register a client</h2>
        <p className="mb-4 mt-1 text-[10px] text-muted">New clients start with no permissions or source grants.</p>
        <div className="flex flex-wrap gap-2">
          <input aria-label="Client display name" value={name} onChange={(event) => setName(event.target.value)} placeholder="Client display name" className="h-9 min-w-[220px] flex-1 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper focus:outline-none" />
          <select aria-label="Client transport" value={clientType} onChange={(event) => setClientType(event.target.value as "stdio" | "http")} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper"><option value="stdio">stdio</option><option value="http">Streamable HTTP</option></select>
          <button disabled={busy || !name.trim()} className={button} onClick={() => void createClient()}>Register client</button>
        </div>
      </section>
      <section className={`${panel} mb-4 flex flex-wrap items-center justify-between gap-4 px-5 py-4`}>
        <div><h2 className="m-0 text-[12px] font-medium text-paper">HTTP credential expiration</h2><p className="mb-0 mt-1 text-[10px] text-muted">Applied to the next credential created or rotated.</p></div>
        <select aria-label="HTTP credential expiration" value={credentialExpiryDays} onChange={(event) => setCredentialExpiryDays(event.target.value)} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper"><option value="30">30 days</option><option value="90">90 days</option><option value="365">1 year</option><option value="never">No expiration</option></select>
      </section>
      <div className="space-y-3">{clients.length === 0 && <p className="rounded-xl border border-dashed border-line p-8 text-center text-[11px] text-muted">No MCP clients are registered.</p>}
        {clients.map((client) => <ClientCard key={client.clientId} client={client} busy={busy} onAction={run} onCredential={generateCredential} />)}
      </div>
    </> : <>
      <section className={`${panel} mb-4`}>
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[13px] font-medium text-paper">Global AI network policy</h2><p className="mb-0 mt-1 text-[10px] text-muted">This only controls MCP initiated external requests. Scheduled collection follows its own settings.</p></div>
        <div className="grid gap-3 px-5 py-5 sm:grid-cols-3">
          {([["disabled", "Disabled", "Reject all AI initiated internet requests."], ["ask", "Ask", "Queue each unapproved refresh for desktop approval."], ["approved_sources", "Approved sources", "Allow only per client source and operation grants."]] as const).map(([value, label, description]) => <button key={value} onClick={() => void run(() => invoke("set_ai_network_mode", { mode: value }), `${label} mode saved.`)} className={`rounded-lg border p-4 text-left ${mode === value ? "border-moss/60 bg-moss/[0.08]" : "border-line bg-[#121513]"}`}><span className="text-[11px] font-medium text-paper">{label}</span><span className="mt-2 block text-[10px] leading-relaxed text-muted">{description}</span></button>)}
        </div>
      </section>
      <section className={`${panel} mb-4`}>
        <div className="grid gap-4 px-5 py-4 sm:grid-cols-[1fr_auto] sm:items-center"><div><h2 className="m-0 text-[13px] font-medium text-paper">Audit retention</h2><p className="mb-0 mt-1 text-[10px] text-muted">Events older than this are removed when THOTH starts. Choose 7 to 3650 days.</p></div><div className="flex items-center gap-2"><input aria-label="Audit retention days" type="number" min="7" max="3650" value={retentionDays} onChange={(event) => setRetentionDays(event.target.value)} className="h-9 w-24 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper"/><button className={button} disabled={busy || Number(retentionDays) < 7 || Number(retentionDays) > 3650} onClick={() => void run(() => invoke("update_setting", { key: "security_audit_retention_days", value: retentionDays }), "Audit retention saved. It takes effect at next startup.")}>Save</button></div></div>
      </section>
      <section className={`${panel} mb-4`}>
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[13px] font-medium text-paper">Approved source and operation</h2><p className="mb-0 mt-1 text-[10px] text-muted">The only supported external source is poe.ninja market refresh through THOTH's fixed API routes.</p></div>
        <div className="divide-y divide-line">{clients.map((client) => <div key={client.clientId} className="flex flex-wrap items-center justify-between gap-3 px-5 py-4"><div><div className="text-[11px] text-paper">{client.displayName}</div><div className="mt-1 font-mono text-[9px] text-muted">{client.clientId} · poe_ninja / market_refresh</div></div><label className="flex items-center gap-2 text-[10px] text-[#b7c1b9]"><input type="checkbox" checked={client.poeNinjaRefreshApproved} onChange={(event) => void run(() => invoke("set_mcp_source_grant", { clientId: client.clientId, allowed: event.target.checked }), "Source grant updated.")} />Allow refresh</label></div>)}</div>
      </section>
      <section className={`${panel} mb-4`}>
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[13px] font-medium text-paper">Approval queue and history</h2></div>
        {approvals.length === 0 ? <p className="px-5 py-5 text-[10px] text-muted">No network approval requests.</p> : <div className="divide-y divide-line">{approvals.map((approval) => <div key={approval.approvalId} className="flex flex-wrap items-center justify-between gap-3 px-5 py-4"><div><div className="text-[11px] text-paper">{approval.status} · {approval.sourceId} / {approval.operation}</div><div className="mt-1 text-[10px] text-muted">{approval.leagueId}{approval.categoryIds.length ? ` · ${approval.categoryIds.join(", ")}` : " · all enabled categories"} · {approval.clientId}</div><div className="mt-1 text-[9px] text-muted">Expires {approval.expiresAt}</div></div>{approval.status === "pending" && <div className="flex gap-2"><button aria-label="Approve network request" className={button} onClick={() => void run(() => invoke("decide_network_approval", { approvalId: approval.approvalId, decision: "approved" }), "Approval granted. Client must retry with the approval ID.")}><Check size={12} /></button><button aria-label="Reject network request" className={button} onClick={() => void run(() => invoke("decide_network_approval", { approvalId: approval.approvalId, decision: "rejected" }), "Request rejected.")}><X size={12} /></button><button className={button} onClick={() => void run(() => invoke("decide_network_approval", { approvalId: approval.approvalId, decision: "cancelled" }), "Request cancelled.")}>Cancel</button></div>}</div>)}</div>}
      </section>
      <section className={panel}>
        <div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[13px] font-medium text-paper">Security and network activity</h2><p className="mb-0 mt-1 text-[10px] text-muted">Most recent 200 records; credentials and request secrets are never included.</p></div>
        <div className="max-h-[420px] overflow-auto">{audit.map((event) => <div key={event.auditId} className="grid grid-cols-[1fr_auto] gap-3 border-b border-line px-5 py-3 last:border-0"><div><div className="text-[10px] text-[#d1d8d2]">{event.operation} · {event.decision}</div><div className="mt-1 text-[9px] text-muted">{event.clientId ?? "system"} · {event.transport}{event.failureClassification ? ` · ${event.failureClassification}` : ""}</div></div><time className="text-[9px] text-muted">{event.recordedAt}</time></div>)}{audit.length === 0 && <p className="px-5 py-5 text-[10px] text-muted">No security events recorded.</p>}</div>
      </section>
    </>}
  </div>;
}

function ClientCard({ client, busy, onAction, onCredential }: {
  client: Client; busy: boolean;
  onAction: (action: () => Promise<unknown>, message: string) => Promise<void>;
  onCredential: (clientId: string, rotate: boolean) => Promise<void>;
}) {
  return <section className={`${panel} overflow-hidden`}>
    <div className="flex flex-wrap items-start justify-between gap-3 border-b border-line px-5 py-4">
      <div><div className="flex items-center gap-2 text-[12px] font-medium text-paper"><Shield size={14} className="text-moss" />{client.displayName}<span className="rounded border border-line px-1.5 py-0.5 text-[8px] uppercase text-muted">{client.clientType}</span></div><div className="mt-1 font-mono text-[9px] text-muted">{client.clientId}</div><div className="mt-1 text-[9px] text-muted">Registered {client.registeredAt} · Last connection {client.lastConnectedAt ?? "never"}</div></div>
      <div className="flex flex-wrap gap-2"><button disabled={busy} className={button} onClick={() => void onAction(() => invoke("set_mcp_client_enabled", { clientId: client.clientId, enabled: !client.enabled }), client.enabled ? "Client disabled." : "Client enabled.")}>{client.enabled ? "Disable" : "Enable"}</button>{client.clientType === "http" && <><button disabled={busy} className={button} onClick={() => void onCredential(client.clientId, client.credentialStatus === "active")}>{client.credentialStatus === "active" ? <span className="flex items-center gap-1"><RefreshCw size={11} />Rotate token</span> : <span className="flex items-center gap-1"><KeyRound size={11} />Create token</span>}</button>{client.credentialStatus === "active" && <button disabled={busy} className={button} onClick={() => void onAction(() => invoke("revoke_mcp_credentials", { clientId: client.clientId }), "Credentials revoked.")}>Revoke</button>}</>}</div>
    </div>
    <div className="grid gap-4 p-5 lg:grid-cols-2"><div><div className="mb-2 text-[9px] font-medium uppercase tracking-[0.12em] text-muted">Local data permissions</div><div className="space-y-2">{permissionNames.map(([id, label]) => { const entry = client.permissions.find((item) => item.permission === id); return <label key={id} className="flex items-center justify-between gap-3 text-[10px] text-[#c0c9c1]"><span>{label}</span><input type="checkbox" checked={entry?.allowed ?? false} disabled={busy || !client.enabled} onChange={(event) => void onAction(() => invoke("set_mcp_client_permission", { clientId: client.clientId, permission: id, allowed: event.target.checked }), "Client permission updated.")} /></label>; })}</div></div>
      <div className="rounded-lg border border-line bg-[#121513] p-4"><div className="text-[10px] font-medium text-[#d3dbd4]">Credential status: {client.credentialStatus}</div>{client.credentialExpiresAt && <div className="mt-1 text-[9px] text-muted">Expires {client.credentialExpiresAt}</div>}<p className="mb-0 mt-2 text-[9px] leading-relaxed text-muted">HTTP bearer secrets are stored in Windows Credential Manager. SQLite retains only SHA-256 hashes. stdio uses <code>THOTH_MCP_CLIENT_ID</code> and the local Windows user configuration.</p></div>
    </div>
  </section>;
}
