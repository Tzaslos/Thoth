// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AssistantExperience } from "./AssistantExperience";

const invoke=vi.hoisted(()=>vi.fn());
vi.mock("@tauri-apps/api/core",()=>({invoke}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(()=>Promise.resolve(()=>{}))}));

afterEach(()=>{cleanup();invoke.mockReset();});

describe("AssistantExperience",()=>{
  it("loads local models and conversations without opening the microphone",async()=>{
    const getUserMedia=vi.fn();Object.defineProperty(navigator,"mediaDevices",{configurable:true,value:{getUserMedia}});
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:["tool-calling"]}];
      if(command==="assistant_get_settings")return [{key:"assistant_model_id",value:"local-model"}];
      if(command==="assistant_get_messages")return [];
      return null;
    });
    render(<AssistantExperience full visible onExpand={vi.fn()} onClose={vi.fn()}/>);
    expect(await screen.findByRole("option",{name:"local-model"})).toBeTruthy();
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(screen.getByRole("textbox",{name:"Assistant message"})).toBeTruthy();
  });

  it("sends text only after an explicit send action",async()=>{
    invoke.mockImplementation(async(command:string)=>{
      if(command==="assistant_list_conversations")return [{conversationId:"conversation-1",title:"Market question",messageCount:0}];
      if(command==="assistant_get_models")return [{id:"local-model",downloaded:true,labels:[]}];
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
});
