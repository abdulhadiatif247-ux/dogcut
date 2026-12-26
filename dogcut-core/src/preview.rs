use crate::media::{proxy_video_path, PROXY_FPS};
use crate::model::{Project, TrackKind};
use image::{imageops, ImageFormat, RgbaImage};
use memmap2::Mmap;
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

/// An indexed MJPEG stream. Only the frame offsets stay in memory; the JPEG
/// bytes are memory-mapped from the cache file.
pub struct Mjpeg {
    pub mmap: Mmap,
    pub frames: Vec<(usize, usize)>,
}

impl Mjpeg {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Preview cache missing: {e}"))?;
        let mmap = unsafe { Mmap::map(&file) }.map_err(|e| format!("Could not map preview: {e}"))?;
        let frames = index_mjpeg(&mmap);
        if frames.is_empty() {
            return Err("Preview cache has no frames.".into());
        }
        Ok(Self { mmap, frames })
    }

    pub fn decode(&self, index: usize) -> Option<RgbaImage> {
        let (start, end) = *self.frames.get(index.min(self.frames.len().saturating_sub(1)))?;
        image::load_from_memory_with_format(&self.mmap[start..end], ImageFormat::Jpeg)
            .ok()
            .map(|i| i.to_rgba8())
    }
}

pub fn index_mjpeg(data: &[u8]) -> Vec<(usize, usize)> {
    let mut frames = Vec::new();
    let mut i = 0usize;
    while i + 3 < data.len() {
        if data[i] == 0xFF && data[i + 1] == 0xD8 && data[i + 2] == 0xFF {
            let start = i;
            let mut j = i + 2;
            let mut found = None;
            while j + 1 < data.len() {
                if data[j] == 0xFF && data[j + 1] == 0xD9 {
                    found = Some(j + 2);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                frames.push((start, end));
                i = end;
                continue;
            } else {
                break;
            }
        }
        i += 1;
    }
    frames
}

/// CPU compositor for the on-screen preview. It works at preview resolution
/// (for example 640x360), so memory does not grow with the project resolution.
pub struct PreviewEngine {
    cache_dir: std::path::PathBuf,
    indexes: HashMap<u64, Arc<Mjpeg>>,
    last_asset: Option<u64>,
}

impl PreviewEngine {
    pub fn new(cache_dir: impl Into<std::path::PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            indexes: HashMap::new(),
            last_asset: None,
        }
    }

    pub fn clear(&mut self) {
        self.indexes.clear();
        self.last_asset = None;
    }

    pub fn render(&mut self, project: &Project, timeline_time: f64, width: u32, height: u32) -> RgbaImage {
        let mut canvas = RgbaImage::from_pixel(width, height, image::Rgba([8, 9, 10, 255]));

        for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video) {
            let clip = track
                .clips
                .iter()
                .find(|c| timeline_time >= c.start && timeline_time < c.end());
            let Some(clip) = clip else { continue };
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if asset.kind != TrackKind::Video {
                continue;
            }

            if !self.indexes.contains_key(&asset.id) {
                let path = proxy_video_path(&self.cache_dir, asset);
                if let Ok(index) = Mjpeg::open(&path) {
                    self.indexes.insert(asset.id, Arc::new(index));
                }
            }
            let Some(index) = self.indexes.get(&asset.id).cloned() else { continue };
            let local = clip.in_point + (timeline_time - clip.start);
            let frame_no = (local * PROXY_FPS).floor().max(0.0) as usize;
            let Some(frame) = index.decode(frame_no) else { continue };

            let (iw, ih) = frame.dimensions();
            if iw == 0 || ih == 0 {
                continue;
            }
            let scale = (width as f32 / iw as f32).min(height as f32 / ih as f32);
            let nw = ((iw as f32 * scale).round() as u32).clamp(1, width);
            let nh = ((ih as f32 * scale).round() as u32).clamp(1, height);
            let resized = if nw == iw && nh == ih {
                frame
            } else {
                imageops::resize(&frame, nw, nh, imageops::FilterType::Triangle)
            };
            let ox = ((width - nw) / 2) as i64;
            let oy = ((height - nh) / 2) as i64;
            imageops::replace(&mut canvas, &resized, ox, oy);
            self.last_asset = Some(asset.id);
        }
        canvas
    }
}

/// Build a small gradient test frame without any media. Used by the memory test.
pub fn synthetic_frame(width: u32, height: u32, seed: u32) -> RgbaImage {
    let mut img = RgbaImage::new(width, height);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let v = ((x + seed * 13) % 64 + (y / 8) % 64 + seed) as u8;
        *px = image::Rgba([30 + v, 30 + v, 32 + v, 255]);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_two_jpeg_frames_in_stream() {
        let frame = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 0xFF, 0xD9];
        let mut data = Vec::new();
        data.extend_from_slice(&frame);
        data.extend_from_slice(&frame);
        let idx = index_mjpeg(&data);
        assert_eq!(idx.len(), 2);
        assert_eq!(idx[0], (0, frame.len()));
        assert_eq!(idx[1], (frame.len(), frame.len() * 2));
    }
}
