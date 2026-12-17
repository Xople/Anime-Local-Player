import { invoke } from '@tauri-apps/api/core';

// The Windows worker supplies 20 ms of interleaved stereo PCM per packet.
// Only the WebRTC destination receives it. The preview stays muted.
export async function netflixAudio(signal: AbortSignal, onSignal: (active: boolean) => void,
  onFailure: (reason: string) => void) {
  const context = new AudioContext({ sampleRate: 48000 });
  const output = context.createMediaStreamDestination();
  const track = output.stream.getAudioTracks()[0];
  let id: string | undefined;
  let next = 0;
  let lastSound = -Infinity;
  function close() {
    if (id) void invoke('stop_netflix_audio', { id }).catch(() => {});
    id = undefined;
    track.stop();
    if (context.state !== 'closed') void context.close();
  }
  function decode(bytes: unknown): Float32Array {
    if (bytes instanceof ArrayBuffer) {
      return bytes.byteLength >= 8 ? new Float32Array(bytes, 0, Math.floor(bytes.byteLength / 8) * 2) : new Float32Array(0);
    }
    if (ArrayBuffer.isView(bytes)) {
      const len = Math.floor(bytes.byteLength / 8) * 8;
      if (len < 8) return new Float32Array(0);
      if (bytes.byteOffset % 4 === 0) return new Float32Array(bytes.buffer, bytes.byteOffset, len / 4);
      const copy = new Uint8Array(bytes.buffer, bytes.byteOffset, len).slice();
      return new Float32Array(copy.buffer);
    }
    if (Array.isArray(bytes)) {
      const len = Math.floor(bytes.length / 8) * 8;
      if (len < 8) return new Float32Array(0);
      return new Float32Array(Uint8Array.from(bytes.slice(0, len)).buffer);
    }
    return new Float32Array(0);
  }
  async function pump() {
    while (!signal.aborted && id) {
      const bytes = await invoke<ArrayBuffer>('read_netflix_audio', { id });
      if (signal.aborted) return;
      if (context.state === 'suspended') void context.resume().catch(() => {});
      const samples = decode(bytes);
      const now = context.currentTime;
      if (samples.some(sample => Math.abs(sample) > 0.0001)) lastSound = now;
      onSignal(now - lastSound < 1);
      if (!samples.length || next - now > 0.24) continue;
      const buffer = context.createBuffer(2, samples.length / 2, 48000);
      const left = buffer.getChannelData(0);
      const right = buffer.getChannelData(1);
      for (let i = 0; i < buffer.length; i++) {
        left[i] = samples[i * 2];
        right[i] = samples[i * 2 + 1];
      }
      const source = context.createBufferSource();
      source.buffer = buffer;
      source.connect(output);
      source.onended = () => source.disconnect();
      if (next < now + 0.01) next = now + 0.06;
      source.start(next);
      next += buffer.duration;
    }
  }
  try {
    await context.resume();
    if (signal.aborted) return close();
    id = await invoke<string>('start_netflix_audio');
    if (signal.aborted) return close();
    signal.addEventListener('abort', close, { once: true });
    void pump().catch(err => {
      if (signal.aborted) return;
      close();
      onFailure(String(err));
    });
    return track;
  } catch (err) {
    close();
    throw err;
  }
}
