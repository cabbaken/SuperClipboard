import { test, expect, type Page } from '@playwright/test';

const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLbtAAAAABJRU5ErkJggg==', 'base64');
async function fixture(page: Page, label: 'main' | 'side', count = 0) {
  await page.addInitScript(({ label, count, png }) => {
    const target = window as any;
    target.isTauri = true;
    const clip = (index: number) => ({ id: `clip-${index}`, preview: `Clip ${index}`, pinned: false, originDevice: 'fixture', capturedAt: 1780000000000 - index, observedAt: 1780000000000 - index, provenance: 'live', sourceId: 'editor', sourceName: 'Editor', attribution: 'confirmed', kind: 'text', localOnly: false, textHash: `text-${index}`, imageHash: null, imageSize: null, htmlHash: null, rtfHash: null, files: [], updatedAt: 1 });
    const state = target.__features = {
      items: count ? Array.from({ length: count }, (_, i) => clip(i)) : [
        { ...clip(0), kind: 'image', preview: 'Saved image', textHash: null, imageHash: 'png', imageSize: png.length },
        { ...clip(1), kind: 'files', preview: 'Report.txt\nEmpty.txt\nMissing.txt\nNotes', textHash: null, files: [
          { path: 'D:\\Report.txt', name: 'Report.txt', directory: false, size: 1536 },
          { path: 'D:\\Empty.txt', name: 'Empty.txt', directory: false, size: 0 },
          { path: 'D:\\Missing.txt', name: 'Missing.txt', directory: false },
          { path: 'D:\\Notes', name: 'Notes', directory: true },
        ] },
      ],
      calls: [] as { command: string; args: any }[], failPage: false, waitPage: false, finishPage: null as Function | null,
    };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label } }, transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'query_history': {
            if (args.query.offset > 0) {
              if (state.failPage) throw 'Could not load clips';
              if (state.waitPage) await new Promise(resolve => { state.finishPage = resolve; });
            }
            const items = state.items.filter(item => (!args.query.pinned || item.pinned) && item.preview.toLowerCase().includes(args.query.text.toLowerCase()));
            return { blocks: items.slice(args.query.offset, args.query.offset + args.query.limit), total: items.length };
          }
          case 'history_stats': return { total: state.items.length, pinned: 0, text: count, image: count ? 0 : 1, files: count ? 0 : 1, bytes: png.length, sources: [] };
          case 'read_payload': return args.hash === 'png' ? png : Array.from(new TextEncoder().encode('Fixture text'));
          case 'capture_status': return 'Test bridge';
          case 'plugin:event|listen': return 1;
          default: return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  }, { label, count, png: Array.from(png) });
}
async function down(page: Page, count: number) {
  for (let i = 0; i < count; i++) await page.keyboard.press('ArrowDown');
}
const calls = (page: Page, command: string): Promise<{ command: string; args: any }[]> => page.evaluate(command => (window as any).__features.calls.filter((call: any) => call.command === command), command);

test('main panel shows saved image bytes, total file sizes, and individual unavailable sizes', async ({ page }) => {
  await fixture(page, 'main'); await page.goto('/');
  await expect(page.locator('#clip-clip-0 .clip-size')).toHaveText(`${png.length} B`);
  await expect(page.locator('.detail-meta').filter({ hasText: 'Image size' })).toContainText(`${png.length} B`);
  await expect(page.getByAltText('Saved clipboard image')).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('main-image.png') });
  await expect(page.locator('#clip-clip-1 .clip-size')).toHaveText('1.5 KB (partial)');
  await page.locator('#clip-clip-1').click();
  await expect(page.locator('.file-item small')).toHaveText(['1.5 KB', '0 B', 'Size unavailable', 'Folder size unavailable']);
  await page.setViewportSize({ width: 1040, height: 780 });
  await page.screenshot({ path: test.info().outputPath('main-files.png') });
});

test('side panel shows saved image bytes, per-file sizes, and a partial file total', async ({ page }) => {
  await fixture(page, 'side'); await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/');
  await expect(page.locator('#side-clip-clip-0 .clip-size')).toContainText(`${png.length} B`);
  await expect(page.locator('#side-clip-clip-1 .clip-size')).toContainText('1.5 KB (partial)');
  await expect(page.locator('#side-clip-clip-1 .side-text')).toHaveText('Report.txt · 1.5 KB\nEmpty.txt · 0 B\nMissing.txt · Size unavailable');
  await expect(page.getByAltText('Clipboard image thumbnail')).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('side-sizes.png') });
  await page.keyboard.press('ArrowDown');
  await page.screenshot({ path: test.info().outputPath('side-file-sizes.png') });
  await page.setViewportSize({ width: 320, height: 400 });
  await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
  await page.locator('#side-clip-clip-1').scrollIntoViewIfNeeded();
  await page.screenshot({ path: test.info().outputPath('side-file-sizes-dark-narrow.png') });
});

test('Down and Enter page through history, selecting the first new clip without copying or hiding', async ({ page }) => {
  await fixture(page, 'side', 123); await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/');
  const load = page.getByRole('button', { name: 'Load more clips', exact: true });
  await expect(page.locator('.side-clip')).toHaveCount(50);
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await down(page, 50); await expect(load).toBeFocused(); await expect(load).toHaveAttribute('aria-current', 'true');
  await page.screenshot({ path: test.info().outputPath('load-more-selected.png') });
  await page.keyboard.press('ArrowUp'); await expect(page.locator('#side-clip-clip-49')).toHaveAttribute('aria-current', 'true');
  await page.keyboard.press('ArrowDown'); await page.keyboard.press('ArrowDown'); await expect(load).toBeFocused();
  await page.getByRole('button', { name: 'Open main panel', exact: true }).focus(); await page.keyboard.press('Enter');
  await expect.poll(() => calls(page, 'open_main_panel')).toHaveLength(1);
  expect(await calls(page, 'query_history')).toHaveLength(1); await load.focus();
  await page.keyboard.press('Control+Enter'); expect(await calls(page, 'copy_block')).toHaveLength(0);
  await page.keyboard.press('Enter'); await expect(page.locator('.side-clip')).toHaveCount(100);
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await expect(page.locator('#side-clip-clip-50')).toHaveAttribute('aria-current', 'true');
  await down(page, 50); await expect(load).toBeFocused(); await page.keyboard.press('Enter');
  await expect(page.locator('.side-clip')).toHaveCount(123); await expect(load).toHaveCount(0);
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await down(page, 30); await expect(page.locator('#side-clip-clip-122')).toHaveAttribute('aria-current', 'true');
  expect((await calls(page, 'query_history')).map(call => call.args.query.offset)).toEqual([0, 50, 100]);
  expect(await calls(page, 'copy_block')).toHaveLength(0); expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
  await page.keyboard.press('Enter');
  await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args.id).toBe('clip-122');
});

test('repeated Enter sends one page request and a failed page remains selected for retry', async ({ page }) => {
  await fixture(page, 'side', 75); await page.goto('/');
  const load = page.getByRole('button', { name: 'Load more clips', exact: true });
  await expect(page.locator('.side-clip')).toHaveCount(50); await down(page, 50); await expect(load).toBeFocused();
  await page.evaluate(() => { (window as any).__features.failPage = true; });
  await page.keyboard.press('Enter'); await expect(page.getByRole('alert')).toContainText('Could not load clips');
  await expect(load).toHaveAttribute('aria-current', 'true');
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await page.evaluate(() => { const state = (window as any).__features; state.failPage = false; state.waitPage = true; });
  await page.keyboard.press('Enter'); await expect(load).toHaveAttribute('aria-busy', 'true');
  await page.keyboard.press('Enter'); await page.keyboard.press('Enter');
  expect(await calls(page, 'query_history')).toHaveLength(3);
  await page.evaluate(() => { (window as any).__features.finishPage(); });
  await expect(page.locator('.side-clip')).toHaveCount(75);
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await expect(page.getByRole('alert')).toHaveCount(0); expect(await calls(page, 'copy_block')).toHaveLength(0);
});

test('clicking Load more keeps search ready during loading and after the new page', async ({ page }) => {
  await fixture(page, 'side', 75); await page.goto('/');
  await expect(page.locator('.side-clip')).toHaveCount(50);
  const search = page.getByRole('textbox', { name: 'Search clips' });
  const load = page.getByRole('button', { name: 'Load more clips', exact: true });
  await page.evaluate(() => { (window as any).__features.waitPage = true; });
  await load.click(); await expect(load).toHaveAttribute('aria-busy', 'true');
  await expect(search).toBeFocused();
  await page.evaluate(() => { (window as any).__features.finishPage(); });
  await expect(page.locator('.side-clip')).toHaveCount(75);
  await expect(page.locator('#side-clip-clip-50')).toHaveAttribute('aria-current', 'true');
  await expect(search).toBeFocused();
  await page.keyboard.type('Clip 74'); await expect(search).toHaveValue('Clip 74');
  await expect(page.locator('.side-clip')).toHaveCount(1);
  await page.keyboard.press('Enter'); await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args.id).toBe('clip-74');
});

test('typing during Load more filters immediately and the stale page keeps search intact', async ({ page }) => {
  await fixture(page, 'side', 125); await page.goto('/');
  await expect(page.locator('.side-clip')).toHaveCount(50);
  await page.evaluate(() => { (window as any).__features.waitPage = true; });
  await page.getByRole('button', { name: 'Load more clips', exact: true }).click();
  const search = page.getByRole('textbox', { name: 'Search clips' });
  await expect(search).toBeFocused(); await page.keyboard.type('Clip 74');
  await expect(page.locator('.side-clip')).toHaveCount(1);
  await page.evaluate(() => { (window as any).__features.finishPage(); });
  await expect(page.getByRole('button', { name: 'Load more clips', exact: true })).toHaveCount(0);
  await expect(search).toBeFocused(); await expect(search).toHaveValue('Clip 74');
  await expect(page.locator('#side-clip-clip-74')).toHaveAttribute('aria-current', 'true');
  expect(await calls(page, 'copy_block')).toHaveLength(0); expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
});

test('search clears the pagination selection so Enter copies the new result', async ({ page }) => {
  await fixture(page, 'side', 75); await page.goto('/'); await expect(page.locator('.side-clip')).toHaveCount(50);
  await down(page, 50); await expect(page.getByRole('button', { name: 'Load more clips', exact: true })).toBeFocused();
  await page.keyboard.press('Control+k'); const search = page.getByRole('textbox', { name: 'Search clips' });
  await search.fill('Clip 74'); await expect(page.locator('.side-clip')).toHaveCount(1);
  await page.keyboard.press('Enter'); await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args.id).toBe('clip-74');
});

test('image previews request bounded binary previews and revoke thumbnails when scrolled offscreen', async ({ page }) => {
  await page.addInitScript(({ png }) => {
    const target = window as any;
    target.isTauri = true;
    const clip = (index: number, isImage = false) => ({
      id: `clip-${index}`, preview: isImage ? 'Saved image' : `Clip ${index}`, pinned: false,
      originDevice: 'fixture', capturedAt: 1780000000000 - index, observedAt: 1780000000000 - index,
      provenance: 'live', sourceId: 'editor', sourceName: 'Editor', attribution: 'confirmed',
      kind: isImage ? 'image' : 'text', localOnly: false,
      textHash: isImage ? null : `text-${index}`, imageHash: isImage ? 'png' : null,
      imageSize: isImage ? png.length : null, htmlHash: null, rtfHash: null, files: [], updatedAt: 1,
    });
    const state = target.__mem = {
      calls: [] as { command: string; args: any }[],
      created: [] as string[],
      revoked: [] as string[],
      items: [clip(0, true), ...Array.from({ length: 30 }, (_, i) => clip(i + 1, false))],
    };
    const origCreate = URL.createObjectURL.bind(URL);
    const origRevoke = URL.revokeObjectURL.bind(URL);
    URL.createObjectURL = (obj: Blob | MediaSource) => { const url = origCreate(obj); state.created.push(url); return url; };
    URL.revokeObjectURL = (url: string) => { state.revoked.push(url); origRevoke(url); };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } }, transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'query_history': return { blocks: state.items.slice(args.query.offset, args.query.offset + args.query.limit), total: state.items.length };
          case 'history_stats': return { total: state.items.length, pinned: 0, text: 30, image: 1, files: 0, bytes: png.length, sources: [] };
          case 'read_image_preview': return new Uint8Array(png).buffer;
          case 'read_payload': return new TextEncoder().encode('Fixture text').buffer;
          case 'capture_status': return 'Test bridge';
          case 'plugin:event|listen': return 1;
          default: return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  }, { png: Array.from(png) });
  await page.setViewportSize({ width: 1160, height: 780 });
  await page.goto('/');
  await expect(page.getByAltText('Clipboard image thumbnail')).toBeVisible();
  await expect(page.getByAltText('Saved clipboard image')).toBeVisible();
  const previewCalls = await page.evaluate(() => (window as any).__mem.calls.filter((c: any) => c.command === 'read_image_preview').map((c: any) => c.args));
  expect(previewCalls).toContainEqual({ hash: 'png', maxWidth: 480, maxHeight: 280 });
  expect(previewCalls).toContainEqual({ hash: 'png', maxWidth: 1600, maxHeight: 1200 });
  const beforeRevoked = await page.evaluate(() => (window as any).__mem.revoked.length);
  await page.locator('.clip-list').evaluate(el => { el.scrollTop = el.scrollHeight; });
  await expect.poll(() => page.evaluate(() => (window as any).__mem.revoked.length)).toBeGreaterThan(beforeRevoked);
  await expect(page.locator('#clip-clip-0 img')).toHaveCount(0);
});
