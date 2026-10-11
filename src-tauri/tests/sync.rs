use std::path::Path;
use superclipboard_lib::{
    models::{Capture, Query, Settings},
    store::Store,
    sync::{self, Bundle},
};
fn open(dir: &Path, name: &str) -> Store {
    Store::open(&dir.join(format!("{name}.sqlite3"))).unwrap()
}
fn capture(store: &Store, text: &str) -> String {
    store
        .capture(Capture {
            text: Some(text.into()),
            html: Some(format!("<b>{text}</b>")),
            rtf: None,
            image: None,
            files: None,
            source_id: "editor".into(),
            source_name: "Editor".into(),
            attribution: "confirmed".into(),
            provenance: "live".into(),
        })
        .unwrap();
    store
        .query(&Query {
            text: text.into(),
            source: String::new(),
            kind: String::new(),
            pinned: false,
            offset: 0,
            limit: 100,
        })
        .unwrap()
        .blocks[0]
        .id
        .clone()
}
fn exchange(a: &Store, b: &Store) {
    let ai = a.sync_inventory().unwrap();
    let bi = b.sync_inventory().unwrap();
    for id in sync::wanted(&bi, &ai) {
        b.sync_receive(a.sync_bundle(&id).unwrap()).unwrap();
    }
    for id in sync::wanted(&ai, &bi) {
        a.sync_receive(b.sync_bundle(&id).unwrap()).unwrap();
    }
}
#[test]
fn repeated_sync_and_reopen_preserve_ids_formats_and_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let id = capture(&a, "中文 ::\r\n  complete text");
    capture(&b, "second");
    exchange(&a, &b);
    exchange(&a, &b);
    assert_eq!(a.stats().unwrap().total, 2);
    assert_eq!(b.stats().unwrap().total, 2);
    let block = b.block(&id).unwrap();
    assert_eq!(block.origin_device, a.device);
    assert_eq!(block.source_name, "Editor");
    assert_eq!(
        b.payload(block.text_hash.as_ref().unwrap()).unwrap(),
        "中文 ::\r\n  complete text".as_bytes()
    );
    assert!(block.html_hash.is_some());
    drop(b);
    let b = open(dir.path(), "b");
    exchange(&a, &b);
    assert_eq!(b.stats().unwrap().total, 2);
}
#[test]
fn concurrent_pin_changes_converge_without_wall_clock_ordering() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let id = capture(&a, "pin");
    exchange(&a, &b);
    a.update(&id, true, false).unwrap();
    b.update(&id, false, false).unwrap();
    let expected = a.device > b.device;
    exchange(&a, &b);
    exchange(&a, &b);
    assert_eq!(a.block(&id).unwrap().pinned, expected);
    assert_eq!(b.block(&id).unwrap().pinned, expected);
    b.update(&id, !expected, false).unwrap();
    exchange(&a, &b);
    assert_eq!(a.block(&id).unwrap().pinned, !expected);
}
#[test]
fn private_clips_never_advertise_content_and_withdrawal_reaches_old_peers() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let secret = capture(&a, "secret");
    a.update(&secret, false, true).unwrap();
    assert!(a.sync_inventory().unwrap().is_empty());
    assert!(a.sync_bundle(&secret).is_err());
    exchange(&a, &b);
    assert_eq!(b.stats().unwrap().total, 0);
    a.update(&secret, false, false).unwrap();
    exchange(&a, &b);
    assert!(b.block(&secret).is_ok());
    a.update(&secret, false, true).unwrap();
    exchange(&a, &b);
    assert!(b.block(&secret).is_err());
    assert!(a.block(&secret).unwrap().local_only);
    a.update(&secret, false, false).unwrap();
    exchange(&a, &b);
    assert!(b.block(&secret).is_ok());
}
#[test]
fn offline_shared_deletion_survives_restart_old_peer_and_archive() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let c = open(dir.path(), "c");
    let id = capture(&a, "delete everywhere");
    exchange(&a, &b);
    exchange(&a, &c);
    let archive = dir.path().join("old.scclip");
    c.export(&archive).unwrap();
    a.delete_shared(&id).unwrap();
    exchange(&a, &b);
    drop(a);
    let a = open(dir.path(), "a");
    exchange(&c, &a);
    exchange(&b, &c);
    for s in [&a, &b, &c] {
        assert_eq!(s.stats().unwrap().total, 0);
        assert_eq!(s.import(&archive).unwrap().added, 0);
    }
}
#[test]
fn local_removal_and_retention_do_not_delete_on_peers_or_redownload() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let id = capture(&a, "remove locally");
    exchange(&a, &b);
    b.delete(&id).unwrap();
    exchange(&a, &b);
    assert!(a.block(&id).is_ok());
    assert!(b.block(&id).is_err());
    std::thread::sleep(std::time::Duration::from_millis(2));
    let newer = capture(&a, "new");
    exchange(&a, &b);
    let settings = Settings {
        retention: 1,
        ..Settings::default()
    };
    b.save_settings(&settings).unwrap();
    exchange(&a, &b);
    exchange(&a, &b);
    assert_eq!(b.stats().unwrap().total, 1);
    assert!(b.block(&newer).is_ok());
    assert_eq!(a.stats().unwrap().total, 2);
}
#[test]
fn invalid_sync_is_atomic_and_immutable_content_cannot_be_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let id = capture(&a, "original");
    a.sync_inventory().unwrap();
    let mut corrupt = a.sync_bundle(&id).unwrap();
    corrupt.payloads[0].bytes.push(0);
    assert!(b.sync_receive(corrupt).is_err());
    assert_eq!(b.stats().unwrap().total, 0);
    exchange(&a, &b);
    let mut changed = a.sync_bundle(&id).unwrap();
    changed.revision.counter += 100;
    changed.block.as_mut().unwrap().source_name = "forged".into();
    assert!(b.sync_receive(changed).is_err());
    assert_eq!(b.block(&id).unwrap().source_name, "Editor");
    let mut invalid: Bundle = a.sync_bundle(&id).unwrap();
    invalid.revision.status = "deleted".into();
    assert!(b.sync_receive(invalid).is_err());
    assert!(b.block(&id).is_ok());
}
#[test]
fn existing_payloads_can_be_omitted_but_missing_bytes_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let a = open(dir.path(), "a");
    let b = open(dir.path(), "b");
    let id = capture(&a, "same bytes");
    exchange(&a, &b);
    let another = capture(&a, "same bytes");
    assert_ne!(id, another);
    a.sync_inventory().unwrap();
    let mut bundle = a.sync_bundle(&another).unwrap();
    bundle.payloads.clear();
    assert!(b.sync_receive(bundle.clone()).unwrap());
    assert_eq!(b.stats().unwrap().total, 2);
    let empty = open(dir.path(), "empty");
    assert!(empty.sync_receive(bundle).is_err());
    assert_eq!(empty.stats().unwrap().total, 0);
}
