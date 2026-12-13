<script setup lang="ts">
import type { VideoItem } from '@/types/video';
import EmptyState from '../ui/EmptyState.vue';
import VideoCard from './VideoCard.vue';

withDefaults(
  defineProps<{
    videos: VideoItem[];
    rows?: boolean;
    loading?: boolean;
    title?: string;
    emptyTitle?: string;
    emptyDescription?: string;
    emptyActionLabel?: string;
  }>(),
  {
    loading: false,
    title: 'All videos',
    emptyTitle: 'No videos found',
    emptyDescription: 'Imported episodes and films will appear here.',
    emptyActionLabel: '',
  },
);

const emit = defineEmits<{
  play: [video: VideoItem];
  markFinished: [video: VideoItem];
  resetProgress: [video: VideoItem];
  emptyAction: [];
}>();
</script>

<template>
  <section class="video-section" :class="{ 'video-rows': rows }" :aria-label="title">
    <div class="video-section-header">
      <div class="video-heading">
        <h2 :title="title">{{ title }}</h2>
        <span v-if="!loading" class="video-count" aria-live="polite">
          {{ videos.length.toLocaleString() }} {{ videos.length === 1 ? 'title' : 'titles' }}
        </span>
      </div>
      <template v-if="rows && videos.length">
        <span aria-hidden="true">Size</span>
        <span aria-hidden="true">Status</span>
      </template>
    </div>

    <div v-if="loading" class="loading-grid" aria-live="polite">
      <div v-for="index in 8" :key="index" class="skeleton-card" aria-hidden="true">
        <div class="skeleton-thumb"></div>
        <div class="skeleton-line"></div>
        <div class="skeleton-line"></div>
      </div>
    </div>

    <EmptyState
      v-else-if="videos.length === 0"
      :title="emptyTitle"
      :description="emptyDescription"
      :action-label="emptyActionLabel"
      @action="emit('emptyAction')"
    />

    <div v-else class="video-grid">
      <VideoCard
        v-for="video in videos"
        :key="video.id"
        :video="video"
        :row="rows"
        @play="emit('play', $event)"
        @mark-finished="emit('markFinished', $event)"
        @reset-progress="emit('resetProgress', $event)"
      />
    </div>
  </section>
</template>
