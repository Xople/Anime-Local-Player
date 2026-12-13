<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { PhFolder, PhPlay } from '@phosphor-icons/vue';

import type { LibraryFolderSummary } from '@/types/folder';
import { getVideoThumbnail } from '@/utils/media';

const props = defineProps<{
  summary: LibraryFolderSummary;
}>();

const emit = defineEmits<{
  open: [folderId: number];
}>();

const thumbnailFailed = ref(false);
const thumbnailSrc = computed(() =>
  props.summary.lastWatchedVideo ? getVideoThumbnail(props.summary.lastWatchedVideo) : null,
);
const hasThumbnail = computed(() => thumbnailSrc.value !== null && !thumbnailFailed.value);

watch(
  () => props.summary.lastWatchedVideo?.thumbnailPath,
  () => {
    thumbnailFailed.value = false;
  },
);
</script>

<template>
  <article class="folder-card">
    <button
      class="folder-thumb"
      type="button"
      :aria-label="`Open ${summary.folder.name}`"
      @click="emit('open', summary.folder.id)"
    >
      <img
        v-if="hasThumbnail && thumbnailSrc"
        :src="thumbnailSrc"
        :alt="`Frame from ${summary.lastWatchedVideo?.title}`"
        loading="lazy"
        @error="thumbnailFailed = true"
      />
      <span v-else class="folder-thumb-fallback">
        <PhFolder :size="38" weight="light" aria-hidden="true" />
      </span>

      <span v-if="summary.lastWatchedVideo" class="folder-play-badge">
        <PhPlay :size="17" weight="fill" aria-hidden="true" />
      </span>
    </button>

    <div class="folder-card-body">
      <div class="folder-card-heading">
        <h3>{{ summary.folder.name }}</h3>
        <span>{{ summary.videoCount }} titles</span>
      </div>

      <p class="folder-last-watched">
        {{
          summary.lastWatchedVideo
            ? `Last watched: ${summary.lastWatchedVideo.title}`
            : 'No saved session yet'
        }}
      </p>

      <div v-if="summary.lastWatchedVideo" class="folder-progress">
        <div
          class="progress-track"
          role="progressbar"
          :aria-label="`${summary.folder.name} last session progress`"
          aria-valuemin="0"
          aria-valuemax="100"
          :aria-valuenow="Math.round(summary.lastWatchedVideo.watchedPercent)"
        >
          <div
            class="progress-fill"
            :style="{ width: `${summary.lastWatchedVideo.watchedPercent}%` }"
          ></div>
        </div>
        <span>{{ Math.round(summary.lastWatchedVideo.watchedPercent) }}%</span>
      </div>
    </div>
  </article>
</template>
