import { test, expect, type Page } from '@playwright/test';

const label = 'Start SuperClipboard when I sign in';
const save = (page: Page) => page.getByRole('button', { name: 'Save preferences', exact: true });
async function preferences(page: Page) { await page.getByRole('button', { name: /Preferences/ }).click(); }
async function fixture(page: Page, holdRead = false) {
  await page.addInitScript(({ holdRead }) => {
    const target = window as any; target.isTauri = true;
    const state = target.__startupFixture = { calls: [] as any[], failRead: false, failSave: false, holdRead, releaseRead: () => {} };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } }, transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'startup_enabled':
            if (state.holdRead) await new Promise<void>(resolve => { state.releaseRead = resolve; });
            if (state.failRead) throw 'Access denied';
            return localStorage.getItem('startup-enabled') === 'true';
          case 'get_settings': return JSON.parse(localStorage.getItem('startup-preferences') || '{"theme":"light","background":"","paused":false,"retention":1000,"excludedApps":[],"shortcut":"CommandOrControl+Shift+Space"}');
          case 'save_settings':
            if (state.failSave) throw 'Could not change the sign-in startup setting: access denied';
            if (typeof args.startAtLogin === 'boolean') localStorage.setItem('startup-enabled', String(args.startAtLogin));
            localStorage.setItem('startup-preferences', JSON.stringify(args.settings)); return;
          case 'query_history': return { blocks: [], total: 0 };
          case 'history_stats': return { total: 0, pinned: 0, text: 0, image: 0, files: 0, bytes: 0, sources: [] };
          case 'capture_status': return 'Test desktop bridge';
          case 'plugin:event|listen': return 1;
          default: return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  }, { holdRead });
  await page.goto('/'); await expect(page.getByRole('button', { name: /Preferences/ })).toBeEnabled();
}
const saves = (page: Page) => page.evaluate(() => (window as any).__startupFixture.calls.filter((call: any) => call.command === 'save_settings'));

test('startup defaults off and keyboard changes apply only on Save, then persist in both directions', async ({ page }) => {
  await fixture(page); await preferences(page);
  const checkbox = page.getByRole('checkbox', { name: label });
  await expect(checkbox).toBeEnabled(); await expect(checkbox).not.toBeChecked();
  await checkbox.focus(); await page.keyboard.press('Space'); await expect(checkbox).toBeChecked();
  expect(await saves(page)).toHaveLength(0);
  await save(page).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  expect((await saves(page))[0].args.startAtLogin).toBe(true);
  await page.reload(); await preferences(page); await expect(checkbox).toBeChecked();
  await checkbox.uncheck(); await save(page).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.reload(); await preferences(page); await expect(checkbox).not.toBeChecked();
});

test('Cancel and Escape discard a startup change and reopening reads the current system state', async ({ page }) => {
  await fixture(page); await preferences(page);
  const checkbox = page.getByRole('checkbox', { name: label });
  await checkbox.check(); await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await preferences(page); await expect(checkbox).not.toBeChecked();
  await checkbox.check(); await page.keyboard.press('Escape'); await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await saves(page)).toHaveLength(0);
  await page.evaluate(() => localStorage.setItem('startup-enabled', 'true'));
  await preferences(page); await expect(checkbox).toBeChecked();
});

test('saving an already enabled setting refreshes the portable startup target; pause does not change startup', async ({ page }) => {
  await fixture(page); await page.evaluate(() => localStorage.setItem('startup-enabled', 'true'));
  await preferences(page); await expect(page.getByRole('checkbox', { name: label })).toBeChecked();
  await save(page).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  expect((await saves(page))[0].args.startAtLogin).toBe(true);
  await page.getByRole('button', { name: 'Pause capture', exact: true }).click();
  const calls = await saves(page); expect(calls).toHaveLength(2);
  expect(calls[1].args).not.toHaveProperty('startAtLogin');
  expect(calls[0].args.settings).not.toHaveProperty('startAtLogin');
});

test('unreadable startup settings allow unrelated saves and can be retried', async ({ page }) => {
  await fixture(page); await page.evaluate(() => { (window as any).__startupFixture.failRead = true; });
  await preferences(page); const checkbox = page.getByRole('checkbox', { name: label });
  await expect(checkbox).toBeDisabled(); await expect(page.getByRole('alert')).toContainText('Access denied');
  await save(page).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  expect((await saves(page))[0].args).not.toHaveProperty('startAtLogin');
  await preferences(page); await expect(checkbox).toBeDisabled();
  await page.evaluate(() => { (window as any).__startupFixture.failRead = false; });
  await page.getByRole('button', { name: 'Retry startup check' }).click();
  await expect(checkbox).toBeEnabled(); await expect(page.getByRole('alert')).toHaveCount(0);
});

test('a failed startup change keeps Preferences open and can be corrected', async ({ page }) => {
  await fixture(page); await preferences(page);
  const checkbox = page.getByRole('checkbox', { name: label }); await checkbox.check();
  await page.evaluate(() => { (window as any).__startupFixture.failSave = true; });
  await save(page).click(); await expect(page.getByRole('alert')).toContainText('Could not change');
  await expect(page.getByRole('dialog')).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('startup-enabled'))).toBeNull();
  await checkbox.uncheck(); await expect(page.getByRole('alert')).toHaveCount(0);
  await page.evaluate(() => { (window as any).__startupFixture.failSave = false; });
  await save(page).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('Save waits for the startup read and closing the dialog discards a pending read', async ({ page }) => {
  await fixture(page, true); await preferences(page);
  await expect(save(page)).toBeDisabled(); await expect(page.getByRole('checkbox', { name: label })).toBeDisabled();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.evaluate(() => { const state = (window as any).__startupFixture; state.holdRead = false; state.releaseRead(); });
  await preferences(page); await expect(save(page)).toBeEnabled();
});

test('browser Preferences omit system startup controls', async ({ page }) => {
  await page.goto('/'); await preferences(page);
  await expect(page.getByRole('checkbox', { name: label })).toHaveCount(0);
  await expect(save(page)).toBeEnabled();
});

test('startup controls and Save remain usable at the minimum window size in both themes', async ({ page }) => {
  await page.setViewportSize({ width: 740, height: 560 }); await fixture(page); await preferences(page);
  for (const theme of ['light', 'dark']) {
    await page.getByRole('button', { name: theme, exact: true }).click();
    const checkbox = page.getByRole('checkbox', { name: label }); await checkbox.focus();
    await expect(checkbox).toBeInViewport(); await expect(save(page)).toBeInViewport();
    expect(await page.getByRole('dialog').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await page.screenshot({ path: `build/qa/startup-0.1.13/startup-minimum-${theme}.png` });
  }
});
