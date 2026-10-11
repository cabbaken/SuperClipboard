import { test, expect, type Page } from '@playwright/test';
async function desktop(page: Page, failStatus = false) {
  await page.addInitScript((failStatus) => {
    const target = window as any; target.isTauri = true;
    const peer = { id: 'peer', name: 'Laptop', address: '192.168.1.20:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' };
    const state = target.__lan = { calls: [] as any[], failSync: false, pendingPair: false, status: { deviceId: 'local', config: { enabled: false, name: 'Desktop', port: 45877, syncOnStartup: true }, addresses: ['127.0.0.1:45877', '192.168.1.10:45877'], peers: [] as any[], pending: [] as any[], running: false, message: '' } };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } }, transformCallback() { return 1; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'query_history': return { blocks: [], total: 0 };
          case 'history_stats': return { total: 0, pinned: 0, text: 0, image: 0, files: 0, bytes: 0, sources: [] };
          case 'capture_status': return 'Test desktop bridge';
          case 'lan_status': if (failStatus) throw 'LAN device identity is damaged'; return structuredClone(state.status);
          case 'lan_configure': state.status.config = args.config; state.status.running = args.config.enabled; return;
          case 'lan_invite': return 'scpair1:test-code';
          case 'lan_pair': if (state.pendingPair) return { paired: false, name: 'Laptop', id: 'peer' }; state.status.peers = [peer]; return { paired: true, name: 'Laptop', id: 'peer' };
          case 'lan_approve': state.status.pending = []; state.status.peers = [peer]; return;
          case 'lan_reject': state.status.pending = []; return;
          case 'lan_forget': state.status.peers = []; return;
          case 'lan_address': state.status.peers[0].address = args.address; return;
          case 'lan_sync': if (state.failSync) throw 'Source offline or blocked by firewall'; state.status.peers[0].lastSync = Date.now(); return { received: 3, sent: 2 };
          case 'lan_discover': return [{ id: 'peer', name: 'Laptop', address: '192.168.1.20:45877' }];
          case 'plugin:event|listen': return 1;
        }
      },
    };
    target.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  }, failStatus);
  await page.goto('/'); await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
}
async function enable(page: Page) { await page.getByLabel('Enable LAN sharing', { exact: true }).check(); await page.getByRole('button', { name: 'Save LAN settings' }).click(); await expect(page.getByRole('button', { name: 'Create pairing code' })).toBeVisible(); }
const calls = (page: Page, command: string) => page.evaluate(command => (window as any).__lan.calls.filter((c: any) => c.command === command), command);
test('LAN is opt-in and settings, invitation address, pairing, sync and removal work', async ({ page }) => {
  await desktop(page); await expect(page.getByLabel('Enable LAN sharing', { exact: true })).not.toBeChecked(); await expect(page.getByRole('button', { name: 'Create pairing code' })).toHaveCount(0);
  await enable(page); await expect(page.getByLabel("This computer's address")).toHaveValue('192.168.1.10:45877');
  await expect(page.getByText('Use a reachable LAN or Tailscale IPv4 address and port.', { exact: false })).toBeVisible();
  await page.getByLabel("This computer's address").fill('100.101.102.103:45877');
  await page.getByRole('button', { name: 'Create pairing code' }).click(); await expect(page.getByLabel('Pairing code', { exact: true })).toHaveValue('scpair1:test-code');
  expect((await calls(page, 'lan_invite'))[0].args.address).toBe('100.101.102.103:45877');
  await page.getByLabel('Address override', { exact: true }).fill('100.64.10.20:45877');
  await page.getByLabel('Code from the other computer').fill('scpair1:other'); await page.getByRole('button', { name: 'Connect with code' }).click();
  expect((await calls(page, 'lan_pair'))[0].args.address).toBe('100.64.10.20:45877');
  await expect(page.getByRole('status')).toHaveText('Paired with Laptop');
  await page.getByRole('button', { name: 'Sync now with Laptop' }).click(); await expect(page.getByRole('status')).toHaveText('3 received · 2 sent'); expect(await calls(page, 'copy_block')).toHaveLength(0);
  await page.getByLabel('Address for Laptop').fill('100.64.10.30:45877'); await page.getByRole('button', { name: 'Update address' }).click(); expect((await calls(page, 'lan_address'))[0].args.address).toBe('100.64.10.30:45877');
  await page.getByRole('button', { name: 'Remove Laptop' }).click(); await expect(page.getByText('No paired computers yet.')).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('lan-light.png') });
});
test('pairing waits for approval and an offline peer reports an actionable error', async ({ page }) => {
  await desktop(page); await enable(page);
  await page.evaluate(() => { (window as any).__lan.pendingPair = true; });
  await page.getByLabel('Code from the other computer').fill('scpair1:other'); await page.getByRole('button', { name: 'Connect with code' }).click();
  await expect(page.getByRole('button', { name: 'Finish pairing' })).toBeVisible(); await expect(page.getByRole('status')).toContainText('Approve this device on Laptop');
  await page.evaluate(() => { (window as any).__lan.pendingPair = false; }); await page.getByRole('button', { name: 'Finish pairing' }).click();
  await page.evaluate(() => { (window as any).__lan.failSync = true; }); await page.getByRole('button', { name: 'Sync now with Laptop' }).click();
  await expect(page.getByRole('alert')).toContainText('Source offline or blocked by firewall'); await expect(page.getByRole('button', { name: 'Sync now with Laptop' })).toBeEnabled();
  await page.getByLabel('Enable LAN sharing', { exact: true }).uncheck(); await page.getByRole('button', { name: 'Save LAN settings' }).click(); await expect(page.getByRole('button', { name: 'Sync now with Laptop' })).toHaveCount(0);
});
test('inbound approval binds the displayed device key and discovery never approves devices', async ({ page }) => {
  await desktop(page); await enable(page); await page.getByRole('button', { name: 'Find nearby computers' }).click();
  await expect(page.getByText('Laptop · 192.168.1.20:45877 · pairing code required')).toBeVisible(); expect(await calls(page, 'lan_approve')).toHaveLength(0);
  await page.evaluate(() => { (window as any).__lan.status.pending = [{ id: 'peer', name: 'Laptop', address: '192.168.1.20:45877', publicKey: 'cd'.repeat(32), expires: Date.now() + 100000 }]; });
  await page.getByRole('button', { name: 'Close dialog' }).click(); await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await page.getByRole('button', { name: 'Approve Laptop' }).click(); expect((await calls(page, 'lan_approve'))[0].args).toEqual({ id: 'peer', key: 'cd'.repeat(32) });
  await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; }); await page.setViewportSize({ width: 740, height: 700 }); await page.screenshot({ path: test.info().outputPath('lan-dark-narrow.png') });
});
test('browser edition explains the native LAN requirement', async ({ page }) => {
  await page.goto('/'); await page.getByRole('button', { name: 'Devices & sync', exact: true }).click(); await expect(page.getByText('LAN sharing is available in the desktop app.', { exact: false })).toBeVisible(); await expect(page.getByRole('button', { name: 'Save LAN settings' })).toHaveCount(0);
});
test('a LAN initialization failure leaves the local library available', async ({ page }) => {
  await desktop(page, true); await expect(page.getByRole('dialog').getByRole('alert')).toContainText('LAN device identity is damaged');
  await page.getByRole('button', { name: 'Close dialog' }).click(); await expect(page.getByText('A place for everything you copy')).toBeVisible(); await page.getByRole('button', { name: 'New clip', exact: false }).click(); await expect(page.getByRole('textbox', { name: 'Clip text' })).toBeVisible();
});
