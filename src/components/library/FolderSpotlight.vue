<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { PhCaretLeft, PhCaretRight, PhFolderOpen, PhPlay } from '@phosphor-icons/vue';
import brandArt from '@/assets/images/empty-cinema.jpg';
import type { VideoItem } from '@/types/video';
import { episodeLabel, getSeriesNextAction, type LibrarySeries } from '@/utils/series';
import { formatDuration } from '@/utils/media';
import SaveTitle from './SaveTitle.vue';
import SeriesArtwork from './SeriesArtwork.vue';

const props = defineProps<{ titles: LibrarySeries[]; skipFiller: boolean; busy: boolean; inFolder: boolean }>();
defineEmits<{ play: [video: VideoItem]; open: [folderId: number] }>();
const index = ref(0);
const show = computed(() => props.titles[index.value]);
const heading = computed(() => {
  const item = show.value;
  return !item.film && item.directory && /\d+\s*[-–]\s*\d+$/.test(item.title) ? item.folder.name : item.title;
});
const primary = computed(() => show.value && (getSeriesNextAction(show.value, props.skipFiller) ?? show.value.nextEpisode));
const metadata = computed(() => {
  const item = show.value;
  const episode = primary.value;
  if (!episode) return '';
  return [
    item.folder.category,
    item.title !== heading.value && item.title,
    item.film ? 'Film' : episodeLabel(item, episode),
    !item.film && item.episodes.length + (item.episodes.length === 1 ? ' episode' : ' episodes'),
    episode.video.duration && formatDuration(episode.video.duration),
  ].filter(Boolean).join('  ·  ');
});

watch(() => props.titles[0]?.id, () => { index.value = 0; });
watch(() => props.titles.length, length => { if (index.value >= length) index.value = 0; });

function move(step: number) {
  index.value = (index.value + step + props.titles.length) % props.titles.length;
}
</script>

<template>
  <section v-if="show && primary" class="folder-feature" aria-label="Featured titles">
    <SeriesArtwork :key="show.id" :series="show" :fallback="brandArt" prefer-frame />
    <div class="feature-content" aria-live="polite">
      <p class="feature-kicker">{{ show.folder.name !== heading ? show.folder.name : inFolder ? 'In this folder' : 'Folder spotlight' }}</p>
      <h2 :title="heading">{{ heading }}</h2>
      <p class="feature-meta">{{ metadata }}</p>
      <div class="feature-actions">
        <button class="button primary" type="button" :disabled="busy" @click="$emit('play', primary.video)">
          <PhPlay :size="17" weight="fill" aria-hidden="true" />
          {{ primary.video.isFinished ? 'Replay' : primary.video.lastPosition > 0 ? 'Resume' : 'Play' }}
        </button>
        <RouterLink v-if="inFolder" class="button secondary"
          :to="{ name: 'series', params: { seriesId: show.id }, query: { from: 'folders' } }">
          {{ show.film ? 'Details' : 'Episodes' }}
        </RouterLink>
        <button v-else class="button secondary" type="button" @click="$emit('open', show.folder.id)">
          <PhFolderOpen :size="18" aria-hidden="true" /> Open folder
        </button>
        <SaveTitle :series="show" />
      </div>
    </div>
    <div v-if="titles.length > 1" class="rail-controls feature-controls">
      <span>{{ String(index + 1).padStart(2, '0') }} / {{ String(titles.length).padStart(2, '0') }}</span>
      <button type="button" aria-label="Previous featured title" @click="move(-1)">
        <PhCaretLeft :size="17" weight="bold" aria-hidden="true" />
      </button>
      <button type="button" aria-label="Next featured title" @click="move(1)">
        <PhCaretRight :size="17" weight="bold" aria-hidden="true" />
      </button>
    </div>
  </section>
</template>
