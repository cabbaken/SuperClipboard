use crate::store::Result;
use image::{
    codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder},
    imageops::FilterType,
    ImageEncoder, ImageFormat, ImageReader,
};
use std::{io::Cursor, sync::Mutex};

pub const MAX_PREVIEW_DIM: u32 = 2048;

pub fn clamp_bounds(max_width: u32, max_height: u32) -> (u32, u32) {
    (
        max_width.clamp(1, MAX_PREVIEW_DIM),
        max_height.clamp(1, MAX_PREVIEW_DIM),
    )
}

/// Returns a PNG bounded within `(max_width, max_height)` while preserving aspect ratio.
/// Images already within bounds are returned unchanged to avoid unnecessary re-encoding.
pub fn resize_png(bytes: &[u8], max_width: u32, max_height: u32) -> Result<Vec<u8>> {
    let (max_width, max_height) = clamp_bounds(max_width, max_height);
    let reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let (width, height) = reader.into_dimensions().map_err(|e| e.to_string())?;
    if width <= max_width && height <= max_height {
        return Ok(bytes.to_vec());
    }
    let decoded =
        image::load_from_memory_with_format(bytes, ImageFormat::Png).map_err(|e| e.to_string())?;
    let resized = decoded.resize(max_width, max_height, FilterType::Triangle);
    let rgba = resized.to_rgba8();
    let (out_w, out_h) = rgba.dimensions();
    let mut output = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut output, CompressionType::Fast, PngFilterType::Adaptive);
    encoder
        .write_image(rgba.as_raw(), out_w, out_h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(output)
}

type CacheKey = (String, u32, u32);

struct CacheInner {
    entries: Vec<(CacheKey, Vec<u8>)>,
    total_bytes: usize,
}

/// Bounded in-memory LRU cache for resized PNG previews.
pub struct PreviewCache {
    max_entries: usize,
    max_bytes: usize,
    inner: Mutex<CacheInner>,
}

impl PreviewCache {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes,
            inner: Mutex::new(CacheInner {
                entries: Vec::new(),
                total_bytes: 0,
            }),
        }
    }

    pub fn get(&self, hash: &str, max_width: u32, max_height: u32) -> Option<Vec<u8>> {
        let mut inner = self.inner.lock().ok()?;
        let position = inner
            .entries
            .iter()
            .position(|((h, w, mh), _)| h == hash && *w == max_width && *mh == max_height)?;
        let entry = inner.entries.remove(position);
        let value = entry.1.clone();
        inner.entries.push(entry);
        Some(value)
    }

    pub fn insert(&self, hash: String, max_width: u32, max_height: u32, bytes: Vec<u8>) {
        if bytes.len() > self.max_bytes {
            return;
        }
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let key = (hash, max_width, max_height);
        if let Some(position) = inner.entries.iter().position(|(k, _)| *k == key) {
            let removed = inner.entries.remove(position);
            inner.total_bytes = inner.total_bytes.saturating_sub(removed.1.len());
        }
        while !inner.entries.is_empty()
            && (inner.entries.len() >= self.max_entries
                || inner.total_bytes + bytes.len() > self.max_bytes)
        {
            let evicted = inner.entries.remove(0);
            inner.total_bytes = inner.total_bytes.saturating_sub(evicted.1.len());
        }
        inner.total_bytes += bytes.len();
        inner.entries.push((key, bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn solid_png(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_pixel(width, height, Rgba([49, 89, 199, 255]));
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes)
            .write_image(image.as_raw(), width, height, image::ExtendedColorType::Rgba8)
            .expect("encode test PNG");
        bytes
    }

    #[test]
    fn small_png_returns_unchanged() {
        let original = solid_png(120, 80);
        let result = resize_png(&original, 480, 280).expect("resize small PNG");
        assert_eq!(result, original);
    }

    #[test]
    fn large_png_downscales_within_bounds_preserving_aspect_ratio() {
        let original = solid_png(1600, 800);
        let result = resize_png(&original, 480, 280).expect("resize large PNG");
        let (width, height) = ImageReader::with_format(Cursor::new(&result), ImageFormat::Png)
            .into_dimensions()
            .expect("read resized dimensions");
        assert!(width <= 480 && height <= 280);
        assert_eq!((width, height), (480, 240));
    }

    #[test]
    fn invalid_png_returns_error() {
        assert!(resize_png(b"not a png", 480, 280).is_err());
    }

    #[test]
    fn preview_cache_evicts_lru_by_count_and_bytes() {
        let cache = PreviewCache::new(2, 10);
        cache.insert("a".into(), 480, 280, vec![1; 4]);
        cache.insert("b".into(), 480, 280, vec![2; 4]);
        // Touch "a" so "b" becomes least recently used.
        assert_eq!(cache.get("a", 480, 280), Some(vec![1; 4]));
        cache.insert("c".into(), 480, 280, vec![3; 4]);
        assert_eq!(cache.get("b", 480, 280), None);
        assert_eq!(cache.get("a", 480, 280), Some(vec![1; 4]));
        assert_eq!(cache.get("c", 480, 280), Some(vec![3; 4]));

        // Oversized entry is skipped without evicting cached entries.
        cache.insert("huge".into(), 480, 280, vec![9; 11]);
        assert_eq!(cache.get("huge", 480, 280), None);
        assert_eq!(cache.get("a", 480, 280), Some(vec![1; 4]));
    }
}
