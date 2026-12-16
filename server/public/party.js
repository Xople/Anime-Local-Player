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
  clearTimeout(toolsTimer);
  remote = latest = null;
  dragging = controls = false;
  el('messages').replaceChildren();
  el('message').value = '';
  el('social').hidden = el('playback').hidden = true;
  el('room').after(el('status'));
  el('status').textContent = message;
  el('enter').disabled = false;
  el('join').hidden = false;
  el('room').hidden = true;
}

let ticket, companion;
const defaultIntro = el('intro').textContent;
let remote, latest, dragging = false, controls = false, toolsTimer;

// A second invitation to the same room can change just the URL fragment.
function readInvite() {
  if (peer) return;
  ticket = /^#(watch|sync)-([a-f0-9]{32})$/.exec(location.hash);
  companion = ticket?.[1] === 'sync';
  el('intro').textContent = !ticket ? defaultIntro : companion
    ? 'Pendamping nobar tanpa video. Ikut mengobrol dan kendalikan pemutar host jika diizinkan. Link berlaku satu kali.'
    : 'Undangan sekali pakai. Tunggu persetujuan host setelah bergabung.';
  el('screen').hidden = el('actions').hidden = companion;
  el('companion').hidden = !companion;
}

readInvite();
window.addEventListener('hashchange', () => {
  if (!peer) {
    readInvite();
    el('status').textContent = '';
  }
});

function send(packet) {
  if (remote?.readyState === 'open' && remote.bufferedAmount < 16384) {
    try { remote.send(JSON.stringify(packet)); } catch { /* onclose restores the join screen. */ }
  }
}

function clock(time) {
  const seconds = Math.floor(time);
  return Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0');
}

function updateControls() {
  el('playback').hidden = !controls || !latest;
  el('permission').hidden = !ticket;
  el('permission').textContent = controls ? 'Kamu bisa mengatur pemutaran bersama.' : 'Kontrol pemutaran dinonaktifkan host.';
  if (!latest) return;
  el('toggle').textContent = latest.paused ? 'Putar' : 'Jeda';
  const fixed = Number.isFinite(latest.duration) && latest.duration > 0;
  el('seek').hidden = el('forward').disabled = el('rewind').disabled = !fixed;
  if (fixed && !dragging) {
    el('seek').max = Math.floor(latest.duration);
    el('seek').value = latest.time;
    el('seek').setAttribute('aria-valuetext', clock(latest.time));
  }
}

function command(action, time) {
  if (!controls || !latest) return;
  if (action === 'seek') time = Math.min(latest.duration, Math.max(0, time));
  send({ type: 'control', action, time, episode: latest.episode });
}

el('toggle').onclick = () => command(latest?.paused ? 'play' : 'pause');
el('rewind').onclick = () => command('seek', latest.time - 10);
el('forward').onclick = () => command('seek', latest.time + 10);
el('seek').oninput = () => {
  dragging = true;
  el('status').textContent = clock(el('seek').value);
};
el('seek').onchange = () => {
  dragging = false;
  command('seek', Number(el('seek').value));
};
el('seek').onpointercancel = () => { dragging = false; };

function showTools() {
  const screen = el('screen');
  if (!screen.classList.contains('expanded') || !controls) return;
  screen.classList.add('tools');
  clearTimeout(toolsTimer);
  toolsTimer = setTimeout(() => {
    if (dragging) showTools();
    else screen.classList.remove('tools');
  }, 3800);
}
el('screen').addEventListener('pointerdown', showTools);
video.addEventListener('screenmode', () => {
  const screen = el('screen');
  if (screen.classList.contains('expanded')) {
    screen.append(el('status'), el('playback'));
    showTools();
  } else {
    el('permission').before(el('playback'));
    if (!el('room').hidden) el('permission').before(el('status'));
    screen.classList.remove('tools');
  }
});

el('compose').onsubmit = event => {
  event.preventDefault();
  const text = el('message').value.trim();
  if (text) send({ type: 'chat', text });
  el('message').value = '';
};
for (const text of ['❤️', '😂', '😮', '👏', '😭', '🔥']) {
  const button = document.createElement('button');
  button.textContent = text;
  button.onclick = () => send({ type: 'chat', text, reaction: true });
  el('reactions').append(button);
}

function render(state) {
  if (state?.type === 'permission') {
    controls = state.control === true;
    updateControls();
    return;
  }
  if (state?.type === 'chat') {
    if (typeof state.text !== 'string' || typeof state.name !== 'string') return;
    const item = document.createElement('p');
    const author = document.createElement('b');
    author.textContent = state.host === true ? 'Host' : 'Tamu · ' + state.name.slice(0,24);
    if (state.host === true) author.className = 'host';
    item.append(author, document.createTextNode(state.text.slice(0,300)));
    const list = el('messages');
    list.append(item);
    if (list.childElementCount > 80) list.firstChild.remove();
    list.scrollTop = list.scrollHeight;
    return;
  }
  latest = state && Number.isFinite(state.time) ? state : null;
  updateControls();
  if (!latest) {
    el('netflix').hidden = true;
    el('title').textContent = 'Menunggu host';
    el('status').textContent = 'Host belum memutar video.';
    return;
  }
  const netflix = companion && /^\d{1,16}$/.test(state.episode);
  el('netflix').hidden = !netflix;
  if (netflix) {
    el('netflix').href = 'https://www.netflix.com/watch/' + state.episode;
  }
  el('title').textContent = companion ? (netflix ? 'Netflix' : 'Video terlindungi') : state.title;
  const duration = Number.isFinite(state.duration) ? ' / ' + clock(state.duration) : '';
  if (!dragging) el('status').textContent = clock(state.time) + duration + (state.paused ? ' · Dijeda' : ' · Sedang diputar');
  caption = state.cue || '';
  showCaption();
}

el('join').onsubmit = async event => {
  event.preventDefault();
  if (peer) return;
  readInvite();
  el('enter').disabled = true;
  el('status').textContent = 'Menghubungkan ke host…';
  let connection;
  try {
    peer = connection = new RTCPeerConnection({iceServers:location.protocol === 'https:' ? [{urls:'stun:stun.cloudflare.com:3478'}] : []});
    const stream = new MediaStream();
    if (!companion) video.srcObject = stream;
    connection.ontrack = ({track}) => {
      if (companion || peer !== connection) return;
      stream.addTrack(track);
      video.play().catch(() => {});
    };
    const channel = remote = connection.createDataChannel(companion ? 'xish-clock-v1' : 'sync');
    timer = setTimeout(() => leave('Koneksi gagal. Periksa jaringan dan coba lagi.'), 80000);
    channel.onopen = () => {
      if (peer !== connection) return;
      clearTimeout(timer);
      el('join').hidden = true;
      el('room').hidden = false;
      el('permission').before(el('status'));
      el('social').hidden = !ticket;
      if (!companion) video.play().catch(() => {});
    };
    channel.onmessage = e => {
      if (peer !== connection || typeof e.data !== 'string' || e.data.length > 65536) return;
      try { render(JSON.parse(e.data)); } catch { /* Ignore malformed packets. */ }
    };
    channel.onclose = () => {
      if (peer === connection) leave('Sesi berakhir atau koneksi terputus.');
    };
    connection.onconnectionstatechange = () => {
      if (peer === connection && connection.connectionState === 'failed')
        leave('Koneksi langsung gagal. Coba jaringan lain.');
    };
    if (!companion) connection.addTransceiver('audio', {direction:'recvonly'});
    if (!companion) connection.addTransceiver('video', {direction:'recvonly'});
    await connection.setLocalDescription(await connection.createOffer());
    if (connection.iceGatheringState !== 'complete') await new Promise(resolve => {
      connection.onicegatheringstatechange = () => {
        if (connection.iceGatheringState === 'complete') resolve();
      };
      setTimeout(resolve, 4500);
    });
    if (peer !== connection) return;
    if (ticket) el('status').textContent = 'Menunggu persetujuan host…';
    const res = await fetch('offer', {method:'POST',headers:{'Content-Type':'application/json'},
      body:JSON.stringify({sdp:connection.localDescription.sdp, ticket:ticket?.[2], name:el('name').value.trim() || 'Tamu'})});
    if (peer !== connection) return;
    if (res.status === 409) return leave(ticket ? 'Undangan terpakai, ditolak, atau kedaluwarsa. Minta link baru dari host.' : 'Ruang penuh atau host belum siap.');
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
