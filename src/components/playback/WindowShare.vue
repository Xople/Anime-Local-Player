<script setup lang="ts">
import { onBeforeUnmount, ref, shallowRef } from 'vue';
import { PhMonitorArrowUp, PhStop, PhBroadcast, PhSpeakerHigh, PhSpeakerSlash } from '@phosphor-icons/vue';
import { PartyRoom } from '@/services/partyRoom';
import { createParty } from '@/services/protectedParty';
import { pickWindow } from '@/services/windowCapture';
import RoomPanel from './RoomPanel.vue';

const emit = defineEmits<{ active: [value: boolean] }>();
const stream = shallowRef<MediaStream>();
const room = shallowRef<PartyRoom>();
const choosing = ref(false);
const ready = ref(false);
const audio = ref(false);
const linkPlayback = ref(false);
const status = ref('');
const error = ref('');
let capture: AbortController | undefined;

function stop(reason = '') {
  capture?.abort();
  capture = undefined;
  room.value?.close();
  room.value = stream.value = undefined;
  choosing.value = ready.value = audio.value = linkPlayback.value = false;
  status.value = '';
  error.value = reason;
  emit('active', false);
}

async function choose() {
  if (capture) return;
  capture = new AbortController();
  const { signal } = capture;
  choosing.value = true;
  error.value = '';
  try {
    const media = await pickWindow(signal);
    if (!media || signal.aborted) return;
    const video = media.getVideoTracks()[0];
    video.addEventListener('ended', () => stop(), { signal });
    const sound = media.getAudioTracks()[0];
    audio.value = sound?.readyState === 'live';
    sound?.addEventListener('ended', () => { audio.value = false; }, { signal });
    stream.value = media;
    choosing.value = false;
    emit('active', true);
  } catch (err) {
    if (signal.aborted) return;
    if (err instanceof DOMException) {
      stop(err.name === 'NotAllowedError' || err.name === 'AbortError'
        ? 'Sharing cancelled or permission denied. No window is shared.'
        : 'Cannot capture this window. Try another window or use Sync room.');
    } else stop(String(err instanceof Error ? err.message : err));
  }
}

async function start() {
  if (!capture || !stream.value || room.value || !ready.value) return;
  const { signal } = capture;
  const session = room.value = new PartyRoom(true, false);
  const failure = (message: string) => { if (!signal.aborted) stop(message); };
  try {
    await createParty({
      session, signal, failure,
      status: message => { if (!signal.aborted) status.value = message; },
    }, { stream: stream.value, linkPlayback: linkPlayback.value });
  } catch (err) { failure(String(err)); }
}

onBeforeUnmount(() => stop());
</script>

<template>
  <section v-if="!stream" class="choose">
    <button type="button" class="button secondary" :disabled="choosing" @click="choose">
      <PhMonitorArrowUp :size="19" /> {{ choosing ? 'Choosing window…' : 'Share window' }}
    </button>
    <p>Sign in first, then preview a window for phone guests. Netflix may block video or sound. Share only what you have permission to show.</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
  <section v-else class="window-share" aria-label="Window sharing">
    <div class="preview">
      <header>
        <strong><PhBroadcast v-if="room" :size="20" weight="fill" /><PhMonitorArrowUp v-else :size="20" />
          {{ room ? 'Sharing window' : 'Private preview' }}
        </strong>
        <button type="button" class="button secondary" @click="stop()">
          <PhStop v-if="room" weight="fill" :size="15" /> {{ room ? 'Stop sharing' : 'Cancel' }}
        </button>
      </header>
      <video :srcObject.prop="stream" autoplay muted playsinline disablepictureinpicture
        @loadeddata="ready = true" @error="stop('Preview unavailable. Try another window.')"></video>
      <p class="sound">
        <PhSpeakerHigh v-if="audio" :size="17" /><PhSpeakerSlash v-else :size="17" />
        {{ audio ? 'Audio track included · Preview muted' : 'No audio track · Guests will only see video' }}
      </p>
      <p v-if="room && linkPlayback" role="status">Netflix controls · {{ status || 'Connecting…' }}</p>
    </div>
    <RoomPanel v-if="room" :room="room" :playback="linkPlayback" />
    <aside v-else>
      <h2>Check your window</h2>
      <p>Approved guests can see everything in this window, including account details. Keep private pages and invitation links out of view.</p>
      <p>If playback looks black, cancel and use Sync room. Protected video may be blocked.</p>
      <label><input v-model="linkPlayback" type="checkbox" /> Link Netflix playback controls</label>
      <p>Only for the Netflix window opened by Xish Play. You can allow guests to play, pause or seek when they join.</p>
      <button type="button" class="button primary" :disabled="!ready" @click="start">
        <PhBroadcast :size="18" /> Start sharing
      </button>
      <p>One invitation per guest. Direct connections may reveal your IP.</p>
    </aside>
  </section>
</template>

<style scoped>
.choose, .preview, aside, .window-share { display: grid; align-content: start; min-width: 0; gap: 12px; }
.choose { padding-bottom: 16px; border-bottom: 1px solid var(--control); }
.choose button { justify-self: start; }
p { color: var(--muted); font-size: 13px; line-height: 1.5; }
p[role=alert] { color: var(--danger); }
.window-share { grid-template-columns: minmax(0,1fr) clamp(310px,30%,385px); gap: 28px; align-items: start; }
header, strong, label, .sound { display: flex; align-items: center; gap: 8px; }
header { justify-content: space-between; }
strong, h2 { font-size: 18px; letter-spacing: -.02em; }
label { font-weight: 600; margin-top: 4px; }
input { accent-color: var(--brand); width: 16px; height: 16px; }
video { width: 100%; max-height: 58dvh; aspect-ratio: 16/9; object-fit: contain; border-radius: 12px; background: #050507; }
@media (max-width: 850px) { .window-share { grid-template-columns: minmax(0,1fr); } }
</style>
