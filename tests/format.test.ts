import { describe, expect, it } from 'vitest';
import { blockSizeLabel, fileSizeLabel, formatBytes } from '../src/domain/format';

describe('clip sizes', () => {
  it('formats empty files and large files without labeling gigabytes as megabytes', () => {
    expect(formatBytes(0)).toBe('0 B'); expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1536)).toBe('1.5 KB'); expect(formatBytes(1024 ** 2)).toBe('1.0 MB');
    expect(formatBytes(1024 ** 3)).toBe('1.0 GB'); expect(formatBytes(1024 ** 4)).toBe('1.0 TB');
  });
  it('uses the saved image size and leaves text without a size label', () => {
    expect(blockSizeLabel({ kind: 'image', imageSize: 2048, files: [] })).toBe('2.0 KB');
    expect(blockSizeLabel({ kind: 'image', imageSize: null, files: [] })).toBe('Size unavailable');
    expect(blockSizeLabel({ kind: 'text', imageSize: null, files: [] })).toBe('');
  });
  it('distinguishes an empty file from unavailable file or folder contents', () => {
    const file = { name: 'report', path: '/report', directory: false };
    expect(fileSizeLabel({ ...file, size: 0 })).toBe('0 B');
    expect(fileSizeLabel(file)).toBe('Size unavailable');
    expect(fileSizeLabel({ ...file, size: NaN })).toBe('Size unavailable');
    expect(fileSizeLabel({ ...file, directory: true, size: 4096 })).toBe('Folder size unavailable');
  });
  it('adds file sizes and marks totals containing unknown files or folders as partial', () => {
    const first = { name: 'first', path: '/first', directory: false, size: 1024 };
    const second = { name: 'second', path: '/second', directory: false, size: 2048 };
    const block = { kind: 'files' as const, imageSize: null, files: [first, second] };
    expect(blockSizeLabel(block)).toBe('3.0 KB');
    expect(blockSizeLabel({ ...block, files: [first, { ...second, size: undefined }] })).toBe('1.0 KB (partial)');
    expect(blockSizeLabel({ ...block, files: [first, { ...second, directory: true }] })).toBe('1.0 KB (partial)');
    expect(blockSizeLabel({ ...block, files: [{ ...first, size: 0 }] })).toBe('0 B');
    expect(blockSizeLabel({ ...block, files: [{ ...first, size: undefined }] })).toBe('Size unavailable');
  });
});
