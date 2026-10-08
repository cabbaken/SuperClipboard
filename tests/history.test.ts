import { beforeAll, afterEach, describe, expect, it } from 'vitest';
import { createRequire } from 'node:module';
import { History, initSqlJs, digest, textBytes } from '../src/domain/history';
import { defaults, type Capture, type Query } from '../src/domain/types';

const require = createRequire(import.meta.url);
let SQL: Awaited<ReturnType<typeof initSqlJs>>;
const databases: History[] = [];
beforeAll(async () => { SQL = await initSqlJs({ locateFile: () => require.resolve('sql.js/dist/sql-wasm.wasm') }); });
afterEach(() => { databases.splice(0).forEach(db => db.close()); });
const history = (bytes?: Uint8Array) => { const value = new History(SQL, bytes); databases.push(value); return value; };
const query = (value: Partial<Query> = {}): Query => ({ text: '', source: '', kind: '', pinned: false, offset: 0, limit: 100, ...value });
const capture = (text: string, sourceId = 'editor'): Capture => ({ text, sourceId, sourceName: sourceId, attribution: 'confirmed', provenance: 'live' });

describe('history and portable archives', () => {
  it('retains an image and ordered file references together through an archive', async () => {
    const image = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLbtAAAAABJRU5ErkJggg==', 'base64');
    const first = history(); const files = [{ path: 'D:\\Images\\photo.png', name: 'photo.png', directory: false }, { path: 'D:\\Notes', name: 'Notes', directory: true }];
    await first.capture({ ...capture('photo.png'), image: Array.from(image), files });
    const second = history(); await second.importArchive(first.archive()); const item = second.query(query({ kind: 'files' })).blocks[0];
    expect(item.files).toEqual(files); expect(item.imageHash).not.toBeNull(); expect(item.imageSize).toBe(image.length); expect(second.payload(item.imageHash!)).toEqual(new Uint8Array(image));
  });
  it('retains separate equal-copy events and stores their payload only once', async () => {
    const db = history(); await db.capture(capture('build failed', 'terminal')); await db.capture(capture('build failed', 'browser'));
    const page = db.query(query()); expect(page.total).toBe(2); expect(page.blocks[0].id).not.toBe(page.blocks[1].id);
    expect(page.blocks[0].textHash).toBe(page.blocks[1].textHash); expect(page.blocks[0].imageSize).toBeNull(); expect(db.stats().bytes).toBe(textBytes('build failed').length);
    expect(db.query(query({ source: 'terminal' })).total).toBe(1);
  });
  it('searches full content with literal short Unicode and punctuation matches and AND filters', async () => {
    const db = history(); await db.capture(capture('A'.repeat(1200) + '\nÄBC 中文 :: end', 'editor')); await db.capture(capture('中文 elsewhere', 'browser'));
    expect(db.query(query({ text: 'äbc' })).total).toBe(1); expect(db.query(query({ text: '中' })).total).toBe(2);
    expect(db.query(query({ text: '::' })).total).toBe(1); expect(db.query(query({ text: '中文', source: 'editor', kind: 'text' })).total).toBe(1);
    expect(db.query(query({ text: '%_\'' })).total).toBe(0);
    const item = db.query(query({ text: '::' })).blocks[0]; expect(item.preview).not.toContain('::'); expect(new TextDecoder().decode(db.payload(item.textHash!))).toContain('::');
  });
  it('protects pins from retention and clear; releases unused payloads', async () => {
    const db = history(); await db.capture(capture('keep')); const pinned = db.query(query()).blocks[0]; db.update(pinned.id, true, true);
    db.saveSettings({ ...defaults, retention: 1 }); await db.capture(capture('first')); await new Promise(r => setTimeout(r, 2)); await db.capture(capture('second'));
    expect(db.stats().total).toBe(2); expect(db.query(query({ pinned: true })).blocks[0].id).toBe(pinned.id);
    db.clear(); expect(db.stats().total).toBe(1); expect(db.stats().bytes).toBe(4); db.remove(pinned.id); expect(db.stats().bytes).toBe(0);
  });
  it('labels startup observations without inventing original capture time', async () => {
    const db = history(); await db.capture({ ...capture('current'), provenance: 'startup' }); const item = db.query(query()).blocks[0];
    expect(item.capturedAt).toBeNull(); expect(item.observedAt).toBeGreaterThan(0); expect(item.provenance).toBe('startup');
  });
  it('imports twice without duplicate events, preserves pins, and excludes device identity and settings', async () => {
    const first = history(); await first.capture(capture('portable')); const item = first.query(query()).blocks[0]; first.update(item.id, true, true); first.saveSettings({ ...defaults, theme: 'dark', shortcut: 'Alt+Z' });
    const archive = first.archive(); const exported = new SQL.Database(archive);
    expect(exported.exec('SELECT * FROM settings')).toEqual([]); expect(exported.exec("SELECT * FROM meta WHERE key='device'")).toEqual([]); exported.close();
    const second = history(); const identity = second.device;
    expect(await second.importArchive(archive)).toEqual({ added: 1, existing: 0 }); expect(await second.importArchive(archive)).toEqual({ added: 0, existing: 1 });
    expect(second.device).toBe(identity); expect(second.device).not.toBe(first.device); expect(second.settings().theme).toBe('system');
    expect(second.query(query()).blocks[0]).toMatchObject({ id: item.id, pinned: true, localOnly: true, originDevice: first.device });
    const restarted = history(second.snapshot()); expect(restarted.query(query()).blocks[0].pinned).toBe(true); expect(restarted.device).toBe(second.device);
  });
  it('rejects corrupt payloads and unsupported archives without changing retained history', async () => {
    const first = history(); await first.capture(capture('archive content')); const tampered = new SQL.Database(first.archive()); tampered.run("UPDATE payloads SET bytes=X'0001'"); const bytes = tampered.export(); tampered.close();
    const second = history(); await second.capture(capture('already here')); const before = second.query(query());
    await expect(second.importArchive(bytes)).rejects.toThrow('integrity'); expect(second.query(query())).toEqual(before);
    const foreign = new SQL.Database(); foreign.run('CREATE TABLE meta (key,value)'); await expect(second.importArchive(foreign.export())).rejects.toThrow('supported'); foreign.close();
  });
  it('honors pause and source exclusions without removing saved events', async () => {
    const db = history(); await db.capture(capture('saved')); db.saveSettings({ ...defaults, paused: true }); await db.capture(capture('ignored')); expect(db.stats().total).toBe(1);
    db.saveSettings({ ...defaults, excludedApps: ['editor'] }); await db.capture(capture('excluded')); await db.capture(capture('allowed', 'browser')); expect(db.stats().total).toBe(2);
  });
  it('keeps original whitespace and line endings through an archive round trip', async () => {
    const text = ' \tline one\r\n\tline two\n\n'; const first = history(); await first.capture(capture(text)); const second = history(); await second.importArchive(first.archive());
    expect(new TextDecoder().decode(second.payload(second.query(query()).blocks[0].textHash!))).toBe(text);
    expect(await digest('text/plain', textBytes(text))).not.toBe(await digest('text/html', textBytes(text)));
  });
});
