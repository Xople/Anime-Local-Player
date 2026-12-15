import { videoUrl } from './videoStream';

export const systems = {
  Widevine: 'com.widevine.alpha',
  PlayReady: 'com.microsoft.playready',
} as const;
export type System = keyof typeof systems;

export function httpsUrl(value: string) {
  const url = videoUrl(value);
  return url?.protocol === 'https:' ? url : null;
}

export async function supports(system: System) {
  try {
    await navigator.requestMediaKeySystemAccess(systems[system], [{
      initDataTypes: ['cenc'],
      videoCapabilities: [{ contentType: 'video/mp4; codecs="avc1.42E01E"' }],
      sessionTypes: ['temporary'],
    }]);
    return true;
  } catch {
    return false;
  }
}

// Keep provider responses, signed addresses and request bodies out of the UI.
function describe(error: unknown) {
  const code = (error as { code?: number })?.code;
  if (code === 6001) return 'The device does not support the protection or codec required by this title.';
  if (code === 6007 || code === 6008) return 'License unavailable. Check the license URL, access rights and CORS settings.';
  if (code && code >= 6000 && code < 7000) return 'The license or protection system is incompatible with this video.';
  if (code && code >= 1000 && code < 2000) return 'The stream could not be reached. Check the HTTPS links and CORS settings.';
  return 'Playback failed. Check the manifest format, video codec and license server.';
}

// This path has no connection to the loopback relay, library or WebRTC host.
export async function loadProtected(
  video: HTMLVideoElement, manifest: URL, license: URL, system: System,
  signal: AbortSignal, fail: (message: string) => void,
) {
  try {
    const { default: shaka } = await import('shaka-player');
    if (signal.aborted) return;
    shaka.polyfill.installAll();
    if (!shaka.Player.isBrowserSupported()) return fail('Update WebView2 to use protected playback.');
    const player = new shaka.Player();
    signal.addEventListener('abort', () => { void player.destroy().catch(() => {}); }, { once: true });
    player.addEventListener('error', event => {
      const error = (event as CustomEvent).detail;
      if (!signal.aborted && error?.severity === shaka.util.Error.Severity.CRITICAL) fail(describe(error));
    });
    await player.attach(video);
    if (signal.aborted) return;
    const key = systems[system];
    player.configure({ drm: {
      servers: { [key]: license.href },
      preferredKeySystems: [key],
      persistentSessionOnlinePlayback: false,
    } });
    player.getNetworkingEngine()!.registerRequestFilter((type, request) => {
      const isLicense = type === shaka.net.NetworkingEngine.RequestType.LICENSE;
      if (request.uris.some(uri => {
        const url = httpsUrl(uri);
        return !url || (isLicense && url.href !== license.href);
      })) throw new Error('Unexpected media endpoint');
      request.allowCrossSiteCredentials = false;
    });
    const mime = /\.m3u8$/i.test(manifest.pathname) ? 'application/x-mpegurl' : 'application/dash+xml';
    await player.load(manifest.href, null, mime);
    if (!signal.aborted && !player.keySystem().startsWith(key)) {
      fail('No matching DRM track found. For unprotected links, choose Watch solo.');
    }
  } catch (error) {
    if (!signal.aborted) fail(describe(error));
  }
}
