import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router';

import ContinueWatchingPage from '@/pages/ContinueWatchingPage.vue';
import FoldersPage from '@/pages/FoldersPage.vue';
import LibraryPage from '@/pages/LibraryPage.vue';
import SettingsPage from '@/pages/SettingsPage.vue';

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    redirect: '/library',
  },
  {
    path: '/library',
    name: 'library',
    component: LibraryPage,
  },
  {
    path: '/folders',
    name: 'folders',
    component: FoldersPage,
  },
  {
    path: '/continue-watching',
    name: 'continue-watching',
    component: ContinueWatchingPage,
  },
  {
    path: '/settings',
    name: 'settings',
    component: SettingsPage,
  },
];

export const router = createRouter({
  history: createWebHashHistory(),
  routes,
});
