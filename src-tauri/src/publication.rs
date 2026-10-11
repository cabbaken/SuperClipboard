use crate::{
    capture_guard::{Contents, PublishedCopy},
    store::Result,
};
use clipboard_rs::{
    common::{RustImage, RustImageData},
    ClipboardContent,
};

pub(crate) const MARKER: &str = "app.superclipboard.publication";

pub(crate) fn mark_publication(
    device: &str,
    id: &str,
    formats: &mut Vec<ClipboardContent>,
) -> Result<PublishedCopy> {
    let mut content = Contents::default();
    let mut png = None;
    for format in formats.iter() {
        match format {
            ClipboardContent::Text(text) => content.text = Some(text),
            ClipboardContent::Html(html) => content.html = Some(html),
            ClipboardContent::Rtf(rtf) => content.rtf = Some(rtf),
            ClipboardContent::Files(files) => {
                content.files = files.iter().map(String::as_str).collect()
            }
            ClipboardContent::Image(image) => {
                png = Some(
                    image
                        .to_png()
                        .map_err(|e| e.to_string())?
                        .get_bytes()
                        .to_vec(),
                )
            }
            ClipboardContent::Other(name, bytes) if name == "PNG" => content.image = Some(bytes),
            ClipboardContent::Other(_, _) => {}
        }
    }
    if let Some(png) = &png {
        content.image = Some(png);
    }
    let publication = PublishedCopy::new(device, id, &content)?;
    formats.push(ClipboardContent::Other(
        MARKER.into(),
        publication.marker.clone(),
    ));
    Ok(publication)
}

pub(crate) fn publication_formats(
    mut formats: Vec<ClipboardContent>,
) -> Result<Vec<ClipboardContent>> {
    #[cfg(windows)]
    if formats
        .iter()
        .any(|f| matches!(f, ClipboardContent::Files(_)))
    {
        for content in &mut formats {
            if let ClipboardContent::Image(image) = content {
                // clipboard-rs's Windows set_image clears the batch's clipboard
                // and uses nested clipboard guards. Keep mixed file/image clips
                // as registered PNG bytes within the single publication batch.
                let bytes = image
                    .to_png()
                    .map_err(|e| e.to_string())?
                    .get_bytes()
                    .to_vec();
                *content = ClipboardContent::Other("PNG".into(), bytes);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = &mut formats;
    Ok(formats)
}
pub(crate) fn formats_for_retry(formats: &[ClipboardContent]) -> Result<Vec<ClipboardContent>> {
    formats
        .iter()
        .map(|content| {
            Ok(match content {
                ClipboardContent::Text(value) => ClipboardContent::Text(value.clone()),
                ClipboardContent::Html(value) => ClipboardContent::Html(value.clone()),
                ClipboardContent::Rtf(value) => ClipboardContent::Rtf(value.clone()),
                ClipboardContent::Files(value) => ClipboardContent::Files(value.clone()),
                ClipboardContent::Other(format, value) => {
                    ClipboardContent::Other(format.clone(), value.clone())
                }
                ClipboardContent::Image(value) => ClipboardContent::Image(
                    RustImageData::from_bytes(
                        value.to_png().map_err(|e| e.to_string())?.get_bytes(),
                    )
                    .map_err(|e| e.to_string())?,
                ),
            })
        })
        .collect()
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::capture_guard;
    #[test]
    fn every_copy_variant_marks_the_local_publisher_and_actual_published_content() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(1, 1)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        for mut formats in [
            vec![ClipboardContent::Text("plain text".into())],
            vec![ClipboardContent::Text(r"D:\original\remote.txt".into())],
            vec![ClipboardContent::Image(
                RustImageData::from_bytes(png.get_ref()).unwrap(),
            )],
            vec![
                ClipboardContent::Files(vec![r"D:\cache\downloaded.txt".into()]),
                ClipboardContent::Html("<b>files</b>".into()),
                ClipboardContent::Rtf("{\\rtf1 files}".into()),
                ClipboardContent::Image(RustImageData::from_bytes(png.get_ref()).unwrap()),
            ],
        ] {
            formats = publication_formats(formats).unwrap();
            mark_publication("local-publisher", "remote-block", &mut formats).unwrap();
            let ClipboardContent::Other(name, marker) = formats.last().unwrap() else {
                panic!("No publication marker");
            };
            assert_eq!(name, MARKER);
            assert!(std::str::from_utf8(marker)
                .unwrap()
                .starts_with("local-publisher\nremote-block\n"));
            let mut content = Contents::default();
            for format in &formats {
                match format {
                    ClipboardContent::Text(text) => content.text = Some(text),
                    ClipboardContent::Html(html) => content.html = Some(html),
                    ClipboardContent::Rtf(rtf) => content.rtf = Some(rtf),
                    ClipboardContent::Files(files) => {
                        content.files = files.iter().map(String::as_str).collect()
                    }
                    ClipboardContent::Other(name, png) if name == "PNG" => {
                        content.image = Some(png)
                    }
                    _ => {}
                }
            }
            let owned_png = formats.iter().find_map(|format| {
                if let ClipboardContent::Image(image) = format {
                    Some(image.to_png().unwrap().get_bytes().to_vec())
                } else {
                    None
                }
            });
            if let Some(png) = &owned_png {
                content.image = Some(png);
            }
            assert!(capture_guard::matches(marker, "local-publisher", &content));
        }
    }
    #[test]
    fn mixed_file_image_publication_keeps_png_and_all_other_formats_in_one_batch() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 1)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let files = vec![r"D:\cache\资料.txt".into(), r"D:\cache\folder".into()];
        let formats = publication_formats(vec![
            ClipboardContent::Files(files.clone()),
            ClipboardContent::Text("description".into()),
            ClipboardContent::Html("<b>description</b>".into()),
            ClipboardContent::Image(RustImageData::from_bytes(png.get_ref()).unwrap()),
            ClipboardContent::Other(MARKER.into(), b"device\nclip".to_vec()),
        ])
        .unwrap();
        let retry = formats_for_retry(&formats).unwrap();
        assert_eq!(retry.len(), 5);
        assert!(
            !retry
                .iter()
                .any(|f| matches!(f, ClipboardContent::Image(_))),
            "Windows image setter must not clear mixed file batches."
        );
        assert!(matches!(&retry[0], ClipboardContent::Files(actual) if actual == &files));
        assert!(matches!(&retry[1], ClipboardContent::Text(text) if text == "description"));
        assert!(matches!(&retry[2], ClipboardContent::Html(html) if html == "<b>description</b>"));
        let ClipboardContent::Other(name, bytes) = &retry[3] else {
            panic!("Expected registered PNG bytes");
        };
        assert_eq!(name, "PNG");
        assert_eq!(bytes, png.get_ref());
        assert_eq!(RustImageData::from_bytes(bytes).unwrap().get_size(), (2, 1));
        assert!(matches!(&retry[4], ClipboardContent::Other(name, _) if name == MARKER));
    }
}
