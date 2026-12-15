<script setup lang="ts">
import { computed } from 'vue';
import { PhBookmarkSimple } from '@phosphor-icons/vue';
import { useMyListStore } from '@/stores/myListStore';
import type { LibrarySeries } from '@/utils/series';

const props = defineProps<{ series: LibrarySeries; compact?: boolean }>();
const list = useMyListStore();
const saved = computed(() => list.savedIds.has(props.series.id));
const action = computed(() => saved.value ? 'Remove from My List' : 'Add to My List');
</script>

<template>
  <button type="button" class="button secondary save-title" :class="{ compact }"
    :aria-pressed="saved" :aria-label="action + ' — ' + series.title" :title="action"
    @click="list.toggle(series.id)">
    <PhBookmarkSimple :size="18" :weight="saved ? 'fill' : 'bold'" aria-hidden="true" />
    <template v-if="!compact">{{ saved ? 'In My List' : 'My List' }}</template>
  </button>
</template>

<style scoped>
.save-title.compact {
  position: absolute;
  top: 9px;
  right: 9px;
  min-height: 32px;
  width: 32px;
  padding: 0;
  background: rgb(12 12 16 / 76%);
  border-radius: 50%;
}
.save-title.compact:hover, .save-title[aria-pressed="true"] {
  background: var(--primary);
  color: var(--primary-ink);
}
.save-title[aria-pressed="true"]:hover { background: var(--primary-hover); }
</style>
