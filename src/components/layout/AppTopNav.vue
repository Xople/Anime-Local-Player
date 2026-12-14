<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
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
  PhX,
} from '@phosphor-icons/vue';

import appIconUrl from '@/assets/images/app-icon.png';
import PhoneSharing from './PhoneSharing.vue';
import { useLibraryStore } from '@/stores/libraryStore';
import { useThemeStore } from '@/stores/themeStore';

interface NavItem {
  label: string;
  shortLabel: string;
  to: string;
  icon: Component;
}

const route = useRoute();
const themeStore = useThemeStore();
const libraryStore = useLibraryStore();
const { isDark, label } = storeToRefs(themeStore);
const { importProgress, notification } = storeToRefs(libraryStore);
const notificationTimer = ref<number>();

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

const importPercent = computed(() =>
  importProgress.value.percent === null ? null : Math.round(importProgress.value.percent),
);
const importStyle = computed(() =>
  importPercent.value === null ? undefined : { width: `${importPercent.value}%` },
);

function isActive(path: string): boolean {
  return route.path === path || (path === '/library' && route.name === 'series');
}

watch(notification, (message) => {
  if (notificationTimer.value !== undefined) {
    window.clearTimeout(notificationTimer.value);
  }

  if (message) {
    notificationTimer.value = window.setTimeout(() => {
      libraryStore.dismissNotification();
    }, 7000);
  }
});

onBeforeUnmount(() => {
  if (notificationTimer.value !== undefined) {
    window.clearTimeout(notificationTimer.value);
  }
});
</script>

<template>
  <header class="app-top-nav" aria-label="Primary navigation">
    <div class="top-nav-inner">
      <RouterLink class="top-brand" to="/library" aria-label="Xish Play">
        <img class="brand-mark" :src="appIconUrl" alt="" aria-hidden="true" />
        <span class="brand-wordmark">Xish<span>Play</span></span>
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

      <div v-if="importProgress.active" class="import-indicator" role="status" aria-live="polite">
        <span>{{ importProgress.message }}</span>
        <div class="import-progress-track">
          <div
            class="import-progress-fill"
            :class="{ indeterminate: importPercent === null }"
            :style="importStyle"
          ></div>
        </div>
        <strong v-if="importPercent !== null">{{ importPercent }}%</strong>
      </div>

      <PhoneSharing />
      <button class="theme-toggle" type="button" :aria-label="label" @click="themeStore.toggleMode()">
        <component :is="isDark ? PhSun : PhMoon" :size="17" weight="light" aria-hidden="true" />
        <span>{{ label }}</span>
      </button>
    </div>
  </header>

  <Transition name="notification">
    <div v-if="notification" class="app-notification" role="status" aria-live="polite">
      <span>{{ notification }}</span>
      <button class="notification-close" type="button" aria-label="Dismiss notification" @click="libraryStore.dismissNotification()">
        <PhX :size="15" weight="light" aria-hidden="true" />
      </button>
    </div>
  </Transition>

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
