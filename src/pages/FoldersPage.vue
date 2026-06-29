<script setup lang="ts">
import { onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import {
  PhArrowsClockwise,
  PhFolderPlus,
  PhMagnifyingGlass,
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
  selectedFolderVideos,
  selectedFolderId,
  selectedFolder,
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

async function rescanActiveFolder() {
  if (selectedFolderId.value === null) {
    await libraryStore.rescanAll();
    return;
  }

  await libraryStore.rescan(selectedFolderId.value);
}
</script>

<template>
  <section class="page-view folders-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">Sources</p>
        <h1>Folders</h1>
      </div>

      <div class="library-actions">
        <button
          class="button secondary"
          type="button"
          :disabled="loading || !hasFolders"
          @click="rescanActiveFolder()"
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

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="playbackError" class="alert error">{{ playbackError }}</p>

    <section class="folders-layout" aria-label="Folder browser">
      <aside class="folder-browser-panel" aria-label="Imported folders">
        <div class="folder-strip-header">
          <span>Sources</span>
          <small>{{ hasFolders ? `${folders.length} active` : 'No folders yet' }}</small>
        </div>

        <p v-if="!hasFolders" class="folder-empty-note">
          No sources yet.
        </p>

        <ul v-else class="folder-list vertical">
          <li>
            <button
              class="folder-source-button"
              type="button"
              :class="{ active: selectedFolderId === null }"
              @click="libraryStore.setSelectedFolder(null)"
            >
              <strong>All sources</strong>
              <span>{{ videos.length }} videos across {{ folders.length }} folders</span>
            </button>
          </li>

          <li v-for="folder in folders" :key="folder.id">
            <button
              class="folder-source-button"
              type="button"
              :class="{ active: selectedFolderId === folder.id }"
              @click="libraryStore.setSelectedFolder(folder.id)"
            >
              <strong>{{ folder.name }}</strong>
              <span>{{ folder.path }}</span>
            </button>
          </li>
        </ul>
      </aside>

      <div class="folder-videos-panel">
        <div class="toolbar">
          <label class="search-box">
            <PhMagnifyingGlass :size="17" weight="light" aria-hidden="true" />
            <input v-model="searchQuery" type="search" placeholder="Search in folder" />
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
          :videos="selectedFolderVideos"
          :loading="loading"
          :title="selectedFolder ? selectedFolder.name : 'All folder videos'"
          :eyebrow="selectedFolder ? 'Folder' : 'Sources'"
          :empty-title="selectedFolder ? 'No videos in this folder' : 'No videos in folders'"
          :empty-description="
            selectedFolder
              ? 'Rescan this folder or choose another source.'
              : 'Import a local folder first, then choose a source.'
          "
          @play="playVideo"
          @mark-finished="libraryStore.markVideoFinished($event.id)"
          @reset-progress="libraryStore.resetVideoProgress($event.id)"
        />
      </div>
    </section>
  </section>
</template>
