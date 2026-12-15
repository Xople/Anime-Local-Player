import { invoke } from '@tauri-apps/api/core';

export function videoUrl(value: string): URL | null {
  try {
    if (!value.trim()) return null;
    const url = new URL(value.trim());
    if (!/^https?:\/\//i.test(value.trim()) || !['http:', 'https:'].includes(url.protocol) ||
        url.username || url.password || url.href.length > 8192) return null;
    return url;
  } catch {
    return null;
  }
}

export async function attachStream(video: HTMLVideoElement, url: URL, signal: AbortSignal, fail: (reason: string) => void) {
  const deadline = window.setTimeout(() => fail('The stream took too long to load. Check the link and try again.'), 35000);
  const clear = () => window.clearTimeout(deadline);
  signal.addEventListener('abort', clear, { once: true });
  video.addEventListener('loadeddata', clear, { once: true, signal });

  if (!/\.m3u8$/i.test(url.pathname)) {
    // A loopback endpoint supplies the media element with byte ranges even
    // when the source doesn't allow browser cross-origin video capture.
    const source = await invoke<string>('start_stream', { url: url.href });
    const release = () => { void invoke('stop_stream').catch(() => {}); };
    if (signal.aborted) return release();
    signal.addEventListener('abort', release, { once: true });
    video.src = source;
    return;
  }

  const { default: Hls } = await import('hls.js');
  if (signal.aborted) return;
  if (!Hls.isSupported()) {
    if (video.canPlayType('application/vnd.apple.mpegurl')) {
      video.src = url.href;
      return;
    }
    return fail('This player does not support HLS.');
  }
  const hls = new Hls({
    maxBufferLength: 30,
    xhrSetup(_xhr, address) {
      if (!videoUrl(address)) throw new Error('Invalid playlist resource');
    },
  });
  signal.addEventListener('abort', () => hls.destroy(), { once: true });
  hls.on(Hls.Events.ERROR, (_, data) => {
    if (!signal.aborted && data.fatal) fail('HLS failed. Check that the playlist and segments allow CORS and use a supported codec.');
  });
  hls.loadSource(url.href);
  hls.attachMedia(video);
}
