<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { useRoute } from 'vue-router';
import { PhUsersThree, PhArrowLeft, PhArrowCounterClockwise, PhCheck, PhFolderOpen, PhPlay } from '@phosphor-icons/vue';

import SaveTitle from '@/components/library/SaveTitle.vue';
import SeriesArtwork from '@/components/library/SeriesArtwork.vue';
import EmptyState from '@/components/ui/EmptyState.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { formatDuration } from '@/utils/media';
import { episodeLabel, getSeriesNextAction, type SeriesEpisode } from '@/utils/series';

const route = useRoute();
const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const { seriesCatalog, loading, error } = storeToRefs(libraryStore);
const { error: playbackError, transitioning } = storeToRefs(playbackStore);
const { settings } = storeToRefs(settingsStore);

const show = computed(() => seriesCatalog.value.find((item) => item.id === route.params.seriesId));
const primary = computed(() => show.value
  ? getSeriesNextAction(show.value, settings.value.skipFiller) ?? getSeriesNextAction(show.value, false)
  : null);
const selectedSeason = ref<number | 'all' | 'specials'>('all');
const seasons = computed(() => [...new Set(show.value?.episodes
  .filter((item) => !item.special).map((item) => item.season))]);
const hasSpecials = computed(() => show.value?.episodes.some((item) => item.special));
const episodes = computed(() => show.value?.episodes.filter((item) => {
  if (selectedSeason.value === 'all') return true;
  if (selectedSeason.value === 'specials') return item.special;
  return !item.special && item.season === selectedSeason.value;
}) ?? []);
const available = computed(() => show.value?.episodes.map(({video}) => video).filter(video => !video.isMissing) ?? []);

watch(() => route.params.seriesId, () => { selectedSeason.value = 'all'; });

onMounted(() => {
  void settingsStore.loadSettings();
  if (libraryStore.folders.length === 0) void libraryStore.loadLibrary();
});

function openSource() {
  if (!show.value) return;
  if (libraryStore.categoryFilter !== show.value.folder.category) libraryStore.setCategoryFilter(null);
  libraryStore.setSelectedFolder(show.value.folder.id);
}

function actionLabel(episode: SeriesEpisode) {
  if (episode.video.isFinished) return 'Replay';
  return episode.video.lastPosition > 0 ? 'Resume' : 'Play';
}

async function play(episode: SeriesEpisode, resume = episode.video.lastPosition > 0) {
  try {
    await playbackStore.startPlayback(episode.video, settings.value, resume);
  } catch {
    // Playback errors are shown in the page alert.
  }
}
</script>

<template>
  <section class="page-view series-page">
    <RouterLink class="series-back" :to="route.query.from === 'my-list' ? '/my-list' : route.query.from === 'folders' ? '/folders' : '/library'">
      <PhArrowLeft :size="17" aria-hidden="true" />
      {{ route.query.from === 'my-list' ? 'My List' : route.query.from === 'folders' ? 'Folders' : 'Library' }}
    </RouterLink>

    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <p v-if="playbackError" class="alert error" role="alert">{{ playbackError }}</p>

    <div v-if="show" class="series-detail">
      <header class="series-detail-heading">
        <div class="series-detail-cover">
          <SeriesArtwork :series="show" />
        </div>
        <div class="series-detail-content">
          <h1>{{ show.title }}</h1>
          <p class="series-detail-count">
            <template v-if="show.film">Film<template v-if="primary?.video.duration"> · {{ formatDuration(primary.video.duration) }}</template></template>
            <template v-else>{{ seasons.length || 1 }} season{{ seasons.length > 1 ? 's' : '' }} · {{ available.length }} available · {{ show.finishedCount }} watched</template>
          </p>
          <p v-if="!primary" class="series-unavailable">The files for this title are currently unavailable.</p>
          <div class="series-detail-actions">
            <button v-if="primary" class="button cinema-action" type="button" :disabled="transitioning" @click="play(primary)">
              <PhPlay :size="17" weight="fill" aria-hidden="true" />
              {{ actionLabel(primary) + (show.film ? '' : ' ' + episodeLabel(show, primary)) }}
            </button>
            <button
              v-if="primary && primary.video.lastPosition > 0 && !primary.video.isFinished"
              class="button secondary"
              type="button"
              :disabled="transitioning"
              @click="play(primary, false)"
            >
              <PhArrowCounterClockwise :size="17" aria-hidden="true" />
              Start over
            </button>
            <SaveTitle :series="show" />
            <RouterLink v-if="available.length" class="button secondary party-trigger"
              :to="{ name: 'watch-party', query: { series: show.id, video: primary?.video.id ?? available[0].id } }">
              <PhUsersThree :size="19" weight="fill" aria-hidden="true" /> Watch Party
            </RouterLink>
            <RouterLink class="button secondary" to="/folders" @click="openSource">
              <PhFolderOpen :size="17" aria-hidden="true" />
              Source folder
            </RouterLink>
          </div>
        </div>
      </header>

      <section class="series-episodes" aria-labelledby="episode-heading">
        <div class="catalog-toolbar">
          <h2 id="episode-heading">{{ show.film ? 'Local file' : 'Episodes' }}</h2>
          <label v-if="!show.film && (seasons.length > 1 || hasSpecials)" class="season-select">
            <span>Season</span>
            <select v-model="selectedSeason">
              <option value="all">All seasons</option>
              <option v-for="season in seasons" :key="season" :value="season">Season {{ season }}</option>
              <option v-if="hasSpecials" value="specials">Specials</option>
            </select>
          </label>
        </div>

        <ul class="episode-list">
          <li v-for="episode in episodes" :key="episode.video.id" class="episode-list-row">
            <div class="episode-list-number">{{ episodeLabel(show, episode) }}</div>
            <div class="episode-list-title">
              <strong :title="episode.video.fileName">{{ episode.video.title }}</strong>
              <span v-if="episode.video.isFiller" class="episode-filler">Filler</span>
              <span v-else-if="episode.video.fillerType === 'mixed'" class="episode-filler">Mixed canon</span>
            </div>
            <span class="episode-list-status" :class="{ watched: episode.video.isFinished && !episode.video.isMissing }">
              <template v-if="episode.video.isMissing">Missing</template>
              <template v-else-if="episode.video.isFinished"><PhCheck :size="15" weight="bold" aria-hidden="true" /> Watched</template>
              <template v-else-if="episode.video.lastPosition > 0">{{ formatDuration(episode.video.lastPosition) }}<template v-if="episode.video.duration"> / {{ formatDuration(episode.video.duration) }}</template></template>
              <template v-else-if="episode.video.duration">{{ formatDuration(episode.video.duration) }}</template>
            </span>
            <button
              type="button"
              class="icon-button episode-play"
              :aria-label="actionLabel(episode) + ' ' + episode.video.title"
              :title="actionLabel(episode)"
              :disabled="episode.video.isMissing || transitioning"
              @click="play(episode)"
            >
              <PhPlay :size="15" weight="fill" aria-hidden="true" />
            </button>
          </li>
        </ul>
      </section>
    </div>

    <p v-else-if="loading" class="notice" role="status">Loading title…</p>
    <EmptyState
      v-else
      title="Title unavailable"
      description="This title may no longer be part of an imported folder."
    />
  </section>
</template>
