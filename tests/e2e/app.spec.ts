import { test, expect } from '@playwright/test';

test('create, search, pin, reload, theme, export, idempotent import, delete', async ({ page }) => {
  const errors: string[] = []; page.on('pageerror', error => errors.push(error.message));
  await page.goto('/'); await expect(page.getByRole('heading', { name: 'A place for everything you copy' })).toBeVisible();
  await page.getByRole('button', { name: 'Create your first clip' }).click();
  const text = 'A'.repeat(650) + '\nhello 中文 :: portable clip';
  await page.getByRole('textbox', { name: 'Clip text' }).fill(text); await page.getByRole('button', { name: 'Save clip', exact: true }).click();
  await expect(page.locator('.clip-card')).toHaveCount(1); await expect(page.locator('.text-preview')).toHaveText(text);
  await page.getByRole('textbox', { name: 'Search clips' }).fill('中'); await expect(page.locator('.clip-card')).toHaveCount(1);
  await page.getByRole('textbox', { name: 'Search clips' }).fill('::'); await expect(page.locator('.clip-card')).toHaveCount(1);
  await page.getByRole('button', { name: 'Pin selected clip', exact: true }).click(); await expect(page.getByRole('button', { name: 'Unpin selected clip', exact: true })).toBeVisible();
  await page.reload(); await expect(page.locator('.clip-card')).toHaveCount(1); await expect(page.getByRole('button', { name: 'Unpin selected clip', exact: true })).toBeVisible();
  await page.getByRole('button', { name: /Preferences/ }).click(); await page.getByRole('button', { name: 'dark', exact: true }).click(); await page.getByRole('button', { name: 'Save preferences' }).click(); await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  const downloadPromise = page.waitForEvent('download'); await page.getByRole('button', { name: 'Export history', exact: true }).click(); const download = await downloadPromise; const path = await download.path();
  await page.locator('input[type=file][accept=".scclip"]').setInputFiles(path!); await expect(page.getByRole('status')).toContainText('0 added'); await expect(page.locator('.clip-card')).toHaveCount(1);
  await page.getByRole('button', { name: 'Delete selected clip', exact: true }).click(); await page.getByRole('button', { name: 'Delete clip', exact: true }).click(); await expect(page.locator('.clip-card')).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('source filters, keyboard selection, and clear retain pinned clips', async ({ page }) => {
  await page.goto('/'); await page.getByRole('button', { name: 'Create your first clip' }).click(); await page.getByRole('textbox', { name: 'Clip text' }).fill('keep this command'); await page.getByRole('button', { name: 'Save clip', exact: true }).click();
  await page.getByRole('button', { name: 'Pin selected clip', exact: true }).click();
  await page.getByRole('button', { name: /New clip/ }).click(); await page.getByRole('textbox', { name: 'Clip text' }).fill('remove this command'); await page.getByRole('button', { name: 'Save clip', exact: true }).click();
  await page.getByRole('combobox', { name: 'Filter by source app' }).selectOption('superclipboard'); await expect(page.locator('.clip-card')).toHaveCount(2);
  await page.getByRole('textbox', { name: 'Search clips' }).fill('keep'); await expect(page.locator('.clip-card')).toHaveCount(1);
  await page.getByRole('button', { name: 'Clear filters' }).click(); await expect(page.locator('.clip-card')).toHaveCount(2);
  await page.getByRole('button', { name: /Preferences/ }).click(); await page.getByRole('button', { name: 'Clear history', exact: true }).click(); await page.getByRole('button', { name: 'Clear unpinned', exact: true }).click(); await expect(page.locator('.clip-card')).toHaveCount(1); await expect(page.locator('.text-preview')).toHaveText('keep this command');
});

test('does not execute pasted markup', async ({ page }) => {
  await page.goto('/'); await page.getByRole('button', { name: 'Create your first clip' }).click(); await page.getByRole('textbox', { name: 'Clip text' }).fill('<img src=x onerror="window.__unsafe = true">'); await page.getByRole('button', { name: 'Save clip', exact: true }).click(); await expect(page.locator('.text-preview')).toContainText('<img'); expect(await page.evaluate(() => '__unsafe' in window)).toBe(false);
});

test('image upload produces a saved preview and survives restart', async ({ page }) => {
  await page.goto('/'); await page.getByRole('button', { name: 'Create your first clip' }).click();
  await page.getByRole('button', { name: 'Add image', exact: true }).click();
  const bytes = await page.evaluate(async () => { const canvas = document.createElement('canvas'); canvas.width = 40; canvas.height = 30; const ctx = canvas.getContext('2d')!; ctx.fillStyle = '#35694f'; ctx.fillRect(0,0,40,30); const blob = await new Promise<Blob>(resolve => canvas.toBlob(blob => resolve(blob!), 'image/png')); return Array.from(new Uint8Array(await blob.arrayBuffer())); });
  await page.locator('input[type=file][accept="image/png,image/jpeg,image/webp,image/gif"]').setInputFiles({ name: 'test.png', mimeType: 'image/png', buffer: Buffer.from(bytes) });
  await expect(page.getByAltText('Saved clipboard image')).toBeVisible(); expect(await page.getByAltText('Saved clipboard image').evaluate(image => (image as HTMLImageElement).naturalWidth)).toBe(40);
  await page.reload(); await expect(page.getByAltText('Saved clipboard image')).toBeVisible();
});

test('two browser tabs serialize history writes without losing either clip', async ({ page, context }) => {
  await page.goto('/'); const second = await context.newPage(); await second.goto('/');
  const errors: string[] = []; for (const tab of [page, second]) tab.on('pageerror', error => errors.push(error.message));
  for (let round = 0; round < 3; round++) {
    for (const tab of [page, second]) { await tab.getByRole('button', { name: /New clip/ }).click(); }
    await page.getByRole('textbox', { name: 'Clip text' }).fill(`first tab clip ${round}`); await second.getByRole('textbox', { name: 'Clip text' }).fill(`second tab clip ${round}`);
    await Promise.all([page.getByRole('button', { name: 'Save clip', exact: true }).click(), second.getByRole('button', { name: 'Save clip', exact: true }).click()]);
    await expect(page.locator('.clip-card')).toHaveCount((round + 1) * 2); await expect(second.locator('.clip-card')).toHaveCount((round + 1) * 2);
    await expect(page.getByRole('dialog')).toHaveCount(0); await expect(second.getByRole('dialog')).toHaveCount(0);
  }
  await page.reload(); await expect(page.locator('.clip-card')).toHaveCount(6); expect(errors).toEqual([]);
});
