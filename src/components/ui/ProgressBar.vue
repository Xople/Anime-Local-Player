<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    value: number;
    label?: string;
  }>(),
  {
    label: 'Watch progress',
  },
);

const normalizedValue = computed(() => Math.min(100, Math.max(0, Math.round(props.value))));
const progressStyle = computed(() => ({
  width: `${normalizedValue.value}%`,
}));
</script>

<template>
  <div class="progress-wrap">
    <div
      class="progress-track"
      role="progressbar"
      :aria-label="label"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="normalizedValue"
    >
      <div class="progress-fill" :style="progressStyle"></div>
    </div>
    <span class="progress-value">{{ normalizedValue }}%</span>
  </div>
</template>
