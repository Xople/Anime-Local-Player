<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { PhArrowCounterClockwise, PhCheckCircle, PhPlay } from '@phosphor-icons/vue';

import type { VideoItem, WatchStatus } from '@/types/video';
import { formatDuration, formatFileSize, getVideoThumbnail } from '@/utils/media';
import ProgressBar from '../ui/ProgressBar.vue';

const props = defineProps<{
  video: VideoItem;
  row?: boolean;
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

const thumbnailFailed = ref(false);
const thumbnailSrc = computed(() => getVideoThumbnail(props.video));
const durationLabel = computed(() => formatDuration(props.video.duration || null));
const sizeLabel = computed(() => formatFileSize(props.video.fileSize));
const fillerBadge = computed(() => {
  if (props.video.isFiller) {
    return {
      label: 'Filler',
      kind: 'filler',
      title: 'Filler episode (AnimeFillerList)',
    };
  }

  if (props.video.fillerType === 'mixed') {
    return {
      label: 'Mixed',
      kind: 'mixed',
      title: 'Mixed Canon/Filler episode (AnimeFillerList)',
    };
  }

  return null;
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
    <button
      class="video-thumb"
      type="button"
      :tabindex="row ? -1 : undefined"
      :aria-label="`Play ${video.title}`"
      @click="emit('play', video)"
    >
      <img
        v-if="thumbnailSrc && !thumbnailFailed"
        :src="thumbnailSrc"
        :alt="`Frame from ${video.title}`"
        loading="lazy"
        @error="thumbnailFailed = true"
      />
      <span v-else class="video-thumb-fallback"><span>{{ video.extension.toUpperCase() }}</span></span>
      <span
        v-if="fillerBadge && !row"
        class="video-filler-badge"
        :class="fillerBadge.kind"
        :title="fillerBadge.title"
      >
        {{ fillerBadge.label }}
      </span>
      <span v-if="!row" class="video-duration">{{ durationLabel }}</span>
      <span class="video-play-badge">
        <PhPlay :size="17" weight="fill" aria-hidden="true" />
      </span>
    </button>

    <div class="video-card-body">
      <template v-if="row">
        <button class="row-title" type="button" :title="video.fileName" :aria-label="`Play ${video.title}`"
          @click="emit('play', video)">
          <strong>{{ video.title }}</strong>
          <span>
            {{ video.extension.toUpperCase() }}
            <template v-if="video.duration"> · {{ durationLabel }}</template>
            <span v-if="fillerBadge" class="row-filler" :title="fillerBadge.title"> · {{ fillerBadge.label }}</span>
          </span>
        </button>
        <span class="row-size">{{ sizeLabel }}</span>
        <div class="row-status">
          <span class="video-status" :class="video.status">{{ statusLabel[video.status] }}</span>
          <ProgressBar v-if="video.status === 'watching'" :value="video.watchedPercent"
            :label="`${video.title} progress`" />
        </div>
      </template>
      <template v-else>
        <div class="video-card-heading">
          <h3>{{ video.title }}</h3>
          <span class="video-status" :class="video.status">{{ statusLabel[video.status] }}</span>
        </div>
        <p class="video-source" :title="`${video.fileName}, ${sizeLabel}`">
          {{ video.fileName }}
        </p>
        <ProgressBar :value="video.watchedPercent" :label="`${video.title} progress`" />
      </template>

      <div class="video-card-actions">
        <button
          class="icon-button"
          type="button"
          aria-label="Mark as finished"
          title="Mark as finished"
          @click="emit('markFinished', video)"
        >
          <PhCheckCircle :size="row ? 18 : 16" :weight="row ? 'regular' : 'light'" aria-hidden="true" />
        </button>
        <button
          class="icon-button"
          type="button"
          aria-label="Reset progress"
          title="Reset progress"
          @click="emit('resetProgress', video)"
        >
          <PhArrowCounterClockwise :size="row ? 18 : 16" :weight="row ? 'regular' : 'light'" aria-hidden="true" />
        </button>
      </div>
    </div>
  </article>
</template>
