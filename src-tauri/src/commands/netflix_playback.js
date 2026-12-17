function playback(target) {
  if (!['https://www.netflix.com', 'https://netflix.com'].includes(location.origin)) return null;
  const episode = location.pathname.match(/^\/watch\/(\d{1,16})\/?$/)?.[1];
  if (!episode) return null;
  const video = Array.from(document.querySelectorAll('video'))
    .filter(v => v.readyState >= 1 && Number.isFinite(v.duration) && v.duration > 0 && v.clientWidth > 0)
    .sort((a, b) => b.clientWidth - a.clientWidth)[0];
  if (!video) return null;
  let player = null;
  try {
    const api = globalThis.netflix?.appContext?.state?.playerApp?.getAPI?.()?.videoPlayer;
    const ids = api?.getAllPlayerSessionIds?.();
    if (Array.isArray(ids) && ids.length) {
      const id = ids.find(item => String(item).startsWith('watch-')) ?? ids[0];
      player = id ? api.getVideoPlayerBySessionId?.(id) ?? null : null;
    }
  } catch { /* Fall back to read-only reporting if Netflix API shape changes. */ }
  if (target && episode === target.episode && Math.abs(video.duration - target.duration) < 2) {
    try {
      if (target.paused && !video.paused) {
        if (typeof player?.pause === 'function') player.pause();
        else video.pause();
      }
      if (!video.seeking && !player?.getBusy?.() && Math.abs(video.currentTime - target.time) > (target.paused ? 0.25 : 1)) {
        // Direct writes to video.currentTime trigger a fatal Cadmium MSE error on Netflix.
        if (typeof player?.seek === 'function') {
          player.seek(Math.round(Math.max(0, Math.min(target.time, video.duration)) * 1000));
        }
      }
      if (video.playbackRate !== target.rate) {
        if (typeof player?.setPlaybackRate === 'function') player.setPlaybackRate(target.rate);
        else video.playbackRate = target.rate;
      }
      if (!target.paused && video.paused) {
        if (typeof player?.play === 'function') player.play();
        else video.play().catch(() => {});
      }
    } catch { /* The site can restrict controls. Report the actual position below. */ }
  }
  return { episode, duration: video.duration, time: video.currentTime, rate: video.playbackRate,
    paused: video.paused || video.ended || (!target && (video.seeking || video.readyState < 3)) };
}
