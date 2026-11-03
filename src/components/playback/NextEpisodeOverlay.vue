<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { PhPlay, PhX } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { formatDuration, getVideoThumbnail } from '@/utils/media';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();

const { videos } = storeToRefs(libraryStore);
const {
  nextPromptVideoId,
  playbackSequenceIds,
  currentVideoId,
  currentPosition,
  currentDuration,
} = storeToRefs(playbackStore);
const { settings } = storeToRefs(settingsStore);

const playbackSequence = computed(() =>
  playbackSequenceIds.value
    .map((id) => videos.value.find((video) => video.id === id))
    .filter((video) => video !== undefined),
);

const currentVideo = computed(
  () => playbackSequence.value.find((video) => video.id === currentVideoId.value) ?? null,
);

const nextVideo = computed(() => {
  if (nextPromptVideoId.value === null) {
    return null;
  }

  const currentIndex = playbackSequence.value.findIndex(
    (video) => video.id === nextPromptVideoId.value,
  );

  if (currentIndex < 0) {
    return null;
  }

  return playbackSequence.value.slice(currentIndex + 1).find((video) => !video.isMissing) ?? null;
});

const thumbnailFailed = ref(false);
const thumbnailSrc = computed(() => (nextVideo.value ? getVideoThumbnail(nextVideo.value) : null));
const remainingLabel = computed(() => {
  if (
    currentVideo.value?.id !== nextPromptVideoId.value ||
    currentPosition.value === null ||
    currentDuration.value === null
  ) {
    return 'Playing in your external player';
  }

  const remaining = Math.max(0, currentDuration.value - currentPosition.value);
  return `${formatDuration(remaining)} left in ${currentVideo.value?.title ?? 'this video'}`;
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
    await playbackStore.startPlayback(nextVideo.value, settings.value, playbackSequence.value);
  } catch {
    // Playback errors are already exposed through playbackStore.error.
  }
}

function dismissPrompt() {
  playbackStore.nextPromptVideoId = null;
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
        <span class="next-player-label">Up next</span>
        <strong>{{ nextVideo.title }}</strong>
        <p>{{ remainingLabel }}</p>

        <div class="next-player-actions">
          <button class="button primary" type="button" @click="playNextEpisode">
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
