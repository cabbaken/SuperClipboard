use crate::store::Result;

pub const MACOS_TEMPLATE_PNG: &[u8] = include_bytes!("../icons/tray-template.png");

pub fn decode_rgba(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let decoded = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let (width, height) = decoded.dimensions();
    Ok((decoded.into_raw(), width, height))
}

pub fn macos_template_rgba() -> Result<(Vec<u8>, u32, u32)> {
    decode_rgba(MACOS_TEMPLATE_PNG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_template_icon_is_valid_monochrome_alpha_mask() {
        let (rgba, width, height) = macos_template_rgba().expect("decode macOS template PNG");
        assert_eq!((width, height), (44, 44));
        assert_eq!(rgba.len(), (width * height * 4) as usize);

        let mut transparent = 0usize;
        let mut opaque = 0usize;
        for pixel in rgba.chunks_exact(4) {
            let [r, g, b, a] = [pixel[0], pixel[1], pixel[2], pixel[3]];
            if a == 0 {
                transparent += 1;
            } else {
                assert_eq!((r, g, b), (0, 0, 0), "template pixels must be pure black");
                if a == 255 {
                    opaque += 1;
                }
            }
        }
        assert!(transparent > 0, "template icon needs transparent background");
        assert!(opaque > 0, "template icon needs opaque foreground strokes");
    }
}
