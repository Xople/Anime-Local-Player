<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { PhFolder, PhFolderPlus, PhPlay } from '@phosphor-icons/vue';

import brandArt from '@/assets/images/empty-cinema.jpg';
import type { LibraryFolderSummary } from '@/types/folder';
import { formatDuration, getVideoThumbnail } from '@/utils/media';

const props = defineProps<{
  summary: LibraryFolderSummary | null;
  loading: boolean;
  hasFolders: boolean;
}>();

const emit = defineEmits<{
  resume: [videoId: number];
  open: [folderId: number];
  importFolder: [];
}>();

const thumbnailFailed = ref(false);
const lastVideo = computed(() => props.summary?.lastWatchedVideo ?? null);
const thumbnailSrc = computed(() => (lastVideo.value ? getVideoThumbnail(lastVideo.value) : null));
const backgroundSrc = computed(() =>
  thumbnailSrc.value && !thumbnailFailed.value ? thumbnailSrc.value : brandArt,
);
const isBrandArt = computed(() => !thumbnailSrc.value || thumbnailFailed.value);
const durationLabel = computed(() => formatDuration(lastVideo.value?.duration || null));

watch(
  () => lastVideo.value?.thumbnailPath,
  () => {
    thumbnailFailed.value = false;
  },
);
</script>

<template>
  <section class="library-hero folder-spotlight" aria-label="Featured folder">
    <img
      class="library-hero-image"
      :class="{ 'is-brand': isBrandArt }"
      :src="backgroundSrc"
      :alt="lastVideo ? `Frame from ${lastVideo.title}` : 'A dark home cinema at night'"
      @error="thumbnailFailed = true"
    />
    <div class="library-hero-scrim"></div>

    <div v-if="loading" class="library-hero-content">
      <h2>Xish Play</h2>
      <p class="library-hero-summary">Reading local folders and saved sessions.</p>
    </div>

    <div v-else-if="summary" class="library-hero-content">
      <h2>{{ summary.folder.name }}</h2>
      <p class="library-hero-summary">
        {{
          lastVideo
            ? `Last watched ${lastVideo.title} at ${Math.round(lastVideo.watchedPercent)} percent.`
            : `${summary.videoCount} titles are available in this folder.`
        }}
      </p>

      <div v-if="lastVideo" class="library-hero-meta">
        <span>{{ durationLabel }}</span>
        <span>{{ lastVideo.extension.toUpperCase() }}</span>
        <span>{{ summary.videoCount }} titles</span>
      </div>

      <div class="library-hero-actions">
        <button
          v-if="lastVideo"
          class="button primary"
          type="button"
          @click="emit('resume', lastVideo.id)"
        >
          <PhPlay :size="18" weight="fill" aria-hidden="true" />
          Resume
        </button>
        <button class="button secondary" type="button" @click="emit('open', summary.folder.id)">
          <PhFolder :size="17" weight="light" aria-hidden="true" />
          Open folder
        </button>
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
      </div>
    </div>
  </section>
</template>
