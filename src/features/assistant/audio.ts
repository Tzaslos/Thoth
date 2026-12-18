export async function blobToMonoPcm16Wav(blob: Blob): Promise<string> {
  const bytes = await blob.arrayBuffer();
  const context = new AudioContext();
  try {
    const decoded = await context.decodeAudioData(bytes.slice(0));
    const source = decoded.getChannelData(0);
    const ratio = decoded.sampleRate / 16_000;
    const length = Math.floor(source.length / ratio);
    const pcm = new Int16Array(length);
    for (let i = 0; i < length; i += 1) {
      const sample = Math.max(-1, Math.min(1, source[Math.floor(i * ratio)] ?? 0));
      pcm[i] = sample < 0 ? sample * 0x8000 : sample * 0x7fff;
    }
    const wav = new ArrayBuffer(44 + pcm.length * 2);
    const view = new DataView(wav);
    const ascii = (offset: number, value: string) => [...value].forEach((char, i) => view.setUint8(offset + i, char.charCodeAt(0)));
    ascii(0, "RIFF"); view.setUint32(4, wav.byteLength - 8, true); ascii(8, "WAVE"); ascii(12, "fmt ");
    view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
    view.setUint32(24, 16_000, true); view.setUint32(28, 32_000, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
    ascii(36, "data"); view.setUint32(40, pcm.length * 2, true);
    pcm.forEach((sample, i) => view.setInt16(44 + i * 2, sample, true));
    const raw = new Uint8Array(wav);
    let binary = "";
    for (let offset = 0; offset < raw.length; offset += 0x8000) binary += String.fromCharCode(...raw.subarray(offset, offset + 0x8000));
    return btoa(binary);
  } finally { await context.close(); }
}
