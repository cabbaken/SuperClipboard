import initSqlJs, { type Database, type SqlJsStatic, type SqlValue } from 'sql.js';
import schema from './schema.sql?raw';
import { defaults, type Block, type Capture, type ImportResult, type Page, type Query, type Settings, type Stats, type FileRef } from './types';

export const MAX_ITEM_BYTES = 32 * 1024 * 1024;
export const MAX_ARCHIVE_BYTES = 256 * 1024 * 1024;
const columns = 'id,origin_device,captured_at,observed_at,provenance,source_id,source_name,attribution,kind,preview,search_text,text_hash,image_hash,html_hash,rtf_hash,files_json,pinned,local_only,updated_at';
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
export const normalize = (text: string) => text.toLowerCase();
export const textBytes = (text: string) => encoder.encode(text);
export const bytesText = (bytes: Uint8Array) => decoder.decode(bytes);
function validateImage(bytes: Uint8Array) {
  if (bytes.length < 33 || ![137,80,78,71,13,10,26,10].every((value, index) => bytes[index] === value)) throw new Error('Invalid PNG image payload.');
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (!view.getUint32(16) || !view.getUint32(20) || view.getUint32(16) * view.getUint32(20) > 50_000_000) throw new Error('Image dimensions exceed the 50 megapixel limit.');
}
export async function digest(mime: string, bytes: Uint8Array): Promise<string> {
  const prefix = encoder.encode(mime + '\0');
  const combined = new Uint8Array(prefix.length + bytes.length);
  combined.set(prefix); combined.set(bytes, prefix.length);
  return [...new Uint8Array(await crypto.subtle.digest('SHA-256', combined))].map(x => x.toString(16).padStart(2, '0')).join('');
}
type Row = Record<string, SqlValue>;
function rows(db: Database, sql: string, params: SqlValue[] = []): Row[] {
  const stmt = db.prepare(sql);
  try { stmt.bind(params); const result: Row[] = []; while (stmt.step()) result.push(stmt.getAsObject()); return result; }
  finally { stmt.free(); }
}
function block(row: Row): Block {
  return {
    id: String(row.id), originDevice: String(row.origin_device), capturedAt: row.captured_at as number | null,
    observedAt: Number(row.observed_at), provenance: row.provenance as Block['provenance'], sourceId: String(row.source_id),
    sourceName: String(row.source_name), attribution: row.attribution as Block['attribution'], kind: row.kind as Block['kind'],
    preview: String(row.preview), textHash: row.text_hash as string | null, imageHash: row.image_hash as string | null,
    imageSize: row.image_size == null ? null : Number(row.image_size),
    htmlHash: row.html_hash as string | null, rtfHash: row.rtf_hash as string | null, files: JSON.parse(String(row.files_json)),
    pinned: row.pinned === 1, localOnly: row.local_only === 1, updatedAt: Number(row.updated_at),
  };
}
export function validateFiles(value: unknown): FileRef[] {
  if (!Array.isArray(value) || value.length > 10000) throw new Error('Invalid file references.');
  return value.map((file: FileRef) => {
    if (!file || typeof file.path !== 'string' || typeof file.name !== 'string' || typeof file.directory !== 'boolean'
      || file.path.length > 32768 || file.name.length > 4096 || file.path.includes('\0')) throw new Error('Invalid file reference.');
    return { path: file.path, name: file.name, directory: file.directory, size: file.size, modified: file.modified };
  });
}
export class History {
  private db: Database;
  readonly device: string;
  constructor(private SQL: SqlJsStatic, bytes?: Uint8Array) {
    this.db = bytes ? new SQL.Database(bytes) : new SQL.Database();
    if (bytes) this.checkFormat(this.db);
    this.db.run(schema);
    const value = rows(this.db, "SELECT value FROM meta WHERE key='device'")[0]?.value;
    this.device = value ? String(value) : crypto.randomUUID();
    this.db.run("INSERT OR IGNORE INTO meta VALUES ('device',?)", [this.device]);
  }
  private checkFormat(db: Database) {
    const objects = rows(db, "SELECT type,name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'");
    const expected = new Map([['meta','table'],['payloads','table'],['events','table'],['settings','table'],['events_order','index'],['events_source','index'],['events_kind','index']]);
    if (objects.some(row => expected.get(String(row.name)) !== row.type) || ['meta','payloads','events','settings'].some(name => !objects.some(row => row.name === name && row.type === 'table'))) throw new Error('This is not a supported SuperClipboard archive schema.');
    const values = rows(db, "SELECT key,value FROM meta WHERE key IN ('format','version')");
    if (!values.some(r => r.key === 'format' && r.value === 'superclipboard') || !values.some(r => r.key === 'version' && r.value === '1')) {
      throw new Error('This is not a supported SuperClipboard archive (schema 1).');
    }
    const check = db.exec('PRAGMA quick_check')[0]?.values[0]?.[0];
    if (check !== 'ok') throw new Error('The archive is damaged.');
  }
  private transaction(action: () => void) {
    this.db.run('BEGIN IMMEDIATE');
    try { action(); this.db.run('COMMIT'); } catch (error) { this.db.run('ROLLBACK'); throw error; }
  }
  private collect() {
    this.db.run('DELETE FROM payloads WHERE hash NOT IN (SELECT text_hash FROM events WHERE text_hash IS NOT NULL UNION SELECT image_hash FROM events WHERE image_hash IS NOT NULL UNION SELECT html_hash FROM events WHERE html_hash IS NOT NULL UNION SELECT rtf_hash FROM events WHERE rtf_hash IS NOT NULL)');
  }
  private retain() {
    const limit = this.settings().retention;
    if (limit > 0) this.db.run('DELETE FROM events WHERE pinned=0 AND id IN (SELECT id FROM events WHERE pinned=0 ORDER BY COALESCE(captured_at,observed_at) DESC,id DESC LIMIT -1 OFFSET ?)', [limit]);
    this.collect();
  }
  async capture(input: Capture): Promise<void> {
    const settings = this.settings();
    if (settings.paused || settings.excludedApps.includes(input.sourceId)) return;
    const files = validateFiles(input.files || []);
    const kinds = [['text/plain', input.text === undefined ? undefined : encoder.encode(input.text)],
      ['image/png', input.image ? new Uint8Array(input.image) : undefined],
      ['text/html', input.html ? encoder.encode(input.html) : undefined],
      ['text/rtf', input.rtf ? encoder.encode(input.rtf) : undefined]] as const;
    const payloads = await Promise.all(kinds.map(async ([mime, bytes]) => {
      if (!bytes) return null;
      if (bytes.length > MAX_ITEM_BYTES) throw new Error('Content exceeds the 32 MB capture limit. Nothing was truncated.');
      if (mime === 'image/png') validateImage(bytes);
      return { mime, bytes, hash: await digest(mime, bytes) };
    }));
    if (!payloads.some(Boolean) && !files.length) return;
    const kind = files.length ? 'files' : payloads[1] ? 'image' : 'text';
    const text = input.text ?? '';
    const preview = kind === 'files' ? files.map(f => f.name).join('\n') : kind === 'image' ? 'Saved image' : text;
    const search = normalize(text + '\n' + files.map(f => f.name + '\n' + f.path).join('\n'));
    const now = Date.now();
    this.transaction(() => {
      for (const p of payloads) if (p) this.db.run('INSERT OR IGNORE INTO payloads VALUES (?,?,?)', [p.hash, p.mime, p.bytes]);
      this.db.run(`INSERT INTO events (${columns}) VALUES (${Array(19).fill('?').join(',')})`, [
        crypto.randomUUID(), this.device, input.provenance === 'startup' ? null : now, now, input.provenance,
        input.sourceId, input.sourceName, input.attribution, kind, preview.slice(0, 480), search,
        ...payloads.map(p => p?.hash ?? null), JSON.stringify(files), 0, 0, now,
      ]);
      this.retain();
    });
  }
  query(input: Query): Page {
    const where: string[] = []; const params: SqlValue[] = [];
    if (input.text) { where.push('instr(search_text,?) > 0'); params.push(normalize(input.text)); }
    if (input.source) { where.push('source_id=?'); params.push(input.source); }
    if (input.kind) { where.push('kind=?'); params.push(input.kind); }
    if (input.pinned) where.push('pinned=1');
    const clause = where.length ? ' WHERE ' + where.join(' AND ') : '';
    const total = Number(rows(this.db, 'SELECT COUNT(*) AS n FROM events' + clause, params)[0].n);
    return { total, blocks: rows(this.db, `SELECT ${columns.replace('search_text', "'' AS search_text")},(SELECT length(bytes) FROM payloads WHERE hash=events.image_hash) AS image_size FROM events${clause} ORDER BY COALESCE(captured_at,observed_at) DESC,id DESC LIMIT ? OFFSET ?`, [...params, Math.min(100, Math.max(1, input.limit)), Math.max(0, input.offset)]).map(block) };
  }
  stats(): Stats {
    const result: Stats = { total: 0, pinned: 0, text: 0, image: 0, files: 0, bytes: 0, sources: [] };
    for (const row of rows(this.db, 'SELECT kind,COUNT(*) AS n,SUM(pinned) AS p FROM events GROUP BY kind')) {
      result[row.kind as 'text' | 'image' | 'files'] = Number(row.n); result.total += Number(row.n); result.pinned += Number(row.p);
    }
    result.bytes = Number(rows(this.db, 'SELECT COALESCE(SUM(length(bytes)),0) AS n FROM payloads')[0].n);
    result.sources = rows(this.db, 'SELECT source_id,source_name,COUNT(*) AS n FROM events GROUP BY source_id ORDER BY source_name').map(r => ({ id: String(r.source_id), name: String(r.source_name), count: Number(r.n) }));
    return result;
  }
  payload(hash: string): Uint8Array {
    const row = rows(this.db, 'SELECT bytes FROM payloads WHERE hash=?', [hash])[0];
    if (!row || !(row.bytes instanceof Uint8Array)) throw new Error('This block’s saved content is missing.');
    return row.bytes;
  }
  update(id: string, pinned: boolean, localOnly: boolean) {
    this.transaction(() => { this.db.run('UPDATE events SET pinned=?,local_only=?,updated_at=? WHERE id=?', [Number(pinned), Number(localOnly), Date.now(), id]); this.retain(); });
  }
  remove(id: string) { this.transaction(() => { this.db.run('DELETE FROM events WHERE id=?', [id]); this.collect(); }); }
  clear() { this.transaction(() => { this.db.run('DELETE FROM events WHERE pinned=0'); this.collect(); }); }
  settings(): Settings {
    const value = rows(this.db, "SELECT value FROM settings WHERE key='preferences'")[0]?.value;
    return value ? { ...defaults, ...JSON.parse(String(value)) } : { ...defaults, excludedApps: [] };
  }
  saveSettings(value: Settings) {
    if (!Number.isInteger(value.retention) || value.retention < 0 || value.retention > 100000) throw new Error('Retention must be a whole number between 0 and 100,000.');
    this.transaction(() => { this.db.run("INSERT OR REPLACE INTO settings VALUES ('preferences',?)", [JSON.stringify(value)]); this.retain(); });
  }
  snapshot() { return this.db.export(); }
  archive(): Uint8Array {
    const out = new this.SQL.Database(); out.run(schema);
    try {
      out.run('BEGIN');
      for (const row of rows(this.db, 'SELECT hash,mime,bytes FROM payloads')) out.run('INSERT INTO payloads VALUES (?,?,?)', [row.hash, row.mime, row.bytes]);
      for (const row of rows(this.db, `SELECT ${columns} FROM events`)) out.run(`INSERT INTO events (${columns}) VALUES (${Array(19).fill('?').join(',')})`, columns.split(',').map(key => row[key]));
      out.run('COMMIT'); return out.export();
    } finally { out.close(); }
  }
  async importArchive(bytes: Uint8Array): Promise<ImportResult> {
    if (bytes.length > MAX_ARCHIVE_BYTES) throw new Error('Archive exceeds the 256 MB import limit.');
    const incoming = new this.SQL.Database(bytes);
    try {
      this.checkFormat(incoming);
      const payloads = rows(incoming, 'SELECT hash,mime,bytes FROM payloads');
      const events = rows(incoming, `SELECT ${columns} FROM events`);
      if (events.length > 100000 || payloads.length > 400000) throw new Error('The archive has too many records.');
      const payloadMap = new Map<string, Row>();
      for (const p of payloads) {
        if (typeof p.hash !== 'string' || !['text/plain','text/html','text/rtf','image/png'].includes(String(p.mime)) || !(p.bytes instanceof Uint8Array) || p.bytes.length > MAX_ITEM_BYTES || await digest(String(p.mime), p.bytes) !== p.hash) throw new Error('Archive content integrity check failed.');
        if (p.mime === 'image/png') validateImage(p.bytes); else decoder.decode(p.bytes);
        payloadMap.set(p.hash, p);
      }
      for (const event of events) {
        for (const key of ['id','origin_device','source_id','source_name']) if (typeof event[key] !== 'string' || String(event[key]).length > 4096) throw new Error('Invalid event metadata.');
        for (const key of ['observed_at','updated_at']) if (!Number.isSafeInteger(event[key]) || Number(event[key]) < 0) throw new Error('Invalid event timestamp.');
        if (event.captured_at !== null && (!Number.isSafeInteger(event.captured_at) || Number(event.captured_at) < 0)) throw new Error('Invalid capture timestamp.');
        if (!['live','startup','manual'].includes(String(event.provenance)) || !['confirmed','inferred','unknown'].includes(String(event.attribution)) || !['text','image','files'].includes(String(event.kind)) || ![0,1].includes(Number(event.pinned)) || ![0,1].includes(Number(event.local_only))) throw new Error('Invalid event state.');
        const files = validateFiles(JSON.parse(String(event.files_json)));
        if ((event.kind === 'image' && !event.image_hash) || (event.kind === 'files' && !files.length) || (event.kind === 'text' && !event.text_hash && !event.html_hash && !event.rtf_hash)) throw new Error('Event content does not match its type.');
        for (const [key, mime] of [['text_hash','text/plain'], ['image_hash','image/png'], ['html_hash','text/html'], ['rtf_hash','text/rtf']]) if (event[key] !== null && payloadMap.get(String(event[key]))?.mime !== mime) throw new Error('An event references missing or invalid content.');
        const text = event.text_hash ? decoder.decode(payloadMap.get(String(event.text_hash))!.bytes as Uint8Array) : '';
        event.search_text = normalize(text + '\n' + files.map(f => f.name + '\n' + f.path).join('\n'));
        event.preview = (event.kind === 'files' ? files.map(f => f.name).join('\n') : event.kind === 'image' ? 'Saved image' : text).slice(0, 480);
        event.files_json = JSON.stringify(files);
      }
      const result = { added: 0, existing: 0 };
      this.transaction(() => {
        for (const p of payloads) this.db.run('INSERT OR IGNORE INTO payloads VALUES (?,?,?)', [p.hash, p.mime, p.bytes]);
        for (const event of events) {
          if (rows(this.db, 'SELECT id FROM events WHERE id=?', [event.id]).length) { result.existing++; continue; }
          this.db.run(`INSERT INTO events (${columns}) VALUES (${Array(19).fill('?').join(',')})`, columns.split(',').map(key => event[key])); result.added++;
        }
        this.retain();
      });
      return result;
    } finally { incoming.close(); }
  }
  close() { this.db.close(); }
}
export { initSqlJs };
