<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { PhFolderPlus, PhPlay, PhStar } from '@phosphor-icons/vue';

import brandArt from '@/assets/images/empty-cinema.jpg';
import type { VideoItem } from '@/types/video';
import { formatDuration, formatFileSize, getRelativeTime, getVideoThumbnail } from '@/utils/media';
import ProgressBar from '../ui/ProgressBar.vue';

const props = defineProps<{
  video: VideoItem | null;
  loading: boolean;
  hasFolders: boolean;
}>();

const emit = defineEmits<{
  play: [video: VideoItem];
  importFolder: [];
}>();

const thumbnailFailed = ref(false);
const availableThumbnail = computed(() => (props.video ? getVideoThumbnail(props.video) : null));
const backgroundSrc = computed(() =>
  availableThumbnail.value && !thumbnailFailed.value ? availableThumbnail.value : brandArt,
);
const isBrandArt = computed(() => !availableThumbnail.value || thumbnailFailed.value);
const actionLabel = computed(() =>
  props.video && props.video.watchedPercent > 0 ? 'Resume' : 'Play',
);
const durationLabel = computed(() => formatDuration(props.video?.duration || null));
const sizeLabel = computed(() => formatFileSize(props.video?.fileSize ?? 0));
const recencyLabel = computed(() => getRelativeTime(props.video?.lastWatchedAt ?? null));

watch(
  () => props.video?.thumbnailPath,
  () => {
    thumbnailFailed.value = false;
  },
);
</script>

<template>
  <section class="library-hero" aria-label="Featured title">
    <img
      class="library-hero-image"
      :class="{ 'is-brand': isBrandArt }"
      :src="backgroundSrc"
      :alt="video && !isBrandArt ? `Frame from ${video.title}` : 'A dark home cinema at night'"
      @error="thumbnailFailed = true"
    />
    <div class="library-hero-scrim"></div>

    <div v-if="loading" class="library-hero-content" aria-live="polite">
      <h2>Xish Play</h2>
      <p class="library-hero-summary">Reading folders and saved sessions from local app data.</p>
    </div>

    <div v-else-if="video" class="library-hero-content">
      <h2>{{ video.title }}</h2>
      <p class="library-hero-summary">
        {{
          video.isMissing
            ? 'The saved file path is unavailable. Rescan its folder to reconnect it.'
            : video.watchedPercent > 0
              ? `Resume ${video.title} from ${Math.round(video.watchedPercent)} percent.`
              : `Stored locally as ${video.fileName}.`
        }}
      </p>

      <div class="library-hero-meta">
        <span>{{ video.extension.toUpperCase() }}</span>
        <span>{{ durationLabel }}</span>
        <span>{{ sizeLabel }}</span>
        <span>{{ recencyLabel }}</span>
      </div>

      <div v-if="video.watchedPercent > 0" class="library-hero-progress">
        <ProgressBar :value="video.watchedPercent" :label="`${video.title} progress`" />
      </div>

      <div class="library-hero-actions">
        <button
          class="button primary"
          type="button"
          :disabled="video.isMissing"
          @click="emit('play', video)"
        >
          <PhPlay :size="18" weight="fill" aria-hidden="true" />
          {{ actionLabel }}
        </button>
        <RouterLink v-if="video.watchedPercent > 0" class="button secondary" to="/continue-watching">
          <PhStar :size="17" weight="light" aria-hidden="true" />
          Open queue
        </RouterLink>
      </div>
    </div>

    <div v-else class="library-hero-content">
      <h2>Your local cinema</h2>
      <p class="library-hero-summary">
        Import a folder of movies, TV shows, or personal videos. Xish Play keeps titles, watch progress, and resume points on this device.
      </p>

      <div class="library-hero-actions">
        <button class="button primary" type="button" :disabled="props.loading" @click="emit('importFolder')">
          <PhFolderPlus :size="18" weight="light" aria-hidden="true" />
          {{ hasFolders ? 'Import another folder' : 'Import folder' }}
        </button>
        <RouterLink v-if="hasFolders" class="button secondary" to="/folders">
          Manage sources
        </RouterLink>
      </div>
    </div>
  </section>
</template>
