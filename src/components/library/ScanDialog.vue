<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue';
import { PhCaretDown, PhFolder, PhX } from '@phosphor-icons/vue';
import { useLibraryStore } from '@/stores/libraryStore';
import type { ScanSource } from '@/types/folder';

const props = defineProps<{ sources: ScanSource[] }>();
const library = useLibraryStore();
const dialog = ref<HTMLDialogElement>();
const rows = ref(props.sources.map(source => ({ ...source, custom: false, draft: '' })));
const importing = props.sources[0].id === null;
const many = props.sources.length > 1;
const title = importing ? 'Import folder' : many ? 'Rescan all folders' : 'Rescan folder';
const choices = ['Anime', 'Movies', 'TV Series', 'Documentaries', 'Music', 'Personal'];
const existing = [...new Set([...choices, ...library.categoryNames.filter(Boolean)])];
const clean = (value: string) => value.trim().replace(/\s+/g, ' ');
const options = computed(() => {
  const names = [...new Set([...existing, ...rows.value.map(row => row.category).filter(Boolean)])];
  for (const row of rows.value) {
    const name = clean(row.draft);
    if (name && !reserved(name) && !names.some(other => other.toLowerCase() === name.toLowerCase())) names.push(name);
  }
  return names;
});

function reserved(name: string) {
  return ['all categories', 'uncategorized', 'new category…'].includes(clean(name).toLowerCase());
}

const invalid = computed(() => rows.value.some(row => row.custom && (!clean(row.draft) || reserved(row.draft))));

async function choose(index: number, event: Event) {
  const select = event.target as HTMLSelectElement;
  const row = rows.value[index];
  row.custom = select.value === '+';
  if (!row.custom) row.category = select.value.slice(1);
  else {
    await nextTick();
    dialog.value?.querySelector<HTMLInputElement>('#custom-' + index)?.focus();
  }
}

function cancel() {
  library.scanDraft = null;
}

function submit() {
  if (invalid.value) return;
  const sources = rows.value.map(({ id, path, name, category, custom, draft }) => {
    const value = custom ? clean(draft) : category;
    return { id, path, name, category: options.value.find(option => option.toLowerCase() === value.toLowerCase()) ?? value };
  });
  void library.confirmScan(sources);
}

onMounted(() => dialog.value?.showModal());
</script>

<template>
  <dialog ref="dialog" class="scan-dialog" :class="{ many }" aria-labelledby="scan-title" @cancel.prevent="cancel">
    <form @submit.prevent="submit">
      <header>
        <h2 id="scan-title">{{ title }}</h2>
        <button type="button" class="icon-button" aria-label="Close" @click="cancel"><PhX :size="18" /></button>
      </header>
      <p>{{ many ? 'Keep or change each folder’s category before scanning.' : 'This category applies to all videos in the folder and its subfolders.' }}</p>
      <div class="sources">
        <section v-for="(row, i) in rows" :key="row.path">
          <div class="source">
            <PhFolder :size="22" weight="duotone" aria-hidden="true" />
            <div :title="row.path"><strong>{{ row.name }}</strong><small>{{ row.path }}</small></div>
          </div>
          <div class="choice">
            <label v-if="!many" :for="'category-' + i">Category</label>
            <div class="folder-select">
              <select :id="'category-' + i" :aria-label="'Category for ' + row.name"
                :value="row.custom ? '+' : '=' + row.category" @change="choose(i, $event)">
                <option value="=">Uncategorized</option>
                <option v-for="name in options" :key="name" :value="'=' + name">{{ name }}</option>
                <option value="+">+ New category…</option>
              </select>
              <PhCaretDown :size="13" weight="bold" aria-hidden="true" />
            </div>
            <template v-if="row.custom">
              <input :id="'custom-' + i" v-model="row.draft" maxlength="40" required placeholder="Category name"
                :aria-label="'New category for ' + row.name" />
              <small v-if="reserved(row.draft)" role="alert">Choose a different name.</small>
            </template>
          </div>
        </section>
      </div>
      <footer>
        <button type="button" class="button secondary" @click="cancel">Cancel</button>
        <button type="submit" class="button primary" :disabled="invalid">
          {{ importing ? 'Import folder' : many ? 'Rescan all' : 'Rescan' }}
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.scan-dialog {
  width: min(448px, 94vw);
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--control);
  border-radius: var(--radius-panel);
  padding: 0;
  box-shadow: 0 24px 80px #0004;
}
.scan-dialog::backdrop { background: var(--overlay); }
form { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto auto minmax(0, 1fr) auto; max-height: 86dvh; }
header, footer, .source { display: flex; align-items: center; gap: 12px; }
header { padding: 20px 24px 6px; justify-content: space-between; }
h2 { font-size: 22px; letter-spacing: -.035em; }
p { padding: 0 24px 20px; color: var(--muted); font-size: 14px; line-height: 1.5; }
.sources { overflow-y: auto; padding: 0 24px; scrollbar-width: thin; }
section { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; border-top: 1px solid var(--rule); padding: 18px 0; }
.source svg { color: var(--muted); flex-shrink: 0; }
.source div { min-width: 0; }
strong, small { display: block; white-space: nowrap; text-overflow: ellipsis; overflow: hidden; }
strong { font-size: 14px; }
small { color: var(--faint); font-size: 12px; margin-top: 4px; }
.choice { display: grid; gap: 8px; grid-template-columns: minmax(0, 1fr); font-size: 14px; }
.choice select, input { width: 100%; min-width: 0; background: var(--surface-raised); color: var(--text); border: 1px solid var(--control); }
input { height: 40px; padding: 0 12px; border-radius: var(--radius-control); }
footer { padding: 8px 24px 24px; justify-content: flex-end; }
.many { width: min(632px, 94vw); }
.many section { grid-template-columns: minmax(0, 1fr) 40%; padding: 14px 0; align-items: start; }
.many footer { border-top: 1px solid var(--rule); padding-top: 18px; }
@media (max-width: 520px) { .many section { grid-template-columns: minmax(0, 1fr); gap: 10px; } }
</style>
