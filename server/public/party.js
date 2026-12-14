'use strict';
const el = id => document.getElementById(id);
const video = document.querySelector('video');
let peer, timer, caption = '';
let nativeTrack, nativeCue;

function showCaption() {
  const enabled = el('cc').getAttribute('aria-pressed') === 'true';
  const text = enabled ? caption : '';
  el('cue').textContent = text;
  // A system gesture can still take just the video into a native player.
  // Its clock is the incoming stream's clock, not the host's file position.
  if (!playerScreen.nativeVideo || !text) {
    if (nativeCue) nativeTrack.removeCue(nativeCue);
    nativeCue = null;
    if (nativeTrack) nativeTrack.mode = 'disabled';
    return;
  }
  if (!window.VTTCue || !video.addTextTrack) return;
  nativeTrack ??= video.addTextTrack('captions', 'Subtitle', 'und');
  nativeTrack.mode = 'showing';
  if (nativeCue?.text === text) return;
  if (nativeCue) nativeTrack.removeCue(nativeCue);
  nativeCue = new VTTCue(0, Number.MAX_SAFE_INTEGER, text);
  nativeTrack.addCue(nativeCue);
}
video.addEventListener('screenmode', showCaption);

function leave(message) {
  playerScreen.exit();
  clearTimeout(timer);
  const old = peer;
  peer = null;
  old?.close();
  video.srcObject = null;
  video.muted = true;
  el('audio').textContent = 'Nyalakan suara';
  el('title').textContent = 'Menunggu host';
  caption = '';
  showCaption();
  el('status').textContent = message;
  el('enter').disabled = false;
  el('join').hidden = false;
  el('room').hidden = true;
}

function render(state) {
  el('title').textContent = state.title;
  const seconds = Math.floor(state.time);
  const clock = Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0');
  el('status').textContent = clock + ' · ' + (state.paused ? 'Dijeda host' : 'Sedang diputar');
  caption = state.cue;
  showCaption();
}

el('join').onsubmit = async event => {
  event.preventDefault();
  el('enter').disabled = true;
  el('status').textContent = 'Menghubungkan ke host…';
  let connection;
  try {
    peer = connection = new RTCPeerConnection({iceServers:location.protocol === 'https:' ? [{urls:'stun:stun.cloudflare.com:3478'}] : []});
    const stream = new MediaStream();
    video.srcObject = stream;
    connection.ontrack = ({track}) => {
      stream.addTrack(track);
      video.play().catch(() => {});
    };
    const channel = connection.createDataChannel('sync');
    timer = setTimeout(() => leave('Koneksi gagal. Periksa jaringan dan coba lagi.'), 42000);
    channel.onopen = () => {
      if (peer !== connection) return;
      clearTimeout(timer);
      el('join').hidden = true;
      el('room').hidden = false;
      video.play().catch(() => {});
    };
    channel.onmessage = e => {
      if (peer === connection) render(JSON.parse(e.data));
    };
    channel.onclose = () => {
      if (peer === connection) leave('Sesi berakhir atau koneksi terputus.');
    };
    connection.onconnectionstatechange = () => {
      if (peer === connection && connection.connectionState === 'failed')
        leave('Koneksi langsung gagal. Coba jaringan lain.');
    };
    connection.addTransceiver('audio', {direction:'recvonly'});
    connection.addTransceiver('video', {direction:'recvonly'});
    await connection.setLocalDescription(await connection.createOffer());
    if (connection.iceGatheringState !== 'complete') await new Promise(resolve => {
      connection.onicegatheringstatechange = () => {
        if (connection.iceGatheringState === 'complete') resolve();
      };
      setTimeout(resolve, 4500);
    });
    if (peer !== connection) return;
    const res = await fetch('offer', {method:'POST',headers:{'Content-Type':'application/json'},
      body:JSON.stringify({sdp:connection.localDescription.sdp, name:el('name').value.trim() || 'Tamu'})});
    if (peer !== connection) return;
    if (res.status === 409) return leave('Ruang penuh atau host belum siap.');
    if (res.status === 410) return leave('Ruang sudah ditutup. Minta undangan baru dari host.');
    if (res.status === 429 || res.status === 503) return leave('Host sedang sibuk. Coba gabung lagi sebentar lagi.');
    if (!res.ok) throw new Error();
    await connection.setRemoteDescription({type:'answer',sdp:await res.text()});
  } catch {
    if (peer === connection || !connection) leave('Gagal terhubung. Pastikan sesi masih aktif dan coba lagi.');
  }
};
el('leave').onclick = () => leave('Kamu telah keluar.');
el('audio').onclick = () => {
  video.muted = !video.muted;
  el('audio').textContent = video.muted ? 'Nyalakan suara' : 'Bisukan';
  video.play().catch(() => {});
};
el('cc').onclick = () => {
  const active = el('cc').getAttribute('aria-pressed') !== 'true';
  el('cc').setAttribute('aria-pressed', String(active));
  el('cc').textContent = active ? 'Subtitle aktif' : 'Subtitle mati';
  showCaption();
};
window.addEventListener('pagehide', () => leave(''));
