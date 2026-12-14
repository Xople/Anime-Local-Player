<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { storeToRefs } from 'pinia';
import {
  PhArrowsClockwise, PhCaretDown, PhFolder, PhFolderPlus, PhFolders,
  PhLinkSimple, PhListBullets, PhSquaresFour,
} from '@phosphor-icons/vue';

import EmptyGuide from '@/components/ui/EmptyGuide.vue';
import LibraryFilters from '@/components/library/LibraryFilters.vue';
import VideoList from '@/components/library/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { groupByInitialLabel } from '@/utils/grouping';
import { formatFileSize } from '@/utils/media';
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
  searchQuery,
  statusFilter,
  fillerFilter,
} = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

const selectedLetter = ref('all');
const viewKey = 'local-watch-folder-view';
const listView = ref(localStorage.getItem(viewKey) !== 'grid');
const mediaBytes = computed(() =>
  videos.value.reduce((sum, video) => sum + (video.isMissing ? 0 : video.fileSize), 0),
);
const filtered = computed(() =>
  !!searchQuery.value.trim() || statusFilter.value !== 'all' || fillerFilter.value !== 'all',
);

function setView(list: boolean) {
  listView.value = list;
  localStorage.setItem(viewKey, list ? 'list' : 'grid');
}

function clearFilters() {
  libraryStore.setSearchQuery('');
  libraryStore.setStatusFilter('all');
  libraryStore.setFillerFilter('all');
}

const groupedFolders = computed(() =>
  groupByInitialLabel(libraryFolders.value, (summary) => summary.folder.name),
);

const letterOptions = computed(() => groupedFolders.value.map((group) => group.label));

const visibleFolders = computed(() => {
  const group = groupedFolders.value.find((item) => item.label === selectedLetter.value);

  return group?.items ?? groupedFolders.value.flatMap((item) => item.items);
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

function selectFolder(id: number | null) {
  libraryStore.setSelectedFolder(id);
  if (id === null) selectedLetter.value = 'all';
  window.scrollTo(0, 0);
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
      <div class="folders-heading">
        <h1>Folders</h1>
        <p v-if="selectedFolder" class="page-subtitle" :title="selectedFolder.path">
          {{ selectedFolder.path }}
        </p>
        <p v-else-if="hasFolders" class="page-subtitle">
          {{ folders.length }} local {{ folders.length === 1 ? 'folder' : 'folders' }}
          <template v-if="mediaBytes"> · {{ formatFileSize(mediaBytes) }}</template>
        </p>
      </div>

      <div v-if="hasFolders" class="page-actions">
        <button
          v-if="selectedFolderId !== null"
          class="button secondary"
          type="button"
          :disabled="loading || importProgress.active"
          @click="libraryStore.relink(selectedFolderId)"
        >
          <PhLinkSimple :size="16" weight="bold" aria-hidden="true" />
          Relink
        </button>
        <button
          class="button secondary"
          type="button"
          :disabled="loading || importProgress.active"
          @click="rescanActiveFolder()"
        >
          <PhArrowsClockwise :size="16" weight="bold" aria-hidden="true" />
          {{ selectedFolder ? 'Rescan' : 'Rescan all' }}
        </button>
        <button
          class="button primary"
          type="button"
          :disabled="loading || importProgress.active"
          @click="libraryStore.importSelectedFolder()"
        >
          <PhFolderPlus :size="17" weight="bold" aria-hidden="true" />
          Import folder
        </button>
      </div>
    </header>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="playbackError" class="alert error">{{ playbackError }}</p>

    <EmptyGuide
      v-if="!loading && !hasFolders"
      title="No local sources connected"
      description="Choose a folder of movies, TV shows, or personal videos. Xish Play scans it and keeps its records in local app data."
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
          <label v-if="letterOptions.length > 1" class="folder-select folder-initial">
            <select v-model="selectedLetter" aria-label="Filter folders by first letter">
              <option value="all">A–Z</option>
              <option v-for="letter in letterOptions" :key="letter" :value="letter">{{ letter }}</option>
            </select>
            <PhCaretDown :size="12" weight="bold" aria-hidden="true" />
          </label>
        </div>

        <button class="folder-source-button all-sources" type="button"
          :aria-pressed="selectedFolderId === null" @click="selectFolder(null)">
          <PhFolders :size="19" :weight="selectedFolderId === null ? 'fill' : 'regular'" aria-hidden="true" />
          <span>All folders</span>
          <span class="folder-source-count">{{ videos.length.toLocaleString() }}</span>
        </button>

        <ul class="folder-list">
          <li v-for="{ folder, videoCount } in visibleFolders" :key="folder.id">
            <button class="folder-source-button" type="button" :title="folder.path"
              :aria-pressed="selectedFolderId === folder.id" @click="selectFolder(folder.id)">
              <PhFolder :size="18" :weight="selectedFolderId === folder.id ? 'fill' : 'regular'" aria-hidden="true" />
              <span>{{ folder.name }}</span>
              <span class="folder-source-count">{{ videoCount.toLocaleString() }}</span>
            </button>
          </li>
        </ul>
      </aside>

      <div class="folder-videos-panel">
        <label class="folder-select folder-picker">
          <select aria-label="Choose folder" :value="selectedFolderId ?? ''"
            @change="selectFolder(Number(($event.target as HTMLSelectElement).value) || null)">
            <option value="">All folders ({{ videos.length.toLocaleString() }})</option>
            <optgroup v-for="group in groupedFolders" :key="group.label" :label="group.label">
              <option v-for="{ folder, videoCount } in group.items" :key="folder.id" :value="folder.id">
                {{ folder.name }} ({{ videoCount }})
              </option>
            </optgroup>
          </select>
          <PhCaretDown :size="12" weight="bold" aria-hidden="true" />
        </label>
        <LibraryFilters>
          <div class="folder-views" role="group" aria-label="Video layout">
            <button type="button" aria-label="List view" title="List view" :aria-pressed="listView"
              @click="setView(true)">
              <PhListBullets :size="18" weight="bold" aria-hidden="true" />
            </button>
            <button type="button" aria-label="Grid view" title="Grid view" :aria-pressed="!listView"
              @click="setView(false)">
              <PhSquaresFour :size="18" weight="bold" aria-hidden="true" />
            </button>
          </div>
        </LibraryFilters>

        <VideoList
          :videos="selectedFolderVideos"
          :loading="loading"
          :rows="listView"
          :title="selectedFolder?.name ?? 'All videos'"
          :empty-title="filtered ? 'No matching videos' : 'No videos in this folder'"
          :empty-description="filtered ? 'Try a different title or clear the filters.' : 'Rescan or choose another folder.'"
          :empty-action-label="filtered ? 'Clear filters' : ''"
          @empty-action="clearFilters"
          @play="playVideo"
          @mark-finished="libraryStore.markVideoFinished($event.id)"
          @reset-progress="libraryStore.resetVideoProgress($event.id)"
        />
      </div>
    </section>
  </section>
</template>
