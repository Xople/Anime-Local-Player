import { defineStore } from 'pinia';

import {
  browseMpvExecutable,
  getSettings,
  testMpvPath,
  updateSettings,
} from '@/services/settingsService';
import { getErrorMessage } from '@/services/errors';
import { DEFAULT_SETTINGS, type AppSettings, type PlayerMode } from '@/types/settings';

const MPV_PLAYER_MODES: PlayerMode[] = ['system', 'custom'];

interface SettingsState {
  settings: AppSettings;
  loading: boolean;
  saving: boolean;
  testing: boolean;
  testResult: string | null;
  savedMessage: string | null;
  error: string | null;
}

export const useSettingsStore = defineStore('settings', {
  state: (): SettingsState => ({
    settings: { ...DEFAULT_SETTINGS },
    loading: false,
    saving: false,
    testing: false,
    testResult: null,
    savedMessage: null,
    error: null,
  }),
  actions: {
    setPlayerMode(mode: PlayerMode) {
      this.settings.playerMode = mode;
    },
    setCustomMpvPath(path: string) {
      this.settings.customMpvPath = path;
    },
    setAutoResume(enabled: boolean) {
      this.settings.autoResume = enabled;
    },
    setFinishThresholdPercent(value: number) {
      this.settings.finishThresholdPercent = value;
    },
    setFinishRemainingSeconds(value: number) {
      this.settings.finishRemainingSeconds = value;
    },
    setProgressSaveIntervalSeconds(value: number) {
      this.settings.progressSaveIntervalSeconds = value;
    },
    async loadSettings() {
      this.loading = true;
      this.error = null;
      this.savedMessage = null;

      try {
        this.settings = await getSettings();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to load settings.');
      } finally {
        this.loading = false;
      }
    },
    async saveSettings() {
      this.saving = true;
      this.error = null;
      this.savedMessage = null;

      try {
        await updateSettings(this.settings);
        this.savedMessage = 'Settings saved.';
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to save settings.');
      } finally {
        this.saving = false;
      }
    },
    async browseMpvPath() {
      this.error = null;
      this.savedMessage = null;

      try {
        const path = await browseMpvExecutable();

        if (path) {
          this.settings.customMpvPath = path;
          this.settings.playerMode = 'custom';
          await this.saveSettings();
        }
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to browse mpv path.');
      }
    },
    async testMpv() {
      if (!MPV_PLAYER_MODES.includes(this.settings.playerMode)) {
        this.testResult = 'mpv test is only available for mpv player modes.';
        return;
      }

      this.testing = true;
      this.error = null;
      this.testResult = null;
      this.savedMessage = null;

      try {
        const path =
          this.settings.playerMode === 'custom'
            ? this.settings.customMpvPath
            : undefined;
        this.testResult = await testMpvPath(path);
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to test mpv.');
      } finally {
        this.testing = false;
      }
    },
  },
});
