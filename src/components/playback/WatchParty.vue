<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { PhCopy, PhUsersThree, PhX } from '@phosphor-icons/vue';
import type { VideoItem } from '@/types/video';
import { hostParty, type PartyInvite } from '@/services/watchParty';
import { useLibraryStore } from '@/stores/libraryStore';
import { saveProgress } from '@/services/playbackService';

const props = defineProps<{ videos: VideoItem[]; initial: number }>();
const library = useLibraryStore();
const dialog = ref<HTMLDialogElement>();
const player = ref<HTMLVideoElement>();
const id = ref(props.initial);
const networks = ref<Array<{ ip: string; name: string }>>([]);
const network = ref('');
const selected = computed(() => props.videos.find(item => item.id === id.value));
const active = ref<VideoItem>();
const invite = ref<PartyInvite>();
const guests = ref<string[]>([]);
const compatible = ref(false);
const status = ref('');
const error = ref('');
const copied = ref(false);
const ready = ref(false);
const available = ref(false);
const reconnecting = ref(false);
const qr = computed(() => 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(invite.value?.svg ?? ''));
let controller: AbortController | undefined;
let disconnect: (() => void) | undefined;
let lastSave = 0;
let lastPosition = -1;
let saves = Promise.resolve();

function open() {
  id.value = props.initial;
  error.value = '';
  dialog.value?.showModal();
  void invoke<typeof networks.value>('phone_networks').then(list => {
    networks.value = list;
    if (!list.some(net => net.ip === network.value)) network.value = '';
  }).catch(() => { networks.value = []; });
}

function checkpoint(force: boolean) {
  const video = player.value;
  const current = active.value;
  if (!video || !current || video.seeking || !Number.isFinite(video.duration) ||
      video.duration <= 0 || !video.currentTime || video.currentTime === lastPosition) return;
  if (!force && Date.now() - lastSave < 15000) return;
  const { currentTime, duration } = video;
  lastPosition = currentTime;
  lastSave = Date.now();
  saves = saves.then(async () => {
    library.applySavedProgress(current.id, await saveProgress(current.id, currentTime, duration));
  }).catch(() => { error.value = 'Could not save watch progress.'; });
}

function stop() {
  if (!controller) return;
  checkpoint(true);
  controller.abort();
  controller = undefined;
  disconnect?.();
  disconnect = undefined;
  player.value?.pause();
  player.value?.removeAttribute('src');
  player.value?.load();
  ready.value = false;
  available.value = false;
  reconnecting.value = false;
  invite.value = undefined;
  active.value = undefined;
  status.value = '';
  guests.value = [];
  copied.value = false;
  void invoke('stop_party').catch(() => { error.value = 'Close the app to end the party.'; });
}

function fail(message: string) {
  stop();
  error.value = message;
}

async function start() {
  const item = selected.value;
  if (!item || controller) return;
  active.value = item;
  controller = new AbortController();
  const { signal } = controller;
  error.value = '';
  status.value = network.value ? 'Starting local party…' : 'Preparing online party…';
  lastPosition = -1;
  try {
    const room = await invoke<PartyInvite>('start_party', { videoId: item.id, ip: network.value || null });
    if (signal.aborted) return;
    invite.value = room;
    let source = room.local + '/video/' + item.id;
    const encode = compatible.value;
    if (encode || !['mp4','m4v','mov','webm'].includes(item.extension)) {
      status.value = encode ? 'Converting to 720p MP4. This can take a few minutes…' : 'Preparing video…';
      const response = await fetch(room.local + '/prepare/' + item.id, {
        method: 'POST', headers: {'Content-Type':'application/json'}, body: JSON.stringify({encode}), signal,
      });
      if (!response.ok) throw new Error(response.status === 503 ? 'Install FFmpeg to play this format.' : 'Conversion failed. Check FFmpeg and available disk space.');
      source = room.local + '/converted/' + item.id;
    }
    if (signal.aborted) return;
    status.value = 'Loading the player…';
    await nextTick();
    if (signal.aborted || !player.value) return;
    const video = player.value;
    video.onloadeddata = () => {
      if (signal.aborted || ready.value) return;
      try {
        disconnect = hostParty(room, video, item.title, names => { guests.value = names; }, fail, online => {
          available.value = online;
          reconnecting.value = !online;
        });
        if (item.lastPosition > 0 && !item.isFinished && item.lastPosition < video.duration) {
          video.currentTime = item.lastPosition;
        }
        lastSave = Date.now();
        status.value = '';
        ready.value = true;
      } catch {
        fail('Cannot share this format. Try compatibility mode or update WebView2.');
      }
    };
    video.onerror = () => {
      if (!signal.aborted) fail('Playback failed. Try compatibility mode with FFmpeg.');
    };
    video.src = source;
  } catch (reason) {
    if (!signal.aborted) fail(String(reason));
  }
}

async function copyLink() {
  if (!invite.value) return;
  try {
    await navigator.clipboard.writeText(invite.value.url);
    copied.value = true;
    setTimeout(() => { copied.value = false; }, 2200);
  } catch { error.value = 'Select the invitation link and copy it manually.'; }
}

onBeforeUnmount(stop);
</script>

<template>
  <button type="button" class="button secondary party-trigger" @click="open">
    <PhUsersThree :size="19" weight="fill" aria-hidden="true" /> Watch Party
  </button>
  <dialog ref="dialog" class="party-dialog" :class="{ expanded: ready }" aria-labelledby="party-title"
    @cancel.prevent="stop(); dialog?.close()" @close="stop">
    <header>
      <h2 id="party-title">Watch Party</h2>
      <button type="button" class="icon-button" aria-label="Close party" @click="stop(); dialog?.close()">
        <PhX :size="18" />
      </button>
    </header>
    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <template v-if="!active">
      <p>Choose one video to share with up to four guests. You control playback.</p>
      <label>Video
        <select v-model="id">
          <option v-for="video in videos" :key="video.id" :value="video.id">{{ video.title }}</option>
        </select>
      </label>
      <label>Connection
        <select class="party-network" v-model="network">
          <option value="">Internet · Railway</option>
          <option v-for="net in networks" :key="net.ip" :value="net.ip">Local · {{ net.name }} ({{ net.ip }})</option>
        </select>
      </label>
      <label class="compat"><input type="checkbox" v-model="compatible" /> Compatibility mode · 720p</label>
      <p class="info">Anyone with the link can join. Direct connections can reveal your IP to guests. Share only with people you trust.</p>
      <p v-if="network" class="info">Guests must connect to the same private network. Invitations use local HTTP.</p>
      <p v-else class="info">Railway connects guests to this PC. Video and audio travel directly via WebRTC. Keep the player open while watching.</p>
      <button type="button" class="button primary create-party" :disabled="!selected" @click="start">
        {{ network ? 'Create local party' : 'Create online party' }}
      </button>
    </template>
    <template v-else>
      <p v-if="status" role="status">{{ status }}</p>
      <div v-if="invite" v-show="ready" class="party-content">
        <div class="party-player">
          <video ref="player" crossorigin="anonymous" preload="auto" controls playsinline
            @timeupdate="checkpoint(false)" @pause="checkpoint(true)" @ended="checkpoint(true)">
            <track kind="subtitles" label="Subtitle" srclang="und" default
              :src="invite.local + '/subtitles/' + active.id" />
          </video>
          <strong>{{ active.title }}</strong>
          <p aria-live="polite">{{ guests.length ? guests.length + '/4 · ' + guests.join(', ') : available ? 'Waiting for guests. Press play when everyone is ready.' : '' }}</p>

        </div>
        <aside v-if="available">
          <strong>{{ network ? 'Local invitation' : 'Online invitation' }}</strong>
          <img :src="qr" alt="Scan to join Watch Party" />
          <input class="party-link" aria-label="Invitation link" :value="invite.url" readonly @click="($event.target as HTMLInputElement).select()" />
          <button class="button primary" type="button" @click="copyLink">
            <PhCopy :size="17" /> {{ copied ? 'Copied' : 'Copy invite' }}
          </button>
        </aside>
        <aside v-else role="status">
          <strong>{{ reconnecting ? 'Reconnecting…' : 'Connecting to Railway…' }}</strong>
          <p class="info">{{ reconnecting ? 'Invitations are paused while we restore the room.' : 'Your invitation will appear here when the room is ready.' }}</p>
        </aside>
      </div>
      <button type="button" class="button danger end-party" @click="stop(); dialog?.close()">
        {{ ready ? 'End party' : 'Cancel' }}
      </button>
    </template>
  </dialog>
</template>

<style scoped>
.party-dialog {
  background: var(--surface); color: var(--text); border: 1px solid var(--control);
  border-radius: var(--radius-panel); padding: 24px; width: min(440px, 94vw);
  max-height: 92dvh; overflow-y: auto;
}
.party-dialog[open] { display: grid; gap: 16px; }
.party-dialog::backdrop { background: var(--overlay); }
.party-dialog.expanded { width: min(1040px, 94vw); }
header { display: flex; justify-content: space-between; align-items: center; }
h2 { font-size: 24px; letter-spacing: -.04em; }
p:not(.error) { color: var(--muted); overflow-wrap: anywhere; }
p, label { font-size: 14px; }
.info { font-size: 13px; }
label, .party-player, aside { display: grid; align-content: start; gap: 10px; min-width: 0; }
.compat { display: flex; align-items: center; }
select, .party-link { min-width: 0; width: 100%; background: var(--surface-raised); color: var(--text); border: 1px solid var(--rule); border-radius: 8px; padding: 10px; }
.party-link { font-size: 12px; }
.party-content { display: grid; grid-template-columns: minmax(0, 1fr) 184px; gap: 24px; }
video { width: 100%; max-height: 58dvh; aspect-ratio: 16 / 9; border-radius: 10px; background: black; }
strong { overflow-wrap: anywhere; }
aside img { width: 100%; border-radius: 8px; }
.end-party { justify-self: start; }
</style>
