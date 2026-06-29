<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    value: number;
    label?: string;
  }>(),
  {
    label: '',
  },
);

const normalizedValue = computed(() => Math.min(100, Math.max(0, props.value)));
const progressStyle = computed(() => ({
  width: `${normalizedValue.value}%`,
}));
</script>

<template>
  <div class="progress-wrap" :aria-label="label || 'Watch progress'">
    <div class="progress-track">
      <div class="progress-fill" :style="progressStyle"></div>
    </div>
    <span class="progress-value">{{ normalizedValue }}%</span>
  </div>
</template>
