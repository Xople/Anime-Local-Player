<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { PhCopy, PhUsersThree } from '@phosphor-icons/vue';
import { createParty, followParty } from '@/services/protectedParty';

const props = defineProps<{ video?: HTMLVideoElement; manifest?: URL }>();
const emit = defineEmits<{ active: [value: boolean] }>();
const role = ref<'host' | 'guest'>();
const joining = ref(false);
const code = ref('');
const invitation = ref('');
const guests = ref(0);
const copied = ref(false);
const status = ref('');
const error = ref('');
const episode = ref('');
const room = computed(() => /^XISH-([a-f0-9]{32})$/i.exec(code.value.trim())?.[1]?.toLowerCase());
let session: AbortController | undefined;

function leave() {
  session?.abort();
  session = undefined;
  role.value = undefined;
  invitation.value = status.value = episode.value = error.value = '';
  guests.value = 0;
  copied.value = false;
  emit('active', false);
}

async function start(type: 'host' | 'guest') {
  if (session || (type === 'guest' && !room.value)) return;
  session = new AbortController();
  const { signal } = session;
  role.value = type;
  emit('active', true);
  error.value = '';
  status.value = 'Connecting…';
  const failure = (reason: string) => {
    if (signal.aborted) return;
    leave();
    error.value = reason;
  };
  const options = {
    signal, video: props.video, manifest: props.manifest, failure,
    status: (message: string) => { status.value = message; },
  };
  try {
    if (type === 'host') {
      await createParty(options, (key, count) => {
        if (signal.aborted) return;
        invitation.value = key;
        guests.value = count;
      });
    } else {
      await followParty(options, room.value!, id => { episode.value = id; });
    }
  } catch (err) { failure(String(err)); }
}

async function copy() {
  try {
    await navigator.clipboard.writeText(invitation.value);
    copied.value = true;
  } catch { error.value = 'Select the code and copy it manually.'; }
}

async function openEpisode() {
  try {
    await invoke('open_netflix', { link: 'https://www.netflix.com/watch/' + episode.value });
  } catch (err) { error.value = String(err); }
}

onBeforeUnmount(leave);
</script>

<template>
  <div class="sync-party">
    <div class="line">
      <strong><PhUsersThree :size="19" /> Watch Party</strong>
      <template v-if="role === 'host' && invitation"><span>{{ guests }}/4 guests</span></template>
      <button v-if="role" class="stop" type="button" @click="leave">
        {{ role === 'host' ? 'End party' : 'Leave party' }}
      </button>
    </div>
    <template v-if="!role">
      <p>Everyone needs Xish Play on Windows and their own {{ video ? 'license for this video' : 'Netflix access' }}.
        Only playback controls and title identification are shared. Peers may see your IP.</p>
      <form v-if="joining" class="line" @submit.prevent="start('guest')">
        <input aria-label="Party code" v-model="code" maxlength="44" placeholder="Paste XISH-… code" autocomplete="off" spellcheck="false" />
        <button class="button primary" type="submit" :disabled="!room">Join</button>
        <button type="button" class="button secondary" @click="joining = false; error = ''">Cancel</button>
      </form>
      <div v-else class="line actions">
        <button type="button" class="button secondary" @click="start('host')">Create party</button>
        <button type="button" class="button secondary" @click="joining = true; error = ''">Join with code</button>
      </div>
    </template>
    <template v-else>
      <div class="line" v-if="invitation">
        <input readonly aria-label="Invitation code" :value="invitation" @focus="($event.target as HTMLInputElement).select()" />
        <button type="button" class="button secondary" @click="copy"><PhCopy :size="16" /> {{ copied ? 'Copied' : 'Copy code' }}</button>
      </div>
      <p role="status">{{ role === 'host' && !invitation ? 'Connecting to Railway…' : status }}</p>
      <button v-if="episode" class="button secondary" type="button" @click="openEpisode">Open host’s episode on Netflix</button>
    </template>
    <p v-if="error" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.sync-party { display: grid; gap: 10px; border-top: 1px solid var(--control); padding-top: 14px; }
.line, strong { display: flex; gap: 8px; align-items: center; min-width: 0; }
strong { margin-right: auto; font-size: 15px; }
.actions button, input { flex: 1; }
input { min-width: 0; padding: 10px; border: 1px solid var(--control); background: var(--ground); color: inherit; border-radius: var(--radius-control); font-size: 13px; }
p, span, .stop { color: var(--muted); font-size: 13px; line-height: 1.45; }
.stop, p[role=alert] { color: var(--danger); background: transparent; }
.stop:hover { text-decoration: underline; }
</style>
