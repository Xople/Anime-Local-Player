<script setup lang="ts">
import { computed } from 'vue';
import { PhCaretDown, PhTag } from '@phosphor-icons/vue';
import { useLibraryStore } from '@/stores/libraryStore';

const library = useLibraryStore();
const category = computed({
  get: () => library.categoryFilter,
  set: (name: string | null) => library.setCategoryFilter(name),
});
</script>

<template>
  <label class="folder-select category-filter" :class="{ filtered: category !== null }">
    <PhTag class="tag" :size="16" aria-hidden="true" />
    <select v-model="category" aria-label="Filter by category" :title="category === null ? 'All categories' : category || 'Uncategorized'">
      <option :value="null">All categories</option>
      <option v-for="name in library.categoryNames" :key="name" :value="name">{{ name || 'Uncategorized' }}</option>
    </select>
    <PhCaretDown :size="12" weight="bold" aria-hidden="true" />
  </label>
</template>

<style scoped>
.category-filter { min-width: 0; }
.category-filter .tag { left: 12px; right: auto; }
.category-filter select { padding-left: 36px; min-width: 0; text-overflow: ellipsis; }
.category-filter.filtered .tag { color: var(--brand-hover); }
</style>
