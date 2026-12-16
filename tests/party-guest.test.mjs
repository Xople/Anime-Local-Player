import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { test } from 'node:test';
import assert from 'node:assert/strict';

const partyScript = readFileSync(new URL('../server/public/party.js', import.meta.url), 'utf8');

function makeElement(id = '') {
  const listeners = new Map();
  const attrs = new Map();
  const classes = new Set();
  const el = {
    id,
    hidden: false,
    disabled: false,
    value: '',
    title: '',
    href: '',
    max: 0,
    textContent: '',
    scrollTop: 0,
    scrollHeight: 0,
    children: [],
    get childElementCount() { return this.children.length; },
    get firstChild() { return this.children[0]; },
    classList: {
      toggle(name, force) {
        const next = force === undefined ? !classes.has(name) : Boolean(force);
        if (next) classes.add(name);
        else classes.delete(name);
        return next;
      },
      add(name) { classes.add(name); },
      remove(name) { classes.delete(name); },
      contains(name) { return classes.has(name); },
    },
    setAttribute(name, value) { attrs.set(name, String(value)); },
    getAttribute(name) { return attrs.get(name) ?? null; },
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    dispatch(type, event = {}) {
      for (const fn of listeners.get(type) ?? []) fn(event);
    },
    append(...nodes) { this.children.push(...nodes); },
    before() {},
    remove() {},
    replaceChildren() { this.children = []; },
    querySelector() { return null; },
    focus() {},
    click() { this.onclick?.(); },
    requestSubmit() { this.onsubmit?.({ preventDefault() {} }); },
    closest() { return null; },
  };
  return el;
}

class FakeMediaStream {
  constructor(tracks = []) {
    this._tracks = [...tracks];
  }
  getTracks() { return [...this._tracks]; }
  getAudioTracks() { return this._tracks.filter(t => t.kind === 'audio'); }
  getVideoTracks() { return this._tracks.filter(t => t.kind === 'video'); }
  addTrack(track) { this._tracks.push(track); }
}

function makeTrack(kind, muted = false) {
  const listeners = new Map();
  return {
    kind,
    muted,
    enabled: true,
    readyState: 'live',
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    emit(type) {
      if (type === 'unmute') this.muted = false;
      for (const fn of listeners.get(type) ?? []) fn();
    },
  };
}

function createGuestEnv(t) {
  const ids = [
    'cc', 'cue', 'audio', 'unmute', 'resume', 'title', 'messages', 'message', 'leave', 'social',
    'netflix', 'status', 'enter', 'join', 'room', 'companion', 'intro', 'screen', 'actions',
    'playback', 'permission', 'seek', 'time', 'toggle', 'forward', 'rewind', 'controls',
    'chat', 'thread', 'unread', 'react', 'reactions', 'compose', 'name',
  ];
  const elements = new Map(ids.map(id => [id, makeElement(id)]));
  elements.get('cc').setAttribute('aria-pressed', 'true');
  elements.get('chat').setAttribute('aria-controls', 'thread');
  elements.get('react').setAttribute('aria-controls', 'reactions');

  let playCalls = 0;
  let playBehavior = () => Promise.resolve();
  let frameCb = null;
  let frameHandle = 0;

  const video = makeElement('video');
  video.muted = true;
  video.paused = true;
  video.readyState = 4;
  video.srcObject = null;
  video.getBoundingClientRect = () => ({ width: 640, height: 360, top: 20, bottom: 380 });
  video.requestVideoFrameCallback = cb => {
    frameCb = cb;
    return ++frameHandle;
  };
  video.cancelVideoFrameCallback = () => { frameCb = null; };
  video.play = () => {
    playCalls++;
    const result = playBehavior(video);
    return Promise.resolve(result).then(() => {
      video.paused = false;
      video.dispatch('playing');
    });
  };

  let activePeer = null;
  let activeChannel = null;
  let framesDecoded = 0;

  class FakePeerConnection {
    constructor() {
      activePeer = this;
      this.iceGatheringState = 'complete';
      this.connectionState = 'connected';
      this.localDescription = { sdp: 'v=0\r\n' };
    }
    addTransceiver() {}
    createDataChannel() {
      activeChannel = {
        readyState: 'open',
        bufferedAmount: 0,
        send() {},
      };
      return activeChannel;
    }
    async createOffer() { return { sdp: 'v=0\r\n' }; }
    async setLocalDescription(desc) { this.localDescription = desc; }
    async setRemoteDescription() {}
    async getStats() {
      return new Map([['v', { type: 'inbound-rtp', kind: 'video', framesDecoded }]]);
    }
    close() {}
  }

  const docListeners = new Map();
  const winListeners = new Map();
  const intervals = [];
  const timeouts = [];
  const document = {
    hidden: false,
    getElementById: id => elements.get(id),
    querySelector: sel => (sel === 'video' ? video : null),
    createElement: tag => makeElement(tag),
    createTextNode: text => ({ text }),
    addEventListener(type, fn) {
      if (!docListeners.has(type)) docListeners.set(type, []);
      docListeners.get(type).push(fn);
    },
  };
  const windowObj = {
    innerHeight: 800,
    addEventListener(type, fn) {
      if (!winListeners.has(type)) winListeners.set(type, []);
      winListeners.get(type).push(fn);
    },
  };
  const playerScreen = {
    nativeVideo: false,
    exit() {
      elements.get('screen').classList.remove('expanded');
      video.dispatch('screenmode');
    },
  };

  const ctx = {
    document,
    window: windowObj,
    location: { hash: '#room-' + 'a'.repeat(32), pathname: '/room/join', protocol: 'https:' },
    sessionStorage: { getItem: () => null, setItem() {}, removeItem() {} },
    RTCPeerConnection: FakePeerConnection,
    MediaStream: FakeMediaStream,
    fetch: async () => ({ ok: true, status: 200, text: async () => 'v=0\r\n' }),
    playerScreen,
    setTimeout: (fn, ms) => {
      const entry = { fn, ms, cleared: false };
      timeouts.push(entry);
      return entry;
    },
    clearTimeout: entry => { if (entry) entry.cleared = true; },
    setInterval: (fn, ms) => {
      const entry = { fn, ms, cleared: false };
      intervals.push(entry);
      return entry;
    },
    clearInterval: entry => { if (entry) entry.cleared = true; },
  };
  runInNewContext(partyScript, ctx);

  async function joinRoom() {
    await elements.get('join').onsubmit({ preventDefault() {} });
    activeChannel.onopen();
    const audioTrack = makeTrack('audio', true);
    const videoTrack = makeTrack('video', true);
    activePeer.ontrack({ track: audioTrack });
    activePeer.ontrack({ track: videoTrack });
    return { audioTrack, videoTrack };
  }

  function flushTimeouts() {
    const pending = timeouts.splice(0, timeouts.length);
    for (const entry of pending) {
      if (!entry.cleared) entry.fn();
    }
  }

  async function runFreezeTick() {
    for (const entry of intervals) {
      if (!entry.cleared) await entry.fn();
    }
  }

  t.after(() => {
    for (const entry of intervals) entry.cleared = true;
    for (const entry of timeouts) entry.cleared = true;
  });

  return {
    elements,
    video,
    playerScreen,
    joinRoom,
    flushTimeouts,
    runFreezeTick,
    get channel() { return activeChannel; },
    get playCalls() { return playCalls; },
    setPlayBehavior(fn) { playBehavior = fn; },
    setFramesDecoded(n) { framesDecoded = n; },
    tickRenderedFrame() { frameCb?.(); },
  };
}

test('exiting fullscreen automatically resumes sharescreen playback', async t => {
  const env = createGuestEnv(t);
  const { videoTrack } = await env.joinRoom();
  videoTrack.emit('unmute');
  env.channel.onmessage({ data: JSON.stringify({ type: 'window', active: true, audio: true }) });
  await Promise.resolve();
  assert.equal(env.video.paused, false);

  // Browser pauses video when exiting fullscreen (e.g. iOS webkitendfullscreen).
  env.video.paused = true;
  env.video.dispatch('screenmode');
  await Promise.resolve();
  assert.equal(env.video.paused, false);
  assert.equal(env.elements.get('resume').hidden, true);

  // Also catches delayed pause right after exiting fullscreen.
  env.video.paused = true;
  env.video.dispatch('pause');
  env.flushTimeouts();
  await Promise.resolve();
  assert.equal(env.video.paused, false);
});

test('autoplay failure falls back to muted playback and shows resume button if still blocked', async t => {
  const env = createGuestEnv(t);
  await env.joinRoom();
  env.setPlayBehavior(v => (v.muted ? Promise.resolve() : Promise.reject(new Error('blocked'))));
  env.video.muted = false;
  env.channel.onmessage({ data: JSON.stringify({ type: 'window', active: true, audio: true }) });
  await new Promise(r => setImmediate(r));
  assert.equal(env.video.muted, true);
  assert.equal(env.video.paused, false);
  assert.equal(env.elements.get('resume').hidden, true);

  // If even muted autoplay is blocked (e.g. Low Power Mode), show #resume button.
  env.video.paused = true;
  env.setPlayBehavior(() => Promise.reject(new Error('low-power')));
  env.video.dispatch('screenmode');
  await new Promise(r => setImmediate(r));
  assert.equal(env.elements.get('resume').hidden, false);

  // Tapping #resume starts video and hides the overlay.
  env.setPlayBehavior(() => Promise.resolve());
  env.elements.get('resume').onclick({ stopPropagation() {} });
  await new Promise(r => setImmediate(r));
  assert.equal(env.video.paused, false);
  assert.equal(env.elements.get('resume').hidden, true);
});

test('inline freeze watchdog rebinds stream only when frames decode without painting', async t => {
  const env = createGuestEnv(t);
  const { videoTrack } = await env.joinRoom();
  videoTrack.emit('unmute');
  env.channel.onmessage({ data: JSON.stringify({ type: 'window', active: true, audio: false }) });
  await new Promise(r => setImmediate(r));
  const initialStream = env.video.srcObject;
  assert.ok(initialStream);

  // Host paused (framesDecoded constant): watchdog must NOT rebind.
  env.setFramesDecoded(100);
  await env.runFreezeTick();
  await env.runFreezeTick();
  await env.runFreezeTick();
  assert.equal(env.video.srcObject, initialStream);

  // Live frames decoding while rendered frames freeze at 0 new paints -> rebinds!
  env.setFramesDecoded(160);
  await env.runFreezeTick();
  env.setFramesDecoded(220);
  await env.runFreezeTick();
  assert.notEqual(env.video.srcObject, initialStream);

  // When rendered frames advance normally, watchdog does NOT rebind.
  const recovered = env.video.srcObject;
  env.setFramesDecoded(280);
  env.tickRenderedFrame();
  await env.runFreezeTick();
  env.setFramesDecoded(340);
  env.tickRenderedFrame();
  await env.runFreezeTick();
  assert.equal(env.video.srcObject, recovered);
});
