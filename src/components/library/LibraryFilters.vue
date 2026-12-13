<script setup lang="ts">
import { storeToRefs } from 'pinia';
import { PhCaretDown, PhMagnifyingGlass } from '@phosphor-icons/vue';

import { useLibraryStore } from '@/stores/libraryStore';

const { searchQuery, statusFilter, fillerFilter, selectedFolderFillerCount, selectedFolder } =
  storeToRefs(useLibraryStore());
</script>

<template>
  <div class="library-toolbar">
    <label class="search-box">
      <PhMagnifyingGlass :size="17" weight="bold" aria-hidden="true" />
      <input v-model="searchQuery" type="search" aria-label="Search videos"
        :placeholder="selectedFolder ? 'Search in folder' : 'Search all videos'" />
    </label>
    <label class="folder-select" :class="{ filtered: statusFilter !== 'all' }">
      <select v-model="statusFilter" aria-label="Watch status">
        <option value="all">All statuses</option>
        <option value="new">New</option>
        <option value="watching">Watching</option>
        <option value="finished">Finished</option>
        <option value="missing">Missing</option>
      </select>
      <PhCaretDown :size="12" weight="bold" aria-hidden="true" />
    </label>
    <label v-if="selectedFolderFillerCount || fillerFilter !== 'all'" class="folder-select"
      :class="{ filtered: fillerFilter !== 'all' }">
      <select v-model="fillerFilter" aria-label="Episode type">
        <option value="all">All episodes</option>
        <option value="hide-filler">Hide filler</option>
        <option value="filler-only">Filler ({{ selectedFolderFillerCount }})</option>
      </select>
      <PhCaretDown :size="12" weight="bold" aria-hidden="true" />
    </label>
    <slot />
  </div>
</template>
