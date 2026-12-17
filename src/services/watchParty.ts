import { PartyRoom } from './partyRoom';

export interface PartyInvite { url: string; local: string; secret: string | null }
interface Offer { ticket?: string; name: string; sdp: string }
interface Viewer { peer: RTCPeerConnection; channel?: RTCDataChannel; id: string; expiry: number }

export function hostParty(
  room: PartyInvite,
  player: HTMLVideoElement,
  title: string,
  session: PartyRoom,
  onError: (reason: string) => void,
) {
  const capture = player as HTMLVideoElement & { captureStream(): MediaStream };
  const media = capture.captureStream();
  if (!media.getVideoTracks().length) throw new Error('Unable to capture video. Try compatibility mode.');
  const connection = hostConnections(room, media, session, onError, sync);
  session.onControl = ({ action, time }) => {
    if (action === 'play') void player.play().catch(sync);
    if (action === 'pause') player.pause();
    if (action === 'seek' && time !== undefined && Number.isFinite(player.duration) && time <= player.duration) {
      player.currentTime = time;
    }
    sync();
  };
  function sync() {
    const cues = player.querySelector('track')?.track.activeCues;
    const cue = cues ? Array.from(cues, c => (c as VTTCue).getCueAsHTML().textContent).join('\n') : '';
    const state = JSON.stringify({ title, time: player.currentTime, paused: player.paused, duration: player.duration, cue });
    connection.send(state);
  }
  const timer = window.setInterval(sync, 500);
  const track = player.querySelector('track')?.track;
  track?.addEventListener('cuechange', sync);
  const events = ['play', 'pause', 'seeked', 'ended'];
  for (const event of events) player.addEventListener(event, sync);
  return () => {
    connection.close();
    clearInterval(timer);
    for (const event of events) player.removeEventListener(event, sync);
    track?.removeEventListener('cuechange', sync);
    for (const track of media.getTracks()) track.stop();
  };
}

export const clockChannel = 'xish-clock-v1';
export const iceServers = [{ urls: 'stun:stun.cloudflare.com:3478' }];

export async function gatherIce(peer: RTCPeerConnection) {
  if (peer.iceGatheringState === 'complete') return;
  await new Promise<void>(resolve => {
    const timer = window.setTimeout(finish, 4500);
    function finish() {
      clearTimeout(timer);
      peer.onicegatheringstatechange = null;
      resolve();
    }
    peer.onicegatheringstatechange = () => {
      if (peer.iceGatheringState === 'complete') finish();
    };
  });
}

// Netflix phone guests reserve two empty senders. The same connection carries
// chat and playback whether the host is sharing a window or not.
export function hostConnections(
  { local, url, secret }: PartyInvite,
  media: MediaStream | null,
  session: PartyRoom,
  onError: (reason: string) => void,
  onConnected?: () => void,
) {
  const viewers = new Set<Viewer>();
  const signal = new AbortController();
  let pollTimer = 0;
  let socket: WebSocket | undefined;
  let attempts = 0;
  let handshake = 0;
  let sharedWindow: MediaStream | null = null;

  async function tuneVideo(sender: RTCRtpSender) {
    const params = sender.getParameters();
    if (!params.encodings?.length) return;
    const videoGuests = [...viewers].filter(v => v.peer.getTransceivers().length > 0).length;
    const maxBitrate = Math.min(10000000, Math.floor(20000000 / Math.max(1, videoGuests)));
    params.degradationPreference = 'maintain-framerate';
    for (const encoding of params.encodings) {
      encoding.maxFramerate = 60;
      encoding.maxBitrate = maxBitrate;
      encoding.scaleResolutionDownBy = 1;
    }
    await sender.setParameters(params);
  }

  function preferVideoCodecs(transceiver: RTCRtpTransceiver) {
    const codecs = RTCRtpSender.getCapabilities?.('video')?.codecs;
    if (!codecs?.length || !transceiver.setCodecPreferences) return;
    const rank = (mime: string) => {
      switch (mime.toLowerCase()) {
        case 'video/h264': return 0;
        case 'video/vp9': return 1;
        case 'video/av1': return 2;
        case 'video/vp8': return 3;
        default: return 4;
      }
    };
    const ordered = [...codecs].sort((a, b) => rank(a.mimeType) - rank(b.mimeType));
    try { transceiver.setCodecPreferences(ordered); } catch { /* Keep default codec order if unsupported. */ }
  }

  async function tuneAudio(sender: RTCRtpSender) {
    const params = sender.getParameters();
    if (!params.encodings?.length) return;
    for (const encoding of params.encodings) encoding.maxBitrate = 128000;
    await sender.setParameters(params);
  }

  function tuneViewers() {
    if (!sharedWindow) return;
    for (const { peer } of viewers) {
      for (const sender of peer.getSenders()) {
        // Older engines may only support the capture constraints.
        if (sender.track?.kind === 'video') void tuneVideo(sender).catch(() => {});
        else if (sender.track?.kind === 'audio') void tuneAudio(sender).catch(() => {});
      }
    }
  }

  async function updateWindow(viewer: Viewer) {
    const { channel, peer } = viewer;
    if (channel?.readyState !== 'open') return;
    const transceivers = peer.getTransceivers();
    if (!transceivers.length) return; // Desktop sync guests only exchange timing and chat.
    const stream = sharedWindow;
    const tracks = stream?.getTracks().filter(t => t.readyState === 'live') ?? [];
    const results = await Promise.allSettled(transceivers.map(({ sender, receiver }) =>
      sender.replaceTrack(tracks.find(t => t.kind === receiver.track.kind) ?? null)));
    if (!viewers.has(viewer) || sharedWindow !== stream || channel.readyState !== 'open') return;
    const failed = results.some(result => result.status === 'rejected');
    if (stream && !failed) tuneViewers();
    try {
      // Avoid leaving a partial stream active if one track could not be sent.
      if (failed) await Promise.all(transceivers.map(({ sender }) => sender.replaceTrack(null)));
      if (sharedWindow !== stream) return;
      channel.send(JSON.stringify({
        type: 'window', failed, active: !failed && tracks.some(t => t.kind === 'video'),
        audio: !failed && tracks.some(t => t.kind === 'audio'),
      }));
    } catch {
      remove(viewer);
    }
  }

  function setWindow(stream: MediaStream | null) {
    if (!session.windowSharing || signal.signal.aborted) return;
    sharedWindow = stream;
    for (const viewer of viewers) void updateWindow(viewer);
  }

  function remove(viewer: Viewer) {
    if (!viewers.delete(viewer)) return;
    clearTimeout(viewer.expiry);
    viewer.peer.close();
    session.disconnect(viewer.id);
    tuneViewers();
  }

  async function replyLocal(id: string, sdp: string) {
    const response = await fetch(local + '/answer/' + id, {
      method: 'POST', body: sdp, signal: signal.signal,
    });
    if (!response.ok) throw new Error('Invitation expired');
  }

  async function connect(id: string, offer: Offer, reply: typeof replyLocal) {
    const sections = offer.sdp.split(/\r?\n/).filter(line => line.startsWith('m='));
    if (media && !sections.some(line => line.startsWith('m=video '))) return reply(id, '');
    const windowGuest = session.windowSharing && sections.length === 3 &&
      ['audio', 'video', 'application'].every(kind => sections.some(line => line.startsWith('m=' + kind + ' ')));
    if (!media && !windowGuest && (sections.length !== 1 || !sections[0]?.startsWith('m=application '))) return reply(id, '');
    const member = await session.admit(offer.ticket, offer.name);
    if (!member || signal.signal.aborted) return reply(id, '');
    let peer: RTCPeerConnection;
    try {
      peer = new RTCPeerConnection({ iceServers: url.startsWith('https:') ? iceServers : [] });
    } catch {
      session.disconnect(member.id);
      return reply(id, '');
    }
    const viewer: Viewer = { peer, id: member.id, expiry: window.setTimeout(() => remove(viewer), 25000) };
    viewers.add(viewer);
    peer.onconnectionstatechange = () => {
      if (peer.connectionState === 'failed' || peer.connectionState === 'closed') remove(viewer);
    };
    peer.ondatachannel = ({ channel }) => {
      if (viewer.channel || channel.label !== (media ? 'sync' : clockChannel)) return channel.close();
      viewer.channel = channel;
      channel.onclose = () => remove(viewer);
      const connected = () => {
        clearTimeout(viewer.expiry);
        session.attach(member, channel, () => remove(viewer));
        if (windowGuest && sharedWindow) void updateWindow(viewer);
        onConnected?.();
      };
      if (channel.readyState === 'open') connected();
      else channel.onopen = connected;
    };
    try {
      await peer.setRemoteDescription({type: 'offer', sdp: offer.sdp});
      if (windowGuest) {
        for (const transceiver of peer.getTransceivers()) {
          transceiver.direction = 'sendonly';
          if (transceiver.receiver.track?.kind === 'video') preferVideoCodecs(transceiver);
        }
      }
      if (media) for (const track of media.getTracks()) peer.addTrack(track, media);
      await peer.setLocalDescription(await peer.createAnswer());
      await gatherIce(peer);
      if (viewers.has(viewer)) await reply(id, peer.localDescription!.sdp);
    } catch {
      remove(viewer);
      await reply(id, '').catch(() => {});
    }
  }

  async function poll() {
    try {
      const res = await fetch(local + '/next', { signal: signal.signal });
      if (!res.ok) throw new Error();
      const pending: [string, Offer] | null = await res.json();
      if (signal.signal.aborted) return;
      if (pending) void connect(...pending, replyLocal).catch(() => {});
      pollTimer = window.setTimeout(poll, pending ? 50 : 800);
    } catch {
      if (!signal.signal.aborted) onError('The local connection closed. Start another party to reconnect.');
    }
  }

  function register(key: string) {
    const address = new URL(url);
    const ws = new WebSocket('wss://' + address.host + '/host');
    socket = ws;
    let registered = false;
    handshake = window.setTimeout(() => ws.close(), 20000);
    ws.onopen = () => {
      if (!signal.signal.aborted) ws.send(key);
    };
    ws.onmessage = event => {
      if (signal.signal.aborted || socket !== ws) return;
      const data = JSON.parse(event.data);
      if (!registered) {
        if (address.pathname !== '/' + data.room + '/join') return ws.close();
        clearTimeout(handshake);
        registered = true;
        attempts = 0;
        session.online(url, true);
        return;
      }
      void connect(data.id, data.offer, async (id, sdp) => {
        if (ws.readyState !== WebSocket.OPEN) throw new Error('Room disconnected');
        ws.send(JSON.stringify({ id, sdp }));
      }).catch(() => {});
    };
    ws.onclose = () => {
      clearTimeout(handshake);
      if (signal.signal.aborted) return;
      session.online(url, false);
      if (++attempts > 7) {
        onError('Cannot reach Railway. Check your connection and try again.');
        return;
      }
      pollTimer = window.setTimeout(() => register(key), Math.min(1000 * 2 ** (attempts - 1), 12000));
    };
  }

  if (secret) register(secret);
  else {
    session.online(url, true);
    void poll();
  }
  function close() {
    signal.abort();
    sharedWindow = null;
    session.close();
    clearTimeout(pollTimer);
    clearTimeout(handshake);
    socket?.close();
    for (const viewer of viewers) remove(viewer);
  }
  return { send: (data: string) => session.send(data), close, setWindow };
}
