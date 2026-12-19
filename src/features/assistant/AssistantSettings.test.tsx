// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import AssistantSettings from "./AssistantSettings";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("./audio", () => ({ blobToMonoPcm16Wav: vi.fn(async () => "d2F2") }));

const model = (id: string, labels: string[], downloaded = true, effectiveDeployment: string | null = "chat") => { const explicitDeployment = labels.find((label) => ["chat", "transcription", "tts"].includes(label)) ?? null; const recipe = effectiveDeployment === "chat" ? "flm" : effectiveDeployment === "transcription" ? "whispercpp" : effectiveDeployment === "tts" ? "kokoro" : "unknown-recipe"; return { id, downloaded, labels, recipe, explicitDeployment, inferredDeployment: explicitDeployment ? null : effectiveDeployment, effectiveDeployment, capabilities: labels.filter((label) => !["chat", "transcription", "tts"].includes(label)), supportedBackends: ["CPU"], maxContextWindow: 8192, contextLength: 4096, components: [], recipeOptions: {} }; };
const settings = [
  { key: "assistant_model_id", value: "chat-one" },
  { key: "assistant_whisper_model_id", value: "speech-one" },
  { key: "assistant_kokoro_model_id", value: "tts-one" },
];

afterEach(() => { cleanup(); invoke.mockReset(); vi.unstubAllGlobals(); });

describe("AssistantSettings model selection", () => {
  it("discovers by advertised task, refreshes on demand, and saves each model independently", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "assistant_get_settings") return settings;
      if (command === "assistant_refresh_models" || command === "assistant_get_models") return [model("chat-one", ["chat"]), model("chat-two", ["chat"]), model("speech-one", ["transcription"], true, "transcription"), model("tts-one", ["tts"], true, "tts"), model("not-downloaded", ["chat"], false), model("embed-only", ["embeddings"], true, null)];
      if (command === "assistant_get_model_details") return { model: model("chat-one", ["chat"]), effectiveOptions: { effective: { backend: "CPU", device: "cpu" } }, detailSupported: true, optionsSupported: true };
      if (command === "assistant_get_model_task_capability") return { modelId: "chat-one", taskType: "tool_calling", testStatus: null };
      return null;
    });
    render(<AssistantSettings />);
    const reasoning = await screen.findByRole("combobox", { name: "Reasoning model" });
    expect(screen.getByRole("option", { name: "chat-one" })).toBeTruthy();
    expect(screen.queryByRole("option", { name: "not-downloaded" })).toBeNull();
    expect(screen.queryByRole("option", { name: "embed-only" })).toBeNull();
    fireEvent.change(reasoning, { target: { value: "chat-two" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_update_setting", { key: "assistant_model_id", value: "chat-two" }));
    fireEvent.click(screen.getByRole("button", { name: "Refresh Models" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_refresh_models"));
    expect((screen.getByRole("combobox", { name: "Speech recognition model" }) as HTMLSelectElement).value).toBe("speech-one");
    expect((screen.getByRole("combobox", { name: "Speech generation model" }) as HTMLSelectElement).value).toBe("tts-one");
  });

  it("uses Rust effective deployment and capability metadata for task filtering", async () => {
    const models = [
      model("chat-tool", ["chat", "tool-calling"]),
      model("tool-only", ["tool-calling"], true, "chat"),
      model("chat-transcription-only", ["chat-transcription"], true, "chat"),
      model("transcription", ["transcription"], true, "transcription"),
      model("realtime-only", ["realtime-transcription"], true, "chat"),
      model("tts", ["tts"], true, "tts"),
    ];
    invoke.mockImplementation(async (command: string) => {
      if (command === "assistant_get_settings") return settings.map((item) => item.key === "assistant_model_id" ? { ...item, value: "chat-tool" } : item);
      if (command === "assistant_refresh_models" || command === "assistant_get_models") return models;
      if (command === "assistant_get_model_details") return { model: models[0], effectiveOptions: null, detailSupported: false, optionsSupported: false };
      if (command === "assistant_get_model_task_capability") return { modelId: "chat-tool", taskType: "tool_calling", testStatus: null };
      return null;
    });
    render(<AssistantSettings />);
    const chat = await screen.findByRole("combobox", { name: "Reasoning model" }) as HTMLSelectElement;
    const transcription = screen.getByRole("combobox", { name: "Speech recognition model" }) as HTMLSelectElement;
    const tts = screen.getByRole("combobox", { name: "Speech generation model" }) as HTMLSelectElement;
    const optionValues = (select: HTMLSelectElement) => Array.from(select.options).filter((option) => !option.disabled).map((option) => option.value);
    expect(optionValues(chat)).toEqual(["", "chat-tool", "tool-only", "chat-transcription-only", "realtime-only"]);
    expect(optionValues(transcription)).toEqual(["", "transcription"]);
    expect(optionValues(tts)).toEqual(["", "tts"]);
    expect(Array.from(transcription.options).find((option) => option.value === "chat-transcription-only")?.disabled).toBe(true);
    expect(screen.getByRole("button", { name: "Test tool calling" }).hasAttribute("disabled")).toBe(false);
  });

  it("runs transcription and local speech tests only after explicit user actions", async () => {
    const models = [model("chat-one", ["chat"]), model("speech-one", ["transcription"], true, "transcription"), model("tts-one", ["tts"], true, "tts")];
    invoke.mockImplementation(async (command: string) => {
      if (command === "assistant_get_settings") return settings;
      if (command === "assistant_refresh_models") return models;
      if (command === "assistant_get_model_details") return { model: models[0], effectiveOptions: null, detailSupported: false, optionsSupported: false };
      if (command === "assistant_get_model_task_capability") return { modelId: "speech-one", taskType: "transcription", testStatus: null };
      if (command === "assistant_test_transcription") return { modelId: "speech-one", taskType: "transcription", testStatus: "passed" };
      if (command === "assistant_test_tts") return { capability: { modelId: "tts-one", taskType: "tts", testStatus: "passed" }, audioBase64: "d2F2", mimeType: "audio/wav" };
      return null;
    });
    vi.stubGlobal("Audio", class { play = vi.fn(async () => undefined); constructor(_url: string) {} });
    render(<AssistantSettings />);
    await screen.findByRole("combobox", { name: "Speech recognition model" });
    const file = new File(["audio"], "sample.wav", { type: "audio/wav" });
    fireEvent.change(screen.getByLabelText("Recording for transcription test"), { target: { files: [file] } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_test_transcription", { modelId: "speech-one", wavBase64: "d2F2" }));
    fireEvent.click(screen.getByRole("button", { name: "Test local speech" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_test_tts", { modelId: "tts-one" }));
  });

  it("allows explicit provider switching without changing the independent local speech model", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "assistant_get_settings") return settings;
      if (command === "assistant_refresh_models") return [model("chat-one", ["chat"]), model("speech-one", ["transcription"], true, "transcription"), model("tts-one", ["tts"], true, "tts")];
      if (command === "assistant_get_model_details") return { model: model("chat-one", ["chat"]), effectiveOptions: null, detailSupported: false, optionsSupported: false };
      if (command === "assistant_get_model_task_capability") return null;
      return null;
    });
    render(<AssistantSettings />);
    await screen.findByRole("combobox", { name: "Speech generation model" });
    fireEvent.change(screen.getByRole("combobox", { name: "Speech provider" }), { target: { value: "elevenlabs" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_update_setting", { key: "assistant_tts_provider", value: "elevenlabs" }));
    expect((screen.getByRole("combobox", { name: "Speech generation model" }) as HTMLSelectElement).value).toBe("tts-one");
  });

  it("keeps Qwen visible using its inferred FLM deployment and shows runtime eligibility", async () => {
    const qwen = model("Qwen3-Coder-30B-A3B-Instruct-GGUF", ["coding", "tool-calling"]);
    invoke.mockImplementation(async (command: string) => {
      if (command === "assistant_get_settings") return settings.map((item) => item.key === "assistant_model_id" ? { ...item, value: qwen.id } : item);
      if (command === "assistant_refresh_models" || command === "assistant_get_models") return [qwen];
      if (command === "assistant_get_model_details") return { model: qwen, effectiveOptions: null, detailSupported: false, optionsSupported: false };
      if (command === "assistant_get_model_task_capability") return { modelId: qwen.id, taskType: "tool_calling", testStatus: null };
      return null;
    });
    render(<AssistantSettings />);
    const select = await screen.findByRole("combobox", { name: "Reasoning model" }) as HTMLSelectElement;
    expect(Array.from(select.options).some((option) => option.text === qwen.id && !option.disabled)).toBe(true);
    expect(select.className).toContain("w-full");
    expect(screen.getAllByText(/Inferred deployment from recipe:/).some((element) => element.textContent?.includes("chat"))).toBe(true);
    expect(screen.getAllByText(/Eligible:/).some((element) => element.textContent?.includes("Eligible: Yes"))).toBe(true);
    expect(screen.getAllByText(/Runtime test:/).some((element) => element.textContent?.includes("Not tested"))).toBe(true);
    expect(screen.getByRole("button", { name: "Test tool calling" }).hasAttribute("disabled")).toBe(false);
  });

  it("configures remote HTTPS host credentials without placing them in SQLite settings", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "assistant_get_settings") return settings;
      if (command === "assistant_refresh_models" || command === "assistant_get_models") return [model("chat-one", ["chat"])];
      if (command === "assistant_get_model_details") return { model: model("chat-one", ["chat"]), effectiveOptions: null, detailSupported: false, optionsSupported: false };
      if (command === "assistant_get_model_task_capability") return null;
      return null;
    });
    render(<AssistantSettings />);
    const mode = await screen.findByRole("combobox", { name: "AI connection mode" });
    fireEvent.change(mode, { target: { value: "remote" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_update_setting", { key: "assistant_ai_connection_mode", value: "remote" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Remote AI host endpoint" }), { target: { value: "https://host.example.ts.net" } });
    fireEvent.blur(screen.getByRole("textbox", { name: "Remote AI host endpoint" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Remote AI client ID" }), { target: { value: "registered-client" } });
    fireEvent.blur(screen.getByRole("textbox", { name: "Remote AI client ID" }));
    fireEvent.change(screen.getByPlaceholderText("Client credential"), { target: { value: "secret-once" } });
    fireEvent.click(screen.getAllByRole("button", { name: "Store" })[0]);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("assistant_store_secret", { account: "remote_gateway_credential", secret: "secret-once" }));
    expect(invoke).not.toHaveBeenCalledWith("assistant_update_setting", expect.objectContaining({ value: "secret-once" }));
  });
});
