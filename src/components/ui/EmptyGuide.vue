<script setup lang="ts">
import { PhFolderOpen } from '@phosphor-icons/vue';

const props = withDefaults(
  defineProps<{
    title: string;
    description: string;
    steps: string[];
    actionLabel: string;
    disabled?: boolean;
  }>(),
  {
    disabled: false,
  },
);

const emit = defineEmits<{
  action: [];
}>();
</script>

<template>
  <section class="empty-guide" aria-live="polite">
    <div class="empty-guide-copy">
      <PhFolderOpen :size="34" weight="light" aria-hidden="true" />
      <h2>{{ props.title }}</h2>
      <p>{{ props.description }}</p>
      <button class="button primary" type="button" :disabled="props.disabled" @click="emit('action')">
        {{ props.actionLabel }}
      </button>
    </div>

    <ol class="empty-guide-steps">
      <li v-for="step in props.steps" :key="step">{{ step }}</li>
    </ol>
  </section>
</template>
