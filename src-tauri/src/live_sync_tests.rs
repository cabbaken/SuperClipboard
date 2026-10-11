use super::*;
use crate::models::{Capture, FileRef, Query};
use std::{ops::Deref, path::Path, sync::mpsc, time::Instant};

struct Device(Arc<Lan>);
impl Deref for Device {
    type Target = Arc<Lan>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        let mut config = self.config().unwrap();
        config.enabled = false;
        let _ = self.configure(config);
    }
}
fn device(dir: &Path, name: &str, automatic: bool) -> Device {
    let store = Arc::new(Store::open(&dir.join(format!("{name}.sqlite3"))).unwrap());
    let lan = if automatic {
        Lan::new(store, || {})
    } else {
        Lan::create(store, || {}, false)
    }
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    lan.configure(Config {
        enabled: true,
        name: name.into(),
        port,
        sync_on_startup: false,
    })
    .unwrap();
    Device(lan)
}
fn input(text: &str) -> Capture {
    Capture {
        text: Some(text.into()),
        html: None,
        rtf: None,
        image: None,
        files: None,
        source_id: "test".into(),
        source_name: "Test".into(),
        attribution: "confirmed".into(),
        provenance: "live".into(),
    }
}
fn capture(lan: &Lan, text: &str) {
    assert!(lan.store.capture(input(text)).unwrap());
}
fn page(lan: &Lan, text: &str) -> crate::models::Page {
    lan.store
        .query(&Query {
            text: text.into(),
            source: "".into(),
            kind: "".into(),
            pinned: false,
            limit: 100,
            offset: 0,
        })
        .unwrap()
}
fn wait(reason: &str, timeout: u64, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(timeout);
    while !done() {
        assert!(Instant::now() < until, "Timed out: {reason}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn live_history_reaches_all_paired_devices_and_relay_quiesces_without_duplicate_events() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", true);
    let b = device(dir.path(), "b", true);
    let c = device(dir.path(), "c", true);
    tests::pair(&a, &b);
    tests::pair(&b, &c);
    // No Sync now calls: changes written through the same store used by native
    // clipboard capture must fan out, including A -> B -> C and C -> B -> A.
    for index in 0..25 {
        capture(&a, &format!("a-{index}"));
        capture(&c, &format!("c-{index}"));
    }
    let mut mixed = input("mixed clip");
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(1, 1)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    mixed.image = Some(png.into_inner());
    mixed.files = Some(vec![FileRef {
        path: "D:\\not-transferred.txt".into(),
        name: "not-transferred.txt".into(),
        directory: false,
        size: Some(100),
        modified: None,
    }]);
    a.store.capture(mixed).unwrap();
    wait("bidirectional and relayed copies", 10, || {
        [&a, &b, &c]
            .iter()
            .all(|d| d.store.stats().unwrap().total == 51)
    });
    let received = page(&c, "mixed clip").blocks.remove(0);
    assert_eq!(received.origin_device, a.store.device);
    assert_eq!(received.files[0].path, "D:\\not-transferred.txt");
    assert!(c
        .store
        .payload(received.image_hash.as_ref().unwrap())
        .is_ok());
    assert!(!dir.path().join("file-cache").exists());

    let block = page(&a, "a-0").blocks.remove(0);
    a.store.update(&block.id, true, false).unwrap();
    wait("pin change", 5, || {
        page(&c, "a-0").blocks.first().is_some_and(|b| b.pinned)
    });
    a.store.update(&block.id, true, true).unwrap();
    wait("local-only withdrawal", 5, || {
        page(&b, "a-0").total == 0 && page(&c, "a-0").total == 0
    });
    assert_eq!(page(&a, "a-0").total, 1);
    let deleted = page(&c, "c-0").blocks.remove(0);
    c.store.delete_shared(&deleted.id).unwrap();
    wait("shared deletion", 5, || {
        page(&a, "c-0").total == 0 && page(&b, "c-0").total == 0
    });
    wait("background jobs settle", 5, || {
        [&a, &b, &c]
            .iter()
            .all(|d| d.live_jobs.load(Ordering::SeqCst) == 0)
    });
    thread::sleep(Duration::from_millis(700));
    let before: Vec<_> = [&a, &b, &c]
        .iter()
        .map(|d| {
            d.peers()
                .unwrap()
                .into_iter()
                .map(|p| p.last_sync)
                .collect::<Vec<_>>()
        })
        .collect();
    thread::sleep(Duration::from_millis(700));
    let after: Vec<_> = [&a, &b, &c]
        .iter()
        .map(|d| {
            d.peers()
                .unwrap()
                .into_iter()
                .map(|p| p.last_sync)
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        before, after,
        "Idle peers must not continuously bounce syncs"
    );
    for d in [&a, &b, &c] {
        assert_eq!(
            d.store.stats().unwrap().total,
            if d.store.device == a.store.device {
                50
            } else {
                49
            }
        );
    }
}

#[test]
fn offline_retry_and_stalled_handshake_do_not_block_other_peers_or_undo_an_address_fix() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", true);
    let b = device(dir.path(), "b", false);
    let c = device(dir.path(), "c", false);
    tests::pair(&a, &b);
    tests::pair(&a, &c);
    let mut config = b.config().unwrap();
    config.enabled = false;
    b.configure(config.clone()).unwrap();
    capture(&a, "while b is offline");
    wait("reachable peer gets the new clip", 3, || {
        page(&c, "while b is offline").total == 1
    });
    wait("offline peer reports retryable failure", 3, || {
        a.peers()
            .unwrap()
            .iter()
            .any(|p| p.id == b.store.device && !p.error.is_empty())
    });
    config.enabled = true;
    b.configure(config).unwrap();
    // B's fixture has no automatic sender, so only A's pending retry can deliver.
    wait("retry without another copy or Sync now", 5, || {
        page(&b, "while b is offline").total == 1
    });

    let stalled = TcpListener::bind("127.0.0.1:0").unwrap();
    let stalled_address = stalled.local_addr().unwrap().to_string();
    let (accepted, connection) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let server = thread::spawn(move || {
        let (stream, _) = stalled.accept().unwrap();
        accepted.send(()).unwrap();
        let _ = released.recv_timeout(Duration::from_secs(10));
        drop(stream);
    });
    a.set_address(&b.store.device, &stalled_address).unwrap();
    connection.recv_timeout(Duration::from_secs(3)).unwrap();
    capture(&a, "during stalled handshake");
    wait("stalled handshake does not block another peer", 3, || {
        page(&c, "during stalled handshake").total == 1
    });
    let corrected = format!("127.0.0.1:{}", b.config().unwrap().port);
    a.set_address(&b.store.device, &corrected).unwrap();
    release.send(()).unwrap();
    server.join().unwrap();
    wait("corrected address receives pending clip", 5, || {
        page(&b, "during stalled handshake").total == 1
    });
    assert_eq!(
        a.peers()
            .unwrap()
            .into_iter()
            .find(|p| p.id == b.store.device)
            .unwrap()
            .address,
        corrected
    );
}

#[test]
fn disabling_sharing_and_removing_a_peer_stop_automatic_delivery_and_reenable_catches_up() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", true);
    let b = device(dir.path(), "b", false);
    tests::pair(&a, &b);
    let mut config = a.config().unwrap();
    config.enabled = false;
    a.configure(config.clone()).unwrap();
    capture(&a, "kept while disabled");
    capture(&a, "never shared private clip");
    let private = page(&a, "never shared private clip").blocks.remove(0);
    a.store.update(&private.id, false, true).unwrap();
    thread::sleep(Duration::from_millis(350));
    assert_eq!(b.store.stats().unwrap().total, 0);
    config.enabled = true;
    a.configure(config).unwrap();
    wait("reenable catches up", 5, || {
        page(&b, "kept while disabled").total == 1
    });
    assert_eq!(page(&b, "never shared private clip").total, 0);
    let imported = Store::open(&dir.path().join("archive-source.sqlite3")).unwrap();
    imported.capture(input("imported automatically")).unwrap();
    let archive = dir.path().join("test.scclip");
    imported.export(&archive).unwrap();
    assert_eq!(a.store.import(&archive).unwrap().added, 1);
    wait("archive import also schedules history", 5, || {
        page(&b, "imported automatically").total == 1
    });
    a.forget(&b.store.device).unwrap();
    capture(&a, "after revocation");
    thread::sleep(Duration::from_millis(350));
    assert_eq!(page(&b, "after revocation").total, 0);
    wait("removed peer has no remaining automatic jobs", 5, || {
        a.live_jobs.load(Ordering::SeqCst) == 0
    });
}
