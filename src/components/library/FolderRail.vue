<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { PhCaretLeft, PhCaretRight } from '@phosphor-icons/vue';

defineProps<{ title: string; count: number }>();
const track = ref<HTMLElement>();
const canBack = ref(false);
const canNext = ref(false);
let observer: ResizeObserver | undefined;

function measure() {
  const el = track.value;
  if (!el) return;
  canBack.value = el.scrollLeft > 1;
  canNext.value = el.scrollWidth - el.clientWidth - el.scrollLeft > 1;
}

function move(direction: number) {
  const el = track.value;
  if (!el) return;
  el.scrollBy({ left: direction * el.clientWidth * .9 });
}

onMounted(() => {
  observer = new ResizeObserver(measure);
  observer.observe(track.value!);
  observer.observe(track.value!.firstElementChild!);
});
onBeforeUnmount(() => observer?.disconnect());
</script>

<template>
  <section class="folder-rail" :aria-label="title">
    <header>
      <h2>{{ title }}</h2>
      <span>{{ count }}</span>
      <div v-if="canBack || canNext" class="rail-controls">
        <button type="button" :aria-label="'Previous in ' + title" :disabled="!canBack" @click="move(-1)">
          <PhCaretLeft :size="17" weight="bold" aria-hidden="true" />
        </button>
        <button type="button" :aria-label="'Next in ' + title" :disabled="!canNext" @click="move(1)">
          <PhCaretRight :size="17" weight="bold" aria-hidden="true" />
        </button>
      </div>
    </header>
    <div class="rail-scroll" ref="track" @scroll.passive="measure">
      <div class="rail-track"><slot /></div>
    </div>
  </section>
</template>
