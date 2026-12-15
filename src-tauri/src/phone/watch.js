'use strict';

const element = (id) => document.getElementById(id);
const video = document.querySelector('video');
const message = element('message');
const statusLine = element('status');
const captions = element('captions');
const download = element('download');
let captionsEnabled = true;
let library;
let show;
let episode;
let preparing;
let generation = 0;
let lastCheckpoint = 0;
let lastPosition = null;
let saving = Promise.resolve();

function time(seconds) {
  const total = Math.floor(seconds);
  return Math.floor(total / 60) + ':' + String(total % 60).padStart(2, '0');
}

function node(tag, text) {
  const item = document.createElement(tag);
  item.textContent = text;
  return item;
}

function frame(item) {
  const wrapper = node('span', '▶︎');
  wrapper.className = 'frame';
  if (item?.frame) {
    const image = document.createElement('img');
    image.alt = '';
    image.loading = 'lazy';
    image.src = 'frame/' + item.id;
    image.onerror = () => { wrapper.textContent = '▶︎'; };
    wrapper.replaceChildren(image);
  }
  return wrapper;
}

function renderHome() {
  const query = element('search').value.trim().toLowerCase();
  const grid = element('grid');
  grid.replaceChildren();
  let latest;
  for (const series of library.shows) {
    if (query && !series.title.toLowerCase().includes(query) &&
        !series.episodes.some((item) => item.title.toLowerCase().includes(query))) continue;

    const card = document.createElement('button');
    card.className = 'card';
    const count = series.episodes.length;
    const subtitle = series.episodes[0].label === 'Film' ? 'Film' : count + ' episode';
    card.append(frame(series.episodes.find((item) => item.frame)), node('strong', series.title), node('small', subtitle));
    card.onclick = () => openSeries(series);
    grid.append(card);

    for (const item of series.episodes) {
      if (!item.finished && item.position > 0 && (!latest || item.watched > latest.item.watched)) {
        latest = { series, item };
      }
    }
  }
  element('count').textContent = grid.childElementCount ? grid.childElementCount + ' judul' :
    query ? 'Judul tidak ditemukan' : 'Koleksi kosong';
  element('recent').hidden = !latest || !!query;
  if (latest) {
    const { series, item } = latest;
    const info = node('span', series.title);
    info.append(node('small', item.label + ' · ' + time(item.position) + ' / ' + time(item.duration)));
    element('resume').replaceChildren(frame(item), info);
    element('resume').onclick = () => {
      openSeries(series);
      play(item, true);
    };
  }
}

function downloadInfo(item) {
  const format = item.ext.toUpperCase();
  if (!item.size) return format;
  const mb = item.size / 1e6;
  const size = (mb >= 1000 ? mb / 1000 : mb).toLocaleString('id-ID', { maximumFractionDigits: 1 });
  return format + ' · ' + size + (mb >= 1000 ? ' GB' : ' MB');
}

function renderEpisodes() {
  const list = element('episodes');
  list.replaceChildren();
  element('listTitle').textContent = show.episodes[0].label === 'Film' ? 'Film' : 'Episode';
  for (const item of show.episodes) {
    const button = document.createElement('button');
    button.className = 'episode';
    if (item === episode) button.setAttribute('aria-current', 'true');
    const label = node('span', item.title);
    const details = [item.label];
    if (item.filler) details.push('Filler');
    if (item.finished) details.push('Selesai');
    else if (item.position > 0) details.push(time(item.position) + ' / ' + time(item.duration));
    label.append(node('small', details.join(' · ')));
    button.append(label, node('span', '▶︎'));
    button.onclick = () => play(item);
    const link = document.createElement('a');
    link.href = 'download/' + item.id;
    link.download = '';
    link.className = 'download';
    link.setAttribute('aria-label', 'Download ' + item.title + ' · ' + downloadInfo(item));
    link.append(download.querySelector('svg').cloneNode(true));
    const row = document.createElement('div');
    row.className = 'episode-row';
    row.append(button, link);
    list.append(row);
  }
}

function openSeries(series) {
  show = series;
  element('home').hidden = true;
  element('detail').hidden = false;
  element('showTitle').textContent = show.title;
  history.pushState({ detail: true }, '');
  renderEpisodes();
  window.scrollTo(0, 0);
}

function resetPlayer() {
  playerScreen.exit();
  element('cue').textContent = '';
  checkpoint();
  generation++;
  preparing?.abort();
  episode = null;
  video.pause();
  video.replaceChildren();
  video.removeAttribute('src');
  video.removeAttribute('poster');
  video.load();
  element('player').hidden = true;
  lastPosition = null;
}

function home() {
  resetPlayer();
  show = null;
  element('detail').hidden = true;
  element('home').hidden = false;
  renderHome();
}

function checkpoint() {
  const current = episode;
  const duration = video.duration;
  const position = video.currentTime;
  if (!current || video.seeking || !Number.isFinite(duration) || !Number.isFinite(position) ||
      duration <= 0 || position <= 0 || lastPosition === position) return;
  lastPosition = position;
  lastCheckpoint = Date.now();
  current.position = position;
  current.duration = duration;
  current.watched = new Date().toISOString();
  saving = saving.then(async () => {
    const response = await fetch('progress/' + current.id, {
      method: 'POST', keepalive: true, headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ position: Math.min(position, duration), duration }),
    });
    if (!response.ok) throw new Error();
    const result = await response.json();
    current.finished = result.isFinished;
    current.watched = result.lastWatchedAt;
    if (episode === current) renderEpisodes();
    if (!show) renderHome();
  }).catch(() => {
    if (episode === current) lastPosition = null;
    message.textContent = 'Progres belum tersimpan. Periksa koneksi ke PC dan sesi berbagi.';
  });
}

async function play(item, resume = library.autoResume, encode = false) {
  const from = resume && !item.finished ? item.position : 0;
  resetPlayer();
  const request = generation;
  episode = item;
  download.href = 'download/' + item.id;
  download.querySelector('small').textContent = downloadInfo(item);
  renderEpisodes();
  element('player').hidden = false;
  captions.disabled = true;
  captions.textContent = 'Subtitle';
  captions.setAttribute('aria-pressed', 'false');
  element('compatibility').disabled = encode;
  element('compatibility').hidden = false;
  statusLine.textContent = '';
  const next = show.episodes.find((other) => other.id === item.next);
  element('next').hidden = !next;
  element('next').onclick = () => play(next);
  element('showTitle').scrollIntoView({block: 'start'});
  if (item.frame) video.poster = 'frame/' + item.id;
  let source = 'video/' + item.id;
  if (encode || !['mp4', 'm4v', 'webm', 'mov'].includes(item.ext)) {
    statusLine.textContent = encode ? 'PC sedang mengonversi video ke MP4. Proses ini bisa memakan beberapa menit.'
      : 'PC sedang menyiapkan video untuk HP…';
    preparing = new AbortController();
    try {
      const result = await fetch('prepare/' + item.id, {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ encode }), signal: preparing.signal,
      });
      if (request !== generation) return;
      if (result.ok) source = 'converted/' + item.id;
      else if (result.status === 409) {
        statusLine.textContent = 'PC sedang menyiapkan video lain. Pilih episode lagi sebentar lagi.';
        return;
      } else if (encode) {
        statusLine.textContent = result.status === 503 ? 'FFmpeg tidak ditemukan di PC.' :
          'Konversi gagal. Periksa file, FFmpeg, dan ruang kosong di PC.';
        element('compatibility').disabled = false;
        return;
      }
    } catch {
      if (request === generation) statusLine.textContent = 'Koneksi ke PC terputus. Pilih episode untuk mencoba lagi.';
      return;
    }
  }
  if (request !== generation) return;
  element('compatibility').hidden = encode;
  statusLine.textContent = '';
  video.onloadedmetadata = () => {
    if (request === generation && from > 0 && from < video.duration) video.currentTime = from;
  };
  video.src = source;
  updateCaptions();
  lastCheckpoint = Date.now();
  video.play().catch((error) => {
    if (request === generation && error.name === 'NotAllowedError') statusLine.textContent = 'Ketuk tombol putar pada video.';
  });
}

video.addEventListener('timeupdate', () => {
  if (!video.paused && Date.now() - lastCheckpoint >= library.interval * 1000) checkpoint();
});
video.addEventListener('pause', checkpoint);
video.addEventListener('ended', checkpoint);
video.addEventListener('playing', () => { statusLine.textContent = ''; });
video.addEventListener('error', () => {
  if (!episode || !video.hasAttribute('src')) return;
  statusLine.textContent = element('compatibility').hidden
    ? 'Video gagal diputar. Periksa koneksi dan sesi di PC.'
    : 'Video tidak bisa diputar langsung. Coba Mode kompatibel dengan FFmpeg di PC.';
});
document.addEventListener('visibilitychange', () => { if (document.hidden) checkpoint(); });
window.addEventListener('pagehide', checkpoint);
element('compatibility').onclick = () => {
  checkpoint();
  play(episode, true, true);
};
function renderCaptions() {
  const track = video.querySelector('track')?.track;
  const overlay = element('cue');
  if (!track || !captionsEnabled) {
    if (track) track.mode = 'disabled';
    overlay.textContent = '';
    return;
  }
  // Keep cues timed by the media element even when the browser cannot
  // composite native captions over fullscreen video.
  const mode = playerScreen.expanded ? 'hidden' : 'showing';
  if (track.mode !== mode) track.mode = mode;
  const active = playerScreen.expanded ? track.activeCues : null;
  overlay.textContent = active ? Array.from(active, cue =>
    cue.getCueAsHTML?.().textContent ?? cue.text).join('\n') : '';
}
video.addEventListener('screenmode', renderCaptions);
video.addEventListener('seeked', () => { if (playerScreen.expanded) renderCaptions(); });

function updateCaptions() {
  const current = video.querySelector('track');
  captions.disabled = false;
  if (!captionsEnabled || current) {
    renderCaptions();
    captions.setAttribute('aria-pressed', String(captionsEnabled));
    captions.textContent = captionsEnabled ? 'Subtitle aktif' : 'Subtitle mati';
    return;
  }
  const track = document.createElement('track');
  track.kind = 'subtitles';
  track.label = 'Subtitle';
  track.srclang = 'und';
  track.src = 'subtitles/' + episode.id;
  track.default = true;
  captions.disabled = true;
  captions.textContent = 'Memuat subtitle…';
  const unavailable = () => {
    if (!track.isConnected) return;
    track.remove();
    element('cue').textContent = '';
    captions.disabled = false;
    captions.textContent = 'Subtitle tidak tersedia · Coba lagi';
  };
  track.onerror = unavailable;
  track.onload = () => {
    if (!track.isConnected) return;
    if (!track.track.cues?.length) return unavailable();
    updateCaptions();
  };
  video.append(track);
  track.track.oncuechange = () => {
    if (track.isConnected && playerScreen.expanded) renderCaptions();
  };
  renderCaptions();
}
captions.onclick = () => {
  captionsEnabled = captions.getAttribute('aria-pressed') !== 'true';
  updateCaptions();
};
element('back').onclick = () => history.back();
window.addEventListener('popstate', () => { if (show) home(); });
element('search').oninput = renderHome;
element('refresh').onclick = async () => {
  checkpoint();
  await saving;
  location.reload();
};

fetch('library').then(async (response) => {
  if (!response.ok) throw new Error();
  library = await response.json();
  message.textContent = '';
  home();
}).catch(() => {
  message.textContent = 'Koleksi tidak bisa dimuat. Pastikan PC masih berbagi lalu pindai QR lagi.';
});
