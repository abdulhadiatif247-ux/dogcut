use crate::keyer::{apply_keyer_rgba, apply_look_rgba, clone_source_rect, watermark_rect};
use crate::media::MediaTools;
use crate::model::{KeyMode, OverlayKind, Project, StickerShape, TrackKind, WatermarkMode};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// H.264 quality. Lower is better quality. 16 is the high-quality default.
    pub crf: u8,
}

impl ExportOptions {
    /// Keep the project's source resolution and frame rate.
    pub fn source(width: u32, height: u32, fps: u32) -> Self {
        Self { width, height, fps: fps.max(1), crf: 16 }
    }
    pub fn hd720() -> Self {
        Self { width: 1280, height: 720, fps: 30, crf: 16 }
    }
    pub fn hd1080() -> Self {
        Self { width: 1920, height: 1080, fps: 30, crf: 16 }
    }
}

struct InputClip<'a> {
    clip: &'a crate::model::Clip,
    asset: &'a crate::model::Asset,
    video_input: usize,
    audio_input: Option<usize>,
    is_video: bool,
}

struct OverlayInput<'a> {
    overlay: &'a crate::model::Overlay,
    input: usize,
    sticker: bool,
}

fn fmt(v: f64) -> String {
    format!("{v:.6}")
}

/// The Ubuntu-Light font is embedded in the app, so text, captions and titles
/// export the same way on every machine without external font files.
const FONT_BYTES: &[u8] = include_bytes!("../../assets/Ubuntu-Light.ttf");

/// Blend one straight-alpha gray pixel over an RGBA image.
fn blend_gray(img: &mut image::RgbaImage, x: i32, y: i32, gray: u8, a: u8) {
    if a == 0 || x < 0 || y < 0 || x as u32 >= img.width() || y as u32 >= img.height() {
        return;
    }
    let px = img.get_pixel_mut(x as u32, y as u32);
    let sa = a as u32;
    let da = px[3] as u32;
    let out_a = sa + da * (255 - sa) / 255;
    if out_a == 0 {
        return;
    }
    for c in px.0.iter_mut().take(3) {
        let sc = gray as u32 * sa;
        let dc = *c as u32 * da * (255 - sa) / 255;
        *c = ((sc + dc) / out_a).min(255) as u8;
    }
    px[3] = out_a.min(255) as u8;
}

/// Render text or a caption into a transparent PNG at the exact output pixel
/// size. Captions get a dark background box. The image is centered on the
/// overlay position by the overlay filter.
fn write_text_png(
    path: &Path,
    text: &str,
    gray: u8,
    out_h: u32,
    size_frac: f32,
    caption: bool,
) -> Result<(), String> {
    let font = fontdue::Font::from_bytes(FONT_BYTES, fontdue::FontSettings::default())
        .map_err(|e| format!("Could not read the built-in font: {e}"))?;
    let px = (out_h as f32 * size_frac).round().clamp(10.0, out_h as f32);
    let (ascent, line_h) = match font.horizontal_line_metrics(px) {
        Some(m) => (m.ascent, m.new_line_size.max(px * 1.20)),
        None => (px * 0.80, px * 1.25),
    };
    let lines: Vec<&str> = if text.is_empty() {
        vec![" "]
    } else {
        text.split('\n').collect()
    };
    let mut laid_out: Vec<(f32, Vec<(f32, fontdue::Metrics, Vec<u8>)>)> = Vec::new();
    let mut block_w = 0.0f32;
    for line in &lines {
        let mut pen = 0.0f32;
        let mut glyphs = Vec::new();
        for ch in line.chars() {
            let (m, bitmap) = font.rasterize(ch, px);
            glyphs.push((pen, m, bitmap));
            pen += m.advance_width;
        }
        block_w = block_w.max(pen);
        laid_out.push((pen, glyphs));
    }
    let pad = if caption {
        (px * 0.30).round().max(5.0)
    } else {
        (px * 0.10).round().max(3.0)
    };
    let img_w = (block_w.ceil() as u32).saturating_add(2 * pad as u32 + 4).max(4);
    let img_h = ((line_h * lines.len() as f32).ceil() as u32)
        .saturating_add(2 * pad as u32 + 4)
        .max(4);
    let mut img = image::RgbaImage::from_pixel(img_w, img_h, image::Rgba([0, 0, 0, 0]));
    if caption {
        for p in img.pixels_mut() {
            *p = image::Rgba([0, 0, 0, 152]);
        }
    }
    let alpha_scale = 242.0f32 / 255.0;
    for (li, (line_w, glyphs)) in laid_out.iter().enumerate() {
        let offset_x = ((block_w - *line_w) / 2.0).max(0.0) + pad;
        let baseline = pad + ascent + li as f32 * line_h;
        for (pen, m, bitmap) in glyphs {
            if m.width == 0 || m.height == 0 {
                continue;
            }
            let gx = (offset_x + *pen).round() as i32 + m.xmin;
            let gy = baseline.round() as i32 - (m.ymin + m.height as i32);
            for row in 0..m.height {
                for col in 0..m.width {
                    let cov = bitmap[row * m.width + col];
                    if cov == 0 {
                        continue;
                    }
                    let a = (cov as f32 * alpha_scale).round().clamp(0.0, 255.0) as u8;
                    blend_gray(&mut img, gx + col as i32, gy + row as i32, gray, a);
                }
            }
        }
    }
    image::save_buffer_with_format(
        path,
        img.as_raw(),
        img_w,
        img_h,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("Could not write text image: {e}"))
}

/// Temp folder used for sticker images and text files during an export.
fn export_temp_dir(output: &Path) -> PathBuf {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in output.to_string_lossy().as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    std::env::temp_dir().join(format!("dogcut-export-{h:016x}"))
}


fn atempo_filters(speed: f32) -> Vec<String> {
    let mut s = speed.clamp(0.1, 8.0) as f64;
    let mut out = Vec::new();
    while s < 0.5 - 1e-6 {
        out.push("atempo=0.5".to_string());
        s /= 0.5;
    }
    while s > 2.0 + 1e-6 {
        out.push("atempo=2.0".to_string());
        s /= 2.0;
    }
    if (s - 1.0).abs() > 1e-4 {
        out.push(format!("atempo={s:.6}"));
    }
    out
}

fn point_in_poly(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Draw a gray sticker shape on a transparent 256x256 PNG.
fn write_sticker_png(path: &Path, shape: StickerShape, gray: u8) -> Result<(), String> {
    let size = 256u32;
    let mut img = image::RgbaImage::from_pixel(size, size, image::Rgba([gray, gray, gray, 0]));
    let poly: Option<Vec<(f32, f32)>> = match shape {
        StickerShape::Triangle => Some(vec![(128.0, 28.0), (232.0, 220.0), (24.0, 220.0)]),
        StickerShape::Star => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 108.0 } else { 46.0 };
                pts.push((128.0 + angle.cos() * r, 128.0 + angle.sin() * r));
            }
            Some(pts)
        }
        _ => None,
    };
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let inside = match shape {
                StickerShape::Square => (28.0..228.0).contains(&fx) && (28.0..228.0).contains(&fy),
                StickerShape::Circle => {
                    let dx = fx - 128.0;
                    let dy = fy - 128.0;
                    dx * dx + dy * dy <= 104.0 * 104.0
                }
                StickerShape::Triangle | StickerShape::Star => {
                    point_in_poly(fx, fy, poly.as_ref().unwrap())
                }
            };
            if inside {
                img.put_pixel(x, y, image::Rgba([gray, gray, gray, 255]));
            }
        }
    }
    image::save_buffer_with_format(
        path,
        img.as_raw(),
        size,
        size,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("Could not write sticker image: {e}"))
}

fn fade_at(clip: &crate::model::Clip, timeline_time: f64) -> f32 {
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

/// Apply the pure-Rust keyer to every frame of one clip and write a temporary
/// QuickTime Animation (qtrle) file with alpha. Streaming keeps memory low:
/// only one frame is held in RAM at a time.
fn render_keyed_clip(
    tools: &MediaTools,
    clip: &crate::model::Clip,
    asset: &crate::model::Asset,
    fps: u32,
    tmp_dir: &Path,
    index: usize,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
    let out_path = tmp_dir.join(format!("keyed-{index}.mov"));
    let src_len = clip.source_span().max(0.02);
    let src_w = asset.width.max(2);
    let src_h = asset.height.max(2);
    let dw = (src_w & !1).max(2);
    let dh = (src_h & !1).max(2);
    let mut vf = format!("fps={fps}");
    if dw != src_w || dh != src_h {
        vf.push_str(&format!(",scale={dw}:{dh}:flags=bicubic"));
    }
    let mut dcmd = Command::new(&tools.ffmpeg);
    dcmd.args(["-y", "-v", "error"]);
    if asset.is_image {
        dcmd.args(["-loop", "1", "-framerate", &fps.to_string(), "-t", &fmt(src_len)]);
    } else {
        dcmd.args(["-ss", &fmt(clip.in_point), "-t", &fmt(src_len)]);
    }
    dcmd.arg("-i")
        .arg(&asset.path)
        .args(["-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    dcmd.creation_flags_no_window();
    let mut decoder = dcmd
        .spawn()
        .map_err(|e| format!("Could not start ffmpeg for the removal tool: {e}"))?;

    let mut ecmd = Command::new(&tools.ffmpeg);
    ecmd.args([
        "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s",
        &format!("{dw}x{dh}"), "-r", &fps.to_string(), "-i", "pipe:0", "-an", "-c:v", "qtrle",
        "-pix_fmt", "argb",
    ])
    .arg(&out_path)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    ecmd.creation_flags_no_window();
    let mut encoder = match ecmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = decoder.kill();
            let _ = decoder.wait();
            return Err(format!("Could not start the export writer: {e}"));
        }
    };
    let mut d_out = decoder.stdout.take().ok_or("No decoder output.")?;
    let mut e_in = encoder.stdin.take().ok_or("No encoder input.")?;
    let frame_bytes = (dw as usize) * (dh as usize) * 4;
    let mut buf = vec![0u8; frame_bytes];
    let speed = clip.speed.clamp(0.1, 8.0) as f64;
    let mut frame_idx = 0u64;
    let mut io_error: Option<String> = None;
    loop {
        let mut filled = 0usize;
        while filled < frame_bytes {
            match d_out.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) => {
                    io_error = Some(format!("Could not read frame for the removal tool: {e}"));
                    break;
                }
            }
        }
        if io_error.is_some() || filled < frame_bytes {
            break;
        }
        apply_keyer_rgba(
            &mut buf,
            dw,
            dh,
            clip.key_mode,
            clip.key_color,
            clip.key_tolerance,
            clip.key_feather,
            clip.key_spill,
        );
        apply_look_rgba(
            &mut buf,
            dw,
            dh,
            clip.brightness,
            clip.contrast,
            clip.saturation,
            clip.blur,
        );
        let t_line = clip.start + (frame_idx as f64 / fps as f64) / speed;
        let ff = fade_at(clip, t_line);
        if ff < 0.999 {
            for px in buf.chunks_exact_mut(4) {
                px[3] = (px[3] as f32 * ff).round().clamp(0.0, 255.0) as u8;
            }
        }
        if let Err(e) = e_in.write_all(&buf) {
            io_error = Some(format!("Could not write frame for the removal tool: {e}"));
            break;
        }
        frame_idx += 1;
    }
    drop(e_in);
    drop(d_out);
    let d_out_res = decoder.wait_with_output();
    let e_res = encoder.wait_with_output();
    if let Some(e) = io_error {
        return Err(e);
    }
    match d_out_res {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return Err(format!("Removal tool could not read the clip: {tail}"));
        }
        Err(e) => return Err(format!("Removal tool decoder failed: {e}")),
    }
    match e_res {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return Err(format!("Removal tool could not write the clip: {tail}"));
        }
        Err(e) => return Err(format!("Removal tool writer failed: {e}")),
    }
    Ok(out_path)
}

/// Build the ffmpeg command for the current timeline. Video tracks are layered
/// from bottom to top; all audio tracks are mixed together. The original files
/// are read at full quality and the output keeps the source resolution and
/// frame rate (unless a different size was chosen). No logo, no watermark and
/// no metadata are added.
pub fn build_export_command(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
) -> Result<Command, String> {
    let total = project.total_duration();
    if total <= 0.05 {
        return Err("The timeline is empty.".into());
    }
    let w = opts.width.max(16);
    let h = opts.height.max(16);
    let fps = opts.fps.max(1);
    // Use an absolute output path, because FFmpeg may run from the temp folder
    // to keep overlay file paths short and free of drive letters.
    let output_abs = if output.is_absolute() {
        output.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(output)
    };
    let tmp_dir = export_temp_dir(&output_abs);
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let mut need_temp_cwd = false;
    let mut keyed_index = 0usize;

    let mut args: Vec<String> = Vec::new();
    args.push("-y".into());
    args.push("-hide_banner".into());
    args.push("-v".into());
    args.push("error".into());
    // Input 0: black canvas for the whole timeline.
    args.push("-f".into());
    args.push("lavfi".into());
    args.push("-t".into());
    args.push(fmt(total));
    args.push("-i".into());
    args.push(format!("color=c=black:s={w}x{h}:r={fps}"));

    let mut clips: Vec<InputClip> = Vec::new();
    let mut next_input = 1usize;

    // Video clips, ordered by track (bottom first), then start time.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video) {
        let mut ordered: Vec<&crate::model::Clip> = track.clips.iter().collect();
        ordered.sort_by(|a, b| a.start.total_cmp(&b.start));
        for clip in ordered {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if asset.kind != TrackKind::Video {
                continue;
            }
            let src_len = clip.source_span().max(0.02);
            if clip.key_mode != KeyMode::None {
                // Pure-Rust keyer: make a temporary clip with alpha, then let
                // FFmpeg composite it. Audio stays in the original file.
                let mov = render_keyed_clip(tools, clip, asset, fps, &tmp_dir, keyed_index)?;
                keyed_index += 1;
                args.push("-i".into());
                args.push(mov.to_string_lossy().to_string());
                let vi = next_input;
                next_input += 1;
                let mut ai = None;
                if asset.has_audio {
                    args.push("-ss".into());
                    args.push(fmt(clip.in_point));
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                    ai = Some(next_input);
                    next_input += 1;
                }
                clips.push(InputClip { clip, asset, video_input: vi, audio_input: ai, is_video: true });
            } else {
                if asset.is_image {
                    args.push("-loop".into());
                    args.push("1".into());
                    args.push("-framerate".into());
                    args.push(fps.to_string());
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                } else {
                    args.push("-ss".into());
                    args.push(fmt(clip.in_point));
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                }
                let vi = next_input;
                next_input += 1;
                clips.push(InputClip {
                    clip,
                    asset,
                    video_input: vi,
                    audio_input: if asset.has_audio { Some(vi) } else { None },
                    is_video: true,
                });
            }
        }
    }
    // Audio-only clips.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Audio) {
        let mut ordered: Vec<&crate::model::Clip> = track.clips.iter().collect();
        ordered.sort_by(|a, b| a.start.total_cmp(&b.start));
        for clip in ordered {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if !asset.has_audio {
                continue;
            }
            let src_len = clip.source_span().max(0.02);
            args.push("-ss".into());
            args.push(fmt(clip.in_point));
            args.push("-t".into());
            args.push(fmt(src_len));
            args.push("-i".into());
            args.push(asset.path.to_string_lossy().to_string());
            clips.push(InputClip {
                clip,
                asset,
                video_input: next_input,
                audio_input: Some(next_input),
                is_video: false,
            });
            next_input += 1;
        }
    }

    // Overlays (stickers, text, captions) become PNG inputs. Text is rendered
    // with the built-in font at the exact output pixel size.
    let mut overlay_inputs: Vec<OverlayInput> = Vec::new();
    let active_overlays: Vec<&crate::model::Overlay> = project
        .overlays
        .iter()
        .filter(|o| o.duration > 0.05)
        .collect();
    if !active_overlays.is_empty() {
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
        for (i, overlay) in active_overlays.iter().enumerate() {
            let file = format!("overlay-{i}.png");
            let png = tmp_dir.join(&file);
            let sticker = overlay.kind == OverlayKind::Sticker;
            if sticker {
                write_sticker_png(&png, overlay.shape, overlay.gray)?;
            } else {
                write_text_png(
                    &png,
                    &overlay.text,
                    overlay.gray,
                    h,
                    overlay.size,
                    overlay.kind == OverlayKind::Caption,
                )?;
            }
            args.push("-loop".into());
            args.push("1".into());
            args.push("-framerate".into());
            args.push(fps.to_string());
            args.push("-t".into());
            args.push(fmt(overlay.duration));
            args.push("-i".into());
            args.push(file);
            overlay_inputs.push(OverlayInput { overlay, input: next_input, sticker });
            next_input += 1;
            need_temp_cwd = true;
        }
    }

    let mut filters: Vec<String> = Vec::new();

    // --- Video composite ---
    let video_count = clips.iter().filter(|c| c.is_video).count();
    let mut bg = "bg0".to_string();
    filters.push(format!("[0:v]format=yuva444p[bg0]"));
    let mut vn = 0usize;
    for c in clips.iter().filter(|c| c.is_video) {
        let clip = c.clip;
        let asset = c.asset;
        let speed = clip.speed.clamp(0.1, 8.0);
        let src_len = clip.source_span().max(0.02);
        let mut chain: Vec<String> = Vec::new();
        chain.push(format!("trim=duration={}", fmt(src_len)));
        if (speed - 1.0).abs() > 1e-3 {
            chain.push(format!("setpts=(PTS-STARTPTS)/{speed:.6}"));
        } else {
            chain.push("setpts=PTS-STARTPTS".into());
        }
        // Only resample when the source rate does not match the target rate.
        if asset.fps > 0.0 && (asset.fps - fps as f64).abs() > 0.05 {
            chain.push(format!("fps={fps}"));
        }
        // Only scale when the source size does not match the target size.
        let dims_match = asset.width == w && asset.height == h;
        if !dims_match {
            chain.push(format!(
                "scale={w}:{h}:flags=lanczos:force_original_aspect_ratio=decrease:force_divisible_by=2"
            ));
        }
        let scale = clip.scale.clamp(0.05, 4.0);
        if (scale - 1.0).abs() > 0.001 {
            chain.push(format!("scale=iw*{scale:.6}:ih*{scale:.6}:flags=lanczos"));
        }
        let keyed = clip.key_mode != KeyMode::None;
        if !keyed {
            let b = clip.brightness.clamp(-0.5, 0.5);
            let ct = clip.contrast.clamp(0.1, 3.0);
            let sat = clip.saturation.clamp(0.0, 3.0);
            if b.abs() > 0.001 || (ct - 1.0).abs() > 0.001 || (sat - 1.0).abs() > 0.001 {
                chain.push(format!("eq=brightness={b:.4}:contrast={ct:.4}:saturation={sat:.4}"));
            }
            if clip.blur > 0.05 {
                let r = clip.blur.clamp(0.1, 40.0);
                chain.push(format!("boxblur={r:.3}:1"));
            }
        }
        chain.push("format=yuva444p".into());
        if !keyed {
            if clip.fade_in > 0.001 {
                let d = clip.fade_in.min(clip.duration as f32 * 0.45).max(0.01);
                chain.push(format!("fade=t=in:st=0:d={d:.4}:alpha=1"));
            }
            if clip.fade_out > 0.001 {
                let d = clip.fade_out.min(clip.duration as f32 * 0.45).max(0.01);
                let st = (clip.duration - d as f64).max(0.0);
                chain.push(format!("fade=t=out:st={st:.4}:d={d:.4}:alpha=1"));
            }
        }
        chain.push(format!("setpts=PTS+{}/TB", fmt(clip.start)));
        filters.push(format!("[{}:v]{}[v{vn}]", c.video_input, chain.join(",")));
        let next_bg = format!("bg{}", vn + 1);
        filters.push(format!(
            "[{bg}][v{vn}]overlay=x='(main_w-overlay_w)/2+{:.6}*main_w':y='(main_h-overlay_h)/2+{:.6}*main_h':eof_action=pass:shortest=0:format=yuv444[{next_bg}]",
            clip.pos_x, clip.pos_y
        ));
        bg = next_bg;
        vn += 1;
    }
    let _ = video_count;
    // Make sure the base has the working pixel format even with no video clips.
    let mut base_label = bg.clone();
    if vn == 0 {
        filters.push("[bg0]format=yuv444[bgbase]".into());
        base_label = "bgbase".into();
    }

    // Watermark remover on the fixed box, after the video layers and before
    // text and sticker overlays so our own overlays stay visible.
    let wm_mode = if project.watermark_enabled { project.watermark_mode } else { WatermarkMode::Off };
    if wm_mode != WatermarkMode::Off {
        let (mx, my, mw, mh) = watermark_rect(project.watermark_box, w, h);
        let old = base_label.clone();
        match wm_mode {
            WatermarkMode::Off => {}
            WatermarkMode::Delogo => {
                let dx = mx.clamp(1, w.saturating_sub(4).max(1));
                let dy = my.clamp(1, h.saturating_sub(4).max(1));
                let dw = mw.min(w.saturating_sub(dx + 1)).max(2);
                let dh = mh.min(h.saturating_sub(dy + 1)).max(2);
                filters.push(format!(
                    "[{old}]format=yuv420p,delogo=x={dx}:y={dy}:w={dw}:h={dh}:show=0[bgwm]"
                ));
                base_label = "bgwm".into();
            }
            WatermarkMode::Blur | WatermarkMode::Clone => {
                let clone_rect = if wm_mode == WatermarkMode::Clone {
                    clone_source_rect(mx, my, mw, mh, w, h)
                } else {
                    None
                };
                filters.push(format!("[{old}]format=yuv420p,split[wma][wmb]"));
                match clone_rect {
                    Some((sx, sy)) => {
                        filters.push(format!("[wmb]crop={mw}:{mh}:{sx}:{sy}[wmp]"));
                    }
                    None => {
                        // Blur the whole frame, then take the box from the
                        // blurred copy. Nearby colours outside the box mix into
                        // the fill, so a solid watermark does not stay white.
                        // Keep the radius valid for half-size yuv420p chroma.
                        let r = (mw.max(mh) as u32)
                            .clamp(8, 48)
                            .min((w.min(h) / 4).max(1));
                        filters.push(format!(
                            "[wmb]boxblur={r}:2,crop={mw}:{mh}:{mx}:{my}[wmp]"
                        ));
                    }
                }
                filters.push(format!("[wma][wmp]overlay={mx}:{my}[bgwm]"));
                base_label = "bgwm".into();
            }
        }
    }

    // Sticker, text and caption overlays.
    let mut sn = 0usize;
    for st in &overlay_inputs {
        let overlay = st.overlay;
        if st.sticker {
            let d = ((h as f32 * overlay.size).round() as u32).clamp(8, h * 4).max(8);
            filters.push(format!(
                "[{}:v]format=rgba,scale={d}:{d}:flags=lanczos,setpts=PTS-STARTPTS+{}/TB[st{sn}]",
                st.input,
                fmt(overlay.start)
            ));
        } else {
            filters.push(format!(
                "[{}:v]format=rgba,setpts=PTS-STARTPTS+{}/TB[st{sn}]",
                st.input,
                fmt(overlay.start)
            ));
        }
        let next_bg = format!("bg_s{}", sn + 1);
        filters.push(format!(
            "[{base_label}][st{sn}]overlay=x='{:.6}*main_w-overlay_w/2':y='{:.6}*main_h-overlay_h/2':eof_action=pass:shortest=0:format=yuv444[{next_bg}]",
            overlay.x, overlay.y
        ));
        base_label = next_bg;
        sn += 1;
    }
    filters.push(format!("[{base_label}]format=yuv420p[vout]"));

    // --- Audio mix ---
    let mut an = 0usize;
    for c in clips.iter().filter(|c| c.asset.has_audio && c.clip.volume > 0.0001) {
        let clip = c.clip;
        let speed = clip.speed.clamp(0.1, 8.0);
        let src_len = clip.source_span().max(0.02);
        let mut chain: Vec<String> = Vec::new();
        chain.push(format!("atrim=duration={},asetpts=PTS-STARTPTS", fmt(src_len)));
        if (speed - 1.0).abs() > 1e-3 {
            chain.extend(atempo_filters(speed));
        }
        chain.push(format!("volume={:.4}", clip.volume.clamp(0.0, 2.0)));
        if clip.fade_in > 0.001 {
            let d = clip.fade_in.min(clip.duration as f32 * 0.45).max(0.01);
            chain.push(format!("afade=t=in:st=0:d={d:.4}"));
        }
        if clip.fade_out > 0.001 {
            let d = clip.fade_out.min(clip.duration as f32 * 0.45).max(0.01);
            let st = (clip.duration - d as f64).max(0.0);
            chain.push(format!("afade=t=out:st={st:.4}:d={d:.4}"));
        }
        let ms = (clip.start * 1000.0).round().max(0.0) as u64;
        chain.push("aresample=48000".into());
        chain.push("aformat=sample_fmts=fltp:channel_layouts=stereo".into());
        chain.push(format!("adelay={ms}:all=1"));
        filters.push(format!("[{}:a]{}[a{an}]", c.audio_input.unwrap_or(c.video_input), chain.join(",")));
        an += 1;
    }
    let has_audio_clips = an > 0;
    if an == 1 {
        filters.push("[a0]anull[aout]".into());
    } else if an > 1 {
        let inputs: String = (0..an).map(|i| format!("[a{i}]")).collect();
        filters.push(format!(
            "{inputs}amix=inputs={an}:duration=longest:dropout_transition=0:normalize=0[aout]"
        ));
    }
    if !has_audio_clips {
        args.push("-f".into());
        args.push("lavfi".into());
        args.push("-t".into());
        args.push(fmt(total));
        args.push("-i".into());
        args.push("anullsrc=r=48000:cl=stereo".into());
    }

    args.push("-filter_complex".into());
    args.push(filters.join(";"));
    args.push("-map".into());
    args.push("[vout]".into());
    args.push("-map".into());
    if has_audio_clips {
        args.push("[aout]".into());
    } else {
        args.push(format!("{next_input}:a"));
    }
    args.push("-t".into());
    args.push(fmt(total));
    args.push("-r".into());
    args.push(fps.to_string());
    args.push("-c:v".into());
    args.push("libx264".into());
    args.push("-preset".into());
    args.push("medium".into());
    args.push("-crf".into());
    args.push(opts.crf.clamp(0, 51).to_string());
    args.push("-profile:v".into());
    args.push("high".into());
    args.push("-pix_fmt".into());
    args.push("yuv420p".into());
    args.push("-c:a".into());
    args.push("aac".into());
    args.push("-b:a".into());
    args.push("192k".into());
    args.push("-movflags".into());
    args.push("+faststart".into());
    args.push("-map_metadata".into());
    args.push("-1".into());
    args.push(output_abs.to_string_lossy().to_string());

    let mut cmd = Command::new(&tools.ffmpeg);
    cmd.args(&args);
    if need_temp_cwd {
        cmd.current_dir(&tmp_dir);
    }
    Ok(cmd)
}

/// Run an export and report progress from 0 to 1.
pub fn export_video(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
    mut on_progress: impl FnMut(f32, String),
) -> Result<PathBuf, String> {
    let total = project.total_duration();
    let tmp_dir = export_temp_dir(output);
    let mut cmd = build_export_command(tools, project, opts, output)?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags_no_window();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "Could not start ffmpeg ({}). Keep ffmpeg next to DogCut.exe. ({e})",
                tools.ffmpeg.display()
            ));
        }
    };
    let mut stderr = child.stderr.take().ok_or("No ffmpeg output.")?;
    let mut buf = [0u8; 1024];
    let mut line = Vec::<u8>::new();
    let mut tail: VecDeque<String> = VecDeque::new();
    loop {
        let n = stderr.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                if !line.is_empty() {
                    let text = String::from_utf8_lossy(&line).trim().to_string();
                    line.clear();
                    if let Some(t) = parse_time(&text) {
                        let p = (t / total.max(0.01)).clamp(0.0, 1.0) as f32;
                        on_progress(p, text.clone());
                    } else if !text.is_empty() {
                        tail.push_back(text);
                        if tail.len() > 25 {
                            tail.pop_front();
                        }
                    }
                }
            } else {
                line.push(b);
            }
        }
    }
    if !line.is_empty() {
        let text = String::from_utf8_lossy(&line).trim().to_string();
        if !text.is_empty() {
            tail.push_back(text);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    if !status.success() {
        let msg = tail.into_iter().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
        return Err(format!("Export failed: {msg}"));
    }
    if !output.is_file() || std::fs::metadata(output).map(|m| m.len() < 100).unwrap_or(true) {
        return Err("Export finished but no file was written.".into());
    }
    on_progress(1.0, "Done".into());
    Ok(output.to_path_buf())
}

fn parse_time(line: &str) -> Option<f64> {
    let idx = line.find("time=")?;
    let rest = &line[idx + 5..];
    let token = rest.split_whitespace().next()?;
    let mut parts = token.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

trait NoWindow {
    fn creation_flags_no_window(&mut self) -> &mut Self;
}

impl NoWindow for Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(0x08000000);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Asset, TrackKind};
    use std::path::PathBuf;

    fn sample_project() -> Project {
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "a.mp4".into(),
            path: PathBuf::from("/tmp/a.mp4"),
            kind: TrackKind::Video,
            duration: 4.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            cache_key: "k".into(),
            is_image: false,
        });
        let music = p.add_asset(Asset {
            id: 0,
            name: "music.wav".into(),
            path: PathBuf::from("/tmp/music.wav"),
            kind: TrackKind::Audio,
            duration: 4.0,
            width: 0,
            height: 0,
            fps: 0.0,
            has_audio: true,
            cache_key: "m".into(),
            is_image: false,
        });
        p.add_clip(0, aid, 0.0, 1.0, 2.0, 0.5).unwrap();
        p.add_clip(1, aid, 1.0, 0.0, 2.0, 1.0).unwrap();
        p.add_clip(2, music, 0.5, 0.0, 1.0, 0.8).unwrap();
        p
    }

    #[test]
    fn command_has_two_layers_audio_and_no_watermark() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let p = sample_project();
        let cmd = build_export_command(&tools, &p, ExportOptions::hd1080(), Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let all = args.join(" ");
        assert!(all.contains("overlay"));
        assert!(all.contains("amix=inputs=3"));
        assert!(all.contains("1920x1080"));
        assert!(all.contains("libx264"));
        assert!(all.contains("-crf 16"));
        assert!(all.contains("-preset medium"));
        assert!(all.contains("out.mp4"));
        assert!(!all.contains("drawtext"));
    }

    #[test]
    fn source_export_keeps_resolution_and_frame_rate_without_scaling() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "a.mp4".into(),
            path: PathBuf::from("/tmp/a.mp4"),
            kind: TrackKind::Video,
            duration: 4.0,
            width: 1920,
            height: 1080,
            fps: 29.97,
            has_audio: true,
            cache_key: "k".into(),
            is_image: false,
        });
        p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let opts = ExportOptions::source(1920, 1080, 30);
        let cmd = build_export_command(&tools, &p, opts, Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let all = args.join(" ");
        let filters = args.iter().position(|a| a == "-filter_complex").map(|i| args[i + 1].clone()).unwrap_or_default();
        // Same size: no scale filter for the clip (the canvas is 1920x1080).
        assert!(!filters.contains("scale=1920:1080"), "{filters}");
        assert!(all.contains("-crf 16"));
        assert!(all.contains("-preset medium"));
    }

    #[test]
    fn speed_and_fades_are_in_the_filter_graph() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "a.mp4".into(),
            path: PathBuf::from("/tmp/a.mp4"),
            kind: TrackKind::Video,
            duration: 8.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            cache_key: "k".into(),
            is_image: false,
        });
        let cid = p.add_clip(0, aid, 0.0, 0.0, 4.0, 1.0).unwrap();
        {
            let c = p.clip_mut(cid).unwrap();
            c.speed = 2.0;
            c.fade_in = 0.5;
            c.fade_out = 0.5;
            c.blur = 4.0;
            c.saturation = 0.0;
        }
        let cmd = build_export_command(&tools, &p, ExportOptions::source(1920, 1080, 30), Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let filters = args.iter().position(|a| a == "-filter_complex").map(|i| args[i + 1].clone()).unwrap_or_default();
        assert!(filters.contains("setpts=(PTS-STARTPTS)/2.000000"), "{filters}");
        assert!(filters.contains("atempo=2.000000"), "{filters}");
        assert!(filters.contains("fade=t=in"), "{filters}");
        assert!(filters.contains("afade=t=out"), "{filters}");
        assert!(filters.contains("boxblur=4.000:1"), "{filters}");
        assert!(filters.contains("saturation=0.0000"), "{filters}");
    }

    #[test]
    fn parses_ffmpeg_clock() {
        assert!((parse_time("frame=1 time=00:01:02.50 bitrate=1").unwrap() - 62.5).abs() < 1e-6);
        assert!(parse_time("no clock").is_none());
    }
}
