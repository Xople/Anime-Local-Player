<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import { PhArrowCounterClockwise, PhCheckCircle, PhPlay } from '@phosphor-icons/vue';

import type { VideoItem, WatchStatus } from '@/types/video';
import ProgressBar from './ProgressBar.vue';

const props = defineProps<{
  video: VideoItem;
  index: number;
}>();

const emit = defineEmits<{
  play: [video: VideoItem];
  markFinished: [video: VideoItem];
  resetProgress: [video: VideoItem];
}>();

const statusLabel: Record<WatchStatus, string> = {
  new: 'New',
  watching: 'Watching',
  finished: 'Finished',
  missing: 'Missing',
};

const formattedSize = computed(() => {
  if (!props.video.fileSize) {
    return 'Unknown size';
  }

  const megabytes = props.video.fileSize / 1024 / 1024;
  return `${megabytes.toFixed(megabytes >= 100 ? 0 : 1)} MB`;
});

const extensionLabel = computed(() => props.video.extension.toUpperCase());
const episodeNumber = computed(() => props.index.toString().padStart(2, '0'));
const thumbnailFailed = ref(false);
const thumbnailSrc = computed(() => {
  if (!props.video.thumbnailPath || thumbnailFailed.value) {
    return null;
  }

  try {
    return convertFileSrc(props.video.thumbnailPath);
  } catch {
    return null;
  }
});

watch(
  () => props.video.thumbnailPath,
  () => {
    thumbnailFailed.value = false;
  },
);
</script>

<template>
  <article class="video-card">
    <span class="episode-number">{{ episodeNumber }}</span>

    <button class="episode-thumb" type="button" @click="emit('play', video)">
      <img
        v-if="thumbnailSrc"
        class="episode-thumb-image"
        :src="thumbnailSrc"
        :alt="`${video.title} thumbnail`"
        loading="lazy"
        @error="thumbnailFailed = true"
      />
      <span v-else class="episode-format">{{ extensionLabel }}</span>
      <span class="episode-play">
        <PhPlay :size="19" weight="light" aria-hidden="true" />
      </span>
    </button>

    <div class="video-main">
      <div>
        <div class="video-title-row">
          <h3>{{ video.title }}</h3>
          <span class="status-pill" :class="video.status">
            {{ statusLabel[video.status] }}
          </span>
        </div>
        <p class="video-meta">{{ video.fileName }} - {{ formattedSize }}</p>
        <p class="video-path">{{ video.filePath }}</p>
      </div>

      <ProgressBar :value="video.watchedPercent" :label="`${video.title} progress`" />
    </div>

    <div class="video-actions" aria-label="Video actions">
      <button
        class="icon-button"
        type="button"
        title="Mark as finished"
        @click="emit('markFinished', video)"
      >
        <PhCheckCircle :size="17" weight="light" aria-hidden="true" />
      </button>
      <button
        class="icon-button"
        type="button"
        title="Reset progress"
        @click="emit('resetProgress', video)"
      >
        <PhArrowCounterClockwise :size="17" weight="light" aria-hidden="true" />
      </button>
    </div>
  </article>
</template>
