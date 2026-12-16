<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { PhCheckCircle, PhFilmStrip, PhMagnifyingGlass, PhPlay, PhX } from '@phosphor-icons/vue';
import type { VideoItem } from '@/types/video';
import { useLibraryStore } from '@/stores/libraryStore';
import { episodeLabel } from '@/utils/series';
import { formatDuration, formatFileSize, getVideoThumbnail } from '@/utils/media';

const props = defineProps<{ videos: VideoItem[] }>();
const selectedId = defineModel<number>();
const library = useLibraryStore();
const query = ref('');
const list = ref<HTMLElement>();
const clip = ref('');
const loading = ref(false);
const failure = ref('');
let request = 0;

const choices = computed(() => {
  const labels = new Map<number, string>();
  for (const show of library.seriesCatalog) {
    for (const episode of show.episodes) {
      labels.set(episode.video.id, show.film ? show.folder.name + ' · Film' :
        show.title + ' · ' + episodeLabel(show, episode));
    }
  }
  return props.videos.map(video => {
    const label = labels.get(video.id) ?? video.fileName;
    return {
      video, label, frame: getVideoThumbnail(video),
      search: [label, video.title, video.fileName].join(' ').toLowerCase(),
    };
  });
});
const results = computed(() => {
  const words = query.value.toLowerCase().trim().split(/\s+/);
  return choices.value.filter(item => words.every(word => item.search.includes(word)));
});
const choice = computed(() => results.value.find(item => item.video.id === selectedId.value));

function clearClip() {
  request++;
  if (clip.value) URL.revokeObjectURL(clip.value);
  clip.value = '';
  loading.value = false;
  failure.value = '';
}

async function preview() {
  if (!choice.value || loading.value) return;
  const ticket = ++request;
  const videoId = choice.value.video.id;
  loading.value = true;
  failure.value = '';
  try {
    const data = await invoke<ArrayBuffer>('preview_episode', { videoId });
    if (ticket === request) clip.value = URL.createObjectURL(new Blob([data], { type: 'video/mp4' }));
  } catch (error) {
    if (ticket === request) failure.value = String(error);
  } finally {
    if (ticket === request) loading.value = false;
  }
}

function hideBrokenImage(event: Event) {
  (event.target as HTMLImageElement).hidden = true;
}

watch(results, items => {
  if (!choice.value) selectedId.value = items[0]?.video.id;
}, { immediate: true });
watch(selectedId, clearClip);
watch(query, () => { if (list.value) list.value.scrollTop = 0; });
onMounted(() => list.value?.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'nearest' }));
onBeforeUnmount(clearClip);
</script>

<template>
  <div class="picker">
    <section class="browser" aria-label="Choose a video">
      <label class="search-box">
        <PhMagnifyingGlass :size="17" weight="bold" aria-hidden="true" />
        <input v-model="query" type="search" placeholder="Search series, titles or episodes" aria-label="Search local videos" />
        <span>{{ results.length }}</span>
      </label>
      <div class="episodes" ref="list">
        <button v-for="{ video, frame, label } in results" :key="video.id" class="episode" type="button"
          :aria-pressed="video.id === selectedId" :title="video.fileName" @click="selectedId = video.id">
          <span class="frame">
            <PhFilmStrip :size="22" aria-hidden="true" />
            <img v-if="frame" :key="frame" :src="frame" alt="" loading="lazy" @error="hideBrokenImage" />
          </span>
          <span class="episode-text">
            <small>{{ label }}</small>
            <strong>{{ video.title }}</strong>
            <small>{{ video.extension.toUpperCase() }} · {{ video.duration ? formatDuration(video.duration) : formatFileSize(video.fileSize) }}</small>
          </span>
          <PhCheckCircle v-if="video.id === selectedId" class="check" :size="20" weight="fill" aria-label="Selected" />
        </button>
        <div v-if="!results.length" class="empty">
          <p>No matching videos</p>
          <button v-if="query" type="button" class="button secondary" @click="query = ''">Clear search</button>
        </div>
      </div>
    </section>
    <section class="setup" aria-label="Selected video">
      <template v-if="choice">
        <div class="preview frame">
          <PhFilmStrip :size="38" aria-hidden="true" />
          <img v-if="choice.frame" :key="choice.video.id + choice.frame" :src="choice.frame" alt="" @error="hideBrokenImage" />
          <template v-if="clip">
            <video :src="clip" muted autoplay playsinline controls @error="clearClip(); failure = 'Cannot play this preview.'" />
            <button type="button" class="stop-clip" aria-label="Close preview" @click="clearClip">
              <PhX :size="15" weight="bold" />
            </button>
          </template>
          <button v-else type="button" class="play-clip" :disabled="loading" @click="preview">
            <PhPlay :size="14" weight="fill" /> {{ loading ? 'Preparing…' : 'Preview · 8s' }}
          </button>
        </div>
        <div class="selection" aria-live="polite">
          <small>{{ choice.label }}</small>
          <strong :title="choice.video.fileName">{{ choice.video.title }}</strong>
          <small>{{ choice.video.extension.toUpperCase() }} · {{ formatFileSize(choice.video.fileSize) }}
            <template v-if="choice.video.lastPosition > 0 && !choice.video.isFinished"> · Resume at {{ formatDuration(choice.video.lastPosition) }}</template>
          </small>
        </div>
        <small v-if="failure" role="alert">{{ failure }}</small>
      </template>
      <slot v-if="choice" />
      <p v-else class="no-selection">Choose a video to see its preview.</p>
    </section>
  </div>
</template>

<style scoped>
.picker {
  display: grid;
  grid-template-columns: minmax(0, 1.12fr) minmax(0, 1fr);
  gap: clamp(24px, 3.4vw, 60px);
  min-height: clamp(420px, 100dvh - 232px, 820px);
  font-size: 14px;
  line-height: 1.4;
  text-align: left;
}
.browser, .setup, .episodes, .selection, .episode-text { display: grid; min-width: 0; }
.browser { grid-column: 2; grid-row: 1; grid-template-rows: auto minmax(0, 1fr); gap: 12px; }
.search-box { min-width: 0; background: var(--surface); border-color: var(--control); }
.search-box span, small { color: var(--muted); font-size: 13px; }
.episodes { overscroll-behavior: contain; grid-template-columns: minmax(0, 1fr); align-content: start; overflow-y: auto; scrollbar-width: thin; gap: 4px; height: 0; min-height: 100%; }
.episode {
  display: grid;
  content-visibility: auto;
  contain-intrinsic-block-size: auto 65px;
  grid-template-columns: clamp(94px, 9vw, 144px) minmax(0, 1fr) 20px;
  align-items: center;
  gap: 12px;
  background: transparent;
  color: inherit;
  text-align: left;
  padding: 10px;
  border: 1px solid transparent;
  border-radius: 10px;
}
.episode:hover { background: var(--surface-raised); }
.episode[aria-pressed=true] { background: var(--surface-raised); border-color: var(--control-hover); }
.episode:focus-visible { outline-offset: -3px; }
.check { color: var(--text); }
.frame {
  display: grid;
  place-items: center;
  position: relative;
  overflow: hidden;
  aspect-ratio: 16/9;
  border-radius: 6px;
  color: var(--faint);
  background: var(--ground);
}
.frame img, .frame video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
.frame video { object-fit: contain; background: #080809; }
.episode-text, .selection { gap: 2px; }
.episode-text > *, .selection > * { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.episode-text strong { font-size: 15px; }
.selection strong { font-size: clamp(19px, 1.6vw, 26px); letter-spacing: -.03em; }
.selection { gap: 4px; }
.no-selection { color: var(--muted); align-self: center; }
.search-box:focus-within { border-color: var(--focus); }
.episode, .preview button { transition: background-color var(--motion-fast); }
.preview button:hover { background: var(--surface-hover); }

.setup { grid-column: 1; grid-row: 1; align-content: start; gap: 12px; }
.preview { width: 100%; max-height: clamp(185px, 100dvh - 488px, 500px); border-radius: 14px; }
.preview button {
  position: absolute;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: white;
  background: #121216e6;
  border: 1px solid #ffffff40;
  border-radius: 6px;
  padding: 7px 10px;
  font-size: 13px;
  font-weight: 600;
}
.play-clip { bottom: 12px; left: 12px; }
.stop-clip { top: 10px; right: 10px; }
.empty { padding: 24px; text-align: center; }
.empty p { margin-bottom: 12px; }
[role=alert] { color: var(--danger); }
@media (max-height: 760px) {
  small, .search-box span { font-size: 12px; }
  .setup { gap: 8px; }
}
@media (max-width: 760px) {
  .picker { grid-template-columns: minmax(0, 1fr); min-height: 0; }
  .browser, .setup { grid-column: auto; grid-row: auto; }
  .episodes { height: 240px; }
  .preview { max-height: none; }
  .episode { gap: 8px; padding: 6px; }
}
</style>
