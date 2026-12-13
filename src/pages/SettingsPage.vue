<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import { PhFloppyDisk, PhFolderOpen, PhVideoCamera } from '@phosphor-icons/vue';

import { useSettingsStore } from '@/stores/settingsStore';
import type { PlayerMode } from '@/types/settings';

const settingsStore = useSettingsStore();
const { settings, loading, saving, testing, testResult, savedMessage, error } =
  storeToRefs(settingsStore);

const playerModes: Array<{
  value: PlayerMode;
  label: string;
  detail: string;
}> = [
  { value: 'system', label: 'System mpv', detail: 'Found from PATH' },
  { value: 'custom', label: 'Custom mpv', detail: 'Selected executable' },
  { value: 'vlc', label: 'VLC', detail: 'External player' },
  {
    value: 'windows-media-player',
    label: 'Windows Media Player',
    detail: 'Windows app',
  },
];

const isMpvMode = computed(() =>
  settings.value.playerMode === 'system' || settings.value.playerMode === 'custom',
);

onMounted(() => {
  void settingsStore.loadSettings();
});
</script>

<template>
  <section class="page-view settings-page">
    <header class="page-header">
      <div>
        <h1>Settings</h1>
        <p class="page-subtitle">Player, resume behavior, and progress storage.</p>
      </div>

      <button
        class="button primary"
        type="button"
        :disabled="saving || loading"
        @click="settingsStore.saveSettings()"
      >
        <PhFloppyDisk :size="17" weight="light" aria-hidden="true" />
        {{ saving ? 'Saving' : 'Save' }}
      </button>
    </header>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="savedMessage" class="alert success">{{ savedMessage }}</p>

    <form class="settings-form" @submit.prevent="settingsStore.saveSettings()">
      <section class="settings-row" aria-labelledby="player-settings-title">
        <div class="settings-label">
          <h2 id="player-settings-title">Player</h2>
          <p>Choose the application that opens each local video.</p>
        </div>

        <div class="settings-panel">
          <fieldset class="radio-field">
            <legend>Player mode</legend>

            <div class="player-mode-options">
              <label
                v-for="mode in playerModes"
                :key="mode.value"
                class="player-mode-option"
              >
                <input v-model="settings.playerMode" type="radio" :value="mode.value" />
                <span class="player-mode-card">
                  <span class="radio-mark" aria-hidden="true"></span>
                  <span>
                    <strong>{{ mode.label }}</strong>
                    <small>{{ mode.detail }}</small>
                  </span>
                </span>
              </label>
            </div>
          </fieldset>

          <label class="field">
            <span class="field-label">Custom mpv path</span>
            <div class="inline-field">
              <input
                v-model="settings.customMpvPath"
                type="text"
                placeholder="C:\Program Files\mpv\mpv.exe"
                :disabled="settings.playerMode !== 'custom'"
              />
              <button
                class="icon-button"
                type="button"
                aria-label="Browse mpv path"
                title="Browse mpv path"
                :disabled="settings.playerMode !== 'custom'"
                @click="settingsStore.browseMpvPath()"
              >
                <PhFolderOpen :size="17" weight="light" aria-hidden="true" />
              </button>
            </div>
          </label>

          <div>
            <button
              class="button secondary"
              type="button"
              :disabled="testing || !isMpvMode"
              @click="settingsStore.testMpv()"
            >
              <PhVideoCamera :size="17" weight="light" aria-hidden="true" />
              {{ testing ? 'Testing' : 'Test mpv' }}
            </button>
          </div>

          <p v-if="testResult" class="alert success">{{ testResult }}</p>
        </div>
      </section>

      <section class="settings-row" aria-labelledby="progress-settings-title">
        <div class="settings-label">
          <h2 id="progress-settings-title">Watch progress</h2>
          <p>Control resume behavior and the point where a title becomes finished.</p>
        </div>

        <div class="settings-panel">
          <label class="toggle-row">
            <span>Auto resume</span>
            <input v-model="settings.autoResume" type="checkbox" />
          </label>

          <label class="field compact">
            <span class="field-label">Finished threshold</span>
            <input
              v-model.number="settings.finishThresholdPercent"
              type="number"
              min="1"
              max="100"
            />
          </label>

          <label class="field compact">
            <span class="field-label">Finished remaining time</span>
            <input
              v-model.number="settings.finishRemainingSeconds"
              type="number"
              min="1"
            />
          </label>

          <label class="field compact">
            <span class="field-label">Progress save interval (seconds)</span>
            <input
              v-model.number="settings.progressSaveIntervalSeconds"
              type="number"
              min="5"
              max="60"
              step="1"
            />
          </label>
        </div>
      </section>

      <section class="settings-row" aria-labelledby="episode-settings-title">
        <div class="settings-label">
          <h2 id="episode-settings-title">Episodes</h2>
          <p>Choose how Local Watch labels episodes and builds the Up Next queue.</p>
        </div>
        <div class="settings-panel">
          <label class="toggle-row">
            <span>Skip known filler in Up Next</span>
            <input v-model="settings.skipFiller" type="checkbox" />
          </label>
          <label class="toggle-row">
            <span>Look up filler labels online</span>
            <input v-model="settings.onlineFiller" type="checkbox" />
          </label>
          <p class="page-subtitle">When enabled, new imports and rescans can fetch labels from Anime Filler List in the background.</p>
        </div>
      </section>
    </form>
  </section>
</template>
