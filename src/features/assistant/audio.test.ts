// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { buildMonoPcm16Wav, resampleTo16k, startPcmCapture, wavToBase64 } from "./audio";

class FakeProcessor {
  onaudioprocess: ((event: { inputBuffer: { getChannelData: () => Float32Array } }) => void) | null = null;
  disconnect = vi.fn();
  connect = vi.fn();
  emit(samples: number[]) { this.onaudioprocess?.({ inputBuffer: { getChannelData: () => Float32Array.from(samples) } }); }
}

class FakeAudioContext {
  static current: FakeAudioContext;
  state = "running";
  sampleRate = 48_000;
  destination = {} as AudioDestinationNode;
  processor = new FakeProcessor();
  close = vi.fn(async () => { this.state = "closed"; });
  resume = vi.fn(async () => undefined);
  createMediaStreamSource = vi.fn(() => ({ connect: vi.fn(), disconnect: vi.fn() }));
  createScriptProcessor = vi.fn(() => this.processor as unknown as ScriptProcessorNode);
  createGain = vi.fn(() => ({ gain: { value: 1 }, connect: vi.fn(), disconnect: vi.fn() }));
  constructor() { FakeAudioContext.current = this; }
}

const setupMicrophone = () => {
  const track = { stop: vi.fn() };
  const getUserMedia = vi.fn(async () => ({ getTracks: () => [track] } as unknown as MediaStream));
  vi.stubGlobal("AudioContext", FakeAudioContext);
  Object.defineProperty(navigator, "mediaDevices", { configurable: true, value: { getUserMedia } });
  return { getUserMedia, track };
};

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

describe("assistant raw PCM audio", () => {
  it("resamples float samples to 16 kHz", () => {
    expect(Array.from(resampleTo16k(Float32Array.from([0, 0.25, 0.5, 0.75, 1, 0]), 48_000))).toEqual([0, 0.75]);
    expect(Array.from(resampleTo16k(Float32Array.from([0.25, -0.5]), 16_000))).toEqual([0.25, -0.5]);
    expect(() => resampleTo16k(new Float32Array([1]), 0)).toThrow("Invalid microphone sample rate");
  });

  it("builds a mono PCM16 RIFF/WAVE with matching lengths and signed samples", () => {
    const wav = buildMonoPcm16Wav(Float32Array.from([-1, 0, 1, Number.NaN]));
    const view = new DataView(wav.buffer);
    expect(new TextDecoder().decode(wav.slice(0, 4))).toBe("RIFF");
    expect(new TextDecoder().decode(wav.slice(8, 12))).toBe("WAVE");
    expect(view.getUint16(20, true)).toBe(1);
    expect(view.getUint16(22, true)).toBe(1);
    expect(view.getUint32(24, true)).toBe(16_000);
    expect(view.getUint16(34, true)).toBe(16);
    expect(view.getUint32(40, true)).toBe(8);
    expect(view.getUint32(4, true)).toBe(wav.length - 8);
    expect(view.getInt16(44, true)).toBe(-32768);
    expect(view.getInt16(46, true)).toBe(0);
    expect(view.getInt16(48, true)).toBe(32767);
    expect(view.getInt16(50, true)).toBe(0);
    expect(atob(wavToBase64(wav)).length).toBe(wav.length);
    expect(() => buildMonoPcm16Wav(new Float32Array())).toThrow("no audio samples");
  });

  it("requests the microphone only on activation, captures raw PCM, and cleans up on release", async () => {
    const { getUserMedia, track } = setupMicrophone();
    expect(getUserMedia).not.toHaveBeenCalled();
    const capture = await startPcmCapture({ deviceId: "mic-1", maxDurationMs: 10_000 });
    expect(getUserMedia).toHaveBeenCalledWith({ audio: { channelCount: 1, deviceId: { exact: "mic-1" } } });
    const processor = FakeAudioContext.current.processor;
    expect(processor.onaudioprocess).toBeTypeOf("function");
    processor.emit([0.1, -0.2, 0.3]);
    const result = await capture.stop();
    expect(Array.from(result.samples)).toEqual(Array.from(Float32Array.from([0.1, -0.2, 0.3])));
    expect(result.sampleRate).toBe(48_000);
    expect(track.stop).toHaveBeenCalledOnce();
    expect(FakeAudioContext.current.close).toHaveBeenCalledOnce();
    expect(processor.onaudioprocess).toBeNull();
    expect(processor.disconnect).toHaveBeenCalledOnce();
  });

  it("discards captured samples and releases microphone resources on cancellation", async () => {
    const { track } = setupMicrophone();
    const capture = await startPcmCapture({ maxDurationMs: 10_000 });
    const processor = FakeAudioContext.current.processor;
    processor.emit([0.5, 0.5]);
    await capture.cancel();
    expect(track.stop).toHaveBeenCalledOnce();
    expect(FakeAudioContext.current.close).toHaveBeenCalledOnce();
    expect(processor.onaudioprocess).toBeNull();
  });

  it("automatically stops capture at the configured recording duration", async () => {
    vi.useFakeTimers();
    const { track } = setupMicrophone();
    const onDurationLimit = vi.fn();
    await startPcmCapture({ maxDurationMs: 1_000, onDurationLimit });
    FakeAudioContext.current.processor.emit([0.25]);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(onDurationLimit).toHaveBeenCalledWith({ samples: Float32Array.from([0.25]), sampleRate: 48_000 });
    expect(track.stop).toHaveBeenCalledOnce();
    expect(FakeAudioContext.current.close).toHaveBeenCalledOnce();
  });
});
