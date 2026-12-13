<script setup lang="ts">
import { computed } from 'vue';
import { storeToRefs } from 'pinia';
import { PhMagnifyingGlass } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';

defineProps<{ placeholder: string }>();

const libraryStore = useLibraryStore();
const { searchQuery } = storeToRefs(libraryStore);

const query = computed({
  get: () => searchQuery.value,
  set: (value: string) => libraryStore.setSearchQuery(value),
});
</script>

<template>
  <label class="search-box folder-search">
    <PhMagnifyingGlass :size="17" weight="light" aria-hidden="true" />
    <input v-model="query" type="search" :placeholder="placeholder" :aria-label="placeholder" />
  </label>
</template>
