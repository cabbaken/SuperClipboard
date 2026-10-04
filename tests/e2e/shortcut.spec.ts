import { test, expect, type Page } from '@playwright/test';

async function desktop(page: Page) {
  await page.addInitScript(() => {
    const target = window as any; target.isTauri = true;
    const state = target.__shortcutFixture = { calls: [] as any[], failSave: false };
    const settings = () => JSON.parse(localStorage.getItem('shortcut-test-settings') || '{"theme":"light","background":"","paused":false,"retention":1000,"excludedApps":[],"shortcut":"CommandOrControl+Shift+Space"}');
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } }, transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'get_settings': return settings();
          case 'save_settings': if (state.failSave) throw 'Shortcut could not be registered. Choose another combination.'; localStorage.setItem('shortcut-test-settings', JSON.stringify(args.settings)); return;
          case 'query_history': return { blocks: [], total: 0 };
          case 'history_stats': return { total: 0, pinned: 0, text: 0, image: 0, files: 0, bytes: 0, sources: [] };
          case 'capture_status': return 'Test desktop bridge';
          case 'plugin:event|listen': return 1;
          default: return;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  });
  await page.goto('/'); await expect(page.getByRole('button', { name: /Preferences/ })).toBeVisible();
}
const editor = (page: Page) => page.getByRole('button', { name: 'Change global shortcut' });
const saves = (page: Page) => page.evaluate(() => (window as any).__shortcutFixture.calls.filter((call: any) => call.command === 'save_settings'));
async function openPreferences(page: Page) { await page.getByRole('button', { name: /Preferences/ }).click(); await expect(editor(page)).toBeVisible(); }

test('records a combination, applies it on Save, and shows it after reload', async ({ page }) => {
  await desktop(page); await openPreferences(page);
  await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
  await editor(page).click(); await expect(page.getByRole('button', { name: 'Save preferences' })).toBeDisabled();
  await page.keyboard.press('Control+Shift+j'); await expect(editor(page)).toHaveText('Ctrl + Shift + J');
  expect(await saves(page)).toHaveLength(0);
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect((await saves(page))[0].args.settings.shortcut).toBe('Control+Shift+KeyJ');
  await page.reload(); await openPreferences(page); await expect(editor(page)).toHaveText('Ctrl + Shift + J');
});

test('Escape and Tab stop recording; app shortcuts are captured without opening app actions', async ({ page }) => {
  await desktop(page); await openPreferences(page); await editor(page).click();
  await page.keyboard.press('Escape'); await expect(page.getByRole('dialog')).toBeVisible();
  await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
  await editor(page).click(); await page.keyboard.press('Tab'); await expect(editor(page)).toHaveAttribute('aria-pressed', 'false');
  await editor(page).focus(); await page.keyboard.press('Enter'); await expect(editor(page)).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Control+n'); await expect(editor(page)).toHaveText('Ctrl + N');
  await expect(page.getByRole('textbox', { name: 'Clip text' })).toHaveCount(0);
  await editor(page).click(); await page.keyboard.press('Control+k'); await expect(editor(page)).toHaveText('Ctrl + K');
  await expect(editor(page)).toBeFocused();
  await editor(page).click(); await page.keyboard.press('Control+,'); await expect(editor(page)).toHaveText('Ctrl + ,');
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  expect(await saves(page)).toHaveLength(0);
  await openPreferences(page); await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
});

test('invalid typing stays in recording and reset/cancel preserve the saved shortcut', async ({ page }) => {
  await desktop(page); await openPreferences(page); await editor(page).click(); await page.keyboard.press('a');
  await expect(page.getByText('Include Ctrl, Alt, or the Windows/Command key.')).toBeVisible();
  await expect(editor(page)).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Alt+Shift+j'); await expect(editor(page)).toHaveText('Alt + Shift + J');
  await page.getByRole('button', { name: 'Save preferences' }).click(); await openPreferences(page);
  await page.getByRole('button', { name: 'Reset default' }).click(); await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
  await page.getByRole('button', { name: 'Cancel', exact: true }).click(); await openPreferences(page);
  await expect(editor(page)).toHaveText('Alt + Shift + J');
  await page.getByRole('button', { name: 'Reset default' }).click(); await page.getByRole('button', { name: 'Save preferences' }).click();
  await openPreferences(page); await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
});

test('registration failure leaves Preferences open and can be corrected', async ({ page }) => {
  await desktop(page); await openPreferences(page); await editor(page).click(); await page.keyboard.press('Control+Alt+j');
  await page.evaluate(() => { (window as any).__shortcutFixture.failSave = true; });
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await expect(page.getByRole('alert')).toContainText('Shortcut could not be registered');
  await expect(page.getByRole('dialog')).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('shortcut-test-settings'))).toBeNull();
  await editor(page).click(); await page.keyboard.press('Control+Alt+h'); await expect(page.getByRole('alert')).toHaveCount(0);
  await page.evaluate(() => { (window as any).__shortcutFixture.failSave = false; });
  await page.getByRole('button', { name: 'Save preferences' }).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  await openPreferences(page); await expect(editor(page)).toHaveText('Ctrl + Alt + H');
});

test('recorded Enter does not reactivate recording or save preferences accidentally', async ({ page }) => {
  await desktop(page); await openPreferences(page); await editor(page).click(); await page.keyboard.press('Control+Enter');
  await expect(editor(page)).toHaveText('Ctrl + Enter'); await expect(editor(page)).toHaveAttribute('aria-pressed', 'false');
  expect(await saves(page)).toHaveLength(0); await expect(page.getByRole('dialog')).toBeVisible();
});

test('typed Alt+Space is saved without recording and persists after reload', async ({ page }) => {
  await desktop(page); await openPreferences(page);
  await page.getByRole('button', { name: 'Type shortcut', exact: true }).click();
  const text = page.getByRole('textbox', { name: 'Global shortcut text' });
  await expect(text).toBeFocused(); await expect(text).toHaveValue('CommandOrControl+Shift+Space');
  await text.fill('Alt+Space'); await expect(editor(page)).toHaveText('Alt + Space');
  await expect(editor(page)).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('Enter'); expect(await saves(page)).toHaveLength(0);
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.getByRole('button', { name: 'Save preferences' }).click();
  expect((await saves(page))[0].args.settings.shortcut).toBe('Alt+Space');
  await page.reload(); await openPreferences(page); await expect(editor(page)).toHaveText('Alt + Space');
  await page.getByRole('button', { name: 'Type shortcut', exact: true }).click();
  await expect(text).toHaveValue('Alt+Space');
});

test('manual entry supports cancel, reset, and switching back to recording', async ({ page }) => {
  await desktop(page); await openPreferences(page);
  await page.getByRole('button', { name: 'Type shortcut', exact: true }).click();
  await page.getByRole('textbox', { name: 'Global shortcut text' }).fill('Alt+Space');
  await page.keyboard.press('Escape'); await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await saves(page)).toHaveLength(0); await openPreferences(page);
  await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
  await page.getByRole('button', { name: 'Type shortcut', exact: true }).click();
  await page.getByRole('textbox', { name: 'Global shortcut text' }).fill('Alt+Space');
  await page.getByRole('button', { name: 'Reset default' }).click();
  await expect(page.getByRole('textbox', { name: 'Global shortcut text' })).toHaveCount(0);
  await expect(editor(page)).toHaveText('Ctrl + Shift + Space');
  await page.getByRole('button', { name: 'Type shortcut', exact: true }).click();
  await editor(page).click(); await page.keyboard.press('Control+Shift+j');
  await expect(editor(page)).toHaveText('Ctrl + Shift + J');
  await expect(page.getByRole('textbox', { name: 'Global shortcut text' })).toHaveCount(0);
});

test('typed shortcut errors remain in Preferences and editing permits a retry', async ({ page }) => {
  await desktop(page); await openPreferences(page);
  await page.getByRole('button', { name: 'Type shortcut', exact: true }).click();
  await page.getByRole('textbox', { name: 'Global shortcut text' }).fill('Alt+Space');
  await page.evaluate(() => { (window as any).__shortcutFixture.failSave = true; });
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await expect(page.getByRole('alert')).toContainText('Shortcut could not be registered');
  await expect(page.getByRole('dialog')).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('shortcut-test-settings'))).toBeNull();
  await page.getByRole('textbox', { name: 'Global shortcut text' }).fill('Alt+Shift+Space');
  await expect(page.getByRole('alert')).toHaveCount(0);
  await page.evaluate(() => { (window as any).__shortcutFixture.failSave = false; });
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect((await saves(page))[1].args.settings.shortcut).toBe('Alt+Shift+Space');
});
