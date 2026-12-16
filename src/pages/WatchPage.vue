<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { useRoute } from 'vue-router';
import WatchSession from '@/components/playback/WatchSession.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { useSettingsStore } from '@/stores/settingsStore';

defineProps<{ solo: boolean }>();
const route = useRoute();
const library = useLibraryStore();
const settings = useSettingsStore();
const show = computed(() => library.seriesCatalog.find(item => item.id === route.query.series));
const fromFolders = computed(() => route.query.from === 'folders');
const scope = computed(() => fromFolders.value ? library.selectedFolder?.name || 'Folder selection'
  : route.query.series ? show.value?.title || 'Series selection' : '');
const videos = computed(() => {
  const items = fromFolders.value ? library.selectedFolderVideos
    : route.query.series ? show.value?.episodes.map(ep => ep.video) ?? []
    : library.seriesCatalog.flatMap(series => series.episodes.map(ep => ep.video));
  return items.filter(item => !item.isMissing);
});

onMounted(() => {
  if (!library.loading && !library.hasFolders) void library.loadLibrary();
  void settings.loadSettings();
});
</script>

<template>
  <WatchSession :key="route.fullPath" :solo="solo" :videos="videos"
    :initial="Number(route.query.video) || undefined" :scope="scope" />
</template>
