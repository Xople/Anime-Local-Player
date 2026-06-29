<script setup lang="ts">
import { onMounted } from 'vue';
import { storeToRefs } from 'pinia';

import VideoList from '@/components/VideoList.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { usePlaybackStore } from '@/stores/playbackStore';
import { useSettingsStore } from '@/stores/settingsStore';
import type { VideoItem } from '@/types/video';

const libraryStore = useLibraryStore();
const playbackStore = usePlaybackStore();
const settingsStore = useSettingsStore();
const { continueWatching, loading, error } = storeToRefs(libraryStore);
const { settings } = storeToRefs(settingsStore);
const { error: playbackError } = storeToRefs(playbackStore);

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
</script>

<template>
  <section class="page-view">
    <header class="page-header">
      <div>
        <p class="eyebrow">Resume</p>
        <h1>Continue Watching</h1>
      </div>
    </header>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="playbackError" class="alert error">{{ playbackError }}</p>

    <VideoList
      :videos="continueWatching"
      :loading="loading"
      title="Resume queue"
      eyebrow="Continue"
      empty-title="Nothing to continue"
      empty-description="Videos with saved progress will appear here after playback tracking is added."
      @play="playVideo"
      @mark-finished="libraryStore.markVideoFinished($event.id)"
      @reset-progress="libraryStore.resetVideoProgress($event.id)"
    />
  </section>
</template>
