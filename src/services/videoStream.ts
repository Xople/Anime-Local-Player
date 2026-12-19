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

export function isVjobaio(url: URL | null) {
  return !!url && /^(www\.)?vjobaio\.com$/.test(url.hostname) && /^\/e\/[a-z0-9_-]+\/?$/i.test(url.pathname);
}

export function needsBrowserPlayback(url: URL | null) {
  return url?.protocol === 'https:' && url.host === 'cdn.acezimg.com' && /\.mp4$/i.test(url.pathname);
}

export function canInspectPage(url: URL | null) {
  return !!url && url.protocol === 'https:' && !isVjobaio(url)
    && !/(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com|sixma\.cloud|serverhoss\.com)$/.test(url.hostname)
    && !/\.(mp4|webm|m3u8|mov|m4v)$/i.test(url.pathname);
}

export async function attachStream(video: HTMLVideoElement, url: URL, signal: AbortSignal,
  fail: (reason: string) => void, inspectPage = false) {
  const deadline = window.setTimeout(() => fail('The stream took too long to load. Check the link and try again.'), 35000);
  const clear = () => window.clearTimeout(deadline);
  signal.addEventListener('abort', clear, { once: true });
  video.addEventListener('loadeddata', clear, { once: true, signal });

  if (inspectPage) {
    const pageOrigin = url.origin;
    const id = crypto.randomUUID();
    const cancel = () => { void invoke('cancel_page_video', { id }).catch(() => {}); };
    signal.addEventListener('abort', cancel, { once: true });
    try {
      const address = await invoke<string>('find_page_video', { url: url.href, id });
      if (signal.aborted) return;
      url = new URL(address);
    } catch (error) {
      if (!signal.aborted) fail(typeof error === 'string' ? error : 'Could not read the video page.');
      return;
    } finally {
      signal.removeEventListener('abort', cancel);
    }
    if (url.origin !== pageOrigin && !/\.m3u8$/i.test(url.pathname)) {
      // Only relay files on the site the user selected. Keep third-party media under browser CORS.
      video.src = url.href;
      return;
    }
  }

  if (!/\.m3u8$/i.test(url.pathname)) {
    // A loopback endpoint supplies the media element with byte ranges even
    // when the source doesn't allow browser cross-origin video capture.
    let source: string;
    try {
      source = await invoke<string>('start_stream', { url: url.href });
    } catch (reason) {
      if (!signal.aborted) fail(typeof reason === 'string' ? reason : 'Could not start the video stream.');
      return;
    }
    const release = () => { void invoke('stop_stream').catch(() => {}); };
    if (signal.aborted) return release();
    signal.addEventListener('abort', release, { once: true });
    if (source.endsWith('/video.mpd')) {
      const { default: shaka } = await import('shaka-player');
      if (signal.aborted) return;
      shaka.polyfill.installAll();
      const player = new shaka.Player();
      signal.addEventListener('abort', () => { void player.destroy().catch(() => {}); }, { once: true });
      const report = () => {
        if (!signal.aborted) fail('YouTube playback failed. Try reopening the video or updating yt-dlp.');
      };
      player.addEventListener('error', report);
      try {
        await player.attach(video);
        if (!signal.aborted) await player.load(source);
      } catch { report(); }
      return;
    }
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
      const resource = videoUrl(address);
      if (!resource || (inspectPage && resource.protocol !== 'https:')) throw new Error('Invalid playlist resource');
    },
  });
  signal.addEventListener('abort', () => hls.destroy(), { once: true });
  hls.on(Hls.Events.ERROR, (_, data) => {
    if (!signal.aborted && data.fatal) fail('HLS failed. Check that the playlist and segments allow CORS and use a supported codec.');
  });
  hls.loadSource(url.href);
  hls.attachMedia(video);
}
