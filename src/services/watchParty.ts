// Only the media element is captured. No screen, microphone or camera access.
export interface PartyInvite { url: string; svg: string; local: string; secret: string | null }
interface Offer { name: string; sdp: string }
interface Viewer { peer: RTCPeerConnection; channel?: RTCDataChannel; name: string; expiry: number }

export function hostParty(
  room: PartyInvite,
  player: HTMLVideoElement,
  title: string,
  onGuests: (guests: string[]) => void,
  onError: (reason: string) => void,
  onAvailability: (available: boolean) => void,
) {
  const capture = player as HTMLVideoElement & { captureStream(): MediaStream };
  const media = capture.captureStream();
  if (!media.getVideoTracks().length) throw new Error('Unable to capture video. Try compatibility mode.');
  const connection = hostConnections(room, media, onGuests, onError, onAvailability, sync);
  function sync() {
    const cues = player.querySelector('track')?.track.activeCues;
    const cue = cues ? Array.from(cues, c => (c as VTTCue).getCueAsHTML().textContent).join('\n') : '';
    const state = JSON.stringify({ title, time: player.currentTime, paused: player.paused, cue });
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

// A null stream permits only a single data channel, with no media tracks.
export function hostConnections(
  { local, url, secret }: PartyInvite,
  media: MediaStream | null,
  onGuests: (guests: string[]) => void,
  onError: (reason: string) => void,
  onAvailability: (available: boolean) => void,
  onConnected?: () => void,
) {
  const viewers = new Set<Viewer>();
  const signal = new AbortController();
  let pollTimer = 0;
  let socket: WebSocket | undefined;
  let attempts = 0;
  let handshake = 0;

  function updateGuests() {
    onGuests([...viewers].filter(viewer => viewer.channel?.readyState === 'open').map(v => v.name));
  }

  function remove(viewer: Viewer) {
    if (!viewers.delete(viewer)) return;
    clearTimeout(viewer.expiry);
    viewer.peer.close();
    updateGuests();
  }

  function send(state: string) {
    for (const {channel} of viewers) {
      if (channel?.readyState === 'open' && channel.bufferedAmount < 16384) channel.send(state);
    }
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
    if (!media && (offer.name !== 'Xish Sync' || sections.length !== 1 || !sections[0]?.startsWith('m=application '))) return reply(id, '');
    if (viewers.size >= 4) return reply(id, '');
    const peer = new RTCPeerConnection({ iceServers: url.startsWith('https:') ? iceServers : [] });
    const viewer: Viewer = { peer, name: offer.name, expiry: window.setTimeout(() => remove(viewer), 25000) };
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
        updateGuests();
        onConnected?.();
      };
      if (channel.readyState === 'open') connected();
      else channel.onopen = connected;
    };
    try {
      await peer.setRemoteDescription({type: 'offer', sdp: offer.sdp});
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
        onAvailability(true);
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
      onAvailability(false);
      if (++attempts > 7) {
        onError('Cannot reach Railway. Check your connection and try again.');
        return;
      }
      pollTimer = window.setTimeout(() => register(key), Math.min(1000 * 2 ** (attempts - 1), 12000));
    };
  }

  if (secret) register(secret);
  else {
    onAvailability(true);
    void poll();
  }
  function close() {
    signal.abort();
    clearTimeout(pollTimer);
    clearTimeout(handshake);
    socket?.close();
    for (const viewer of viewers) remove(viewer);
  }
  return { send, close };
}
