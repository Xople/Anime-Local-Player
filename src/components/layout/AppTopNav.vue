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

import appIconUrl from '@/assets/images/app-icon.png';
import { useThemeStore } from '@/stores/themeStore';

interface NavItem {
  label: string;
  shortLabel: string;
  to: string;
  icon: Component;
}

const route = useRoute();
const themeStore = useThemeStore();
const { isDark, label } = storeToRefs(themeStore);

const navItems: NavItem[] = [
  {
    label: 'Library',
    shortLabel: 'Library',
    to: '/library',
    icon: PhListBullets,
  },
  {
    label: 'Folders',
    shortLabel: 'Folders',
    to: '/folders',
    icon: PhFolder,
  },
  {
    label: 'Continue Watching',
    shortLabel: 'Continue',
    to: '/continue-watching',
    icon: PhPlayCircle,
  },
  {
    label: 'Settings',
    shortLabel: 'Settings',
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
    <div class="top-nav-inner">
      <RouterLink class="top-brand" to="/library" aria-label="Local Watch Library">
        <img class="brand-mark" :src="appIconUrl" alt="" aria-hidden="true" />
        <span class="brand-wordmark">LocalWatch</span>
      </RouterLink>

      <nav class="top-nav-links" aria-label="Main sections">
        <RouterLink
          v-for="item in navItems"
          :key="item.to"
          class="top-nav-link"
          :class="{ active: isActive(item.to) }"
          :to="item.to"
          :aria-current="isActive(item.to) ? 'page' : undefined"
        >
          {{ item.label }}
        </RouterLink>
      </nav>

      <button class="theme-toggle" type="button" :aria-label="label" @click="themeStore.toggleMode()">
        <component :is="isDark ? PhSun : PhMoon" :size="17" weight="light" aria-hidden="true" />
        <span>{{ label }}</span>
      </button>
    </div>
  </header>

  <nav class="app-bottom-nav" aria-label="Mobile navigation">
    <RouterLink
      v-for="item in navItems"
      :key="item.to"
      class="bottom-nav-link"
      :class="{ active: isActive(item.to) }"
      :to="item.to"
      :aria-current="isActive(item.to) ? 'page' : undefined"
    >
      <component :is="item.icon" :size="20" weight="light" aria-hidden="true" />
      <span>{{ item.shortLabel }}</span>
    </RouterLink>
  </nav>
</template>
