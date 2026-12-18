(() => {
  const candidates = [];
  try {
    const item = window.jwplayer?.()?.getPlaylistItem?.();
    candidates.push(item?.file, ...(item?.sources ?? []).map(source => source.file));
  } catch { /* A player may still be initializing. */ }
  for (const video of document.querySelectorAll('video')) {
    candidates.push(video.currentSrc, video.src);
    for (const source of video.querySelectorAll('source')) candidates.push(source.src);
  }
  for (const meta of document.querySelectorAll('meta[property="og:video"],meta[property="og:video:secure_url"]')) {
    candidates.push(meta.content);
  }
  // Media Source players often expose only a blob in the video element.
  for (const entry of performance.getEntriesByType('resource')) {
    if (/\.m3u8(?:[?#]|$)/i.test(entry.name)) candidates.push(entry.name);
  }
  for (const candidate of candidates) {
    if (typeof candidate !== 'string' || !candidate || candidate.length > 8192) continue;
    try {
      const url = new URL(candidate, document.baseURI);
      if (url.protocol === 'https:' && /\.(m3u8|mp4|webm)$/i.test(url.pathname)) return url.href;
    } catch { /* Ignore incomplete addresses. */ }
  }
  return null;
})()
