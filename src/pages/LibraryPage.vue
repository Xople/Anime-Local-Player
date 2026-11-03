<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import { PhArrowsClockwise, PhFolderPlus } from '@phosphor-icons/vue';

import LibraryFilters from '@/components/library/LibraryFilters.vue';
import LibraryHero from '@/components/library/LibraryHero.vue';
import VideoList from '@/components/library/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import type { VideoItem } from '@/types/video';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const {
  folders,
  videos,
  continueWatching,
  filteredVideos,
  loading,
  error,
  hasFolders,
} = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

const featuredVideo = computed<VideoItem | null>(
  () => continueWatching.value[0] ?? videos.value[0] ?? null,
);

onMounted(() => {
  void settingsStore.loadSettings();
  void libraryStore.loadLibrary();
});

async function playVideo(video: VideoItem) {
  try {
    await playbackStore.startPlayback(video, settings.value, videos.value);
  } catch {
    // Playback errors are exposed through playbackError for the page alert.
  }
}
</script>

<template>
  <section class="page-view library-page">
    <header class="page-header">
      <div>
        <h1>Library</h1>
        <p class="page-subtitle">
          {{ videos.length }} titles from {{ folders.length }} local folders
        </p>
      </div>

      <div class="page-actions">
        <button
          class="button secondary"
          type="button"
          :disabled="loading || !hasFolders"
          @click="libraryStore.rescanAll()"
        >
          <PhArrowsClockwise :size="17" weight="light" aria-hidden="true" />
          Rescan
        </button>
        <button
          class="button primary"
          type="button"
          :disabled="loading"
          @click="libraryStore.importSelectedFolder()"
        >
          <PhFolderPlus :size="17" weight="light" aria-hidden="true" />
          Import Folder
        </button>
      </div>
    </header>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="playbackError" class="alert error">{{ playbackError }}</p>

    <LibraryHero
      :video="featuredVideo"
      :loading="loading"
      :has-folders="hasFolders"
      @play="playVideo"
      @import-folder="libraryStore.importSelectedFolder()"
    />

    <section class="library-browse" aria-label="Library browser">
      <LibraryFilters placeholder="Search title" />

      <VideoList
        :videos="filteredVideos"
        :loading="loading"
        title="All videos"
        empty-title="No videos match this view"
        empty-description="Clear the search or choose another status to see the rest of your collection."
        @play="playVideo"
        @mark-finished="libraryStore.markVideoFinished($event.id)"
        @reset-progress="libraryStore.resetVideoProgress($event.id)"
      />
    </section>
  </section>
</template>
