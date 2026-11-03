<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue';

import AppTopNav from './components/layout/AppTopNav.vue';
import NextEpisodeOverlay from './components/playback/NextEpisodeOverlay.vue';
import NowPlayingBar from './components/playback/NowPlayingBar.vue';
import { useLibraryStore } from './stores/libraryStore';

let stopListening: (() => void) | undefined;

onMounted(async () => {
  if (!('__TAURI_INTERNALS__' in window)) {
    return;
  }

  try {
    const { listen } = await import('@tauri-apps/api/event');
    const libraryStore = useLibraryStore();

    stopListening = await listen('library-thumbnails-updated', () => {
      void libraryStore.refreshLibrary();
    });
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

    <NowPlayingBar />
    <NextEpisodeOverlay />
  </div>
</template>
