<script setup lang="ts">
import type { Component } from 'vue';
import { storeToRefs } from 'pinia';
import { useRoute } from 'vue-router';
import {
  PhFolder,
  PhGearSix,
  PhListBullets,
  PhMoon,
  PhPlayCircle,
  PhSun,
} from '@phosphor-icons/vue';

import appIconUrl from '@/assets/app-icon.png';
import { useThemeStore } from '@/stores/themeStore';

interface NavItem {
  label: string;
  to: string;
  icon: Component;
}

const route = useRoute();
const themeStore = useThemeStore();
const { isDark, label } = storeToRefs(themeStore);

const navItems: NavItem[] = [
  {
    label: 'Library',
    to: '/library',
    icon: PhListBullets,
  },
  {
    label: 'Folders',
    to: '/folders',
    icon: PhFolder,
  },
  {
    label: 'Continue Watching',
    to: '/continue-watching',
    icon: PhPlayCircle,
  },
  {
    label: 'Settings',
    to: '/settings',
    icon: PhGearSix,
  },
];

function isActive(path: string): boolean {
  return route.path === path;
}
</script>

<template>
  <header class="app-top-nav" aria-label="Primary navigation">
    <RouterLink class="top-brand" to="/library" aria-label="Local Watch Library">
      <span class="brand-mark">
        <img :src="appIconUrl" alt="" aria-hidden="true" />
      </span>
      <span>
        <strong>Local Watch</strong>
        <small>Library</small>
      </span>
    </RouterLink>

    <nav class="top-nav-links">
      <RouterLink
        v-for="item in navItems"
        :key="item.to"
        class="top-nav-link"
        :class="{ active: isActive(item.to) }"
        :to="item.to"
      >
        <component :is="item.icon" :size="17" weight="light" aria-hidden="true" />
        <span>{{ item.label }}</span>
      </RouterLink>
    </nav>

    <button class="theme-toggle compact" type="button" :title="label" @click="themeStore.toggleMode()">
      <component :is="isDark ? PhSun : PhMoon" :size="18" weight="light" aria-hidden="true" />
      <span>{{ label }}</span>
    </button>
  </header>
</template>
