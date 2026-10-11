import { test, expect, type Page } from '@playwright/test';

async function desktop(page: Page, label: 'main' | 'side' = 'main') {
  await page.addInitScript(label => {
    const target = window as any; target.isTauri = true;
    const block = { id: 'remote-files', originDevice: 'source', capturedAt: Date.now(), observedAt: Date.now(), provenance: 'live', sourceId: 'explorer', sourceName: 'File Explorer', attribution: 'confirmed', kind: 'files', preview: '资料 · report.txt', files: [{ path: 'D:\\资料', name: '资料', directory: true }, { path: 'D:\\report.txt', name: 'report.txt', directory: false, size: 240000 }], pinned: false, localOnly: false, textHash: 'text', htmlHash: null, imageHash: null, imageSize: null, rtfHash: null, updatedAt: 1 };
    const state = target.__transfer = { calls: [] as any[], callbacks: {} as Record<number, Function>, events: {} as Record<string, number>, next: 1, cached: false, directory: null as string | null, fail: '', wait: false, finish: null as Function | null, reject: null as Function | null };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label } },
      transformCallback(fn: Function) { const id = state.next++; state.callbacks[id] = fn; return id; },
      unregisterCallback(id: number) { delete state.callbacks[id]; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'query_history': return { blocks: [block], total: 1 };
          case 'history_stats': return { total: 1, files: 1, text: 0, image: 0, pinned: 0, bytes: 20, sources: [] };
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'capture_status': return 'Test desktop';
          case 'read_payload': return Array.from(new TextEncoder().encode('File description'));
          case 'lan_status': return { deviceId: 'local', config: { enabled: true, name: 'Desktop', port: 45877, syncOnStartup: false }, peers: [{ id: 'source', name: 'Laptop', address: '192.168.1.20:45877', publicKey: 'ab'.repeat(32), lastSync: Date.now(), error: '' }], pending: [], addresses: [], running: true, message: '' };
          case 'file_status': return { cached: state.cached, message: state.cached ? 'Cached locally · verified when used' : 'Remote · source must be online for the first transfer' };
          case 'plugin:dialog|open': return state.directory;
          case 'plugin:event|listen': state.events[args.event] = args.handler; return state.next++;
          case 'copy_block':
            if (args.plain || args.path) return;
            if (state.fail) throw state.fail;
            if (state.wait) await new Promise((resolve, reject) => { state.finish = resolve; state.reject = reject; });
            state.cached = true; return;
          case 'download_block':
            if (state.fail) throw state.fail;
            if (state.wait) await new Promise((resolve, reject) => { state.finish = resolve; state.reject = reject; });
            return { directory: `${args.directory}\\SuperClipboard-received`, files: [] };
          case 'cancel_transfer': state.reject?.('Transfer cancelled.'); return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  }, label);
  await page.goto('/');
  await expect(page.getByRole('main', { name: label === 'main' ? 'Main panel' : 'Side panel' })).toBeVisible();
}
const calls = (page: Page, command: string) => page.evaluate(command => (window as any).__transfer.calls.filter((c: any) => c.command === command), command);
async function emitProgress(page: Page, command: string) {
  await page.evaluate(command => {
    const state = (window as any).__transfer; const job = state.calls.find((c: any) => c.command === command).args.job;
    state.callbacks[state.events['file-transfer-progress']]({ event: 'file-transfer-progress', payload: { job, id: 'remote-files', phase: 'downloading', received: 60000, total: 240000, name: '资料/数据.bin' } });
  }, command);
}

test('Download selects a folder, saves a durable copy and never copies to clipboard', async ({ page }) => {
  await desktop(page);
  const download = page.getByRole('button', { name: 'Download', exact: true }); await expect(download).toBeVisible();
  await download.click(); await expect(download).toBeEnabled(); expect(await calls(page, 'download_block')).toHaveLength(0);
  await page.evaluate(() => { (window as any).__transfer.directory = 'D:\\Downloads'; });
  await download.click(); await expect(page.getByRole('status')).toContainText('Saved to D:\\Downloads\\SuperClipboard-received');
  const args = (await calls(page, 'download_block'))[0].args; expect(args.id).toBe('remote-files'); expect(args.directory).toBe('D:\\Downloads'); expect(args.job).toMatch(/^[0-9a-f-]{36}$/);
  expect(await calls(page, 'copy_block')).toHaveLength(0); expect(await calls(page, 'plugin:dialog|open')).toHaveLength(2);
});

test('remote Copy displays progress, waits for verified local files and supports cancellation and retry', async ({ page }) => {
  await desktop(page); await page.evaluate(() => { (window as any).__transfer.wait = true; });
  await page.getByRole('button', { name: 'Copy files', exact: false }).click(); await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  await emitProgress(page, 'copy_block'); await expect(page.getByText('Transferring files', { exact: true })).toBeVisible();
  await expect(page.getByRole('progressbar')).toHaveAttribute('value', '60000'); await expect(page.getByRole('button', { name: 'Copy files', exact: false })).toBeDisabled();
  await page.screenshot({ path: test.info().outputPath('transfer-light.png') });
  await page.getByRole('button', { name: 'Cancel file transfer' }).click(); await expect(page.getByRole('alert')).toContainText('Transfer cancelled');
  const copy = (await calls(page, 'copy_block'))[0]; expect((await calls(page, 'cancel_transfer'))[0].args.job).toBe(copy.args.job);
  expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
  await page.evaluate(() => { (window as any).__transfer.wait = false; });
  await page.getByRole('button', { name: 'Copy files', exact: false }).click(); await expect(page.getByRole('status')).toContainText('Copied · paste');
  await expect(page.getByText('Cached locally · verified when used', { exact: false })).toBeVisible();
});

test('plain text and paths skip transfer and errors retain usable actions', async ({ page }) => {
  await desktop(page); await page.getByRole('button', { name: 'Copy paths', exact: true }).click();
  expect((await calls(page, 'copy_block'))[0].args).toEqual({ id: 'remote-files', plain: false, path: true });
  await page.getByRole('button', { name: 'Copy plain text', exact: false }).click();
  expect((await calls(page, 'copy_block'))[1].args).toEqual({ id: 'remote-files', plain: true, path: false });
  await page.evaluate(() => { (window as any).__transfer.fail = 'Changed: report.txt. Copy it again on the source device and sync its new clip.'; (window as any).__transfer.directory = 'D:\\Downloads'; });
  await page.getByRole('button', { name: 'Download', exact: true }).click(); await expect(page.getByRole('alert')).toContainText('Changed: report.txt');
  await expect(page.getByRole('button', { name: 'Download', exact: true })).toBeEnabled(); expect(await calls(page, 'copy_block')).toHaveLength(2);
});

test('side panel stays open during transfer and hides only after clipboard publication', async ({ page }) => {
  await desktop(page, 'side'); await page.setViewportSize({ width: 400, height: 540 });
  await page.evaluate(() => { (window as any).__transfer.wait = true; });
  await page.getByRole('button', { name: 'Copy clip:', exact: false }).click(); await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  await emitProgress(page, 'copy_block'); expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
  await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; }); await page.screenshot({ path: test.info().outputPath('transfer-side-dark.png') });
  await page.keyboard.press('Escape'); await expect(page.getByRole('alert')).toContainText('Transfer cancelled'); expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
  await page.evaluate(() => { (window as any).__transfer.wait = false; });
  await page.getByRole('button', { name: 'Copy clip:', exact: false }).click(); await expect.poll(() => calls(page, 'plugin:window|hide')).toHaveLength(1);
});

test('a clipboard publication failure leaves completed cache available for retry', async ({ page }) => {
  await desktop(page);
  await page.evaluate(() => { const state = (window as any).__transfer; state.cached = true; state.fail = 'Clipboard file references were not published completely. Try Copy again.'; });
  await page.getByRole('button', { name: 'Copy files', exact: false }).click();
  await expect(page.getByRole('alert')).toContainText('Clipboard file references were not published completely');
  await expect(page.getByText('Cached locally · verified when used', { exact: false })).toBeVisible();
  expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
  await page.evaluate(() => { (window as any).__transfer.fail = ''; });
  await page.getByRole('button', { name: 'Copy files', exact: false }).click(); await expect(page.getByRole('status')).toContainText('Copied · paste');
  expect(await calls(page, 'plugin:dialog|open')).toHaveLength(0);
});
