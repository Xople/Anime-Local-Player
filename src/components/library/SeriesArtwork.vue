<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { PhFilmStrip } from '@phosphor-icons/vue';
import { convertFileSrc, invoke } from '@tauri-apps/api/core';

import { getVideoThumbnail } from '@/utils/media';
import type { LibrarySeries } from '@/utils/series';

const props = defineProps<{
  series: LibrarySeries | null;
  fallback?: string;
  preferFrame?: boolean;
  lazy?: boolean;
}>();

const element = ref<HTMLElement>();
const ready = ref(!props.lazy);
const poster = ref<string | null>(null);
const failed = ref(new Set<string>());
let observer: IntersectionObserver | undefined;

const frame = computed(() => props.series?.artworkVideo ? getVideoThumbnail(props.series.artworkVideo) : null);
const source = computed(() => {
  const artwork = props.preferFrame ? [frame.value, poster.value] : [poster.value, frame.value];
  return [...artwork, props.fallback].find((image) => !!image && !failed.value.has(image));
});

onMounted(() => {
  if (!props.lazy || !element.value || typeof IntersectionObserver === 'undefined') {
    ready.value = true;
    return;
  }
  observer = new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) return;
    ready.value = true;
    observer?.disconnect();
  }, { rootMargin: '200px' });
  observer.observe(element.value);
});

onBeforeUnmount(() => observer?.disconnect());

watch(
  [ready, () => props.series?.folder.id, () => props.series?.folder.path,
    () => props.series?.folder.lastScannedAt, () => props.series?.directory],
  async (_, __, onCleanup) => {
    poster.value = null;
    failed.value.clear();
    if (!ready.value || !props.series) return;
    let current = true;
    onCleanup(() => { current = false; });
    try {
      const path = await invoke<string | null>('get_series_poster', {
        folderId: props.series.folder.id,
        directory: props.series.directory,
      });
      if (current && path) poster.value = convertFileSrc(path);
    } catch {
      // The local frame or built-in artwork stays visible if the poster cannot be loaded.
    }
  },
  { immediate: true },
);
</script>

<template>
  <span ref="element" class="series-artwork" aria-hidden="true">
    <img
      v-if="source"
      :src="source"
      alt=""
      :loading="lazy ? 'lazy' : 'eager'"
      decoding="async"
      @error="source && failed.add(source)"
    />
    <span v-else class="series-artwork-placeholder">
      <PhFilmStrip :size="32" weight="light" />
    </span>
  </span>
</template>
