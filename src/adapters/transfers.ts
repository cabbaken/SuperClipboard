import { ref, onMounted, onUnmounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { adapter } from '.';
import type { Block, FileRef } from '../domain/types';

export interface TransferProgress { job: string; id: string; phase: string; received: number; total: number; name: string }
export interface FileStatus { cached: boolean; local?: boolean; message: string }
export interface DownloadResult { directory: string; files: FileRef[] }

// Each panel owns its initiating job. Native cancellation identifies that exact job.
export function useFileTransfers() {
  const progress = ref<TransferProgress | null>(null);
  let unlisten: (() => void) | undefined; let disposed = false;
  onMounted(async () => {
    if (!adapter.desktop) return;
    const stop = await listen<TransferProgress>('file-transfer-progress', event => {
      if (progress.value?.job === event.payload.job) progress.value = event.payload;
    });
    if (disposed) stop(); else unlisten = stop;
  });
  onUnmounted(() => { disposed = true; unlisten?.(); });
  async function run<T>(block: Block, task: (job: string) => Promise<T>): Promise<T> {
    const job = crypto.randomUUID();
    progress.value = { job, id: block.id, phase: 'checking', received: 0, total: 0, name: '' };
    try { return await task(job); } finally { if (progress.value?.job === job) progress.value = null; }
  }
  return {
    progress,
    async copy(block: Block, plain = false, paths = false) {
      if (!adapter.desktop || plain || paths || !block.files.length) return adapter.copy(block, plain, paths);
      return run(block, job => adapter.copy(block, false, false, job));
    },
    async download(block: Block): Promise<DownloadResult | null> {
      const directory = await open({ directory: true, multiple: false, title: 'Download files to folder' });
      if (!directory || Array.isArray(directory)) return null;
      return run(block, job => invoke<DownloadResult>('download_block', { id: block.id, directory, job }));
    },
    async cancel() { if (progress.value) await invoke('cancel_transfer', { job: progress.value.job }); },
    status: (id: string) => invoke<FileStatus>('file_status', { id }),
  };
}
