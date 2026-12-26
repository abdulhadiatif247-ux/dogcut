use crate::art::{build_layer, draw_layer, layer_key, OverlayLayer};
use crate::keyer::apply_keyer_rgba;
use crate::media::{preview_fps, proxy_video_path};
use crate::model::{Clip, KeyMode, OverlayKind, Project, TrackKind};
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

    pub fn frame_count(&self) -> usize {
        self.frames.len()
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

/// CPU compositor for the on-screen preview. Clips are decoded from the
/// 720p high-quality preview stream and composited at the requested canvas
/// size (the desktop app uses 1280x720). Clip transform, speed, fades and
/// picture adjustments are applied here so the preview matches the export.
pub struct PreviewEngine {
    cache_dir: std::path::PathBuf,
    indexes: HashMap<u64, Arc<Mjpeg>>,
    last_asset: Option<u64>,
    /// Cached overlay artwork, keyed by overlay id. Rebuilt only when the
    /// style changes, so playback only re-transforms the layer.
    overlay_layers: HashMap<u64, (u64, OverlayLayer)>,
}

impl PreviewEngine {
    pub fn new(cache_dir: impl Into<std::path::PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            indexes: HashMap::new(),
            last_asset: None,
            overlay_layers: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.indexes.clear();
        self.last_asset = None;
        self.overlay_layers.clear();
    }

    pub fn open_index(&mut self, asset: &crate::model::Asset) -> Option<Arc<Mjpeg>> {
        if let Some(existing) = self.indexes.get(&asset.id) {
            return Some(existing.clone());
        }
        let path = proxy_video_path(&self.cache_dir, asset);
        if let Ok(index) = Mjpeg::open(&path) {
            let arc = Arc::new(index);
            self.indexes.insert(asset.id, arc.clone());
            return Some(arc);
        }
        None
    }

    /// Frame count of the preview copy for an asset, if it is ready.
    pub fn frame_count(&mut self, asset: &crate::model::Asset) -> usize {
        self.open_index(asset).map(|i| i.frame_count()).unwrap_or(0)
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
            let Some(index) = self.open_index(asset) else { continue };

            let local = timeline_time - clip.start;
            let source_time = clip.in_point + local * clip.speed.max(0.01) as f64;
            let fps = preview_fps(asset.fps);
            let frame_no = (source_time * fps).floor().max(0.0) as usize;
            let Some(mut frame) = index.decode(frame_no) else { continue };

            let (iw, ih) = frame.dimensions();
            if iw == 0 || ih == 0 {
                continue;
            }

            if clip.key_mode != KeyMode::None {
                apply_keyer_rgba(
                    frame.as_mut(),
                    iw,
                    ih,
                    clip.key_mode,
                    clip.key_color,
                    clip.key_tolerance,
                    clip.key_feather,
                    clip.key_spill,
                );
            }

            apply_look(&mut frame, clip, height);

            let factor = fade_factor(clip, timeline_time);
            if factor <= 0.001 {
                continue;
            }

            let fit = (width as f32 / iw as f32).min(height as f32 / ih as f32);
            let base_w = (iw as f32 * fit).round().max(1.0);
            let base_h = (ih as f32 * fit).round().max(1.0);
            let scale = clip.scale.clamp(0.05, 4.0);
            let nw = (base_w * scale).round().max(1.0) as u32;
            let nh = (base_h * scale).round().max(1.0) as u32;
            let resized = if nw == iw && nh == ih {
                frame
            } else {
                imageops::resize(&frame, nw, nh, imageops::FilterType::Lanczos3)
            };
            let cx = width as f32 / 2.0 + clip.pos_x * width as f32;
            let cy = height as f32 / 2.0 + clip.pos_y * height as f32;
            let ox = (cx - nw as f32 / 2.0).round() as i64;
            let oy = (cy - nh as f32 / 2.0).round() as i64;
            blit(&mut canvas, &resized, ox, oy, factor);
            self.last_asset = Some(asset.id);
        }

        // Text, captions, stickers and avatars. Drawn with the shared art
        // renderer (styles, bubbles, effects, keyframes), the same code the
        // exporter uses, so the preview matches the exported MP4.
        let ids: Vec<u64> = project.overlays.iter().map(|o| o.id).collect();
        self.overlay_layers.retain(|id, _| ids.contains(id));
        for ov in &project.overlays {
            if timeline_time < ov.start || timeline_time >= ov.end() {
                continue;
            }
            if ov.kind != OverlayKind::Sticker && ov.text.trim().is_empty() {
                continue;
            }
            let key = layer_key(ov, width, height);
            let needs_build = match self.overlay_layers.get(&ov.id) {
                Some((k, _)) => *k != key,
                None => true,
            };
            if needs_build {
                let layer = build_layer(ov, width, height);
                self.overlay_layers.insert(ov.id, (key, layer));
            }
            if let Some((_, layer)) = self.overlay_layers.get(&ov.id) {
                draw_layer(&mut canvas, layer, ov, timeline_time - ov.start);
            }
        }
        canvas
    }
}

fn fade_factor(clip: &Clip, timeline_time: f64) -> f32 {
    let local = timeline_time - clip.start;
    let remaining = clip.end() - timeline_time;
    let mut f = 1.0f32;
    if clip.fade_in > 0.001 && local < clip.fade_in as f64 {
        f = f.min((local / clip.fade_in as f64).clamp(0.0, 1.0) as f32);
    }
    if clip.fade_out > 0.001 && remaining < clip.fade_out as f64 {
        f = f.min((remaining / clip.fade_out as f64).clamp(0.0, 1.0) as f32);
    }
    f
}

/// Brightness, contrast, saturation and blur. These match the export filters.
fn apply_look(frame: &mut RgbaImage, clip: &Clip, canvas_h: u32) {
    let brightness = clip.brightness;
    let contrast = clip.contrast;
    let saturation = clip.saturation;
    let needs_color = brightness.abs() > 0.001
        || (contrast - 1.0).abs() > 0.001
        || (saturation - 1.0).abs() > 0.001;
    if needs_color {
        let b = brightness * 255.0;
        for px in frame.pixels_mut() {
            let mut r = px[0] as f32;
            let mut g = px[1] as f32;
            let mut bl = px[2] as f32;
            if brightness.abs() > 0.001 || (contrast - 1.0).abs() > 0.0001 {
                r = (r - 128.0) * contrast + 128.0 + b;
                g = (g - 128.0) * contrast + 128.0 + b;
                bl = (bl - 128.0) * contrast + 128.0 + b;
            }
            if (saturation - 1.0).abs() > 0.0001 {
                let luma = 0.299 * r + 0.587 * g + 0.114 * bl;
                r = luma + (r - luma) * saturation;
                g = luma + (g - luma) * saturation;
                bl = luma + (bl - luma) * saturation;
            }
            px[0] = r.clamp(0.0, 255.0) as u8;
            px[1] = g.clamp(0.0, 255.0) as u8;
            px[2] = bl.clamp(0.0, 255.0) as u8;
        }
    }
    if clip.blur > 0.05 {
        let radius = ((clip.blur * canvas_h as f32 / 1080.0).round() as i32).clamp(1, 24) as usize;
        box_blur(frame, radius);
    }
}

fn box_blur(img: &mut RgbaImage, radius: usize) {
    let (w, h) = img.dimensions();
    let (w, h) = (w as usize, h as usize);
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let src = img.as_raw().clone();
    let mut tmp = src.clone();
    let win = (radius * 2 + 1) as u32;
    // Horizontal pass.
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for k in x.saturating_sub(radius)..=(x + radius).min(w - 1) {
                let i = (y * w + k) * 4;
                sum[0] += src[i] as u32;
                sum[1] += src[i + 1] as u32;
                sum[2] += src[i + 2] as u32;
            }
            let o = (y * w + x) * 4;
            tmp[o] = (sum[0] / win) as u8;
            tmp[o + 1] = (sum[1] / win) as u8;
            tmp[o + 2] = (sum[2] / win) as u8;
            tmp[o + 3] = src[o + 3];
        }
    }
    // Vertical pass.
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for k in y.saturating_sub(radius)..=(y + radius).min(h - 1) {
                let i = (k * w + x) * 4;
                sum[0] += tmp[i] as u32;
                sum[1] += tmp[i + 1] as u32;
                sum[2] += tmp[i + 2] as u32;
            }
            let o = (y * w + x) * 4;
            img.as_mut()[o] = (sum[0] / win) as u8;
            img.as_mut()[o + 1] = (sum[1] / win) as u8;
            img.as_mut()[o + 2] = (sum[2] / win) as u8;
        }
    }
}

fn blit(canvas: &mut RgbaImage, src: &RgbaImage, ox: i64, oy: i64, alpha: f32) {
    let (cw, ch) = canvas.dimensions();
    let (sw, sh) = src.dimensions();
    let x0 = ox.max(0);
    let y0 = oy.max(0);
    let x1 = (ox + sw as i64).min(cw as i64);
    let y1 = (oy + sh as i64).min(ch as i64);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let sx = (x - ox) as u32;
            let sy = (y - oy) as u32;
            let s = src.get_pixel(sx, sy);
            let a = alpha * (s[3] as f32 / 255.0);
            if a <= 0.001 {
                continue;
            }
            let d = canvas.get_pixel_mut(x as u32, y as u32);
            if a >= 0.999 {
                *d = *s;
            } else {
                for c in 0..3 {
                    d[c] = (s[c] as f32 * a + d[c] as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                }
                d[3] = 255;
            }
        }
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
