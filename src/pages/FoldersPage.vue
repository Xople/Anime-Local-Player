<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { storeToRefs } from 'pinia';
import { PhArrowsClockwise, PhFolder, PhFolderPlus, PhLinkSimple } from '@phosphor-icons/vue';

import EmptyGuide from '@/components/ui/EmptyGuide.vue';
import LibraryFilters from '@/components/library/LibraryFilters.vue';
import VideoList from '@/components/library/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { groupByInitialLabel } from '@/utils/grouping';
import type { VideoItem } from '@/types/video';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const {
  folders,
  videos,
  libraryFolders,
  selectedFolderVideos,
  selectedFolderId,
  selectedFolder,
  loading,
  error,
  hasFolders,
  importProgress,
} = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

const selectedLetter = ref('all');

const groupedFolders = computed(() =>
  groupByInitialLabel(libraryFolders.value, (summary) => summary.folder.name),
);

const letterOptions = computed(() => groupedFolders.value.map((group) => group.label));

const visibleGroups = computed(() => {
  const group = groupedFolders.value.find((item) => item.label === selectedLetter.value);

  return group ? [group] : groupedFolders.value;
});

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
        <h1>Folders</h1>
        <p class="page-subtitle">
          {{ videos.length }} titles from {{ folders.length }} local sources
        </p>
      </div>

      <div class="page-actions">
        <button
          v-if="selectedFolderId !== null"
          class="button secondary"
          type="button"
          :disabled="loading || importProgress.active"
          @click="libraryStore.relink(selectedFolderId)"
        >
          <PhLinkSimple :size="17" weight="light" aria-hidden="true" />
          Relink Folder
        </button>
        <button
          class="button secondary"
          type="button"
          :disabled="loading || importProgress.active || !hasFolders"
          @click="rescanActiveFolder()"
        >
          <PhArrowsClockwise :size="17" weight="light" aria-hidden="true" />
          Rescan
        </button>
        <button
          class="button primary"
          type="button"
          :disabled="loading || importProgress.active"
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
        'Relink a source to keep progress after moving its folder.',
      ]"
      action-label="Import folder"
      :disabled="loading || importProgress.active"
      @action="libraryStore.importSelectedFolder()"
    />

    <section v-else class="folders-layout" aria-label="Folder browser">
      <aside class="folder-browser-panel" aria-label="Imported folders">
        <div class="folder-panel-header">
          <h2>Sources</h2>
          <small>{{ folders.length }} connected</small>
        </div>

        <button
          class="folder-source-button all-sources"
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

        <div
          v-if="letterOptions.length > 1"
          class="letter-filters"
          role="group"
          aria-label="Filter sources by letter"
        >
          <button
            class="letter-chip"
            type="button"
            :class="{ active: selectedLetter === 'all' }"
            :aria-pressed="selectedLetter === 'all'"
            @click="selectedLetter = 'all'"
          >
            All
          </button>
          <button
            v-for="letter in letterOptions"
            :key="letter"
            class="letter-chip"
            type="button"
            :class="{ active: selectedLetter === letter }"
            :aria-pressed="selectedLetter === letter"
            @click="selectedLetter = letter"
          >
            {{ letter }}
          </button>
        </div>

        <div v-for="group in visibleGroups" :key="group.label" class="folder-group">
          <div class="folder-group-label">
            <span class="folder-group-letter">{{ group.label }}</span>
            <span class="folder-group-rule" aria-hidden="true"></span>
            <small>{{ group.items.length }}</small>
          </div>

          <ul class="folder-list">
            <li v-for="summary in group.items" :key="summary.folder.id">
              <button
                class="folder-source-button"
                type="button"
                :class="{ active: selectedFolderId === summary.folder.id }"
                @click="libraryStore.setSelectedFolder(summary.folder.id)"
              >
                <PhFolder :size="19" weight="light" aria-hidden="true" />
                <span class="folder-source-content">
                  <strong>{{ summary.folder.name }}</strong>
                  <span :title="summary.folder.path">{{ summary.folder.path }}</span>
                </span>
                <span class="folder-source-count">{{ summary.videoCount }}</span>
              </button>
            </li>
          </ul>
        </div>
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
