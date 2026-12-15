<script setup lang="ts">
import { computed } from 'vue';
import { PhFolderOpen } from '@phosphor-icons/vue';
import type { LibraryFolderSummary } from '@/types/folder';
import type { LibrarySeries } from '@/utils/series';
import SeriesArtwork from './SeriesArtwork.vue';

const props = defineProps<{ summary: LibraryFolderSummary; show?: LibrarySeries }>();
defineEmits<{ open: [folderId: number] }>();

const cover = computed(() => {
  const show = props.show;
  if (!show) return null;
  // Use a different still from the featured episode when the folder has one.
  const frame = show.episodes.find(({ video }) =>
    !video.isMissing && video.thumbnailPath && video.id !== show.artworkVideo?.id);
  return frame ? { ...show, artworkVideo: frame.video } : show;
});
</script>

<template>
  <button class="shelf-tile" type="button" :title="summary.folder.path"
    :aria-label="'Open folder ' + summary.folder.name" @click="$emit('open', summary.folder.id)">
    <SeriesArtwork :series="cover" lazy />
    <span class="shelf-caption">
      <strong>{{ summary.folder.name }}</strong>
      <small>
        <PhFolderOpen :size="15" weight="fill" aria-hidden="true" />
        {{ summary.videoCount.toLocaleString() }} {{ summary.videoCount === 1 ? 'video' : 'videos' }}
      </small>
    </span>
  </button>
</template>
