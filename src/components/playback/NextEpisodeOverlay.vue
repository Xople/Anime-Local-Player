<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { PhPlay, PhX } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { formatDuration, getVideoThumbnail } from '@/utils/media';
import { getNextPlaybackVideo } from '@/utils/series';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();

const { seriesByVideo } = storeToRefs(libraryStore);
const {
  nextPromptVideoId,
  currentVideoId,
  currentPosition,
  currentDuration,
  transitioning,
} = storeToRefs(playbackStore);
const { settings } = storeToRefs(settingsStore);

const nextVideo = computed(() => {
  const id = nextPromptVideoId.value;
  return id === null ? null : getNextPlaybackVideo(seriesByVideo.value.get(id), id, settings.value.skipFiller);
});

const thumbnailFailed = ref(false);
const thumbnailSrc = computed(() => (nextVideo.value ? getVideoThumbnail(nextVideo.value) : null));
const remainingLabel = computed(() => {
  if (
    currentVideoId.value !== nextPromptVideoId.value ||
    currentPosition.value === null ||
    currentDuration.value === null
  ) {
    return 'Ready to play';
  }

  const remaining = Math.max(0, currentDuration.value - currentPosition.value);
  return formatDuration(remaining) + ' left in the current episode';
});

watch(
  () => nextVideo.value?.thumbnailPath,
  () => {
    thumbnailFailed.value = false;
  },
);

async function playNextEpisode() {
  if (!nextVideo.value) {
    return;
  }

  try {
    await playbackStore.startPlayback(nextVideo.value, settings.value);
  } catch {
    // Playback errors are already exposed through playbackStore.error.
  }
}

function dismissPrompt() {
  playbackStore.dismissNextPrompt();
}
</script>

<template>
  <Transition name="next-overlay">
    <aside v-if="nextVideo" class="next-player-overlay" aria-label="Next episode">
      <div class="next-player-thumb">
        <img
          v-if="thumbnailSrc && !thumbnailFailed"
          :src="thumbnailSrc"
          :alt="`Frame from ${nextVideo.title}`"
          @error="thumbnailFailed = true"
        />
        <span v-else class="video-thumb-fallback"><span>{{ nextVideo.extension.toUpperCase() }}</span></span>
      </div>

      <div class="next-player-content">
        <div class="next-player-meta">
          <span class="next-player-label">Up next</span>
          <span v-if="nextVideo.isFiller" class="next-player-filler-tag">Filler</span>
        </div>
        <strong>{{ nextVideo.title }}</strong>
        <p>{{ remainingLabel }}</p>

        <div class="next-player-actions">
          <button class="button primary" type="button" :disabled="transitioning" @click="playNextEpisode">
            <PhPlay :size="16" weight="fill" aria-hidden="true" />
            Play next
          </button>
          <button
            class="icon-button"
            type="button"
            aria-label="Dismiss next episode"
            title="Dismiss next episode"
            @click="dismissPrompt"
          >
            <PhX :size="16" weight="light" aria-hidden="true" />
          </button>
        </div>
      </div>
    </aside>
  </Transition>
</template>
