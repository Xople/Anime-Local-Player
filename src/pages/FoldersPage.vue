<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import { PhArrowsClockwise, PhFolder, PhFolderPlus } from '@phosphor-icons/vue';

import EmptyGuide from '@/components/ui/EmptyGuide.vue';
import LibraryFilters from '@/components/library/LibraryFilters.vue';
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
  selectedFolderVideos,
  selectedFolderSequence,
  selectedFolderId,
  selectedFolder,
  loading,
  error,
  hasFolders,
} = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

const folderCounts = computed(() => {
  const counts = new Map<number, number>();

  for (const video of videos.value) {
    counts.set(video.folderId, (counts.get(video.folderId) ?? 0) + 1);
  }

  return counts;
});

onMounted(() => {
  void settingsStore.loadSettings();
  void libraryStore.loadLibrary();
});

async function playVideo(video: VideoItem) {
  try {
    await playbackStore.startPlayback(
      video,
      settings.value,
      selectedFolderSequence.value,
    );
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
        <h1>Folders</h1>
        <p class="page-subtitle">
          {{ videos.length }} titles from {{ folders.length }} local sources
        </p>
      </div>

      <div class="page-actions">
        <button
          class="button secondary"
          type="button"
          :disabled="loading || !hasFolders"
          @click="rescanActiveFolder()"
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

    <EmptyGuide
      v-if="!loading && !hasFolders"
      title="No local sources connected"
      description="Choose a folder of anime or films. Local Watch scans it and keeps its records in local app data."
      :steps="[
        'Supported files are found recursively.',
        'Original video files are never moved or renamed.',
        'A rescan reconnects files that were moved.',
      ]"
      action-label="Import folder"
      :disabled="loading"
      @action="libraryStore.importSelectedFolder()"
    />

    <section v-else class="folders-layout" aria-label="Folder browser">
      <aside class="folder-browser-panel" aria-label="Imported folders">
        <div class="folder-panel-header">
          <h2>Sources</h2>
          <small>{{ folders.length }} connected</small>
        </div>

        <ul class="folder-list">
          <li>
            <button
              class="folder-source-button"
              type="button"
              :class="{ active: selectedFolderId === null }"
              @click="libraryStore.setSelectedFolder(null)"
            >
              <PhFolder :size="19" weight="light" aria-hidden="true" />
              <span class="folder-source-content">
                <strong>All sources</strong>
                <span>{{ videos.length }} titles across {{ folders.length }} folders</span>
              </span>
              <span class="folder-source-count">{{ videos.length }}</span>
            </button>
          </li>

          <li v-for="folder in folders" :key="folder.id">
            <button
              class="folder-source-button"
              type="button"
              :class="{ active: selectedFolderId === folder.id }"
              @click="libraryStore.setSelectedFolder(folder.id)"
            >
              <PhFolder :size="19" weight="light" aria-hidden="true" />
              <span class="folder-source-content">
                <strong>{{ folder.name }}</strong>
                <span :title="folder.path">{{ folder.path }}</span>
              </span>
              <span class="folder-source-count">{{ folderCounts.get(folder.id) ?? 0 }}</span>
            </button>
          </li>
        </ul>
      </aside>

      <div class="folder-videos-panel">
        <LibraryFilters placeholder="Search in folder" />

        <VideoList
          :videos="selectedFolderVideos"
          :loading="loading"
          :title="selectedFolder ? selectedFolder.name : 'All folder videos'"
          :empty-title="selectedFolder ? 'No videos in this folder' : 'No videos in folders'"
          :empty-description="
            selectedFolder
              ? 'Rescan this folder or choose another source.'
              : 'The connected folders contain no supported video files.'
          "
          @play="playVideo"
          @mark-finished="libraryStore.markVideoFinished($event.id)"
          @reset-progress="libraryStore.resetVideoProgress($event.id)"
        />
      </div>
    </section>
  </section>
</template>
