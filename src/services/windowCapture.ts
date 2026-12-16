// A display preference is a picker hint. Check the selected surface as well.
export async function pickWindow(signal: AbortSignal): Promise<MediaStream | undefined> {
  if (!navigator.mediaDevices?.getDisplayMedia) {
    throw new Error('Window sharing is unavailable. Update WebView2 or use Sync room.');
  }
  const options = {
    video: { displaySurface: 'window', frameRate: { ideal: 30, max: 30 } },
    audio: true,
    systemAudio: 'exclude',
    windowAudio: 'window',
    monitorTypeSurfaces: 'exclude',
    selfBrowserSurface: 'exclude',
    surfaceSwitching: 'exclude',
  };
  const stream = await navigator.mediaDevices.getDisplayMedia(options);
  const stop = () => stream.getTracks().forEach(track => track.stop());
  if (signal.aborted) {
    stop();
    return;
  }
  const [video] = stream.getVideoTracks();
  if (video?.readyState !== 'live' || video.getSettings().displaySurface !== 'window') {
    stop();
    throw new Error('Select a single window. Entire screens and tabs are not shared.');
  }
  signal.addEventListener('abort', stop, { once: true });
  return stream;
}
