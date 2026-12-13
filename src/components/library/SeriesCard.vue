<script setup lang="ts">
import { PhArrowUpRight } from '@phosphor-icons/vue';
import SeriesArtwork from './SeriesArtwork.vue';
import type { LibrarySeries } from '@/utils/series';

defineProps<{ series: LibrarySeries }>();
</script>

<template>
  <RouterLink class="series-card" :to="{ name: 'series', params: { seriesId: series.id } }">
    <div class="series-card-media">
      <SeriesArtwork :series="series" lazy />
    </div>
    <div class="series-card-info">
      <h3>{{ series.title }}</h3>
      <PhArrowUpRight :size="15" weight="bold" aria-hidden="true" />
      <p>
        {{ series.film ? 'Film' : series.episodes.length + (series.episodes.length === 1 ? ' episode' : ' episodes') }}
        <template v-if="series.finishedCount > 0"> · {{ series.finishedCount }} watched</template>
      </p>
    </div>
  </RouterLink>
</template>
