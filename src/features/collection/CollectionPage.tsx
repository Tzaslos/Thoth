import { useCallback, useEffect, useState } from "react";
import { Activity, LoaderCircle, Play, RotateCw } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import type { CollectionStatus } from "../../lib/marketTypes";

export default function CollectionPage() {
  const [status, setStatus] = useState<CollectionStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const refresh = useCallback(async () => {
    try {
      const next = await invoke<CollectionStatus>("get_collection_status");
      setStatus(next);
      setError("");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Collection status is unavailable.");
    }
  }, []);

  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), 5000);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const collect = async () => {
    setBusy(true);
    try {
      await invoke<string>("start_market_collection", { leagueId: null, categoryId: null });
      await refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Collection could not be started.");
    } finally { setBusy(false); }
  };

  const isRunning = status?.jobs.some((job) => job.status === "running") ?? false;
  return <div className="max-w-[900px]">
    <div className="mb-7 flex items-end justify-between gap-4"><div><div className="mb-2 text-[10px] uppercase tracking-[0.16em] text-[#79837c]">Source operations</div><h1 className="m-0 text-[28px] font-medium tracking-[-0.035em] text-paper">Collection</h1><p className="mb-0 mt-2 text-[12px] text-muted">Check source health or run a local market refresh.</p></div><button type="button" onClick={() => void refresh()} aria-label="Refresh collection status" className="grid h-9 w-9 place-items-center rounded-md border border-line text-muted hover:bg-white/[0.035]"><RotateCw size={14} /></button></div>
    <section className="rounded-xl border border-line bg-panel">
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-line px-5 py-4"><div><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">poe.ninja</h2><p className="mb-0 mt-1 text-[10px] text-muted">{status?.source.healthMessage ?? "Public PoE2 market API"}</p></div><span className="rounded-md border border-line px-2.5 py-1.5 text-[10px] capitalize text-[#aab5ab]">{status?.source.healthStatus ?? "Loading"}</span></div>
      <div className="flex flex-wrap items-center justify-between gap-4 px-5 py-4"><div className="text-[10px] text-[#89928b]">Last success: <span className="text-[#c1c9c2]">{status?.source.lastSuccessfulCollection ?? "Never"}</span><br /><span className="inline-block pt-1">Last attempt: <span className="text-[#c1c9c2]">{status?.source.lastAttemptedCollection ?? "Never"}</span></span></div><button type="button" onClick={() => void collect()} disabled={busy || isRunning || status?.source.enabled === false} className="flex h-9 items-center gap-2 rounded-md border border-moss/25 bg-moss/10 px-3 text-[10px] font-medium text-moss disabled:opacity-50">{busy || isRunning ? <LoaderCircle size={13} className="animate-spin" /> : <Play size={13} />}Collect now</button></div>
      {error && <p role="alert" className="m-0 border-t border-line px-5 py-3 text-[10px] text-rose-200">{error}</p>}
    </section>
    <section className="mt-4 rounded-xl border border-line bg-panel"><div className="border-b border-line px-5 py-4"><h2 className="m-0 text-[12px] font-medium text-[#d7ddd8]">Recent collection jobs</h2></div>{status?.jobs.length ? <div className="divide-y divide-line">{status.jobs.slice(0, 6).map((job) => <div key={job.jobId} className="flex flex-wrap items-center justify-between gap-2 px-5 py-3 text-[10px]"><span className="text-[#c4ccc5]">{job.leagueId ?? "League discovery"}</span><span className="font-mono text-[#858e87]">{job.startedAt}</span><span className="capitalize text-[#aab5ab]">{job.status}</span><span className="text-[#858e87]">{job.recordsStored} stored</span></div>)}</div> : <div className="flex min-h-24 items-center justify-center gap-2 text-[10px] text-muted"><Activity size={13} />No collection runs yet</div>}</section>
    <p className="mb-0 mt-3 text-[10px] leading-relaxed text-[#737c75]">Configure leagues, categories and scheduling in Settings. The standalone <code className="text-[#aab5ab]">thoth-service</code> process can collect when the desktop is closed.</p>
  </div>;
}
