<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { storeToRefs } from 'pinia';
import { PhFloppyDisk, PhFolderOpen, PhTestTube } from '@phosphor-icons/vue';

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
  { value: 'system', label: 'System mpv', detail: 'From PATH' },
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
        <p class="eyebrow">Player</p>
        <h1>Settings</h1>
      </div>

      <button
        class="button primary"
        type="button"
        :disabled="saving || loading"
        @click="settingsStore.saveSettings()"
      >
        <PhFloppyDisk :size="18" weight="light" aria-hidden="true" />
        Save
      </button>
    </header>

    <p v-if="error" class="alert error">{{ error }}</p>
    <p v-if="savedMessage" class="alert success">{{ savedMessage }}</p>

    <form class="settings-form" @submit.prevent="settingsStore.saveSettings()">
      <section class="form-section">
        <h2>Player</h2>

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
          <span>Custom mpv path</span>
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
              title="Browse mpv path"
              :disabled="settings.playerMode !== 'custom'"
              @click="settingsStore.browseMpvPath()"
            >
              <PhFolderOpen :size="17" weight="light" aria-hidden="true" />
            </button>
          </div>
        </label>

        <button
          class="button secondary"
          type="button"
          :disabled="testing || !isMpvMode"
          @click="settingsStore.testMpv()"
        >
          <PhTestTube :size="17" weight="light" aria-hidden="true" />
          {{ testing ? 'Testing...' : 'Test mpv' }}
        </button>

        <p v-if="testResult" class="alert success">{{ testResult }}</p>
      </section>

      <section class="form-section">
        <h2>Watch Progress</h2>

        <label class="toggle-field">
          <input v-model="settings.autoResume" type="checkbox" />
          <span>Auto resume</span>
        </label>

        <label class="field compact">
          <span>Finished threshold percent</span>
          <input
            v-model.number="settings.finishThresholdPercent"
            type="number"
            min="1"
            max="100"
          />
        </label>

        <label class="field compact">
          <span>Finished remaining seconds</span>
          <input
            v-model.number="settings.finishRemainingSeconds"
            type="number"
            min="1"
          />
        </label>

        <label class="field compact">
          <span>Progress save interval seconds</span>
          <input
            v-model.number="settings.progressSaveIntervalSeconds"
            type="number"
            min="1"
          />
        </label>
      </section>
    </form>
  </section>
</template>
