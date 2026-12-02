<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { Clipboard, Search, Pin, FileText, Image, Files, PanelLeftOpen, MoreHorizontal, Copy, X, LoaderCircle } from 'lucide-vue-next';
import { adapter } from './adapters';
import { defaults, type Block, type Settings } from './domain/types';
import { blockSizeLabel, fileSizeLabel } from './domain/format';
import ImagePreview from './components/ImagePreview.vue';
import FileTransferProgress from './components/FileTransferProgress.vue';
import { useFileTransfers } from './adapters/transfers';
import './side-panel.css';
const transfers = useFileTransfers();

const items = ref<Block[]>([]); const total = ref(0); const ready = ref(false); const busy = ref(false);
const search = ref(''); const pinned = ref(false); const selectedId = ref(''); const message = ref('');
const loadMoreSelected = ref(false); const loadingMore = ref(false); const loadMoreButton = ref<HTMLButtonElement>();
const hasMore = computed(() => items.value.length < total.value);
const preferences = ref<Settings>({ ...defaults, excludedApps: [] }); const searchInput = ref<HTMLInputElement>();
const historyList = ref<HTMLElement>();
const media = matchMedia('(prefers-color-scheme: dark)'); const systemDark = ref(media.matches);
const theme = computed(() => preferences.value.theme === 'system' ? (systemDark.value ? 'dark' : 'light') : preferences.value.theme);
const selected = computed(() => items.value.find(item => item.id === selectedId.value));
const modifier = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl';
const menu = ref<{ item: Block; x: number; y: number; scrollTop: number } | null>(null); const menuElement = ref<HTMLElement>();
let version = 0; let opening = false; let timer: ReturnType<typeof setTimeout>; let dispose: (() => void) | undefined;
const onTheme = (event: MediaQueryListEvent) => { systemDark.value = event.matches; };
const formatDate = (item: Block) => new Date(item.capturedAt ?? item.observedAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
const icon = (item: Block) => item.kind === 'image' ? Image : item.kind === 'files' ? Files : FileText;
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);

async function refresh(append = false) {
  const current = ++version;
  if (!append) loadingMore.value = false;
  try {
    const [page, settings] = await Promise.all([
      adapter.query({ text: search.value, source: '', kind: '', pinned: pinned.value, offset: append ? items.value.length : 0, limit: 50 }),
      adapter.settings(),
    ]);
    if (current !== version) return false;
    items.value = append ? [...items.value, ...page.blocks] : page.blocks;
    total.value = page.total; preferences.value = settings;
    if (!append) loadMoreSelected.value = false;
    if (opening || (!loadMoreSelected.value && !items.value.some(item => item.id === selectedId.value))) selectedId.value = items.value[0]?.id ?? '';
    if (menu.value) {
      const item = items.value.find(item => item.id === menu.value!.item.id);
      if (item) menu.value.item = item; else closeMenu();
    }
    if (opening) {
      await nextTick();
      if (current !== version) return false;
      focusSearchAtTop();
      opening = false;
    }
    return true;
  } catch (error) {
    if (current === version) {
      message.value = errorText(error);
      if (opening) {
        items.value = []; total.value = 0; selectedId.value = '';
        focusSearchAtTop();
        opening = false;
      }
    }
    return false;
  }
}
watch([search, pinned], () => { closeMenu(); loadMoreSelected.value = false; clearTimeout(timer); timer = setTimeout(() => { void refresh(); }, 100); });
watch(theme, value => { document.documentElement.dataset.theme = value; }, { immediate: true });
async function action(task: () => Promise<void>) {
  if (busy.value) return;
  busy.value = true; message.value = '';
  try { await task(); } catch (error) { message.value = errorText(error); } finally { busy.value = false; }
}
async function copy(item: Block, plain = false) {
  if (opening || (plain && !item.textHash)) return;
  await action(async () => { await transfers.copy(item, plain); await adapter.hide(); });
}
async function cancelTransfer() { try { await transfers.cancel(); } catch (error) { message.value = errorText(error); } }
async function pin(item: Block) {
  await action(async () => { await adapter.update(item.id, !item.pinned, item.localOnly); await refresh(); });
}
async function openMain() { await action(() => adapter.openMain()); }
async function dismiss() { closeMenu(); await action(() => adapter.hide()); }
function selectClip(item: Block) { if (!opening) { loadMoreSelected.value = false; selectedId.value = item.id; } }
function selectLoadMore() { if (!opening) { selectedId.value = ''; loadMoreSelected.value = true; } }
async function focusSelection(focus = true) {
  await nextTick();
  if (opening) return;
  const card = document.getElementById(`side-clip-${selectedId.value}`);
  const element = loadMoreSelected.value ? loadMoreButton.value : card;
  element?.scrollIntoView({ block: 'nearest' });
  if (focus) {
    if (loadMoreSelected.value) loadMoreButton.value?.focus({ preventScroll: true });
    else card?.querySelector<HTMLButtonElement>('.side-copy')?.focus({ preventScroll: true });
  }
}
async function loadMore() {
  if (opening || busy.value || loadingMore.value || !hasMore.value) return;
  loadingMore.value = true; message.value = '';
  searchInput.value?.focus({ preventScroll: true });
  const offset = items.value.length;
  const request = refresh(true); const current = version;
  const loaded = await request;
  if (current !== version) return;
  loadingMore.value = false;
  if (loaded && loadMoreSelected.value) {
    const item = items.value[offset] ?? items.value.at(-1);
    if (item) selectClip(item); else loadMoreSelected.value = false;
    await focusSelection(false);
  } else if (!loaded && loadMoreSelected.value) {
    await focusSelection(false);
  }
}
function focusSearchAtTop() {
  searchInput.value?.focus({ preventScroll: true });
  if (historyList.value) historyList.value.scrollTop = 0;
}
async function opened() {
  opening = true;
  version++;
  closeMenu(); message.value = ''; search.value = ''; pinned.value = false; selectedId.value = ''; loadMoreSelected.value = false;
  focusSearchAtTop();
  // Let the filter watcher schedule its query before canceling that duplicate refresh.
  await nextTick();
  clearTimeout(timer);
  await refresh();
}
function closeMenu(restoreFocus = false) {
  const item = menu.value?.item;
  menu.value = null;
  if (restoreFocus && item) document.querySelector<HTMLButtonElement>(`#side-clip-${item.id} .side-copy`)?.focus();
}
async function showMenu(event: MouseEvent | KeyboardEvent, item: Block) {
  if (opening) return;
  selectClip(item);
  const card = document.getElementById(`side-clip-${item.id}`);
  const rect = card?.getBoundingClientRect();
  menu.value = { item, x: event instanceof MouseEvent ? event.clientX : (rect?.left ?? 0) + 16, y: event instanceof MouseEvent ? event.clientY : (rect?.top ?? 0) + 32, scrollTop: card?.closest('.side-list')?.scrollTop ?? 0 };
  await nextTick();
  if (!menu.value || !menuElement.value) return;
  const bounds = menuElement.value.getBoundingClientRect();
  menu.value.x = Math.max(8, Math.min(menu.value.x, innerWidth - bounds.width - 8));
  menu.value.y = Math.max(8, Math.min(menu.value.y, innerHeight - bounds.height - 8));
  menuElement.value.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus({ preventScroll: true });
}
function scrolled(event: Event) { if (menu.value && (event.currentTarget as HTMLElement).scrollTop !== menu.value.scrollTop) closeMenu(); }
function menuAction(task: (item: Block) => void | Promise<void>) {
  const item = menu.value?.item; closeMenu(true); if (item) void task(item);
}
function pointerdown(event: PointerEvent) { if (!menuElement.value?.contains(event.target as Node)) closeMenu(); }
function keydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (menu.value) {
    if (event.key === 'Escape') { event.preventDefault(); closeMenu(true); return; }
    if (event.key === 'Tab') { closeMenu(true); return; }
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey) {
      event.preventDefault(); if (menu.value.item.textHash) menuAction(item => copy(item, true)); return;
    }
    if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
      event.preventDefault();
      const buttons = [...(menuElement.value?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
      const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
      const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
      buttons[next]?.focus();
    }
    return;
  }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') { event.preventDefault(); searchInput.value?.focus(); return; }
  if (event.key === 'Escape') { event.preventDefault(); if (transfers.progress.value) void cancelTransfer(); else void dismiss(); return; }
  const card = (event.target as HTMLElement)?.closest<HTMLElement>('.side-clip');
  if (card && (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10'))) {
    const item = items.value.find(item => `side-clip-${item.id}` === card.id);
    if (item) { event.preventDefault(); void showMenu(event, item); } return;
  }
  if (['ArrowUp', 'ArrowDown'].includes(event.key)) {
    event.preventDefault();
    if (opening || loadingMore.value) return;
    const index = loadMoreSelected.value ? items.value.length : items.value.findIndex(item => item.id === selectedId.value);
    const next = Math.max(0, Math.min(items.value.length - (hasMore.value ? 0 : 1), index + (event.key === 'ArrowDown' ? 1 : -1)));
    if (next === items.value.length && hasMore.value) selectLoadMore();
    else if (items.value[next]) selectClip(items.value[next]);
    void focusSelection(loadMoreSelected.value || event.target !== searchInput.value);
    return;
  }
  if (event.key === 'Enter' && loadMoreSelected.value && (event.target === loadMoreButton.value || !(event.target as HTMLElement)?.closest('button'))) {
    event.preventDefault();
    if (!event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && !event.repeat) void loadMore();
    return;
  }
  if (event.key === 'Enter' && selected.value && !event.altKey && !event.shiftKey) {
    const plain = event.ctrlKey || event.metaKey;
    if (plain || !(event.target as HTMLElement)?.closest('button')) { event.preventDefault(); void copy(selected.value, plain); }
  }
}
onMounted(async () => {
  media.addEventListener('change', onTheme); document.addEventListener('keydown', keydown); document.addEventListener('pointerdown', pointerdown);
  try {
    await adapter.init(); dispose = await adapter.onChange(() => { void refresh(); });
    if (adapter.desktop) {
      const { listen } = await import('@tauri-apps/api/event');
      const unlisten = await listen('side-panel-opened', () => { void opened(); });
      const hidden = await listen('side-panel-hidden', () => {
        version++; opening = false; clearTimeout(timer); closeMenu();
        items.value = []; total.value = 0; selectedId.value = ''; loadMoreSelected.value = false; loadingMore.value = false; message.value = '';
      });
      const changed = dispose;
      dispose = () => { changed?.(); unlisten(); hidden(); };
    }
    await refresh(); ready.value = true; await nextTick(); searchInput.value?.focus();
  } catch (error) { message.value = errorText(error); }
});
onUnmounted(() => { version++; dispose?.(); clearTimeout(timer); media.removeEventListener('change', onTheme); document.removeEventListener('keydown', keydown); document.removeEventListener('pointerdown', pointerdown); });
</script>

<template>
  <main class="side-panel" aria-label="Side panel">
    <header class="side-header" data-tauri-drag-region>
      <div class="side-brand" data-tauri-drag-region><Clipboard :size="21" /><div data-tauri-drag-region><h1 data-tauri-drag-region>SuperClipboard</h1><p data-tauri-drag-region>Side panel</p></div></div>
      <div class="side-window-actions"><button class="icon-button" @click="openMain" aria-label="Open main panel" title="Open main panel" :disabled="busy"><PanelLeftOpen :size="18" /></button><button class="icon-button" @click="dismiss" aria-label="Close side panel" title="Close side panel"><X :size="18" /></button></div>
    </header>
    <div class="side-search"><Search :size="17" /><input ref="searchInput" v-model="search" aria-label="Search clips" placeholder="Search clipboard history…" :disabled="!ready" /><button v-if="search" class="icon-button" @click="search = ''" aria-label="Clear search"><X :size="14" /></button></div>
    <div class="side-tabs" role="tablist" aria-label="History view"><button role="tab" :aria-selected="!pinned" :class="{ active: !pinned }" @click="pinned = false">Recent</button><button role="tab" :aria-selected="pinned" :class="{ active: pinned }" @click="pinned = true"><Pin :size="13" />Pinned</button><span>{{ total }} {{ total === 1 ? 'clip' : 'clips' }}</span></div>
    <div v-if="message" class="side-error" role="alert"><span>{{ message }}</span><button class="icon-button" @click="message = ''" aria-label="Dismiss error"><X :size="14" /></button></div>
    <section ref="historyList" class="side-list" aria-label="Clipboard history" @scroll="scrolled">
      <div v-if="!ready && !message" class="side-empty"><LoaderCircle :size="24" /><p>Loading history…</p></div>
      <div v-else-if="!items.length" class="side-empty"><Clipboard :size="28" /><h2>{{ search ? 'No matching clips' : pinned ? 'No pinned clips yet' : 'Your clipboard is ready' }}</h2><p>{{ search ? 'Try a different search.' : pinned ? 'Pin clips you use often.' : 'Copy something to find it here.' }}</p><button class="secondary-button" @click="openMain">Open main panel</button></div>
      <article v-for="item in items" :key="item.id" :id="`side-clip-${item.id}`" class="side-clip" :class="{ selected: selectedId === item.id }" :aria-current="selectedId === item.id ? 'true' : undefined" @contextmenu.prevent="showMenu($event, item)">
        <div class="side-card-top"><component :is="icon(item)" :size="15" /><span>{{ item.sourceName }}</span><time>{{ formatDate(item) }}</time><button class="side-pin icon-button" :class="{ pinned: item.pinned }" @click.stop="pin(item)" :aria-label="item.pinned ? 'Unpin clip' : 'Pin clip'" :disabled="busy"><Pin :size="14" :fill="item.pinned ? 'currentColor' : 'none'" /></button><button class="icon-button" @click.stop="showMenu($event, item)" aria-label="More clip actions" :disabled="busy"><MoreHorizontal :size="16" /></button></div>
        <button class="side-copy" :aria-label="`Copy clip: ${item.preview || item.kind}`" @focus="selectClip(item)" @click="copy(item)" :disabled="busy || (!adapter.desktop && item.kind === 'files')">
          <ImagePreview v-if="item.imageHash" :hash="item.imageHash" thumbnail /><p v-else class="side-text" :class="{ files: item.kind === 'files' }">{{ item.kind === 'files' ? item.files.slice(0, 3).map(file => `${file.name} · ${fileSizeLabel(file)}`).join('\n') : item.preview || 'Empty text' }}</p>
          <span class="side-card-kind"><span>{{ item.kind === 'files' ? `${item.files.length} files & folders` : item.kind === 'image' ? 'Image' : 'Text' }}<span v-if="item.kind !== 'text'" class="clip-size" title="Saved PNG size or file sizes recorded when copied. Folder contents are not measured."> · {{ blockSizeLabel(item) }}</span></span><span v-if="selectedId === item.id" class="side-copy-hint"><Copy :size="12" />Enter to copy</span></span>
        </button>
      </article>
      <button v-if="hasMore" ref="loadMoreButton" class="load-more" :class="{ selected: loadMoreSelected }" :aria-current="loadMoreSelected ? 'true' : undefined" :aria-busy="loadingMore" @focus="selectLoadMore" @click="loadMore" :disabled="busy || loadingMore">Load more clips</button>
    </section>
    <FileTransferProgress v-if="transfers.progress.value" :progress="transfers.progress.value" @cancel="cancelTransfer" />
    <footer class="side-footer"><span><kbd>↵</kbd> {{ loadMoreSelected ? 'Load more' : 'Copy' }}</span><span><kbd>{{ modifier }} ↵</kbd> Plain text</span><LoaderCircle v-if="busy || loadingMore" :size="14" /><span v-else class="side-capture">{{ preferences.paused ? 'Capture paused' : '↑ ↓ Browse' }}</span></footer>
    <div v-if="menu" ref="menuElement" class="clip-context-menu" role="menu" aria-label="Clip actions" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }" @contextmenu.prevent>
      <button role="menuitem" @click="menuAction(item => copy(item))" :disabled="busy || (!adapter.desktop && menu.item.kind === 'files')"><Copy :size="16" />Copy<kbd>↵</kbd></button>
      <button v-if="menu.item.textHash" role="menuitem" @click="menuAction(item => copy(item, true))" :disabled="busy"><FileText :size="16" />Copy plain text<kbd>{{ modifier }} ↵</kbd></button>
      <div class="menu-divider" role="separator"></div>
      <button role="menuitem" @click="menuAction(pin)" :disabled="busy"><Pin :size="16" />{{ menu.item.pinned ? 'Unpin' : 'Pin' }}</button>
    </div>
  </main>
</template>
