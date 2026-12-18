export const TARGET_SAMPLE_RATE = 16_000;

export type PcmCaptureResult = { samples: Float32Array; sampleRate: number };
export type PcmCaptureSession = {
  stop: () => Promise<PcmCaptureResult>;
  cancel: () => Promise<void>;
};

export function resampleTo16k(samples: Float32Array, sourceSampleRate: number): Float32Array {
  if (!Number.isFinite(sourceSampleRate) || sourceSampleRate <= 0) throw new Error("Invalid microphone sample rate.");
  if (samples.length === 0) return new Float32Array();
  if (sourceSampleRate === TARGET_SAMPLE_RATE) return samples.slice();

  const ratio = sourceSampleRate / TARGET_SAMPLE_RATE;
  const outputLength = Math.max(1, Math.floor(samples.length / ratio));
  const result = new Float32Array(outputLength);
  for (let i = 0; i < outputLength; i += 1) {
    const position = i * ratio;
    const left = Math.min(Math.floor(position), samples.length - 1);
    const right = Math.min(left + 1, samples.length - 1);
    const fraction = position - left;
    const a = Number.isFinite(samples[left]) ? samples[left] : 0;
    const b = Number.isFinite(samples[right]) ? samples[right] : 0;
    result[i] = a + (b - a) * fraction;
  }
  return result;
}

export function buildMonoPcm16Wav(samples: Float32Array): Uint8Array {
  if (!samples.length) throw new Error("Microphone recording contains no audio samples.");
  const bytes = new Uint8Array(44 + samples.length * 2);
  const view = new DataView(bytes.buffer);
  const writeAscii = (offset: number, value: string) => {
    for (let i = 0; i < value.length; i += 1) view.setUint8(offset + i, value.charCodeAt(i));
  };
  writeAscii(0, "RIFF");
  view.setUint32(4, bytes.length - 8, true);
  writeAscii(8, "WAVE");
  writeAscii(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, TARGET_SAMPLE_RATE, true);
  view.setUint32(28, TARGET_SAMPLE_RATE * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  writeAscii(36, "data");
  view.setUint32(40, samples.length * 2, true);
  for (let i = 0; i < samples.length; i += 1) {
    const raw = Number.isFinite(samples[i]) ? samples[i] : 0;
    const clamped = Math.max(-1, Math.min(1, raw));
    view.setInt16(44 + i * 2, clamped < 0 ? clamped * 0x8000 : clamped * 0x7fff, true);
  }
  return bytes;
}

export function wavToBase64(wav: Uint8Array): string {
  let binary = "";
  for (let offset = 0; offset < wav.length; offset += 0x8000) {
    binary += String.fromCharCode(...wav.subarray(offset, offset + 0x8000));
  }
  return btoa(binary);
}

// This converter is only used for a user-selected transcription test file.
// Live microphone capture below never passes through decodeAudioData.
export async function blobToMonoPcm16Wav(blob: Blob): Promise<string> {
  const context = new AudioContext();
  try {
    const decoded = await context.decodeAudioData(await blob.arrayBuffer());
    const wav = buildMonoPcm16Wav(resampleTo16k(decoded.getChannelData(0), decoded.sampleRate));
    return wavToBase64(wav);
  } finally {
    if (context.state !== "closed") await context.close().catch(() => undefined);
  }
}

export async function startPcmCapture(options: {
  deviceId?: string;
  maxDurationMs: number;
  onDurationLimit?: (result: PcmCaptureResult) => void;
}): Promise<PcmCaptureSession> {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, ...(options.deviceId ? { deviceId: { exact: options.deviceId } } : {}) },
  });
  let context: AudioContext | undefined;
  let source: MediaStreamAudioSourceNode | undefined;
  let processor: ScriptProcessorNode | undefined;
  let silentGain: GainNode | undefined;
  const chunks: Float32Array[] = [];
  let active = true;
  let finishPromise: Promise<PcmCaptureResult> | undefined;
  let timer: number | undefined;

  const cleanup = async () => {
    if (timer !== undefined) window.clearTimeout(timer);
    if (processor) processor.onaudioprocess = null;
    try { source?.disconnect(); } catch { /* already disconnected */ }
    try { processor?.disconnect(); } catch { /* already disconnected */ }
    try { silentGain?.disconnect(); } catch { /* already disconnected */ }
    stream.getTracks().forEach((track) => track.stop());
    if (context && context.state !== "closed") await context.close().catch(() => undefined);
  };

  try {
    context = new AudioContext({ latencyHint: "interactive" });
    source = context.createMediaStreamSource(stream);
    processor = context.createScriptProcessor(4096, 1, 1);
    silentGain = context.createGain();
    silentGain.gain.value = 0;
    processor.onaudioprocess = (event) => {
      if (active) chunks.push(event.inputBuffer.getChannelData(0).slice());
    };
    source.connect(processor);
    processor.connect(silentGain);
    silentGain.connect(context.destination);
    if (context.state === "suspended") await context.resume();
  } catch (error) {
    active = false;
    await cleanup();
    throw error;
  }

  const stop = (): Promise<PcmCaptureResult> => {
    if (finishPromise) return finishPromise;
    active = false;
    const count = chunks.reduce((total, chunk) => total + chunk.length, 0);
    const samples = new Float32Array(count);
    let offset = 0;
    chunks.forEach((chunk) => { samples.set(chunk, offset); offset += chunk.length; });
    chunks.length = 0;
    finishPromise = cleanup().then(() => ({ samples, sampleRate: context?.sampleRate ?? TARGET_SAMPLE_RATE }));
    return finishPromise;
  };
  const cancel = async () => {
    if (!active) return finishPromise?.then(() => undefined);
    active = false;
    chunks.length = 0;
    finishPromise = cleanup().then(() => ({ samples: new Float32Array(), sampleRate: context?.sampleRate ?? TARGET_SAMPLE_RATE }));
    await finishPromise;
  };

  timer = window.setTimeout(() => {
    void stop().then((result) => options.onDurationLimit?.(result));
  }, Math.max(1, options.maxDurationMs));
  return { stop, cancel };
}
