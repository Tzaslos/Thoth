// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import AssistantSettings from "./AssistantSettings";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("./audio", () => ({ blobToMonoPcm16Wav: vi.fn(async () => "d2F2") }));

const model = (id: string, labels: string[], downloaded = true) => ({ id, downloaded, labels, recipe: "flm", supportedBackends: ["CPU"], maxContextWindow: 8192, contextLength: 4096, components: [], recipeOptions: {} });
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
      if (command === "assistant_refresh_models" || command === "assistant_get_models") return [model("chat-one", ["chat"]), model("chat-two", ["chat"]), model("speech-one", ["transcription"]), model("tts-one", ["tts"]), model("not-downloaded", ["chat"], false), model("embed-only", ["embeddings"])];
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

  it("runs transcription and local speech tests only after explicit user actions", async () => {
    const models = [model("chat-one", ["chat"]), model("speech-one", ["transcription"]), model("tts-one", ["tts"])];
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
});
