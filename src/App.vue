<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue';

import ScanDialog from './components/library/ScanDialog.vue';
import AppTopNav from './components/layout/AppTopNav.vue';
import NextEpisodeOverlay from './components/playback/NextEpisodeOverlay.vue';
import NowPlayingBar from './components/playback/NowPlayingBar.vue';
import { useLibraryStore } from './stores/libraryStore';

import type { ImportProgressPayload } from './types/library';
import type { SavedProgress } from './types/playback';

const libraryStore = useLibraryStore();
let stopListening: (() => void) | undefined;

onMounted(async () => {
  if (!('__TAURI_INTERNALS__' in window)) {
    return;
  }

  try {
    const { listen } = await import('@tauri-apps/api/event');

    stopListening = await listen('library-import-progress', ({ payload }) => {
      libraryStore.setImportProgress(payload as ImportProgressPayload);
    });

    const refresh = () => {
      void libraryStore.refreshLibrary();
    };
    const stopThumbnailListening = await listen('library-thumbnails-updated', refresh);
    const stopFillerListening = await listen('library-filler-updated', refresh);
    const stopPhoneListening = await listen<{ videoId: number; progress: SavedProgress }>(
      'phone-progress', ({ payload }) => libraryStore.applySavedProgress(payload.videoId, payload.progress),
    );

    const previousStop = stopListening;
    stopListening = () => {
      previousStop();
      stopThumbnailListening();
      stopFillerListening();
      stopPhoneListening();
    };
  } catch {
    // Thumbnail events are only available inside the Tauri desktop runtime.
  }
});

onBeforeUnmount(() => {
  stopListening?.();
});
</script>

<template>
  <div class="app-shell">
    <AppTopNav />

    <main class="app-main" aria-label="Application content">
      <RouterView />
    </main>

    <ScanDialog v-if="libraryStore.scanDraft" :sources="libraryStore.scanDraft" />
    <NowPlayingBar />
    <NextEpisodeOverlay />
  </div>
</template>
