<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { PhCaretLeft, PhCaretRight, PhSquaresFour } from '@phosphor-icons/vue';
import { useLibraryStore } from '@/stores/libraryStore';

const library = useLibraryStore();
const rail = ref<HTMLDivElement>();
const viewport = ref<HTMLDivElement>();
const list = ref<HTMLDivElement>();
const overflowing = ref(false);
const canGoBack = ref(false);
const canGoForward = ref(false);
let observer: ResizeObserver | undefined;

function measure() {
  const el = viewport.value;
  if (!el) return;
  canGoBack.value = el.scrollLeft > 1;
  canGoForward.value = el.scrollLeft + el.clientWidth < el.scrollWidth - 1;
}

function showAll() {
  library.setCategoryFilter(null);
  viewport.value?.scrollTo({ left: 0 });
}

function scrollPage(direction: number) {
  const el = viewport.value;
  if (!el) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  el.scrollBy({ left: direction * el.clientWidth * 0.85, behavior: reduced ? 'instant' : 'smooth' });
}

function revealSelection() {
  const el = viewport.value;
  if (!el) return;
  const active = el.querySelector<HTMLElement>('[aria-pressed="true"]');
  if (!active) {
    el.scrollTo({ left: 0 });
    return;
  }
  const bounds = el.getBoundingClientRect();
  const item = active.getBoundingClientRect();
  if (item.left < bounds.left) el.scrollBy({ left: item.left - bounds.left });
  else if (item.right > bounds.right) el.scrollBy({ left: item.right - bounds.right });
}

function moveFocus(event: KeyboardEvent) {
  if (!(event.target instanceof HTMLButtonElement)) return;
  const buttons = Array.from((event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>('.choice'));
  const index = buttons.indexOf(event.target);
  if (index === -1) return;
  const target = event.key === 'ArrowLeft' ? index - 1 : index + 1;
  buttons[target]?.focus();
}

onMounted(() => {
  observer = new ResizeObserver(async () => {
    if (!rail.value || !viewport.value || !list.value) return;
    // Measure the space after All categories, independent of the arrow buttons.
    const remaining = rail.value.getBoundingClientRect().right - viewport.value.getBoundingClientRect().left;
    overflowing.value = list.value.scrollWidth > remaining + 1;
    await nextTick();
    revealSelection();
    measure();
  });
  observer.observe(rail.value!);
  observer.observe(viewport.value!);
  observer.observe(list.value!);
});
onBeforeUnmount(() => observer?.disconnect());
watch(() => library.categoryFilter, revealSelection, { flush: 'post' });
</script>

<template>
  <div ref="rail" class="category-rail" role="group" aria-label="Filter by category"
    @keydown.left.prevent="moveFocus" @keydown.right.prevent="moveFocus">
    <button type="button" class="choice all" :aria-pressed="library.categoryFilter === null"
      @click="showAll">
      <PhSquaresFour :size="16" weight="fill" aria-hidden="true" />
      All categories
    </button>
    <div class="viewport" ref="viewport" @scroll.passive="measure">
      <div class="choices" ref="list">
        <button v-for="name in library.categoryNames" :key="name" type="button"
          class="choice" :aria-pressed="library.categoryFilter === name" :title="name || 'Uncategorized'"
          @click="library.setCategoryFilter(name)">
          <span>{{ name || 'Uncategorized' }}</span>
        </button>
      </div>
    </div>
    <div class="arrows" v-if="overflowing">
      <button type="button" aria-label="Previous categories" :disabled="!canGoBack" @click="scrollPage(-1)">
        <PhCaretLeft weight="bold" :size="16" aria-hidden="true" />
      </button>
      <button type="button" aria-label="More categories" :disabled="!canGoForward" @click="scrollPage(1)">
        <PhCaretRight weight="bold" :size="16" aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.category-rail, .choices, .arrows, button {
  display: flex;
  align-items: center;
  gap: 8px;
}
.category-rail { min-width: 0; font: 600 14px/1.2 "Segoe UI Variable Text", system-ui, sans-serif; }
.viewport { flex: 1; min-width: 0; overflow-x: auto; scrollbar-width: none; overscroll-behavior-x: contain; }
.choices { width: max-content; }
button {
  justify-content: center;
  flex: none;
  height: 36px;
  padding: 0 17px;
  background: transparent;
  color: var(--text);
  border: 1px solid var(--control-hover);
  border-radius: 999px;
  white-space: nowrap;
  transition: background-color var(--motion-fast), border-color var(--motion-fast);
}
.choice span { max-width: min(32vw, 300px); overflow: hidden; text-overflow: ellipsis; }
button:focus-visible { outline-offset: -4px; }
button:not([aria-pressed="true"]):hover:enabled { background: var(--surface-hover); border-color: var(--muted); }
.choice[aria-pressed="true"] {
  color: var(--primary-ink);
  background: var(--primary);
  border-color: var(--primary);
  outline-color: var(--primary-ink);
}
.arrows { gap: 4px; }
.arrows button { width: 36px; padding: 0; }
.arrows button:disabled { opacity: .35; }
@media (max-width: 560px) {
  .category-rail, .choices { gap: 6px; font-size: 13px; }
  button { padding: 0 11px; }
  .all svg { display: none; }
  .arrows button { width: 30px; height: 30px; }
}
</style>
