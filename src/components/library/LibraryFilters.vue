<script setup lang="ts">
import { computed } from 'vue';
import { storeToRefs } from 'pinia';
import { PhMagnifyingGlass } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';
import type { WatchStatus } from '@/types/video';

const props = withDefaults(
  defineProps<{
    placeholder?: string;
  }>(),
  {
    placeholder: 'Search title',
  },
);

const libraryStore = useLibraryStore();
const { searchQuery, statusFilter } = storeToRefs(libraryStore);

const filters: Array<{ label: string; value: WatchStatus | 'all' }> = [
  { label: 'All', value: 'all' },
  { label: 'New', value: 'new' },
  { label: 'Watching', value: 'watching' },
  { label: 'Finished', value: 'finished' },
  { label: 'Missing', value: 'missing' },
];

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
  </div>
</template>
