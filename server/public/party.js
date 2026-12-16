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

function label(button, text) {
  button.title = text;
  button.setAttribute('aria-label', text);
}

function updateAudio() {
  el('audio').classList.toggle('audible', !video.muted);
  label(el('audio'), video.muted ? 'Nyalakan suara' : 'Bisukan');
}
video.addEventListener('volumechange', updateAudio);

function leave(message) {
  playerScreen.exit();
  clearTimeout(timer);
  const old = peer;
  peer = null;
  old?.close();
  video.srcObject = null;
  video.muted = true;
  updateAudio();
  el('title').textContent = 'Menunggu host';
  caption = '';
  showCaption();
  clearTimeout(toolsTimer);
  remote = latest = null;
  dragging = controls = false;
  el('messages').replaceChildren();
  el('message').value = '';
  el('leave').hidden = el('social').hidden = el('netflix').hidden = true;
  expand('chat', true);
  expand('react', false);
  updateControls();
  el('status').textContent = message;
  el('enter').disabled = false;
  el('join').hidden = false;
  el('room').hidden = true;
}

let ticket, companion, windowRoom, sharedWindow;
const defaultCompanion = el('companion').textContent;
const defaultIntro = el('intro').textContent;
let remote, latest, dragging = false, controls = false, toolsTimer;

// A second invitation to the same room can change just the URL fragment.
function readInvite() {
  if (peer) return;
  ticket = /^#(watch|sync|room)-([a-f0-9]{32})$/.exec(location.hash);
  windowRoom = ticket?.[1] === 'room';
  sharedWindow = null;
  companion = windowRoom || ticket?.[1] === 'sync';
  el('intro').textContent = !ticket ? defaultIntro : windowRoom
    ? 'Ikut mengobrol dan kendalikan pemutaran jika diizinkan. Tayangan muncul saat host berbagi jendela. Link berlaku satu kali.'
    : companion
    ? 'Pendamping nobar tanpa video. Ikut mengobrol dan kendalikan pemutar host jika diizinkan. Link berlaku satu kali.'
    : 'Undangan sekali pakai. Tunggu persetujuan host setelah bergabung.';
  el('screen').hidden = el('audio').hidden = el('actions').hidden = companion;
  el('cc').hidden = false;
  el('companion').textContent = windowRoom ? 'Host belum berbagi jendela.' : defaultCompanion;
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
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor(seconds / 60) % 60;
  const pad = value => String(value).padStart(2, '0');
  return (hours ? hours + ':' + pad(minutes) : minutes) + ':' + pad(seconds % 60);
}

function updateControls() {
  const interactive = controls && !!latest;
  const fixed = Number.isFinite(latest?.duration) && latest.duration > 0;
  el('playback').hidden = !interactive;
  el('permission').hidden = !ticket || controls || !latest;
  el('seek').hidden = !interactive || !fixed;
  if (el('seek').hidden) dragging = false;
  if (!dragging) {
    const duration = fixed ? ' / ' + clock(latest.duration) : '';
    const paused = latest?.paused && !interactive ? ' · Dijeda' : '';
    el('time').textContent = latest ? clock(latest.time) + duration + paused : '';
  }
  if (!latest) return;
  label(el('toggle'), latest.paused ? 'Putar' : 'Jeda');
  el('toggle').classList.toggle('playing', !latest.paused);
  el('forward').disabled = el('rewind').disabled = !fixed;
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
  el('time').textContent = clock(el('seek').value);
  el('seek').setAttribute('aria-valuetext', el('time').textContent);
};
el('seek').onchange = () => {
  dragging = false;
  command('seek', Number(el('seek').value));
};
el('seek').onpointercancel = () => { dragging = false; };

function showTools() {
  const screen = el('screen');
  if (!screen.classList.contains('expanded')) return;
  screen.classList.add('tools');
  clearTimeout(toolsTimer);
  toolsTimer = setTimeout(() => {
    if (dragging || el('controls').querySelector(':focus-visible')) showTools();
    else screen.classList.remove('tools');
  }, 3800);
}
el('screen').addEventListener('pointerdown', showTools);
el('screen').addEventListener('keydown', showTools);
video.addEventListener('screenmode', () => {
  const screen = el('screen');
  if (screen.classList.contains('expanded')) {
    screen.append(el('controls'));
    showTools();
  } else {
    el('permission').before(el('controls'));
    screen.classList.remove('tools');
    clearTimeout(toolsTimer);
  }
});

function expand(id, open) {
  const button = el(id);
  button.setAttribute('aria-expanded', String(open));
  el(button.getAttribute('aria-controls')).hidden = !open;
  if (id === 'chat' && open) {
    el('unread').textContent = '';
    el('messages').scrollTop = el('messages').scrollHeight;
  }
}
el('chat').onclick = () => expand('chat', el('thread').hidden);
el('react').onclick = () => expand('react', el('reactions').hidden);
el('compose').onsubmit = event => {
  event.preventDefault();
  const text = el('message').value.trim();
  if (text) send({ type: 'chat', text });
  el('message').value = '';
};
for (const text of ['❤️', '😂', '😮', '👏', '😭', '🔥']) {
  const button = document.createElement('button');
  button.textContent = text;
  button.onclick = () => {
    send({ type: 'chat', text, reaction: true });
    expand('react', false);
    el('react').focus({ preventScroll: true });
  };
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
    if (el('thread').hidden) {
      const unread = el('unread');
      unread.textContent = String(Number(unread.textContent) + 1);
    } else list.scrollTop = list.scrollHeight;
    return;
  }
  const shared = sharedWindow || (!companion && state?.windowShare === true ? state : null);
  el('cc').hidden = !!shared;
  el('audio').hidden = shared ? !shared.audio : companion;
  latest = state && Number.isFinite(state.time) ? state : null;
  updateControls();
  if (shared) {
    el('netflix').hidden = true;
    el('title').textContent = shared.audio ? 'Berbagi jendela' : 'Berbagi jendela · Tanpa audio';
    if (!latest) el('time').textContent = 'Langsung';
    return;
  }
  if (!latest) {
    el('netflix').hidden = true;
    el('title').textContent = 'Menunggu host';
    caption = '';
    showCaption();
    return;
  }
  const netflix = companion && /^\d{1,16}$/.test(state.episode);
  el('netflix').hidden = !netflix;
  if (netflix) {
    el('netflix').href = 'https://www.netflix.com/watch/' + state.episode;
  }
  el('title').textContent = companion ? (netflix ? 'Netflix' : 'Video terlindungi') : state.title;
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
      if ((companion && !windowRoom) || peer !== connection) return;
      stream.addTrack(track);
      if (video.srcObject) video.play().catch(() => {});
    };
    const channel = remote = connection.createDataChannel(companion ? 'xish-clock-v1' : 'sync');
    timer = setTimeout(() => leave('Koneksi gagal. Periksa jaringan dan coba lagi.'), 80000);
    channel.onopen = () => {
      if (peer !== connection) return;
      clearTimeout(timer);
      el('join').hidden = true;
      el('room').hidden = false;
      el('status').textContent = '';
      el('leave').hidden = false;
      el('social').hidden = !ticket;
      if (!companion) video.play().catch(() => {});
    };
    channel.onmessage = e => {
      if (peer !== connection || typeof e.data !== 'string' || e.data.length > 65536) return;
      try {
        const packet = JSON.parse(e.data);
        if (windowRoom && packet?.type === 'window') {
          sharedWindow = packet.active === true ? packet : null;
          el('screen').hidden = el('actions').hidden = !sharedWindow;
          el('companion').hidden = !!sharedWindow;
          if (sharedWindow) {
            if (!video.srcObject) video.srcObject = stream;
            video.play().catch(() => {});
          } else {
            playerScreen.exit();
            video.srcObject = null;
            video.muted = true;
            updateAudio();
            el('companion').textContent = packet.failed
              ? 'Tayangan tidak tersedia. Obrolan dan kontrol tetap aktif.'
              : 'Host berhenti berbagi jendela.';
          }
          render(latest);
        } else render(packet);
      } catch { /* Ignore malformed packets. */ }
    };
    channel.onclose = () => {
      if (peer === connection) leave('Sesi berakhir atau koneksi terputus.');
    };
    connection.onconnectionstatechange = () => {
      if (peer === connection && connection.connectionState === 'failed')
        leave('Koneksi langsung gagal. Coba jaringan lain.');
    };
    if (!companion || windowRoom) {
      connection.addTransceiver('audio', {direction:'recvonly'});
      connection.addTransceiver('video', {direction:'recvonly'});
    }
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
  updateAudio();
  video.play().catch(() => {});
};
el('cc').onclick = () => {
  const active = el('cc').getAttribute('aria-pressed') !== 'true';
  el('cc').setAttribute('aria-pressed', String(active));
  el('cc').title = active ? 'Matikan subtitle' : 'Nyalakan subtitle';
  showCaption();
};
window.addEventListener('pagehide', () => leave(''));
