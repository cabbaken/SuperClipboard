use superclipboard_lib::{
    models::{Capture, Query, Settings},
    store::Store,
};

#[test]
fn image_and_ordered_files_roundtrip() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(&directory.path().join("history.sqlite3")).unwrap();
    let image = image::DynamicImage::new_rgba8(2, 2);
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let png = bytes.into_inner();
    let mut item = copy("photo.png", "files");
    item.image = Some(png.clone());
    item.files = Some(vec![
        superclipboard_lib::models::FileRef {
            path: "D:\\Images\\photo.png".into(),
            name: "photo.png".into(),
            directory: false,
            size: None,
            modified: None,
        },
        superclipboard_lib::models::FileRef {
            path: "D:\\Notes".into(),
            name: "Notes".into(),
            directory: true,
            size: None,
            modified: None,
        },
    ]);
    store.capture(item).unwrap();
    let archive = directory.path().join("images.scclip");
    store.export(&archive).unwrap();
    let other = Store::open(&directory.path().join("other.sqlite3")).unwrap();
    other.import(&archive).unwrap();
    let block = other.query(&query("")).unwrap().blocks.remove(0);
    assert_eq!(block.kind, "files");
    assert_eq!(block.files[0].name, "photo.png");
    assert!(block.files[1].directory);
    assert_eq!(block.image_size, Some(png.len() as u64));
    assert_eq!(other.block(&block.id).unwrap().image_size, block.image_size);
    assert_eq!(
        other.payload(block.image_hash.as_ref().unwrap()).unwrap(),
        png
    );
}
fn copy(text: &str, source: &str) -> Capture {
    Capture {
        text: Some(text.into()),
        html: None,
        rtf: None,
        image: None,
        files: None,
        source_id: source.into(),
        source_name: source.into(),
        attribution: "confirmed".into(),
        provenance: "live".into(),
    }
}
fn query(text: &str) -> Query {
    Query {
        text: text.into(),
        source: String::new(),
        kind: String::new(),
        pinned: false,
        offset: 0,
        limit: 100,
    }
}
#[test]
fn deduplicate_payloads_preserve_events_and_search_full_content() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("history.sqlite3")).unwrap();
    store
        .capture(copy("build failed 中文 ::", "editor"))
        .unwrap();
    store
        .capture(copy("build failed 中文 ::", "terminal"))
        .unwrap();
    let page = store.query(&query("中")).unwrap();
    assert_eq!(page.total, 2);
    assert_ne!(page.blocks[0].id, page.blocks[1].id);
    assert_eq!(page.blocks[0].text_hash, page.blocks[1].text_hash);
    assert_eq!(page.blocks[0].image_size, None);
    assert_eq!(
        store.stats().unwrap().bytes,
        "build failed 中文 ::".len() as i64
    );
    assert_eq!(store.query(&query("::")).unwrap().total, 2);
}
#[test]
fn archive_roundtrip_is_idempotent_and_does_not_clone_local_identity_or_settings() {
    let dir = tempfile::tempdir().unwrap();
    let first = Store::open(&dir.path().join("first.sqlite3")).unwrap();
    first.capture(copy(" \tline\r\nnext\n", "editor")).unwrap();
    let item = first.query(&query("")).unwrap().blocks.remove(0);
    first.update(&item.id, true, true).unwrap();
    let mut settings = Settings::default();
    settings.theme = "dark".into();
    first.save_settings(&settings).unwrap();
    let path = dir.path().join("portable.scclip");
    first.export(&path).unwrap();
    let second = Store::open(&dir.path().join("second.sqlite3")).unwrap();
    assert_eq!(second.import(&path).unwrap().added, 1);
    assert_eq!(second.import(&path).unwrap().existing, 1);
    assert_ne!(first.device, second.device);
    assert_eq!(second.settings().unwrap().theme, "system");
    let restored = second.block(&item.id).unwrap();
    assert!(restored.pinned && restored.local_only);
    assert_eq!(
        second
            .payload(restored.text_hash.as_ref().unwrap())
            .unwrap(),
        b" \tline\r\nnext\n"
    );
}
#[test]
fn retention_and_clear_preserve_pins_and_release_unused_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("history.sqlite3")).unwrap();
    store.capture(copy("keep", "editor")).unwrap();
    let item = store.query(&query("")).unwrap().blocks.remove(0);
    store.update(&item.id, true, false).unwrap();
    let mut settings = Settings::default();
    settings.retention = 1;
    store.save_settings(&settings).unwrap();
    store.capture(copy("old", "editor")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    store.capture(copy("new", "editor")).unwrap();
    assert_eq!(store.stats().unwrap().total, 2);
    store.clear().unwrap();
    assert_eq!(store.stats().unwrap().total, 1);
    assert_eq!(store.stats().unwrap().bytes, 4);
}
#[test]
fn corrupt_archive_cannot_change_live_history() {
    let dir = tempfile::tempdir().unwrap();
    let first = Store::open(&dir.path().join("first.sqlite3")).unwrap();
    first.capture(copy("archive", "editor")).unwrap();
    let path = dir.path().join("corrupt.scclip");
    first.export(&path).unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE payloads SET bytes=X'0001'", [])
        .unwrap();
    drop(conn);
    let second = Store::open(&dir.path().join("second.sqlite3")).unwrap();
    second.capture(copy("safe", "editor")).unwrap();
    assert!(second.import(&path).is_err());
    assert_eq!(second.stats().unwrap().total, 1);
    assert_eq!(second.query(&query("safe")).unwrap().total, 1);
}

#[test]
fn archive_kind_requires_usable_content_before_any_records_are_merged() {
    let dir = tempfile::tempdir().unwrap();
    let first = Store::open(&dir.path().join("first.sqlite3")).unwrap();
    first
        .capture(copy("valid archive entry", "editor"))
        .unwrap();
    first
        .capture(copy("invalid archive entry", "editor"))
        .unwrap();
    let invalid_id = first.query(&query("invalid")).unwrap().blocks.remove(0).id;
    let second = Store::open(&dir.path().join("second.sqlite3")).unwrap();
    second
        .capture(copy("already retained", "terminal"))
        .unwrap();
    let before = second.query(&query("")).unwrap().blocks;
    let before_bytes = second.stats().unwrap().bytes;

    for (kind, alteration) in [
        ("text", "UPDATE events SET text_hash=NULL WHERE id=?1"),
        ("image", "UPDATE events SET kind='image' WHERE id=?1"),
        ("files", "UPDATE events SET kind='files' WHERE id=?1"),
    ] {
        let archive = dir.path().join(format!("invalid-{kind}.scclip"));
        first.export(&archive).unwrap();
        let conn = rusqlite::Connection::open(&archive).unwrap();
        conn.execute(alteration, [&invalid_id]).unwrap();
        drop(conn);

        assert_eq!(
            second.import(&archive).unwrap_err(),
            "Event content does not match its type."
        );
        let after = second.query(&query("")).unwrap().blocks;
        assert_eq!(after.len(), before.len());
        assert_eq!(after[0].id, before[0].id);
        assert_eq!(after[0].text_hash, before[0].text_hash);
        assert_eq!(second.stats().unwrap().bytes, before_bytes);
        assert_eq!(second.query(&query("archive entry")).unwrap().total, 0);
    }
}

#[test]
fn rich_text_only_archive_is_a_valid_text_representation() {
    let dir = tempfile::tempdir().unwrap();
    let first = Store::open(&dir.path().join("first.sqlite3")).unwrap();
    let mut capture = copy("", "editor");
    capture.text = None;
    capture.html = Some("<b>saved HTML</b>".into());
    first.capture(capture).unwrap();
    let archive = dir.path().join("rich-text.scclip");
    first.export(&archive).unwrap();
    let second = Store::open(&dir.path().join("second.sqlite3")).unwrap();
    assert_eq!(second.import(&archive).unwrap().added, 1);
    let block = second.query(&query("")).unwrap().blocks.remove(0);
    assert_eq!(block.kind, "text");
    assert!(block.text_hash.is_none());
    assert_eq!(
        second.payload(block.html_hash.as_ref().unwrap()).unwrap(),
        b"<b>saved HTML</b>"
    );
}
