<script setup lang="ts">
const props = withDefaults(
  defineProps<{
    title: string;
    description?: string;
    actionLabel?: string;
    disabled?: boolean;
  }>(),
  {
    description: '',
    actionLabel: '',
    disabled: false,
  },
);

const emit = defineEmits<{
  action: [];
}>();
</script>

<template>
  <section class="empty-state" aria-live="polite">
    <h2>{{ props.title }}</h2>
    <p v-if="props.description">{{ props.description }}</p>
    <button
      v-if="props.actionLabel"
      class="button primary"
      type="button"
      :disabled="props.disabled"
      @click="emit('action')"
    >
      {{ props.actionLabel }}
    </button>
  </section>
</template>
