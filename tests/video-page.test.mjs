import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { canInspectPage, isVjobaio, needsBrowserPlayback } from '../src/services/videoStream.ts';

const script = readFileSync(new URL('../src-tauri/src/commands/video_page.js', import.meta.url), 'utf8');
function find({ item, videos = [], resources = [], meta = [] } = {}) {
  return vm.runInNewContext(script, {
    URL,
    window: { jwplayer: () => ({ getPlaylistItem: () => item }) },
    document: {
      baseURI: 'https://player.example.org/embed/123',
      querySelectorAll: selector => selector === 'video' ? videos : meta,
    },
    performance: { getEntriesByType: () => resources },
  });
}

test('Vjobaio embeds are automatic, other web pages use explicit detection', () => {
  const embed = new URL('https://vjobaio.com/e/YbaPVBzgOJxz0');
  assert.equal(isVjobaio(embed), true);
  assert.equal(canInspectPage(embed), false);
  assert.equal(isVjobaio(new URL('https://vjobaio.com.example.org/e/123')), false);
  assert.equal(canInspectPage(new URL('https://player.example.org/embed/123')), true);
  for (const url of ['https://youtu.be/abc', 'https://sixma.cloud/d/abc', 'https://serverhoss.com/e/example', 'https://cdn.example.org/live.m3u8?token=x']) {
    assert.equal(canInspectPage(new URL(url)), false);
  }
});

test('JW Player playlist takes precedence over individual rendition requests', () => {
  assert.equal(find({ item: { file: '/master.m3u8?key=abc' }, resources: [{ name: '/low.m3u8' }] }),
    'https://player.example.org/master.m3u8?key=abc');
});

test('finds HTML video sources, metadata and HLS behind a blob', () => {
  const video = { currentSrc: 'blob:https://player.example.org/123', querySelectorAll: () => [] };
  assert.equal(find({ videos: [video], resources: [{ name: '/master.m3u8' }] }), 'https://player.example.org/master.m3u8');
  assert.equal(find({ videos: [{ ...video, querySelectorAll: () => [{ src: '/clip.webm' }] }] }), 'https://player.example.org/clip.webm');
  assert.equal(find({ meta: [{ content: '/movie.mp4' }] }), 'https://player.example.org/movie.mp4');
  assert.equal(find({ item: { file: 'javascript:alert(1)' }, videos: [video] }), null);
});

test('session-bound MP4 playback only applies to the intended HTTPS origin', () => {
  assert.equal(needsBrowserPlayback(new URL('https://cdn.acezimg.com/example.MP4?ref=abc')), true);
  for (const input of ['https://example.com/movie.mp4', 'https://cdn.acezimg.com.evil.org/movie.mp4',
    'http://cdn.acezimg.com/video.mp4', 'https://cdn.acezimg.com:8443/a.mp4', 'https://cdn.acezimg.com/live.m3u8']) {
    assert.equal(needsBrowserPlayback(new URL(input)), false);
  }
});

test('browser playback reports source time and bounds guest seeks', async () => {
  const playback = readFileSync(new URL('../src-tauri/src/commands/browser_playback.js', import.meta.url), 'utf8');
  let peer;
  class LocalPeer {
    constructor() { peer = this; }
    async setRemoteDescription() {}
    async createAnswer() { return { sdp: 'answer' }; }
    async setLocalDescription(desc) { this.localDescription = desc; this.iceGatheringState = 'complete'; }
    close() { this.closed = true; }
  }
  const video = {
    readyState: 0, currentTime: 0, duration: 50, videoWidth: 640, paused: true,
    captureStream: () => ({ getTracks: () => [] }),
    async play() { this.paused = false; },
    pause() { this.paused = true; },
    addEventListener() {},
  };
  const start = vm.runInNewContext(playback, {
    window: { addEventListener() {} }, document: { querySelector: () => video }, RTCPeerConnection: LocalPeer,
  });
  assert.equal(start('offer'), null);
  assert.equal(peer, undefined);
  video.readyState = 4;
  start('offer');
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(start('offer'), 'answer');
  assert.equal(video.muted, true);
  let sample;
  const channel = { readyState: 'open', bufferedAmount: 0, send: data => { sample = JSON.parse(data); } };
  peer.ondatachannel({ channel });
  const send = (action, time) => channel.onmessage({ data: JSON.stringify({ action, time }) });
  send('pause');
  assert.equal(sample.paused, true);
  send('seek', 80);
  assert.equal(sample.time, 50);
  send('seek', -1);
  assert.equal(sample.time, 0);
  send('play');
  assert.equal(sample.paused, false);
  channel.onclose();
  assert.ok(peer.closed && video.paused);
});
