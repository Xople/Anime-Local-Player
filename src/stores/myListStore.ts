import { defineStore } from 'pinia';
import { useLibraryStore } from './libraryStore';

const storageKey = 'xish-my-list';

function loadIds(): string[] {
  try {
    const ids: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]');
    return Array.isArray(ids) ? ids.filter(id => typeof id === 'string') : [];
  } catch {
    return [];
  }
}

export const useMyListStore = defineStore('my-list', {
  state: () => ({ ids: loadIds() }),
  getters: {
    savedIds: state => new Set(state.ids),
    titles(state) {
      const catalog = new Map(useLibraryStore().seriesCatalog.map(show => [show.id, show]));
      return state.ids.flatMap(id => catalog.get(id) ?? []);
    },
  },
  actions: {
    toggle(id: string) {
      const ids = this.savedIds.has(id) ? this.ids.filter(key => key !== id) : [id, ...this.ids];
      try {
        localStorage.setItem(storageKey, JSON.stringify(ids));
        this.ids = ids;
      } catch {
        useLibraryStore().notification = 'Could not save My List on this device.';
      }
    },
  },
});
