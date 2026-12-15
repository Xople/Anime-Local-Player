<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { PhCopy, PhLinkSimple, PhLockKey, PhPlay, PhUsersThree, PhX } from '@phosphor-icons/vue';
import { attachStream, videoUrl } from '@/services/videoStream';
import ProtectedPlayer from './ProtectedPlayer.vue';
import PartyConnection from './PartyConnection.vue';
import PartyPicker from './PartyPicker.vue';
import type { VideoItem } from '@/types/video';
import { hostParty, type PartyInvite } from '@/services/watchParty';
import { useLibraryStore } from '@/stores/libraryStore';
import { saveProgress } from '@/services/playbackService';

const props = withDefaults(defineProps<{ videos?: VideoItem[]; initial?: number; urlOnly?: boolean }>(), {
  videos: () => [],
});
const headingId = useId();
const urlMode = ref(false);
const mode = ref<'solo' | 'party' | 'drm'>('solo');
const solo = computed(() => mode.value !== 'party');
const protectedPlaying = ref(false);
const address = ref('');
const streamTitle = ref('');
const link = computed(() => videoUrl(address.value));
const playingTitle = computed(() => active.value?.title ?? (streamTitle.value.trim() || 'Video stream'));
const running = ref(false);
const library = useLibraryStore();
const dialog = ref<HTMLDialogElement>();
const player = ref<HTMLVideoElement>();
const id = ref(props.initial);
const openDialog = ref(false);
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
  id.value = props.videos.some(item => item.id === props.initial) ? props.initial : props.videos[0]?.id;
  urlMode.value = props.urlOnly || !props.videos.length;
  mode.value = props.urlOnly ? 'solo' : 'party';
  openDialog.value = true;
  error.value = '';
  void nextTick(() => {
    dialog.value?.showModal();
    if (urlMode.value) dialog.value?.querySelector('input')?.focus();
  });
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
  running.value = false;
  ready.value = false;
  available.value = false;
  reconnecting.value = false;
  invite.value = undefined;
  active.value = undefined;
  status.value = '';
  guests.value = [];
  copied.value = false;
  if (!solo.value) void invoke('stop_party').catch(() => { error.value = 'Close the app to end the party.'; });
}

function fail(message: string) {
  stop();
  error.value = message;
}

async function localMedia(room: PartyInvite, item: VideoItem, signal: AbortSignal) {
  const encode = compatible.value;
  if (!encode && ['mp4', 'm4v', 'mov', 'webm'].includes(item.extension)) return room.local + '/video/' + item.id;
  status.value = encode ? 'Converting to 720p MP4. This can take a few minutes…' : 'Preparing video…';
  const response = await fetch(room.local + '/prepare/' + item.id, {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ encode }), signal,
  });
  if (!response.ok) throw new Error(response.status === 503 ? 'Install FFmpeg to play this format.' : 'Conversion failed. Check FFmpeg and available disk space.');
  return room.local + '/converted/' + item.id;
}

async function start() {
  const item = urlMode.value ? undefined : selected.value;
  const url = urlMode.value ? link.value : null;
  if (controller || mode.value === 'drm' || (!item && !url)) return;
  active.value = item;
  running.value = true;
  controller = new AbortController();
  const { signal } = controller;
  error.value = '';
  status.value = solo.value ? 'Loading the stream…' : network.value ? 'Starting local party…' : 'Preparing online party…';
  lastPosition = -1;
  try {
    const room = solo.value ? undefined : await invoke<PartyInvite>('start_party', {
      videoId: item?.id ?? null, ip: network.value || null,
    });
    if (signal.aborted) return;
    invite.value = room;
    const source = item && room ? await localMedia(room, item, signal) : null;
    if (signal.aborted) return;
    status.value = url ? 'Loading the stream…' : 'Loading the player…';
    await nextTick();
    if (signal.aborted || !player.value) return;
    const video = player.value;
    video.onloadeddata = () => {
      if (signal.aborted || ready.value) return;
      if (!video.videoWidth) return fail('This link has no playable video track.');
      try {
        if (room) {
          disconnect = hostParty(room, video, playingTitle.value, names => { guests.value = names; }, fail, online => {
            available.value = online;
            reconnecting.value = !online;
          });
        }
        if (item && item.lastPosition > 0 && !item.isFinished && item.lastPosition < video.duration) {
          video.currentTime = item.lastPosition;
        }
        lastSave = Date.now();
        status.value = '';
        ready.value = true;
        if (solo.value) void video.play().catch(() => {
          if (!signal.aborted) status.value = 'Press play to start the video.';
        });
      } catch {
        fail(url ? 'Cannot share this stream. Try another link or watch solo.' :
          'Cannot share this format. Try compatibility mode or update WebView2.');
      }
    };
    video.onplay = () => { if (ready.value) status.value = ''; };
    video.onerror = () => {
      if (!signal.aborted) fail(url ? 'Cannot play this link. Check the direct video URL, access, and codec.' :
        'Playback failed. Try compatibility mode with FFmpeg.');
    };
    if (url) await attachStream(video, url, signal, fail);
    else if (source) video.src = source;
  } catch (reason) {
    if (!signal.aborted) fail(url ? 'Could not open this stream. Check the link and try again.' : String(reason));
  }
}

function close() {
  stop();
  openDialog.value = false;
  protectedPlaying.value = false;
  address.value = '';
  streamTitle.value = '';
  dialog.value?.close();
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
  <button v-if="urlOnly" type="button" class="button secondary stream-trigger" aria-label="Open URL" title="Open URL" @click="open">
    <PhLinkSimple :size="19" weight="bold" aria-hidden="true" /><span>Open URL</span>
  </button>
  <button v-else type="button" class="button secondary party-trigger" @click="open">
    <PhUsersThree :size="19" weight="fill" aria-hidden="true" /> Watch Party
  </button>
  <dialog ref="dialog" class="party-dialog" :class="{ expanded: ready || protectedPlaying, choosing: !running && !urlMode, stream: urlMode }"
    :aria-labelledby="headingId" @cancel.prevent="close" @close="close">
    <header>
      <h2 :id="headingId">{{ protectedPlaying ? 'Protected video' : urlOnly && !running ? 'Open URL' : solo ? 'Video stream' : 'Watch Party' }}</h2>
      <button v-if="!running && !urlOnly && videos.length" type="button" class="button secondary source-switch"
        @click="urlMode = !urlMode; error = ''">
        <PhLinkSimple v-if="!urlMode" :size="16" /> {{ urlMode ? 'Local videos' : 'Video URL' }}
      </button>
      <button type="button" class="icon-button" :aria-label="solo ? 'Close stream' : 'Close party'" @click="close">
        <PhX :size="18" />
      </button>
    </header>
    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <div class="mode" v-if="urlOnly && openDialog && !running && !protectedPlaying" role="group" aria-label="Viewing mode">
      <button type="button" :aria-pressed="mode === 'solo'" @click="mode = 'solo'; error = ''"><PhPlay :size="16" weight="fill" /> Watch solo</button>
      <button type="button" :aria-pressed="mode === 'party'" @click="mode = 'party'; error = ''"><PhUsersThree :size="19" weight="fill" /> Watch Party</button>
      <button type="button" :aria-pressed="mode === 'drm'" @click="mode = 'drm'; error = ''"><PhLockKey :size="16" weight="bold" /> DRM</button>
    </div>
    <ProtectedPlayer v-if="openDialog && mode === 'drm'" @expand="protectedPlaying = $event" @close="close" />
    <form v-else-if="openDialog && !running && urlMode" class="stream-form" @submit.prevent="start">
      <label>Video URL
        <input v-model="address" type="url" autocomplete="off" spellcheck="false" required maxlength="8192"
          placeholder="https://example.com/video.mp4" :aria-invalid="!!address && !link" @input="error = ''" />
      </label>
      <p v-if="address && !link" class="invalid" role="alert">Enter an HTTP or HTTPS link without a username or password.</p>
      <p v-else class="info">
        Use a direct MP4, WebM or HLS (.m3u8) link. HLS requires CORS access.
        <button v-if="urlOnly" class="drm-link" type="button" @click="mode = 'drm'; error = ''">
          {{ solo ? 'Open Netflix or DRM' : 'Watch Party for Netflix or DRM' }}
        </button>
        <template v-else>For Netflix or DRM, go to Open URL → DRM.</template>
      </p>
      <template v-if="!solo">
        <label>Room title (optional)
          <input v-model="streamTitle" maxlength="100" placeholder="Video stream" autocomplete="off" />
        </label>
        <PartyConnection v-model="network" :networks="networks" />
      </template>
      <button class="button primary create-party" type="submit" :disabled="!link">
        <PhPlay v-if="solo" :size="16" weight="fill" /><PhUsersThree v-else :size="19" weight="fill" />
        {{ solo ? 'Play video' : network ? 'Create local party' : 'Create online party' }}
      </button>
    </form>
    <PartyPicker v-else-if="openDialog && !running" v-model="id" :videos="videos">
      <PartyConnection v-model="network" :networks="networks" />
      <label class="compat"><input type="checkbox" v-model="compatible" /> Compatibility mode · 720p</label>
      <button type="button" class="button primary create-party" :disabled="!selected" @click="start">
        {{ network ? 'Create local party' : 'Create online party' }}
      </button>
    </PartyPicker>
    <template v-else-if="running">
      <p v-if="status" role="status">{{ status }}</p>
      <div v-show="ready" class="party-content" :class="{ solo }">
        <div class="party-player">
          <video ref="player" crossorigin="anonymous" preload="auto" controls playsinline
            @timeupdate="checkpoint(false)" @pause="checkpoint(true)" @ended="checkpoint(true)">
            <track v-if="active && invite" kind="subtitles" label="Subtitle" srclang="und" default
              :src="invite.local + '/subtitles/' + active.id" />
          </video>
          <strong>{{ playingTitle }}</strong>
          <p v-if="!solo" aria-live="polite">{{ guests.length ? guests.length + '/4 · ' + guests.join(', ') : available ? 'Waiting for guests. Press play when everyone is ready.' : '' }}</p>

        </div>
        <aside v-if="available && invite">
          <strong>{{ network ? 'Local invitation' : 'Online invitation' }}</strong>
          <img :src="qr" alt="Scan to join Watch Party" />
          <input class="party-link" aria-label="Invitation link" :value="invite.url" readonly @click="($event.target as HTMLInputElement).select()" />
          <button class="button primary" type="button" @click="copyLink">
            <PhCopy :size="17" /> {{ copied ? 'Copied' : 'Copy invite' }}
          </button>
        </aside>
        <aside v-else-if="!solo" role="status">
          <strong>{{ reconnecting ? 'Reconnecting…' : 'Connecting to Railway…' }}</strong>
          <p class="info">{{ reconnecting ? 'Invitations are paused while we restore the room.' : 'Your invitation will appear here when the room is ready.' }}</p>
        </aside>
      </div>
      <button type="button" class="button end-party" :class="solo ? 'secondary' : 'danger'" @click="close">
        {{ ready ? solo ? 'Close stream' : 'End party' : 'Cancel' }}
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
.party-dialog[open] { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; text-align: left; }
.party-dialog.choosing { width: min(880px, 94vw); }
.party-trigger { white-space: nowrap; }
.party-dialog.stream:not(.expanded) { width: min(490px, 94vw); }
.stream-trigger { white-space: nowrap; }
.source-switch { margin-left: auto; margin-right: 10px; }
.stream-form { display: grid; gap: 16px; grid-template-columns: minmax(0, 1fr); }
.stream-form input {
  width: 100%; min-width: 0; padding: 12px; color: inherit; font-weight: 400; border: 1px solid var(--control);
  border-radius: 8px; background: var(--ground);
}
.stream-form label { font-weight: 600; }

.stream-form > p { margin-top: -6px; }
.drm-link { background: transparent; color: var(--text); text-decoration: underline; text-underline-offset: 3px; font: inherit; }
.stream-form p.invalid { color: var(--danger); }
.mode { display: flex; padding: 4px; background: var(--ground); border-radius: 10px; }
.mode button {
  flex: 1 0 auto; padding: 10px 6px; display: flex; align-items: center; justify-content: center; gap: 8px;
  border-radius: 7px; color: var(--muted); background: transparent; font-size: 14px; font-weight: 600;
}
.mode button:hover { color: var(--text); }
.mode button[aria-pressed=true] { background: var(--surface-hover); color: var(--text); }
.party-content.solo { grid-template-columns: minmax(0, 1fr); }
.solo video { max-height: 65dvh; }
@media (max-width: 860px) {
  .stream-trigger { width: 40px; padding: 0; }
  .stream-trigger span { display: none; }
}
@media (max-height: 690px) {
  .party-dialog.stream { padding: 16px 20px; gap: 12px; }
  .stream-form { gap: 12px; }
  .stream-form input { padding: 9px 10px; }
}
.info { line-height: 1.45; font-size: 13px; }
.party-dialog::backdrop { background: var(--overlay); }
.party-dialog.expanded { width: min(1040px, 94vw); }
header { display: flex; justify-content: space-between; align-items: center; }
h2 { font-size: 24px; letter-spacing: -.04em; }
p:not(.error) { color: var(--muted); overflow-wrap: anywhere; }
p, label { font-size: 14px; }

label, .party-player, aside { display: grid; align-content: start; gap: 10px; min-width: 0; }
.compat { display: flex; align-items: center; }
.party-link { min-width: 0; width: 100%; background: var(--surface-raised); color: var(--text); border: 1px solid var(--rule); border-radius: 8px; padding: 10px; }
.party-link { font-size: 12px; }
.party-content { display: grid; grid-template-columns: minmax(0, 1fr) 184px; gap: 24px; }
video { width: 100%; max-height: 58dvh; aspect-ratio: 16 / 9; border-radius: 10px; background: black; }
strong { overflow-wrap: anywhere; }
aside img { width: 100%; border-radius: 8px; }
.end-party { justify-self: start; }
</style>
