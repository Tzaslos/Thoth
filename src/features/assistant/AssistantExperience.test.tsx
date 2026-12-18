// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AssistantExperience } from "./AssistantExperience";

const invoke=vi.hoisted(()=>vi.fn());
const startPcmCapture=vi.hoisted(()=>vi.fn());
vi.mock("@tauri-apps/api/core",()=>({invoke}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(()=>Promise.resolve(()=>{}))}));
vi.mock("./audio",()=>({
  buildMonoPcm16Wav:vi.fn(()=>new Uint8Array([1,2,3])),
  resampleTo16k:vi.fn((samples:Float32Array)=>samples),
  startPcmCapture,
  wavToBase64:vi.fn(()=>"d2F2"),
}));

afterEach(()=>{cleanup();invoke.mockReset();});

describe("AssistantExperience",()=>{
  it("loads local models and conversations without opening the microphone",async()=>{
    const getUserMedia=vi.fn();Object.defineProperty(navigator,"mediaDevices",{configurable:true,value:{getUserMedia}});
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [
        {id:"qwen-local",downloaded:true,labels:["coding","tool-calling"],recipe:"flm",effectiveDeployment:"chat"},
        {id:"tool-only",downloaded:true,labels:["tool-calling"],effectiveDeployment:null},
        {id:"chat-transcription-only",downloaded:true,labels:["chat-transcription"],effectiveDeployment:null},
        {id:"transcription",downloaded:true,labels:["transcription"],effectiveDeployment:"transcription"},
        {id:"realtime-only",downloaded:true,labels:["realtime-transcription"],effectiveDeployment:null},
      ];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"qwen-local"}];
      if(command==="assistant_get_messages")return [];
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    expect(await screen.findByRole("option",{name:"qwen-local"})).toBeTruthy();
    const modelSelect = screen.getByRole("combobox",{name:"Assistant model"}) as HTMLSelectElement;
    expect(Array.from(modelSelect.options).map((option)=>option.value)).toEqual(["qwen-local","tool-only","chat-transcription-only","transcription","realtime-only"]);
    expect(Array.from(modelSelect.options).filter((option)=>option.disabled).map((option)=>option.value)).toEqual(["tool-only","chat-transcription-only","transcription","realtime-only"]);
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(screen.getByRole("textbox",{name:"Assistant message"})).toBeTruthy();
  });

  it("sends text only after an explicit send action",async()=>{
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:[],effectiveDeployment:"chat"}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"local-model"}];
      if(command==="assistant_get_messages")return [];
      if(command==="assistant_send_message")return undefined;
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    const input=await screen.findByRole("textbox",{name:"Assistant message"});
    fireEvent.change(input,{target:{value:"What changed today?"}});
    fireEvent.click(screen.getByRole("button",{name:"Send message"}));
    await waitFor(()=>expect(invoke).toHaveBeenCalledWith("assistant_send_message",expect.objectContaining({conversationId:"conversation-1",content:"What changed today?"})));
  });

  it("clearly shows unverified market tools and updates after a successful probe",async()=>{
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"qwen-local",downloaded:true,labels:[],recipe:"flm",effectiveDeployment:"chat"}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"qwen-local"}];
      if(command==="assistant_get_tool_calling_capability")return null;
      if(command==="assistant_test_tool_calling")return {modelId:"qwen-local",toolCallingSupported:true,testedAt:"2026-12-18T00:00:00Z",failureReason:null};
      if(command==="assistant_get_messages")return [];
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    expect(await screen.findByText(/Market-data tools are not verified for this model/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button",{name:"Test tool calling"}));
    await waitFor(()=>expect(screen.getByTestId("tool-capability-status").textContent).toContain("Market-data tools are ready for this model."));
    expect(invoke).toHaveBeenCalledWith("assistant_test_tool_calling",{modelId:"qwen-local"});
  });

  it("captures microphone audio on explicit push-to-talk and sends WAV to Whisper only after release",async()=>{
    const stop=vi.fn(async()=>({samples:Float32Array.from([0.1,0.2]),sampleRate:48_000}));
    startPcmCapture.mockResolvedValue({stop,cancel:vi.fn(async()=>undefined)});
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:[],effectiveDeployment:"chat"}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"local-model"}];
      if(command==="assistant_get_messages")return [];
      if(command==="assistant_transcribe_wav")return "recognized words";
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    const microphone=await screen.findByRole("button",{name:"Push to talk microphone"});
    fireEvent.pointerDown(microphone);
    await waitFor(()=>expect(startPcmCapture).toHaveBeenCalledOnce());
    expect(invoke).not.toHaveBeenCalledWith("assistant_transcribe_wav",expect.anything());
    fireEvent.pointerUp(microphone);
    await waitFor(()=>expect(invoke).toHaveBeenCalledWith("assistant_transcribe_wav",{wavBase64:"d2F2"}));
    expect(await screen.findByDisplayValue("recognized words")).toBeTruthy();
    expect(invoke.mock.calls.some(([command])=>command==="assistant_speak")).toBe(false);
  });

  it("normalizes structured synthesis errors without exposing object strings",async()=>{
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:[],effectiveDeployment:"chat"}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"local-model"}];
      if(command==="assistant_get_messages")return [{messageId:"answer",role:"assistant",content:"Hello",createdAt:"now"}];
      if(command==="assistant_speak")throw {code:"provider_error",message:"Kokoro HTTP 503"};
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    fireEvent.click(await screen.findByRole("button",{name:"Play response"}));
    expect(await screen.findByText("Speech synthesis failed: Kokoro HTTP 503")).toBeTruthy();
    expect(screen.queryByText(/\[object Object\]/)).toBeNull();
  });

  it("reports malformed provider audio as response validation failure",async()=>{
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:[],effectiveDeployment:"chat"}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"local-model"}];
      if(command==="assistant_get_messages")return [{messageId:"answer",role:"assistant",content:"Hello",createdAt:"now"}];
      if(command==="assistant_speak")return {audioBase64:"YWJj",mimeType:"audio/unsupported",provider:"kokoro",volume:1};
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    fireEvent.click(await screen.findByRole("button",{name:"Play response"}));
    expect(await screen.findByText(/Audio response validation failed/)).toBeTruthy();
  });

  it("reports WebView decoding and playback errors separately from synthesis",async()=>{
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:[],effectiveDeployment:"chat"}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"local-model"}];
      if(command==="assistant_get_messages")return [{messageId:"answer",role:"assistant",content:"Hello",createdAt:"now"}];
      if(command==="assistant_speak")return {audioBase64:"YWJj",mimeType:"audio/mpeg",provider:"kokoro",volume:1};
      return null;
    });
    vi.stubGlobal("Audio",class {src="blob:audio";volume=1;play=vi.fn(async()=>{throw new Error("Unable to decode audio data")});pause=vi.fn();removeAttribute=vi.fn();});
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    fireEvent.click(await screen.findByRole("button",{name:"Play response"}));
    expect(await screen.findByText(/Browser audio playback failed: Unable to decode audio data/)).toBeTruthy();
  });
});
