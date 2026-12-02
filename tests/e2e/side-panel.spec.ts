import { test, expect, type Page } from '@playwright/test';

async function desktop(page: Page, label: 'main' | 'side' = 'side', older = 0) {
  await page.addInitScript(({ label, older }) => {
    const target = window as any;
    target.isTauri = true;
    const clip = (id: string, preview: string, pinned = false) => ({ id, preview, pinned, originDevice: 'fixture', capturedAt: 1780000000000, observedAt: 1780000000000, provenance: 'live', sourceId: 'editor', sourceName: 'Editor', attribution: 'confirmed', kind: 'text', localOnly: true, textHash: id, imageHash: null, htmlHash: null, rtfHash: null, files: [], updatedAt: 1 });
    const state = target.__fixture = {
      calls: [] as { command: string; args: any }[],
      items: [clip('first', 'Most recent clip'), clip('second', 'Pinned command', true), clip('third', 'Earlier note'), ...Array.from({ length: older }, (_, i) => clip(`older-${i}`, `Older clip ${i}`))],
      callbacks: {} as Record<number, Function>, events: {} as Record<string, number>, next: 1,
      savePath: null as string | null, failExport: false, failCopy: false, waitCopy: false, finishCopy: null as Function | null,
      theme: 'light', holdNextQuery: false, finishQuery: null as (() => void) | null,
    };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label } },
      transformCallback(callback: Function) { const id = state.next++; state.callbacks[id] = callback; return id; },
      unregisterCallback(id: number) { delete state.callbacks[id]; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'get_settings': return { theme: state.theme, background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'query_history': {
            const items = state.items.filter(item => (!args.query.pinned || item.pinned) && item.preview.toLowerCase().includes(args.query.text.toLowerCase()));
            const result = { blocks: items.slice(args.query.offset, args.query.offset + args.query.limit), total: items.length };
            if (state.holdNextQuery) {
              state.holdNextQuery = false;
              await new Promise<void>(resolve => { state.finishQuery = resolve; });
            }
            return result;
          }
          case 'history_stats': return { total: 3, pinned: 1, text: 3, image: 0, files: 0, bytes: 24, sources: [] };
          case 'capture_status': return 'Test bridge';
          case 'read_payload': return Array.from(new TextEncoder().encode(state.items.find(item => item.id === args.hash)?.preview || ''));
          case 'plugin:dialog|save': return state.savePath;
          case 'export_archive': if (state.failExport) throw 'Disk is full'; return;
          case 'copy_block': if (state.failCopy) throw 'Clipboard is busy'; if (state.waitCopy) await new Promise(resolve => { state.finishCopy = resolve; }); return;
          case 'update_block': { const item = state.items.find(item => item.id === args.id)!; item.pinned = args.pinned; return; }
          case 'plugin:event|listen': state.events[args.event] = args.handler; return state.next++;
          default: return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  }, { label, older });
}
const calls = (page: Page, command: string) => page.evaluate(command => (window as any).__fixture.calls.filter((call: any) => call.command === command), command);
async function panelEvent(page: Page, event: 'side-panel-opened' | 'side-panel-hidden' | 'history-changed' = 'side-panel-opened') {
  await page.evaluate(event => { const state = (window as any).__fixture; state.callbacks[state.events[event]]({ event, payload: null }); }, event);
}

test('export cancellation is silent, success follows writing, and errors stay visible', async ({ page }) => {
  await desktop(page, 'main'); await page.goto('/');
  const exportButton = page.getByRole('button', { name: 'Export history' }); await expect(exportButton).toBeEnabled();
  await exportButton.click(); await expect(exportButton).toBeEnabled();
  expect(await calls(page, 'export_archive')).toHaveLength(0);
  await expect(page.getByText('History exported', { exact: true })).toHaveCount(0);
  await page.evaluate(() => { (window as any).__fixture.savePath = 'D:\\history.scclip'; });
  await exportButton.click(); await expect(page.getByRole('status')).toHaveText('History exported');
  await page.evaluate(() => { (window as any).__fixture.savePath = null; });
  await exportButton.click(); await expect(exportButton).toBeEnabled();
  await expect(page.getByText('History exported', { exact: true })).toHaveCount(0);
  await page.evaluate(() => { const state = (window as any).__fixture; state.savePath = 'D:\\history.scclip'; state.failExport = true; });
  await exportButton.click(); await expect(page.getByRole('alert')).toContainText('Disk is full');
});

test('native window label selects the panel and main can open side', async ({ page }) => {
  await desktop(page, 'main'); await page.goto('/?panel=side');
  await expect(page.getByRole('main', { name: 'Main panel' })).toBeVisible();
  await page.getByRole('button', { name: 'Open side panel' }).click();
  expect(await calls(page, 'open_side_panel')).toHaveLength(1);
});

test('click copies once and closes only after clipboard success', async ({ page }) => {
  await desktop(page); await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/');
  await expect(page.getByRole('main', { name: 'Side panel' })).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await page.evaluate(() => { (window as any).__fixture.waitCopy = true; });
  await page.getByRole('button', { name: 'Copy clip: Pinned command', exact: true }).click();
  await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
  await page.evaluate(() => { (window as any).__fixture.finishCopy(); });
  await expect.poll(() => calls(page, 'plugin:window|hide')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args).toEqual({ id: 'second', plain: false, path: false });
});

test('arrows select clips, Ctrl+Enter uses plain text, and copy errors keep the panel open', async ({ page }) => {
  await desktop(page); await page.goto('/?panel=side');
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await page.keyboard.press('ArrowDown'); await page.keyboard.press('Control+Enter');
  await expect.poll(() => calls(page, 'plugin:window|hide')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args).toEqual({ id: 'second', plain: true, path: false });
  await page.evaluate(() => { (window as any).__fixture.failCopy = true; });
  await page.keyboard.press('Enter'); await expect(page.getByRole('alert')).toHaveText('Clipboard is busy');
  expect(await calls(page, 'plugin:window|hide')).toHaveLength(1);
});

test('search, pinned tab, pin menu, reopen, Escape and main panel controls work', async ({ page }) => {
  await desktop(page); await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/?panel=side');
  const search = page.getByRole('textbox', { name: 'Search clips' }); await expect(search).toBeEnabled();
  await search.fill('earlier'); await expect(page.locator('.side-clip')).toHaveCount(1);
  await page.getByRole('button', { name: 'Copy clip: Earlier note', exact: true }).focus();
  await page.keyboard.press('Shift+F10'); await page.keyboard.press('End');
  await expect(page.getByRole('menuitem', { name: 'Pin', exact: true })).toBeFocused(); await page.keyboard.press('Enter');
  await expect(page.locator('.side-clip').getByRole('button', { name: 'Unpin clip' })).toBeVisible();
  await page.getByRole('button', { name: 'Clear search' }).click();
  await page.getByRole('tab', { name: 'Pinned', exact: true }).click(); await expect(page.locator('.side-clip')).toHaveCount(2);
  await panelEvent(page); await expect(search).toHaveValue(''); await expect(search).toBeFocused();
  await expect(page.getByRole('tab', { name: 'Recent', exact: true })).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('.side-clip')).toHaveCount(3);
  await page.keyboard.press('Escape'); await expect.poll(() => calls(page, 'plugin:window|hide')).toHaveLength(1);
  await page.getByRole('button', { name: 'Open main panel', exact: true }).click();
  expect(await calls(page, 'open_main_panel')).toHaveLength(1);
});

test('reopening returns the scrolled list to the top and Enter copies its first clip', async ({ page }) => {
  await desktop(page, 'side', 12);
  await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/');
  const search = page.getByRole('textbox', { name: 'Search clips' });
  const list = page.getByRole('region', { name: 'Clipboard history' });
  const first = list.locator('.side-clip').first();
  await expect(search).toBeFocused();
  await page.getByRole('button', { name: 'Copy clip: Older clip 11', exact: true }).focus();
  await expect.poll(() => list.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  await page.keyboard.press('Escape'); await expect.poll(() => calls(page, 'plugin:window|hide')).toHaveLength(1);

  await panelEvent(page);
  await expect(first).toHaveAttribute('aria-current', 'true');
  await expect.poll(() => list.evaluate(el => el.scrollTop)).toBe(0);
  await expect(first).toBeInViewport(); await expect(search).toBeFocused();
  await page.keyboard.press('Enter');
  await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args.id).toBe('first');
});

test('focus restoration and an overlapping history refresh cannot select an older clip on reopen', async ({ page }) => {
  await desktop(page); await page.goto('/');
  const search = page.getByRole('textbox', { name: 'Search clips' });
  await expect(search).toBeFocused();
  await page.getByRole('button', { name: 'Copy clip: Earlier note', exact: true }).focus();
  await page.evaluate(() => { (window as any).__fixture.holdNextQuery = true; });
  await panelEvent(page);
  // A retained WebView can restore focus to the previous clip before IPC returns.
  await page.evaluate(() => {
    const previous = document.querySelector<HTMLButtonElement>('#side-clip-third .side-copy');
    previous?.blur(); previous?.focus();
  });
  await page.evaluate(() => {
    const state = (window as any).__fixture;
    state.items.unshift({ ...state.items[0], id: 'newest', preview: 'Just copied' });
  });
  await panelEvent(page, 'history-changed');
  await expect(page.locator('#side-clip-newest')).toHaveAttribute('aria-current', 'true');
  await page.evaluate(() => { (window as any).__fixture.finishQuery(); });
  await expect(search).toBeFocused(); await expect(page.locator('#side-clip-newest')).toHaveAttribute('aria-current', 'true');
  await page.keyboard.press('Enter');
  await expect.poll(() => calls(page, 'copy_block')).toHaveLength(1);
  expect((await calls(page, 'copy_block'))[0].args.id).toBe('newest');
});

test('hiding the side panel clears rendered clips and reopening reloads cleanly', async ({ page }) => {
  await desktop(page); await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/');
  await expect(page.locator('.side-clip')).toHaveCount(3);
  await panelEvent(page, 'side-panel-hidden');
  await expect(page.locator('.side-clip')).toHaveCount(0);
  await panelEvent(page, 'side-panel-opened');
  await expect(page.locator('.side-clip')).toHaveCount(3);
  await expect(page.getByRole('textbox', { name: 'Search clips' })).toBeFocused();
  await expect(page.locator('#side-clip-first')).toHaveAttribute('aria-current', 'true');
});

test('side menu stays within a small panel and Enter on pin never copies', async ({ page }) => {
  await desktop(page); await page.setViewportSize({ width: 320, height: 400 }); await page.goto('/?panel=side');
  const card = page.locator('.side-clip').first(); await expect(card).toBeVisible();
  await card.getByRole('button', { name: 'Pin clip', exact: true }).focus(); await page.keyboard.press('Enter');
  await expect(card.getByRole('button', { name: 'Unpin clip', exact: true })).toBeVisible();
  expect(await calls(page, 'copy_block')).toHaveLength(0);
  await card.dispatchEvent('contextmenu', { clientX: 318, clientY: 398 });
  const bounds = await page.getByRole('menu').boundingBox(); expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(312); expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(392);
  await page.keyboard.press('Escape'); await expect(card.getByRole('button', { name: 'Copy clip: Most recent clip', exact: true })).toBeFocused();
  expect(await calls(page, 'plugin:window|hide')).toHaveLength(0);
});

test('browser side preview uses the same saved history and inline images', async ({ page }) => {
  await page.addInitScript(() => {
    (window as any).__writes = [];
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { async write(items: ClipboardItem[]) { (window as any).__writes.push(items.map(item => item.types)); }, async writeText(text: string) { (window as any).__writes.push(text); } } });
  });
  await page.goto('/'); await page.getByRole('button', { name: /New clip/ }).click();
  await page.getByRole('textbox', { name: 'Clip text' }).fill('Shared history between panels');
  await page.getByRole('button', { name: 'Save clip', exact: true }).click();
  await expect(page.locator('.clip-card')).toHaveCount(1);
  const image = await page.evaluate(async () => { const canvas = document.createElement('canvas'); canvas.width = 160; canvas.height = 70; const ctx = canvas.getContext('2d')!; ctx.fillStyle = '#45715b'; ctx.fillRect(0, 0, 160, 70); return [...new Uint8Array(await (await new Promise<Blob>(resolve => canvas.toBlob(blob => resolve(blob!), 'image/png'))).arrayBuffer())]; });
  await page.locator('input[type=file][accept="image/png,image/jpeg,image/webp,image/gif"]').setInputFiles({ name: 'image.png', mimeType: 'image/png', buffer: Buffer.from(image) });
  await expect(page.locator('.clip-card')).toHaveCount(2);
  await expect(page.locator('.clip-card').first().locator('.clip-size')).toHaveText(`${image.length} B`);
  await page.setViewportSize({ width: 400, height: 540 }); await page.goto('/?panel=side');
  await expect(page.locator('.side-clip')).toHaveCount(2);
  await expect(page.getByAltText('Clipboard image thumbnail')).toBeVisible();
  await expect(page.locator('.side-clip').first().locator('.clip-size')).toContainText(`${image.length} B`);
  await expect(page.getByRole('button', { name: 'Copy clip: Shared history between panels', exact: true })).toBeVisible();
  await page.getByRole('textbox', { name: 'Search clips' }).focus(); await page.keyboard.press('Control+Enter');
  await expect(page.getByRole('main', { name: 'Side panel' })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__writes)).toEqual([]);
  await page.setViewportSize({ width: 320, height: 400 });
  await page.locator('.side-clip').first().click({ button: 'right' });
  await page.evaluate(() => new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  await expect(page.getByRole('menu')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Open main panel', exact: true }).click();
  await expect(page.getByRole('main', { name: 'Main panel' })).toBeVisible();
});
