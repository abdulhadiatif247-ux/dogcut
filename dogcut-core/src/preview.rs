use crate::art::{build_layer, draw_layer, layer_key, OverlayLayer};
use image::ImageEncoder;
use crate::keyer::apply_keyer_full;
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
    /// Cached mask mattes, keyed by clip id and frame size with a signature.
    mask_cache: HashMap<(u64, u32, u32), (u64, Vec<u8>)>,
    /// 0.4.13 count of reduced-quality frames written to the disk cache.
    frame_writes: u32,
}

impl PreviewEngine {
    pub fn new(cache_dir: impl Into<std::path::PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            indexes: HashMap::new(),
            last_asset: None,
            overlay_layers: HashMap::new(),
            mask_cache: HashMap::new(),
            frame_writes: 0,
        }
    }

    pub fn clear(&mut self) {
        self.indexes.clear();
        self.last_asset = None;
        self.overlay_layers.clear();
        self.mask_cache.clear();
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

    /// Render the full preview frame at `timeline_time`. Joins with a
    /// transition blend the picture just before and just after the cut through
    /// the shared transition math; overlays are drawn on top after that.
    pub fn render(&mut self, project: &Project, timeline_time: f64, width: u32, height: u32) -> RgbaImage {
        let joins = crate::transitions::active_joins(project, timeline_time);
        let mut canvas = if let Some(j) = joins.first() {
            let half = j.dur as f64 / 2.0;
            let p = ((timeline_time - (j.time - half)) / (2.0 * half)).clamp(0.0, 1.0) as f32;
            let a = self.render_clips(project, timeline_time - half, width, height);
            let b = self.render_clips(project, timeline_time + half, width, height);
            crate::transitions::mix(j.kind, &a, &b, p)
        } else {
            self.render_clips(project, timeline_time, width, height)
        };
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

    /// 0.4.13 reduced-quality preview with a disk frame cache. The cache key
    /// covers the project content, frame number and size, so a second play of
    /// the same edit reads small JPEG frames from disk instead of decoding and
    /// compositing again. Old cache files are removed when the folder grows.
    pub fn render_cached(&mut self, project: &Project, timeline_time: f64, width: u32, height: u32) -> RgbaImage {
        let dir = self.cache_dir.join("preview_frames");
        let frame = (timeline_time.max(0.0) * 30.0).round() as i64;
        let bytes = serde_json::to_vec(project).unwrap_or_default();
        let mut sig: u64 = 1469598103934665603;
        for b in bytes {
            sig ^= b as u64;
            sig = sig.wrapping_mul(1099511628211);
        }
        let path = dir.join(format!("{sig:016x}_{frame}_{width}x{height}.jpg"));
        if let Ok(data) = std::fs::read(&path) {
            if let Ok(img) = image::load_from_memory(&data) {
                let rgba = img.to_rgba8();
                if rgba.dimensions() == (width, height) {
                    return rgba;
                }
            }
        }
        let img = self.render(project, timeline_time, width, height);
        let _ = std::fs::create_dir_all(&dir);
        // Store as JPEG to keep disk use small.
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for px in img.as_raw().as_chunks::<4>().0 {
            rgb.extend_from_slice(&px[0..3]);
        }
        let mut out = Vec::new();
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82);
        if enc
            .write_image(&rgb, width, height, image::ExtendedColorType::Rgb8)
            .is_ok()
        {
            let _ = std::fs::write(&path, out);
            self.frame_writes = self.frame_writes.wrapping_add(1);
            if self.frame_writes % 64 == 0 {
                self.prune_frame_cache(&dir);
            }
        }
        img
    }

    fn prune_frame_cache(&self, dir: &std::path::Path) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("jpg") {
                continue;
            }
            let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            files.push((t, p));
        }
        // Keep about 600 frames (roughly 25 to 40 MB).
        if files.len() <= 800 {
            return;
        }
        files.sort_by_key(|(t, _)| *t);
        let remove = files.len().saturating_sub(600);
        for (_, p) in files.into_iter().take(remove) {
            let _ = std::fs::remove_file(p);
        }
    }

    fn render_clips(&mut self, project: &Project, timeline_time: f64, width: u32, height: u32) -> RgbaImage {
        // Live checkerboard when a keyed clip (Remove BG) is on screen.
        let keyed_active = project.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden).any(|t| {
            t.clips.iter().any(|c| {
                c.key_mode != KeyMode::None && timeline_time >= c.start && timeline_time < c.end()
            })
        });
        let base_px = if project.bg_mode == 1 {
            image::Rgba([project.bg_color[0], project.bg_color[1], project.bg_color[2], 255])
        } else {
            image::Rgba([8, 9, 10, 255])
        };
        let mut canvas = RgbaImage::from_pixel(width, height, base_px);
        if keyed_active {
            let cell = (height / 18).max(8);
            for (x, y, px) in canvas.enumerate_pixels_mut() {
                let on = ((x / cell) + (y / cell)) % 2 == 0;
                *px = if on {
                    image::Rgba([44, 45, 48, 255])
                } else {
                    image::Rgba([28, 29, 32, 255])
                };
            }
        }

        let mut bg_painted = false;
        for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden) {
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
            let mut offset = crate::tools::source_offset_for_local(clip, local);
            if clip.reverse {
                offset = (clip.source_span() - offset).clamp(0.0, clip.source_span());
            }
            let source_time = clip.in_point + offset;
            let fps = preview_fps(asset.fps);
            let frame_no = (source_time * fps).floor().max(0.0) as usize;
            let Some(mut frame) = index.decode(frame_no) else { continue };

            if frame.dimensions().0 == 0 || frame.dimensions().1 == 0 {
                continue;
            }
            // Source crop, flip and quarter turns, same order as the export.
            frame = apply_source_xform(clip, frame);
            let (iw, ih) = frame.dimensions();
            if iw == 0 || ih == 0 {
                continue;
            }

            if clip.key_mode != KeyMode::None {
                apply_keyer_full(
                    frame.as_mut(),
                    iw,
                    ih,
                    clip.key_mode,
                    clip.key_color,
                    clip.key_tolerance,
                    clip.key_feather,
                    clip.key_spill,
                    clip.key_shrink,
                );
            }

            crate::tools::apply_adjust_rgba(frame.as_mut(), iw, ih, clip);
            // 0.3.3 colour look filter, then video effect (same Rust code as export).
            if clip.filter_id != 0 && clip.filter_strength > 0.001 {
                crate::filters::apply_filter_rgba(frame.as_mut(), clip.filter_id, clip.filter_strength);
            }
            if clip.effect_id != 0 && clip.effect_intensity > 0.001 {
                crate::effects::apply_effect(&mut frame, clip.effect_id, local as f32, clip.effect_intensity, clip.effect_speed);
            }
            // 0.4.10 stabilize (plain crop smoothing) and sharpen.
            crate::tools::apply_stabilize_rgba(&mut frame, clip.stabilize);

            // 0.3.1 clip animations (same engine as the exporter).
            let fx = crate::anim::clip_fx(clip, local);
            let xf = clip.state_at(local);
            let factor = fade_factor(clip, timeline_time) * fx.alpha * xf.4.clamp(0.0, 1.0);
            if factor <= 0.001 {
                continue;
            }
            if fx.bright.abs() > 0.001 || fx.hue.abs() > 0.05 {
                let add = fx.bright * 255.0;
                for px in frame.pixels_mut() {
                    let mut c = [px[0] as f32, px[1] as f32, px[2] as f32];
                    if fx.bright.abs() > 0.001 {
                        for v in c.iter_mut() {
                            *v = (*v + add).clamp(0.0, 255.0);
                        }
                    }
                    if fx.hue.abs() > 0.05 {
                        c = crate::art::rotate_hue_rgb(c, fx.hue);
                    }
                    px[0] = c[0].clamp(0.0, 255.0).round() as u8;
                    px[1] = c[1].clamp(0.0, 255.0).round() as u8;
                    px[2] = c[2].clamp(0.0, 255.0).round() as u8;
                }
            }

            // 0.4.9 split screen: this clip lives in its own box. It gets its
            // own Fit or Fill inside the box; the canvas shows the separators.
            if clip.layout_cell[2] > 0.001 && clip.layout_cell[3] > 0.001 {
                let (bx, by, bw, bh) = crate::layouts::cell_pixels(clip.layout_cell, width, height);
                let (iw, ih) = frame.dimensions();
                if iw > 0 && ih > 0 && bw > 1 && bh > 1 {
                    if clip.fit {
                        let sc = (bw as f32 / iw as f32).min(bh as f32 / ih as f32);
                        let nw = ((iw as f32 * sc).round() as u32).max(1);
                        let nh = ((ih as f32 * sc).round() as u32).max(1);
                        let img = if nw == iw && nh == ih { frame } else { imageops::resize(&frame, nw, nh, imageops::FilterType::Lanczos3) };
                        let ox = bx as i64 + ((bw as i32 - img.width() as i32) / 2) as i64;
                        let oy = by as i64 + ((bh as i32 - img.height() as i32) / 2) as i64;
                        blit(&mut canvas, &img, ox, oy, factor, 0);
                    } else {
                        let sc = (bw as f32 / iw as f32).max(bh as f32 / ih as f32);
                        let nw = ((iw as f32 * sc).round() as u32).max(bw);
                        let nh = ((ih as f32 * sc).round() as u32).max(bh);
                        let img = if nw == iw && nh == ih { frame } else { imageops::resize(&frame, nw, nh, imageops::FilterType::Lanczos3) };
                        let cx = ((img.width() - bw) / 2) as u32;
                        let cy = ((img.height() - bh) / 2) as u32;
                        let crop = imageops::crop_imm(&img, cx, cy, bw, bh).to_image();
                        blit(&mut canvas, &crop, bx as i64, by as i64, factor, 0);
                    }
                }
                self.last_asset = Some(asset.id);
                continue;
            }

            // Canvas background behind Fit bars: blurred copy (default), a
            // plain colour or black. Only the first Fit picture paints it.
            if clip.fit && !bg_painted {
                match project.bg_mode {
                    1 => {
                        let rgb = project.bg_color;
                        for px in canvas.pixels_mut() {
                            *px = image::Rgba([rgb[0], rgb[1], rgb[2], 255]);
                        }
                    }
                    2 => {
                        for px in canvas.pixels_mut() {
                            *px = image::Rgba([0, 0, 0, 255]);
                        }
                    }
                    _ => {
                        let back = blurred_backdrop(&frame, width, height);
                        blit(&mut canvas, &back, 0, 0, 1.0, 0);
                    }
                }
                bg_painted = true;
            }
            // Per-clip Fit keeps the whole picture with bars; Fill covers the
            // canvas and centre-crops the overflow, like CapCut.
            let fit = if clip.fit {
                (width as f32 / iw as f32).min(height as f32 / ih as f32)
            } else {
                (width as f32 / iw as f32).max(height as f32 / ih as f32)
            };
            let base_w = (iw as f32 * fit).round().max(1.0);
            let base_h = (ih as f32 * fit).round().max(1.0);
            if frame.dimensions() != (base_w as u32, base_h as u32) {
                frame = imageops::resize(&frame, base_w as u32, base_h as u32, imageops::FilterType::Lanczos3);
            }
            if let Some((dir, size)) = fx.wipe {
                let size = size.clamp(0.0, 1.0);
                let (fw, fh) = frame.dimensions();
                let (fwf, fhf) = (fw as f32, fh as f32);
                for (x, y, px) in frame.enumerate_pixels_mut() {
                    let u = (x as f32 + 0.5) / fwf;
                    let v = (y as f32 + 0.5) / fhf;
                    let keep = match dir {
                        1 => u <= size,
                        2 => u >= 1.0 - size,
                        3 => v <= size,
                        _ => v >= 1.0 - size,
                    };
                    if !keep {
                        px[3] = 0;
                    }
                }
            }
            // 0.3.2 mask: cached alpha matte in the clip's own frame.
            if clip.mask_shape != 0 {
                let sig = mask_sig(clip);
                let key = (clip.id, frame.width(), frame.height());
                let needs = match self.mask_cache.get(&key) {
                    Some((s, _)) => *s != sig,
                    None => true,
                };
                if needs {
                    if let Some(m) = crate::tools::mask_matte(clip, frame.width(), frame.height()) {
                        self.mask_cache.insert(key, (sig, m));
                    }
                }
                if let Some((_, m)) = self.mask_cache.get(&key) {
                    for (i, px) in frame.as_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        px[3] = (px[3] as u32 * m[i] as u32 / 255) as u8;
                    }
                }
            }
            let rot = fx.rot + xf.3;
            if rot.abs() > 0.05 {
                frame = rotate_rgba(&frame, rot);
            }
            if fx.blur > 0.2 {
                let radius = ((fx.blur * height as f32 / 1080.0).round() as i32).clamp(1, 32) as usize;
                box_blur(&mut frame, radius);
            }
            let mult = xf.2.clamp(0.05, 4.0) * fx.zoom;
            let nw = (base_w * mult * fx.sx.max(0.004)).round().max(1.0) as u32;
            let nh = (base_h * mult * fx.sy.max(0.004)).round().max(1.0) as u32;
            let resized = if nw == frame.width() && nh == frame.height() {
                frame
            } else {
                imageops::resize(&frame, nw, nh, imageops::FilterType::Lanczos3)
            };
            let cx = width as f32 / 2.0 + (xf.0 + fx.dx) * width as f32;
            let cy = height as f32 / 2.0 + (xf.1 + fx.dy) * height as f32;
            let ox = (cx - nw as f32 / 2.0).round() as i64;
            let oy = (cy - nh as f32 / 2.0).round() as i64;
            blit(&mut canvas, &resized, ox, oy, factor, clip.blend);
            self.last_asset = Some(asset.id);
        }

        canvas
    }
}

/// Cover the canvas with a blurred, slightly darkened copy of the frame.
/// Used behind Fit bars as the default canvas background.
fn blurred_backdrop(frame: &image::RgbaImage, width: u32, height: u32) -> image::RgbaImage {
    let (iw, ih) = frame.dimensions();
    if iw == 0 || ih == 0 || width == 0 || height == 0 {
        return image::RgbaImage::from_pixel(width.max(1), height.max(1), image::Rgba([12, 12, 14, 255]));
    }
    let scale = (width as f32 / iw as f32).max(height as f32 / ih as f32);
    let nw = ((iw as f32 * scale).round() as u32).max(width);
    let nh = ((ih as f32 * scale).round() as u32).max(height);
    let big = image::imageops::resize(frame, nw, nh, image::imageops::FilterType::Triangle);
    let ox = (nw - width) / 2;
    let oy = (nh - height) / 2;
    let mut out = image::imageops::crop_imm(&big, ox, oy, width, height).to_image();
    let radius = ((height / 40).clamp(6, 40)) as usize;
    box_blur(&mut out, radius);
    for px in out.pixels_mut() {
        px[0] = ((px[0] as f32) * 0.62) as u8;
        px[1] = ((px[1] as f32) * 0.62) as u8;
        px[2] = ((px[2] as f32) * 0.62) as u8;
        px[3] = 255;
    }
    out
}

/// Crop the source frame, flip it and apply the quarter turn. The export
/// uses the same order and values in its ffmpeg filter chain.
pub fn apply_source_xform(clip: &Clip, mut frame: image::RgbaImage) -> image::RgbaImage {
    let (iw, ih) = frame.dimensions();
    if iw == 0 || ih == 0 {
        return frame;
    }
    if clip.crop_on {
        let cw = ((clip.crop_w.clamp(0.05, 1.0) * iw as f32).round() as u32).clamp(1, iw);
        let ch = ((clip.crop_h.clamp(0.05, 1.0) * ih as f32).round() as u32).clamp(1, ih);
        let cx = (clip.crop_x.clamp(0.0, 1.0) * iw as f32).round().clamp(0.0, (iw - cw) as f32) as u32;
        let cy = (clip.crop_y.clamp(0.0, 1.0) * ih as f32).round().clamp(0.0, (ih - ch) as f32) as u32;
        frame = image::imageops::crop_imm(&frame, cx, cy, cw, ch).to_image();
    }
    if clip.flip_h {
        frame = image::imageops::flip_horizontal(&frame);
    }
    if clip.flip_v {
        frame = image::imageops::flip_vertical(&frame);
    }
    frame = match clip.rotate90 % 4 {
        1 => image::imageops::rotate90(&frame),
        2 => image::imageops::rotate180(&frame),
        3 => image::imageops::rotate270(&frame),
        _ => frame,
    };
    frame
}

fn fade_factor(clip: &Clip, timeline_time: f64) -> f32 {
    let local = timeline_time - clip.start;
    let remaining = clip.end() - timeline_time;
    // Same 45 percent cap as the export filters.
    let cap = clip.duration as f32 * 0.45;
    let fi = clip.fade_in.min(cap);
    let fo = clip.fade_out.min(cap);
    let mut f = 1.0f32;
    if fi > 0.001 && local < fi as f64 {
        f = f.min((local / fi as f64).clamp(0.0, 1.0) as f32);
    }
    if fo > 0.001 && remaining < fo as f64 {
        f = f.min((remaining / fo as f64).clamp(0.0, 1.0) as f32);
    }
    f
}

fn mask_sig(clip: &Clip) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for v in [
        clip.mask_shape as f32, clip.mask_x, clip.mask_y, clip.mask_w, clip.mask_h,
        clip.mask_feather, clip.mask_rot, if clip.mask_invert { 1.0 } else { 0.0 },
    ] {
        h ^= v.to_bits() as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// Rotate an RGBA frame around its centre by `deg` degrees. The output keeps
/// the same size and the uncovered corners stay transparent. Mirrors the
/// FFmpeg rotate filter used by the exporter.
fn rotate_rgba(img: &RgbaImage, deg: f32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 0]));
    if w == 0 || h == 0 {
        return out;
    }
    let theta = deg.to_radians();
    let (sn, cs) = theta.sin_cos();
    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let src = img.as_raw();
    let (sw, sh) = (w as i32, h as i32);
    let dst = out.as_mut();
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            // Inverse rotation: source point for this destination pixel.
            let ux = dx * cs + dy * sn + cx - 0.5;
            let uy = -dx * sn + dy * cs + cy - 0.5;
            let ix = ux.floor() as i32;
            let iy = uy.floor() as i32;
            if ix < -1 || iy < -1 || ix >= sw || iy >= sh {
                continue;
            }
            let fx = ux - ix as f32;
            let fy = uy - iy as f32;
            let mut acc = [0.0f32; 4];
            for (ox, oy, wgt) in [
                (0, 0, (1.0 - fx) * (1.0 - fy)),
                (1, 0, fx * (1.0 - fy)),
                (0, 1, (1.0 - fx) * fy),
                (1, 1, fx * fy),
            ] {
                let px = ix + ox;
                let py = iy + oy;
                if px < 0 || py < 0 || px >= sw || py >= sh || wgt <= 0.0 {
                    continue;
                }
                let si = ((py * sw + px) * 4) as usize;
                let a = src[si + 3] as f32;
                let w2 = wgt * a / 255.0;
                acc[0] += src[si] as f32 * w2;
                acc[1] += src[si + 1] as f32 * w2;
                acc[2] += src[si + 2] as f32 * w2;
                acc[3] += a * wgt;
            }
            if acc[3] <= 0.5 {
                continue;
            }
            let di = ((y * w + x) * 4) as usize;
            let an = (acc[3] / 255.0).clamp(0.0, 1.0);
            for c in 0..3 {
                dst[di + c] = (acc[c] / an.max(1e-5)).round().clamp(0.0, 255.0) as u8;
            }
            dst[di + 3] = (an * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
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

fn blit(canvas: &mut RgbaImage, src: &RgbaImage, ox: i64, oy: i64, alpha: f32, blend: u8) {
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
            if blend == 0 && a >= 0.999 {
                *d = *s;
            } else {
                for c in 0..3 {
                    let sv = s[c] as f32;
                    let dv = d[c] as f32;
                    let bv = match blend {
                        1 => 255.0 - (255.0 - sv) * (255.0 - dv) / 255.0,
                        2 => sv * dv / 255.0,
                        _ => sv,
                    };
                    d[c] = (bv * a + dv * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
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
