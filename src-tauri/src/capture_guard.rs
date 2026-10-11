//! Identify a history Copy by its publisher and actual clipboard contents.
use crate::{
    models::Capture,
    store::{err, Result},
};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

pub(crate) struct RecentCopy {
    publication: PublishedCopy,
    expires: Instant,
}
impl RecentCopy {
    pub fn new(publication: PublishedCopy, now: Instant) -> Self {
        Self {
            publication,
            expires: now + Duration::from_secs(2),
        }
    }
    pub fn matches(&self, now: Instant, content: &Contents<'_>) -> bool {
        now < self.expires
            && signatures(content).is_ok_and(|observed| {
                // Forwarders can omit HTML/RTF or another optional representation.
                // Every representation they do publish must match the history Copy.
                !observed.is_empty()
                    && observed
                        .iter()
                        .all(|part| self.publication.parts.contains(part))
            })
    }
}

pub(crate) struct PublishedCopy {
    pub marker: Vec<u8>,
    parts: Vec<(u8, String)>,
}
impl PublishedCopy {
    pub fn new(device: &str, id: &str, content: &Contents<'_>) -> Result<Self> {
        let parts = signatures(content)?;
        Ok(Self {
            marker: format!("{device}\n{id}\n{}", combine(&parts)).into_bytes(),
            parts,
        })
    }
}

pub(crate) fn ignore_copy(
    explicit: bool,
    marker: Option<&[u8]>,
    device: &str,
    input: &Capture,
    recent: Option<&RecentCopy>,
    now: Instant,
) -> bool {
    if explicit {
        return false;
    }
    let content = Contents::from(input);
    match marker {
        Some(marker) => matches(marker, device, &content),
        None => is_forwarder(input) && recent.is_some_and(|copy| copy.matches(now, &content)),
    }
}
fn is_forwarder(input: &Capture) -> bool {
    // Use observed clipboard-owner attribution, never the synced block's source.
    [input.source_id.as_str(), input.source_name.as_str()]
        .iter()
        .any(|name| {
            matches!(
                name.to_ascii_lowercase().trim_end_matches(".exe"),
                "gameviewer" | "rustdesk" | "teamviewer" | "teamviewer_service"
            )
        })
}

#[derive(Default)]
pub(crate) struct Contents<'a> {
    pub text: Option<&'a str>,
    pub html: Option<&'a str>,
    pub rtf: Option<&'a str>,
    pub image: Option<&'a [u8]>,
    pub files: Vec<&'a str>,
}
impl<'a> From<&'a Capture> for Contents<'a> {
    fn from(input: &'a Capture) -> Self {
        Self {
            text: input.text.as_deref(),
            html: input.html.as_deref(),
            rtf: input.rtf.as_deref(),
            image: input.image.as_deref(),
            files: input
                .files
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(|f| f.path.as_str())
                .collect(),
        }
    }
}
fn field(hash: &mut Sha256, value: Option<&[u8]>) {
    hash.update([u8::from(value.is_some())]);
    if let Some(value) = value {
        hash.update((value.len() as u64).to_be_bytes());
        hash.update(value);
    }
}
fn signatures(content: &Contents<'_>) -> Result<Vec<(u8, String)>> {
    let mut parts = Vec::new();
    if let Some(text) = content.text {
        parts.push((0, crate::store::digest("text", text.as_bytes())));
    }
    for (tag, text) in [(1, content.html), (2, content.rtf)] {
        let text = text
            .map(|s| s.trim_end_matches('\0'))
            .filter(|s| !s.is_empty());
        if let Some(text) = text {
            parts.push((tag, crate::store::digest("rich-text", text.as_bytes())));
        }
    }
    // PNG encodings can differ while their pixels remain the same.
    if let Some(bytes) = content.image {
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(err)?
            .to_rgba8();
        let mut hash = Sha256::new();
        hash.update(image.width().to_be_bytes());
        hash.update(image.height().to_be_bytes());
        field(&mut hash, Some(image.as_raw()));
        parts.push((3, format!("{:x}", hash.finalize())));
    }
    let mut hash = Sha256::new();
    hash.update((content.files.len() as u64).to_be_bytes());
    for path in &content.files {
        let normalized = url::Url::parse(path)
            .ok()
            .filter(|url| url.scheme() == "file")
            .and_then(|url| url.to_file_path().ok());
        let normalized_text = normalized.as_ref().map(|path| path.to_string_lossy());
        field(
            &mut hash,
            Some(normalized_text.as_deref().unwrap_or(path).as_bytes()),
        );
    }
    if !content.files.is_empty() {
        parts.push((4, format!("{:x}", hash.finalize())));
    }
    Ok(parts)
}
fn combine(parts: &[(u8, String)]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"SuperClipboard publication 1");
    for (tag, digest) in parts {
        hash.update([*tag]);
        hash.update(digest.as_bytes());
    }
    format!("{:x}", hash.finalize())
}

#[cfg(test)]
pub(crate) fn marker(device: &str, id: &str, content: &Contents<'_>) -> Result<Vec<u8>> {
    Ok(PublishedCopy::new(device, id, content)?.marker)
}
pub(crate) fn matches(marker: &[u8], device: &str, content: &Contents<'_>) -> bool {
    let Ok(marker) = std::str::from_utf8(marker) else {
        return false;
    };
    let mut fields = marker.trim_end_matches('\0').split('\n');
    let (Some(publisher), Some(id), Some(expected)) = (fields.next(), fields.next(), fields.next())
    else {
        return false;
    };
    publisher == device
        && !id.is_empty()
        && fields.next().is_none()
        && expected.len() == 64
        && signatures(content).is_ok_and(|actual| combine(&actual) == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{models::FileRef, store::Store};
    fn input(text: &str) -> Capture {
        Capture {
            text: Some(text.into()),
            html: None,
            rtf: None,
            image: None,
            files: None,
            source_id: "gameviewer.exe".into(),
            source_name: "GameViewer".into(),
            attribution: "confirmed".into(),
            provenance: "live".into(),
        }
    }
    fn png(rgba: bool) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let image = if rgba {
            image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
                2,
                1,
                image::Rgba([10, 20, 30, 255]),
            ))
        } else {
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                2,
                1,
                image::Rgb([10, 20, 30]),
            ))
        };
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }
    #[test]
    fn remote_history_copy_with_changed_sequence_and_source_keeps_original_event() {
        let dir = tempfile::tempdir().unwrap();
        let remote = Store::open(&dir.path().join("remote.sqlite3")).unwrap();
        let local = Store::open(&dir.path().join("local.sqlite3")).unwrap();
        let mut published = input("remote text");
        remote.capture(published.clone()).unwrap();
        let revision = remote.sync_snapshot().unwrap().items.remove(0);
        local
            .sync_receive(remote.sync_bundle(&revision.id).unwrap())
            .unwrap();
        let marker = marker(&local.device, &revision.id, &Contents::from(&published)).unwrap();
        published.source_id = "editor.exe".into();
        published.source_name = "Editor".into();
        // Marker/content identity, not attribution or a stale Windows sequence,
        // decides whether this is the history Copy we just published.
        for _changed_sequence in [100, 101, 102] {
            if !matches(&marker, &local.device, &Contents::from(&published)) {
                local.capture(published.clone()).unwrap();
            }
        }
        assert_eq!(local.stats().unwrap().total, 1);
        let original = local.block(&revision.id).unwrap();
        assert_eq!(original.origin_device, remote.device);
        assert_eq!(original.source_name, "GameViewer");
        assert_eq!(local.sync_snapshot().unwrap().items.len(), 1);
    }
    #[test]
    fn stale_foreign_or_malformed_markers_do_not_hide_new_copies() {
        let dir = tempfile::tempdir().unwrap();
        let local = Store::open(&dir.path().join("local.sqlite3")).unwrap();
        let original = input("same text");
        let marker = marker(&local.device, "remote-id", &Contents::from(&original)).unwrap();
        assert!(matches(&marker, &local.device, &Contents::from(&original)));
        assert!(!matches(
            &marker,
            "another-device",
            &Contents::from(&original)
        ));
        for changed in [input("another copy"), input("same text\n")] {
            assert!(!matches(&marker, &local.device, &Contents::from(&changed)));
            local.capture(changed).unwrap();
        }
        let mut rich = original.clone();
        rich.html = Some("<b>same text</b>".into());
        assert!(!matches(&marker, &local.device, &Contents::from(&rich)));
        for malformed in [b"".as_slice(), b"device\nclip", b"\xff", b"device\n\nhash"] {
            assert!(!matches(
                malformed,
                &local.device,
                &Contents::from(&original)
            ));
        }
        // Normal external copies have no publication marker. Equal bytes must
        // still make separate events, rather than blanket content deduplication.
        for _ in 0..2 {
            assert!(!matches(b"", &local.device, &Contents::from(&original)));
            local.capture(original.clone()).unwrap();
        }
        assert_eq!(local.stats().unwrap().total, 4);
    }
    #[test]
    fn stripped_marker_echo_is_bounded_and_does_not_hide_different_or_later_copies() {
        let mut original = input("forwarded clipboard");
        original.html = Some("<b>forwarded clipboard</b>".into());
        original.rtf = Some("{\\rtf1 forwarded clipboard}".into());
        let now = Instant::now();
        let recent = RecentCopy::new(
            PublishedCopy::new("local", "remote", &Contents::from(&original)).unwrap(),
            now,
        );
        let mut forwarded = original.clone();
        // A forwarder can publish plain text while dropping HTML/RTF and marker.
        forwarded.html = None;
        forwarded.rtf = None;
        for delay in [100, 1500] {
            assert!(ignore_copy(
                false,
                None,
                "local",
                &forwarded,
                Some(&recent),
                now + Duration::from_millis(delay)
            ));
        }
        assert!(!ignore_copy(
            false,
            None,
            "local",
            &forwarded,
            Some(&recent),
            now + Duration::from_secs(2)
        ));
        assert!(!ignore_copy(
            false,
            None,
            "local",
            &input("a different copy"),
            Some(&recent),
            now
        ));
        let mut ordinary = forwarded.clone();
        ordinary.source_id = "editor.exe".into();
        ordinary.source_name = "Editor".into();
        assert!(
            !ignore_copy(false, None, "local", &ordinary, Some(&recent), now),
            "Equal content copied by an ordinary app remains a separate event"
        );
        let mut unexpected = forwarded.clone();
        unexpected.image = Some(png(true));
        assert!(!ignore_copy(
            false,
            None,
            "local",
            &unexpected,
            Some(&recent),
            now
        ));
        assert!(
            !ignore_copy(true, None, "local", &forwarded, Some(&recent), now),
            "Read clipboard remains explicit"
        );
        let foreign = marker("another-device", "remote", &Contents::from(&forwarded)).unwrap();
        assert!(
            !ignore_copy(
                false,
                Some(&foreign),
                "local",
                &forwarded,
                Some(&recent),
                now
            ),
            "A foreign marked copy is a separate event"
        );
    }
    #[test]
    fn gameviewer_image_echo_compares_pixels_and_keeps_the_synced_history_item() {
        let dir = tempfile::tempdir().unwrap();
        let remote = Store::open(&dir.path().join("remote.sqlite3")).unwrap();
        let local = Store::open(&dir.path().join("local.sqlite3")).unwrap();
        let mut image = input("");
        image.text = None;
        image.image = Some(png(false));
        remote.capture(image.clone()).unwrap();
        let revision = remote.sync_snapshot().unwrap().items.remove(0);
        local
            .sync_receive(remote.sync_bundle(&revision.id).unwrap())
            .unwrap();
        let now = Instant::now();
        let recent = RecentCopy::new(
            PublishedCopy::new(&local.device, &revision.id, &Contents::from(&image)).unwrap(),
            now,
        );
        image.image = Some(png(true));
        for delay in [50, 100, 250] {
            if !ignore_copy(
                false,
                None,
                &local.device,
                &image,
                Some(&recent),
                now + Duration::from_millis(delay),
            ) {
                local.capture(image.clone()).unwrap();
            }
        }
        assert_eq!(local.stats().unwrap().total, 1);
        assert_eq!(
            local.block(&revision.id).unwrap().origin_device,
            remote.device
        );
        assert_eq!(local.sync_snapshot().unwrap().items.len(), 1);
        let mut different = image;
        different.image = Some({
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::DynamicImage::new_rgba8(1, 1)
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            bytes.into_inner()
        });
        assert!(!ignore_copy(
            false,
            None,
            &local.device,
            &different,
            Some(&recent),
            now
        ));
    }
    #[test]
    fn image_pixels_file_order_and_all_representations_are_checked() {
        let mut content = input("mixed");
        content.html = Some("<b>mixed</b>".into());
        content.rtf = Some("{\\rtf1 mixed}".into());
        content.image = Some(png(false));
        content.files = Some(vec![
            FileRef {
                path: r"D:\cache\资料.txt".into(),
                name: "资料.txt".into(),
                directory: false,
                size: Some(1),
                modified: None,
            },
            FileRef {
                path: r"D:\cache\folder".into(),
                name: "folder".into(),
                directory: true,
                size: None,
                modified: None,
            },
        ]);
        let marker = marker("local", "remote", &Contents::from(&content)).unwrap();
        let mut reencoded = content.clone();
        reencoded.image = Some(png(true));
        assert!(matches(&marker, "local", &Contents::from(&reencoded)));
        reencoded.files.as_mut().unwrap()[0].size = Some(99);
        assert!(
            matches(&marker, "local", &Contents::from(&reencoded)),
            "File references compare paths, not refreshed metadata"
        );
        reencoded.files.as_mut().unwrap().reverse();
        assert!(!matches(&marker, "local", &Contents::from(&reencoded)));
        for representation in 0..5 {
            let mut changed = content.clone();
            match representation {
                0 => changed.text = None,
                1 => changed.html = None,
                2 => changed.rtf = None,
                3 => changed.image = None,
                _ => changed.files = None,
            }
            assert!(!matches(&marker, "local", &Contents::from(&changed)));
        }
        let mut padded = marker.clone();
        padded.extend([0, 0]);
        assert!(matches(&padded, "local", &Contents::from(&content)));
        let mut changed = content;
        changed.rtf.as_mut().unwrap().push('\0');
        assert!(matches(&marker, "local", &Contents::from(&changed)));
    }
}
