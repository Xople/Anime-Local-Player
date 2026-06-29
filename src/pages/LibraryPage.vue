<script setup lang="ts">
import { onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import {
  PhArrowsClockwise,
  PhFolder,
  PhFolderPlus,
  PhMagnifyingGlass,
  PhPlayCircle,
  PhVideo,
} from '@phosphor-icons/vue';

import VideoList from '@/components/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import type { VideoItem, WatchStatus } from '@/types/video';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const {
  folders,
  videos,
  continueWatching,
  filteredVideos,
  searchQuery,
  statusFilter,
  loading,
  error,
  hasFolders,
} = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

const statusFilters: Array<{ label: string; value: WatchStatus | 'all' }> = [
  { label: 'All', value: 'all' },
  { label: 'New', value: 'new' },
  { label: 'Watching', value: 'watching' },
  { label: 'Finished', value: 'finished' },
];

onMounted(() => {
  void settingsStore.loadSettings();
  void libraryStore.loadLibrary();
});

async function playVideo(video: VideoItem) {
  try {
    await playbackStore.startPlayback(video, settings.value);
  } catch {
    // Playback errors are exposed through playbackError for the page alert.
  }
}
</script>

<template>
  <section class="page-view library-page">
    <header class="library-hero">
      <div class="library-copy">
        <p class="eyebrow">Local files</p>
        <h1>Watch Library</h1>
        <p>Local episodes, films, and unfinished sessions.</p>
      </div>

      <div class="library-actions">
        <button
          class="button secondary"
          type="button"
          :disabled="loading || !hasFolders"
          @click="libraryStore.rescanAll()"
        >
          <PhArrowsClockwise :size="18" weight="light" aria-hidden="true" />
          Rescan
        </button>
        <button
          class="button primary"
          type="button"
          :disabled="loading"
          @click="libraryStore.importSelectedFolder()"
        >
          <PhFolderPlus :size="18" weight="light" aria-hidden="true" />
          Import Folder
        </button>
      </div>
    </header>

    <div class="library-stats" aria-label="Library summary">
      <article>
        <span><PhFolder :size="16" weight="light" aria-hidden="true" /> Folders</span>
        <strong>{{ folders.length }}</strong>
      </article>
      <article>
        <span><PhVideo :size="16" weight="light" aria-hidden="true" /> Videos</span>
        <strong>{{ videos.length }}</strong>
      </article>
      <article>
        <span><PhPlayCircle :size="16" weight="light" aria-hidden="true" /> Watching</span>
        <strong>{{ continueWatching.length }}</strong>
      </article>
    </div>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="playbackError" class="alert error">{{ playbackError }}</p>

    <section class="library-browse" aria-label="Library browser">
      <div class="toolbar">
        <label class="search-box">
          <PhMagnifyingGlass :size="17" weight="light" aria-hidden="true" />
          <input v-model="searchQuery" type="search" placeholder="Search title" />
        </label>

        <div class="segmented-control" aria-label="Status filter">
          <button
            v-for="filter in statusFilters"
            :key="filter.value"
            type="button"
            :class="{ active: statusFilter === filter.value }"
            @click="libraryStore.setStatusFilter(filter.value)"
          >
            {{ filter.label }}
          </button>
        </div>
      </div>

      <VideoList
        :videos="filteredVideos"
        :loading="loading"
        title="All videos"
        empty-title="No videos in library"
        empty-description="Import a local folder first, then scanned episodes will appear as compact rows."
        @play="playVideo"
        @mark-finished="libraryStore.markVideoFinished($event.id)"
        @reset-progress="libraryStore.resetVideoProgress($event.id)"
      />
    </section>
  </section>
</template>
