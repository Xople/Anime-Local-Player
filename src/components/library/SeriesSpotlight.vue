<script setup lang="ts">
import { PhArrowRight, PhFolderPlus, PhPlay } from '@phosphor-icons/vue';

import brandArt from '@/assets/images/empty-cinema.jpg';
import SeriesArtwork from './SeriesArtwork.vue';
import { episodeLabel, type LibrarySeries, type SeriesEpisode } from '@/utils/series';

defineProps<{
  series: LibrarySeries | null;
  episode: SeriesEpisode | null;
  loading: boolean;
  busy: boolean;
}>();

const emit = defineEmits<{
  play: [episode: SeriesEpisode];
  importFolder: [];
}>();
</script>

<template>
  <section class="library-hero catalog-spotlight" :aria-label="series ? 'Featured title' : 'Get started'">
    <SeriesArtwork :series="series" :fallback="brandArt" prefer-frame />
    <div class="library-hero-scrim" aria-hidden="true"></div>
    <div class="library-hero-content" v-if="series">
      <p class="spotlight-label">{{ series.lastWatched ? 'Recently watched' : 'From your library' }}</p>
      <h2>{{ series.title }}</h2>
      <p v-if="episode && !series.film" class="library-hero-summary">
        {{ episodeLabel(series, episode) }} · {{ episode.video.title }}
      </p>
      <div class="library-hero-actions">
        <button v-if="episode" class="button cinema-action" type="button" :disabled="busy" @click="emit('play', episode)">
          <PhPlay :size="17" weight="fill" aria-hidden="true" />
          {{ episode.video.isFinished ? 'Replay' : episode.video.lastPosition > 0 ? 'Resume' : 'Play' }}
        </button>
        <RouterLink class="button spotlight-link" :to="{ name: 'series', params: { seriesId: series.id } }">
          {{ series.film ? 'Film details' : 'View episodes' }}
          <PhArrowRight :size="17" aria-hidden="true" />
        </RouterLink>
      </div>
    </div>
    <div class="library-hero-content" v-else>
      <h2>{{ loading ? 'Loading your library' : 'Your local cinema' }}</h2>
      <p v-if="!loading" class="library-hero-summary">Import a folder to browse movies, TV shows, and personal videos and pick up where you paused.</p>
      <div v-if="!loading" class="library-hero-actions">
        <button class="button cinema-action" type="button" :disabled="busy" @click="emit('importFolder')">
          <PhFolderPlus :size="18" aria-hidden="true" />
          Import Folder
        </button>
      </div>
    </div>
  </section>
</template>
