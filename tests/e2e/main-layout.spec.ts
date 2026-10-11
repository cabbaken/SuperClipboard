import { test, expect, type Page } from '@playwright/test';

async function desktop(page: Page) {
  await page.addInitScript(() => {
    const target = window as any; target.isTauri = true;
    const sources = ['File Explorer', 'Visual Studio Code', 'Microsoft Edge', 'Windows Terminal', 'Notepad', 'Word', 'PowerShell', 'Another application with a long name'].map((name, index) => ({ id: `source-${index}`, name, count: 1 }));
    const blocks = sources.map((source, index) => ({ id: `clip-${index}`, originDevice: index ? 'local' : 'remote', capturedAt: Date.now(), observedAt: Date.now(), provenance: 'live', sourceId: source.id, sourceName: source.name, attribution: 'confirmed', kind: index ? 'text' : 'files', preview: index ? `Short text from ${source.name}` : '资料 · report.txt', files: index ? [] : [{ path: 'D:\\资料', name: '资料', directory: true }, { path: 'D:\\report.txt', name: 'report.txt', directory: false, size: 240000 }], pinned: false, localOnly: false, textHash: 'text', htmlHash: null, imageHash: null, imageSize: null, rtfHash: null, updatedAt: 1 }));
    target.__layout = { calls: [] as any[] };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } }, transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        target.__layout.calls.push({ command, args });
        switch (command) {
          case 'query_history': { const items = blocks.filter(block => !args.query.source || block.sourceId === args.query.source); return { blocks: items, total: items.length }; }
          case 'history_stats': return { total: blocks.length, files: 1, text: 7, image: 0, pinned: 0, bytes: 20, sources };
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'capture_status': return 'Test desktop';
          case 'read_payload': return Array.from(new TextEncoder().encode('File description'));
          case 'lan_status': return { deviceId: 'local', config: { enabled: true, name: 'Desktop', port: 45877, syncOnStartup: false }, peers: [{ id: 'remote', name: 'Laptop', address: '100.64.10.20:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' }], pending: [], addresses: [], running: true, message: '' };
          case 'file_status': return { cached: false, message: 'Remote · source must be online for the first transfer' };
          case 'plugin:event|listen': return 1;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  });
  await page.goto('/'); await expect(page.getByRole('button', { name: 'Copy files', exact: false })).toBeVisible();
}

test('default main panel keeps its frame and file actions inside the viewport', async ({ page }) => {
  await page.setViewportSize({ width: 1160, height: 780 }); await desktop(page);
  await page.screenshot({ path: test.info().outputPath('main-default.png'), animations: 'disabled' });
  for (const height of [780, 748]) {
    await page.setViewportSize({ width: 1160, height });
    const dimensions = await page.evaluate(() => {
      const detail = document.querySelector('.detail-panel')!;
      return { rootX: document.documentElement.scrollWidth - innerWidth, rootY: document.documentElement.scrollHeight - innerHeight, detailY: detail.scrollHeight - detail.clientHeight };
    });
    expect(dimensions).toEqual({ rootX: 0, rootY: 0, detailY: 0 });
    for (const name of ['Copy files', 'Download', 'Copy plain text', 'Copy paths', 'Delete on paired devices']) {
      const bounds = await page.getByRole('button', { name, exact: false }).boundingBox();
      expect(bounds).not.toBeNull(); expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(height);
    }
  }
});

test('default sidebar shows several source apps and keeps the remaining apps reachable', async ({ page }) => {
  await page.setViewportSize({ width: 1160, height: 748 }); await desktop(page);
  const visible = await page.getByRole('navigation', { name: 'Source apps' }).evaluate(nav => {
    const bounds = nav.getBoundingClientRect();
    const buttons = [...nav.querySelectorAll('button')];
    return { count: buttons.filter(button => { const rect = button.getBoundingClientRect(); return rect.top >= bounds.top && rect.bottom <= bounds.bottom; }).length, height: bounds.height, rowHeight: buttons[0]!.getBoundingClientRect().height, padding: getComputedStyle(buttons[0]!).padding, sidebarPadding: getComputedStyle(nav.parentElement!).padding };
  });
  expect(visible.count, JSON.stringify(visible)).toBeGreaterThanOrEqual(3);
  await page.getByRole('navigation', { name: 'Source apps' }).getByRole('button', { name: 'Another application with a long name', exact: false }).click();
  await expect(page.getByLabel('Filter by source app')).toHaveValue('source-7');
  await expect(page.locator('.clip-card')).toHaveCount(1);
});

test('Devices lives in the main panel and preserves history navigation without copying hidden clips', async ({ page }) => {
  await desktop(page);
  await page.getByLabel('Filter by source app').selectOption('source-1');
  await expect(page.locator('.clip-card')).toHaveCount(1);
  const selected = await page.locator('.clip-card[aria-current=true]').getAttribute('id');
  await page.getByLabel('Search clips').fill('Short text');
  await page.getByRole('main', { name: 'Main panel' }).getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Devices & sync', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  expect(await page.evaluate(() => (window as any).__layout.calls.filter((call: any) => call.command === 'copy_block'))).toHaveLength(0);
  await page.getByLabel('Device name', { exact: true }).fill('Unsaved name');
  await page.getByRole('button', { name: 'Back to clips' }).click();
  await expect(page.getByLabel('Search clips')).toBeFocused();
  await expect(page.getByLabel('Search clips')).toHaveValue('Short text');
  await expect(page.getByLabel('Filter by source app')).toHaveValue('source-1');
  await expect(page.locator('.clip-card[aria-current=true]')).toHaveAttribute('id', selected!);
  await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await expect(page.getByLabel('Device name', { exact: true })).toHaveValue('Unsaved name');
  await page.keyboard.press('Escape');
  await expect(page.getByLabel('Search clips')).toBeFocused();
  await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await page.keyboard.press('Control+k');
  await expect(page.getByLabel('Search clips')).toBeFocused();
  await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await page.getByLabel('Device name', { exact: true }).focus();
  await page.keyboard.press('Control+n');
  await expect(page.getByLabel('Clip text')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByLabel('Search clips')).toBeFocused();
});
