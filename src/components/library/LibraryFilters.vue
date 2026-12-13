<script setup lang="ts">
import { computed } from 'vue';
import { storeToRefs } from 'pinia';
import { PhMagnifyingGlass } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';
import type { FillerFilter, WatchStatus } from '@/types/video';

const props = withDefaults(
  defineProps<{
    placeholder?: string;
  }>(),
  {
    placeholder: 'Search title',
  },
);

const libraryStore = useLibraryStore();
const { searchQuery, statusFilter, fillerFilter, selectedFolderFillerCount } =
  storeToRefs(libraryStore);

const filters: Array<{ label: string; value: WatchStatus | 'all' }> = [
  { label: 'All', value: 'all' },
  { label: 'New', value: 'new' },
  { label: 'Watching', value: 'watching' },
  { label: 'Finished', value: 'finished' },
  { label: 'Missing', value: 'missing' },
];

const fillerFilters = computed<Array<{ label: string; value: FillerFilter }>>(() => [
  { label: 'All episodes', value: 'all' },
  { label: 'Hide filler', value: 'hide-filler' },
  { label: `Filler (${selectedFolderFillerCount.value})`, value: 'filler-only' },
]);

const query = computed({
  get: () => searchQuery.value,
  set: (value: string) => libraryStore.setSearchQuery(value),
});
</script>

<template>
  <div class="library-toolbar">
    <label class="search-box">
      <PhMagnifyingGlass :size="17" weight="light" aria-hidden="true" />
      <input v-model="query" type="search" :placeholder="props.placeholder" />
    </label>

    <div class="toolbar-filters">
      <div class="status-filters" role="group" aria-label="Status filter">
        <button
          v-for="filter in filters"
          :key="filter.value"
          class="status-filter"
          :class="{ active: statusFilter === filter.value }"
          type="button"
          :aria-pressed="statusFilter === filter.value"
          @click="libraryStore.setStatusFilter(filter.value)"
        >
          {{ filter.label }}
        </button>
      </div>

      <div
        v-if="selectedFolderFillerCount > 0"
        class="filler-filters"
        role="group"
        aria-label="Filler filter"
      >
        <button
          v-for="filter in fillerFilters"
          :key="filter.value"
          class="filler-filter-chip"
          :class="{ active: fillerFilter === filter.value }"
          type="button"
          :aria-pressed="fillerFilter === filter.value"
          @click="libraryStore.setFillerFilter(filter.value)"
        >
          {{ filter.label }}
        </button>
      </div>
    </div>
  </div>
</template>
