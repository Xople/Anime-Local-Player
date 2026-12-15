<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { PhArrowLeft, PhArrowSquareOut, PhLockKey, PhPlay } from '@phosphor-icons/vue';
import ProtectedParty from './ProtectedParty.vue';
import { httpsUrl, loadProtected, supports, type System } from '@/services/protectedVideo';

const emit = defineEmits<{ close: []; expand: [value: boolean] }>();
const source = ref<System | 'Netflix'>('Netflix');
const netflix = ref('');
const address = ref('');
const server = ref('');
const supported = ref<boolean>();
const opening = ref(false);
const playing = ref(false);
const inParty = ref(false);
const status = ref('');
const error = ref('');
const element = ref<HTMLVideoElement>();
const manifest = computed(() => httpsUrl(address.value));
const license = computed(() => httpsUrl(server.value));
let session: AbortController | undefined;

watch(source, async (choice, _, cleanup) => {
  let current = true;
  cleanup(() => { current = false; });
  error.value = address.value = server.value = '';
  supported.value = undefined;
  if (choice !== 'Netflix') {
    const ok = await supports(choice);
    if (current) supported.value = ok;
  }
});

function example() {
  error.value = '';
  if (source.value === 'Widevine') {
    address.value = 'https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine/dash.mpd';
    server.value = 'https://proxy.uat.widevine.com/proxy';
  } else {
    address.value = 'https://test.playready.microsoft.com/media/profficialsite/tearsofsteel_4k.ism/manifest.mpd';
    server.value = 'https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(persist:false,sl:150)';
  }
}

async function launchNetflix() {
  opening.value = true;
  error.value = '';
  try {
    await invoke('open_netflix', { link: netflix.value.trim() });
    if (!inParty.value) emit('close');
  } catch (reason) {
    error.value = String(reason);
  } finally {
    opening.value = false;
  }
}

function stop() {
  element.value?.pause();
  session?.abort();
  session = undefined;
  playing.value = false;
  status.value = '';
  emit('expand', false);
}

async function play() {
  const system = source.value;
  const media = manifest.value;
  const endpoint = license.value;
  if (!media || !endpoint || system === 'Netflix' || !supported.value || session) return;
  session = new AbortController();
  const { signal } = session;
  const fail = (reason: string) => {
    if (signal.aborted) return;
    stop();
    error.value = reason;
  };
  error.value = '';
  status.value = 'Loading protected video…';
  playing.value = true;
  emit('expand', true);
  await nextTick();
  if (signal.aborted || !element.value) return;
  const video = element.value;
  const timer = window.setTimeout(() => fail('Playback timed out. Check the stream and license server.'), 45000);
  const clear = () => window.clearTimeout(timer);
  signal.addEventListener('abort', clear, { once: true });
  video.addEventListener('loadeddata', clear, { once: true, signal });
  await loadProtected(video, media, endpoint, system, signal, fail);
  if (signal.aborted) return;
  status.value = '';
  try {
    await video.play();
  } catch {
    if (!signal.aborted) status.value = 'Press play to start the video.';
  }
}

onBeforeUnmount(() => {
  session?.abort();
  element.value?.pause();
});
</script>

<template>
  <section v-if="playing" class="protected-player">
    <video ref="element" controls playsinline crossorigin="anonymous" disablepictureinpicture
      controlslist="nodownload noremoteplayback" @playing="status = ''"></video>
    <p v-if="status" role="status">{{ status }}</p>
    <footer>
      <button type="button" class="button secondary" @click="stop"><PhArrowLeft :size="16" /> Back</button>
      <span><PhLockKey :size="16" /> {{ source }}</span>
    </footer>
    <ProtectedParty v-if="element && manifest && !status" :video="element" :manifest="manifest" />
  </section>
  <section v-else class="protected-form" aria-label="Protected playback">
    <label>Source
      <select v-model="source" :disabled="opening || inParty">
        <option value="Netflix">Netflix · Official site</option>
        <option value="Widevine">Widevine · Manifest</option>
        <option value="PlayReady">PlayReady · Manifest</option>
      </select>
    </label>
    <p v-if="error" class="alert error" role="alert">{{ error }}</p>
    <form v-if="source === 'Netflix'" @submit.prevent="launchNetflix">
      <label>Netflix link (optional)
        <input type="url" v-model="netflix" maxlength="2048" spellcheck="false" autocomplete="off"
          placeholder="https://www.netflix.com/title/…" @input="error = ''" />
      </label>
      <p>For Watch Party, create or join a room below first. Sign in on Netflix in the separate window. Playback and sync depend on Netflix support.</p>
      <button type="submit" class="button primary" :disabled="opening">
        <PhArrowSquareOut :size="18" /> {{ opening ? 'Opening…' : 'Open Netflix' }}
      </button>
    </form>
    <form v-else @submit.prevent="play" @input="error = ''">
      <div class="availability">
        <span role="status">{{ supported === undefined ? 'Checking device…' : supported ? source + ' detected' : source + ' unavailable on this device' }}</span>
        <button type="button" class="sample" :disabled="!supported" @click="example">Use test links</button>
      </div>
      <label>Manifest URL
        <input type="url" v-model="address" required maxlength="8192" autocomplete="off" spellcheck="false"
          placeholder="https://example.com/manifest.mpd" />
      </label>
      <label>License server URL
        <input type="url" v-model="server" required maxlength="8192" autocomplete="off" spellcheck="false"
          placeholder="https://example.com/license" />
      </label>
      <p v-if="(address && !manifest) || (server && !license)" role="alert">Use HTTPS links without embedded credentials.</p>
      <p v-else>Use authorized DASH or HLS links with CORS support. Start playback to create or join a Watch Party.</p>
      <button class="button primary" type="submit" :disabled="!supported || !manifest || !license">
        <PhPlay weight="fill" :size="16" /> Play protected video
      </button>
    </form>
    <ProtectedParty v-if="source === 'Netflix'" @active="inParty = $event" />
  </section>
</template>

<style scoped>
section, form, label { display: grid; gap: 14px; grid-template-columns: minmax(0, 1fr); font-size: 14px; }
label { gap: 7px; font-weight: 600; }
input, select {
  width: 100%; min-width: 0; border-radius: var(--radius-control); color: var(--text);
  border: 1px solid var(--control); background: var(--ground); padding: 11px; font-weight: 400;
}
select { background: var(--surface-raised); }
p, span { color: var(--muted); font-size: 13px; line-height: 1.45; }
p[role=alert] { color: var(--danger); }
footer, footer span, .availability { display: flex; align-items: center; gap: 8px; }
footer, .availability { justify-content: space-between; }
.sample { background: transparent; color: var(--text); font-size: 13px; padding: 3px; text-decoration: underline; text-underline-offset: 3px; }
video { width: 100%; max-height: min(58dvh, max(180px, 90dvh - 300px)); aspect-ratio: 16/9; border-radius: 10px; background: #070709; }
@media (max-height: 690px) {
  section, form { gap: 10px; }
  input, select { padding: 9px; }
}
</style>
