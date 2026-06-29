<script setup lang="ts">
import AppTopNav from './components/AppTopNav.vue';
</script>

<template>
  <div class="app-shell">
    <AppTopNav />

    <main class="app-main" aria-label="Application content">
      <RouterView />
    </main>
  </div>
</template>
