<script setup lang="ts">
import { onMounted } from 'vue';
import { useRouter } from 'vue-router';
import SeriesCard from '@/components/library/SeriesCard.vue';
import EmptyState from '@/components/ui/EmptyState.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { useMyListStore } from '@/stores/myListStore';

const library = useLibraryStore();
const list = useMyListStore();
const router = useRouter();
onMounted(() => { void library.loadLibrary(); });
</script>

<template>
  <section class="page-view my-list-page catalog-page">
    <header class="page-header">
      <h1>My List</h1>
      <p v-if="list.titles.length" class="page-subtitle" aria-live="polite">
        {{ list.titles.length }} {{ list.titles.length === 1 ? 'title' : 'titles' }}
      </p>
    </header>
    <p v-if="library.error" class="alert error" role="alert">{{ library.error }}</p>
    <div v-if="list.titles.length" class="series-grid">
      <SeriesCard v-for="show in list.titles" :key="show.id" :series="show" from-list />
    </div>
    <div v-else-if="library.loading" class="loading-grid" role="status" aria-label="Loading My List">
      <div v-for="i in 4" :key="i" class="skeleton-thumb"></div>
    </div>
    <EmptyState v-else-if="!library.error" title="Save titles for later"
      description="Select the bookmark on a film or series in your library to add it here."
      action-label="Browse library" @action="router.push('/library')" />
  </section>
</template>

<style scoped>
.my-list-page { grid-template-columns: minmax(0, 1fr); }
.page-header { align-items: baseline; justify-content: start; gap: 14px; }
</style>
