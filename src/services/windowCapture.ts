// A display preference is a picker hint. Check the selected surface as well.
export async function pickWindow(signal: AbortSignal): Promise<MediaStream | undefined> {
  if (!navigator.mediaDevices?.getDisplayMedia) {
    throw new Error('Window sharing is unavailable. Update WebView2 or use Sync room.');
  }
  const options = {
    video: {
      displaySurface: 'window', frameRate: { ideal: 60, max: 60 },
      width: { ideal: 1920, max: 1920 }, height: { ideal: 1080, max: 1080 },
    },
    audio: {
      echoCancellation: false,
      noiseSuppression: false,
      autoGainControl: false,
      restrictOwnAudio: false,
    },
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
  // Window capture defaults to preserving text detail, which can sacrifice
  // most of the frames in a movie when bandwidth or CPU is limited.
  video.contentHint = 'motion';
  return stream;
}
