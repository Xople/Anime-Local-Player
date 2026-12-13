<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import { useRouter } from 'vue-router';

import EmptyGuide from '@/components/ui/EmptyGuide.vue';
import VideoList from '@/components/library/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import type { VideoItem } from '@/types/video';

const router = useRouter();
const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const { continueWatching, videos, loading, error, importProgress } = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

const subtitle = computed(() =>
  continueWatching.value.length === 0
    ? 'Saved resume points will appear here.'
    : `${continueWatching.value.length} unfinished titles, newest session first.`,
);

const libraryStarters = computed(() => videos.value.slice(0, 8));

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

function handleEmptyAction() {
  if (videos.value.length > 0) {
    void router.push('/library');
    return;
  }

  void libraryStore.importSelectedFolder();
}
</script>

<template>
  <section class="page-view continue-page">
    <header class="page-header">
      <div>
        <h1>Continue Watching</h1>
        <p class="page-subtitle">{{ subtitle }}</p>
      </div>
    </header>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="playbackError" class="alert error">{{ playbackError }}</p>

    <EmptyGuide
      v-if="!loading && continueWatching.length === 0 && videos.length === 0"
      title="Nothing to continue"
      description="Import a folder, open a title, and Local Watch will keep its playback position."
      :steps="[
        'mpv reports its position every five seconds.',
        'Progress is saved in local app data.',
        'Resume opens the same file from the last position.',
      ]"
      action-label="Import folder"
      :disabled="loading || importProgress.active"
      @action="handleEmptyAction"
    />

    <template v-else>
      <VideoList
        :videos="continueWatching"
        :loading="loading"
        title="Resume queue"
        empty-title="Nothing to continue"
        empty-description="Videos with saved progress appear here after mpv reports a playback position."
        empty-action-label="Browse library"
        @play="playVideo"
        @mark-finished="libraryStore.markVideoFinished($event.id)"
        @reset-progress="libraryStore.resetVideoProgress($event.id)"
        @empty-action="handleEmptyAction"
      />

      <VideoList
        v-if="!loading && continueWatching.length === 0 && libraryStarters.length > 0"
        :videos="libraryStarters"
        title="Start something new"
        empty-title="No videos available"
        empty-description="Import a local folder to populate this view."
        @play="playVideo"
        @mark-finished="libraryStore.markVideoFinished($event.id)"
        @reset-progress="libraryStore.resetVideoProgress($event.id)"
      />
    </template>
  </section>
</template>
