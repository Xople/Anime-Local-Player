<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { PhDeviceMobile, PhQrCode, PhStopCircle, PhX } from '@phosphor-icons/vue';
import { invoke } from '@tauri-apps/api/core';

import { getErrorMessage } from '@/services/errors';
import { useLibraryStore } from '@/stores/libraryStore';
import { useSettingsStore } from '@/stores/settingsStore';
import { episodeLabel, nextEpisodeAt } from '@/utils/series';

interface Network { name: string; ip: string }
interface Invitation { url: string; svg: string; ip: string }

const library = useLibraryStore();
const preferences = useSettingsStore();
const dialog = ref<HTMLDialogElement>();
const networks = ref<Network[]>([]);
const selected = ref('');
const active = ref<Invitation | null>(null);
const busy = ref(false);
const error = ref('');
const qr = computed(() => active.value ? 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(active.value.svg) : '');

async function loadStatus() {
  if (!('__TAURI_INTERNALS__' in window)) return;
  busy.value = true;
  error.value = '';
  try {
    active.value = await invoke<Invitation | null>('phone_status');
    if (!active.value) {
      networks.value = await invoke<Network[]>('phone_networks');
      selected.value = networks.value[0]?.ip ?? '';
    }
  } catch (reason) {
    error.value = getErrorMessage(reason, 'Could not check your local network.');
  } finally {
    busy.value = false;
  }
}

onMounted(loadStatus);

async function open() {
  dialog.value?.showModal();
  await loadStatus();
  if (!library.folders.length && !library.loading) await library.loadLibrary();
}

async function start() {
  busy.value = true;
  error.value = '';
  try {
    const skipFiller = preferences.settings.skipFiller;
    const shows = library.seriesCatalog.map((show) => ({
      title: show.title,
      episodes: show.episodes.flatMap((episode, index) => episode.video.isMissing ? [] : [{
        id: episode.video.id,
        label: episodeLabel(show, episode),
        next: nextEpisodeAt(show, index, skipFiller)?.id ?? null,
      }]),
    })).filter((show) => show.episodes.length > 0);
    active.value = await invoke<Invitation>('start_phone', { ip: selected.value, shows });
  } catch (reason) {
    error.value = getErrorMessage(reason, 'Could not start phone sharing.');
  } finally {
    busy.value = false;
  }
}

async function stop() {
  busy.value = true;
  error.value = '';
  try {
    await invoke('stop_phone');
    active.value = null;
    await loadStatus();
  } catch (reason) {
    error.value = getErrorMessage(reason, 'Could not stop sharing.');
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <button class="button secondary phone-trigger" :class="{ live: active }" type="button"
    :aria-label="active ? 'Phone sharing active' : 'Watch on phone'" title="Watch on phone" @click="open">
    <PhDeviceMobile :size="19" :weight="active ? 'fill' : 'regular'" aria-hidden="true" />
    <span>{{ active ? 'Sharing' : 'Watch on phone' }}</span>
  </button>
  <dialog ref="dialog" class="phone-dialog" aria-labelledby="phone-heading">
    <div class="phone-heading">
      <h2 id="phone-heading">{{ active ? 'Scan to watch' : 'Watch on phone' }}</h2>
      <button class="icon-button" type="button" aria-label="Close" @click="dialog?.close()">
        <PhX :size="18" aria-hidden="true" />
      </button>
    </div>
    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <template v-if="active">
      <p>Connect your phone to the same network as this PC and scan with the camera.</p>
      <img class="phone-qr" :src="qr" alt="QR code to open your shared library on this network" />
      <p class="phone-link">{{ active.url }}</p>
      <p>Keep LocalWatch open. You can close this dialog while watching.</p>
      <button type="button" class="button danger" :disabled="busy" @click="stop">
        <PhStopCircle :size="19" aria-hidden="true" /> Stop sharing
      </button>
    </template>
    <p v-else-if="busy || library.loading" role="status">Checking your network and library…</p>
    <template v-else-if="!networks.length">
      <p>Connect this PC to Wi-Fi or Ethernet with a private IPv4 address.</p>
      <button type="button" class="button secondary" @click="loadStatus">Check again</button>
    </template>
    <p v-else-if="!library.videos.some((video) => !video.isMissing)">Import a folder with available videos to start sharing.</p>
    <template v-else>
      <p>Anyone on this network with the QR link can play and download videos from your library and update watch progress.</p>
      <label class="phone-network">Local network
        <select v-model="selected">
          <option v-for="network in networks" :key="network.ip" :value="network.ip">{{ network.name }} · {{ network.ip }}</option>
        </select>
      </label>
      <button type="button" class="button cinema-action" :disabled="!selected || busy" @click="start">
        <PhQrCode :size="19" aria-hidden="true" /> Start sharing
      </button>
    </template>
  </dialog>
</template>

<style scoped>
.phone-trigger.live { color: var(--success); }
.phone-dialog {
  width: min(420px, calc(100% - 32px));
  padding: 24px;
  border-radius: var(--radius-panel);
  border: 1px solid var(--control);
  background: var(--surface);
  color: var(--text);
  max-height: calc(100dvh - 32px);
}
.phone-dialog[open] { display: grid; gap: 18px; }
.phone-dialog::backdrop { background: var(--overlay); }
.phone-heading { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
.phone-heading h2 { font-size: 24px; letter-spacing: -.04em; }
.phone-dialog p { font-size: 14px; color: var(--muted); }
.phone-dialog .error { color: var(--danger); }
.phone-network { display: grid; gap: 8px; font-size: 14px; font-weight: 600; min-width: 0; }
.phone-network select { width: 100%; min-width: 0; padding: 11px; color: var(--text); background: var(--surface-raised); border: 1px solid var(--control); border-radius: var(--radius-control); }
.phone-qr { width: min(100%, 30dvh, 260px); aspect-ratio: 1; justify-self: center; border-radius: 8px; background: white; }
.phone-dialog .phone-link { font: 12px/1.5 monospace; overflow-wrap: anywhere; user-select: all; text-align: center; }
@media (max-width: 1150px) {
  .phone-trigger { padding: 0; width: 40px; }
  .phone-trigger span { display: none; }
}
</style>
