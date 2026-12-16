<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import RoomPanel from './RoomPanel.vue';
import WindowShare from './WindowShare.vue';
import { PartyRoom } from '@/services/partyRoom';
import { PhUsersThree } from '@phosphor-icons/vue';
import { createParty, followParty } from '@/services/protectedParty';

const props = defineProps<{ video?: HTMLVideoElement; manifest?: URL }>();
const emit = defineEmits<{ active: [value: boolean]; preview: [value: boolean] }>();
const setWindow = shallowRef<(stream: MediaStream | null) => void>();
const preview = ref(false);
function showPreview(active: boolean) {
  preview.value = active;
  emit('preview', active);
}
const role = ref<'host' | 'guest'>();
const joining = ref(false);
const code = ref('');
const nickname = ref('');
const panel = shallowRef<PartyRoom>();
const status = ref('');
const error = ref('');
const episode = ref('');
const room = computed(() => {
  const raw = code.value.trim();
  const match = /^XISH-([a-f0-9]{32})-([a-f0-9]{32})$/i.exec(raw)
    ?? /^https:\/\/[^/]+\/([a-f0-9]{32})\/join#(?:sync|room)-([a-f0-9]{32})$/i.exec(raw);
  return match ? { id: match[1].toLowerCase(), ticket: match[2].toLowerCase() } : null;
});
let session: AbortController | undefined;

function leave() {
  session?.abort();
  session = undefined;
  setWindow.value = undefined;
  showPreview(false);
  role.value = undefined;
  panel.value?.close();
  panel.value = undefined;
  status.value = episode.value = error.value = '';
  code.value = '';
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
  panel.value = new PartyRoom(type === 'host', true, !props.video);
  const options = {
    session: panel.value,
    signal, video: props.video, manifest: props.manifest, failure,
    status: (message: string) => { status.value = message; },
  };
  try {
    if (type === 'host') {
      const publish = await createParty(options);
      if (!signal.aborted && !props.video) setWindow.value = publish;
    } else {
      await followParty(options, room.value!.id, room.value!.ticket, nickname.value.trim() || 'Guest', id => { episode.value = id; });
    }
  } catch (err) { failure(String(err)); }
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
      <strong><PhUsersThree :size="19" /> Sync room</strong>
      <button v-if="role" class="stop" type="button" @click="leave">
        {{ role === 'host' ? 'End party' : 'Leave party' }}
      </button>
    </div>
    <template v-if="!role">
      <p v-if="video">Share a link for phone controls and chat. Desktop guests need their own license. Peers may see your IP.</p>
      <p v-else>Create a room to sync playback, chat or share a window with phone guests. Desktop sync requires separate Netflix access. Peers may see your IP.</p>
      <form v-if="joining" class="join-sync" @submit.prevent="start('guest')">
        <input aria-label="Display name" v-model="nickname" maxlength="24" placeholder="Your name" autocomplete="off" />
        <input aria-label="Party code" v-model="code" maxlength="512" placeholder="Paste invite link or XISH code" autocomplete="off" spellcheck="false" />
        <button class="button primary" type="submit" :disabled="!room">Join</button>
        <button type="button" class="button secondary" @click="joining = false; error = ''">Cancel</button>
      </form>
      <div v-else class="line actions">
        <button type="button" class="button secondary" @click="start('host')">Create party</button>
        <button type="button" class="button secondary" @click="joining = true; error = ''">Join with code</button>
      </div>
    </template>
    <template v-else>
      <p role="status">{{ status }}</p>
      <div class="room-content" :class="{ preview }">
        <WindowShare v-if="role === 'host' && setWindow" :publish="setWindow" @preview="showPreview" />
        <RoomPanel v-if="panel" :room="panel" />
      </div>
      <button v-if="episode" class="button secondary" type="button" @click="openEpisode">Open host’s episode on Netflix</button>
    </template>
    <p v-if="error" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.sync-party { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; border-top: 1px solid var(--control); padding-top: 14px; }
.room-content { display: grid; grid-template-columns: minmax(0,1fr); gap: 16px; align-items: start; }
@media (min-width: 850px) {
  .room-content.preview { grid-template-columns: minmax(0,1fr) clamp(310px,30%,385px); gap: 28px; }
}
.join-sync { display: grid; gap: 8px; grid-template-columns: 1fr 1fr; }
.join-sync input { grid-column: 1 / -1; }
.line, strong { display: flex; gap: 8px; align-items: center; min-width: 0; }
strong { margin-right: auto; font-size: 18px; }
.actions button, input { flex: 1; }
input { min-width: 0; padding: 10px; border: 1px solid var(--control); background: var(--ground); color: inherit; border-radius: var(--radius-control); font-size: 13px; }
p, span, .stop { color: var(--muted); font-size: 13px; line-height: 1.45; }
.stop, p[role=alert] { color: var(--danger); background: transparent; }
.stop:hover { text-decoration: underline; }
.line { flex-wrap: wrap; }
.line .button { padding-inline: 12px; white-space: nowrap; }
@media (max-width: 450px) { .line input { flex-basis: 100%; } }
</style>
