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
