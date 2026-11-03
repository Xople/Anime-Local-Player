<script setup lang="ts">
import AppTopNav from './components/layout/AppTopNav.vue';
import NextEpisodeOverlay from './components/playback/NextEpisodeOverlay.vue';
import NowPlayingBar from './components/playback/NowPlayingBar.vue';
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
