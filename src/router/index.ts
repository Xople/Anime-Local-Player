import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router';

import MyListPage from '@/pages/MyListPage.vue';
import FoldersPage from '@/pages/FoldersPage.vue';
import LibraryPage from '@/pages/LibraryPage.vue';
import SeriesPage from '@/pages/SeriesPage.vue';
import SettingsPage from '@/pages/SettingsPage.vue';

const watchPage = () => import('@/pages/WatchPage.vue');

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
    path: '/library/:seriesId',
    name: 'series',
    component: SeriesPage,
  },
  {
    path: '/continue-watching',
    redirect: '/my-list',
  },
  {
    path: '/my-list',
    name: 'my-list',
    component: MyListPage,
  },
  {
    path: '/watch-solo',
    name: 'watch-solo',
    component: watchPage,
    props: { solo: true },
  },
  {
    path: '/watch-party',
    name: 'watch-party',
    component: watchPage,
    props: { solo: false },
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
  scrollBehavior: (_, __, saved) => saved ?? { top: 0 },
});
