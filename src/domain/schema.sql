PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT OR IGNORE INTO meta VALUES ('format', 'superclipboard');
INSERT OR IGNORE INTO meta VALUES ('version', '1');
CREATE TABLE IF NOT EXISTS payloads (hash TEXT PRIMARY KEY, mime TEXT NOT NULL, bytes BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS events (
  id TEXT PRIMARY KEY,
  origin_device TEXT NOT NULL,
  captured_at INTEGER,
  observed_at INTEGER NOT NULL,
  provenance TEXT NOT NULL CHECK(provenance IN ('live','startup','manual')),
  source_id TEXT NOT NULL,
  source_name TEXT NOT NULL,
  attribution TEXT NOT NULL CHECK(attribution IN ('confirmed','inferred','unknown')),
  kind TEXT NOT NULL CHECK(kind IN ('text','image','files')),
  preview TEXT NOT NULL,
  search_text TEXT NOT NULL,
  text_hash TEXT REFERENCES payloads(hash),
  image_hash TEXT REFERENCES payloads(hash),
  html_hash TEXT REFERENCES payloads(hash),
  rtf_hash TEXT REFERENCES payloads(hash),
  files_json TEXT NOT NULL DEFAULT '[]',
  pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN (0,1)),
  local_only INTEGER NOT NULL DEFAULT 0 CHECK(local_only IN (0,1)),
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS events_order ON events(COALESCE(captured_at,observed_at) DESC, id DESC);
CREATE INDEX IF NOT EXISTS events_source ON events(source_id);
CREATE INDEX IF NOT EXISTS events_kind ON events(kind);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
