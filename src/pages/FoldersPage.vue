<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import {
  PhUsersThree, PhArrowLeft, PhArrowsClockwise, PhCaretDown, PhFolderPlus, PhFolders, PhMagnifyingGlass, PhPlay,
  PhLinkSimple, PhListBullets, PhSquaresFour,
} from '@phosphor-icons/vue';

import FolderCard from '@/components/library/FolderCard.vue';
import FolderSpotlight from '@/components/library/FolderSpotlight.vue';
import FolderRail from '@/components/library/FolderRail.vue';
import { watchedTime, type LibrarySeries } from '@/utils/series';
import EmptyGuide from '@/components/ui/EmptyGuide.vue';
import CategoryFilter from '@/components/library/CategoryFilter.vue';
import LibraryFilters from '@/components/library/LibraryFilters.vue';
import VideoList from '@/components/library/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { groupByInitialLabel } from '@/utils/grouping';
import { formatDuration, getVideoThumbnail } from '@/utils/media';
import type { VideoItem } from '@/types/video';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const {
  categorySeries,
  categoryNames,
  continueWatching,
  categoryFilter,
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
const { error: playbackError, transitioning } = storeToRefs(playbackStore);

const allVideos = ref(false);
const browser = ref<HTMLElement>();
const browsing = computed(() => !selectedFolder.value && !allVideos.value);
watch(categoryFilter, () => { allVideos.value = false; clearFilters(); });
const viewKey = 'local-watch-folder-view';
const listView = ref(localStorage.getItem(viewKey) !== 'grid');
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

const rows = computed(() => {
  const sorted = groupedFolders.value.flatMap(group => group.items);
  return categoryNames.value.map(category => ({
    category, items: sorted.filter(item => item.folder.category === category),
  })).filter(row => row.items.length);
});

const inProgress = computed(() => continueWatching.value.filter(video =>
  categoryFilter.value === null || libraryStore.seriesByVideo.get(video.id)?.folder.category === categoryFilter.value,
));

const playable = computed(() => categorySeries.value.filter(show => show.nextEpisode)
  .sort((a, b) => watchedTime(b.lastWatched?.video.lastWatchedAt ?? null) -
    watchedTime(a.lastWatched?.video.lastWatchedAt ?? null) ||
    Number(!!b.artworkVideo) - Number(!!a.artworkVideo)));

const covers = computed(() => {
  const map = new Map<number, LibrarySeries>();
  for (const show of playable.value) {
    if (!map.has(show.folder.id)) map.set(show.folder.id, show);
  }
  return map;
});

const featured = computed(() => selectedFolder.value
  ? playable.value.filter(show => show.folder.id === selectedFolderId.value)
  : [...covers.value.values()]);

function progressTitle(video: VideoItem) {
  return video.title.replace(/\[[^\]]*\]/g, ' ').replace(/\s+/g, ' ').trim() || video.title;
}

async function searchVideos() {
  allVideos.value = true;
  await nextTick();
  browser.value?.querySelector('input')?.focus();
}

onMounted(() => {
  if (browsing.value) clearFilters();
  void settingsStore.loadSettings();
  void libraryStore.loadLibrary();
});

async function playVideo(video: VideoItem, resume = settings.value.autoResume) {
  try {
    await playbackStore.startPlayback(video, settings.value, resume);
  } catch {
    // Playback errors are exposed through playbackError for the page alert.
  }
}

function selectFolder(id: number | null) {
  libraryStore.setSelectedFolder(id);
  allVideos.value = false;
  clearFilters();
  window.scrollTo(0, 0);
}
</script>

<template>
  <section class="page-view folders-page">
    <header class="page-header">
      <div class="folders-heading">
        <h1>Folders</h1>
        <CategoryFilter v-if="hasFolders" />
        <label v-if="hasFolders" class="folder-select folder-picker">
          <PhFolders :size="17" aria-hidden="true" />
          <select aria-label="Choose folder" :title="selectedFolder?.path ?? 'All folders'" :value="selectedFolderId ?? ''"
            @change="selectFolder(Number(($event.target as HTMLSelectElement).value) || null)">
            <option value="">All folders</option>
            <optgroup v-for="group in groupedFolders" :key="group.label" :label="group.label">
              <option v-for="{ folder, videoCount } in group.items" :key="folder.id" :value="folder.id">
                {{ folder.name }} ({{ videoCount }})
              </option>
            </optgroup>
          </select>
          <PhCaretDown :size="12" weight="bold" aria-hidden="true" />
        </label>
      </div>

      <div v-if="hasFolders" class="page-actions">
        <button v-if="browsing" class="icon-button" type="button" aria-label="Search all videos"
          title="Search all videos" @click="searchVideos">
          <PhMagnifyingGlass :size="20" weight="bold" aria-hidden="true" />
        </button>
        <RouterLink class="button secondary party-trigger" to="/watch-party?from=folders">
          <PhUsersThree :size="19" weight="fill" aria-hidden="true" /> Watch Party
        </RouterLink>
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
          @click="libraryStore.rescan(selectedFolderId ?? undefined)"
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

    <template v-else-if="hasFolders">
      <div v-if="!browsing" class="folder-path">
        <button type="button" @click="selectFolder(null)">
          <PhArrowLeft :size="16" aria-hidden="true" /> Browse folders
        </button>
        <span :title="selectedFolder?.path">{{ selectedFolder?.path ?? 'All videos' }}</span>
      </div>

      <FolderSpotlight v-if="browsing || selectedFolder" :titles="featured"
        :in-folder="!!selectedFolder" :skip-filler="settings.skipFiller" :busy="transitioning"
        @open="selectFolder" @play="playVideo($event, true)" />

      <div v-if="browsing" class="folder-shelves">
        <FolderRail v-for="row in rows" :key="row.category" :title="row.category || 'Uncategorized'" :count="row.items.length">
          <FolderCard v-for="summary in row.items" :key="summary.folder.id" :summary="summary"
            :show="covers.get(summary.folder.id)" @open="selectFolder" />
        </FolderRail>
        <FolderRail v-if="inProgress.length" title="In progress" :count="inProgress.length">
          <button v-for="video in inProgress" :key="video.id" class="shelf-tile" type="button"
            :disabled="transitioning" :title="video.title" @click="playVideo(video, true)">
            <img v-if="getVideoThumbnail(video)" :src="getVideoThumbnail(video)!" loading="lazy" alt=""
              @error="($event.target as HTMLImageElement).hidden = true" />
            <span class="shelf-caption">
              <strong>{{ progressTitle(video) }}</strong>
              <small><PhPlay :size="13" weight="fill" aria-hidden="true" /> {{ formatDuration(video.lastPosition) }}
                <template v-if="video.duration"> / {{ formatDuration(video.duration) }}</template>
              </small>
            </span>
            <span class="shelf-progress" :style="{ width: video.watchedPercent + '%' }"></span>
          </button>
        </FolderRail>
      </div>

      <div v-else ref="browser" class="folder-videos-panel">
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
    </template>
    <div v-else class="skeleton-thumb folder-loading" role="status" aria-label="Loading folders"></div>
  </section>
</template>
