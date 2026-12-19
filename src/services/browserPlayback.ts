import { invoke } from '@tauri-apps/api/core';
import type { Control, PartyRoom } from './partyRoom';
import { gatherIce, hostConnections, type PartyInvite } from './watchParty';

export interface BrowserClock { time: number; duration: number; paused: boolean }

export async function browserPlayback(video: HTMLVideoElement, url: URL, signal: AbortSignal,
  fail: (reason: string) => void, update: (clock: BrowserClock) => void) {
  const id = crypto.randomUUID();
  const pc = new RTCPeerConnection({ iceServers: [] });
  const channel = pc.createDataChannel('playback');
  const stream = new MediaStream();
  let party: ReturnType<typeof hostConnections> | undefined;
  let clock: BrowserClock | undefined;
  const close = () => { void invoke('cancel_page_video', { id }).catch(() => {}); };
  const error = () => { if (!signal.aborted) fail('Could not play the video in WebView2. Check access and try again.'); };
  const timer = window.setTimeout(error, 35000);
  signal.addEventListener('abort', () => {
    clearTimeout(timer);
    party?.close();
    pc.close();
    video.srcObject = null;
    close();
  }, { once: true });
  video.addEventListener('loadeddata', () => clearTimeout(timer), { once: true, signal });
  pc.onconnectionstatechange = () => { if (pc.connectionState === 'failed') error(); };
  channel.onclose = error;
  pc.ontrack = ({ track }) => stream.addTrack(track);
  pc.addTransceiver('video', { direction: 'recvonly' });
  pc.addTransceiver('audio', { direction: 'recvonly' });
  let title = '';
  const sync = () => { if (clock) party?.send(JSON.stringify({ ...clock, title })); };
  const send = (command: Control) => {
    if (channel.readyState === 'open') channel.send(JSON.stringify(command));
  };
  channel.onmessage = ({ data }) => {
    if (signal.aborted || typeof data !== 'string' || data.length > 512) return;
    let sample;
    try { sample = JSON.parse(data); } catch { return; }
    if (sample?.error) return error();
    if (!Number.isFinite(sample?.duration) || sample.duration <= 0 ||
        !Number.isFinite(sample.time) || sample.time < 0 || typeof sample.paused !== 'boolean') return;
    clock = { time: sample.time, duration: sample.duration, paused: sample.paused };
    update(clock);
    sync();
    if (clock.paused && clock.time >= clock.duration) video.pause();
  };
  try {
    await pc.setLocalDescription(await pc.createOffer());
    await gatherIce(pc);
    if (signal.aborted) return;
    const sdp = await invoke<string>('find_page_video', { url: url.href, id, offer: pc.localDescription!.sdp });
    if (signal.aborted) { close(); return; }
    await pc.setRemoteDescription({ type: 'answer', sdp });
    if (signal.aborted) return;
    video.addEventListener('play', () => send({ action: 'play' }), { signal });
    video.addEventListener('pause', () => send({ action: 'pause' }), { signal });
    video.srcObject = stream;
    void video.play().catch(error);
    return {
      seek(time: number) { send({ action: 'seek', time }); },
      host(room: PartyInvite, session: PartyRoom, name: string) {
        title = name;
        party = hostConnections(room, stream, session, fail, sync);
        session.onControl = command => {
          if (command.action === 'pause') video.pause();
          else if (command.action === 'play') void video.play().catch(sync);
          else send(command);
        };
      },
    };
  } catch { error(); }
}
