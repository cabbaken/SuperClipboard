import type { Block, FileRef } from './types';

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB', 'PB'];
  let value = bytes / 1024; let unit = 0;
  while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit++; }
  return `${value.toFixed(1)} ${units[unit]}`;
}
const knownSize = (size: unknown): size is number => typeof size === 'number' && Number.isFinite(size) && size >= 0;
export function fileSizeLabel(file: FileRef): string {
  return file.directory ? 'Folder size unavailable' : knownSize(file.size) ? formatBytes(file.size) : 'Size unavailable';
}
export function blockSizeLabel(block: Pick<Block, 'kind' | 'imageSize' | 'files'>): string {
  if (block.kind === 'image') return knownSize(block.imageSize) ? formatBytes(block.imageSize) : 'Size unavailable';
  if (block.kind !== 'files') return '';
  const known = block.files.filter(file => !file.directory && knownSize(file.size));
  if (!known.length) return 'Size unavailable';
  const size = formatBytes(known.reduce((total, file) => total + file.size!, 0));
  return known.length === block.files.length ? size : `${size} (partial)`;
}
