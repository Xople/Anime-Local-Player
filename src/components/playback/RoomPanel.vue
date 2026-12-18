<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { PhMicrophone, PhMicrophoneSlash, PhArrowClockwise, PhCopy, PhPaperPlaneTilt, PhQrCode, PhX } from '@phosphor-icons/vue';
import { reactions, type PartyRoom } from '@/services/partyRoom';

const { room } = defineProps<{ room: PartyRoom }>();
const state = room.state;
const allow = ref(true);
const draft = ref('');
const log = ref<HTMLElement>();
const qr = ref('');
const expanded = ref(true);
const copyStatus = ref('');
const seconds = ref(45);
let countdown = 0;
let copied = 0;
const connected = computed(() => state.guests.filter(g => g.connected).length);

watch(() => state.request, request => {
  clearInterval(countdown);
  if (!request) return;
  allow.value = true;
  seconds.value = 45;
  countdown = window.setInterval(() => {
    seconds.value = Math.max(0, Math.ceil((request.until - Date.now()) / 1000));
  }, 500);
}, { immediate: true });

watch(() => state.link, async (link, previous, cleanup) => {
  let current = true;
  cleanup(() => { current = false; });
  qr.value = copyStatus.value = '';
  if (previous || state.guests.length) expanded.value = false;
  if (!link) return;
  try {
    const svg = await invoke<string>('party_qr', { link });
    if (current) qr.value = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  } catch { /* The invitation is still available as text. */ }
}, { immediate: true });

watch(() => state.lines[state.lines.length - 1], async () => {
  await nextTick();
  if (log.value) log.value.scrollTop = log.value.scrollHeight;
});

async function copy(value: string, label: string) {
  try {
    await navigator.clipboard.writeText(value);
    copyStatus.value = label + ' copied';
  } catch { copyStatus.value = 'Select and copy the link manually.'; }
  clearTimeout(copied);
  copied = window.setTimeout(() => { copyStatus.value = ''; }, 2200);
}

function send() {
  if (draft.value.trim()) room.chat(draft.value.trim());
  draft.value = '';
}

onBeforeUnmount(() => {
  clearInterval(countdown);
  clearTimeout(copied);
});
</script>

<template>
  <section class="room-panel" aria-label="Party room">
    <template v-if="room.host">
      <div class="row">
        <strong>Guests · {{ connected }}/4</strong>
        <button v-if="state.link" class="flat" :aria-expanded="expanded" @click="expanded = !expanded">
          <PhQrCode :size="17" /> {{ expanded ? 'Hide QR' : 'Show QR' }}
        </button>
      </div>
      <div v-if="state.request" class="request">
        <p role="alert"><bdi>{{ state.request.name }}</bdi> wants to join · {{ seconds }}s</p>
        <label><input v-model="allow" type="checkbox" /> Allow playback controls</label>
        <div class="row">
          <button class="button primary approve" @click="room.decide(true, allow)">Approve</button>
          <button class="button secondary decline" @click="room.decide(false)">Decline</button>
        </div>
      </div>
      <template v-else-if="state.link">
        <img v-if="qr && expanded" :src="qr" alt="Single-use invitation QR" />
        <div class="row">
          <input class="party-link" aria-label="Invitation link" readonly :value="state.link" @focus="($event.target as HTMLInputElement).select()" />
          <button class="button secondary" @click="copy(state.link, 'Link')"><PhCopy :size="16" /> Copy</button>
          <button class="flat renew" title="Invalidate this invitation" aria-label="Replace invite" @click="room.renew()"><PhArrowClockwise :size="19" /></button>
        </div>
        <button v-if="state.code" class="flat code" @click="copy(state.code, 'Code')">Copy desktop code</button>
        <small role="status">{{ copyStatus || 'One link per request. A new one appears after your decision.' }}</small>
      </template>
      <small v-else>{{ state.online ? 'All four places are taken.' : 'Connecting to Railway…' }}</small>
      <div class="row guest" v-for="guest in state.guests" :key="guest.id">
        <bdi>{{ guest.name }}</bdi>
        <template v-if="guest.connected || guest.offline">
          <small v-if="guest.offline">Offline</small>
          <label><input type="checkbox" :checked="guest.control" @change="room.permission(guest, !guest.control)" /> Control</label>
          <button class="flat" :aria-label="'Remove ' + guest.name" @click="room.remove(guest.id)"><PhX :size="16" /></button>
        </template>
        <small v-else>Connecting…</small>
      </div>
    </template>
    <template v-else-if="state.clock">
      <div v-if="state.canControl" class="row controls">
        <button @click="room.control('seek', Math.max(0, state.clock.time - 10))">−10s</button>
        <button @click="room.control(state.clock.paused ? 'play' : 'pause')">{{ state.clock.paused ? 'Play' : 'Pause' }}</button>
        <button @click="room.control('seek', Math.min(state.clock.duration, state.clock.time + 10))">+10s</button>
      </div>
      <small v-else>Shared playback controls are off.</small>
      <input v-if="state.canControl" type="range" min="0" :max="state.clock.duration" :value="state.clock.time"
        aria-label="Seek for everyone" @change="room.control('seek', Number(($event.target as HTMLInputElement).value))" />
    </template>

    <div v-if="connected || !room.host && state.online || state.lines.length" class="conversation">
      <div class="row">
        <strong>Chat</strong>
        <button v-if="state.voice.total" class="mic" type="button" :aria-pressed="state.voice.live"
          :disabled="state.voice.pending" @click="room.voice.toggle()">
          <PhMicrophone v-if="state.voice.live" :size="18" weight="fill" />
          <PhMicrophoneSlash v-else :size="18" />
          {{ state.voice.pending ? 'Connecting…' : state.voice.live ? 'Mute mic' : 'Unmute mic' }}
        </button>
      </div>
      <button v-if="state.voice.blocked" class="button secondary" @click="room.voice.resume()">Hear voice chat</button>
      <small v-if="state.voice.total" role="status">
        {{ state.voice.live ? 'Mic on' : 'Mic off' }} · Voice {{ state.voice.connected }}/{{ state.voice.total }}
        <template v-if="state.voice.error"> · Check microphone access and try again.</template>
        <template v-else-if="state.voice.failed"> · Voice connection failed. Rejoin to retry.</template>
      </small>
      <div class="log" ref="log" role="log" aria-live="polite">
        <small v-if="!state.lines.length">No messages yet</small>
        <p v-for="(line, i) in state.lines" :key="i">
          <b :class="{ host: line.host }">{{ line.host ? 'Host' : 'Guest · ' + line.name }}</b>
          <span :class="{ reaction: line.reaction }">{{ line.text }}</span>
        </p>
      </div>
      <div v-if="connected || !room.host" class="reactions row">
        <button v-for="emoji in reactions" class="flat" :key="emoji" @click="room.chat(emoji, true)">{{ emoji }}</button>
      </div>
      <form v-if="connected || !room.host" class="row" @submit.prevent="send">
        <input v-model="draft" aria-label="Message" maxlength="300" placeholder="Write a message…" autocomplete="off" />
        <button class="button primary" :disabled="!draft.trim()" aria-label="Send message"><PhPaperPlaneTilt weight="fill" :size="18" /></button>
      </form>
    </div>
  </section>
</template>

<style scoped>
.room-panel, .conversation, .request { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; min-width: 0; font-size: 14px; }
.room-panel { align-content: start; }
.row, label, .flat { display: flex; align-items: center; gap: 7px; }
.row { justify-content: space-between; }
label, button { white-space: nowrap; }
strong { font-size: 16px; }
img { width: min(164px, 100%); justify-self: center; border-radius: 9px; }
small, label, .flat { color: var(--muted); font-size: 13px; }
.flat { background: none; padding: 4px; border-radius: 6px; justify-content: center; }
.flat:hover, .controls button:hover { color: var(--text); background: var(--surface-hover); }
.code { text-decoration: underline; justify-self: start; }
.button { padding: 0 12px; }
input { accent-color: var(--brand); margin: 0; min-width: 0; }
input:not([type=checkbox], [type=range]) { flex: 1; padding: 10px; border-radius: 8px; color: var(--text); background: var(--surface); border: 1px solid var(--control); }
.request { background: var(--surface-raised); border-radius: 12px; padding: 14px; border: 1px solid var(--control-hover); }
.request button { flex: 1; }
.guest bdi { flex: 1; white-space: nowrap; text-overflow: ellipsis; overflow: hidden; }
.mic { display: flex; align-items: center; gap: 7px; min-height: 36px; padding: 0 12px; border-radius: 9px;
  color: inherit; background: var(--rule); font-size: 13px; }
.mic:hover { outline: 1px solid var(--muted); }
.mic[aria-pressed=true] { background: #16533e; color: #dcffed; }
.conversation { border-top: 1px solid var(--rule); padding-top: 12px; }
.log { max-height: 150px; overflow-y: auto; }
p { overflow-wrap: anywhere; margin-bottom: 4px; }
.log b { font-size: 12px; color: var(--muted); margin-right: 6px; }
.log .host { color: var(--danger); }
.reactions { gap: 0; }
.reactions button, .reaction { font-size: 19px; flex: 1; }
.controls button { color: inherit; background: var(--surface-raised); padding: 9px; border-radius: 8px; flex: 1; }
</style>
