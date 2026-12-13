<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import { PhArrowsClockwise, PhFolderPlus } from '@phosphor-icons/vue';

import EmptyState from '@/components/ui/EmptyState.vue';
import SeriesCard from '@/components/library/SeriesCard.vue';
import FolderSearch from '@/components/library/FolderSearch.vue';
import SeriesSpotlight from '@/components/library/SeriesSpotlight.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { getSeriesNextAction, watchedTime, type SeriesEpisode } from '@/utils/series';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const { folders, seriesCatalog, filteredSeries, loading, error, importProgress, searchQuery } = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError, transitioning } = storeToRefs(playbackStore);

const featured = computed(() => seriesCatalog.value.reduce<(typeof seriesCatalog.value)[number] | null>(
  (best, show) => !best || watchedTime(show.lastWatched?.video.lastWatchedAt ?? null) >
    watchedTime(best.lastWatched?.video.lastWatchedAt ?? null) ? show : best,
  null,
));
const featuredEpisode = computed(() => featured.value ? getSeriesNextAction(featured.value, settings.value.skipFiller) : null);
const seriesCount = computed(() => seriesCatalog.value.filter((show) => !show.film).length);
const filmCount = computed(() => seriesCatalog.value.length - seriesCount.value);

onMounted(() => {
  void settingsStore.loadSettings();
  void libraryStore.loadLibrary();
});

async function play(episode: SeriesEpisode) {
  try {
    await playbackStore.startPlayback(episode.video, settings.value, episode.video.lastPosition > 0);
  } catch {
    // Playback errors are shown in the page alert.
  }
}
</script>

<template>
  <section class="page-view library-page catalog-page">
    <header class="page-header">
      <div>
        <h1>Library</h1>
        <p v-if="seriesCatalog.length" class="page-subtitle">{{ seriesCount }} series · {{ filmCount }} {{ filmCount === 1 ? 'film' : 'films' }}</p>
      </div>
      <div v-if="folders.length" class="page-actions">
        <button class="button secondary" type="button" :disabled="loading || importProgress.active" @click="libraryStore.rescanAll()">
          <PhArrowsClockwise :size="17" aria-hidden="true" />
          Rescan
        </button>
        <button class="button primary" type="button" :disabled="loading || importProgress.active" @click="libraryStore.importSelectedFolder()">
          <PhFolderPlus :size="17" aria-hidden="true" />
          Import Folder
        </button>
      </div>
    </header>

    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <p v-if="playbackError" class="alert error" role="alert">{{ playbackError }}</p>

    <SeriesSpotlight
      :series="featured"
      :episode="featuredEpisode"
      :loading="loading"
      :busy="importProgress.active || transitioning"
      @play="play"
      @import-folder="libraryStore.importSelectedFolder()"
    />

    <section v-if="seriesCatalog.length" class="library-browse catalog-browse" aria-labelledby="catalog-title">
      <div class="catalog-toolbar">
        <h2 id="catalog-title">Your collection</h2>
        <FolderSearch placeholder="Search series, films, or episodes" />
      </div>
      <EmptyState
        v-if="!filteredSeries.length"
        title="No matching titles"
        :description="'No results for “' + searchQuery.trim() + '”.'"
        action-label="Clear search"
        @action="libraryStore.setSearchQuery('')"
      />
      <div v-else class="series-grid">
        <SeriesCard v-for="show in filteredSeries" :key="show.id" :series="show" />
      </div>
    </section>
  </section>
</template>
