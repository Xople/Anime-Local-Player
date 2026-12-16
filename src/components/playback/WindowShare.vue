<script setup lang="ts">
import { onBeforeUnmount, ref, shallowRef } from 'vue';
import { PhMonitorArrowUp, PhStop, PhBroadcast, PhSpeakerHigh, PhSpeakerSlash } from '@phosphor-icons/vue';
import { pickWindow } from '@/services/windowCapture';

const props = defineProps<{ publish: (stream: MediaStream | null) => void }>();
const emit = defineEmits<{ preview: [value: boolean] }>();
const stream = shallowRef<MediaStream>();
const live = ref(false);
const choosing = ref(false);
const ready = ref(false);
const audio = ref(false);
const error = ref('');
let capture: AbortController | undefined;

function stop(reason = '') {
  capture?.abort();
  capture = undefined;
  if (live.value) props.publish(null);
  stream.value = undefined;
  choosing.value = ready.value = audio.value = live.value = false;
  error.value = reason;
  emit('preview', false);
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
    sound?.addEventListener('ended', () => {
      audio.value = false;
      if (live.value) props.publish(media);
    }, { signal });
    stream.value = media;
    choosing.value = false;
    emit('preview', true);
  } catch (err) {
    if (signal.aborted) return;
    if (err instanceof DOMException) {
      stop(err.name === 'NotAllowedError' || err.name === 'AbortError'
        ? ''
        : 'Cannot capture this window. Try another window or keep watching in sync.');
    } else stop(String(err instanceof Error ? err.message : err));
  }
}

function start() {
  if (!stream.value || live.value || !ready.value) return;
  live.value = true;
  props.publish(stream.value);
}

onBeforeUnmount(() => stop());
</script>

<template>
  <section v-if="!stream" class="choose">
    <button type="button" class="button primary" :disabled="choosing" @click="choose">
      <PhMonitorArrowUp :size="19" /> {{ choosing ? 'Choosing window…' : 'Share window' }}
    </button>
    <p>Preview a window privately. Netflix may block video or sound.</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
  <section v-else class="window-share" aria-label="Window sharing">
    <div class="preview">
      <header>
        <strong><PhBroadcast v-if="live" :size="20" weight="fill" /><PhMonitorArrowUp v-else :size="20" />
          {{ live ? 'Sharing window' : 'Private preview' }}
        </strong>
        <div class="actions">
          <button type="button" class="button secondary" @click="stop()">
            <PhStop v-if="live" weight="fill" :size="15" /> {{ live ? 'Stop sharing' : 'Cancel' }}
          </button>
          <button v-if="!live" type="button" class="button primary" :disabled="!ready" @click="start">
            <PhBroadcast :size="18" /> Start sharing
          </button>
        </div>
      </header>
      <p v-if="!live">All approved browser guests can see the shared window, even if they join later. Keep private details out of view.</p>
      <video :srcObject.prop="stream" autoplay muted playsinline disablepictureinpicture
        @loadeddata="ready = true" @error="stop('Preview unavailable. Try another window.')"></video>
      <p class="sound">
        <PhSpeakerHigh v-if="audio" :size="17" /><PhSpeakerSlash v-else :size="17" />
        {{ audio ? 'Audio track included · Preview muted' : 'No audio track · Guests will only see video' }}
      </p>
    </div>
    <p v-if="!live">Share only content you have permission to show. If the preview is black, cancel to stay in sync.</p>
  </section>
</template>

<style scoped>
.choose, .preview, .window-share { display: grid; align-content: start; min-width: 0; gap: 12px; }
.choose { padding-bottom: 16px; border-bottom: 1px solid var(--control); }
p { color: var(--muted); font-size: 13px; line-height: 1.5; }
p[role=alert] { color: var(--danger); }
header, strong, .actions, .sound { display: flex; align-items: center; gap: 8px; }
header { justify-content: space-between; flex-wrap: wrap; }
strong { font-size: 18px; letter-spacing: -.02em; }
video { width: 100%; max-height: 58dvh; aspect-ratio: 16/9; object-fit: contain; border-radius: 12px; background: #050507; }
</style>
