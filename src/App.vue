<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { Clipboard, Search, Pin, FileText, Image, Files, Settings2, Plus, ArrowLeft, ArrowUpRight, ArrowDownToLine, ArrowUpFromLine, Copy, Check, Pause, Play, X, ChevronDown, ChevronRight, Trash2, Monitor, Shield, CircleHelp, Command, MoreHorizontal, LockKeyhole, Folder, Keyboard, CheckCircle2, PanelRightOpen } from 'lucide-vue-next';
import { adapter } from './adapters';
import { bytesText, MAX_ITEM_BYTES } from './domain/history';
import { defaults, type Block, type Capture, type Settings, type Stats } from './domain/types';
import { blockSizeLabel, fileSizeLabel, formatBytes } from './domain/format';
import ImagePreview from './components/ImagePreview.vue';
import ShortcutEditor from './components/ShortcutEditor.vue';
import StartupPreference from './components/StartupPreference.vue';
import LanDevices from './components/LanDevices.vue';
import { lan } from './adapters/lan';
import type { LanStatus } from './domain/lan';
import { useFileTransfers, type FileStatus } from './adapters/transfers';
import FileTransferProgress from './components/FileTransferProgress.vue';
const transfers = useFileTransfers();
const fileStatus = ref<FileStatus>();

const items = ref<Block[]>([]); const total = ref(0); const stats = ref<Stats>({ total: 0, pinned: 0, text: 0, image: 0, files: 0, bytes: 0, sources: [] });
const preferences = ref<Settings>({ ...defaults, excludedApps: [] }); const draft = ref<Settings>({ ...defaults, excludedApps: [] });
const ready = ref(false); const fatal = ref(''); const search = ref(''); const source = ref(''); const type = ref(''); const view = ref('all');
const selectedId = ref(''); const selectedText = ref(''); const detailLoading = ref(false); const busy = ref(false); const captureStatus = ref('');
const modal = ref<'settings' | 'new' | 'clear' | 'delete' | 'shared-delete' | null>(null); const newText = ref(''); const toast = ref(''); const toastError = ref(false);
const page = ref<'clips' | 'devices'>('clips'); const devicesVisited = ref(false); const mainHeading = ref<HTMLElement>();
const lanStatus = ref<LanStatus>();
const settingsError = ref(''); const shortcutRecording = ref(false);
const startupChange = ref<boolean>(); const startupLoading = ref(false);
watch(() => draft.value.shortcut, () => { settingsError.value = ''; });
const importInput = ref<HTMLInputElement>(); const imageInput = ref<HTMLInputElement>(); const backgroundInput = ref<HTMLInputElement>(); const searchInput = ref<HTMLInputElement>();
const systemDark = ref(matchMedia('(prefers-color-scheme: dark)').matches); const selected = computed(() => items.value.find(item => item.id === selectedId.value));
const title = computed(() => view.value === 'pinned' ? 'Pinned clips' : type.value === 'text' ? 'Text clips' : type.value === 'image' ? 'Images' : type.value === 'files' ? 'Files & folders' : 'All clips');
const appearance = computed(() => modal.value === 'settings' ? draft.value : preferences.value);
const theme = computed(() => appearance.value.theme === 'system' ? (systemDark.value ? 'dark' : 'light') : appearance.value.theme);
const contextMenu = ref<{ item: Block; x: number; y: number } | null>(null);
const contextMenuElement = ref<HTMLElement>();
let contextMenuFocus: HTMLElement | null = null;
const activeFilters = computed(() => !!(search.value || source.value || type.value || view.value === 'pinned'));
let queryVersion = 0; let detailVersion = 0; let queryTimer: ReturnType<typeof setTimeout>; let toastTimer: ReturnType<typeof setTimeout>; let dispose: (() => void) | undefined;
const media = matchMedia('(prefers-color-scheme: dark)');
const modifier = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl';
let previousFocus: HTMLElement | null = null;
watch(modal, async (value, previous) => {
  if (value && !previous) previousFocus = document.activeElement as HTMLElement;
  if (value) closeContextMenu();
  if (value !== 'settings') shortcutRecording.value = false;
  await nextTick();
  if (value) (document.querySelector(value === 'new' ? '.modal textarea' : '.modal button') as HTMLElement | null)?.focus();
  else if (previousFocus?.isConnected && previousFocus.getClientRects().length) previousFocus.focus();
  else if (page.value === 'devices') mainHeading.value?.focus(); else searchInput.value?.focus();
});
const onTheme = (event: MediaQueryListEvent) => { systemDark.value = event.matches; };
const reload = () => window.location.reload();
function openDevices() { closeContextMenu(); devicesVisited.value = true; page.value = 'devices'; }
function openNewClip() { page.value = 'clips'; modal.value = 'new'; }
watch(page, async value => { await nextTick(); if (value === 'devices') mainHeading.value?.focus(); else searchInput.value?.focus(); });
function origin(block: Block) { if (!lanStatus.value || block.originDevice === lanStatus.value.deviceId) return ''; if (block.id === selectedId.value && fileStatus.value?.local) return 'This computer · recovered files'; const route = lanStatus.value.recovery?.routes.find(r => r.origin === block.originDevice); const peer = lanStatus.value.peers.find(p => p.id === (route?.source || block.originDevice)); return peer ? `${peer.name}${route ? ' · recovered files' : ''} · ${peer.address}` : 'Another device'; }
async function refreshLan() { if (adapter.desktop) { lanStatus.value = await lan.status(); if (selected.value?.files.length) await refreshFileStatus(selected.value); } }
function date(block: Block) { return new Date(block.capturedAt ?? block.observedAt).toLocaleString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }); }
function icon(kind: string) { return kind === 'image' ? Image : kind === 'files' ? Files : FileText; }
function notify(message: string, error = false) { toast.value = message; toastError.value = error; clearTimeout(toastTimer); toastTimer = setTimeout(() => toast.value = '', error ? 9000 : 3500); }
async function action(task: () => Promise<void>) {
  if (busy.value) return; busy.value = true;
  try { await task(); } catch (error) { notify(error instanceof Error ? error.message : String(error), true); } finally { busy.value = false; }
}
async function refresh(append = false) {
  const current = ++queryVersion;
  try {
    const result = await adapter.query({ text: search.value, source: source.value, kind: type.value, pinned: view.value === 'pinned', offset: append ? items.value.length : 0, limit: 50 });
    if (current !== queryVersion) return;
    items.value = append ? [...items.value, ...result.blocks] : result.blocks; total.value = result.total;
    if (contextMenu.value) {
      const item = items.value.find(item => item.id === contextMenu.value!.item.id);
      if (item) contextMenu.value.item = item; else closeContextMenu();
    }
    if (!items.value.some(item => item.id === selectedId.value)) selectedId.value = items.value[0]?.id ?? '';
    stats.value = await adapter.stats(); captureStatus.value = await adapter.status(); preferences.value = await adapter.settings();
  } catch (error) { notify(String(error), true); }
}
watch([search, source, type, view], () => { clearTimeout(queryTimer); queryTimer = setTimeout(() => { void refresh(); }, 100); });
watch(selected, async value => {
  const current = ++detailVersion; selectedText.value = ''; detailLoading.value = true;
  try {
    if (value?.textHash) { const bytes = await adapter.payload(value.textHash); if (current === detailVersion) selectedText.value = bytesText(bytes); }
  } catch (error) { notify(String(error), true); } finally { if (current === detailVersion) detailLoading.value = false; }
});
watch(theme, value => { document.documentElement.dataset.theme = value; }, { immediate: true });
function navigate(nextView = 'all', nextType = '', nextSource = '') { page.value = 'clips'; view.value = nextView; type.value = nextType; source.value = nextSource; }
function reset() { search.value = ''; navigate(); }
async function changePin(item: Block) { await action(async () => { await adapter.update(item.id, !item.pinned, item.localOnly); await refresh(); notify(item.pinned ? 'Clip unpinned' : 'Clip pinned'); }); }
async function changeLocal(item: Block) { await action(async () => { await adapter.update(item.id, item.pinned, !item.localOnly); await refresh(); notify(item.localOnly ? 'Clip eligible for LAN sharing' : 'Clip kept local'); }); }
async function copy(item: Block, plain = false, paths = false) { await action(async () => { try { await transfers.copy(item, plain, paths); } finally { if (item.files.length) await refreshFileStatus(item); } notify(paths ? 'Paths copied' : plain ? 'Plain text copied · paste in your destination app' : 'Copied · paste in your destination app'); }); }
let fileStatusVersion = 0;
async function refreshFileStatus(item?: Block) {
  if (item && item.id !== selected.value?.id) return;
  const current = ++fileStatusVersion; fileStatus.value = undefined;
  if (!adapter.desktop || !item?.files.length) return;
  try { const status = await transfers.status(item.id); if (current === fileStatusVersion) fileStatus.value = status; } catch { /* Copy/Download report actionable errors. */ }
}
watch(selected, item => { void refreshFileStatus(item); });
async function download(item: Block) { await action(async () => { const result = await transfers.download(item); if (result) notify(`Saved to ${result.directory}`); }); }
async function cancelTransfer() { try { await transfers.cancel(); } catch (error) { notify(String(error), true); } }
function showSettings() { settingsError.value = ''; shortcutRecording.value = false; startupChange.value = undefined; startupLoading.value = adapter.desktop; draft.value = { ...preferences.value, excludedApps: [...preferences.value.excludedApps] }; modal.value = 'settings'; }
async function saveSettings() {
  if (shortcutRecording.value || startupLoading.value) return;
  settingsError.value = '';
  await action(async () => {
    try { await adapter.saveSettings(draft.value, startupChange.value); }
    catch (error) { settingsError.value = error instanceof Error ? error.message : String(error); return; }
    preferences.value = await adapter.settings(); modal.value = null; await refresh(); notify('Preferences saved');
  });
}
async function exportArchive() { await action(async () => {
  toast.value = '';
  const result = await adapter.exportArchive();
  if (result === 'exported') notify('History exported');
  else if (result === 'download-started') notify('History download started');
}); }
async function pause() { await action(async () => { await adapter.saveSettings({ ...preferences.value, paused: !preferences.value.paused }); preferences.value = await adapter.settings(); notify(preferences.value.paused ? 'Capture paused' : 'Capture resumed'); }); }
async function importArchive(file?: File) { await action(async () => { const result = await adapter.importArchive(file); if (result) { await refresh(); notify(`${result.added} added · ${result.existing} already saved`); } }); }
async function onArchive(event: Event) { const input = event.target as HTMLInputElement; if (input.files?.[0]) await importArchive(input.files[0]); input.value = ''; }
function requestImport() { if (adapter.desktop) void importArchive(); else importInput.value?.click(); }
async function addText() { await action(async () => {
  if (!newText.value) return; const existing = new Set(items.value.map(item => item.id));
  await adapter.capture({ text: newText.value, sourceId: 'superclipboard', sourceName: 'SuperClipboard', attribution: 'confirmed', provenance: 'manual' });
  reset(); await refresh(); const added = items.value.find(item => !existing.has(item.id));
  if (!added) throw new Error('Clip was not saved. Check capture pause and app exclusions.');
  selectedId.value = added.id; newText.value = ''; modal.value = null; notify('Text saved');
}); }
async function imageBytes(file: File): Promise<number[]> {
  if (file.size > MAX_ITEM_BYTES) throw new Error('Image exceeds the 32 MB capture limit.');
  const bitmap = await createImageBitmap(file); if (bitmap.width * bitmap.height > 50_000_000) { bitmap.close(); throw new Error('Image dimensions exceed the 50 megapixel limit.'); }
  const canvas = document.createElement('canvas'); canvas.width = bitmap.width; canvas.height = bitmap.height;
  canvas.getContext('2d')!.drawImage(bitmap, 0, 0); bitmap.close();
  const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob(value => value ? resolve(value) : reject(new Error('Image encoding failed.')), 'image/png'));
  if (blob.size > MAX_ITEM_BYTES) throw new Error('Encoded image exceeds the 32 MB capture limit.');
  return Array.from(new Uint8Array(await blob.arrayBuffer()));
}
async function addImage(event: Event) {
  const input = event.target as HTMLInputElement; const file = input.files?.[0];
  if (file) await action(async () => { const existing = new Set(items.value.map(item => item.id)); await adapter.capture({ image: await imageBytes(file), sourceId: 'superclipboard', sourceName: 'SuperClipboard', attribution: 'confirmed', provenance: 'manual' }); reset(); await refresh(); const added = items.value.find(item => !existing.has(item.id)); if (!added) throw new Error('Image was not saved. Check capture preferences.'); selectedId.value = added.id; notify('Image saved'); });
  input.value = '';
}
async function paste(event: ClipboardEvent) {
  if (!ready.value || preferences.value.paused || modal.value || page.value === 'devices' || ['INPUT','TEXTAREA'].includes((event.target as HTMLElement)?.tagName)) return;
  const clipboard = event.clipboardData; if (!clipboard) return;
  event.preventDefault();
  await action(async () => {
    const image = [...clipboard.items].find(item => item.type.startsWith('image/'))?.getAsFile();
    const text = clipboard.getData('text/plain');
    if (!image && !text) { notify('This paste contains no supported text or image.', true); return; }
    await adapter.capture({ text: text || undefined, image: image ? await imageBytes(image) : undefined, sourceId: 'unknown', sourceName: 'Unknown', attribution: 'unknown', provenance: 'manual' }); await refresh(); notify('Clipboard content saved');
  });
}
async function readClipboard() { await action(async () => {
  if (adapter.desktop) { const { invoke } = await import('@tauri-apps/api/core'); await invoke('capture_now'); }
  else {
    const capture: Capture = { sourceId: 'unknown', sourceName: 'Unknown', attribution: 'unknown', provenance: 'manual' };
    if (navigator.clipboard.read) {
      const content = await navigator.clipboard.read();
      for (const item of content) {
        if (item.types.includes('text/plain')) capture.text = await (await item.getType('text/plain')).text();
        if (item.types.includes('image/png')) capture.image = Array.from(new Uint8Array(await (await item.getType('image/png')).arrayBuffer()));
      }
    } else capture.text = await navigator.clipboard.readText();
    if (!capture.text && !capture.image) throw new Error('The clipboard contains no supported text or image.');
    await adapter.capture(capture);
  }
  await refresh(); notify('Clipboard content saved');
}); }
async function background(event: Event) {
  const input = event.target as HTMLInputElement; const file = input.files?.[0];
  if (file) await action(async () => {
    if (file.size > 10 * 1024 * 1024) throw new Error('Choose a background smaller than 10 MB.');
    const image = await createImageBitmap(file); const scale = Math.min(1, 1920 / Math.max(image.width, image.height));
    const canvas = document.createElement('canvas'); canvas.width = Math.max(1, Math.round(image.width*scale)); canvas.height = Math.max(1, Math.round(image.height*scale)); canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height); image.close();
    draft.value.background = canvas.toDataURL('image/jpeg', 0.85);
  }); input.value = '';
}
async function deleteShared() { if (selected.value) await action(async () => { await lan.deleteShared(selected.value!.id); modal.value = null; await refresh(); notify('Clip deleted here · paired devices receive deletion on their next sync'); }); }
async function deleteSelected() { if (selected.value) await action(async () => { await adapter.remove(selected.value!.id); modal.value = null; await refresh(); notify('Clip deleted'); }); }
async function clearHistory() { await action(async () => { await adapter.clear(); modal.value = null; await refresh(); notify('Unpinned history cleared'); }); }
function closeContextMenu(restoreFocus = false) {
  if (!contextMenu.value) return;
  contextMenu.value = null;
  if (restoreFocus) contextMenuFocus?.focus();
  contextMenuFocus = null;
}
async function showContextMenu(event: MouseEvent | KeyboardEvent, item: Block) {
  if (modal.value) return;
  selectedId.value = item.id;
  const card = document.getElementById(`clip-${item.id}`);
  contextMenuFocus = card;
  const bounds = card?.getBoundingClientRect();
  contextMenu.value = { item, x: event instanceof MouseEvent ? event.clientX : (bounds?.left ?? 8) + 16, y: event instanceof MouseEvent ? event.clientY : (bounds?.top ?? 8) + 32 };
  await nextTick();
  if (!contextMenu.value || !contextMenuElement.value) return;
  const menu = contextMenuElement.value.getBoundingClientRect();
  contextMenu.value.x = Math.max(8, Math.min(contextMenu.value.x, window.innerWidth - menu.width - 8));
  contextMenu.value.y = Math.max(8, Math.min(contextMenu.value.y, window.innerHeight - menu.height - 8));
  contextMenuElement.value.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
}
function menuAction(task: (item: Block) => void | Promise<void>) {
  const item = contextMenu.value?.item;
  closeContextMenu(true);
  if (item) void task(item);
}
function dismissContextMenu(event: PointerEvent) {
  if (!contextMenuElement.value?.contains(event.target as Node)) closeContextMenu();
}
function dismissContextMenuOnResize() { closeContextMenu(); }
function keydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (contextMenu.value) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey) {
      event.preventDefault();
      if (contextMenu.value.item.textHash) menuAction(item => copy(item, true));
      return;
    }
    if (event.key === 'Escape') { event.preventDefault(); closeContextMenu(true); return; }
    if (event.key === 'Tab') { closeContextMenu(true); return; }
    const buttons = [...(contextMenuElement.value?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
    if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
      event.preventDefault();
      const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
      const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
      buttons[next]?.focus();
    }
    return;
  }
  const card = (event.target as HTMLElement)?.closest<HTMLElement>('.clip-card');
  if (!modal.value && card && (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10'))) {
    const item = items.value.find(item => `clip-${item.id}` === card.id);
    if (item) { event.preventDefault(); void showContextMenu(event, item); }
    return;
  }
  const editing = ['INPUT','TEXTAREA','SELECT'].includes((event.target as HTMLElement)?.tagName);
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') { event.preventDefault(); page.value = 'clips'; nextTick(() => searchInput.value?.focus()); return; }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'n') { event.preventDefault(); if (!preferences.value.paused) openNewClip(); return; }
  if ((event.ctrlKey || event.metaKey) && event.key === ',') { event.preventDefault(); showSettings(); return; }
  if (event.key === 'Escape') { if (transfers.progress.value) { event.preventDefault(); void cancelTransfer(); } else if (modal.value) modal.value = null; else if (page.value === 'devices') page.value = 'clips'; else if (search.value) search.value = ''; else void adapter.hide(); return; }
  if (event.key === 'Tab' && modal.value) {
    const controls = [...document.querySelectorAll<HTMLElement>('.modal button:not(:disabled), .modal input, .modal select, .modal textarea')].filter(element => element.offsetParent !== null);
    const first = controls[0]; const last = controls.at(-1);
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
    return;
  }
  if (modal.value || page.value === 'devices') return;
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    if (editing && event.target !== searchInput.value) return;
    event.preventDefault(); const index = items.value.findIndex(item => item.id === selectedId.value); const next = Math.max(0, Math.min(items.value.length - 1, index + (event.key === 'ArrowDown' ? 1 : -1)));
    selectedId.value = items.value[next]?.id ?? ''; nextTick(() => document.getElementById(`clip-${selectedId.value}`)?.scrollIntoView({ block: 'nearest' }));
  }
  const control = (event.target as HTMLElement)?.closest('button, a, [contenteditable="true"]');
  if (event.key === 'Enter' && !event.altKey && !event.shiftKey && !control && (!editing || event.target === searchInput.value) && selected.value) {
    event.preventDefault();
    const plain = event.ctrlKey || event.metaKey;
    if (!plain || selected.value.textHash) void copy(selected.value, plain);
  }
}
onMounted(async () => {
  media.addEventListener('change', onTheme); document.addEventListener('keydown', keydown); document.addEventListener('paste', paste); document.addEventListener('pointerdown', dismissContextMenu); window.addEventListener('resize', dismissContextMenuOnResize);
  try {
    await adapter.init(); preferences.value = await adapter.settings(); ready.value = true; dispose = await adapter.onChange(() => { void refresh(); }); await refresh();
    if (adapter.desktop) {
      await refreshLan().catch(error => notify(String(error), true));
      const { listen } = await import('@tauri-apps/api/event'); const opened = await listen('panel-opened', () => { void refresh(); void refreshLan().catch(error => notify(String(error), true)); if (page.value === 'devices') mainHeading.value?.focus(); else searchInput.value?.focus(); }); const changed = dispose; const lanChanged = await listen('lan-changed', () => { void refreshLan().catch(error => notify(String(error), true)); });
      dispose = () => { changed?.(); opened(); lanChanged(); }; nextTick(() => searchInput.value?.focus());
    }
  }
  catch (error) { fatal.value = error instanceof Error ? error.message : String(error); }
});
onUnmounted(() => { dispose?.(); media.removeEventListener('change', onTheme); document.removeEventListener('keydown', keydown); document.removeEventListener('paste', paste); document.removeEventListener('pointerdown', dismissContextMenu); window.removeEventListener('resize', dismissContextMenuOnResize); clearTimeout(queryTimer); clearTimeout(toastTimer); });
</script>

<style src="./main-panel.css"></style>

<style scoped>
.settings-error{color:var(--error);font-size:14px;line-height:1.6;overflow-wrap:anywhere;margin:16px 0 0}
.card-bottom{flex-wrap:wrap;row-gap:5px}
.card-bottom>.clip-size{white-space:nowrap}
</style>

<template>
  <div class="workspace" :class="{ 'has-background': !!appearance.background }" :style="appearance.background.startsWith('data:image/') ? { '--background-image': `url(${appearance.background})` } : {}">
    <aside class="sidebar">
      <div class="brand"><div class="brand-mark"><Clipboard :size="22" :stroke-width="1.8" /></div><span>SuperClipboard<small>Your copies, kept close.</small></span></div>
      <button class="new-button" @click="openNewClip" :disabled="!ready || preferences.paused"><Plus :size="17" /> New clip <span>{{ modifier }} N</span></button>
      <p class="section-label">LIBRARY</p>
      <nav aria-label="Clipboard library">
        <button :class="{ active: page === 'clips' && view === 'all' && !type && !source }" @click="navigate()"><Clipboard :size="17" />All clips<span class="nav-count">{{ stats.total }}</span></button>
        <button :class="{ active: page === 'clips' && view === 'pinned' }" @click="navigate('pinned')"><Pin :size="17" />Pinned<span class="nav-count">{{ stats.pinned }}</span></button>
      </nav>
      <p class="section-label type-label">CONTENT</p>
      <nav aria-label="Content types">
        <button v-for="entry in [{ value: 'text', label: 'Text', count: stats.text }, { value: 'image', label: 'Images', count: stats.image }, { value: 'files', label: 'Files & folders', count: stats.files }]" :key="entry.value" :class="{ active: page === 'clips' && type === entry.value }" @click="navigate('all', entry.value)"><component :is="icon(entry.value)" :size="17" />{{ entry.label }}<span class="nav-count">{{ entry.count }}</span></button>
      </nav>
      <p class="section-label type-label">COPIED FROM <CircleHelp :size="13" title="Source app is recorded when the platform can identify it." /></p>
      <nav class="source-nav" aria-label="Source apps">
        <button v-for="app in stats.sources" :key="app.id" :class="{ active: page === 'clips' && source === app.id }" @click="navigate('all', '', app.id)"><span class="app-monogram">{{ app.name === 'Unknown' ? '?' : app.name[0]?.toUpperCase() }}</span><span class="source-name">{{ app.name }}</span><span class="nav-count">{{ app.count }}</span></button>
        <p v-if="!stats.sources.length" class="sidebar-note">Apps appear as you copy.</p>
      </nav>
      <div class="sidebar-bottom">
        <div class="local-note"><Shield :size="17" /><div>Stored on this device<small>{{ formatBytes(stats.bytes) }} of saved content</small></div></div>
        <button class="settings-button" @click="showSettings()" :disabled="!ready"><Settings2 :size="17" />Preferences<span>{{ modifier }} ,</span></button>
      </div>
    </aside>

    <main class="main-area" aria-label="Main panel">
      <header class="topbar">
        <div><span class="eyebrow">{{ page === 'devices' ? 'YOUR DEVICES' : 'YOUR CLIPBOARD' }}</span><h1 ref="mainHeading" tabindex="-1">{{ page === 'devices' ? 'Devices & sync' : title }}<span v-if="page === 'clips'">{{ total }}</span></h1></div>
        <div v-if="page === 'clips'" class="topbar-actions">
          <button class="secondary-button devices-button" @click="openDevices" :disabled="!ready" aria-label="Devices & sync"><Monitor :size="17" />Devices & sync</button>
          <span class="action-divider"></span><button class="icon-button" title="Import history" aria-label="Import history" @click="requestImport" :disabled="busy || !ready"><ArrowDownToLine :size="19" /></button><button class="icon-button" title="Export history" aria-label="Export history" @click="exportArchive" :disabled="busy || !ready"><ArrowUpFromLine :size="19" /></button><button v-if="adapter.desktop" class="icon-button" title="Open side panel" aria-label="Open side panel" @click="action(async () => { await adapter.openSide(); })" :disabled="busy || !ready"><PanelRightOpen :size="19" /></button><span class="action-divider"></span><button class="read-button" @click="readClipboard" :disabled="busy || !ready || preferences.paused"><Plus :size="16" />Read clipboard</button>
        </div>
        <button v-else class="secondary-button" @click="page = 'clips'"><ArrowLeft :size="17" />Back to clips</button>
      </header>
      <section v-if="devicesVisited" v-show="page === 'devices'" class="devices-panel" aria-label="Devices & sync"><LanDevices :desktop="adapter.desktop" /></section>
      <div v-show="page === 'clips'" class="history-panel">
      <div class="search-toolbar"><div class="search-field"><Search :size="18" /><input ref="searchInput" v-model="search" aria-label="Search clips" placeholder="Search anything you copied…" :disabled="!ready" /><button v-if="search" class="icon-button" aria-label="Clear search" @click="search = ''"><X :size="14" /></button><kbd v-else>{{ modifier }} K</kbd></div><label class="filter-select"><span class="sr-only">Filter by source app</span><select v-model="source" aria-label="Filter by source app"><option value="">All apps</option><option v-for="app in stats.sources" :key="app.id" :value="app.id">{{ app.name }}</option></select><ChevronDown :size="14" /></label></div>
      <div v-if="activeFilters" class="filter-chips"><span v-if="search">“{{ search }}”</span><span v-if="source">{{ stats.sources.find(app => app.id === source)?.name }}</span><span v-if="type">{{ type }}</span><span v-if="view === 'pinned'">Pinned</span><button @click="reset">Clear filters <X :size="12" /></button></div>
      <div v-if="fatal" class="empty-state"><Shield :size="32" /><h2>History could not be opened</h2><p>{{ fatal }}</p><button class="primary-button" @click="reload">Try again</button></div>
      <div v-else-if="!ready" class="empty-state"><Clipboard :size="32" /><h2>Opening your clipboard…</h2></div>
      <div v-else-if="!items.length" class="empty-state"><div class="empty-illustration"><Clipboard :size="42" :stroke-width="1.3" /><span><Plus :size="15" /></span></div><h2>{{ activeFilters ? 'No matching clips' : 'A place for everything you copy' }}</h2><p>{{ activeFilters ? 'Try a different search or clear your filters.' : adapter.desktop ? 'Copy text, an image, or files. They will appear here, ready when you need them.' : 'Paste here, read your clipboard, or create a clip to get started.' }}</p><button v-if="activeFilters" class="primary-button" @click="reset">Clear filters</button><button v-else class="primary-button" @click="openNewClip" :disabled="preferences.paused"><Plus :size="16" />Create your first clip</button><small v-if="!adapter.desktop">Browser edition · clipboard access requires your action</small></div>
      <div v-else class="content-panes">
        <section class="clip-list" @scroll="closeContextMenu()" aria-label="Clipboard blocks"><div class="list-heading"><span>{{ search ? 'SEARCH RESULTS' : 'RECENTLY COPIED' }}</span><span>Newest first</span></div>
          <article v-for="item in items" :key="item.id" :id="`clip-${item.id}`" class="clip-card" :class="{ selected: item.id === selectedId }" @click="selectedId = item.id" @contextmenu.prevent="showContextMenu($event, item)" @keydown.enter.self="selectedId = item.id" tabindex="0" :aria-label="`${item.sourceName}: ${item.preview.slice(0,70)}`" :aria-current="item.id === selectedId ? 'true' : undefined">
            <div class="card-top"><span class="content-icon" :class="item.kind"><component :is="icon(item.kind)" :size="15" /></span><span>{{ item.sourceName }}</span><span v-if="item.attribution === 'inferred'" title="Source inferred">~</span><time>{{ date(item) }}</time><button class="card-pin" :class="{ pinned: item.pinned }" :aria-label="item.pinned ? 'Unpin clip' : 'Pin clip'" @click.stop="changePin(item)"><Pin :size="14" :fill="item.pinned ? 'currentColor' : 'none'" /></button></div>
            <ImagePreview v-if="item.imageHash" :hash="item.imageHash" thumbnail /><p v-else class="card-preview" :class="{ 'file-preview': item.kind === 'files' }">{{ item.preview || 'Empty text' }}</p>
            <div class="card-bottom"><span>{{ item.kind === 'files' ? `${item.files.length} item${item.files.length === 1 ? '' : 's'}` : item.kind === 'image' ? 'Image' : 'Text' }}</span><span v-if="item.kind !== 'text'" class="clip-size" title="Saved PNG size or file sizes recorded when copied. Folder contents are not measured.">{{ blockSizeLabel(item) }}</span><span v-if="origin(item)" :title="origin(item)">{{ origin(item) }}</span><span v-if="item.localOnly"><LockKeyhole :size="10" />Local only</span><span v-if="item.provenance === 'startup'">Observed at startup</span><span class="selected-label" v-if="item.id === selectedId">Selected <ChevronRight :size="12" /></span></div>
          </article><button v-if="items.length < total" class="load-more" @click="refresh(true)">Load more clips</button>
        </section>
        <section v-if="selected" class="detail-panel" aria-label="Clip preview"><div class="detail-header"><span>PREVIEW</span><div><button class="icon-button" :title="selected.pinned ? 'Unpin' : 'Pin'" :aria-label="selected.pinned ? 'Unpin selected clip' : 'Pin selected clip'" @click="changePin(selected)"><Pin :size="17" :fill="selected.pinned ? 'currentColor' : 'none'" /></button><button class="icon-button" title="Delete clip" aria-label="Delete selected clip" @click="modal = 'delete'"><Trash2 :size="17" /></button></div></div>
          <div class="detail-title"><div class="detail-type-icon"><component :is="icon(selected.kind)" :size="23" :stroke-width="1.5" /></div><div><h2>{{ selected.kind === 'text' ? 'Text clip' : selected.kind === 'image' ? 'Image clip' : 'Files & folders' }}</h2><p>{{ selected.sourceName }}<span>·</span>{{ date(selected) }}</p></div></div>
          <div class="detail-content"><ImagePreview v-if="selected.imageHash" :hash="selected.imageHash" /><div v-if="selected.files.length" class="file-list"><div v-for="file in selected.files" :key="file.path" class="file-item"><Folder v-if="file.directory" :size="22" /><FileText v-else :size="22" /><div><strong>{{ file.name }}</strong><code>{{ file.path }}</code><small>{{ fileSizeLabel(file) }}</small></div></div><p class="inline-note">File references point to the original location. Files are not embedded in history archives.</p></div><pre v-if="selected.textHash" class="text-preview">{{ detailLoading ? 'Loading full text…' : selectedText }}</pre></div>
          <div v-if="origin(selected)" class="inline-note">From {{ origin(selected) }}<span v-if="selected.files.length"> · {{ fileStatus?.message || 'Copy downloads files to the local cache. Download saves a separate copy.' }}</span></div>
          <div class="detail-meta"><div v-if="selected.imageHash"><span>Image size</span><strong>{{ selected.imageSize == null ? 'Size unavailable' : formatBytes(selected.imageSize) }}</strong></div><div><span>Captured</span><strong>{{ selected.provenance === 'startup' ? 'Original time unknown · startup observation' : date(selected) }}</strong></div><div><span>Source app</span><strong>{{ selected.sourceName }}<small v-if="selected.attribution !== 'confirmed'">{{ selected.attribution === 'unknown' ? ' · unavailable' : ' · inferred' }}</small></strong></div><div><span>Sharing</span><button class="meta-button" @click="changeLocal(selected)">{{ selected.localOnly ? 'Local only' : 'Eligible for LAN sharing' }}<ChevronDown :size="12" /></button></div></div>
          <div class="detail-actions"><button class="primary-button" @click="copy(selected)" :disabled="busy || (!adapter.desktop && selected.kind === 'files')"><Copy :size="16" />Copy {{ selected.kind === 'image' ? 'image' : selected.kind === 'files' ? 'files' : 'clip' }}<kbd>↵</kbd></button><button v-if="adapter.desktop && selected.files.length && origin(selected)" class="secondary-button" @click="download(selected)" :disabled="busy"><ArrowDownToLine :size="16" />Download</button><button v-if="selected.textHash" class="secondary-button" @click="copy(selected, true)" :disabled="busy" :aria-keyshortcuts="modifier === '⌘' ? 'Meta+Enter' : 'Control+Enter'">Copy plain text<kbd>{{ modifier }} ↵</kbd></button><button v-if="selected.files.length" class="secondary-button" @click="copy(selected, false, true)" :disabled="busy">Copy paths</button><button v-if="adapter.desktop && lanStatus?.config.enabled && !selected.localOnly" class="secondary-button danger-text" @click="modal = 'shared-delete'" :disabled="busy">Delete on paired devices</button><p>Then paste in the app you need.</p></div>
        </section>
      </div>
      </div>
      <FileTransferProgress v-if="transfers.progress.value" :progress="transfers.progress.value" @cancel="cancelTransfer" />
      <footer class="statusbar"><button @click="pause" :disabled="!ready || busy" :aria-label="preferences.paused ? 'Resume capture' : 'Pause capture'"><span class="status-dot" :class="{ paused: preferences.paused }"></span>{{ preferences.paused ? 'Capture paused' : adapter.desktop ? 'Capture running' : 'Ready to capture' }}<Play v-if="preferences.paused" :size="12" /><Pause v-else :size="12" /></button><span class="status-detail" :title="captureStatus">{{ captureStatus }}</span><span v-if="page === 'clips'"><Keyboard :size="13" />↑ ↓ to browse<span class="footer-separator">·</span>↵ to copy</span><span v-else>Pair once · Sync automatically</span></footer>
    </main>
    <input ref="importInput" class="hidden-input" type="file" accept=".scclip" @change="onArchive" /><input ref="imageInput" class="hidden-input" type="file" accept="image/png,image/jpeg,image/webp,image/gif" @change="addImage" /><input ref="backgroundInput" class="hidden-input" type="file" accept="image/*" @change="background" />
    <div v-if="contextMenu" ref="contextMenuElement" class="clip-context-menu" role="menu" aria-label="Clip actions" :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }" @contextmenu.prevent>
      <button role="menuitem" :disabled="busy || (!adapter.desktop && contextMenu.item.kind === 'files')" @click="menuAction(item => copy(item))"><Copy :size="16" />Copy<kbd>↵</kbd></button>
      <button v-if="adapter.desktop && contextMenu.item.files.length && origin(contextMenu.item)" role="menuitem" :disabled="busy" @click="menuAction(download)"><ArrowDownToLine :size="16" />Download</button>
      <button v-if="contextMenu.item.textHash" role="menuitem" :disabled="busy" @click="menuAction(item => copy(item, true))"><FileText :size="16" />Copy plain text<kbd>{{ modifier }} ↵</kbd></button>
      <div class="menu-divider" role="separator"></div>
      <button role="menuitem" :disabled="busy" @click="menuAction(changePin)"><Pin :size="16" :fill="contextMenu.item.pinned ? 'currentColor' : 'none'" />{{ contextMenu.item.pinned ? 'Unpin' : 'Pin' }}</button>
      <button role="menuitem" :disabled="busy" class="danger-text" @click="menuAction(item => { selectedId = item.id; modal = 'delete'; })"><Trash2 :size="16" />Delete clip</button>
    </div>
    <Transition name="toast"><div v-if="toast" class="toast-message" :class="{ error: toastError }" :role="toastError ? 'alert' : 'status'"><Shield v-if="toastError" :size="17" /><CheckCircle2 v-else :size="17" />{{ toast }}<button @click="toast = ''" aria-label="Dismiss notification"><X :size="14" /></button></div></Transition>
    <div v-if="modal" class="modal-backdrop" @click.self="modal = null"><section class="modal" :class="{ 'settings-modal': modal === 'settings' }" role="dialog" aria-modal="true" :aria-label="modal === 'settings' ? 'Preferences' : modal === 'new' ? 'New clip' : 'Confirm deletion'"><header><div><span class="eyebrow">SUPERCLIPBOARD</span><h2>{{ modal === 'settings' ? 'Preferences' : modal === 'shared-delete' ? 'Delete on paired devices?' : modal === 'new' ? 'Create a clip' : modal === 'clear' ? 'Clear unpinned history?' : 'Delete this clip?' }}</h2></div><button class="icon-button" @click="modal = null" aria-label="Close dialog"><X :size="20" /></button></header>
      <template v-if="modal === 'new'"><p class="modal-description">Save a note, a command, or something you use often.</p><textarea v-model="newText" class="new-text" aria-label="Clip text" placeholder="Type or paste your text…" autofocus></textarea><footer class="modal-actions"><button class="secondary-button" @click="modal = null; imageInput?.click()"><Image :size="16" />Add image</button><button class="primary-button" :disabled="!newText || busy" @click="addText">Save clip</button></footer></template>
      <template v-else-if="modal === 'settings'"><div class="settings-scroll"><template v-if="adapter.desktop"><h3>System</h3><StartupPreference :disabled="busy" @change="startupChange = $event; settingsError = ''" @loading="startupLoading = $event" /><div class="settings-row"><div><strong>Global shortcut</strong><p>Opens the side panel. Save preferences to apply.</p></div><ShortcutEditor v-model="draft.shortcut" :disabled="busy" @recording="shortcutRecording = $event" /></div></template><h3>Appearance</h3><div class="settings-row"><div><strong>Theme</strong><p>Follow your system or choose a look.</p></div><div class="segmented"><button v-for="choice in ['system','light','dark'] as const" :key="choice" :class="{ active: draft.theme === choice }" @click="draft.theme = choice">{{ choice }}</button></div></div><div class="settings-row"><div><strong>Background image</strong><p>Resized locally to keep the panel light.</p></div><div class="button-group"><button class="secondary-button" @click="backgroundInput?.click()">Choose image</button><button v-if="draft.background" class="icon-button" @click="draft.background = ''" aria-label="Remove background"><X :size="16" /></button></div></div><h3>History</h3><div class="settings-row"><div><strong>Unpinned clip limit</strong><p>Pinned clips are always kept. Use 0 for unlimited.</p></div><input v-model.number="draft.retention" class="number-input" aria-label="Unpinned clip limit" type="number" min="0" max="100000" /></div><div class="settings-row"><div><strong>Exclude source apps</strong><p>Works when the source can be identified.</p></div><select v-model="draft.excludedApps" class="excluded-select" multiple aria-label="Excluded apps"><option v-for="app in stats.sources" :key="app.id" :value="app.id">{{ app.name }}</option></select></div><div class="settings-row"><div><strong>Clear unpinned history</strong><p>{{ stats.total - stats.pinned }} clips · pinned clips stay.</p></div><button class="secondary-button danger-text" @click="modal = 'clear'">Clear history</button></div><div class="privacy-card"><Shield :size="19" /><p>History is stored locally. LAN sharing is optional and limited to approved devices. Archives are unencrypted and can contain sensitive content.</p></div></div><p v-if="settingsError" class="settings-error" role="alert">{{ settingsError }}</p><footer class="modal-actions"><button class="secondary-button" @click="modal = null">Cancel</button><button class="primary-button" @click="saveSettings" :disabled="busy || shortcutRecording || startupLoading">Save preferences</button></footer></template>
      <template v-else><p class="modal-description">{{ modal === 'shared-delete' ? 'This removes the clip here and on paired devices when they next sync. Offline devices receive the deletion when they reconnect.' : modal === 'clear' ? 'This removes all unpinned clips from this device. Export first if you want to keep a copy.' : 'This removes the clip from this device. Copies retained on paired devices stay available.' }} This cannot be undone.</p><footer class="modal-actions"><button class="secondary-button" @click="modal = null">Cancel</button><button class="danger-button" @click="modal === 'shared-delete' ? deleteShared() : modal === 'clear' ? clearHistory() : deleteSelected()" :disabled="busy">{{ modal === 'shared-delete' ? 'Delete on paired devices' : modal === 'clear' ? 'Clear unpinned' : 'Delete clip' }}</button></footer></template>
    </section></div>
  </div>
</template>
