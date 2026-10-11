use super::*;
use crate::{
    lan::{
        tests::{fixture, pair},
        Config,
    },
    models::{Capture, Query},
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Weak,
};

struct Devices {
    a: Arc<Lan>,
    b: Arc<Lan>,
    dir: tempfile::TempDir,
}
impl Devices {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let a = fixture(dir.path(), "source");
        let b = fixture(dir.path(), "receiver");
        pair(&a, &b);
        Self { a, b, dir }
    }
    fn capture(&self, paths: &[PathBuf]) -> Block {
        self.a
            .store
            .capture(Capture {
                text: Some("ordered remote files".into()),
                html: Some("<b>files</b>".into()),
                rtf: None,
                image: None,
                files: Some(
                    paths
                        .iter()
                        .map(|path| {
                            let meta = fs::metadata(path).unwrap();
                            FileRef {
                                path: path.to_string_lossy().into_owned(),
                                name: path.file_name().unwrap().to_string_lossy().into_owned(),
                                directory: meta.is_dir(),
                                size: Some(meta.len()),
                                modified: modified(&meta),
                            }
                        })
                        .collect(),
                ),
                source_id: "test".into(),
                source_name: "Test".into(),
                attribution: "confirmed".into(),
                provenance: "manual".into(),
            })
            .unwrap();
        let block = self
            .a
            .store
            .query(&Query {
                text: "".into(),
                source: "".into(),
                kind: "".into(),
                pinned: false,
                offset: 0,
                limit: 50,
            })
            .unwrap()
            .blocks
            .into_iter()
            .find(|b| {
                b.files
                    .iter()
                    .map(|f| &f.path)
                    .eq(paths.iter().map(|p| p.to_str().unwrap()))
            })
            .unwrap();
        self.b.sync_peer(&self.a.store.device).unwrap();
        self.b.store.block(&block.id).unwrap()
    }
    fn transfers(&self, progress: impl Fn(Progress) + Send + Sync + 'static) -> Arc<Transfers> {
        Transfers::new(
            self.b.store.clone(),
            Ok(self.b.clone()),
            fs::canonicalize(self.dir.path())
                .unwrap()
                .join("file-cache"),
            progress,
        )
    }
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Devices {
    fn drop(&mut self) {
        for lan in [&self.a, &self.b] {
            let _ = lan.configure(Config {
                enabled: false,
                ..lan.config().unwrap()
            });
        }
    }
}
fn job() -> String {
    uuid::Uuid::new_v4().to_string()
}
fn no_parts(path: &Path) {
    if path.exists() {
        assert!(fs::read_dir(path).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".part")));
    }
}

#[test]
fn encrypted_streams_preserve_order_unicode_empty_folders_and_duplicate_root_names() {
    let devices = Devices::new();
    let folder = devices.dir.path().join("资料");
    fs::create_dir(&folder).unwrap();
    fs::create_dir(folder.join("empty")).unwrap();
    fs::write(folder.join("zero.txt"), []).unwrap();
    let bytes: Vec<u8> = (0..240_000).map(|n| (n % 251) as u8).collect();
    fs::write(folder.join("数据.bin"), &bytes).unwrap();
    let first = devices.file("same.txt", b"one");
    let other = devices.dir.path().join("other");
    fs::create_dir(&other).unwrap();
    let second = other.join("same.txt");
    fs::write(&second, b"two").unwrap();
    let block = devices.capture(&[folder.clone(), first, second]);
    let transfers = devices.transfers(|_| {});
    let mut local = vec![];
    transfers
        .copy(&block.id, &job(), |files| {
            local = files;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        local.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["资料", "same.txt", "same.txt (2)"]
    );
    assert!(Path::new(&local[0].path).join("empty").is_dir());
    assert_eq!(
        fs::read(Path::new(&local[0].path).join("数据.bin")).unwrap(),
        bytes
    );
    assert_eq!(fs::read(&local[1].path).unwrap(), b"one");
    assert_eq!(fs::read(&local[2].path).unwrap(), b"two");
    assert_ne!(local[0].path, folder.to_string_lossy());
    #[cfg(windows)]
    assert!(
        local.iter().all(|f| !f.path.starts_with(r"\\?\")),
        "Clipboard paths must use ordinary shell paths."
    );
    assert!(same_roots(
        &devices.b.store.block(&block.id).unwrap().files,
        &block.files
    ));
    assert!(devices
        .b
        .store
        .block(&block.id)
        .unwrap()
        .html_hash
        .is_some());
    no_parts(&transfers.cache);
}

#[test]
fn cached_copy_and_download_work_offline_after_restart_and_download_never_publishes() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("offline.txt", b"saved bytes")]);
    let transfers = devices.transfers(|_| {});
    let mut copied = vec![];
    transfers
        .copy(&block.id, &job(), |files| {
            copied = files;
            Ok(())
        })
        .unwrap();
    devices
        .a
        .configure(Config {
            enabled: false,
            ..devices.a.config().unwrap()
        })
        .unwrap();
    devices
        .b
        .configure(Config {
            enabled: false,
            ..devices.b.config().unwrap()
        })
        .unwrap();
    let restarted = Transfers::new(
        devices.b.store.clone(),
        Err("LAN identity unavailable".into()),
        transfers.cache.clone(),
        |_| {},
    );
    restarted
        .copy(&block.id, &job(), |files| {
            assert_eq!(files[0].path, copied[0].path);
            Ok(())
        })
        .unwrap();
    let result = restarted
        .download(&block.id, devices.dir.path(), &job())
        .unwrap();
    assert_eq!(fs::read(&result.files[0].path).unwrap(), b"saved bytes");
    assert!(!Path::new(&result.directory).starts_with(&restarted.cache));
    #[cfg(windows)]
    assert!(!result.directory.starts_with(r"\\?\"));
    fs::write(&result.files[0].path, b"editable durable download").unwrap();
    restarted
        .copy(&block.id, &job(), |files| {
            assert_eq!(fs::read(&files[0].path).unwrap(), b"saved bytes");
            Ok(())
        })
        .unwrap();
    assert!(restarted
        .protected()
        .unwrap()
        .contains(&key(&block).unwrap()));
    no_parts(devices.dir.path());
}

#[test]
fn download_from_source_is_durable_uses_new_directory_and_preserves_existing_files() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("report.txt", b"remote")]);
    let destination = devices.dir.path().join("downloads");
    fs::create_dir(&destination).unwrap();
    fs::write(destination.join("report.txt"), b"existing user file").unwrap();
    let transfers = devices.transfers(|_| {});
    let one = transfers.download(&block.id, &destination, &job()).unwrap();
    let two = transfers.download(&block.id, &destination, &job()).unwrap();
    assert_ne!(one.directory, two.directory);
    assert_eq!(fs::read(&one.files[0].path).unwrap(), b"remote");
    assert_eq!(
        fs::read(destination.join("report.txt")).unwrap(),
        b"existing user file"
    );
    assert!(!transfers.cache.exists());
    no_parts(&destination);
}

#[test]
fn changed_missing_private_and_unpaired_sources_fail_without_clipboard_publication() {
    let devices = Devices::new();
    let path = devices.file("source.txt", b"old");
    let block = devices.capture(&[path.clone()]);
    let transfers = devices.transfers(|_| {});
    let count = AtomicUsize::new(0);
    fs::write(&path, b"changed length").unwrap();
    assert!(transfers
        .copy(&block.id, &job(), |_| {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .unwrap_err()
        .contains("Changed"));
    fs::remove_file(&path).unwrap();
    assert!(transfers
        .copy(&block.id, &job(), |_| Ok(()))
        .unwrap_err()
        .contains("Missing"));
    devices.a.store.update(&block.id, false, true).unwrap();
    assert!(transfers.copy(&block.id, &job(), |_| Ok(())).is_err());
    devices.a.forget(&devices.b.store.device).unwrap();
    assert!(transfers.copy(&block.id, &job(), |_| Ok(())).is_err());
    assert_eq!(count.load(Ordering::SeqCst), 0);
    no_parts(&transfers.cache);
}

#[test]
fn cancellation_closes_stream_cleans_partial_output_and_retry_completes() {
    let devices = Devices::new();
    let folder = devices.dir.path().join("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.bin"), vec![7; 240_000]).unwrap();
    fs::write(folder.join("b.bin"), vec![8; 240_000]).unwrap();
    let block = devices.capture(&[folder]);
    let target: Arc<Mutex<Weak<Transfers>>> = Arc::default();
    let callback = target.clone();
    let transfers = devices.transfers(move |p| {
        if p.phase == "downloading" && p.received > 0 {
            if let Some(t) = callback.lock().unwrap().upgrade() {
                t.cancel(&p.job).unwrap();
            }
        }
    });
    *target.lock().unwrap() = Arc::downgrade(&transfers);
    assert!(transfers
        .copy(&block.id, &job(), |_| panic!(
            "Incomplete files must never publish"
        ))
        .unwrap_err()
        .contains("cancelled"));
    no_parts(&transfers.cache);
    assert!(!transfers.cache.join(key(&block).unwrap()).exists());
    *target.lock().unwrap() = Weak::new();
    // The source must observe the closed stream before another operation can start.
    let until = Instant::now() + std::time::Duration::from_secs(3);
    loop {
        match transfers.copy(&block.id, &job(), |_| Ok(())) {
            Ok(()) => break,
            Err(e) if e.contains("Another sync") && Instant::now() < until => {
                std::thread::yield_now()
            }
            Err(e) => panic!("Retry failed: {e}"),
        }
    }
    no_parts(&transfers.cache);
}

#[test]
fn changing_privacy_during_transfer_removes_partial_output() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("shared.bin", &vec![5; 240_000])]);
    let source = devices.a.store.clone();
    let id = block.id.clone();
    let transfers = devices.transfers(move |p| {
        if p.phase == "downloading" && p.received == 0 {
            source.update(&id, false, true).unwrap();
        }
    });
    assert!(transfers
        .copy(&block.id, &job(), |_| panic!(
            "Withdrawn content must not publish"
        ))
        .is_err());
    no_parts(&transfers.cache);
    assert!(!transfers.cache.join(key(&block).unwrap()).exists());
}

#[test]
fn damaged_cache_is_never_published_and_download_can_recover_from_source() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("checked.txt", b"correct")]);
    let transfers = devices.transfers(|_| {});
    let mut local = String::new();
    transfers
        .copy(&block.id, &job(), |f| {
            local = f[0].path.clone();
            Ok(())
        })
        .unwrap();
    fs::write(&local, b"corrupt").unwrap();
    assert!(transfers
        .copy(&block.id, &job(), |_| panic!(
            "Corrupt content must not publish"
        ))
        .unwrap_err()
        .contains("integrity"));
    let result = transfers
        .download(&block.id, devices.dir.path(), &job())
        .unwrap();
    assert_eq!(fs::read(result.files[0].path.clone()).unwrap(), b"correct");
    assert_eq!(fs::read(local).unwrap(), b"corrupt"); // Do not replace a clipboard-published directory.
}

#[test]
fn cache_budget_evicts_old_entries_but_preserves_clipboard_files_across_restart() {
    let devices = Devices::new();
    let one = devices.capture(&[devices.file("one.txt", &[1; 16])]);
    let two = devices.capture(&[devices.file("two.txt", &[2; 16])]);
    let three = devices.capture(&[devices.file("three.txt", &[3; 16])]);
    let mut transfers = devices.transfers(|_| {});
    Arc::get_mut(&mut transfers).unwrap().budget = 32;
    transfers.copy(&one.id, &job(), |_| Ok(())).unwrap();
    transfers
        .copy(&two.id, &job(), |_| Err("Clipboard busy".into()))
        .unwrap_err();
    assert!(transfers.protected().unwrap().contains(&key(&one).unwrap()));
    let mut restarted = devices.transfers(|_| {});
    Arc::get_mut(&mut restarted).unwrap().budget = 32;
    assert!(restarted
        .copy(&three.id, &job(), |_| panic!(
            "Protected files must not be evicted"
        ))
        .unwrap_err()
        .contains("clipboard-protected"));
    assert!(transfers.cache.join(key(&one).unwrap()).is_dir());
    assert!(transfers.cache.join(key(&two).unwrap()).is_dir());
    restarted.clipboard_replaced(); // A successful ordinary clipboard copy releases both.
    restarted.copy(&three.id, &job(), |_| Ok(())).unwrap();
    let retained = [one, two]
        .iter()
        .filter(|block| transfers.cache.join(key(block).unwrap()).is_dir())
        .count();
    assert_eq!(retained, 1);
    assert!(transfers.cache.join(key(&three).unwrap()).is_dir());
    let four = devices.capture(&[devices.file("large.txt", &[4; 33])]);
    assert!(restarted
        .copy(&four.id, &job(), |_| panic!(
            "Over-budget files must not publish"
        ))
        .unwrap_err()
        .contains("Use Download"));
    restarted
        .download(&four.id, devices.dir.path(), &job())
        .unwrap();
}

#[test]
fn manifests_reject_traversal_invalid_names_collisions_and_file_parents() {
    let devices = Devices::new();
    let folder = devices.dir.path().join("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("ok.txt"), b"abc").unwrap();
    let block = devices.capture(&[folder]);
    let (_, manifest) = make_manifest(&devices.a.store, &block.id, &|| Ok(())).unwrap();
    for name in [
        "..",
        "a/b",
        "a\\b",
        "C:evil",
        "NUL.txt",
        "trailing.",
        "nul\0",
        "LPT1",
    ] {
        let mut malicious = manifest.clone();
        malicious.entries[1].path[0] = name.into();
        assert!(validate(&malicious, &block).is_err(), "{name}");
    }
    let mut malicious = manifest.clone();
    let mut duplicate = malicious.entries[1].clone();
    duplicate.path[0] = "OK.TXT".into();
    malicious.entries.push(duplicate);
    malicious.total += 3;
    assert!(validate(&malicious, &block)
        .unwrap_err()
        .contains("collide"));
    let mut malicious = manifest.clone();
    malicious.entries[1].path = vec!["ok.txt".into(), "inside.txt".into()];
    assert!(validate(&malicious, &block).is_err());
    let mut malicious = manifest;
    malicious.roots[0].path = "unrequested path".into();
    assert!(validate(&malicious, &block).is_err());
    assert!(serde_json::from_str::<Request>(r#"{"id":"clip","path":"/secret"}"#).is_err());
}

#[test]
fn links_in_source_folders_are_rejected() {
    let devices = Devices::new();
    let folder = devices.dir.path().join("folder");
    fs::create_dir(&folder).unwrap();
    let outside = devices.dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("private.txt"), b"private").unwrap();
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(folder.join("link"))
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, folder.join("link")).unwrap();
    let block = devices.capture(&[folder.clone()]);
    let transfers = devices.transfers(|_| {});
    assert!(transfers
        .copy(&block.id, &job(), |_| panic!("Links must not transfer"))
        .unwrap_err()
        .contains("Links"));
    assert_eq!(fs::read(outside.join("private.txt")).unwrap(), b"private");
    #[cfg(windows)]
    fs::remove_dir(folder.join("link")).unwrap();
    #[cfg(unix)]
    fs::remove_file(folder.join("link")).unwrap();
    no_parts(&transfers.cache);
}

#[test]
fn restart_collects_only_owned_partial_directories_and_cancel_does_not_remove_user_files() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("restart.txt", b"restored")]);
    let transfers = devices.transfers(|_| {});
    transfers.cache_dir().unwrap();
    let owned = Stage::new(&transfers.cache, &devices.b.store.device).unwrap();
    let owned_path = owned.path.clone();
    fs::write(
        owned.path.join("content").join("partial.bin"),
        b"unfinished",
    )
    .unwrap();
    std::mem::forget(owned); // Simulate process termination.
    let foreign = Stage::new(&transfers.cache, "another installation").unwrap();
    let user = transfers.cache.join("user-folder");
    fs::create_dir(&user).unwrap();
    fs::write(user.join("keep.txt"), b"keep").unwrap();
    transfers.copy(&block.id, &job(), |_| Ok(())).unwrap();
    assert!(!owned_path.exists());
    assert!(foreign.path.exists());
    assert_eq!(fs::read(user.join("keep.txt")).unwrap(), b"keep");
    assert!(remove_owned(&user).is_err());
}

#[test]
fn changed_file_during_download_reports_changed_and_finalizes_nothing() {
    let devices = Devices::new();
    let file = devices.file("first.txt", b"first");
    let second = devices.file("second.txt", b"second");
    let block = devices.capture(&[file, second.clone()]);
    let destination = devices.dir.path().join("destination");
    fs::create_dir(&destination).unwrap();
    let transfers = devices.transfers(move |p| {
        if p.phase == "downloading" && p.received == 0 {
            fs::write(&second, b"changed source length").unwrap();
        }
    });
    let error = transfers
        .download(&block.id, &destination, &job())
        .unwrap_err();
    assert!(error.contains("Changed"), "{error}");
    assert!(fs::read_dir(&destination).unwrap().next().is_none());
}

#[test]
fn cancel_download_cleans_destination_and_never_removes_existing_user_files() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("cancel.txt", &vec![9; 240_000])]);
    let destination = devices.dir.path().join("cancel-download");
    fs::create_dir(&destination).unwrap();
    fs::write(destination.join("keep.txt"), b"user bytes").unwrap();
    let target: Arc<Mutex<Weak<Transfers>>> = Arc::default();
    let callback = target.clone();
    let transfers = devices.transfers(move |p| {
        if p.phase == "downloading" && p.received > 0 {
            callback
                .lock()
                .unwrap()
                .upgrade()
                .unwrap()
                .cancel(&p.job)
                .unwrap();
        }
    });
    *target.lock().unwrap() = Arc::downgrade(&transfers);
    assert!(transfers
        .download(&block.id, &destination, &job())
        .unwrap_err()
        .contains("cancelled"));
    assert_eq!(
        fs::read(destination.join("keep.txt")).unwrap(),
        b"user bytes"
    );
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 1);
}

#[test]
fn cancellation_before_native_job_starts_is_remembered_for_only_that_job() {
    let devices = Devices::new();
    let block = devices.capture(&[devices.file("pending.txt", b"pending")]);
    let transfers = devices.transfers(|_| {});
    let pending = job();
    transfers.cancel(&pending).unwrap();
    assert!(transfers
        .copy(&block.id, &pending, |_| panic!(
            "Cancelled pending job must not publish"
        ))
        .unwrap_err()
        .contains("cancelled"));
    assert!(!transfers.cache.exists());
    transfers.copy(&block.id, &job(), |_| Ok(())).unwrap();
    let pending = job();
    transfers.cancel(&pending).unwrap();
    assert!(transfers
        .download(&block.id, devices.dir.path(), &pending)
        .unwrap_err()
        .contains("cancelled"));
    no_parts(devices.dir.path());
}
