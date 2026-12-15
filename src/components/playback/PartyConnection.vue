<script setup lang="ts">
defineProps<{ networks: Array<{ ip: string; name: string }> }>();
const network = defineModel<string>({ required: true });
</script>

<template>
  <label>Connection
    <select v-model="network" aria-label="Connection">
      <option value="">Internet · Railway</option>
      <option v-for="net in networks" :key="net.ip" :value="net.ip">Local · {{ net.name }} ({{ net.ip }})</option>
    </select>
  </label>
  <p>You control playback for up to four guests. Anyone with the link can join.
    {{ network ? 'Share only on a trusted local network over HTTP.' : 'Direct streaming can reveal your IP. Share only with people you trust.' }}
  </p>
</template>

<style scoped>
label { display: grid; gap: 8px; min-width: 0; font-size: 14px; }
select {
  width: 100%; min-width: 0; overflow: hidden; text-overflow: ellipsis;
  background: var(--surface-raised); color: var(--text); border: 1px solid var(--control);
  border-radius: 8px; padding: 10px;
}
p { margin: 0; color: var(--muted); font-size: 13px; line-height: 1.45; }
</style>
