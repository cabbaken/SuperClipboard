import { test, expect, type Page } from '@playwright/test';
async function desktop(page: Page, failStatus = false) {
  await page.addInitScript((failStatus) => {
    const target = window as any; target.isTauri = true;
    const peer = { id: 'peer', name: 'Laptop', address: '192.168.1.20:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' };
    const callbacks = new Map<number, (event: any) => void>(); let callbackId = 0;
    const listeners: { event: string; handler: number }[] = [];
    const state = target.__lan = { calls: [] as any[], blocks: [] as any[], groupPeers: [] as any[], blocked: [] as string[], failSync: false, pendingPair: false, emit(event: string) { for (const listener of listeners.filter(l => l.event === event)) callbacks.get(listener.handler)?.({ event, id: 1, payload: null }); }, status: { deviceId: 'local', config: { enabled: false, name: 'Desktop', port: 45877, syncOnStartup: true }, addresses: ['127.0.0.1:45877', '192.168.1.10:45877'], peers: [] as any[], pending: [] as any[], running: false, message: '' } };
    target.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' } }, transformCallback(callback: (event: any) => void) { callbacks.set(++callbackId, callback); return callbackId; },
      async invoke(command: string, args: any) {
        state.calls.push({ command, args });
        switch (command) {
          case 'get_settings': return { theme: 'light', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
          case 'query_history': return { blocks: structuredClone(state.blocks), total: state.blocks.length };
          case 'history_stats': return { total: state.blocks.length, pinned: 0, text: state.blocks.length, image: 0, files: 0, bytes: 0, sources: [] };
          case 'capture_status': return 'Test desktop bridge';
          case 'lan_status': if (failStatus) throw 'LAN device identity is damaged'; for (const member of state.groupPeers) { if (!state.blocked.includes(member.id) && !state.status.peers.some(peer => peer.id === member.id)) state.status.peers.push(structuredClone(member)); } return structuredClone(state.status);
          case 'plugin:dialog|open': return (state as any).databasePath ?? null;
          case 'recovery_preview_identity': return { id: 'old-identity', publicKey: 'cd'.repeat(32), matchingClips: 2 };
          case 'recovery_stage_identity': (state.status as any).recovery.restartRequired = true; return;
          case 'recovery_cancel_identity': (state.status as any).recovery.restartRequired = false; return;
          case 'recovery_restart': return;
          case 'recovery_preview_files': return structuredClone((state as any).filePages?.[args.offset] || (state as any).filePreview);
          case 'recovery_files': if ((state as any).recoveryError) throw (state as any).recoveryError; (state.status as any).recovery.claims = [{ origin: args.origin, version: 'review-1', count: args.selected.length }]; return (state.status as any).recovery.claims[0];
          case 'recovery_stop_claim': (state.status as any).recovery.claims = []; return;
          case 'recovery_approve': if ((state as any).recoveryError) throw (state as any).recoveryError; (state.status as any).recovery.requests = []; (state.status as any).recovery.routes = [{ origin: args.origin, source: args.source, key: args.key, version: args.version }]; state.status.peers = state.status.peers.filter(p => p.id !== args.origin); return;
          case 'recovery_reject': (state.status as any).recovery.requests = []; return;
          case 'recovery_remove_route': (state.status as any).recovery.routes = []; return;
          case 'lan_configure': state.status.config = args.config; state.status.running = args.config.enabled; return;
          case 'lan_invite': return 'scpair1:test-code';
          case 'lan_pair': if (state.pendingPair) return { paired: false, name: 'Laptop', id: 'peer' }; state.status.peers = [peer]; return { paired: true, name: 'Laptop', id: 'peer' };
          case 'lan_approve': state.status.pending = []; state.status.peers = [peer]; return;
          case 'lan_reject': state.status.pending = []; return;
          case 'lan_forget': state.status.peers = state.status.peers.filter(peer => peer.id !== args.id); state.blocked.push(args.id); return;
          case 'lan_address': state.status.peers.find(peer => peer.id === args.id).address = args.address; return;
          case 'lan_sync': if (state.failSync) throw 'Source offline or blocked by firewall'; state.status.peers.find(peer => peer.id === args.id).lastSync = Date.now(); return { received: 3, sent: 2 };
          case 'lan_discover': return [{ id: 'peer', name: 'Laptop', address: '192.168.1.20:45877' }];
          case 'plugin:event|listen': listeners.push({ event: args.event, handler: args.handler }); return listeners.length;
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
  await page.getByRole('tab', { name: 'Use a code' }).click(); await page.getByText('Use another address', { exact: true }).click();
  await page.getByLabel('Address override', { exact: true }).fill('100.64.10.20:45877');
  await page.getByLabel('Code from the other computer').fill('scpair1:other'); await page.getByRole('button', { name: 'Connect with code' }).click();
  expect((await calls(page, 'lan_pair'))[0].args.address).toBe('100.64.10.20:45877');
  await expect(page.getByRole('status')).toHaveText('Paired with Laptop');
  await page.getByRole('button', { name: 'Sync now with Laptop' }).click(); await expect(page.getByRole('status')).toHaveText('3 received · 2 sent'); expect(await calls(page, 'copy_block')).toHaveLength(0);
  await page.getByText('Connection details', { exact: true }).click(); await page.getByLabel('Address for Laptop').fill('100.64.10.30:45877'); await page.getByRole('button', { name: 'Update address' }).click(); expect((await calls(page, 'lan_address'))[0].args.address).toBe('100.64.10.30:45877');
  await page.getByRole('button', { name: 'Remove Laptop' }).click(); await expect(page.getByText('No paired computers yet.')).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('lan-light.png'), animations: 'disabled' });
});
test('pairing waits for approval and an offline peer reports an actionable error', async ({ page }) => {
  await desktop(page); await enable(page);
  await page.getByRole('tab', { name: 'Use a code' }).click();
  await page.evaluate(() => { (window as any).__lan.pendingPair = true; });
  await page.getByLabel('Code from the other computer').fill('scpair1:other'); await page.getByRole('button', { name: 'Connect with code' }).click();
  await expect(page.getByRole('button', { name: 'Finish pairing' })).toBeVisible(); await expect(page.getByRole('status')).toContainText('Approve this device on Laptop');
  await page.evaluate(() => { (window as any).__lan.pendingPair = false; }); await page.getByRole('button', { name: 'Finish pairing' }).click();
  await page.evaluate(() => { (window as any).__lan.failSync = true; }); await page.getByRole('button', { name: 'Sync now with Laptop' }).click();
  await expect(page.getByRole('alert')).toContainText('Source offline or blocked by firewall'); await expect(page.getByRole('button', { name: 'Sync now with Laptop' })).toBeEnabled();
  await page.getByLabel('Enable LAN sharing', { exact: true }).uncheck(); await page.getByRole('button', { name: 'Save LAN settings' }).click(); await expect(page.getByRole('button', { name: 'Sync now with Laptop' })).toBeDisabled();
});
test('inbound approval binds the displayed device key and discovery never approves devices', async ({ page }) => {
  await desktop(page); await enable(page); await page.getByText('Connection help & nearby discovery', { exact: true }).click(); await page.getByRole('button', { name: 'Find nearby computers' }).click();
  await expect(page.getByText('Laptop · 192.168.1.20:45877 · pairing code required')).toBeVisible(); expect(await calls(page, 'lan_approve')).toHaveLength(0);
  await page.getByRole('tab', { name: 'Use a code' }).click();
  await page.evaluate(() => { const state = (window as any).__lan; state.status.pending = [{ id: 'peer', name: 'Laptop', address: '192.168.1.20:45877', publicKey: 'cd'.repeat(32), expires: Date.now() + 100000 }]; state.emit('lan-changed'); });
  await expect(page.getByRole('region', { name: 'Pairing requests' })).toContainText('cd'.repeat(32));
  await expect(page.getByRole('region', { name: 'Pairing requests' })).toContainText("Approval joins the requesting computer's shared group");
  await page.getByRole('button', { name: 'Approve Laptop' }).click(); expect((await calls(page, 'lan_approve'))[0].args).toEqual({ id: 'peer', key: 'cd'.repeat(32) });
  await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; }); await page.setViewportSize({ width: 740, height: 700 }); await page.screenshot({ path: test.info().outputPath('lan-dark-narrow.png'), animations: 'disabled' });
});
test('browser edition explains the native LAN requirement', async ({ page }) => {
  await page.goto('/'); await page.getByRole('button', { name: 'Devices & sync', exact: true }).click(); await expect(page.getByText('LAN sharing is available in the desktop app.', { exact: false })).toBeVisible(); await expect(page.getByRole('button', { name: 'Save LAN settings' })).toHaveCount(0);
});

async function recoveryState(page: Page) {
  await page.evaluate(() => {
    const state = (window as any).__lan;
    state.status.recovery = { candidates: [{ origin: 'old-identity', count: 2 }], claims: [], requests: [], routes: [], restartRequired: false };
    state.databasePath = '/original/data/history.sqlite3';
    state.filePreview = { origin: 'old-identity', available: 1, unavailable: 1, examples: ['C:\\Files\\original.txt'], problems: ['Changed: other.txt. Copy it again in File Explorer.'], fingerprint: 'reviewed-files', total: 2, offset: 0, clips: [{ id: 'original-clip', paths: ['C:\\Files\\original.txt'], error: null }, { id: 'changed-clip', paths: ['C:\\Files\\other.txt'], error: 'Changed: other.txt. Copy it again in File Explorer.' }] };
    state.emit('lan-changed');
  });
  await page.getByText('Recover this device', { exact: true }).click();
}

test('identity recovery previews the original key and requires closed-instance confirmation before staging', async ({ page }) => {
  await desktop(page); await recoveryState(page);
  await page.getByRole('button', { name: 'Choose original database' }).focus(); await page.keyboard.press('Enter');
  const preview = page.getByRole('region', { name: 'Original identity preview' });
  await expect(preview).toContainText('old-identity'); await expect(preview).toContainText('cd'.repeat(32));
  await expect(page.getByRole('button', { name: 'Prepare identity recovery' })).toBeDisabled();
  expect(await calls(page, 'recovery_stage_identity')).toHaveLength(0);
  await page.getByLabel('The original installation is closed and will stay closed.').check();
  await page.getByRole('button', { name: 'Prepare identity recovery' }).click();
  expect((await calls(page, 'recovery_stage_identity'))[0].args).toEqual({ path: '/original/data/history.sqlite3', id: 'old-identity', publicKey: 'cd'.repeat(32) });
  await expect(page.getByRole('region', { name: 'Recovery awaiting restart' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Restart to recover identity' })).toBeVisible();
  await page.getByRole('button', { name: 'Cancel identity recovery' }).click();
  expect(await calls(page, 'recovery_cancel_identity')).toHaveLength(1);
  expect(await calls(page, 'import_archive')).toHaveLength(0); expect(await calls(page, 'copy_block')).toHaveLength(0);
  await page.getByRole('button', { name: 'Choose original database' }).click();
  await page.getByLabel('The original installation is closed and will stay closed.').check(); await page.getByRole('button', { name: 'Prepare identity recovery' }).click();
  await page.getByRole('button', { name: 'Restart to recover identity' }).click(); expect(await calls(page, 'recovery_restart')).toHaveLength(1);
});

test('cancelled database selection makes no recovery request', async ({ page }) => {
  await desktop(page); await recoveryState(page); await page.evaluate(() => { (window as any).__lan.databasePath = null; });
  await page.getByRole('button', { name: 'Choose original database' }).click();
  expect(await calls(page, 'recovery_preview_identity')).toHaveLength(0); expect(await calls(page, 'recovery_stage_identity')).toHaveLength(0);
  await expect(page.getByRole('region', { name: 'Original identity preview' })).toHaveCount(0);
});

test('replacement recovery reviews local file scope and keeps failed previews reviewable', async ({ page }) => {
  await desktop(page); await recoveryState(page); await page.getByLabel('Old device ID', { exact: true }).selectOption('old-identity');
  await page.getByRole('button', { name: 'Review local files' }).click();
  await expect(page.getByRole('region', { name: 'Local file recovery preview' })).toContainText('1 available file clip · 1 unavailable');
  await expect(page.getByRole('button', { name: 'Recover reviewed files' })).toBeDisabled();
  await page.getByLabel("I recognize this old identity and these are this computer's original files.").check();
  await expect(page.getByRole('button', { name: 'Recover reviewed files' })).toBeDisabled();
  await expect(page.getByLabel('Select file clip C:\\Files\\other.txt')).toBeDisabled();
  await page.getByLabel('Select file clip C:\\Files\\original.txt').check();
  await page.evaluate(() => { (window as any).__lan.recoveryError = 'The recovery preview changed. Review the files again.'; });
  await page.getByRole('button', { name: 'Recover reviewed files' }).click();
  await expect(page.getByRole('alert')).toContainText('preview changed');
  await expect(page.getByRole('button', { name: 'Review local files' })).toBeEnabled();
  await page.evaluate(() => { (window as any).__lan.recoveryError = ''; });
  await page.getByRole('button', { name: 'Review local files' }).click();
  await expect(page.getByRole('button', { name: 'Recover reviewed files' })).toBeDisabled();
  await page.getByLabel("I recognize this old identity and these are this computer's original files.").check(); await page.getByLabel('Select file clip C:\\Files\\original.txt').check(); await page.getByRole('button', { name: 'Recover reviewed files' }).click();
  expect((await calls(page, 'recovery_files')).at(-1)!.args).toEqual({ origin: 'old-identity', selected: ['original-clip'], fingerprint: 'reviewed-files', offset: 0 });
  await expect(page.getByRole('status')).toContainText('approve this replacement on the other computers');
  await expect(page.getByRole('region', { name: 'Recovered file identities' })).toContainText('1 reviewed file clip');
  await page.getByRole('button', { name: 'Stop recovery for old-identity' }).click(); await expect(page.getByRole('region', { name: 'Recovered file identities' })).toHaveCount(0);
  expect(await calls(page, 'copy_block')).toHaveLength(0);
});

test('replacement approval binds the current key and review version and retires the old peer only on approval', async ({ page }) => {
  await desktop(page); await enable(page); await recoveryState(page);
  await page.evaluate(() => {
    const state = (window as any).__lan;
    state.status.peers = [{ id: 'new-source', name: 'Replacement laptop', address: '100.64.1.2:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' }, { id: 'old-identity', name: 'Old laptop', address: '100.64.1.3:45877', publicKey: 'cd'.repeat(32), lastSync: null, error: '' }];
    state.status.recovery.requests = [{ source: 'new-source', key: 'ab'.repeat(32), origin: 'old-identity', version: 'review-1', count: 2 }]; state.emit('lan-changed');
  });
  const request = page.getByRole('region', { name: 'Device recovery approvals' });
  await expect(request).toContainText('each other computer approves separately'); await expect(request).toContainText('ab'.repeat(32));
  expect(await calls(page, 'recovery_approve')).toHaveLength(0); await expect(page.getByRole('button', { name: 'Sync now with Old laptop' })).toBeVisible();
  await request.getByRole('button', { name: 'Approve replacement from Replacement laptop' }).click();
  expect((await calls(page, 'recovery_approve'))[0].args).toEqual({ source: 'new-source', key: 'ab'.repeat(32), origin: 'old-identity', version: 'review-1' });
  await expect(page.getByRole('button', { name: 'Sync now with Old laptop' })).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Approved replacement devices' })).toContainText('Files served by Replacement laptop');
  await page.getByRole('button', { name: 'Remove replacement for old-identity' }).click(); expect((await calls(page, 'recovery_remove_route'))[0].args.origin).toBe('old-identity');
  await page.evaluate(() => { const state = (window as any).__lan; state.status.recovery.requests = [{ source: 'new-source', key: 'ab'.repeat(32), origin: 'old-identity', version: 'review-2', count: 2 }]; state.emit('lan-changed'); });
  await page.getByRole('button', { name: 'Reject replacement' }).click(); expect((await calls(page, 'recovery_reject'))[0].args.version).toBe('review-2');
});

test('expanded recovery wraps long IDs and file paths at the minimum window width', async ({ page }) => {
  await page.setViewportSize({ width: 740, height: 560 }); await desktop(page); await recoveryState(page);
  await page.getByLabel('Old device ID', { exact: true }).selectOption('old-identity'); await page.getByRole('button', { name: 'Review local files' }).click();
  await page.evaluate(() => { const state = (window as any).__lan; state.status.recovery.claims = [{ origin: 'a'.repeat(128), version: 'review', count: 1 }]; state.emit('lan-changed'); });
  const panel = page.getByRole('region', { name: 'Devices & sync', exact: true });
  expect(await panel.evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
  const confirm = page.getByLabel("I recognize this old identity and these are this computer's original files."); await confirm.focus(); await page.keyboard.press('Space');
  await page.getByLabel('Select file clip C:\\Files\\original.txt').check();
  await expect(page.getByRole('button', { name: 'Recover reviewed files' })).toBeEnabled();
  await page.screenshot({ path: test.info().outputPath('recovery-minimum-light.png'), animations: 'disabled' });
  await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
  await page.screenshot({ path: test.info().outputPath('recovery-minimum-dark.png'), animations: 'disabled' });
});

test('recovery pagination clears unchecked scope and grants only explicitly selected clips on the reviewed page', async ({ page }) => {
  await desktop(page); await recoveryState(page);
  await page.evaluate(() => {
    const state = (window as any).__lan; const base = { origin: 'old-identity', available: 51, unavailable: 0, examples: [], problems: [], fingerprint: 'all-reviewed-files', total: 51 };
    state.filePages = { 0: { ...base, offset: 0, clips: Array.from({ length: 50 }, (_, i) => ({ id: `clip-${i}`, paths: [`C:\\Files\\${i}.txt`], error: null })) }, 50: { ...base, offset: 50, clips: [{ id: 'clip-50', paths: ['C:\\Files\\50.txt'], error: null }] } };
  });
  await page.getByLabel('Old device ID', { exact: true }).selectOption('old-identity'); await page.getByRole('button', { name: 'Review local files' }).click();
  await page.getByLabel('Select file clip C:\\Files\\0.txt', { exact: true }).check();
  await page.getByRole('button', { name: 'Next recovery page' }).click();
  await expect(page.getByRole('region', { name: 'Local file recovery preview' })).toContainText('Showing 51–51 of 51 clips');
  await expect(page.getByRole('button', { name: 'Recover reviewed files' })).toBeDisabled();
  await page.getByLabel('Select file clip C:\\Files\\50.txt', { exact: true }).check(); await page.getByLabel("I recognize this old identity and these are this computer's original files.").check();
  await page.getByRole('button', { name: 'Recover reviewed files' }).click();
  expect((await calls(page, 'recovery_files')).at(-1)!.args).toEqual({ origin: 'old-identity', selected: ['clip-50'], fingerprint: 'all-reviewed-files', offset: 50 });
});
test('a LAN initialization failure leaves the local library available', async ({ page }) => {
  await desktop(page, true); await expect(page.getByRole('region', { name: 'Devices & sync' }).getByRole('alert')).toContainText('LAN device identity is damaged');
  await page.getByRole('button', { name: 'Back to clips' }).click(); await expect(page.getByText('A place for everything you copy')).toBeVisible(); await page.getByRole('button', { name: 'New clip', exact: false }).click(); await expect(page.getByRole('textbox', { name: 'Clip text' })).toBeVisible();
});

test('network settings are grouped, saved, and keep the invitation port current', async ({ page }) => {
  await desktop(page);
  await expect(page.getByLabel('LAN port', { exact: true })).toBeHidden();
  await expect(page.getByRole('region', { name: 'Add a computer' })).toContainText('Turn it on and save on both computers.');
  await page.getByText('Network settings', { exact: true }).click();
  await page.getByLabel('Device name', { exact: true }).fill('Work desktop');
  await page.getByLabel('LAN port', { exact: true }).fill('45900');
  await page.getByLabel('Sync existing history on startup', { exact: false }).uncheck();
  await enable(page);
  expect((await calls(page, 'lan_configure'))[0].args.config).toEqual({ enabled: true, name: 'Work desktop', port: 45900, syncOnStartup: false });
  await expect(page.getByLabel("This computer's address")).toHaveValue('192.168.1.10:45900');
  await expect(page.getByLabel('Code from the other computer')).toBeHidden();
  await page.getByRole('tab', { name: 'Create a code' }).focus(); await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('tab', { name: 'Use a code' })).toBeFocused();
  await expect(page.getByLabel('Code from the other computer')).toBeVisible();
  await page.getByLabel('Code from the other computer').fill('scpair1:unsaved');
  await page.getByRole('button', { name: 'Back to clips' }).click(); await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await expect(page.getByLabel('Code from the other computer')).toHaveValue('scpair1:unsaved');
  await page.getByRole('tab', { name: 'Use a code' }).focus(); await page.keyboard.press('Home');
  await expect(page.getByRole('tab', { name: 'Create a code' })).toBeFocused();
  await page.getByLabel('LAN port', { exact: true }).fill('45901'); await page.getByRole('button', { name: 'Save LAN settings' }).click();
  await expect(page.getByLabel("This computer's address")).toHaveValue('192.168.1.10:45901');
});

test('device instructions and controls fit the default and minimum widths', async ({ page }) => {
  await page.setViewportSize({ width: 1160, height: 780 }); await desktop(page);
  await expect(page.getByRole('button', { name: 'Save LAN settings' })).toBeInViewport();
  await expect(page.getByText('Copies appear on paired computers automatically.', { exact: true })).toBeInViewport();
  await expect(page.getByText('New copies sync automatically to approved computers.', { exact: false })).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('devices-default-off.png'), animations: 'disabled' });
  await enable(page);
  await page.getByRole('button', { name: 'Back to clips' }).click(); await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Create pairing code' })).toBeInViewport({ ratio: 1 });
  await page.screenshot({ path: test.info().outputPath('devices-default.png'), animations: 'disabled' });
  for (const size of [{ width: 1160, height: 780 }, { width: 740, height: 560 }]) {
    await page.setViewportSize(size);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBe(0);
    const panel = page.getByRole('region', { name: 'Devices & sync', exact: true });
    expect(await panel.evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
    const save = page.getByRole('button', { name: 'Save LAN settings' }); await save.scrollIntoViewIfNeeded(); await expect(save).toBeInViewport();
    const invite = page.getByRole('button', { name: 'Create pairing code' }); await invite.scrollIntoViewIfNeeded(); await expect(invite).toBeInViewport();
  }
  await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
  await page.getByRole('region', { name: 'Devices & sync', exact: true }).evaluate(element => element.scrollTop = 0);
  await page.screenshot({ path: test.info().outputPath('devices-minimum-dark.png'), animations: 'disabled' });
});

test('introduced group computers appear with normal controls before any clips and local removal stays removed', async ({ page }) => {
  await desktop(page); await enable(page);
  await page.getByLabel('Device name', { exact: true }).fill('Unsaved A');
  await page.evaluate(() => {
    const state = (window as any).__lan;
    state.status.peers = [{ id: 'b', name: 'B', address: '100.64.1.2:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' }];
    state.groupPeers = [{ id: 'c', name: 'C', address: '100.64.1.3:45877', publicKey: 'cd'.repeat(32), lastSync: null, error: '', introducedBy: 'b' }];
    state.emit('lan-changed');
  });
  const paired = page.getByRole('region', { name: 'Paired computers', exact: true });
  await expect(paired.getByRole('heading')).toHaveText('Paired computers2');
  await expect(paired.getByText('Added through B', { exact: true })).toBeVisible();
  await expect(paired).toContainText('Approved members add their paired computers automatically.');
  await expect(page.getByRole('region', { name: 'Add a computer' })).toContainText('Pair one computer to approve its shared group.');
  await expect(page.getByRole('region', { name: 'Indirect computers' })).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).__lan.blocks.length)).toBe(0);
  const computer = paired.locator('article').filter({ has: page.getByRole('button', { name: 'Sync now with C', exact: true }) });
  await computer.getByRole('button', { name: 'Sync now with C', exact: true }).click();
  expect((await calls(page, 'lan_sync')).at(-1)!.args.id).toBe('c');
  await computer.getByText('Connection details', { exact: true }).click();
  await computer.getByLabel('Address for C', { exact: true }).fill('100.64.1.30:45877');
  await computer.getByRole('button', { name: 'Update address', exact: true }).click();
  expect((await calls(page, 'lan_address')).at(-1)!.args).toEqual({ id: 'c', address: '100.64.1.30:45877' });
  await computer.getByRole('button', { name: 'Remove C', exact: true }).click();
  expect((await calls(page, 'lan_forget')).at(-1)!.args.id).toBe('c');
  await expect(paired.getByRole('heading')).toHaveText('Paired computers1');
  await expect(page.getByRole('button', { name: 'Sync now with B', exact: true })).toBeVisible();
  await page.evaluate(() => (window as any).__lan.emit('lan-changed'));
  await expect(page.getByRole('button', { name: 'Sync now with C', exact: true })).toHaveCount(0);
  await expect(paired).toContainText('Other computers keep their approvals.');
  await expect(page.getByLabel('Device name', { exact: true })).toHaveValue('Unsaved A');
  expect(await calls(page, 'copy_block')).toHaveLength(0);
});

test('live group introductions identify clip origins and tolerate a missing introducing computer', async ({ page }) => {
  await desktop(page); await enable(page);
  await page.evaluate(() => {
    const state = (window as any).__lan;
    state.status.peers = [{ id: 'b', name: 'B', address: '100.64.1.2:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' }];
    state.blocks = [{ id: 'from-c', originDevice: 'c', capturedAt: Date.now(), observedAt: Date.now(), provenance: 'live', sourceId: 'editor', sourceName: 'Editor', attribution: 'confirmed', kind: 'text', preview: 'Clip from C', files: [], pinned: false, localOnly: false, textHash: null, htmlHash: null, imageHash: null, imageSize: null, rtfHash: null, updatedAt: 1 }];
    state.emit('lan-changed'); state.emit('history-changed');
  });
  await page.getByRole('button', { name: 'Back to clips' }).click();
  await expect(page.locator('.detail-panel .inline-note')).toHaveText('From Another device');
  await page.evaluate(() => {
    const state = (window as any).__lan;
    state.groupPeers = [{ id: 'c', name: 'C', address: '100.64.1.3:45877', publicKey: 'cd'.repeat(32), lastSync: null, error: '', introducedBy: 'b' }];
    state.emit('lan-changed');
  });
  await expect(page.locator('.detail-panel .inline-note')).toHaveText('From C · 100.64.1.3:45877');
  await expect(page.locator('.clip-card[aria-current=true] .card-bottom')).toContainText('C · 100.64.1.3:45877');
  await page.getByRole('button', { name: 'Devices & sync', exact: true }).click();
  await expect(page.getByText('Added through B', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Remove B', exact: true }).click();
  await expect(page.getByText('Added through another computer', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sync now with C', exact: true })).toBeVisible();
  expect(await calls(page, 'copy_block')).toHaveLength(0);
});

test('long group member and introducing computer names wrap at the minimum width', async ({ page }) => {
  await page.setViewportSize({ width: 740, height: 560 }); await desktop(page); await enable(page);
  await page.evaluate(() => {
    const state = (window as any).__lan;
    state.status.peers = [{ id: 'b', name: 'B'.repeat(128), address: '100.64.1.2:45877', publicKey: 'ab'.repeat(32), lastSync: null, error: '' }];
    state.groupPeers = [{ id: 'c', name: 'C'.repeat(128), address: '100.64.1.3:45877', publicKey: 'cd'.repeat(32), lastSync: null, error: '', introducedBy: 'b' }];
    state.emit('lan-changed');
  });
  const paired = page.getByRole('region', { name: 'Paired computers', exact: true });
  await expect(paired.getByRole('heading')).toHaveText('Paired computers2');
  await paired.locator('article').last().scrollIntoViewIfNeeded();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBe(0);
  expect(await page.getByRole('region', { name: 'Devices & sync', exact: true }).evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
  expect(await paired.evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
  await page.screenshot({ path: test.info().outputPath('devices-group-minimum.png'), animations: 'disabled' });
});
