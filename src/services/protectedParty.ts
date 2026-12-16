import { invoke } from '@tauri-apps/api/core';
import type { PartyRoom, Control } from './partyRoom';
import { clockChannel, gatherIce, hostConnections, iceServers, type PartyInvite } from './watchParty';

interface Playback {
  episode: string;
  duration: number;
  time: number;
  paused: boolean;
  rate: number;
}

interface Options {
  session: PartyRoom;
  signal: AbortSignal;
  video?: HTMLVideoElement;
  manifest?: URL;
  status: (text: string) => void;
  failure: (reason: string) => void;
}

interface WindowShare {
  stream: MediaStream;
  linkPlayback: boolean;
}

function valid(p: Playback) {
  return p && typeof p.episode === 'string' && /^(?:[0-9]{1,16}|[0-9a-f]{64})$/.test(p.episode)
    && typeof p.paused === 'boolean' && Number.isFinite(p.time) && Number.isFinite(p.duration)
    && p.duration > 0 && p.duration <= 86400 && p.time >= 0 && p.time <= p.duration + 1
    && Number.isFinite(p.rate) && p.rate >= 0.25 && p.rate <= 4;
}

// Identify the same asset across different signed URLs. Never publish the path or license.
async function fingerprint(room: string, manifest?: URL) {
  if (!manifest) return '';
  const data = new TextEncoder().encode(room + manifest.origin + manifest.pathname);
  const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', data));
  return Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
}

function matches(a: Playback, b: Playback) {
  return a.episode === b.episode && Math.abs(a.duration - b.duration) < 2;
}

async function playback(video: HTMLVideoElement | undefined, episode: string, target: Playback | null) {
  if (!video) return invoke<Playback | null>('netflix_playback', { target });
  if (!video.readyState) return null;
  const read = () => ({
    episode, duration: video.duration, rate: video.playbackRate, time: video.currentTime,
    paused: video.paused || video.ended || (!target && (video.seeking || video.readyState < 3)),
  });
  if (target && matches(read(), target)) {
    if (target.paused && !video.paused) video.pause();
    if (!video.seeking && Math.abs(target.time - video.currentTime) > (target.paused ? 0.2 : 0.8)) {
      video.currentTime = Math.min(video.duration, target.time);
    }
    if (video.playbackRate !== target.rate) video.playbackRate = target.rate;
    if (!target.paused && video.paused) void video.play().catch(() => {});
  }
  return read();
}

const waiting = (video?: HTMLVideoElement) => video
  ? 'Waiting for a video with a fixed duration.'
  : 'Open Netflix and play an episode in Xish Play.';

export async function createParty(opts: Options, share?: WindowShare) {
  const { signal, status, video } = opts;
  const invite = await invoke<PartyInvite>('sync_room');
  const room = new URL(invite.url).pathname.split('/')[1]!;
  const episode = await fingerprint(room, opts.manifest);
  if (signal.aborted) return;
  // Only the separate, explicitly confirmed window picker can supply media.
  // Sync rooms always negotiate a data channel alone.
  let last: Playback | null = null;
  const connection = hostConnections(invite, share?.stream ?? null, opts.session, opts.failure, () => {
    if (share) publish(last);
  });
  signal.addEventListener('abort', connection.close, { once: true });
  function publish(state: Playback | null) {
    last = state;
    connection.send(JSON.stringify(share ? {
      ...state, windowShare: true,
      audio: share.stream.getAudioTracks().some(track => track.readyState === 'live'),
    } : state));
  }
  share?.stream.getAudioTracks()[0]?.addEventListener('ended', () => publish(last), { signal });
  if (share && !share.linkPlayback) return;
  let busy = false;
  let requested: Control | undefined;
  opts.session.onControl = command => {
    requested = command;
    void broadcast();
  };
  async function broadcast() {
    if (busy || signal.aborted) return;
    busy = true;
    try {
      let state = await playback(video, episode, null);
      if (signal.aborted) return;
      const command = requested;
      requested = undefined;
      if (state && valid(state) && command && command.episode === state.episode) {
        const target = { ...state };
        if (command.action === 'seek' && command.time !== undefined && command.time <= state.duration) {
          target.time = command.time;
        } else if (command.action !== 'seek') target.paused = command.action === 'pause';
        state = await playback(video, episode, target);
      }
      if (signal.aborted) return;
      const ready = state && valid(state) ? state : null;
      publish(ready);
      status(ready ? (ready.paused ? 'Paused' : 'Playing') : waiting(video));
    } catch (err) {
      if (!signal.aborted) {
        publish(null);
        status(String(err));
      }
    } finally { busy = false; }
  }
  const timer = window.setInterval(broadcast, 500);
  for (const event of ['playing', 'pause', 'seeked', 'ratechange', 'ended', 'waiting']) {
    video?.addEventListener(event, broadcast, { signal });
  }
  signal.addEventListener('abort', () => clearInterval(timer), { once: true });
  void broadcast();
}

export async function followParty(opts: Options, room: string, ticket: string, name: string, suggest: (episode: string) => void) {
  const { signal, status, failure, video } = opts;
  const episode = await fingerprint(room, opts.manifest);
  if (signal.aborted) return;
  const peer = new RTCPeerConnection({ iceServers });
  const channel = peer.createDataChannel(clockChannel);
  let busy = false;
  opts.session.follow(channel);
  let timer = 0;
  const timeout = (ms: number) => {
    clearTimeout(timer);
    timer = window.setTimeout(() => failure('Host unreachable. Check the code and your network.'), ms);
  };
  signal.addEventListener('abort', () => {
    clearTimeout(timer);
    channel.close();
    peer.close();
  }, { once: true });
  channel.onopen = () => { if (!signal.aborted) opts.session.state.online = true; };
  channel.onclose = () => { if (!signal.aborted) failure('Party ended or connection lost.'); };
  channel.onmessage = async ({ data }) => {
    if (signal.aborted || opts.session.receive(data) || busy || typeof data !== 'string' || data.length > 512) return;
    let target: Playback | null;
    try { target = JSON.parse(data); } catch { return; }
    if (target !== null && !valid(target)) return;
    timeout(15000);
    opts.session.state.clock = target;
    if (!target) {
      suggest('');
      return status('Waiting for the host to open a video.');
    }
    const netflix = target.episode.length <= 16;
    if (netflix !== (video === undefined)) return failure('Choose the same source as the host.');
    busy = true;
    try {
      const current = await playback(video, episode, target);
      if (signal.aborted) return;
      suggest(netflix && current?.episode !== target.episode ? target.episode : '');
      if (!current) return status(waiting(video));
      if (!matches(current, target)) return status('Open the same episode and version as the host.');
      if (!target.paused && current.paused) return status('Press play in your player to follow the host.');
      if (current.paused !== target.paused || current.rate !== target.rate || Math.abs(current.time - target.time) > 1) {
        return status('Trying to sync. The player may restrict controls.');
      }
      status(target.paused ? 'Synced · Host paused' : 'Synced · Following host');
    } catch (err) {
      if (!signal.aborted) {
        if (netflix) suggest(target.episode);
        status(String(err));
      }
    } finally { busy = false; }
  };
  timeout(80000);
  await peer.setLocalDescription(await peer.createOffer());
  await gatherIce(peer);
  if (signal.aborted) return;
  status('Waiting for host approval…');
  const sdp = await invoke<string>('join_sync', { room, ticket, name, sdp: peer.localDescription!.sdp });
  if (!signal.aborted) await peer.setRemoteDescription({ type: 'answer', sdp });
}
