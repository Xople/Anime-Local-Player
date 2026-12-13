<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { PhPauseCircle } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { formatDuration, getVideoThumbnail } from '@/utils/media';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const { videos } = storeToRefs(libraryStore);
const {
  activeSessionId,
  currentVideoId,
  currentPosition,
  currentDuration,
  currentPaused,
  transitioning,
} = storeToRefs(playbackStore);

const stopping = ref(false);
const thumbnailFailed = ref(false);

const currentVideo = computed(
  () => videos.value.find((video) => video.id === currentVideoId.value) ?? null,
);
const isVisible = computed(() => currentVideo.value !== null && activeSessionId.value !== null);
const thumbnailSrc = computed(() => (currentVideo.value ? getVideoThumbnail(currentVideo.value) : null));
const livePercent = computed(() => {
  if (currentPosition.value === null || currentDuration.value === null || currentDuration.value <= 0) {
    return currentVideo.value?.watchedPercent ?? 0;
  }

  return Math.min(100, Math.max(0, (currentPosition.value / currentDuration.value) * 100));
});
const positionLabel = computed(() => formatDuration(currentPosition.value));
const durationLabel = computed(() => formatDuration(currentDuration.value));

watch(
  () => currentVideo.value?.thumbnailPath,
  () => {
    thumbnailFailed.value = false;
  },
);

async function stopPlayback() {
  stopping.value = true;

  try {
    await playbackStore.stopActivePlayback();
  } catch {
    // The playback store exposes stop failures through its error state.
  } finally {
    stopping.value = false;
  }
}
</script>

<template>
  <aside v-if="isVisible && currentVideo" class="now-playing-bar" aria-label="Now playing">
    <div class="now-playing-thumb">
      <img
        v-if="thumbnailSrc && !thumbnailFailed"
        :src="thumbnailSrc"
        :alt="`Frame from ${currentVideo.title}`"
        @error="thumbnailFailed = true"
      />
      <span v-else class="video-thumb-fallback"><span>{{ currentVideo.extension.toUpperCase() }}</span></span>
    </div>

    <div class="now-playing-content">
      <div class="now-playing-heading">
        <span class="playing-indicator" :class="{ paused: currentPaused }"><span></span>{{ currentPaused ? 'Paused' : 'Playing' }}</span>
        <strong>{{ currentVideo.title }}</strong>
      </div>

      <div class="progress-wrap">
        <div class="progress-track" role="progressbar" aria-label="Live playback progress" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="Math.round(livePercent)">
          <div class="progress-fill" :style="{ width: `${livePercent}%` }"></div>
        </div>
        <span class="now-playing-time">{{ positionLabel }} / {{ durationLabel }}</span>
      </div>
    </div>

    <div class="now-playing-actions">
      <span class="now-playing-note">External player window</span>
      <button class="button danger" type="button" :disabled="stopping || transitioning" @click="stopPlayback">
        <PhPauseCircle :size="17" weight="light" aria-hidden="true" />
        {{ stopping ? 'Stopping' : 'Stop' }}
      </button>
    </div>
  </aside>
</template>
