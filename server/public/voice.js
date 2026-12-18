/** Audio-only links, independent of screen sharing and movie volume.
 * The latest arrival offers to each existing participant exactly once. */
export class PartyVoice {
  links = new Map();
  mic = null;
  pending = false;
  error = '';
  closed = false;

  constructor(send, update, internet = true) {
    this.send = send;
    this.update = update;
    this.iceServers = internet ? [{ urls: 'stun:stun.cloudflare.com:3478' }] : [];
  }

  refresh() {
    const links = [...this.links.values()];
    this.update({
      live: !!this.mic, pending: this.pending, error: this.error,
      blocked: links.some(link => link.blocked),
      connected: links.filter(link => link.pc.connectionState === 'connected').length,
      total: links.length,
      failed: links.some(link => link.failed || link.pc.connectionState === 'failed'),
    });
  }

  async listen(link) {
    try {
      await link.audio.play();
      link.blocked = false;
    } catch {
      link.blocked = true;
    }
    this.refresh();
  }

  resume() {
    for (const link of this.links.values()) if (link.blocked) void this.listen(link);
  }

  mute() {
    this.mic?.stop();
    this.mic = null;
    for (const { sender } of this.links.values()) void sender?.replaceTrack(null).catch(() => {});
    this.refresh();
  }

  async toggle() {
    if (this.closed || this.pending) return;
    if (this.mic) return this.mute();
    this.resume();
    this.pending = true;
    this.error = '';
    this.refresh();
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
      });
      const [track] = stream.getAudioTracks();
      if (this.closed || !this.links.size) return track.stop();
      this.mic = track;
      track.onended = () => {
        if (this.mic === track) {
          this.error = 'device';
          this.mute();
        }
      };
      await Promise.all([...this.links.values()].map(link => link.sender?.replaceTrack(track)));
    } catch (err) {
      this.error = !globalThis.isSecureContext ? 'https' : err.name === 'NotAllowedError' ? 'permission' : 'device';
      this.mute();
    } finally {
      this.pending = false;
      this.refresh();
    }
  }

  async receive({ from, action, sdp }) {
    if (this.closed) return;
    if (action === 'drop') return this.drop(from);
    let link = this.links.get(from);
    try {
      if (action === 'start' || action === 'offer') {
        if (link || this.links.size >= 4) return;
        const pc = new RTCPeerConnection({ iceServers: this.iceServers });
        const audio = new Audio();
        link = { pc, audio };
        this.links.set(from, link);
        pc.onconnectionstatechange = () => this.refresh();
        pc.ontrack = ({ track }) => {
          audio.srcObject = new MediaStream([track]);
          void this.listen(link);
        };
        if (action === 'offer') await pc.setRemoteDescription({ type: 'offer', sdp });
        const transceiver = pc.getTransceivers()[0] ?? pc.addTransceiver('audio');
        transceiver.direction = 'sendrecv';
        link.sender = transceiver.sender;
        this.refresh();
        if (this.mic) await link.sender.replaceTrack(this.mic);
        await pc.setLocalDescription();
        // Bundle ICE candidates so signaling stays within the chat rate limit.
        if (pc.iceGatheringState !== 'complete') await new Promise(resolve => {
          const timer = setTimeout(done, 4500);
          function done() {
            clearTimeout(timer);
            pc.onicegatheringstatechange = null;
            resolve();
          }
          pc.onicegatheringstatechange = () => {
            if (pc.iceGatheringState === 'complete') done();
          };
        });
        if (this.links.get(from) === link) {
          this.send({ type: 'voice', to: from, action: pc.localDescription.type, sdp: pc.localDescription.sdp });
        }
      } else if (action === 'answer' && link?.pc.signalingState === 'have-local-offer') {
        await link.pc.setRemoteDescription({ type: 'answer', sdp });
      }
    } catch {
      if (link) link.failed = true;
      this.refresh();
    }
  }

  drop(id) {
    const link = this.links.get(id);
    if (!link) return;
    this.links.delete(id);
    link.pc.close();
    link.audio.srcObject = null;
    if (!this.links.size) this.mute();
    else this.refresh();
  }

  close() {
    this.closed = true;
    for (const id of this.links.keys()) this.drop(id);
    this.mute();
  }
}
