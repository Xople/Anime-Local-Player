<script setup lang="ts">
import { PhArrowUpRight } from '@phosphor-icons/vue';
import SaveTitle from './SaveTitle.vue';
import SeriesArtwork from './SeriesArtwork.vue';
import type { LibrarySeries } from '@/utils/series';

defineProps<{ series: LibrarySeries; fromList?: boolean }>();
</script>

<template>
  <article class="series-card">
    <RouterLink :to="{ name: 'series', params: { seriesId: series.id }, query: fromList ? { from: 'my-list' } : {} }">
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
    <SaveTitle :series="series" compact />
  </article>
</template>
