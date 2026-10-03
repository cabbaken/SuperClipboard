import { test, expect, type Page } from '@playwright/test';

async function addText(page: Page, text: string) {
  await page.getByRole('button', { name: /New clip/ }).click();
  await page.getByRole('textbox', { name: 'Clip text' }).fill(text);
  await page.getByRole('button', { name: 'Save clip', exact: true }).click();
  await expect(page.locator('.text-preview')).toHaveText(text);
}

async function imageBytes(page: Page, width = 80, height = 50, color = '#35694f') {
  return page.evaluate(async ({ width, height, color }) => {
    const canvas = document.createElement('canvas'); canvas.width = width; canvas.height = height;
    const ctx = canvas.getContext('2d')!; ctx.fillStyle = color; ctx.fillRect(0, 0, width, height);
    const blob = await new Promise<Blob>(resolve => canvas.toBlob(blob => resolve(blob!), 'image/png'));
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  }, { width, height, color });
}

async function mockClipboard(page: Page) {
  await page.addInitScript(() => {
    const calls: { types: string[]; text?: string }[] = [];
    Object.defineProperty(window, '__clipboardWrites', { value: calls });
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: {
      async writeText(text: string) { calls.push({ types: ['text/plain'], text }); },
      async write(items: ClipboardItem[]) {
        for (const item of items) calls.push({ types: [...item.types] });
      },
    } });
  });
}

test('right-click pin and unpin act on the clicked clip and persist', async ({ page }) => {
  await page.goto('/');
  await addText(page, 'older command'); await addText(page, 'newer command');
  const older = page.locator('.clip-card').filter({ hasText: 'older command' });
  await older.click({ button: 'right' });
  await expect(page.locator('.text-preview')).toHaveText('older command');
  await page.getByRole('menuitem', { name: 'Pin', exact: true }).click();
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(older.getByRole('button', { name: 'Unpin clip', exact: true })).toBeVisible();
  await expect(page.locator('.clip-card').filter({ hasText: 'newer command' }).getByRole('button', { name: 'Pin clip', exact: true })).toBeVisible();
  await page.reload();
  await older.click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Unpin', exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: /^Pinned/ }).click();
  await expect(page.locator('.clip-card')).toHaveCount(1);
  await older.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Unpin', exact: true }).click();
  await expect(page.locator('.clip-card')).toHaveCount(0);
});

test('context menu supports keyboard navigation, dismissal, and edge positioning', async ({ page }) => {
  await mockClipboard(page); await page.goto('/'); await addText(page, 'keyboard menu');
  const card = page.locator('.clip-card'); await card.focus();
  await page.keyboard.press('Shift+F10');
  await expect(page.getByRole('menuitem', { name: /^Copy\s*↵$/ })).toBeFocused();
  await page.keyboard.press('End');
  await expect(page.getByRole('menuitem', { name: 'Delete clip', exact: true })).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(page.getByRole('menuitem', { name: 'Pin', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(card.getByRole('button', { name: 'Unpin clip', exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__clipboardWrites)).toEqual([]);
  await page.keyboard.press('Shift+F10'); await page.keyboard.press('Escape'); await expect(card).toBeFocused();
  // Exercise the same position-clamping path near the lower-right edge of the viewport.
  await card.dispatchEvent('contextmenu', { clientX: 1355, clientY: 895 });
  const menu = page.getByRole('menu'); await expect(menu).toBeVisible();
  const bounds = await menu.boundingBox(); expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(1360 - 8);
  expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(900 - 8);
  await page.getByRole('heading', { name: /^All clips/ }).click(); await expect(menu).toHaveCount(0);
});

test('themes preview immediately, cancel restores, save persists, and System follows the OS', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' }); await page.goto('/');
  await page.getByRole('button', { name: /Preferences/ }).click();
  await page.getByRole('button', { name: 'dark', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await page.getByRole('button', { name: /Preferences/ }).click();
  await expect(page.getByRole('button', { name: 'system', exact: true })).toHaveClass('active');
  await page.getByRole('button', { name: 'dark', exact: true }).click();
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('status')).toContainText('Preferences saved');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('button', { name: /Preferences/ }).click();
  await page.getByRole('button', { name: 'light', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light'); await page.keyboard.press('Escape');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('button', { name: /Preferences/ }).click();
  await page.getByRole('button', { name: 'system', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await page.emulateMedia({ colorScheme: 'dark' }); await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await page.emulateMedia({ colorScheme: 'light' }); await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
});

test('Ctrl+Enter copies the text representation of a mixed image/text clip; Enter keeps the image', async ({ page }) => {
  await mockClipboard(page); await page.goto('/');
  await expect(page.getByRole('button', { name: /New clip/ })).toBeEnabled();
  const bytes = await imageBytes(page);
  await page.evaluate(bytes => {
    const data = new DataTransfer(); data.setData('text/plain', 'plain caption 中文');
    data.items.add(new File([new Uint8Array(bytes)], 'mixed.png', { type: 'image/png' }));
    document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  }, bytes);
  await expect(page.locator('.clip-card')).toHaveCount(1);
  await expect(page.getByAltText('Saved clipboard image')).toBeVisible();
  await expect(page.getByRole('button', { name: /Copy plain text/ })).toContainText('Ctrl ↵');
  await page.getByRole('textbox', { name: 'Search clips' }).focus(); await page.keyboard.press('Enter');
  await expect.poll(() => page.evaluate(() => (window as any).__clipboardWrites)).toEqual([{ types: ['image/png'] }]);
  await page.keyboard.press('Control+Enter');
  await expect(page.getByRole('status')).toContainText('Plain text copied');
  await expect.poll(() => page.evaluate(() => (window as any).__clipboardWrites)).toEqual([{ types: ['image/png'] }, { types: ['text/plain'], text: 'plain caption 中文' }]);
  await page.locator('.clip-card').focus(); await page.keyboard.press('Control+Enter');
  await expect.poll(() => page.evaluate(() => (window as any).__clipboardWrites.length)).toBe(3);
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => page.evaluate(() => (window as any).__clipboardWrites.length)).toBe(4);
  await page.getByRole('button', { name: /New clip/ }).click();
  await page.getByRole('textbox', { name: 'Clip text' }).fill('keep editing'); await page.keyboard.press('Control+Enter');
  expect(await page.evaluate(() => (window as any).__clipboardWrites.length)).toBe(4);
  await expect(page.getByRole('dialog')).toBeVisible();
});

test('Ctrl+Enter ignores image-only clips and button Enter performs only the button action', async ({ page }) => {
  await mockClipboard(page); await page.goto('/');
  const bytes = await imageBytes(page);
  await page.locator('input[type=file][accept="image/png,image/jpeg,image/webp,image/gif"]').setInputFiles({ name: 'image.png', mimeType: 'image/png', buffer: Buffer.from(bytes) });
  await expect(page.getByAltText('Saved clipboard image')).toBeVisible();
  await page.locator('.clip-card').focus(); await page.keyboard.press('Control+Enter');
  expect(await page.evaluate(() => (window as any).__clipboardWrites)).toEqual([]);
  await expect(page.getByRole('button', { name: /Copy plain text/ })).toHaveCount(0);
  await page.getByRole('button', { name: 'Pin selected clip', exact: true }).focus(); await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Unpin selected clip', exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__clipboardWrites)).toEqual([]);
});

test('unselected image cards show real thumbnails and survive reload', async ({ page }) => {
  await page.goto('/');
  const input = page.locator('input[type=file][accept="image/png,image/jpeg,image/webp,image/gif"]');
  await input.setInputFiles({ name: 'wide.png', mimeType: 'image/png', buffer: Buffer.from(await imageBytes(page, 160, 40)) });
  await expect(page.getByAltText('Clipboard image thumbnail')).toBeVisible();
  await input.setInputFiles({ name: 'tall.png', mimeType: 'image/png', buffer: Buffer.from(await imageBytes(page, 40, 160, '#9f7044')) });
  const thumbnails = page.getByAltText('Clipboard image thumbnail'); await expect(thumbnails).toHaveCount(2);
  await expect(thumbnails.nth(0)).toBeVisible(); await expect(thumbnails.nth(1)).toBeVisible();
  await expect.poll(() => thumbnails.evaluateAll(images => images.map(image => (image as HTMLImageElement).naturalWidth))).toEqual([40, 160]);
  await expect(page.getByText('Open to preview', { exact: true })).toHaveCount(0);
  await thumbnails.nth(1).click();
  await expect.poll(() => page.getByAltText('Saved clipboard image').evaluate(image => (image as HTMLImageElement).naturalWidth)).toBe(160);
  await page.reload(); await expect(thumbnails).toHaveCount(2);
  await expect.poll(() => thumbnails.evaluateAll(images => images.map(image => (image as HTMLImageElement).naturalWidth))).toEqual([40, 160]);
});

test('desktop keyboard and menu actions send the plain-text flag through Tauri IPC', async ({ page }) => {
  await page.addInitScript(() => {
    const target = window as any;
    target.isTauri = true;
    target.__copyCommands = [];
    const item = { id: 'desktop-rich-clip', originDevice: 'fixture', capturedAt: 1, observedAt: 1, provenance: 'live', sourceId: 'editor', sourceName: 'Editor', attribution: 'confirmed', kind: 'text', preview: 'Formatted clipboard text', pinned: false, localOnly: true, textHash: 'fixture-text', imageHash: null, htmlHash: 'fixture-html', rtfHash: 'fixture-rtf', files: [], updatedAt: 1 };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } },
      transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        switch (command) {
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'query_history': return { blocks: [item], total: 1 };
          case 'history_stats': return { total: 1, pinned: 0, text: 1, image: 0, files: 0, bytes: 24, sources: [] };
          case 'capture_status': return 'Test desktop bridge';
          case 'read_payload': return Array.from(new TextEncoder().encode('Formatted clipboard text'));
          case 'copy_block': target.__copyCommands.push(args); return;
          case 'plugin:event|listen': return 1;
          default: return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  });
  await page.goto('/'); await expect(page.locator('.text-preview')).toHaveText('Formatted clipboard text');
  const search = page.getByRole('textbox', { name: 'Search clips' }); await search.focus();
  await page.keyboard.press('Enter');
  await expect.poll(() => page.evaluate(() => (window as any).__copyCommands)).toEqual([{ id: 'desktop-rich-clip', plain: false, path: false }]);
  await page.keyboard.press('Control+Enter');
  await expect.poll(() => page.evaluate(() => (window as any).__copyCommands.length)).toBe(2);
  await page.locator('.clip-card').click({ button: 'right' }); await page.keyboard.press('Control+Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => (window as any).__copyCommands.length)).toBe(3);
  await page.locator('.clip-card').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /Copy plain text/ }).click();
  await expect.poll(() => page.evaluate(() => (window as any).__copyCommands)).toEqual([
    { id: 'desktop-rich-clip', plain: false, path: false },
    { id: 'desktop-rich-clip', plain: true, path: false },
    { id: 'desktop-rich-clip', plain: true, path: false },
    { id: 'desktop-rich-clip', plain: true, path: false },
  ]);
});
