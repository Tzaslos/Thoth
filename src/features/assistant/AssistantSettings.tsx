import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { blobToMonoPcm16Wav } from "./audio";
import { normalizeUiError } from "./errors";

type Setting = { key: string; value: string };
type Model = { id: string; downloaded: boolean; labels: string[]; recipe?: string | null; explicitDeployment?: string | null; inferredDeployment?: string | null; effectiveDeployment?: string | null; capabilities?: string[]; supportedBackends: string[]; maxContextWindow?: number | null; contextLength?: number | null; components: unknown[]; checkpointStatus?: unknown; recipeOptions: Record<string, unknown> };
type Capability = { modelId: string; taskType: string; testStatus?: "passed" | "failed" | null; testedAt?: string | null; failureClassification?: string | null; failureMessage?: string | null; failureReason?: string | null; toolCallingSupported?: boolean };
type ModelDetails = { model: Model; effectiveOptions: Record<string, unknown> | null; detailSupported: boolean; optionsSupported: boolean; runtimeOptionsError?: string | null };
type TtsTest = { capability: Capability; audioBase64: string | null; mimeType: string | null };

function supports(model: Model, task: "chat" | "tool_calling" | "transcription" | "tts") {
  if (task === "chat") return model.effectiveDeployment === "chat";
  if (task === "tool_calling") return model.effectiveDeployment === "chat" && model.capabilities?.some((label) => label.toLowerCase() === "tool-calling") === true;
  if (task === "transcription") return model.effectiveDeployment === "transcription";
  return model.effectiveDeployment === "tts";
}

function modelBackend(model: Model, options: Record<string, unknown> | null) {
  const candidate = options?.effective ?? options?.options ?? model.recipeOptions;
  if (!candidate || typeof candidate !== "object" || Array.isArray(candidate)) return { backend: "Not reported", device: "Not reported" };
  const data = candidate as Record<string, unknown>;
  const backend = [data.backend, data.llamacpp_backend, data.flm_backend, data.whispercpp_backend].find((value) => typeof value === "string");
  const device = [data.device, data.llamacpp_device, data.flm_device, data.whispercpp_device, data.device_type, data.target].find((value) => typeof value === "string");
  return { backend: typeof backend === "string" ? backend : "Not reported", device: typeof device === "string" ? device : "Not reported" };
}

export default function AssistantSettings() {
  const [settings, setSettings] = useState<Setting[]>([]);
  const [models, setModels] = useState<Model[]>([]);
  const [details, setDetails] = useState<Record<string, ModelDetails>>({});
  const [capabilities, setCapabilities] = useState<Record<string, Capability | null>>({});
  const [health, setHealth] = useState<Record<string, unknown> | null>(null);
  const [remoteHealth, setRemoteHealth] = useState<Record<string, unknown> | null>(null);
  const [message, setMessage] = useState("");
  const [busyTask, setBusyTask] = useState("");
  const [lemonadeKey, setLemonadeKey] = useState("");
  const [remoteCredential, setRemoteCredential] = useState("");
  const [elevenKey, setElevenKey] = useState("");
  const [microphones, setMicrophones] = useState<MediaDeviceInfo[]>([]);
  const [microphoneId, setMicrophoneId] = useState(() => localStorage.getItem("thoth-assistant-microphone") ?? "");
  const transcriptionFile = useRef<HTMLInputElement>(null);

  useEffect(() => {
    void invoke<Setting[]>("assistant_get_settings").then((rows) => setSettings(rows)).catch((reason: unknown) => setMessage(String(reason)));
    void refreshModels();
    if (navigator.mediaDevices?.enumerateDevices) void navigator.mediaDevices.enumerateDevices().then((devices) => setMicrophones(devices.filter((device) => device.kind === "audioinput"))).catch(() => {});
  }, []);

  const value = (key: string, fallback = "") => settings.find((row) => row.key === key)?.value ?? fallback;
  const downloaded = useMemo(() => models.filter((model) => model.downloaded), [models]);
  const selected = { chat: value("assistant_model_id"), transcription: value("assistant_whisper_model_id"), tts: value("assistant_kokoro_model_id", "kokoro-v1") };
  const candidates = (task: "chat" | "transcription" | "tts") => downloaded.filter((model) => supports(model, task));

  async function refreshModels() {
    setBusyTask("refresh");
    try {
      const rows = await invoke<Model[]>("assistant_refresh_models");
      setModels(rows);
      setMessage(`Discovered ${rows.length} ${value("assistant_ai_connection_mode", "local") === "remote" ? "remote host" : "Lemonade"} models; ${rows.filter((model) => model.downloaded).length} downloaded.`);
    } catch (reason) { setMessage(`Model discovery failed: ${String(reason)}`); }
    finally { setBusyTask(""); }
  }

  async function save(key: string, next: string) {
    try {
      await invoke("assistant_update_setting", { key, value: next });
      setSettings((current) => current.some((row) => row.key === key) ? current.map((row) => row.key === key ? { ...row, value: next } : row) : [...current, { key, value: next }]);
      setMessage("Assistant preference saved locally.");
    } catch (reason) { setMessage(String(reason)); }
  }

  async function selectModel(task: "chat" | "transcription" | "tts", modelId: string) {
    const key = task === "chat" ? "assistant_model_id" : task === "transcription" ? "assistant_whisper_model_id" : "assistant_kokoro_model_id";
    await save(key, modelId);
  }

  async function loadModelDiagnostics(modelId: string, task: string) {
    if (!modelId) return;
    const [modelDetails, capability] = await Promise.all([
      invoke<ModelDetails>("assistant_get_model_details", { modelId }).catch(() => null),
      invoke<Capability>("assistant_get_model_task_capability", { modelId, taskType: task }).catch(() => null),
    ]);
    if (modelDetails) setDetails((current) => ({ ...current, [modelId]: modelDetails }));
    setCapabilities((current) => ({ ...current, [`${modelId}:${task}`]: capability }));
  }

  useEffect(() => { for (const [task, modelId] of Object.entries(selected)) void loadModelDiagnostics(modelId, task === "chat" ? "tool_calling" : task); }, [selected.chat, selected.transcription, selected.tts]);

  async function testTools() {
    const modelId = selected.chat;
    if (!modelId) return;
    setBusyTask("chat");
    try {
      const result = await invoke<Capability>("assistant_test_tool_calling", { modelId });
      setCapabilities((current) => ({ ...current, [`${modelId}:tool_calling`]: { ...result, testStatus: result.toolCallingSupported ? "passed" : "failed", taskType: "tool_calling" } }));
      setMessage(result.toolCallingSupported ? "Tool-calling test passed for the selected reasoning model." : `Tool-calling test failed: ${result.failureReason ?? "the model did not return a valid function call"}`);
    } catch (reason) { setMessage(`Tool-calling test failed: ${String(reason)}`); }
    finally { setBusyTask(""); }
  }

  async function testTranscription(file: File) {
    const modelId = selected.transcription;
    if (!modelId) return;
    setBusyTask("transcription");
    try {
      const wavBase64 = await blobToMonoPcm16Wav(file);
      if (wavBase64.length > 1_000_000) throw new Error("Choose a recording of 15 seconds or less.");
      const result = await invoke<Capability>("assistant_test_transcription", { modelId, wavBase64 });
      setCapabilities((current) => ({ ...current, [`${modelId}:transcription`]: result }));
      setMessage(result.testStatus === "passed" ? "Transcription test passed for the selected recognition model." : `Transcription test failed: ${result.failureMessage ?? "provider error"}`);
    } catch (reason) { setMessage(`Transcription test failed: ${String(reason)}`); }
    finally { setBusyTask(""); if (transcriptionFile.current) transcriptionFile.current.value = ""; }
  }

  async function testTts() {
    const modelId = selected.tts;
    if (!modelId) return;
    setBusyTask("tts");
    let result: TtsTest;
    try { result = await invoke<TtsTest>("assistant_test_tts", { modelId }); }
    catch (reason) { setMessage(`Speech synthesis failed: ${normalizeUiError(reason)}`); setBusyTask(""); return; }
    setCapabilities((current) => ({ ...current, [`${modelId}:tts`]: result.capability }));
    if (!result.audioBase64 || !result.mimeType) {
      setMessage(`Speech synthesis failed (${result.capability.failureClassification ?? "provider error"}): ${normalizeUiError(result.capability.failureMessage, "No audio returned.")}`);
      setBusyTask("");
      return;
    }
    let audio: HTMLAudioElement;
    try {
      if (!["audio/wav", "audio/mpeg"].includes(result.mimeType)) throw new Error("Provider returned an unsupported audio format.");
      const binary = atob(result.audioBase64);
      if (!binary.length || binary.length > 20 * 1024 * 1024) throw new Error("Provider returned empty or oversized audio data.");
      if (result.mimeType === "audio/wav" && (binary.length < 44 || binary.slice(0, 4) !== "RIFF" || binary.slice(8, 12) !== "WAVE")) throw new Error("Provider WAV response has an invalid RIFF/WAVE header.");
      audio = new Audio(`data:${result.mimeType};base64,${result.audioBase64}`);
    } catch (reason) { setMessage(`Audio response validation failed: ${normalizeUiError(reason)}`); setBusyTask(""); return; }
    try { await audio.play(); setMessage("Text-to-speech test returned playable audio from the selected local model."); }
    catch (reason) { setMessage(`Browser audio playback failed: ${normalizeUiError(reason)}`); }
    finally { setBusyTask(""); }
  }

  const field = (key: string, label: string, type = "text", fallback = "") => <label key={key} className="grid gap-1.5 text-[11px] text-paper"><span>{label}</span><input type={type} value={value(key, fallback)} onChange={(event) => setSettings((current) => current.map((row) => row.key === key ? { ...row, value: event.target.value } : row))} onBlur={(event) => void save(key, event.target.value)} className="h-9 rounded-md border border-line bg-subdued px-3 text-[11px] text-paper outline-none" /></label>;
  const toggle = (key: string, label: string) => <label key={key} className="flex items-center gap-2 text-[11px] text-paper"><input type="checkbox" checked={value(key) === "true"} onChange={(event) => void save(key, String(event.target.checked))} />{label}</label>;

  const modelCard = (task: "chat" | "transcription" | "tts", title: string, taskType: "tool_calling" | "transcription" | "tts") => {
    const modelId = selected[task];
    const model = models.find((entry) => entry.id === modelId);
    const diagnostic = details[modelId];
    const capability = capabilities[`${modelId}:${taskType}`];
    const runtime = diagnostic ? modelBackend(diagnostic.model, diagnostic.effectiveOptions) : { backend: "Loading…", device: "Loading…" };
    const optionsSource = diagnostic?.optionsSupported ? "Lemonade effective runtime options" : diagnostic ? "Per-model options endpoint unavailable" : "Loading runtime options…";
    return <section key={task} className="min-w-0 space-y-3 rounded-lg border border-line bg-ink p-4" aria-label={`${title} model settings`}>
      <div><h4 className="m-0 text-[12px] font-medium text-paper">{title}</h4><p className="mb-0 mt-1 text-[10px] text-muted">Independent model choice. Tests run only when you select a test action.</p></div>
      <label className="grid min-w-0 gap-1.5 text-[11px] text-paper">Model<select aria-label={title} title={modelId || undefined} value={modelId} onChange={(event) => void selectModel(task, event.target.value)} className="h-9 w-full min-w-0 max-w-full truncate rounded-md border border-line bg-subdued px-3 text-[11px] text-paper"><option value="">Select a downloaded model</option><optgroup label="Models advertising this capability">{candidates(task).map((entry) => <option key={entry.id} value={entry.id}>{entry.id}</option>)}</optgroup><optgroup label="Other downloaded models (not eligible)">{downloaded.filter((entry) => !supports(entry, task)).map((entry) => <option key={entry.id} value={entry.id} disabled>{entry.id} · missing {task === "chat" ? "chat" : task === "transcription" ? "transcription" : "tts"} label</option>)}</optgroup></select></label>
      {!candidates(task).length && <p className="text-[10px] text-warning">{model ? "The saved model is downloaded but does not advertise this capability." : downloaded.length ? "Downloaded models are listed below, but none advertise this capability." : "No downloaded models currently advertise this capability."}</p>}
      <div className="grid grid-cols-2 gap-2 text-[10px] text-muted"><span>Download: <b className={model?.downloaded ? "text-moss" : "text-warning"}>{model?.downloaded ? "Downloaded" : "Unavailable"}</b></span><span>Recipe: <b className="text-paper">{model?.recipe ?? "Unknown"}</b></span><span>Backend: <b className="text-paper">{runtime.backend}</b></span><span>Device: <b className="text-paper">{runtime.device}</b></span><span className="col-span-2">Explicit deployment: <b className="text-paper">{model?.explicitDeployment ?? "None advertised"}</b></span><span className="col-span-2">Inferred deployment from recipe: <b className="text-paper">{model?.inferredDeployment ?? "None"}</b></span><span className="col-span-2">Effective deployment: <b className="text-paper">{model?.effectiveDeployment ?? "Unknown"}</b></span><span className="col-span-2">Advertised capabilities: <b className="text-paper">{model?.capabilities?.join(", ") || "None reported"}</b></span><span className="col-span-2">Supported backends: <b className="text-paper">{model?.supportedBackends?.join(", ") || "Not reported"}</b></span><span className="col-span-2">Labels: <b className="text-paper">{model?.labels.join(", ") || "None reported"}</b></span><span className="col-span-2">Max context / current context: <b className="text-paper">{model?.maxContextWindow ?? "Not reported"} / {model?.contextLength ?? "Not reported"}</b></span></div>
      <p className="m-0 text-[9px] text-muted">Runtime source: {optionsSource}{diagnostic?.runtimeOptionsError ? ` (${diagnostic.runtimeOptionsError})` : ""}{diagnostic?.model.checkpointStatus ? ` · checkpoint ${JSON.stringify(diagnostic.model.checkpointStatus)}` : ""}</p>
      <p className="m-0 text-[9px] text-muted">Individual model endpoint: {diagnostic ? diagnostic.detailSupported ? "available" : "not supported by this Lemonade server" : "checking"}</p>
      <p className="m-0 text-[10px] text-muted">Eligible: {model && supports(model, taskType === "tool_calling" ? "tool_calling" : task) ? "Yes" : "No"} · Runtime test: {capability?.testStatus === "passed" ? "Passed" : capability?.testStatus === "failed" ? "Failed" : "Not tested"}{capability?.testedAt ? ` · ${capability.testedAt}` : ""}</p>
      {capability?.failureClassification && <p className="m-0 text-[10px] text-danger">Last failure ({capability.failureClassification}): {capability.failureMessage}</p>}
      {task === "chat" && <><button type="button" disabled={!modelId || busyTask !== "" || !model || !supports(model, "tool_calling")} onClick={() => void testTools()} className="rounded border border-line px-3 py-2 text-[10px] text-paper disabled:opacity-50">{busyTask === "chat" ? "Testing…" : "Test tool calling"}</button>{model && !supports(model, "tool_calling") && <p className="m-0 text-[10px] text-muted">This test needs a model labeled both chat and tool-calling.</p>}</>}
      {task === "transcription" && <><input ref={transcriptionFile} type="file" accept="audio/*,.wav" className="hidden" aria-label="Recording for transcription test" onChange={(event) => { const file = event.target.files?.[0]; if (file) void testTranscription(file); }} /><button type="button" disabled={!modelId || busyTask !== ""} onClick={() => transcriptionFile.current?.click()} className="rounded border border-line px-3 py-2 text-[10px] text-paper disabled:opacity-50">{busyTask === "transcription" ? "Testing…" : "Choose short recording and test"}</button></>}
      {task === "tts" && <button type="button" disabled={!modelId || busyTask !== ""} onClick={() => void testTts()} className="rounded border border-line px-3 py-2 text-[10px] text-paper disabled:opacity-50">{busyTask === "tts" ? "Testing…" : value("assistant_ai_connection_mode", "local") === "remote" ? "Test remote speech" : "Test local speech"}</button>}
    </section>;
  };

  return <section className="mb-3 rounded-xl border border-line bg-panel">
    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-5 py-4"><div><h1 className="m-0 text-[16px] font-medium text-paper">AI Settings</h1><p className="mb-0 mt-1 text-[10px] text-muted">Choose Local or Remote AI and configure independent models for chat, transcription, and speech.</p></div><button type="button" disabled={busyTask !== ""} onClick={() => void refreshModels()} className="rounded border border-line px-3 py-2 text-[10px] text-paper disabled:opacity-50">{busyTask === "refresh" ? "Refreshing…" : "Refresh Models"}</button></div>
    <div className="space-y-4 px-5 py-5">
      <section className="space-y-3 rounded-lg border border-line p-4" aria-label="Remote AI connection">
        <div><h3 className="m-0 text-[11px] font-medium text-moss">AI connection mode</h3><p className="mb-0 mt-1 text-[10px] text-muted">Local AI uses Lemonade on this device. Remote AI connects directly to your configured THOTH host over verified HTTPS and works without a local Lemonade installation. Chat does not silently fall back to another model or service.</p></div>
        <label className="grid max-w-sm gap-1.5 text-[11px] text-[#c5cdc6]">Connection mode<select aria-label="AI connection mode" value={value("assistant_ai_connection_mode", "local")} onChange={(event) => void save("assistant_ai_connection_mode", event.target.value)} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper"><option value="local">Local Lemonade</option><option value="remote">Remote THOTH AI Host</option><option value="disabled">Disabled</option></select></label>
        {value("assistant_ai_connection_mode", "local") === "remote" && <div className="grid gap-3 md:grid-cols-2">
          <label className="grid gap-1.5 text-[11px] text-[#c5cdc6]">HTTPS host endpoint<input aria-label="Remote AI host endpoint" placeholder="https://minisforum.example.ts.net" value={value("assistant_remote_ai_endpoint")} onChange={(event) => setSettings((current) => current.map((row) => row.key === "assistant_remote_ai_endpoint" ? { ...row, value: event.target.value } : row))} onBlur={(event) => void save("assistant_remote_ai_endpoint", event.target.value)} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper" /></label>
          <label className="grid gap-1.5 text-[11px] text-[#c5cdc6]">Registered client ID<input aria-label="Remote AI client ID" value={value("assistant_remote_ai_client_id")} onChange={(event) => setSettings((current) => current.map((row) => row.key === "assistant_remote_ai_client_id" ? { ...row, value: event.target.value } : row))} onBlur={(event) => void save("assistant_remote_ai_client_id", event.target.value)} className="h-9 rounded-md border border-line bg-[#121513] px-3 text-[11px] text-paper" /></label>
          <label className="flex min-w-0 items-center gap-2 text-[11px] text-[#c5cdc6] md:col-span-2"><input aria-label="Remote AI client credential" type="password" autoComplete="new-password" value={remoteCredential} placeholder={value("assistant_remote_ai_credential_configured") === "true" ? "Credential is stored securely" : "Client credential"} onChange={(event) => setRemoteCredential(event.target.value)} className="h-9 min-w-0 flex-1 rounded border border-line bg-[#121513] px-2" /><button type="button" disabled={!remoteCredential} onClick={() => void invoke("assistant_store_secret", { account: "remote_gateway_credential", secret: remoteCredential }).then(() => { setRemoteCredential(""); setMessage("Remote host credential stored in Windows Credential Manager."); }).catch((error) => setMessage(String(error)))} className="rounded border border-line px-3 py-2 disabled:opacity-50">Store</button><button type="button" onClick={() => void invoke("assistant_remove_secret", { account: "remote_gateway_credential" }).then(() => setMessage("Remote host credential removed from Windows Credential Manager."))} className="rounded border border-line px-3 py-2">Remove</button></label>
          <div className="flex flex-wrap items-center gap-3 md:col-span-2"><button type="button" onClick={() => void invoke<Record<string, unknown>>("assistant_test_connection").then((result) => { setRemoteHealth({ ...result, connection: "connected" }); setMessage("Remote AI host connection verified."); }).catch((error) => { const message = normalizeUiError(error); setRemoteHealth({ connection: "failed", diagnostic: message }); setMessage(`Remote host connection failed: ${message}`); })} className="rounded border border-line px-3 py-2 text-[10px] text-paper">Test remote connection</button><span className="text-[10px] text-muted">{value("assistant_remote_ai_credential_configured") === "true" ? "Credential stored securely" : "Credential not configured"}</span></div>
          {remoteHealth && <p role="status" className={`m-0 rounded border p-2 text-[10px] ${remoteHealth.connection === "connected" ? "border-moss/30 text-moss" : "border-danger/40 text-danger"}`}>{remoteHealth.connection === "connected" ? `Connected · ${String(remoteHealth.status ?? "host available")}${remoteHealth.serverVersion ? ` · gateway ${String(remoteHealth.serverVersion)}` : ""}` : `Connection failed · ${String(remoteHealth.diagnostic ?? "Check the host URL, TLS certificate, client credentials, host availability, and permissions.")}`}</p>}
          <p className="m-0 rounded border border-amber-800/40 bg-amber-950/20 p-2 text-[10px] text-amber-100 md:col-span-2">Remote speech recognition sends the selected microphone recording to the configured private host for transcription. The host does not store the recording or conversation. ElevenLabs remains a separate cloud service and requires its own explicit consent.</p>
        </div>}
      </section>
      <div className="grid gap-3 xl:grid-cols-3">{modelCard("chat", "Reasoning model", "tool_calling")}{modelCard("transcription", "Speech recognition model", "transcription")}{modelCard("tts", "Speech generation model", "tts")}</div>
      <div className="grid gap-4 md:grid-cols-2"><section className="space-y-3 rounded-lg border border-line p-4"><h3 className="m-0 text-[11px] font-medium text-moss">Lemonade connection</h3><label className="grid gap-1.5 text-[11px] text-paper">Endpoint<input value={value("assistant_lemonade_endpoint", "http://127.0.0.1:13305")} onChange={(event) => setSettings((current) => current.map((row) => row.key === "assistant_lemonade_endpoint" ? { ...row, value: event.target.value } : row))} onBlur={(event) => void save("assistant_lemonade_endpoint", event.target.value)} className="h-9 rounded-md border border-line bg-subdued px-3 text-[11px] text-paper" /></label><button type="button" onClick={() => void invoke<Record<string, unknown>>("assistant_test_connection").then(setHealth).catch((error) => setMessage(`Connection test failed: ${String(error)}`))} className="rounded border border-line px-3 py-2 text-[10px] text-paper">Test connection</button>{health && <p role="status" className="text-[10px] text-muted">Lemonade {String(health.serverVersion ?? "version unknown")} · {String(health.status ?? "status unknown")} · loaded model {String(health.loadedModel ?? "none")}</p>}{field("assistant_temperature", "Temperature", "number", "0.2")}{field("assistant_max_response_tokens", "Maximum response tokens", "number", "1200")}{field("assistant_context_limit", "Context character limit", "number", "16000")}{field("assistant_input_language", "Recognition language", "text", "auto")}{field("assistant_recording_limit_seconds", "Maximum recording seconds", "number", "120")}<label className="grid gap-1.5 text-[11px] text-paper">Microphone (permission requested only when recording starts)<select aria-label="Microphone device" value={microphoneId} onChange={(event) => { setMicrophoneId(event.target.value); localStorage.setItem("thoth-assistant-microphone", event.target.value); }} className="h-9 rounded-md border border-line bg-subdued px-3 text-[11px] text-paper"><option value="">System default</option>{microphones.map((device, index) => <option key={device.deviceId || index} value={device.deviceId}>{device.label || `Microphone ${index + 1}`}</option>)}</select></label></section>
      <section className="space-y-3 rounded-lg border border-line p-4"><h3 className="m-0 text-[11px] font-medium text-moss">Text-to-speech and privacy</h3><label className="grid gap-1.5 text-[11px] text-paper">Speech provider<select value={value("assistant_tts_provider", "auto")} onChange={(event) => void save("assistant_tts_provider", event.target.value)} className="h-9 rounded-md border border-line bg-subdued px-3 text-[11px] text-paper"><option value="auto">Automatic</option><option value="kokoro">Local model</option><option value="elevenlabs">ElevenLabs cloud</option></select></label>{field("assistant_elevenlabs_voice_id", "ElevenLabs voice ID")}{field("assistant_elevenlabs_model_id", "ElevenLabs model", "text", "eleven_multilingual_v2")}{field("assistant_kokoro_voice", "Local speech voice", "text", "af_heart")}{field("assistant_speaking_speed", "Speaking speed", "number", "1.0")}{field("assistant_playback_volume", "Playback volume", "number", "0.8")}{toggle("assistant_auto_fallback", "Use local speech when ElevenLabs fails")}{toggle("assistant_kokoro_enabled", "Enable local speech")}
        <div className="rounded border border-warning/40 bg-warning/10 p-2 text-[10px] text-warning">When enabled, ElevenLabs receives only the selected response text for speech synthesis. Microphone audio and conversation history are never sent to ElevenLabs.</div>{toggle("assistant_elevenlabs_consent", "I consent to sending response text to ElevenLabs for speech")}{toggle("assistant_elevenlabs_enabled", "Enable ElevenLabs cloud speech")}
        <label className="flex items-center gap-2 text-[11px] text-paper"><input type="password" autoComplete="new-password" value={lemonadeKey} placeholder="Optional Lemonade API key" onChange={(event) => setLemonadeKey(event.target.value)} className="h-9 min-w-0 flex-1 rounded border border-line bg-subdued px-2" /><button onClick={() => void invoke("assistant_store_secret", { account: "lemonade_api_key", secret: lemonadeKey }).then(() => { setLemonadeKey(""); setMessage("Lemonade credential stored securely."); }).catch((error) => setMessage(String(error)))} className="rounded border border-line px-2 py-2">Store</button><button onClick={() => void invoke("assistant_remove_secret", { account: "lemonade_api_key" }).then(() => setMessage("Lemonade credential removed from Windows Credential Manager."))} className="rounded border border-line px-2 py-2">Remove</button></label>
        <label className="flex items-center gap-2 text-[11px] text-paper"><input type="password" autoComplete="new-password" value={elevenKey} placeholder="ElevenLabs API key" onChange={(event) => setElevenKey(event.target.value)} className="h-9 min-w-0 flex-1 rounded border border-line bg-subdued px-2" /><button onClick={() => void invoke("assistant_store_secret", { account: "elevenlabs_api_key", secret: elevenKey }).then(() => { setElevenKey(""); setMessage("ElevenLabs credential stored securely."); }).catch((error) => setMessage(String(error)))} className="rounded border border-line px-2 py-2">Store</button><button onClick={() => void invoke("assistant_remove_secret", { account: "elevenlabs_api_key" }).then(() => setMessage("ElevenLabs credential removed from Windows Credential Manager."))} className="rounded border border-line px-2 py-2">Remove</button></label></section></div>
      <section className="space-y-3 rounded-lg border border-line p-4"><h3 className="m-0 text-[11px] font-medium text-moss">Local history</h3><div className="flex flex-wrap gap-4">{toggle("assistant_history_enabled", "Save conversations on this device")}{toggle("assistant_audio_retention", "Retain push-to-talk recordings after transcription (off by default)")}</div>{field("assistant_retention_days", "Conversation retention days", "number", "365")}<button onClick={() => { if (window.confirm("Clear all assistant conversations and retained recordings? This cannot be undone.")) void invoke("assistant_clear_history").then(() => setMessage("Conversation history and retained audio cleared.")); }} className="rounded border border-danger/50 px-3 py-2 text-[10px] text-danger">Clear conversation history</button></section>
      {message && <p role="alert" aria-live="polite" className="text-[10px] text-muted">{message}</p>}
    </div>
  </section>;
}
