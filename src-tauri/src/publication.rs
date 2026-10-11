use crate::store::Result;
use clipboard_rs::{
    common::{RustImage, RustImageData},
    ClipboardContent,
};

pub(crate) const MARKER: &str = "app.superclipboard.publication";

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
