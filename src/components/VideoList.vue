<script setup lang="ts">
import type { VideoItem } from '@/types/video';
import EmptyState from './EmptyState.vue';
import VideoCard from './VideoCard.vue';

const props = withDefaults(defineProps<{
  videos: VideoItem[];
  loading?: boolean;
  title?: string;
  eyebrow?: string;
  emptyTitle?: string;
  emptyDescription?: string;
}>(), {
  title: 'All videos',
  eyebrow: 'Episodes',
  emptyTitle: 'No videos found',
  emptyDescription: 'Imported episodes and films will appear here.',
});

const emit = defineEmits<{
  play: [video: VideoItem];
  markFinished: [video: VideoItem];
  resetProgress: [video: VideoItem];
}>();
</script>

<template>
  <section class="episode-section" aria-label="Episodes">
    <div class="episode-section-header">
      <div>
        <p class="eyebrow">{{ props.eyebrow }}</p>
        <h2>{{ props.title }}</h2>
      </div>
      <span v-if="!loading" class="episode-count">{{ videos.length }} items</span>
    </div>

    <div class="video-list">
      <div v-if="loading" class="loading-panel">Loading library...</div>

      <EmptyState
        v-else-if="videos.length === 0"
        class="episode-empty-state"
        :title="props.emptyTitle"
        :description="props.emptyDescription"
      />

      <VideoCard
        v-for="(video, index) in videos"
        v-else
        :key="video.id"
        :video="video"
        :index="index + 1"
        @play="emit('play', $event)"
        @mark-finished="emit('markFinished', $event)"
        @reset-progress="emit('resetProgress', $event)"
      />
    </div>
  </section>
</template>
