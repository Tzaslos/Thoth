import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight, Bot, Mic, Square, Volume2, X } from "lucide-react";
import { buildMonoPcm16Wav, resampleTo16k, startPcmCapture, wavToBase64, type PcmCaptureSession } from "./audio";
import { normalizeUiError } from "./errors";

type Message = { messageId: string; role: string; content: string; toolName?: string | null; toolDataJson?: string | null; createdAt: string };
type Conversation = { conversationId: string; title: string; messageCount: number };
type Model = { id: string; downloaded: boolean; labels: string[]; recipe?: string | null; effectiveDeployment?: string | null; supportedBackends: string[]; maxContextWindow?: number | null; contextLength?: number | null; components: unknown[]; checkpointStatus?: unknown; recipeOptions: Record<string, unknown> };
type ToolCallingCapability = { modelId: string; toolCallingSupported: boolean; testedAt?: string | null; failureReason?: string | null };
type AssistantEvent = { requestId: string; conversationId: string; event: string; content?: string; toolName?: string; description?: string; status?: string; result?: unknown; observedAt?: number; qualityStatus?: string };

const isChatModel = (model: Model) => model.downloaded && model.effectiveDeployment === "chat";

export function AssistantExperience({ full, visible, onExpand, onClose }: { full: boolean; visible:boolean; onExpand: () => void; onClose: () => void }) {
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [conversationId, setConversationId] = useState("");
  const [messages, setMessages] = useState<Message[]>([]);
  const [models, setModels] = useState<Model[]>([]);
  const [model, setModel] = useState("");
  const [toolCapability, setToolCapability] = useState<ToolCallingCapability | null>(null);
  const [toolCapabilityLoaded, setToolCapabilityLoaded] = useState(false);
  const [testingTools, setTestingTools] = useState(false);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState(false);
  const [recordingSeconds,setRecordingSeconds]=useState(0);
  const [recordingLimit,setRecordingLimit]=useState(120);
  const [transcript, setTranscript] = useState("");
  const [error, setError] = useState("");
  const [activated,setActivated]=useState(false);
  const requestId = useRef("");
  const pcmCapture = useRef<PcmCaptureSession | null>(null);
  const captureToken = useRef(0);
  const recordingStarted=useRef(0);
  const audio = useRef<HTMLAudioElement | null>(null);
  const speechRequest=useRef("");
  const [speaking,setSpeaking]=useState(false);
  const [activeTool,setActiveTool]=useState("");
  const [connectionMode,setConnectionMode]=useState<"local"|"remote"|"disabled">("local");

  useEffect(() => {
    if(!visible)return;
    setActivated(true);
    let mounted = true;
    void Promise.all([invoke<Conversation[]>("assistant_list_conversations"), invoke<Model[]>("assistant_get_models"), invoke<{key:string;value:string}[]>("assistant_get_settings")]).then(([rows, available, settings]) => {
      if (!mounted) return;
      setConversations(rows); setModels(available.filter((item) => item.downloaded));
      setConnectionMode((settings.find((entry) => entry.key === "assistant_ai_connection_mode")?.value ?? "local") as "local"|"remote"|"disabled");
      const selected = settings.find((entry) => entry.key === "assistant_model_id")?.value ?? available.find(isChatModel)?.id ?? "";
      const maxDuration=Number(settings.find((entry)=>entry.key==="assistant_recording_limit_seconds")?.value??"120");if(Number.isFinite(maxDuration))setRecordingLimit(Math.min(300,Math.max(5,maxDuration)));
      setModel(selected);
      if (rows[0]) setConversationId(rows[0].conversationId);
      else void invoke<string>("assistant_new_conversation").then(async (id) => { if(mounted) { setConversationId(id);setConversations(await invoke<Conversation[]>("assistant_list_conversations")); } });
    }).catch((reason: unknown) => setError(normalizeUiError(reason)));
    return () => { mounted = false; };
  }, [visible]);

  useEffect(() => {
    if (!activated || !model) return;
    let current = true;
    setToolCapability(null);
    setToolCapabilityLoaded(false);
    void invoke<ToolCallingCapability | null>("assistant_get_tool_calling_capability", { modelId: model })
      .then((capability) => { if (current) { setToolCapability(capability); setToolCapabilityLoaded(true); } })
      .catch(() => { if (current) { setToolCapability(null); setToolCapabilityLoaded(true); } });
    return () => { current = false; };
  }, [activated, model]);

  useEffect(()=>{if(!recording)return;const timer=window.setInterval(()=>setRecordingSeconds(Math.floor((Date.now()-recordingStarted.current)/1000)),250);return()=>window.clearInterval(timer);},[recording]);

  useEffect(() => {
    if (!conversationId) return;
    void invoke<Message[]>("assistant_get_messages", { conversationId }).then(setMessages).catch((reason: unknown) => setError(normalizeUiError(reason)));
  }, [conversationId]);

  useEffect(() => {
    if(!activated)return;
    let unlisten: (() => void) | undefined;
    void listen<AssistantEvent>("thoth:assistant", ({ payload }) => {
      if (payload.requestId !== requestId.current) return;
      if (payload.event === "text_delta") setMessages((current) => {
        const last = current.at(-1);
        if (last?.role === "assistant" && last.messageId === "streaming") return [...current.slice(0, -1), { ...last, content: last.content + (payload.content ?? "") }];
        return [...current, { messageId: "streaming", role: "assistant", content: payload.content ?? "", createdAt: new Date().toISOString() }];
      });
      if (payload.event === "tool_started") setActiveTool(payload.description??`Reading ${payload.toolName??"local market data"}…`);
      if (payload.event === "tool_result") {setActiveTool("");setMessages((current) => [...current, { messageId: crypto.randomUUID(), role: "tool", content: `${payload.toolName}: ${payload.status}`, toolName: payload.toolName, toolDataJson: JSON.stringify(payload.result), createdAt: new Date().toISOString() }]);}
      if (payload.event === "completed") { setBusy(false); void invoke<Message[]>("assistant_get_messages", { conversationId: payload.conversationId }).then(setMessages); }
      if (payload.event === "error") { setError(payload.content ?? "Assistant request failed."); setBusy(false); }
    }).then((dispose) => { unlisten = dispose; });
    return () => unlisten?.();
  }, [activated]);

  const refreshConversations = async () => setConversations(await invoke<Conversation[]>("assistant_list_conversations"));
  const submitCapturedSamples = async (samples: Float32Array, sampleRate: number) => {
    try {
      const normalized = resampleTo16k(samples, sampleRate);
      const wavBase64 = wavToBase64(buildMonoPcm16Wav(normalized));
      const recognized = await invoke<string>("assistant_transcribe_wav", { wavBase64 });
      setTranscript(recognized);
      setText(recognized);
      setError("");
    } catch (reason) {
      setError(`Transcription failed: ${normalizeUiError(reason, "Whisper did not return a transcription.")}`);
    }
  };
  async function finishRecording() {
    const session = pcmCapture.current;
    if (!session) {
      captureToken.current += 1;
      setRecording(false);
      return;
    }
    pcmCapture.current = null;
    captureToken.current += 1;
    setRecording(false);
    try {
      const result = await session.stop();
      await submitCapturedSamples(result.samples, result.sampleRate);
    } catch (reason) {
      setError(`Microphone capture failed: ${normalizeUiError(reason)}`);
    }
  }
  const testToolCalling = async () => {
    if (!model || !toolCapabilityLoaded || testingTools) return;
    setTestingTools(true);
    try {
      const capability = await invoke<ToolCallingCapability>("assistant_test_tool_calling", { modelId: model });
      if (capability.modelId === model) setToolCapability(capability);
    } catch (reason) {
      setError(`Tool-calling test failed: ${normalizeUiError(reason)}`);
    } finally {
      setTestingTools(false);
    }
  };
  const newConversation = async () => { const id = await invoke<string>("assistant_new_conversation"); setConversationId(id); setMessages([]); await refreshConversations(); };
  const send = async (value = text) => {
    if (!value.trim() || !conversationId || busy) return;
    if(speechRequest.current){void invoke("assistant_stop_speech",{requestId:speechRequest.current}).catch(()=>false);speechRequest.current="";}if(speaking)audio.current?.pause();setSpeaking(false);
    const id = crypto.randomUUID(); requestId.current = id; setError(""); setBusy(true); setText("");
    setMessages((current) => [...current, { messageId: crypto.randomUUID(), role: "user", content: value.trim(), createdAt: new Date().toISOString() }]);
    try { await invoke("assistant_send_message", { requestId: id, conversationId, content: value.trim() }); await refreshConversations(); }
    catch (reason) { setError(normalizeUiError(reason)); setBusy(false); }
  };
  const stop = async () => { if (requestId.current) await invoke("assistant_cancel", { requestId: requestId.current }).catch(() => false); setBusy(false); };
  const beginRecording = async () => {
    const token = ++captureToken.current;
    try {
      const deviceId=localStorage.getItem("thoth-assistant-microphone")??"";
      let session: PcmCaptureSession | null = null;
      session = await startPcmCapture({
        deviceId: deviceId || undefined,
        maxDurationMs: recordingLimit * 1000,
        onDurationLimit: (result) => {
          if (pcmCapture.current !== session) return;
          pcmCapture.current = null;
          setRecording(false);
          void submitCapturedSamples(result.samples, result.sampleRate);
        },
      });
      if (captureToken.current !== token) { await session.cancel(); return; }
      pcmCapture.current = session;
      recordingStarted.current=Date.now();
      setRecordingSeconds(0);
      setRecording(true);
      setTranscript("");
      setError("");
    } catch (reason) {
      if (captureToken.current === token) setError(`Microphone permission or recording failed: ${normalizeUiError(reason)}`);
    }
  };
  const cancelRecording = () => {
    captureToken.current += 1;
    const session = pcmCapture.current;
    pcmCapture.current = null;
    if (session) void session.cancel();
    setRecording(false);
    setTranscript("");
    setRecordingSeconds(0);
  };
  const speak = async (responseText: string) => {
    if (speechRequest.current) await invoke("assistant_stop_speech",{requestId:speechRequest.current}).catch(()=>false);
    audio.current?.pause();
    const id = crypto.randomUUID();
    speechRequest.current=id;
    setSpeaking(true);
    let result: {audioBase64:string;mimeType:string;provider:string;volume:number};
    try {
      result = await invoke<{audioBase64:string;mimeType:string;provider:string;volume:number}>("assistant_speak", { requestId:id, text:responseText });
      speechRequest.current="";
    } catch (reason) {
      speechRequest.current="";
      setSpeaking(false);
      setError(`Speech synthesis failed: ${normalizeUiError(reason, "The speech provider could not synthesize audio.")}`);
      return;
    }
    let audioBytes: Uint8Array;
    try {
      if (!result.audioBase64 || !["audio/wav", "audio/mpeg"].includes(result.mimeType)) throw new Error("Provider returned an unsupported or empty audio response.");
      const binary = atob(result.audioBase64);
      if (!binary.length || binary.length > 20 * 1024 * 1024) throw new Error("Provider returned empty or oversized audio data.");
      audioBytes = Uint8Array.from(binary, (character) => character.charCodeAt(0));
      if (result.mimeType === "audio/wav" && (binary.length < 44 || binary.slice(0, 4) !== "RIFF" || binary.slice(8, 12) !== "WAVE")) throw new Error("Provider WAV response has an invalid RIFF/WAVE header.");
    } catch (reason) {
      setSpeaking(false);
      setError(`Audio response validation failed: ${normalizeUiError(reason)}`);
      return;
    }
    const audioBuffer = new ArrayBuffer(audioBytes.length);
    new Uint8Array(audioBuffer).set(audioBytes);
    const element = new Audio(URL.createObjectURL(new Blob([audioBuffer], { type: result.mimeType })));
    element.volume=result.volume;
    audio.current=element;
    element.onended=()=>{setSpeaking(false);URL.revokeObjectURL(element.src);};
    element.onerror=()=>{setSpeaking(false);URL.revokeObjectURL(element.src);setError(`Browser audio playback failed: ${normalizeUiError(element.error?.message, "The browser could not decode or play the audio response.")}`);};
    try { await element.play(); }
    catch (reason) {
      setSpeaking(false);
      URL.revokeObjectURL(element.src);
      setError(`Browser audio playback failed: ${normalizeUiError(reason, "The browser could not decode or play the audio response.")}`);
    }
  };
  const stopSpeech=()=>{if(speechRequest.current)void invoke("assistant_stop_speech",{requestId:speechRequest.current}).catch(()=>false);speechRequest.current="";if(audio.current){audio.current.onended=null;audio.current.onerror=null;audio.current.pause();if(audio.current.src.startsWith("blob:"))URL.revokeObjectURL(audio.current.src);audio.current.removeAttribute("src");audio.current.currentTime=0;}setSpeaking(false);};
  const exportConversation=async()=>{try{const rows=await invoke<Message[]>("assistant_get_messages",{conversationId});const blob=new Blob([JSON.stringify({conversation:conversations.find((item)=>item.conversationId===conversationId),messages:rows},null,2)],{type:"application/json"});const anchor=document.createElement("a");anchor.href=URL.createObjectURL(blob);anchor.download="thoth-assistant-conversation.json";anchor.click();URL.revokeObjectURL(anchor.href);}catch(reason){setError(`Export failed: ${normalizeUiError(reason)}`);}};
  const renameConversation=async()=>{if(!conversationId)return;const current=conversations.find((item)=>item.conversationId===conversationId);const title=window.prompt("Conversation name",current?.title??"");if(title===null||!title.trim())return;try{await invoke("assistant_rename_conversation",{conversationId,title:title.trim()});await refreshConversations();}catch(reason){setError(`Rename failed: ${normalizeUiError(reason)}`);}};
  useEffect(()=>()=>{captureToken.current+=1;const session=pcmCapture.current;pcmCapture.current=null;if(session)void session.cancel();stopSpeech();},[]);
  const deleteConversation=async()=>{if(!conversationId||!window.confirm("Delete this conversation and its messages? This cannot be undone."))return;await invoke("assistant_delete_conversation",{conversationId});setConversationId("");setMessages([]);await refreshConversations();};
  const start = async () => { if (model) await invoke("assistant_update_setting", { key:"assistant_model_id", value:model }); await newConversation(); };

  return <section aria-label="THOTH Assistant" className={!visible?"hidden":full ? "fixed inset-y-[76px] left-[248px] right-0 z-20 flex flex-col overflow-hidden bg-ink px-9 pb-8 pt-7" : "fixed bottom-5 right-5 z-30 flex h-[min(680px,80vh)] w-[min(440px,calc(100vw-24px))] flex-col overflow-hidden rounded-2xl border border-line bg-[#151a17] shadow-2xl"}>
    <header className="flex items-center gap-3 border-b border-line px-4 py-3"><span className="grid h-9 w-9 place-items-center rounded-xl bg-moss/10 text-moss"><Bot size={18}/></span><div className="min-w-0 flex-1"><div className="text-sm font-medium text-paper">THOTH Assistant</div><div className="text-[10px] text-muted">{connectionMode === "remote" ? "Remote private AI · Tailscale HTTPS" : connectionMode === "disabled" ? "AI connection disabled" : "Local market intelligence"}</div></div><select aria-label="Assistant model" value={model} onChange={(e)=>{setModel(e.target.value);void invoke("assistant_update_setting",{key:"assistant_model_id",value:e.target.value}).catch((reason)=>setError(normalizeUiError(reason)));}} className="max-w-[150px] rounded border border-line bg-[#101411] px-2 py-1 text-[10px] text-paper"><optgroup label="Models with effective chat deployment">{models.filter(isChatModel).map((item)=><option key={item.id} value={item.id}>{item.id}</option>)}</optgroup><optgroup label="Other downloaded models (chat deployment unavailable)">{models.filter((item)=>!isChatModel(item)).map((item)=><option key={item.id} value={item.id} disabled>{item.id} · chat deployment required</option>)}</optgroup></select><button title="New conversation" onClick={start} className="rounded border border-line px-2 py-1 text-xs text-paper">New</button>{!full&&<button aria-label="Expand assistant" onClick={onExpand} className="text-muted"><ArrowUpRight size={16}/></button>}{!full&&<button aria-label="Close assistant" onClick={onClose} className="text-muted"><X size={16}/></button>}</header>
    <div data-testid="tool-capability-status" aria-live="polite" className={`flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2 text-[10px] ${toolCapability?.toolCallingSupported ? "border-moss/20 bg-moss/[0.04] text-moss" : "border-amber-800/30 bg-amber-950/10 text-amber-100"}`}>
      <span>{!toolCapabilityLoaded ? "Checking saved tool-calling compatibility…" : toolCapability?.toolCallingSupported ? "Market-data tools are ready for this model." : toolCapability ? "This model did not pass the tool-calling test. Chat remains text-only; market facts will not be guessed." : "Market-data tools are not verified for this model. Test tool calling to enable local market lookups."}</span>
      {toolCapabilityLoaded && !toolCapability?.toolCallingSupported && <button type="button" onClick={()=>void testToolCalling()} disabled={testingTools||!model} className="rounded border border-current/30 px-2 py-1 disabled:opacity-60">{testingTools?"Testing tool calling…":"Test tool calling"}</button>}
    </div>
    <div className="flex items-center gap-2 border-b border-line px-4 py-2"><select aria-label="Conversation history" value={conversationId} onChange={(e)=>setConversationId(e.target.value)} className="min-w-0 flex-1 bg-transparent text-xs text-paper"><option value="">Select conversation</option>{conversations.map((row)=><option key={row.conversationId} value={row.conversationId}>{row.title}</option>)}</select><button onClick={()=>void renameConversation()} disabled={!conversationId} className="text-[10px] text-muted disabled:opacity-40">Rename</button><button onClick={()=>void exportConversation()} disabled={!conversationId} className="text-[10px] text-muted disabled:opacity-40">Export</button><button onClick={()=>void deleteConversation()} disabled={!conversationId} className="text-[10px] text-muted disabled:opacity-40">Delete</button><button onClick={()=>{if(window.confirm("Clear all saved assistant conversations and retained recordings?"))void invoke("assistant_clear_history").then(()=>{setConversations([]);setMessages([]);return newConversation();});}} className="text-[10px] text-muted">Clear all</button></div>
    <div className="flex-1 space-y-3 overflow-y-auto p-4" aria-live="polite">{messages.map((message)=><article key={message.messageId} className={`rounded-xl p-3 text-xs leading-relaxed ${message.role==="user"?"ml-8 bg-moss/10 text-paper":"mr-3 border border-line bg-[#101411] text-[#d3dbd4]"}`}><div className="mb-1 text-[9px] uppercase tracking-wider text-muted">{message.role==="tool"?`Retrieved result · ${message.toolName}`:message.role==="assistant"?"THOTH assistant":"You"}</div>{message.role==="tool"?<ToolResultCard serialized={message.toolDataJson} fallback={message.content}/>:message.content}{message.role==="assistant"&&message.messageId!=="streaming"&&<button aria-label="Play response" onClick={()=>void speak(message.content)} className="ml-2 inline-flex text-moss"><Volume2 size={14}/></button>}</article>)}{activeTool&&<div className="rounded-lg border border-moss/20 bg-moss/5 p-3 text-[10px] text-moss">{activeTool}</div>}{busy&&!activeTool&&<div className="text-xs text-muted">Thinking with the selected {connectionMode === "remote" ? "remote" : "local"} model…</div>}</div>
    {error&&<div role="alert" className="mx-4 mb-2 rounded border border-rose-900/50 bg-rose-950/20 p-2 text-[10px] text-rose-200">{error}</div>}
    {transcript&&<div className="mx-4 mb-2 rounded border border-moss/20 bg-moss/5 p-2 text-[10px] text-muted">Transcription preview — edit before sending.</div>}
    <div className="border-t border-line p-3"><div className="flex items-end gap-2"><button title={recording?"Recording — release to transcribe":"Push to talk"} aria-label="Push to talk microphone" onPointerDown={(event)=>{event.preventDefault();if(!recording)void beginRecording();}} onPointerUp={finishRecording} onPointerLeave={recording?finishRecording:undefined} onKeyDown={(event)=>{if(event.key==="Escape"&&recording){event.preventDefault();cancelRecording();}else if((event.key===" "||event.key==="Enter")&&!recording){event.preventDefault();void beginRecording();}}} onKeyUp={(event)=>{if(event.key===" "||event.key==="Enter")finishRecording();}} onContextMenu={(event)=>event.preventDefault()} onDoubleClick={cancelRecording} className={`grid h-9 w-9 shrink-0 place-items-center rounded-lg border ${recording?"animate-pulse border-rose-400 bg-rose-500/20 text-rose-200":"border-line text-muted"}`}><Mic size={16}/></button><textarea aria-label="Assistant message" value={text} onChange={(e)=>setText(e.target.value)} onKeyDown={(e)=>{if(e.key==="Enter"&&!e.shiftKey){e.preventDefault();void send();}}} placeholder={recording?"Recording… release the microphone button to transcribe":"Ask about locally collected market data…"} className="max-h-28 min-h-9 flex-1 resize-y rounded-lg border border-line bg-[#101411] px-3 py-2 text-xs text-paper outline-none"/><button aria-label={busy?"Stop generation":"Send message"} onClick={()=>busy?void stop():void send()} className="grid h-9 w-9 place-items-center rounded-lg bg-moss text-[#101411]">{busy?<Square size={14}/>:<ArrowUpRight size={16}/>}</button></div>{recording&&<div className="mt-2 flex items-center justify-between text-[10px] text-rose-200"><span>● Microphone is recording · {recordingSeconds}s / {recordingLimit}s.{connectionMode === "remote" ? " Audio will be sent over Tailscale HTTPS to the configured host for transcription." : " Release to transcribe."}</span><button onClick={cancelRecording}>Cancel</button></div>}</div>
    {speaking&&<button onClick={stopSpeech} className="fixed bottom-5 left-[270px] z-50 inline-flex items-center gap-2 rounded-lg border border-line bg-panel px-3 py-2 text-xs text-paper"><Square size={12}/>Stop speech</button>}
  </section>;
}

function ToolResultCard({serialized,fallback}:{serialized:string|null|undefined;fallback:string}){
  let result:Record<string,unknown>={};try{result=JSON.parse(serialized??"{}") as Record<string,unknown>;}catch{/* show original result below */}
  const data=result.data;
  return <div className="rounded-lg border border-moss/20 bg-moss/[0.04] p-2"><div className="mb-1 flex flex-wrap gap-2 text-[9px] uppercase tracking-wider text-moss"><span>THOTH retrieved data</span>{typeof result.qualityStatus==="string"&&<span>· {result.qualityStatus}</span>}{typeof result.observedAt==="number"&&<span>· observed {new Date(result.observedAt*1000).toLocaleString()}</span>}</div>{typeof result.summary==="string"&&<p className="my-1 text-[10px] text-paper">{result.summary}</p>}<details><summary className="cursor-pointer text-[9px] text-muted">Show structured result</summary><pre className="max-h-40 overflow-auto whitespace-pre-wrap text-[10px]">{JSON.stringify(data??result??fallback,null,2)}</pre></details></div>;
}
