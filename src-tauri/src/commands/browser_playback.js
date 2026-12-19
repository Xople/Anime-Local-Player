// Runs only in the temporary player. Keep all media requests in its browser session.
(offer => {
  const video = document.querySelector('video');
  if (!video || video.readyState < 2 || !video.videoWidth) return null;
  if (window.__xishPlayback) return window.__xishPlayback.answer;
  const state = window.__xishPlayback = { answer: null };
  const pc = new RTCPeerConnection({ iceServers: [] });
  const close = () => { video.pause(); pc.close(); };
  window.addEventListener('pagehide', close, { once: true });
  pc.ondatachannel = ({ channel }) => {
    const sync = () => {
      if (channel.readyState !== 'open' || channel.bufferedAmount > 4096) return;
      channel.send(JSON.stringify({
        time: video.currentTime, duration: video.duration, paused: video.paused, error: !!video.error,
      }));
    };
    channel.onopen = sync;
    channel.onclose = close;
    channel.onmessage = ({ data }) => {
      const { action, time } = JSON.parse(data);
      if (action === 'play') void video.play().catch(sync);
      if (action === 'pause') video.pause();
      if (action === 'seek' && Number.isFinite(time)) video.currentTime = Math.min(video.duration, Math.max(0, time));
      sync();
    };
    for (const event of ['timeupdate', 'play', 'pause', 'seeked', 'error']) video.addEventListener(event, sync);
  };
  pc.onicegatheringstatechange = () => {
    if (pc.iceGatheringState === 'complete') state.answer = pc.localDescription.sdp;
  };
  (async () => {
    video.muted = true;
    await video.play();
    const stream = video.captureStream();
    await pc.setRemoteDescription({ type: 'offer', sdp: offer });
    for (const track of stream.getTracks()) pc.addTrack(track, stream);
    await pc.setLocalDescription(await pc.createAnswer());
    if (pc.iceGatheringState === 'complete') state.answer = pc.localDescription.sdp;
  })().catch(() => { state.answer = 'failed'; close(); });
  return null;
})
