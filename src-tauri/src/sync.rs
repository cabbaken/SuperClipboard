//! LAN reconciliation metadata lives in settings, so schema-1 archives remain portable.
//! Export removes settings, including keys, peers, revisions and deletion records.
use crate::{
    models::Block,
    store::{self, err, Result, Store},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const PREFIX: &str = "sync/item/";
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub id: String,
    pub counter: i64,
    pub actor: String,
    pub status: String,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub available: bool,
}
impl Revision {
    pub fn newer_than(&self, other: &Self) -> bool {
        // Shared deletion is permanent; clocks cannot resurrect a deleted event ID.
        if other.status == "deleted" {
            return false;
        }
        self.status == "deleted" || (self.counter, &self.actor) > (other.counter, &other.actor)
    }
}
#[derive(Debug, Clone)]
pub struct Payload {
    pub hash: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}
#[derive(Debug, Clone)]
pub struct Bundle {
    pub revision: Revision,
    pub block: Option<Block>,
    pub payloads: Vec<Payload>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Inventory {
    pub items: Vec<Revision>,
    pub hashes: Vec<String>,
}

fn load(conn: &Connection, id: &str) -> Result<Option<Revision>> {
    conn.query_row(
        "SELECT value FROM settings WHERE key=?1",
        [format!("{PREFIX}{id}")],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(err)?
    .map(|v| serde_json::from_str(&v).map_err(err))
    .transpose()
}
fn save(conn: &Connection, revision: &Revision) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO settings VALUES (?1,?2)",
        params![
            format!("{PREFIX}{}", revision.id),
            serde_json::to_string(revision).map_err(err)?
        ],
    )
    .map_err(err)?;
    Ok(())
}
fn clock(conn: &Connection) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM settings WHERE key='sync/clock'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(0))
}
fn advance(conn: &Connection, value: i64) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO settings VALUES ('sync/clock',?1)",
        [value.to_string()],
    )
    .map_err(err)?;
    Ok(())
}
pub(crate) fn record_local(conn: &Connection, id: &str, actor: &str, status: &str) -> Result<()> {
    let old = load(conn, id)?;
    let counter = clock(conn)?
        .checked_add(1)
        .ok_or("Sync revision limit reached.")?;
    advance(conn, counter)?;
    remember_content(conn, id)?;
    save(
        conn,
        &Revision {
            id: id.into(),
            counter,
            actor: actor.into(),
            status: status.into(),
            shared: old.is_some_and(|v| v.shared),
            available: false,
        },
    )
}
pub(crate) fn is_deleted(conn: &Connection, id: &str) -> Result<bool> {
    Ok(load(conn, id)?.is_some_and(|r| r.status == "deleted"))
}
pub(crate) fn prune_unshared(conn: &Connection) -> Result<()> {
    let entries = {
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key LIKE 'sync/item/%' AND substr(key,11) NOT IN (SELECT id FROM events)").map_err(err)?;
        let values = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        values
            .iter()
            .map(|v| serde_json::from_str::<Revision>(v).map_err(err))
            .collect::<Result<Vec<_>>>()?
    };
    for revision in entries {
        if !revision.shared {
            conn.execute(
                "DELETE FROM settings WHERE key IN (?1,?2)",
                params![
                    format!("sync/item/{}", revision.id),
                    format!("sync/content/{}", revision.id)
                ],
            )
            .map_err(err)?;
        }
    }
    Ok(())
}
pub(crate) fn seed(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare("SELECT id,origin_device FROM events WHERE 'sync/item/' || id NOT IN (SELECT key FROM settings)").map_err(err)?;
    let events = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    for (id, actor) in events {
        remember_content(conn, &id)?;
        save(
            conn,
            &Revision {
                id,
                actor,
                counter: 1,
                status: "live".into(),
                shared: false,
                available: false,
            },
        )?;
    }
    advance(conn, clock(conn)?.max(1))
}
fn references(block: &Block) -> Vec<(&str, &str)> {
    [
        (&block.text_hash, "text/plain"),
        (&block.image_hash, "image/png"),
        (&block.html_hash, "text/html"),
        (&block.rtf_hash, "text/rtf"),
    ]
    .into_iter()
    .filter_map(|(hash, mime)| hash.as_deref().map(|hash| (hash, mime)))
    .collect()
}
fn immutable(block: &Block) -> Result<String> {
    let mut block = block.clone();
    block.pinned = false;
    block.local_only = false;
    block.updated_at = 0;
    block.image_size = None;
    block.preview.clear();
    serde_json::to_string(&block).map_err(err)
}
fn remember_content(conn: &Connection, id: &str) -> Result<()> {
    if let Some(block) = conn
        .query_row(
            &format!("SELECT {} FROM events WHERE id=?1", store::COLUMNS),
            [id],
            store::from_row,
        )
        .optional()
        .map_err(err)?
    {
        conn.execute(
            "INSERT OR IGNORE INTO settings VALUES (?1,?2)",
            params![format!("sync/content/{id}"), immutable(&block)?],
        )
        .map_err(err)?;
    }
    Ok(())
}
pub fn wanted(local: &[Revision], remote: &[Revision]) -> Vec<String> {
    let local: HashMap<_, _> = local.iter().map(|r| (&r.id, r)).collect();
    remote
        .iter()
        .filter(|r| {
            (r.available || r.status != "live")
                && local.get(&r.id).is_none_or(|old| r.newer_than(old))
        })
        .map(|r| r.id.clone())
        .collect()
}
impl Store {
    pub fn share_allowed(&self, id: &str) -> Result<bool> {
        self.lock()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM events WHERE id=?1 AND local_only=0)",
                [id],
                |r| r.get(0),
            )
            .map_err(err)
    }
    pub fn sync_inventory(&self) -> Result<Vec<Revision>> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        seed(&tx)?;
        let mut entries = {
            let mut stmt = tx
                .prepare("SELECT value FROM settings WHERE key LIKE 'sync/item/%' ORDER BY key")
                .map_err(err)?;
            let values = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            values
                .iter()
                .map(|v| serde_json::from_str::<Revision>(v).map_err(err))
                .collect::<Result<Vec<_>>>()?
        };
        let mut output = Vec::new();
        for entry in &mut entries {
            let private: Option<bool> = tx
                .query_row(
                    "SELECT local_only FROM events WHERE id=?1",
                    [&entry.id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?;
            entry.available = private == Some(false) && entry.status == "live";
            if private == Some(true) {
                if !entry.shared {
                    continue;
                }
                entry.status = "withdrawn".into();
                entry.available = false;
            }
            if !entry.shared && !entry.available {
                continue;
            }
            entry.shared = true;
            save(&tx, entry)?;
            output.push(entry.clone());
        }
        if output.len() > 100_000 {
            return Err("Sync metadata exceeds 100,000 items. Export history before resetting sync metadata.".into());
        }
        tx.commit().map_err(err)?;
        Ok(output)
    }
    pub fn sync_bundle(&self, id: &str) -> Result<Bundle> {
        let conn = self.lock()?;
        let revision = load(&conn, id)?.ok_or("Shared clip is unavailable.")?;
        if revision.status != "live" && revision.shared {
            return Ok(Bundle {
                revision,
                block: None,
                payloads: vec![],
            });
        }
        let block = conn
            .query_row(
                &format!("SELECT {} FROM events WHERE id=?1", store::COLUMNS),
                [id],
                store::from_row,
            )
            .map_err(err)?;
        if block.local_only {
            return Err("This clip is local-only.".into());
        }
        let mut payloads = Vec::new();
        for (hash, mime) in references(&block) {
            let bytes = conn
                .query_row("SELECT bytes FROM payloads WHERE hash=?1", [hash], |r| {
                    r.get(0)
                })
                .map_err(err)?;
            payloads.push(Payload {
                hash: hash.into(),
                mime: mime.into(),
                bytes,
            });
        }
        Ok(Bundle {
            revision,
            block: Some(block),
            payloads,
        })
    }
    pub fn sync_snapshot(&self) -> Result<Inventory> {
        let items = self.sync_inventory()?;
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT text_hash FROM events WHERE local_only=0 AND text_hash IS NOT NULL UNION SELECT image_hash FROM events WHERE local_only=0 AND image_hash IS NOT NULL UNION SELECT html_hash FROM events WHERE local_only=0 AND html_hash IS NOT NULL UNION SELECT rtf_hash FROM events WHERE local_only=0 AND rtf_hash IS NOT NULL").map_err(err)?;
        let hashes = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(Inventory { items, hashes })
    }
    pub fn sync_receive(&self, mut bundle: Bundle) -> Result<bool> {
        let revision = &bundle.revision;
        if revision.id.is_empty()
            || revision.id.len() > 128
            || revision.actor.is_empty()
            || revision.actor.len() > 128
            || !(1..=i64::MAX - 1).contains(&revision.counter)
            || !["live", "deleted", "withdrawn"].contains(&revision.status.as_str())
        {
            return Err("Invalid sync revision.".into());
        }
        // Peers can omit bytes already stored locally; every reference is still verified.
        if let Some(b) = &bundle.block {
            let conn = self.lock()?;
            for (hash, _) in references(b) {
                if !bundle.payloads.iter().any(|p| p.hash == hash) {
                    let p = conn
                        .query_row(
                            "SELECT mime,bytes FROM payloads WHERE hash=?1",
                            [hash],
                            |r| {
                                Ok(Payload {
                                    hash: hash.into(),
                                    mime: r.get(0)?,
                                    bytes: r.get(1)?,
                                })
                            },
                        )
                        .map_err(|_| "Shared clip references missing content.")?;
                    bundle.payloads.push(p);
                }
            }
        }
        let mut payloads = HashMap::new();
        if bundle.payloads.len() > 4 {
            return Err("Too many clip representations.".into());
        }
        for p in &bundle.payloads {
            if p.bytes.len() > store::MAX_ITEM_BYTES
                || !["text/plain", "text/html", "text/rtf", "image/png"].contains(&p.mime.as_str())
                || store::digest(&p.mime, &p.bytes) != p.hash
            {
                return Err("Sync content integrity check failed.".into());
            }
            if p.mime == "image/png" {
                store::validate_image(&p.bytes)?;
            } else {
                std::str::from_utf8(&p.bytes).map_err(err)?;
            }
            if payloads.insert(p.hash.as_str(), p).is_some() {
                return Err("Duplicate payload.".into());
            }
        }
        let mut incoming = bundle.block.clone();
        if revision.status == "live" {
            let b = incoming.as_mut().ok_or("Missing shared clip.")?;
            if b.id != revision.id
                || b.local_only
                || b.origin_device.is_empty()
                || b.origin_device.len() > 128
                || b.source_id.len() > 16384
                || b.source_name.len() > 16384
                || b.observed_at < 0
                || b.updated_at < 0
                || b.captured_at.is_some_and(|v| v < 0)
                || !["live", "startup", "manual"].contains(&b.provenance.as_str())
                || !["confirmed", "inferred", "unknown"].contains(&b.attribution.as_str())
                || !["text", "image", "files"].contains(&b.kind.as_str())
            {
                return Err("Invalid shared clip metadata.".into());
            }
            store::validate_files(&b.files)?;
            if (b.kind == "image" && b.image_hash.is_none())
                || (b.kind == "files" && b.files.is_empty())
                || (b.kind == "text"
                    && b.text_hash.is_none()
                    && b.html_hash.is_none()
                    && b.rtf_hash.is_none())
            {
                return Err("Shared clip content does not match its type.".into());
            }
            let refs = references(b);
            if refs.len() != payloads.len()
                || refs
                    .iter()
                    .any(|(h, m)| payloads.get(h).is_none_or(|p| p.mime != *m))
            {
                return Err("Shared clip references missing content.".into());
            }
            let text = b
                .text_hash
                .as_deref()
                .and_then(|h| payloads.get(h))
                .map(|p| std::str::from_utf8(&p.bytes))
                .transpose()
                .map_err(err)?
                .unwrap_or("");
            b.preview = if b.kind == "files" {
                b.files
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else if b.kind == "image" {
                "Saved image".into()
            } else {
                text.into()
            }
            .chars()
            .take(480)
            .collect();
        } else if incoming.is_some() || !payloads.is_empty() {
            return Err("Deletion or withdrawal must not contain clipboard data.".into());
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        seed(&tx)?;
        let old = load(&tx, &revision.id)?;
        if old.as_ref().is_some_and(|old| !revision.newer_than(old)) {
            return Ok(false);
        }
        let private: bool = tx
            .query_row(
                "SELECT local_only FROM events WHERE id=?1",
                [&revision.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?
            .unwrap_or(false);
        // Incoming changes never overwrite this device's private copy.
        if private {
            return Ok(false);
        }
        if let Some(b) = &incoming {
            if let Some(serialized) = tx
                .query_row(
                    "SELECT value FROM settings WHERE key=?1",
                    [format!("sync/content/{}", b.id)],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(err)?
            {
                if serialized != immutable(b)? {
                    return Err("Shared event content changed without a new event ID.".into());
                }
            }
            for p in &bundle.payloads {
                tx.execute(
                    "INSERT OR IGNORE INTO payloads VALUES (?1,?2,?3)",
                    params![p.hash, p.mime, p.bytes],
                )
                .map_err(err)?;
            }
            let exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM events WHERE id=?1)",
                    [&b.id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if exists {
                tx.execute(
                    "UPDATE events SET pinned=?1,updated_at=?2 WHERE id=?3",
                    params![b.pinned, b.updated_at, b.id],
                )
                .map_err(err)?;
            }
            // A retained revision with absent content means local removal/retention. Keep it removed,
            // unless a newer pin change explicitly protects the clip.
            else if old.is_none()
                || old.as_ref().is_some_and(|r| r.status == "withdrawn")
                || b.pinned
            {
                let text = b
                    .text_hash
                    .as_deref()
                    .and_then(|h| payloads.get(h))
                    .map(|p| std::str::from_utf8(&p.bytes))
                    .transpose()
                    .map_err(err)?
                    .unwrap_or("");
                store::insert_event(&tx, b, &store::search_text(text, &b.files))?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO settings VALUES (?1,?2)",
                params![format!("sync/content/{}", b.id), immutable(b)?],
            )
            .map_err(err)?;
        } else {
            tx.execute("DELETE FROM events WHERE id=?1", [&revision.id])
                .map_err(err)?;
        }
        let mut saved = revision.clone();
        saved.shared = true;
        saved.available = false;
        save(&tx, &saved)?;
        advance(&tx, clock(&tx)?.max(revision.counter))?;
        store::retain(&tx)?;
        tx.commit().map_err(err)?;
        drop(conn);
        self.changes.changed();
        Ok(true)
    }
    pub fn delete_shared(&self, id: &str) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        seed(&tx)?;
        let private: bool = tx
            .query_row("SELECT local_only FROM events WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        if private {
            return Err("A local-only clip cannot be deleted on peers.".into());
        }
        record_local(&tx, id, &self.device, "deleted")?;
        let mut revision = load(&tx, id)?.unwrap();
        revision.shared = true;
        save(&tx, &revision)?;
        tx.execute("DELETE FROM events WHERE id=?1", [id])
            .map_err(err)?;
        store::collect(&tx)?;
        tx.commit().map_err(err)?;
        drop(conn);
        self.changes.changed();
        Ok(())
    }
    pub fn lan_get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        self.lock()?
            .query_row(
                "SELECT value FROM settings WHERE key=?1",
                [format!("lan/{key}")],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(err)?
            .map(|v| serde_json::from_str(&v).map_err(err))
            .transpose()
    }
    pub fn lan_set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.lock()?
            .execute(
                "INSERT OR REPLACE INTO settings VALUES (?1,?2)",
                params![
                    format!("lan/{key}"),
                    serde_json::to_string(value).map_err(err)?
                ],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn lan_update<T: Serialize + serde::de::DeserializeOwned + Default>(
        &self,
        key: &str,
        update: impl FnOnce(&mut T) -> Result<()>,
    ) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        let key = format!("lan/{key}");
        let value = tx
            .query_row("SELECT value FROM settings WHERE key=?1", [&key], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .map_err(err)?;
        let mut value: T = value
            .map(|v| serde_json::from_str(&v).map_err(err))
            .transpose()?
            .unwrap_or_default();
        update(&mut value)?;
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES (?1,?2)",
            params![key, serde_json::to_string(&value).map_err(err)?],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }
}
pub fn validate_snapshot(inventory: &Inventory) -> Result<()> {
    validate_inventory(&inventory.items)?;
    if inventory.hashes.len() > 400_000
        || inventory
            .hashes
            .iter()
            .any(|h| h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("Invalid peer payload inventory.".into());
    }
    Ok(())
}

pub fn validate_inventory(entries: &[Revision]) -> Result<()> {
    let mut ids = HashSet::new();
    if entries.len() > 100_000
        || entries.iter().any(|r| {
            r.id.is_empty()
                || r.id.len() > 128
                || r.actor.is_empty()
                || r.actor.len() > 128
                || r.counter < 1
                || r.counter >= i64::MAX
                || !["live", "deleted", "withdrawn"].contains(&r.status.as_str())
                || !ids.insert(&r.id)
        })
    {
        return Err("Invalid peer sync inventory.".into());
    }
    Ok(())
}
