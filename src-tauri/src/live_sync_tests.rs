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
    let synced = || {
        [&a, &b, &c]
            .iter()
            .map(|d| {
                d.peers()
                    .unwrap()
                    .into_iter()
                    .map(|p| p.last_sync)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let mut previous = synced();
    let mut stable_since = Instant::now();
    wait(
        "background jobs and pending busy retries settle",
        15,
        || {
            let current = synced();
            let idle = [&a, &b, &c].iter().all(|d| {
                d.live_jobs.load(Ordering::SeqCst) == 0
                    && d.peers().unwrap().iter().all(|p| p.error.is_empty())
            });
            if current != previous || !idle {
                previous = current;
                stable_since = Instant::now();
                return false;
            }
            stable_since.elapsed() >= Duration::from_millis(1500)
        },
    );
    let before = synced();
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

#[test]
fn empty_three_and_four_computer_groups_converge_and_metadata_quiesces() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", true);
    let b = device(dir.path(), "b", true);
    let c = device(dir.path(), "c", true);
    tests::pair(&a, &b);
    tests::pair(&b, &c);
    wait("empty three-computer group", 10, || {
        [&a, &b, &c].iter().all(|d| d.peers().unwrap().len() == 2)
    });
    let introduced = a
        .peers()
        .unwrap()
        .into_iter()
        .find(|p| p.id == c.store.device)
        .unwrap();
    assert_eq!(
        introduced.introduced_by.as_deref(),
        Some(b.store.device.as_str())
    );
    assert!(a
        .authorized(&c.store.device, &hex(&c.identity.public))
        .is_ok());
    let d = device(dir.path(), "d", true);
    tests::pair(&c, &d);
    wait("transitive four-computer group", 10, || {
        [&a, &b, &c, &d]
            .iter()
            .all(|d| d.peers().unwrap().len() == 3)
    });
    let synced = || {
        [&a, &b, &c, &d]
            .iter()
            .map(|d| {
                d.peers()
                    .unwrap()
                    .into_iter()
                    .map(|p| (p.id, p.last_sync))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    // A zero active-job count also occurs between busy retries. Require all
    // targets to have synced and a quiet interval before testing steady state.
    let mut previous = synced();
    let mut stable_since = Instant::now();
    wait("empty group metadata settles", 15, || {
        let current = synced();
        let ready = [&a, &b, &c, &d].iter().all(|d| {
            d.live_jobs.load(Ordering::SeqCst) == 0
                && d.peers()
                    .unwrap()
                    .iter()
                    .all(|p| p.last_sync.is_some() && p.error.is_empty())
        });
        if current != previous || !ready {
            previous = current;
            stable_since = Instant::now();
            return false;
        }
        stable_since.elapsed() >= Duration::from_secs(1)
    });
    let before = synced();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(before, synced(), "Equal membership snapshots must settle");
    assert!([&a, &b, &c, &d]
        .iter()
        .all(|d| d.store.stats().unwrap().total == 0));
}

#[test]
fn group_introductions_enable_direct_history_and_file_copy_with_gateway_offline() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", false);
    let b = device(dir.path(), "b", false);
    let c = device(dir.path(), "c", false);
    tests::pair(&a, &b);
    tests::pair(&b, &c);
    b.sync_peer(&a.store.device).unwrap();
    c.sync_peer(&b.store.device).unwrap();
    assert!(a.peers().unwrap().iter().any(|p| p.id == c.store.device));
    assert!(c.peers().unwrap().iter().any(|p| p.id == a.store.device));
    let mut config = b.config().unwrap();
    config.enabled = false;
    b.configure(config).unwrap();
    let source = dir.path().join("direct-file.txt");
    std::fs::write(&source, b"received directly from c").unwrap();
    let mut clip = input("direct c history with file");
    clip.files = Some(vec![FileRef {
        path: source.to_string_lossy().into_owned(),
        name: "direct-file.txt".into(),
        directory: false,
        size: Some(std::fs::metadata(&source).unwrap().len()),
        modified: None,
    }]);
    c.store.capture(clip).unwrap();
    a.sync_peer(&c.store.device).unwrap();
    let received = page(&a, "direct c history").blocks.remove(0);
    assert_eq!(received.origin_device, c.store.device);
    let transfers = crate::transfer::Transfers::new(
        a.store.clone(),
        Ok(a.0.clone()),
        dir.path().join("file-cache"),
        |_| {},
    );
    let mut copied = vec![];
    transfers
        .copy(&received.id, &uuid::Uuid::new_v4().to_string(), |files| {
            copied = files;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        std::fs::read(&copied[0].path).unwrap(),
        b"received directly from c"
    );
    assert_eq!(a.store.stats().unwrap().total, 1);
}

#[test]
fn old_uncached_file_clip_works_after_same_identity_removal_repair_and_store_restart() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "receiver", false);
    let c = device(dir.path(), "source", false);
    tests::pair(&a, &c);
    let source = dir.path().join("old-file.txt");
    let bytes = b"the original source still owns this file";
    std::fs::write(&source, bytes).unwrap();
    let mut clip = input("old remote file clip");
    clip.files = Some(vec![FileRef {
        path: source.to_string_lossy().into_owned(),
        name: "old-file.txt".into(),
        directory: false,
        size: Some(bytes.len() as u64),
        modified: None,
    }]);
    c.store.capture(clip).unwrap();
    a.sync_peer(&c.store.device).unwrap();
    let original = page(&a, "old remote file clip").blocks.remove(0);
    let source_id = c.store.device.clone();
    let receiver_id = a.store.device.clone();
    let source_key = c.identity.public.clone();
    let receiver_key = a.identity.public.clone();
    assert_eq!(original.origin_device, source_id);

    let copy = |receiver: &Device, cache_name: &str| -> Result<Vec<FileRef>> {
        // Each attempt has a fresh cache, so a successful result proves a real
        // encrypted request to the source instead of offline cache reuse.
        let transfers = crate::transfer::Transfers::new(
            receiver.store.clone(),
            Ok(receiver.0.clone()),
            dir.path().join(cache_name),
            |_| {},
        );
        let mut copied = vec![];
        transfers.copy(&original.id, &uuid::Uuid::new_v4().to_string(), |files| {
            copied = files;
            Ok(())
        })?;
        Ok(copied)
    };
    assert_eq!(
        std::fs::read(&copy(&a, "cache-before").unwrap()[0].path).unwrap(),
        bytes
    );
    a.forget(&source_id).unwrap();
    assert_eq!(
        copy(&a, "cache-removed").unwrap_err(),
        "The original source device is not paired. Pair it and sync before downloading."
    );
    tests::pair(&a, &c);
    assert_eq!(
        std::fs::read(&copy(&a, "cache-repaired").unwrap()[0].path).unwrap(),
        bytes
    );
    assert_eq!(
        a.store.block(&original.id).unwrap().origin_device,
        source_id
    );

    a.stop().unwrap();
    c.stop().unwrap();
    thread::sleep(Duration::from_millis(30));
    let receiver =
        Device(Lan::create(Arc::new(Store::open(&a.store.path).unwrap()), || {}, false).unwrap());
    let source =
        Device(Lan::create(Arc::new(Store::open(&c.store.path).unwrap()), || {}, false).unwrap());
    assert_eq!(receiver.store.device, receiver_id);
    assert_eq!(source.store.device, source_id);
    assert_eq!(receiver.identity.public, receiver_key);
    assert_eq!(source.identity.public, source_key);
    receiver.start().unwrap();
    source.start().unwrap();
    assert_eq!(
        std::fs::read(&copy(&receiver, "cache-restarted").unwrap()[0].path).unwrap(),
        bytes
    );
    let downloads = dir.path().join("downloads");
    std::fs::create_dir(&downloads).unwrap();
    let transfers = crate::transfer::Transfers::new(
        receiver.store.clone(),
        Ok(receiver.0.clone()),
        dir.path().join("download-cache"),
        |_| {},
    );
    let downloaded = transfers
        .download(&original.id, &downloads, &uuid::Uuid::new_v4().to_string())
        .unwrap();
    assert_eq!(std::fs::read(&downloaded.files[0].path).unwrap(), bytes);
}

#[test]
fn replacement_recovery_serves_old_files_only_after_each_peers_explicit_approval() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "receiver-a", false);
    let b = device(dir.path(), "receiver-b", false);
    let old = device(dir.path(), "old-source", false);
    tests::pair(&a, &old);
    tests::pair(&b, &old);
    let file = dir.path().join("recovered.txt");
    std::fs::write(&file, b"recovered bytes").unwrap();
    let mut capture = input("old recoverable file");
    capture.files = Some(vec![FileRef {
        path: file.to_string_lossy().into_owned(),
        name: "recovered.txt".into(),
        directory: false,
        size: Some(15),
        modified: None,
    }]);
    old.store.capture(capture).unwrap();
    a.sync_peer(&old.store.device).unwrap();
    b.sync_peer(&old.store.device).unwrap();
    let block = page(&a, "old recoverable file").blocks.remove(0);
    let archive = dir.path().join("old.scclip");
    old.store.export(&archive).unwrap();
    old.stop().unwrap();
    let fresh = device(dir.path(), "replacement", false);
    fresh.store.import(&archive).unwrap();
    tests::pair(&a, &fresh);
    tests::pair(&b, &fresh);
    let preview = crate::recovery::preview_files(&fresh.store, &block.origin_device).unwrap();
    let offer = fresh
        .recover_files(
            &preview.origin,
            &preview
                .clips
                .iter()
                .filter(|c| c.error.is_none())
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
            &preview.fingerprint,
            preview.offset,
        )
        .unwrap();
    assert!(fresh.store.owns_files(&block).unwrap());
    assert!(!a.store.owns_files(&block).unwrap());
    a.sync_peer(&fresh.store.device).unwrap();
    b.sync_peer(&fresh.store.device).unwrap();
    assert_eq!(crate::recovery::status(&a.store).unwrap().requests.len(), 1);
    assert!(crate::recovery::route(&a.store, &offer.origin)
        .unwrap()
        .is_none());
    let key = hex(&fresh.identity.public);
    assert!(a
        .approve_recovery(&fresh.store.device, &key, &offer.origin, "stale")
        .is_err());
    a.approve_recovery(&fresh.store.device, &key, &offer.origin, &offer.version)
        .unwrap();
    assert!(a
        .authorized(&old.store.device, &hex(&old.identity.public))
        .is_err());
    assert!(crate::recovery::route(&b.store, &offer.origin)
        .unwrap()
        .is_none());
    let transfers = crate::transfer::Transfers::new(
        a.store.clone(),
        Ok(a.0.clone()),
        dir.path().join("receiver-cache"),
        |_| {},
    );
    let mut copied = vec![];
    transfers
        .copy(&block.id, &uuid::Uuid::new_v4().to_string(), |files| {
            copied = files;
            Ok(())
        })
        .unwrap();
    assert_eq!(std::fs::read(&copied[0].path).unwrap(), b"recovered bytes");
    assert_eq!(
        a.store.block(&block.id).unwrap().origin_device,
        old.store.device
    );
    let local = crate::transfer::Transfers::new(
        fresh.store.clone(),
        Ok(fresh.0.clone()),
        dir.path().join("local-cache"),
        |_| {},
    );
    let destination = dir.path().join("local-download");
    std::fs::create_dir(&destination).unwrap();
    // Local-only blocks remain usable locally while remote sharing stays denied.
    fresh.store.update(&block.id, false, true).unwrap();
    let result = local
        .download(&block.id, &destination, &uuid::Uuid::new_v4().to_string())
        .unwrap();
    assert_eq!(
        std::fs::read(&result.files[0].path).unwrap(),
        b"recovered bytes"
    );
    fresh.store.update(&block.id, false, false).unwrap();
    fresh.stop().unwrap();
    thread::sleep(Duration::from_millis(30));
    let restarted = Device(
        Lan::create(
            Arc::new(Store::open(&fresh.store.path).unwrap()),
            || {},
            false,
        )
        .unwrap(),
    );
    restarted.start().unwrap();
    assert!(restarted.store.owns_files(&block).unwrap());
    let downloads = dir.path().join("receiver-download");
    std::fs::create_dir(&downloads).unwrap();
    let fresh_cache = crate::transfer::Transfers::new(
        a.store.clone(),
        Ok(a.0.clone()),
        dir.path().join("empty-after-restart"),
        |_| {},
    );
    let result = fresh_cache
        .download(&block.id, &downloads, &uuid::Uuid::new_v4().to_string())
        .unwrap();
    assert_eq!(
        std::fs::read(&result.files[0].path).unwrap(),
        b"recovered bytes"
    );
    crate::recovery::remove_route(&a.store, &offer.origin).unwrap();
    assert!(fresh_cache
        .copy(&block.id, &uuid::Uuid::new_v4().to_string(), |_| panic!(
            "must not publish"
        ))
        .unwrap_err()
        .contains("not paired"));
    b.approve_recovery(&restarted.store.device, &key, &offer.origin, &offer.version)
        .unwrap();
    crate::recovery::stop_claim(&restarted.store, &offer.origin).unwrap();
    b.sync_peer(&restarted.store.device).unwrap();
    assert!(crate::recovery::route(&b.store, &offer.origin)
        .unwrap()
        .is_none());
}

#[test]
fn restored_original_credentials_reconnect_existing_peer_and_preserve_new_file_clips() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "receiver", false);
    let old = device(dir.path(), "original", false);
    tests::pair(&a, &old);
    let file = dir.path().join("original.txt");
    std::fs::write(&file, b"original identity bytes").unwrap();
    let mut clip = input("restored original file");
    clip.files = Some(vec![FileRef {
        path: file.to_string_lossy().into_owned(),
        name: "original.txt".into(),
        directory: false,
        size: Some(23),
        modified: None,
    }]);
    old.store.capture(clip).unwrap();
    a.sync_peer(&old.store.device).unwrap();
    let block = page(&a, "restored original file").blocks.remove(0);
    let archive = dir.path().join("old.scclip");
    old.store.export(&archive).unwrap();
    old.stop().unwrap();
    let fresh = device(dir.path(), "fresh", false);
    fresh.store.import(&archive).unwrap();
    tests::pair(&a, &fresh);
    let mut new_clip = input("file captured in the fresh folder");
    new_clip.files = Some(block.files.clone());
    fresh.store.capture(new_clip).unwrap();
    a.sync_peer(&fresh.store.device).unwrap();
    let new_block = page(&a, "file captured in the fresh folder")
        .blocks
        .remove(0);
    let preview = crate::recovery::preview_identity(&fresh.store, &old.store.path).unwrap();
    crate::recovery::stage_identity(
        &fresh.store,
        &old.store.path,
        &preview.id,
        &preview.public_key,
    )
    .unwrap();
    fresh.stop().unwrap();
    thread::sleep(Duration::from_millis(30));
    let restored = Device(
        Lan::create(
            Arc::new(Store::open(&fresh.store.path).unwrap()),
            || {},
            false,
        )
        .unwrap(),
    );
    restored.start().unwrap();
    assert_eq!(restored.store.device, old.store.device);
    assert!(restored.store.owns_files(&block).unwrap());
    // The original pin accepts the recovered device's authenticated outgoing
    // sync and updates its address, even when the new folder uses another port.
    restored.sync_peer(&a.store.device).unwrap();
    a.sync_peer(&restored.store.device).unwrap();
    let transfers = crate::transfer::Transfers::new(
        a.store.clone(),
        Ok(a.0.clone()),
        dir.path().join("empty-cache"),
        |_| {},
    );
    let mut received = vec![];
    transfers
        .copy(&block.id, &uuid::Uuid::new_v4().to_string(), |files| {
            received = files;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        std::fs::read(&received[0].path).unwrap(),
        b"original identity bytes"
    );
    assert_eq!(a.store.stats().unwrap().total, 2);
    let offer = crate::recovery::status(&a.store)
        .unwrap()
        .requests
        .into_iter()
        .find(|r| r.offer.origin == fresh.store.device)
        .unwrap();
    a.approve_recovery(
        &offer.source,
        &offer.key,
        &offer.offer.origin,
        &offer.offer.version,
    )
    .unwrap();
    let mut newer = vec![];
    transfers
        .copy(&new_block.id, &uuid::Uuid::new_v4().to_string(), |files| {
            newer = files;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        std::fs::read(&newer[0].path).unwrap(),
        b"original identity bytes"
    );
    assert_eq!(
        a.store.block(&new_block.id).unwrap().origin_device,
        fresh.store.device
    );
}

#[test]
fn revoking_recovery_during_file_transfer_prevents_publication_and_cleans_partials() {
    let dir = tempfile::tempdir().unwrap();
    let old = device(dir.path(), "old-source", false);
    let file = dir.path().join("large.bin");
    std::fs::write(&file, vec![42; 2 * 1024 * 1024]).unwrap();
    let mut capture = input("recovered transfer revocation");
    capture.files = Some(vec![FileRef {
        path: file.to_string_lossy().into_owned(),
        name: "large.bin".into(),
        directory: false,
        size: Some(2 * 1024 * 1024),
        modified: None,
    }]);
    old.store.capture(capture).unwrap();
    let archive = dir.path().join("old.scclip");
    old.store.export(&archive).unwrap();
    old.stop().unwrap();
    let source = device(dir.path(), "new-source", false);
    source.store.import(&archive).unwrap();
    let receiver = device(dir.path(), "receiver", false);
    tests::pair(&receiver, &source);
    let preview = crate::recovery::preview_files(&source.store, &old.store.device).unwrap();
    let offer = source
        .recover_files(
            &preview.origin,
            &preview
                .clips
                .iter()
                .filter(|c| c.error.is_none())
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
            &preview.fingerprint,
            preview.offset,
        )
        .unwrap();
    receiver.sync_peer(&source.store.device).unwrap();
    receiver
        .approve_recovery(
            &source.store.device,
            &hex(&source.identity.public),
            &offer.origin,
            &offer.version,
        )
        .unwrap();
    let block = page(&receiver, "recovered transfer revocation")
        .blocks
        .remove(0);
    let cache = dir.path().join("cache");
    let target = receiver.store.clone();
    let origin = offer.origin.clone();
    let revoked = Arc::new(AtomicBool::new(false));
    let flag = revoked.clone();
    let transfers = crate::transfer::Transfers::new(
        receiver.store.clone(),
        Ok(receiver.0.clone()),
        cache.clone(),
        move |progress| {
            if progress.phase == "downloading"
                && progress.received > 0
                && !flag.swap(true, Ordering::SeqCst)
            {
                crate::recovery::remove_route(&target, &origin).unwrap();
            }
        },
    );
    let error = transfers
        .copy(&block.id, &uuid::Uuid::new_v4().to_string(), |_| {
            panic!("revoked transfer must not publish")
        })
        .unwrap_err();
    assert!(error.contains("recovery approval was removed"), "{error}");
    assert!(revoked.load(Ordering::SeqCst));
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0);
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 2 * 1024 * 1024);
}

#[test]
fn startup_group_discovery_and_renames_do_not_share_retained_history() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", false);
    let b = device(dir.path(), "b", false);
    tests::pair(&a, &b);
    capture(&a, "retained before startup");
    a.stop().unwrap();
    thread::sleep(Duration::from_millis(30));
    let restarted = Device(Lan::new(a.store.clone(), || {}).unwrap());
    restarted.start().unwrap();
    wait("metadata-only startup completes", 5, || {
        restarted.peers().unwrap()[0].last_sync.is_some()
    });
    assert_eq!(b.store.stats().unwrap().total, 0);
    let mut config = restarted.config().unwrap();
    config.name = "Renamed A".into();
    restarted.configure(config).unwrap();
    wait("own name refreshes through metadata", 5, || {
        b.peers().unwrap()[0].name == "Renamed A"
    });
    assert_eq!(b.store.stats().unwrap().total, 0);
    capture(&restarted, "new copy after startup");
    wait("history generation still catches up", 5, || {
        b.store.stats().unwrap().total == 2
    });
}

#[test]
fn local_removal_survives_restart_and_stale_group_ads_until_explicit_pairing() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", false);
    let b = device(dir.path(), "b", false);
    let c = device(dir.path(), "c", false);
    tests::pair(&a, &b);
    tests::pair(&b, &c);
    b.sync_peer(&a.store.device).unwrap();
    c.sync_peer(&b.store.device).unwrap();
    let saved = format!("100.101.102.103:{}", c.config().unwrap().port);
    a.set_address(&c.store.device, &saved).unwrap();
    b.sync_peer(&a.store.device).unwrap();
    assert_eq!(
        a.peers()
            .unwrap()
            .into_iter()
            .find(|p| p.id == c.store.device)
            .unwrap()
            .address,
        saved
    );
    a.forget(&c.store.device).unwrap();
    b.sync_peer(&a.store.device).unwrap();
    assert!(!a.peers().unwrap().iter().any(|p| p.id == c.store.device));
    assert!(a
        .authorized(&c.store.device, &hex(&c.identity.public))
        .is_err());
    a.stop().unwrap();
    thread::sleep(Duration::from_millis(30));
    let restarted = Device(Lan::create(a.store.clone(), || {}, false).unwrap());
    restarted.start().unwrap();
    b.sync_peer(&restarted.store.device).unwrap();
    assert!(!restarted
        .peers()
        .unwrap()
        .iter()
        .any(|p| p.id == c.store.device));
    tests::pair(&restarted, &c);
    assert!(restarted
        .authorized(&c.store.device, &hex(&c.identity.public))
        .is_ok());
    let blocked: Vec<String> = restarted.store.lan_get("blocked").unwrap().unwrap();
    assert!(!blocked.contains(&c.store.device));
    let original_key = hex(&c.identity.public);
    let mut conflict = b
        .peers()
        .unwrap()
        .into_iter()
        .find(|p| p.id == c.store.device)
        .unwrap();
    conflict.public_key = "99".repeat(32);
    b.save_peer(conflict).unwrap();
    assert!(restarted
        .sync_peer(&b.store.device)
        .unwrap_err()
        .contains("conflicts"));
    assert_eq!(
        restarted
            .peers()
            .unwrap()
            .into_iter()
            .find(|p| p.id == c.store.device)
            .unwrap()
            .public_key,
        original_key
    );
}

#[test]
fn legacy_inventory_frames_remain_compatible_with_group_only_exchange() {
    let dir = tempfile::tempdir().unwrap();
    let a = device(dir.path(), "a", false);
    let b = device(dir.path(), "b", false);
    tests::pair(&a, &b);
    // A legacy initiator omits groupOnly and sends the original Inventory JSON.
    let mut channel = Channel::connect(
        address(&format!("127.0.0.1:{}", a.config().unwrap().port)).unwrap(),
        &b.identity,
        Some(&hex(&a.identity.public)),
    )
    .unwrap();
    channel.send_json(&serde_json::json!({ "version": 1, "operation": "sync", "device": b.store.device, "name": "Legacy B", "port": b.config().unwrap().port, "secret": "" })).unwrap();
    let remote: Inventory = channel.answer().unwrap();
    assert!(remote.items.is_empty());
    channel
        .send_json(&Inventory {
            items: vec![],
            hashes: vec![],
        })
        .unwrap();
    assert!(channel.read_json::<Vec<String>>().unwrap().is_empty());
    channel.send_json(&Vec::<String>::new()).unwrap();
    assert_eq!(channel.answer::<usize>().unwrap(), 0);
    drop(channel);
    capture(&a, "legacy retained history");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    b.set_address(&a.store.device, &listener.local_addr().unwrap().to_string())
        .unwrap();
    let identity = a.identity.clone();
    let old_snapshot = a.store.sync_snapshot().unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut channel = Channel::accept(stream, &identity).unwrap();
        let hello: serde_json::Value = channel.read_json().unwrap();
        assert_eq!(hello["groupOnly"], true);
        channel.send_answer(&old_snapshot).unwrap();
        let local: Inventory = channel.read_json().unwrap();
        assert!(local.items.is_empty());
        channel.send_json(&Vec::<String>::new()).unwrap();
        assert!(channel.read_json::<Vec<String>>().unwrap().is_empty());
        channel.send_answer(&0_usize).unwrap();
    });
    let result = b
        .sync_peer_groups_live(&a.store.device, Arc::new(AtomicBool::new(true)))
        .unwrap();
    assert_eq!(result.received + result.sent, 0);
    server.join().unwrap();
    assert_eq!(b.store.stats().unwrap().total, 0);
}
