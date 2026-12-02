import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';
import type { Adapter, ImportResult } from '../domain/types';

function toBytes(value: ArrayBuffer | Uint8Array | number[]): Uint8Array {
  return value instanceof Uint8Array ? value : new Uint8Array(value);
}

export function desktopAdapter(): Adapter {
  return {
    desktop: true,
    async init() {},
    query: query => invoke('query_history', { query }),
    stats: () => invoke('history_stats'),
    capture: capture => invoke('capture_content', { capture }),
    async payload(hash) { return toBytes(await invoke<ArrayBuffer | number[]>('read_payload', { hash })); },
    async imagePreview(hash, maxWidth, maxHeight) {
      const value = await invoke<ArrayBuffer | number[] | undefined>('read_image_preview', { hash, maxWidth, maxHeight });
      if (value === undefined) return toBytes(await invoke<ArrayBuffer | number[]>('read_payload', { hash }));
      return toBytes(value);
    },
    update: (id, pinned, localOnly) => invoke('update_block', { id, pinned, localOnly }),
    remove: id => invoke('delete_block', { id }),
    clear: () => invoke('clear_unpinned'),
    settings: () => invoke('get_settings'),
    saveSettings: (settings, startAtLogin) => invoke('save_settings', { settings, ...(startAtLogin === undefined ? {} : { startAtLogin }) }),
    async exportArchive() {
      const path = await save({ defaultPath: `SuperClipboard-${new Date().toISOString().slice(0,10)}.scclip`, filters: [{ name: 'SuperClipboard history', extensions: ['scclip'] }] });
      if (!path) return 'cancelled';
      await invoke('export_archive', { path });
      return 'exported';
    },
    async importArchive() {
      const path = await open({ multiple: false, filters: [{ name: 'SuperClipboard history', extensions: ['scclip'] }] });
      if (!path || Array.isArray(path)) return null;
      return invoke<ImportResult>('import_archive', { path });
    },
    copy: (block, plain = false, path = false, job) => invoke('copy_block', { id: block.id, plain, path, ...(job ? { job } : {}) }),
    async onChange(callback) { return listen('history-changed', callback); },
    status: () => invoke('capture_status'),
    async hide() {
      await getCurrentWindow().hide();
      await invoke('panel_hidden').catch(() => {});
    },
    openMain: () => invoke('open_main_panel'),
    openSide: () => invoke('open_side_panel'),
  };
}
