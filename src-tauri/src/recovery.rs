//! Explicit installation recovery. Credentials never enter archives or LAN offers.
use crate::{
    lan::{hex, Peer},
    models::Block,
    store::{err, Result, Store, COLUMNS},
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use snow::resolvers::CryptoResolver;
use std::{collections::HashSet, path::Path};

const CLAIMS: &str = "lan/recovery/claims";
const OWNED: &str = "lan/recovery/owned/";
const OFFERS: &str = "lan/recovery/offers";
const ROUTES: &str = "lan/recovery/routes";
const DENIED: &str = "lan/recovery/denied";
const PENDING: &str = "lan/recovery/pending";
const MAX_ORIGINS: usize = 1024;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Credential {
    pub private: Vec<u8>,
    pub public: Vec<u8>,
}
#[derive(Serialize, Deserialize)]
struct Restore {
    id: String,
    identity: Credential,
    clock: i64,
}
#[derive(Serialize, Deserialize)]
struct Owned {
    origin: String,
    files: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub origin: String,
    pub version: String,
    pub count: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub source: String,
    pub key: String,
    #[serde(flatten)]
    pub offer: Offer,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub origin: String,
    pub source: String,
    pub key: String,
    pub version: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub origin: String,
    pub count: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreview {
    pub origin: String,
    pub available: usize,
    pub unavailable: usize,
    pub examples: Vec<String>,
    pub problems: Vec<String>,
    pub fingerprint: String,
    pub clips: Vec<ClipPreview>,
    pub total: usize,
    pub offset: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipPreview {
    pub id: String,
    pub paths: Vec<String>,
    pub error: Option<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPreview {
    pub id: String,
    pub public_key: String,
    pub matching_clips: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub candidates: Vec<Candidate>,
    pub claims: Vec<Offer>,
    pub requests: Vec<Request>,
    pub routes: Vec<Route>,
    pub restart_required: bool,
    pub error: Option<String>,
}
fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 128
}
fn get<T: serde::de::DeserializeOwned + Default>(conn: &Connection, key: &str) -> Result<T> {
    conn.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .map_err(err)?
    .map(|v| serde_json::from_str(&v).map_err(err))
    .transpose()
    .map(|v| v.unwrap_or_default())
}
fn put<T: Serialize>(conn: &Connection, key: &str, value: &T) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO settings VALUES (?1,?2)",
        params![key, serde_json::to_string(value).map_err(err)?],
    )
    .map_err(err)?;
    Ok(())
}
fn blocks(conn: &Connection, origin: &str) -> Result<Vec<Block>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM events WHERE origin_device=?1 AND files_json!='[]' ORDER BY observed_at DESC,id")).map_err(err)?;
    let result = stmt
        .query_map([origin], crate::store::from_row)
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(result)
}
pub(crate) fn owns(store: &Store, block: &Block) -> Result<bool> {
    if block.origin_device == store.device {
        return Ok(true);
    }
    let conn = store.lock()?;
    let saved: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key=?1",
            [format!("{OWNED}{}", block.id)],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let Some(saved) = saved else {
        return Ok(false);
    };
    let owned: Owned = serde_json::from_str(&saved)
        .map_err(|_| "Recovered file permission is damaged. Review recovery again.")?;
    Ok(owned.origin == block.origin_device
        && owned.files == serde_json::to_string(&block.files).map_err(err)?)
}
pub(crate) fn offers(store: &Store) -> Result<Vec<Offer>> {
    let conn = store.lock()?;
    let claims: Vec<Offer> = get(&conn, CLAIMS)?;
    let mut offered = vec![];
    for mut claim in claims {
        // Recovery metadata must not advertise never-shared private clips.
        claim.count = conn.query_row("SELECT COUNT(*) FROM events e JOIN settings o ON o.key='lan/recovery/owned/' || e.id AND json_extract(o.value,'$.origin')=e.origin_device AND json_extract(o.value,'$.files')=e.files_json JOIN settings s ON s.key='sync/item/' || e.id WHERE e.origin_device=?1 AND e.local_only=0 AND json_extract(s.value,'$.status')='live'", [&claim.origin], |r| r.get(0)).map_err(err)?;
        if claim.count > 0 {
            offered.push(claim);
        }
    }
    Ok(offered)
}
pub fn status(store: &Store) -> Result<Status> {
    let conn = store.lock()?;
    let mut stmt = conn.prepare("SELECT origin_device,COUNT(*) FROM events WHERE origin_device!=?1 AND files_json!='[]' GROUP BY origin_device ORDER BY origin_device LIMIT 1024").map_err(err)?;
    let candidates = stmt
        .query_map([&store.device], |r| {
            Ok(Candidate {
                origin: r.get(0)?,
                count: r.get(1)?,
            })
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    let all: Vec<Request> = get(&conn, OFFERS)?;
    let denied: Vec<Request> = get(&conn, DENIED)?;
    let routes: Vec<Route> = get(&conn, ROUTES)?;
    let peers: Vec<Peer> = get(&conn, "lan/peers")?;
    let requests = all
        .into_iter()
        .filter(|r| {
            peers
                .iter()
                .any(|p| p.id == r.source && p.public_key == r.key)
                && !denied
                    .iter()
                    .any(|d| d.source == r.source && d.key == r.key && d.offer == r.offer)
                && !routes.iter().any(|v| {
                    v.origin == r.offer.origin
                        && v.source == r.source
                        && v.key == r.key
                        && v.version == r.offer.version
                })
        })
        .collect();
    Ok(Status {
        candidates,
        claims: get(&conn, CLAIMS)?,
        requests,
        routes,
        restart_required: conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE key=?1)",
                [PENDING],
                |r| r.get(0),
            )
            .map_err(err)?,
        error: get(&conn, "lan/recovery/error")?,
    })
}
pub fn preview_files(store: &Store, origin: &str) -> Result<FilePreview> {
    preview_file_page(store, origin, 0)
}
pub fn preview_file_page(store: &Store, origin: &str, offset: usize) -> Result<FilePreview> {
    if !valid_id(origin) || origin == store.device {
        return Err("Choose an old device ID from imported file history.".into());
    }
    let clips = blocks(&*store.lock()?, origin)?;
    if clips.is_empty() {
        return Err("No retained file clips belong to this old device ID.".into());
    }
    if offset >= clips.len() || offset > 100_000 {
        return Err("No file clips on this page. Review from the first page.".into());
    }
    let total = clips.len();
    let mut preview = FilePreview {
        origin: origin.into(),
        available: 0,
        unavailable: 0,
        examples: vec![],
        problems: vec![],
        fingerprint: String::new(),
        clips: vec![],
        total,
        offset,
    };
    let mut fingerprint = Sha256::new();
    for (index, block) in clips.into_iter().enumerate() {
        let result = crate::transfer::check_recovery_files(&block);
        if index >= offset && index < offset + 50 {
            preview.clips.push(ClipPreview {
                id: block.id.clone(),
                paths: block.files.iter().map(|f| f.path.clone()).collect(),
                error: result.as_ref().err().cloned(),
            });
        }
        match result {
            Ok(()) => {
                fingerprint.update(serde_json::to_vec(&(&block.id, &block.files)).map_err(err)?);
                preview.available += 1;
                if preview.examples.len() < 5 {
                    preview.examples.push(
                        block
                            .files
                            .iter()
                            .map(|f| f.path.as_str())
                            .collect::<Vec<_>>()
                            .join(" · "),
                    );
                }
            }
            Err(error) => {
                preview.unavailable += 1;
                if preview.problems.len() < 5 {
                    preview.problems.push(error);
                }
            }
        }
    }
    preview.fingerprint = format!("{:x}", fingerprint.finalize());
    Ok(preview)
}
fn claim(conn: &Connection, origin: &str, ids: &[String]) -> Result<Offer> {
    if ids.len() > 100_000 {
        return Err("Recovery supports at most 100,000 file clips per identity.".into());
    }
    let mut claims: Vec<Offer> = get(conn, CLAIMS)?;
    claims.retain(|c| c.origin != origin);
    if claims.len() >= MAX_ORIGINS {
        return Err("Too many recovered device identities.".into());
    }
    let offer = Offer {
        origin: origin.into(),
        version: uuid::Uuid::new_v4().to_string(),
        count: ids.len(),
    };
    conn.execute(
        "DELETE FROM settings WHERE substr(key,1,19)='lan/recovery/owned/' AND json_extract(value,'$.origin')=?1",
        [origin],
    )
    .map_err(err)?;
    for id in ids {
        let block = conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM events WHERE id=?1 AND origin_device=?2"),
                params![id, origin],
                crate::store::from_row,
            )
            .map_err(err)?;
        put(
            conn,
            &format!("{OWNED}{id}"),
            &Owned {
                origin: origin.into(),
                files: serde_json::to_string(&block.files).map_err(err)?,
            },
        )?;
    }
    if !ids.is_empty() {
        claims.push(offer.clone());
    }
    put(conn, CLAIMS, &claims)?;
    Ok(offer)
}
pub fn recover_files(
    store: &Store,
    origin: &str,
    selected: &[String],
    fingerprint: &str,
    offset: usize,
) -> Result<Offer> {
    let preview = preview_file_page(store, origin, offset)?;
    let selected_set: HashSet<_> = selected.iter().collect();
    if selected.is_empty()
        || selected.len() > 50
        || selected_set.len() != selected.len()
        || preview.fingerprint != fingerprint
        || selected.iter().any(|id| {
            !preview
                .clips
                .iter()
                .any(|clip| &clip.id == id && clip.error.is_none())
        })
    {
        return Err("The recovery preview changed. Review the files again.".into());
    }
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    let clips = blocks(&tx, origin)?;
    let mut digest = Sha256::new();
    let mut verified = HashSet::new();
    for block in clips
        .iter()
        .filter(|b| crate::transfer::check_recovery_files(b).is_ok())
    {
        digest.update(serde_json::to_vec(&(&block.id, &block.files)).map_err(err)?);
        verified.insert(block.id.clone());
    }
    if selected.iter().any(|id| !verified.contains(id))
        || format!("{:x}", digest.finalize()) != fingerprint
    {
        return Err("The files changed. Review recovery again.".into());
    }
    let mut stmt = tx.prepare("SELECT e.id FROM events e JOIN settings o ON o.key='lan/recovery/owned/' || e.id WHERE e.origin_device=?1 AND json_extract(o.value,'$.origin')=e.origin_device AND json_extract(o.value,'$.files')=e.files_json").map_err(err)?;
    let mut ids = stmt
        .query_map([origin], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    drop(stmt);
    let additional = selected
        .iter()
        .filter(|id| !ids.contains(id))
        .cloned()
        .collect::<Vec<_>>();
    ids.extend(additional);
    let offer = claim(&tx, origin, &ids)?;
    let mut peers: Vec<Peer> = get(&tx, "lan/peers")?;
    peers.retain(|p| p.id != origin);
    let mut blocked: Vec<String> = get(&tx, "lan/blocked")?;
    if !blocked.iter().any(|id| id == origin) {
        blocked.push(origin.into());
    }
    let mut routes: Vec<Route> = get(&tx, ROUTES)?;
    routes.retain(|r| r.origin != origin);
    put(&tx, "lan/peers", &peers)?;
    put(&tx, "lan/blocked", &blocked)?;
    put(&tx, ROUTES, &routes)?;
    tx.commit().map_err(err)?;
    drop(conn);
    store.changes.group_changed();
    Ok(offer)
}
pub fn stop_claim(store: &Store, origin: &str) -> Result<()> {
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    claim(&tx, origin, &[])?;
    tx.commit().map_err(err)?;
    drop(conn);
    store.changes.group_changed();
    Ok(())
}
pub(crate) fn receive(store: &Store, source: &Peer, incoming: Option<&[Offer]>) -> Result<()> {
    // Missing metadata from an older build cannot withdraw an existing approval.
    let Some(incoming) = incoming else {
        return Ok(());
    };
    let mut seen = HashSet::new();
    if incoming.len() > MAX_ORIGINS
        || incoming.iter().any(|o| {
            !valid_id(&o.origin)
                || o.origin == source.id
                || o.origin == store.device
                || !valid_id(&o.version)
                || o.count == 0
                || o.count > 100_000
                || !seen.insert(&o.origin)
        })
    {
        return Err("Invalid device recovery offers.".into());
    }
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    let mut offers: Vec<Request> = get(&tx, OFFERS)?;
    let previous_offers = offers.clone();
    offers.retain(|r| r.source != source.id);
    offers.extend(incoming.iter().cloned().map(|offer| Request {
        source: source.id.clone(),
        key: source.public_key.clone(),
        offer,
    }));
    if offers.len() > MAX_ORIGINS {
        return Err("Too many pending device recovery offers.".into());
    }
    let mut routes: Vec<Route> = get(&tx, ROUTES)?;
    let previous_routes = routes.clone();
    routes.retain(|r| {
        r.source != source.id
            || (r.key == source.public_key
                && incoming
                    .iter()
                    .any(|o| o.origin == r.origin && o.version == r.version))
    });
    if offers == previous_offers && routes == previous_routes {
        return Ok(());
    }
    put(&tx, OFFERS, &offers)?;
    put(&tx, ROUTES, &routes)?;
    tx.commit().map_err(err)
}
pub fn approve(store: &Store, source: &str, key: &str, origin: &str, version: &str) -> Result<()> {
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    let mut peers: Vec<Peer> = get(&tx, "lan/peers")?;
    if !peers.iter().any(|p| p.id == source && p.public_key == key) {
        return Err("Pair and verify the replacement computer first.".into());
    }
    let offers: Vec<Request> = get(&tx, OFFERS)?;
    if origin == store.device
        || !offers.iter().any(|r| {
            r.source == source
                && r.key == key
                && r.offer.origin == origin
                && r.offer.version == version
        })
    {
        return Err("The recovery request changed. Review it again.".into());
    }
    let mut routes: Vec<Route> = get(&tx, ROUTES)?;
    routes.retain(|r| r.origin != origin);
    routes.push(Route {
        origin: origin.into(),
        source: source.into(),
        key: key.into(),
        version: version.into(),
    });
    // Retire the old direct identity, including stale introductions. The route
    // grants only this pinned replacement access to the historical origin.
    peers.retain(|p| p.id != origin);
    let mut blocked: Vec<String> = get(&tx, "lan/blocked")?;
    if !blocked.iter().any(|id| id == origin) {
        blocked.push(origin.into());
    }
    put(&tx, "lan/peers", &peers)?;
    put(&tx, "lan/blocked", &blocked)?;
    put(&tx, ROUTES, &routes)?;
    tx.commit().map_err(err)?;
    drop(conn);
    store.changes.group_changed();
    Ok(())
}
pub fn reject(store: &Store, source: &str, origin: &str, version: &str) -> Result<()> {
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    let offers: Vec<Request> = get(&tx, OFFERS)?;
    let offer = offers
        .into_iter()
        .find(|r| r.source == source && r.offer.origin == origin && r.offer.version == version)
        .ok_or("The recovery request changed.")?;
    let mut denied: Vec<Request> = get(&tx, DENIED)?;
    denied.retain(|d| d.source != source || d.offer.origin != origin);
    if denied.len() >= MAX_ORIGINS {
        denied.remove(0);
    }
    denied.push(offer);
    put(&tx, DENIED, &denied)?;
    tx.commit().map_err(err)
}
pub fn remove_route(store: &Store, origin: &str) -> Result<()> {
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    let mut routes: Vec<Route> = get(&tx, ROUTES)?;
    routes.retain(|r| r.origin != origin);
    put(&tx, ROUTES, &routes)?;
    let offers: Vec<Request> = get(&tx, OFFERS)?;
    let mut denied: Vec<Request> = get(&tx, DENIED)?;
    denied.retain(|r| r.offer.origin != origin);
    denied.extend(offers.into_iter().filter(|r| r.offer.origin == origin));
    put(&tx, DENIED, &denied)?;
    tx.commit().map_err(err)
}
pub(crate) fn forget(store: &Store, id: &str) -> Result<()> {
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    let mut routes: Vec<Route> = get(&tx, ROUTES)?;
    routes.retain(|r| r.source != id && r.origin != id);
    put(&tx, ROUTES, &routes)?;
    let mut offers: Vec<Request> = get(&tx, OFFERS)?;
    offers.retain(|r| r.source != id);
    put(&tx, OFFERS, &offers)?;
    tx.commit().map_err(err)
}
pub(crate) fn route(store: &Store, origin: &str) -> Result<Option<Route>> {
    let routes: Vec<Route> = get(&*store.lock()?, ROUTES)?;
    Ok(routes.into_iter().find(|r| r.origin == origin))
}
pub(crate) fn validate_credential(credential: &Credential) -> Result<()> {
    if credential.private.len() != 32 || credential.public.len() != 32 {
        return Err("Original device identity is damaged.".into());
    }
    let mut dh = snow::resolvers::DefaultResolver
        .resolve_dh(&snow::params::DHChoice::Curve25519)
        .ok_or("Device key validation is unavailable.")?;
    dh.set(&credential.private);
    if dh.pubkey() != credential.public {
        return Err("Original device key does not match its private key.".into());
    }
    Ok(())
}
fn original(path: &Path) -> Result<Restore> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
    let id: String = conn.query_row("SELECT value FROM meta WHERE key='device'", [], |r| r.get(0)).map_err(|_| "This file has no device identity. Choose the original data/history.sqlite3, not a history archive.")?;
    if !valid_id(&id) {
        return Err("Original device ID is damaged.".into());
    }
    let text: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key='lan/identity'",
            [],
            |r| r.get(0),
        )
        .map_err(|_| {
            "This database has no LAN device key. Choose the original installation's database."
        })?;
    let identity =
        serde_json::from_str(&text).map_err(|_| "Original device identity is damaged.")?;
    validate_credential(&identity)?;
    let clock = conn
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM settings WHERE key='sync/clock'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(0);
    if clock < 0 || clock == i64::MAX {
        return Err("Original sync clock is invalid.".into());
    }
    Ok(Restore {
        id,
        identity,
        clock,
    })
}
pub fn preview_identity(store: &Store, path: &Path) -> Result<IdentityPreview> {
    let original = original(path)?;
    if original.id == store.device {
        return Err("This installation already has that device ID.".into());
    }
    let count = store
        .lock()?
        .query_row(
            "SELECT COUNT(*) FROM events WHERE origin_device=?1",
            [&original.id],
            |r| r.get(0),
        )
        .map_err(err)?;
    Ok(IdentityPreview {
        id: original.id,
        public_key: hex(&original.identity.public),
        matching_clips: count,
    })
}
pub fn stage_identity(store: &Store, path: &Path, id: &str, public_key: &str) -> Result<()> {
    let original = original(path)?;
    if original.id != id || hex(&original.identity.public) != public_key || id == store.device {
        return Err("The original identity changed. Review it again.".into());
    }
    let mut conn = store.lock()?;
    let tx = conn.transaction().map_err(err)?;
    put(&tx, PENDING, &original)?;
    tx.execute("DELETE FROM settings WHERE key='lan/recovery/error'", [])
        .map_err(err)?;
    tx.commit().map_err(err)
}
pub fn cancel_identity(store: &Store) -> Result<()> {
    store
        .lock()?
        .execute("DELETE FROM settings WHERE key=?1", [PENDING])
        .map_err(err)?;
    Ok(())
}
pub(crate) fn apply_pending(conn: &mut Connection) -> Result<()> {
    let text: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key=?1", [PENDING], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    let Some(text) = text else {
        return Ok(());
    };
    let restore: Restore =
        serde_json::from_str(&text).map_err(|_| "Pending device recovery is damaged.")?;
    validate_credential(&restore.identity)?;
    if !valid_id(&restore.id) || restore.clock < 0 || restore.clock == i64::MAX {
        return Err("Pending device identity or clock is damaged.".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let previous: String = tx
        .query_row("SELECT value FROM meta WHERE key='device'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    if previous != restore.id {
        let ids = blocks(&tx, &previous)?
            .into_iter()
            .map(|b| b.id)
            .collect::<Vec<_>>();
        claim(&tx, &previous, &ids)?;
    }
    claim(&tx, &restore.id, &[])?;
    let mut routes: Vec<Route> = get(&tx, ROUTES)?;
    routes.retain(|r| r.origin != restore.id && r.source != restore.id && r.source != previous);
    put(&tx, ROUTES, &routes)?;
    let mut offers: Vec<Request> = get(&tx, OFFERS)?;
    offers
        .retain(|r| r.offer.origin != restore.id && r.source != restore.id && r.source != previous);
    put(&tx, OFFERS, &offers)?;
    let mut peers: Vec<Peer> = get(&tx, "lan/peers")?;
    peers.retain(|p| p.id != previous && p.id != restore.id);
    put(&tx, "lan/peers", &peers)?;
    put(&tx, "lan/identity", &restore.identity)?;
    let clock: i64 = tx
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM settings WHERE key='sync/clock'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(0);
    tx.execute(
        "INSERT OR REPLACE INTO settings VALUES ('sync/clock',?1)",
        [clock.max(restore.clock).to_string()],
    )
    .map_err(err)?;
    tx.execute("UPDATE meta SET value=?1 WHERE key='device'", [&restore.id])
        .map_err(err)?;
    tx.execute("DELETE FROM settings WHERE key=?1", [PENDING])
        .map_err(err)?;
    tx.commit().map_err(err)
}
pub(crate) fn failed_pending(conn: &mut Connection, error: &str) -> Result<()> {
    let tx = conn.transaction().map_err(err)?;
    tx.execute("DELETE FROM settings WHERE key=?1", [PENDING])
        .map_err(err)?;
    put(
        &tx,
        "lan/recovery/error",
        &Some(format!(
            "Identity recovery was cancelled: {error} Current history and identity were kept."
        )),
    )?;
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        lan::Lan,
        models::{Capture, FileRef, Query},
    };
    use std::sync::Arc;
    fn capture(store: &Store, path: &Path) -> Block {
        store
            .capture(Capture {
                text: Some(path.to_string_lossy().into_owned()),
                html: None,
                rtf: None,
                image: None,
                files: Some(vec![FileRef {
                    path: path.to_string_lossy().into_owned(),
                    name: path.file_name().unwrap().to_string_lossy().into_owned(),
                    directory: false,
                    size: Some(std::fs::metadata(path).unwrap().len()),
                    modified: None,
                }]),
                source_id: "test".into(),
                source_name: "Test".into(),
                attribution: "confirmed".into(),
                provenance: "live".into(),
            })
            .unwrap();
        store
            .query(&Query {
                text: path.to_string_lossy().into_owned(),
                source: String::new(),
                kind: String::new(),
                pinned: false,
                limit: 10,
                offset: 0,
            })
            .unwrap()
            .blocks
            .remove(0)
    }
    #[test]
    fn original_identity_restore_is_deferred_atomic_and_preserves_both_histories() {
        let dir = tempfile::tempdir().unwrap();
        let old = Arc::new(Store::open(&dir.path().join("original.sqlite3")).unwrap());
        let _lan = Lan::new(old.clone(), || {}).unwrap();
        old.lock()
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO settings VALUES ('sync/clock','500')",
                [],
            )
            .unwrap();
        let file = dir.path().join("original.txt");
        std::fs::write(&file, b"original").unwrap();
        let original = capture(&old, &file);
        let archive = dir.path().join("history.scclip");
        old.export(&archive).unwrap();
        let fresh = Arc::new(Store::open(&dir.path().join("fresh.sqlite3")).unwrap());
        let _fresh_lan = Lan::new(fresh.clone(), || {}).unwrap();
        fresh.import(&archive).unwrap();
        let new_file = dir.path().join("new.txt");
        std::fs::write(&new_file, b"new").unwrap();
        let new = capture(&fresh, &new_file);
        let current_id = fresh.device.clone();
        assert!(!fresh.owns_files(&original).unwrap());
        assert!(preview_identity(&fresh, &archive)
            .unwrap_err()
            .contains("no device identity"));
        let preview = preview_identity(&fresh, &old.path).unwrap();
        assert_eq!(preview.matching_clips, 1);
        assert!(stage_identity(&fresh, &old.path, &preview.id, &"00".repeat(32)).is_err());
        stage_identity(&fresh, &old.path, &preview.id, &preview.public_key).unwrap();
        assert_eq!(fresh.device, current_id);
        assert!(status(&fresh).unwrap().restart_required);
        cancel_identity(&fresh).unwrap();
        assert!(!status(&fresh).unwrap().restart_required);
        stage_identity(&fresh, &old.path, &preview.id, &preview.public_key).unwrap();
        let reopened = Store::open(&fresh.path).unwrap();
        assert_eq!(reopened.device, old.device);
        assert_eq!(reopened.stats().unwrap().total, 2);
        assert_eq!(
            reopened.block(&original.id).unwrap().origin_device,
            old.device
        );
        assert_eq!(reopened.block(&new.id).unwrap().origin_device, current_id);
        assert!(reopened.owns_files(&original).unwrap());
        assert!(reopened.owns_files(&new).unwrap());
        assert_eq!(
            reopened
                .lock()
                .unwrap()
                .query_row(
                    "SELECT CAST(value AS INTEGER) FROM settings WHERE key='sync/clock'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            501
        );
        let identity: Credential = reopened.lan_get("identity").unwrap().unwrap();
        assert_eq!(hex(&identity.public), preview.public_key);
        assert!(!status(&reopened).unwrap().restart_required);
        assert_eq!(status(&reopened).unwrap().claims[0].origin, current_id);
    }
    #[test]
    fn recovery_freezes_reviewed_clip_ids_and_never_grants_later_imports() {
        let dir = tempfile::tempdir().unwrap();
        let old = Store::open(&dir.path().join("old.sqlite3")).unwrap();
        let file = dir.path().join("first.txt");
        std::fs::write(&file, b"first").unwrap();
        let first = capture(&old, &file);
        let archive = dir.path().join("one.scclip");
        old.export(&archive).unwrap();
        let fresh = Store::open(&dir.path().join("fresh.sqlite3")).unwrap();
        fresh.import(&archive).unwrap();
        let preview = preview_files(&fresh, &old.device).unwrap();
        assert_eq!(preview.available, 1);
        let other = dir.path().join("second.txt");
        std::fs::write(&other, b"second").unwrap();
        let second = capture(&old, &other);
        let more = dir.path().join("two.scclip");
        old.export(&more).unwrap();
        fresh.import(&more).unwrap();
        assert!(recover_files(
            &fresh,
            &old.device,
            &[first.id.clone()],
            &preview.fingerprint,
            preview.offset
        )
        .unwrap_err()
        .contains("preview changed"));
        std::fs::write(&other, b"changed length").unwrap();
        let preview = preview_files(&fresh, &old.device).unwrap();
        assert_eq!((preview.available, preview.unavailable), (1, 1));
        recover_files(
            &fresh,
            &old.device,
            &[first.id.clone()],
            &preview.fingerprint,
            preview.offset,
        )
        .unwrap();
        assert!(fresh.owns_files(&first).unwrap());
        assert_eq!(offers(&fresh).unwrap().len(), 1);
        fresh.update(&first.id, false, true).unwrap();
        assert!(offers(&fresh).unwrap().is_empty());
        fresh.update(&first.id, false, false).unwrap();
        assert!(!fresh.owns_files(&second).unwrap());
        let third_file = dir.path().join("third.txt");
        std::fs::write(&third_file, b"later").unwrap();
        let third = capture(&old, &third_file);
        let more = dir.path().join("three.scclip");
        old.export(&more).unwrap();
        fresh.import(&more).unwrap();
        assert!(!fresh.owns_files(&third).unwrap());
        let exported = dir.path().join("recovered.scclip");
        fresh.export(&exported).unwrap();
        let another = Store::open(&dir.path().join("another.sqlite3")).unwrap();
        another.import(&exported).unwrap();
        assert!(!another.owns_files(&first).unwrap());
        fresh.clear().unwrap();
        old.lock()
            .unwrap()
            .execute(
                "UPDATE events SET files_json=?1 WHERE id=?2",
                params![serde_json::to_string(&third.files).unwrap(), &first.id],
            )
            .unwrap();
        let replaced = dir.path().join("reused-id.scclip");
        old.export(&replaced).unwrap();
        fresh.import(&replaced).unwrap();
        assert!(
            !fresh.owns_files(&fresh.block(&first.id).unwrap()).unwrap(),
            "A reused event ID cannot authorize different local paths"
        );
        stop_claim(&fresh, &old.device).unwrap();
        assert!(!fresh.owns_files(&first).unwrap());
    }
    fn peer(id: &str) -> Peer {
        Peer {
            id: id.into(),
            name: id.into(),
            address: "127.0.0.1:45877".into(),
            public_key: "12".repeat(32),
            last_sync: None,
            error: String::new(),
            introduced_by: None,
        }
    }
    #[test]
    fn replacements_require_fresh_explicit_approval_and_retire_old_keys() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("receiver.sqlite3")).unwrap();
        let source = peer("new-source");
        store
            .lan_set("peers", &vec![peer("old-source"), source.clone()])
            .unwrap();
        let offer = Offer {
            origin: "old-source".into(),
            version: "review-1".into(),
            count: 1,
        };
        receive(&store, &source, Some(&[offer.clone()])).unwrap();
        assert!(route(&store, "old-source").unwrap().is_none());
        assert!(approve(
            &store,
            &source.id,
            "wrong-key",
            &offer.origin,
            &offer.version
        )
        .is_err());
        assert!(approve(
            &store,
            &source.id,
            &source.public_key,
            &offer.origin,
            "stale-review"
        )
        .is_err());
        approve(
            &store,
            &source.id,
            &source.public_key,
            &offer.origin,
            &offer.version,
        )
        .unwrap();
        let peers: Vec<Peer> = store.lan_get("peers").unwrap().unwrap();
        assert_eq!(peers.len(), 1);
        let blocked: Vec<String> = store.lan_get("blocked").unwrap().unwrap();
        assert!(blocked.contains(&offer.origin));
        assert!(status(&store).unwrap().requests.is_empty());
        receive(&store, &source, None).unwrap();
        assert!(route(&store, &offer.origin).unwrap().is_some());
        receive(&store, &source, Some(&[])).unwrap();
        assert!(route(&store, &offer.origin).unwrap().is_none());
        receive(&store, &source, Some(&[offer.clone()])).unwrap();
        reject(&store, &source.id, &offer.origin, &offer.version).unwrap();
        receive(&store, &source, Some(&[offer.clone()])).unwrap();
        assert!(status(&store).unwrap().requests.is_empty());
        let changed = Offer {
            version: "review-2".into(),
            ..offer
        };
        receive(&store, &source, Some(&[changed])).unwrap();
        assert_eq!(status(&store).unwrap().requests.len(), 1);
        forget(&store, &source.id).unwrap();
        assert!(status(&store).unwrap().requests.is_empty());
    }
    #[test]
    fn invalid_offers_and_corrupt_original_keys_do_not_change_approval() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("receiver.sqlite3")).unwrap();
        let source = peer("source");
        let offer = Offer {
            origin: "old".into(),
            version: "review".into(),
            count: 1,
        };
        assert!(receive(&store, &source, Some(&[offer.clone(), offer.clone()])).is_err());
        assert!(receive(
            &store,
            &source,
            Some(&[Offer {
                origin: store.device.clone(),
                ..offer
            }])
        )
        .is_err());
        assert!(status(&store).unwrap().requests.is_empty());
        let old = Arc::new(Store::open(&dir.path().join("old.sqlite3")).unwrap());
        let _lan = Lan::new(old.clone(), || {}).unwrap();
        let mut credential: Credential = old.lan_get("identity").unwrap().unwrap();
        credential.public[0] ^= 1;
        old.lan_set("identity", &credential).unwrap();
        assert!(preview_identity(&store, &old.path)
            .unwrap_err()
            .contains("does not match"));
        assert!(!status(&store).unwrap().restart_required);
    }
    #[test]
    fn selected_pages_add_permissions_without_authorizing_unselected_paths() {
        let dir = tempfile::tempdir().unwrap();
        let old = Store::open(&dir.path().join("old.sqlite3")).unwrap();
        for i in 0..53 {
            let file = dir.path().join(format!("{i}.txt"));
            std::fs::write(&file, b"original").unwrap();
            capture(&old, &file);
        }
        let archive = dir.path().join("old.scclip");
        old.export(&archive).unwrap();
        let fresh = Store::open(&dir.path().join("fresh.sqlite3")).unwrap();
        fresh.import(&archive).unwrap();
        let first = preview_files(&fresh, &old.device).unwrap();
        assert_eq!((first.clips.len(), first.total), (50, 53));
        let next = preview_file_page(&fresh, &old.device, 50).unwrap();
        assert_eq!(next.clips.len(), 3);
        let id = first.clips[0].id.clone();
        let later = next.clips[0].id.clone();
        assert!(
            recover_files(&fresh, &old.device, &[later.clone()], &first.fingerprint, 0).is_err()
        );
        assert!(recover_files(
            &fresh,
            &old.device,
            &[id.clone(), id.clone()],
            &first.fingerprint,
            0
        )
        .is_err());
        recover_files(&fresh, &old.device, &[id.clone()], &first.fingerprint, 0).unwrap();
        assert!(fresh.owns_files(&fresh.block(&id).unwrap()).unwrap());
        assert!(!fresh
            .owns_files(&fresh.block(&first.clips[1].id).unwrap())
            .unwrap());
        assert!(!fresh.owns_files(&fresh.block(&later).unwrap()).unwrap());
        let offer =
            recover_files(&fresh, &old.device, &[later.clone()], &next.fingerprint, 50).unwrap();
        assert_eq!(offer.count, 2);
        assert!(fresh.owns_files(&fresh.block(&id).unwrap()).unwrap());
        assert!(fresh.owns_files(&fresh.block(&later).unwrap()).unwrap());
        assert!(!fresh
            .owns_files(&fresh.block(&next.clips[1].id).unwrap())
            .unwrap());
    }
    #[test]
    fn corrupt_pending_restore_keeps_current_identity_and_history_usable() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("current.sqlite3")).unwrap();
        let file = dir.path().join("clip.txt");
        std::fs::write(&file, b"keep").unwrap();
        let block = capture(&store, &file);
        put(
            &*store.lock().unwrap(),
            PENDING,
            &serde_json::json!({"id":"other", "identity":{"private":[],"public":[]}, "clock":0}),
        )
        .unwrap();
        let restarted = Store::open(&store.path).unwrap();
        assert_eq!(restarted.device, store.device);
        assert_eq!(
            restarted.block(&block.id).unwrap().origin_device,
            store.device
        );
        let status = status(&restarted).unwrap();
        assert!(!status.restart_required);
        assert!(status
            .error
            .unwrap()
            .contains("Current history and identity were kept"));
    }
}
