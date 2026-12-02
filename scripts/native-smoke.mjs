import { chromium } from '@playwright/test';
import initSqlJs from 'sql.js';
import { createRequire } from 'node:module';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { createHash, randomUUID } from 'node:crypto';
import assert from 'node:assert/strict';

const require = createRequire(import.meta.url);
const SQL = await initSqlJs({ locateFile: () => require.resolve('sql.js/dist/sql-wasm.wasm') });
const schema = await readFile('src/domain/schema.sql', 'utf8');
const directory = resolve('env/qa/native'); await mkdir(directory, { recursive: true });
const fixture = resolve(directory, 'browser-fixture.scclip');
const archive = new SQL.Database(); archive.run(schema);
const text = 'Native + browser archive round trip\n中文 ::\n  preserve whitespace\r\n';
const bytes = Buffer.from(text); const hash = createHash('sha256').update('text/plain\0').update(bytes).digest('hex');
archive.run('INSERT INTO payloads VALUES (?,?,?)', [hash, 'text/plain', bytes]);
archive.run('INSERT INTO events VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)', [randomUUID(), randomUUID(), Date.now(), Date.now(), 'manual', 'fixture', 'Test fixture', 'confirmed', 'text', text, text.toLowerCase()+'\n', hash, null, null, null, '[]', 0, 1, Date.now()]);
await writeFile(fixture, archive.export()); archive.close();

if (process.argv.includes('--prepare')) {
  const live = new SQL.Database(); live.run(schema); live.run("INSERT INTO settings VALUES ('preferences',?)", [JSON.stringify({ theme: 'light', background: '', paused: true, retention: 1000, excludedApps: [], shortcut: 'Ctrl+Alt+Shift+F12' })]); await writeFile(resolve(directory, 'history.sqlite3'), live.export()); live.close();
  console.log('Prepared isolated native test store with capture paused.');
}
else {
const browser = await chromium.connectOverCDP('http://127.0.0.1:9225');
const page = browser.contexts()[0].pages().find(page => /tauri|localhost/.test(page.url())) || browser.contexts()[0].pages()[0];
if (!page) throw new Error('Native WebView2 page was not found.');
await page.waitForFunction(() => !!window.__TAURI_INTERNALS__?.invoke);
const invoke = (command, args = {}) => page.evaluate(async ({ command, args }) => {
  const result = await window.__TAURI_INTERNALS__.invoke(command, args);
  return result instanceof ArrayBuffer ? Array.from(new Uint8Array(result)) : result;
}, { command, args });
const imported = await invoke('import_archive', { path: fixture }); assert.equal(imported.added, 1);
await page.locator('.clip-card').first().waitFor();
const result = await invoke('query_history', { query: { text: '中', source: 'fixture', kind: 'text', pinned: false, offset: 0, limit: 50 } });
assert.equal(result.total, 1); const block = result.blocks[0];
assert.equal(Buffer.from(await invoke('read_payload', { hash: block.textHash })).toString('utf8'), text);
await invoke('update_block', { id: block.id, pinned: true, localOnly: true });
const exported = resolve(directory, `native-export-${randomUUID()}.scclip`); await invoke('export_archive', { path: exported });
const db = new SQL.Database(new Uint8Array(await readFile(exported))); assert.equal(db.exec('SELECT COUNT(*) FROM events')[0].values[0][0], 1); assert.equal(db.exec('SELECT pinned FROM events')[0].values[0][0], 1); assert.deepEqual(db.exec('SELECT * FROM settings'), []); assert.deepEqual(db.exec("SELECT * FROM meta WHERE key='device'"), []); db.close();
assert.deepEqual(await invoke('import_archive', { path: exported }), { added: 0, existing: 1 });
let paused = false; try { await invoke('capture_now'); } catch (error) { paused = String(error).includes('paused'); } assert.ok(paused, 'Native capture must honor pause.');
await page.locator('.text-preview').waitFor(); await mkdir('build/screenshots', { recursive: true }); await page.screenshot({ path: 'build/screenshots/native.png' });
console.log('PASS: native IPC, SQLite history, source + Unicode search, pinning, pause, and browser/native archive interoperability.');
await browser.close();
}
