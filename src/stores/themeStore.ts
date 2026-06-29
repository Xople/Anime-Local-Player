import { defineStore } from 'pinia';

export type ThemeMode = 'light' | 'dark';

const STORAGE_KEY = 'local-watch-library-theme';

function readStoredTheme(): ThemeMode | null {
  const value = window.localStorage.getItem(STORAGE_KEY);

  return value === 'light' || value === 'dark' ? value : null;
}

function getPreferredTheme(): ThemeMode {
  return 'dark';
}

function applyTheme(theme: ThemeMode): void {
  document.documentElement.dataset.theme = theme;
}

export const useThemeStore = defineStore('theme', {
  state: () => ({
    mode: 'light' as ThemeMode,
  }),
  getters: {
    isDark: (state) => state.mode === 'dark',
    label: (state) => (state.mode === 'dark' ? 'Light mode' : 'Dark mode'),
  },
  actions: {
    initializeTheme() {
      this.mode = readStoredTheme() ?? getPreferredTheme();
      applyTheme(this.mode);
    },
    setMode(mode: ThemeMode) {
      this.mode = mode;
      window.localStorage.setItem(STORAGE_KEY, mode);
      applyTheme(mode);
    },
    toggleMode() {
      this.setMode(this.mode === 'dark' ? 'light' : 'dark');
    },
  },
});
