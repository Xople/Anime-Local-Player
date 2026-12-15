function playback(target) {
  if (!['https://www.netflix.com', 'https://netflix.com'].includes(location.origin)) return null;
  const episode = location.pathname.match(/^\/watch\/(\d{1,16})\/?$/)?.[1];
  if (!episode) return null;
  const video = Array.from(document.querySelectorAll('video'))
    .filter(v => v.readyState >= 1 && Number.isFinite(v.duration) && v.duration > 0 && v.clientWidth > 0)
    .sort((a, b) => b.clientWidth - a.clientWidth)[0];
  if (!video) return null;
  if (target && episode === target.episode && Math.abs(video.duration - target.duration) < 2) {
    try {
      if (target.paused && !video.paused) video.pause();
      if (!video.seeking && Math.abs(video.currentTime - target.time) > (target.paused ? 0.25 : 1)) {
        video.currentTime = Math.min(target.time, video.duration);
      }
      if (video.playbackRate !== target.rate) video.playbackRate = target.rate;
      if (!target.paused && video.paused) video.play().catch(() => {});
    } catch { /* The site can restrict controls. Report the actual position below. */ }
  }
  return { episode, duration: video.duration, time: video.currentTime, rate: video.playbackRate,
    paused: video.paused || video.ended || (!target && (video.seeking || video.readyState < 3)) };
}
