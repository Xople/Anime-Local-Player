<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue';
import { onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router';
import { invoke } from '@tauri-apps/api/core';
import { PhFilmStrip, PhLinkSimple, PhLockKey, PhMonitorPlay, PhPlay, PhUsersThree } from '@phosphor-icons/vue';
import { browserPlayback, type BrowserClock } from '@/services/browserPlayback';
import { needsBrowserPlayback, attachStream, canInspectPage, isVjobaio, videoUrl } from '@/services/videoStream';
import ProtectedPlayer from './ProtectedPlayer.vue';
import PartyConnection from './PartyConnection.vue';
import RoomPanel from './RoomPanel.vue';
import { PartyRoom } from '@/services/partyRoom';
import PartyPicker from './PartyPicker.vue';
import type { VideoItem } from '@/types/video';
import { hostParty, type PartyInvite } from '@/services/watchParty';
import { useLibraryStore } from '@/stores/libraryStore';
import { saveProgress } from '@/services/playbackService';
import { useSettingsStore } from '@/stores/settingsStore';
import { usePlaybackStore } from '@/stores/playbackStore';

const props = defineProps<{ videos: VideoItem[]; initial?: number; solo: boolean; scope: string }>();
const sources = [
  { name: 'Local', icon: PhFilmStrip },
  { name: 'Video URL', icon: PhLinkSimple },
  { name: 'Netflix', icon: PhMonitorPlay },
  { name: 'DRM', icon: PhLockKey },
] as const;
const source = ref<typeof sources[number]['name']>('Local');
const urlMode = computed(() => source.value === 'Video URL');
const solo = computed(() => props.solo);
const protectedPlaying = ref(false);
const syncing = ref(false);
const playback = usePlaybackStore();
const settings = useSettingsStore();
const address = ref('');
const findOnPage = ref(false);
const streamTitle = ref('');
const link = computed(() => videoUrl(address.value));
const playingTitle = computed(() => active.value?.title ?? (streamTitle.value.trim() || 'Video stream'));
const running = ref(false);
const library = useLibraryStore();
const player = ref<HTMLVideoElement>();
const id = ref(props.initial);
const networks = ref<Array<{ ip: string; name: string }>>([]);
const network = ref('');
const selected = computed(() => props.videos.find(item => item.id === id.value));
const active = ref<VideoItem>();
const invite = ref<PartyInvite>();
const session = shallowRef<PartyRoom>();
const compatible = ref(false);
const status = ref('');
const error = ref('');
const ready = ref(false);
const browserClock = ref<BrowserClock>();
let browser: Awaited<ReturnType<typeof browserPlayback>>;
function timestamp(seconds: number) {
  return Math.floor(seconds / 60) + ':' + String(Math.floor(seconds % 60)).padStart(2, '0');
}
let controller: AbortController | undefined;
let disconnect: (() => void) | undefined;
let lastSave = 0;
let lastPosition = -1;
let saves = Promise.resolve();

onMounted(() => {
  if (props.solo) return;
  void invoke<typeof networks.value>('phone_networks').then(list => {
    networks.value = list;
    if (!list.some(net => net.ip === network.value)) network.value = '';
  }).catch(() => { networks.value = []; });
});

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
  browser = undefined;
  browserClock.value = undefined;
  controller = undefined;
  disconnect?.();
  disconnect = undefined;
  session.value = undefined;
  player.value?.pause();
  player.value?.removeAttribute('src');
  player.value?.load();
  running.value = false;
  ready.value = false;
  invite.value = undefined;
  active.value = undefined;
  status.value = '';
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
  const inspectPage = isVjobaio(url) || (findOnPage.value && canInspectPage(url));
  if (controller || (!item && !url)) return;
  if (item && solo.value) {
    error.value = '';
    try {
      await playback.startPlayback(item, settings.settings);
    } catch {
      error.value = playback.error || 'Could not open the local player.';
    }
    return;
  }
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
    status.value = inspectPage ? 'Finding the video on the page…' : url ? 'Loading the stream…' : 'Loading the player…';
    await nextTick();
    if (signal.aborted || !player.value) return;
    const video = player.value;
    video.onloadeddata = () => {
      if (signal.aborted || ready.value) return;
      if (!video.videoWidth) return fail('This link has no playable video track.');
      try {
        if (room) {
          session.value = new PartyRoom(true, false);
          if (browser) browser.host(room, session.value, playingTitle.value);
          else disconnect = hostParty(room, video, playingTitle.value, session.value, fail);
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
    if (url && needsBrowserPlayback(url)) {
      status.value = 'Opening video in WebView2�';
      const playbackSession = await browserPlayback(video, url, signal, fail, sample => { browserClock.value = sample; });
      if (!signal.aborted) browser = playbackSession;
    } else if (url) await attachStream(video, url, signal, fail, inspectPage);
    else if (source) video.src = source;
  } catch (reason) {
    if (!signal.aborted) fail(url ? 'Could not open this stream. Check the link and try again.' : String(reason));
  }
}

const localAction = computed(() => {
  if (playback.transitioning) return 'Opening…';
  const item = selected.value;
  return item && item.lastPosition > 0 && !item.isFinished && settings.settings.autoResume ? 'Resume' : 'Play video';
});
const busy = computed(() => running.value || protectedPlaying.value);
const leaveDialog = ref<HTMLDialogElement>();
let resolveLeave: ((answer: boolean) => void) | undefined;
function confirmExit() {
  if (!busy.value && !syncing.value) return true;
  if (resolveLeave || !leaveDialog.value) return false;
  leaveDialog.value.showModal();
  return new Promise<boolean>(resolve => { resolveLeave = resolve; });
}
function answerExit(answer: boolean) {
  leaveDialog.value?.close();
  resolveLeave?.(answer);
  resolveLeave = undefined;
}
onBeforeRouteLeave(confirmExit);
onBeforeRouteUpdate((to, from) => to.fullPath === from.fullPath || confirmExit());
onBeforeUnmount(stop);
</script>

<template>
  <section class="page-view watch-page" :class="{ docked: playback.activeSessionId }">
    <header class="watch-heading">
      <h1>{{ solo ? 'Watch Solo' : 'Watch Party' }}</h1>
      <div v-if="!busy && !syncing" class="sources" role="group" aria-label="Video source">
        <button v-for="item in sources" :key="item.name" type="button" :aria-pressed="source === item.name"
          @click="source = item.name; error = ''">
          <component :is="item.icon" :size="18" :weight="source === item.name ? 'fill' : 'regular'" aria-hidden="true" />
          {{ item.name }}
        </button>
      </div>
      <button v-if="running" type="button" class="button end-party" :class="solo ? 'secondary' : 'danger'" @click="stop">
        {{ ready ? solo ? 'Close stream' : 'End party' : 'Cancel' }}
      </button>
    </header>

    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <template v-if="running">
      <p v-if="status" role="status">{{ status }}</p>
      <div v-show="ready" class="party-content" :class="{ solo }">
        <div class="party-player">
          <video ref="player" muted crossorigin="anonymous" preload="auto" controls playsinline
            @timeupdate="checkpoint(false)" @pause="checkpoint(true)" @ended="checkpoint(true)">
            <track v-if="active && invite" kind="subtitles" label="Subtitle" srclang="und" default
              :src="invite.local + '/subtitles/' + active.id" />
          </video>
          <div v-if="browserClock" class="browser-seek">
            <span>{{ timestamp(browserClock.time) }}</span>
            <input type="range" min="0" step="1" :max="browserClock.duration" :value="browserClock.time"
              aria-label="Seek video" @change="browser?.seek(($event.target as HTMLInputElement).valueAsNumber)" />
            <span>{{ timestamp(browserClock.duration) }}</span>
          </div>
          <strong>{{ playingTitle }}</strong>
          <p v-if="session && !session.state.guests.length">Share a single-use link, then approve the guest here.</p>
        </div>
        <RoomPanel v-if="session" :room="session" />
      </div>
    </template>

    <template v-else-if="source === 'Local'">
      <div v-if="scope" class="scope"><span>{{ scope }}</span>
        <RouterLink :to="{ name: solo ? 'watch-solo' : 'watch-party' }">Show all videos</RouterLink>
      </div>
      <p v-if="library.loading && !videos.length" role="status">Loading videos…</p>
      <PartyPicker v-else-if="videos.length" v-model="id" :videos="videos">
        <button v-if="solo" type="button" class="button primary" :disabled="!selected || playback.transitioning"
          @click="start">
          <PhPlay weight="fill" :size="17" />
          {{ localAction }}
        </button>
        <template v-else>
          <PartyConnection v-model="network" :networks="networks" />
          <div class="party-actions">
            <label class="compat"><input type="checkbox" v-model="compatible" /> Compatibility · 720p</label>
            <button type="button" class="button primary create-party" :disabled="!selected" @click="start">
              <PhUsersThree weight="fill" :size="18" /> {{ network ? 'Create local party' : 'Create online party' }}
            </button>
          </div>
        </template>
      </PartyPicker>
      <div v-else class="empty-watch">
        <h2>{{ scope ? 'No available videos in this selection' : 'No local videos yet' }}</h2>
        <p>{{ library.error || 'Import a folder or choose another source above.' }}</p>
        <RouterLink class="button primary" to="/folders">Open folders</RouterLink>
      </div>
    </template>

    <div v-else :class="{ 'watch-setup': !protectedPlaying }">
      <div v-if="!protectedPlaying" class="source-art">
        <h2>{{ source === 'DRM' ? 'Protected video' : source === 'Netflix' ? 'Netflix' : 'Stream a video' }}</h2>
        <p v-if="urlMode">YouTube, Sixma, Serverhoss, Vjobaio, MP4, WebM or HLS (.m3u8)</p>
        <p v-else-if="source === 'Netflix'">Official site · Playback in a separate window</p>
        <p v-else>Widevine or PlayReady · DASH and HLS</p>
      </div>
      <form v-if="urlMode" class="stream-form" @submit.prevent="start">
        <label>Video URL
          <input v-model="address" type="url" autocomplete="off" spellcheck="false" required maxlength="8192"
            placeholder="https://example.com/video.mp4" :aria-invalid="!!address && !link" @input="error = ''; findOnPage = false" />
        </label>
        <p v-if="address && !link" class="invalid" role="alert">Enter an HTTP or HTTPS link without a username or password.</p>
        <p v-else-if="isVjobaio(link)">Vjobaio · The player will find the video automatically.</p>
        <template v-else-if="canInspectPage(link)">
          <label class="page-search"><input type="checkbox" v-model="findOnPage" /> Find video on page</label>
          <p>{{ findOnPage ? 'Open this page in a private webview to look for public HLS, MP4 or WebM video.' : 'Enable this for a website with an embedded player. Leave it off for direct media links.' }}</p>
        </template>
        <p v-else>Paste a video or share link. YouTube requires yt-dlp and Deno. HLS streams must allow cross-origin access.</p>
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
      <ProtectedPlayer v-else :key="source" :netflix-mode="source === 'Netflix'" :solo="solo"
        @expand="protectedPlaying = $event" @active="syncing = $event" />
    </div>

    <dialog ref="leaveDialog" aria-labelledby="leave-title" @cancel.prevent="answerExit(false)">
      <h2 id="leave-title">{{ solo ? 'Stop playback?' : 'Leave Watch Party?' }}</h2>
      <p>{{ solo ? 'Leaving this page will stop the video.' : 'Leaving disconnects you and ends any room you host.' }}</p>
      <div>
        <button class="button secondary" type="button" autofocus @click="answerExit(false)">Stay</button>
        <button class="button danger" type="button" @click="answerExit(true)">Leave</button>
      </div>
    </dialog>
  </section>
</template>

<style scoped>
.watch-page { max-width: 1460px; }
.watch-page.docked { padding-bottom: calc(var(--dock-height) + 40px); }
.watch-heading, .sources, .sources button, .party-actions, .compat, .scope, dialog div {
  display: flex; align-items: center; gap: 10px;
}
.watch-heading, .party-actions { justify-content: space-between; flex-wrap: wrap; }
.watch-heading { margin-bottom: clamp(20px, 3.6vh, 38px); }
h1 { font-size: clamp(28px, 2.6vw, 40px); letter-spacing: -.045em; line-height: 1.15; }
.sources { gap: 4px; }
.sources button {
  background: transparent; padding: 11px 16px; font-size: 14px; font-weight: 600;
  color: var(--muted); border-radius: 9px; transition: background-color var(--motion-fast), color var(--motion-fast);
}
.sources button:hover { background: var(--surface); color: var(--text); }
.sources button[aria-pressed=true] { background: var(--primary); color: var(--primary-ink); }
.sources button:active { transform: scale(.98); }
.scope { margin-bottom: 18px; gap: 16px; font-size: 14px; }
.scope span { font-weight: 600; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.scope a { color: var(--muted); text-decoration: underline; text-underline-offset: 4px; flex-shrink: 0; }
.scope a:hover { color: var(--text); }
.watch-setup {
  display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
  gap: clamp(32px, 5vw, 88px); align-items: center; padding-right: 2%;
}
.source-art, .empty-watch {
  display: flex; flex-direction: column; justify-content: end; align-items: start;
  gap: 10px; padding: clamp(24px, 3.4vw, 56px); border-radius: 16px;
  min-height: clamp(400px, 100dvh - 232px, 690px);
  background: linear-gradient(0deg, #070708f5, #07070800 66%), url('@/assets/images/empty-cinema.jpg') 83% center / cover;
}
.source-art h2, .empty-watch h2 { text-wrap: balance; font-size: clamp(32px, 3.4vw, 54px); letter-spacing: -.045em; line-height: 1.06; }
.empty-watch a { margin-top: 12px; }
p:not(.error) { color: var(--muted); overflow-wrap: anywhere; }
p, label { font-size: 14px; }
.stream-form, .stream-form label, .party-player { display: grid; min-width: 0; gap: 12px; align-content: start; }
.stream-form { gap: 18px; }
.stream-form label { gap: 8px; font-weight: 600; }
.stream-form .page-search { display: flex; align-items: center; cursor: pointer; }
.page-search input { accent-color: var(--brand); width: 17px; height: 17px; margin: 0; }
.stream-form input:not([type=checkbox]) {
  min-width: 0; width: 100%; background: var(--surface); color: var(--text); border: 1px solid var(--control);
  border-radius: 8px; padding: 12px; font-weight: 400;
}
.stream-form > p { margin-top: -8px; font-size: 13px; }
.stream-form p.invalid { color: var(--danger); }
.compat { font-size: 13px; gap: 6px; cursor: pointer; }
.compat input { margin: 0; width: 16px; height: 16px; accent-color: var(--brand); }
.party-content { display: grid; grid-template-columns: minmax(0, 1fr) clamp(285px, 27vw, 365px); gap: 32px; }
.party-content.solo { grid-template-columns: minmax(0, 1fr); }
.browser-seek { display: flex; align-items: center; gap: 12px; color: var(--muted); font-size: 13px; font-variant-numeric: tabular-nums; }
.browser-seek input { flex: 1; accent-color: var(--brand); cursor: pointer; }
video { width: 100%; max-height: max(260px, 100dvh - 255px); aspect-ratio: 16/9; border-radius: 12px; background: #070708; }
strong { overflow-wrap: anywhere; font-size: 18px; letter-spacing: -.02em; }
dialog {
  width: min(400px, 92vw); background: var(--surface); color: var(--text);
  border-radius: var(--radius-panel); padding: 24px; border: 1px solid var(--control);
}
dialog::backdrop { background: var(--overlay); }
dialog h2 { font-size: 21px; letter-spacing: -.03em; margin-bottom: 8px; }
dialog div { justify-content: end; margin-top: 24px; }
@media (max-height: 720px) {
  .watch-heading { margin-bottom: 16px; }
  .watch-setup > .stream-form { gap: 12px; }
  .stream-form .page-search { display: flex; align-items: center; cursor: pointer; }
.page-search input { accent-color: var(--brand); width: 17px; height: 17px; margin: 0; }
.stream-form input:not([type=checkbox]) { padding: 10px; }
}
@media (max-width: 960px) {
  .watch-setup { gap: 24px; padding-right: 0; grid-template-columns: minmax(0, .9fr) minmax(0, 1fr); }
  .party-actions .button { padding-inline: 12px; }
}
@media (max-width: 760px) {
  .watch-setup, .party-content { grid-template-columns: minmax(0, 1fr); }
  .source-art { min-height: 160px; }
  .sources { width: 100%; overflow-x: auto; padding-block: 5px; }
  .sources button { justify-content: center; flex: 1 0 auto; padding: 10px 8px; gap: 5px; font-size: 13px; }
  .sources button:focus-visible { outline-offset: -3px; }
}
@media (max-width: 430px) {
  .sources button svg { display: none; }
  .sources button { font-size: 12px; padding-inline: 5px; }
}
</style>
