import { beforeEach, describe, expect, it, vi } from 'vitest';
import { desktopAdapter } from '../src/adapters/desktop';

const mocks = vi.hoisted(() => ({ save: vi.fn(), invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: mocks.invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: mocks.save, open: vi.fn() }));
beforeEach(() => { vi.resetAllMocks(); });

describe('desktop export outcome', () => {
  it('cancelling the save dialog does not write a file', async () => {
    mocks.save.mockResolvedValue(null);
    expect(await desktopAdapter().exportArchive()).toBe('cancelled');
    expect(mocks.invoke).not.toHaveBeenCalled();
  });

  it('reports success only after the native file write completes', async () => {
    mocks.save.mockResolvedValue('D:\\exports\\history.scclip');
    let finish!: () => void;
    mocks.invoke.mockImplementation(() => new Promise<void>(resolve => { finish = resolve; }));
    let finished = false;
    const result = desktopAdapter().exportArchive().then(value => { finished = true; return value; });
    await vi.waitFor(() => expect(mocks.invoke).toHaveBeenCalledWith('export_archive', { path: 'D:\\exports\\history.scclip' }));
    expect(finished).toBe(false);
    finish();
    expect(await result).toBe('exported');
  });

  it('keeps native write failures as errors', async () => {
    mocks.save.mockResolvedValue('D:\\exports\\history.scclip');
    mocks.invoke.mockRejectedValue(new Error('Disk is full'));
    await expect(desktopAdapter().exportArchive()).rejects.toThrow('Disk is full');
  });
});
