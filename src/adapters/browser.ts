import wasm from 'sql.js/dist/sql-wasm.wasm?url';
import { History, initSqlJs, bytesText, MAX_ARCHIVE_BYTES } from '../domain/history';
import type { Adapter, Block, Capture, Settings } from '../domain/types';

function persisted(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open('superclipboard-v1', 1);
    request.onupgradeneeded = () => request.result.createObjectStore('database');
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(new Error('Browser storage is unavailable. History cannot be saved.'));
  });
}
async function load(db: IDBDatabase): Promise<Uint8Array | undefined> {
  return new Promise((resolve, reject) => {
    const request = db.transaction('database').objectStore('database').get('history');
    request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error);
  });
}
async function save(db: IDBDatabase, bytes: Uint8Array): Promise<void> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction('database', 'readwrite'); tx.objectStore('database').put(bytes, 'history');
    tx.oncomplete = () => resolve(); tx.onerror = () => reject(new Error('History could not be saved. Browser storage may be full.')); tx.onabort = () => reject(new Error('History write was cancelled.'));
  });
}
function mainPanel() { const url = new URL(location.href); url.searchParams.delete('panel'); location.assign(url); }
export function browserAdapter(): Adapter {
  const listeners = new Set<() => void>();
  let history: History;
  let storage: IDBDatabase;
  let SQL: Awaited<ReturnType<typeof initSqlJs>>;
  let queue = Promise.resolve();
  let channel: BroadcastChannel | undefined;
  let storageError = '';
  function enqueue<T>(action: () => Promise<T>): Promise<T> {
    const task = queue.then(action);
    queue = task.then(() => {}, () => {});
    return task;
  }
  async function reloadHistory() {
    const replacement = new History(SQL, await load(storage));
    const previous = history; history = replacement; previous.close();
  }
  async function mutate<T>(action: () => T | Promise<T>): Promise<T> {
    const before = history.snapshot();
    let value: T;
    try { value = await action(); await save(storage, history.snapshot()); }
    catch (error) { const replacement = new History(SQL, before); history.close(); history = replacement; throw error; }
    storageError = ''; listeners.forEach(callback => callback()); channel?.postMessage('changed');
    return value;
  }
  return {
    desktop: false,
    async init() {
      SQL = await initSqlJs({ locateFile: () => wasm }); storage = await persisted();
      if (!navigator.locks) throw new Error('This browser does not support safe history storage. Use a current browser.');
      await navigator.locks.request('superclipboard-history', async () => { history = new History(SQL, await load(storage)); await save(storage, history.snapshot()); });
      // Avoid a stale tab overwriting another tab's history. All writes use a Web Lock below.
      if ('BroadcastChannel' in window) {
        channel = new BroadcastChannel('superclipboard');
        channel.onmessage = () => {
          // Reload and mutations share the same local queue and cross-tab lock. Never
          // close a database while an asynchronous capture/import still uses it.
          void enqueue(() => navigator.locks.request('superclipboard-history', async () => {
            await reloadHistory(); storageError = ''; listeners.forEach(fn => fn());
          })).catch(error => { storageError = String(error); listeners.forEach(fn => fn()); });
        };
      }
    },
    async query(query) { return history.query(query); },
    async stats() { return history.stats(); },
    async capture(capture: Capture) { await locked(() => mutate(() => history.capture(capture))); },
    async payload(hash) { return history.payload(hash); },
    async update(id, pinned, localOnly) { await locked(() => mutate(() => history.update(id, pinned, localOnly))); },
    async remove(id) { await locked(() => mutate(() => history.remove(id))); },
    async clear() { await locked(() => mutate(() => history.clear())); },
    async settings() { return history.settings(); },
    async saveSettings(settings: Settings) { await locked(() => mutate(() => history.saveSettings(settings))); },
    async exportArchive() {
      const blob = new Blob([new Uint8Array(history.archive())], { type: 'application/vnd.superclipboard+sqlite3' });
      const url = URL.createObjectURL(blob); const link = document.createElement('a');
      link.href = url; link.download = `SuperClipboard-${new Date().toISOString().slice(0, 10)}.scclip`; link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      return 'download-started';
    },
    async importArchive(file?: File) {
      if (!file) return null;
      if (file.size > MAX_ARCHIVE_BYTES) throw new Error('Archive exceeds the 256 MB import limit.');
      const bytes = new Uint8Array(await file.arrayBuffer());
      return locked(() => mutate(() => history.importArchive(bytes)));
    },
    async copy(block: Block, plain = false, path = false) {
      if (path && block.files.length) { await navigator.clipboard.writeText(block.files.map(f => f.path).join('\n')); return; }
      if (block.kind === 'files' && !plain) throw new Error('A browser cannot publish filesystem references. Use Copy paths or the desktop app.');
      if (block.imageHash && !plain && typeof ClipboardItem !== 'undefined') {
        await navigator.clipboard.write([new ClipboardItem({ 'image/png': new Blob([new Uint8Array(history.payload(block.imageHash))], { type: 'image/png' }) })]); return;
      }
      if (!block.textHash) throw new Error('This block has no plain text representation.');
      await navigator.clipboard.writeText(bytesText(history.payload(block.textHash)));
    },
    async onChange(callback) { listeners.add(callback); return () => { listeners.delete(callback); }; },
    async status() { return storageError || 'Browser edition · capture with Paste or Read clipboard'; },
    async hide() { if (new URL(location.href).searchParams.get('panel') === 'side') mainPanel(); },
    async openMain() { mainPanel(); },
    async openSide() { const url = new URL(location.href); url.searchParams.set('panel', 'side'); location.assign(url); },
  };
  async function locked<T>(action: () => Promise<T>): Promise<T> {
    if (!navigator.locks) throw new Error('This browser does not support safe history writes. Use a current browser or the desktop app.');
    return enqueue(() => navigator.locks.request('superclipboard-history', async () => {
      await reloadHistory();
      return action();
    }));
  }
}
