import { reactive } from 'vue';

export const reactions = ['❤️', '😂', '😮', '👏', '😭', '🔥'];
export type Control = { action: 'play' | 'pause' | 'seek'; time?: number; episode?: string };
interface Line { name: string; text: string; host: boolean; reaction: boolean }
interface Member { id: string; name: string; control: boolean; connected: boolean }
interface Clock { time: number; duration: number; paused: boolean; episode?: string }

function token() {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, '0')).join('');
}

function clean(value: unknown, limit: number) {
  return typeof value === 'string'
    ? value.replace(/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g, ' ').trim().slice(0, limit)
    : '';
}

function decode(data: unknown) {
  if (typeof data !== 'string' || data.length > 2048) return;
  try {
    const packet = JSON.parse(data);
    if (packet && typeof packet === 'object') return packet;
  } catch { /* Ignore malformed packets. */ }
}

function transmit(channel: RTCDataChannel, data: string) {
  if (channel.readyState === 'open' && channel.bufferedAmount < 16384) {
    try { channel.send(data); } catch { /* A closing peer is removed by onclose. */ }
  }
}

// One instance per session. Tickets, permissions and chat are never persisted.
export class PartyRoom {
  readonly state = reactive({
    online: false, link: '', code: '', canControl: false,
    request: null as { name: string; until: number } | null,
    guests: [] as Member[], lines: [] as Line[], clock: null as Clock | null,
  });
  private ticket = '';
  private base = '';
  private pending?: (accept: boolean, control: boolean) => void;
  private peers = new Map<string, { channel: RTCDataChannel; close: () => void }>();
  private upstream?: RTCDataChannel;
  private closed = false;
  onControl?: (command: Control) => void;

  readonly host: boolean;
  readonly protectedMode: boolean;
  readonly windowSharing: boolean;

  constructor(host: boolean, protectedMode: boolean, windowSharing = false) {
    this.host = host;
    this.protectedMode = protectedMode;
    this.windowSharing = host && protectedMode && windowSharing;
  }

  online(url: string, available: boolean) {
    if (this.closed) return;
    this.base = url;
    this.state.online = available;
    if (!available) this.decide(false);
    this.renew();
  }

  renew() {
    if (this.closed || this.pending) return;
    this.ticket = this.state.online && this.state.guests.length < 4 ? token() : '';
    const mode = this.windowSharing ? 'room' : this.protectedMode ? 'sync' : 'watch';
    this.state.link = this.ticket ? this.base + '#' + mode + '-' + this.ticket : '';
    this.state.code = this.ticket && this.protectedMode
      ? 'XISH-' + new URL(this.base).pathname.split('/')[1] + '-' + this.ticket : '';
  }

  // Consume synchronously before waiting for the host, even for simultaneous requests.
  admit(ticket: unknown, rawName: string): Promise<Member | undefined> {
    if (this.closed || !this.ticket || ticket !== this.ticket || this.pending || this.state.guests.length >= 4) {
      return Promise.resolve(undefined);
    }
    this.ticket = this.state.link = this.state.code = '';
    const name = clean(rawName, 24) || 'Guest';
    const until = Date.now() + 45000;
    this.state.request = { name, until };
    return new Promise(resolve => {
      const timer = setTimeout(() => this.decide(false), 45000);
      this.pending = (approved, control) => {
        clearTimeout(timer);
        this.pending = undefined;
        this.state.request = null;
        const member = approved && !this.closed && Date.now() < until
          ? reactive({ id: token(), name, control, connected: false }) : undefined;
        if (member) this.state.guests.push(member);
        this.renew();
        resolve(member);
      };
    });
  }

  decide(approved: boolean, control = false) { this.pending?.(approved, control); }

  forget(id: string) {
    this.peers.delete(id);
    this.state.guests = this.state.guests.filter(g => g.id !== id);
    if (!this.ticket) this.renew();
  }

  remove(id: string) { this.peers.get(id)?.close(); }

  permission(member: Member, control: boolean) {
    member.control = control;
    const peer = this.peers.get(member.id);
    if (peer) transmit(peer.channel, JSON.stringify({ type: 'permission', control }));
  }

  attach(member: Member, channel: RTCDataChannel, close: () => void) {
    if (this.closed || !this.state.guests.includes(member)) return close();
    member.connected = true;
    this.peers.set(member.id, { channel, close });
    this.permission(member, member.control);
    let windowStart = 0, messages = 0, lastControl = -Infinity;
    channel.onmessage = ({ data }) => {
      if (this.closed || !this.peers.has(member.id)) return;
      const now = performance.now();
      if (now - windowStart >= 2000) { windowStart = now; messages = 0; }
      if (++messages > 16) return;
      const packet = decode(data);
      if (packet?.type === 'control' && member.control && now - lastControl >= 120) {
        const { action, time, episode } = packet;
        if (!['play', 'pause', 'seek'].includes(action)) return;
        if (action === 'seek' && (!Number.isFinite(time) || time < 0)) return;
        lastControl = now;
        this.onControl?.({ action, time, episode });
      } else if (packet?.type === 'chat') {
        this.publish(member.name, packet.text, packet.reaction === true, false);
      }
    };
  }

  send(data: string) {
    for (const peer of this.peers.values()) transmit(peer.channel, data);
  }

  private add(line: Line) {
    this.state.lines.push(line);
    if (this.state.lines.length > 80) this.state.lines.shift();
  }

  private publish(name: string, value: unknown, reaction: boolean, host: boolean) {
    const text = clean(value, 300);
    if (!text || (reaction && !reactions.includes(text))) return;
    const line = { name, text, reaction, host };
    this.add(line);
    this.send(JSON.stringify({ type: 'chat', ...line }));
  }

  chat(text: string, reaction = false) {
    if (this.host) this.publish('Host', text, reaction, true);
    else if (this.upstream) transmit(this.upstream, JSON.stringify({ type: 'chat', text, reaction }));
  }

  follow(channel: RTCDataChannel) { this.upstream = channel; }

  // Timeline samples are handled separately by the licensed player.
  receive(data: unknown) {
    const packet = decode(data);
    if (packet?.type === 'permission') this.state.canControl = packet.control === true;
    else if (packet?.type === 'chat') {
      const name = clean(packet.name, 24), text = clean(packet.text, 300);
      if (text) this.add({ name, text, reaction: packet.reaction === true, host: packet.host === true });
    } else return false;
    return true;
  }

  control(action: Control['action'], time?: number) {
    if (!this.upstream || !this.state.canControl || !this.state.clock) return;
    transmit(this.upstream, JSON.stringify({ type: 'control', action, time, episode: this.state.clock.episode }));
  }

  close() {
    this.closed = true;
    this.decide(false);
    this.ticket = this.state.link = this.state.code = '';
    this.peers.clear();
    this.upstream = undefined;
    this.onControl = undefined;
    this.state.lines = [];
    this.state.guests = [];
    this.state.online = this.state.canControl = false;
    this.state.clock = null;
  }
}
