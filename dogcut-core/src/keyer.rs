//! Plain-math removal tools: chroma / solid colour keyer, edge-colour
//! background remover and the preview versions of the watermark fill modes.
//! No model files, no network, no AI.

use crate::model::{KeyMode, WatermarkMode};
use image::RgbaImage;

#[inline]
fn rgb_to_cbcr(r: f32, g: f32, b: f32) -> (f32, f32) {
    let cb = -0.168736 * r - 0.331264 * g + 0.5 * b + 128.0;
    let cr = 0.5 * r - 0.418688 * g - 0.081312 * b + 128.0;
    (cb, cr)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 + 0.0001 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Apply the selected colour keyer to a straight-alpha RGBA frame in place.
/// Works for preview frames and for export pre-processing.
pub fn apply_keyer_rgba(
    buf: &mut [u8],
    w: u32,
    h: u32,
    mode: KeyMode,
    key_color: [u8; 3],
    tolerance: f32,
    feather: f32,
    spill: f32,
) {
    apply_keyer_full(buf, w, h, mode, key_color, tolerance, feather, spill, 0.0);
}

/// Full keyer with the 0.3.2 edge shrink control. `shrink` (0..1) erodes the
/// alpha matte with a small separable min filter to trim the halo.
pub fn apply_keyer_full(
    buf: &mut [u8],
    w: u32,
    h: u32,
    mode: KeyMode,
    key_color: [u8; 3],
    tolerance: f32,
    feather: f32,
    spill: f32,
    shrink: f32,
) {
    if mode == KeyMode::None || w == 0 || h == 0 {
        return;
    }
    let tol = tolerance.clamp(0.0, 1.0);
    let feather = feather.clamp(0.0, 1.0);
    let spill = spill.clamp(0.0, 1.0);
    match mode {
        KeyMode::None => {}
        KeyMode::Background => {
            apply_background(buf, w, h, tol, feather);
        }
        KeyMode::Chroma | KeyMode::Color => {
            apply_chroma(buf, w, h, key_color, tol, feather, spill);
        }
    }
    let radius = (shrink.clamp(0.0, 1.0) * 4.0).round() as usize;
    if radius > 0 {
        erode_alpha(buf, w as usize, h as usize, radius);
    }
}

/// Separable min filter on the alpha channel only.
fn erode_alpha(buf: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let n = w * h;
    let mut tmp = vec![255u8; n];
    for y in 0..h {
        for x in 0..w {
            let a = x.saturating_sub(radius);
            let b = (x + radius).min(w - 1);
            let mut m = 255u8;
            for k in a..=b {
                let v = buf[(y * w + k) * 4 + 3];
                if v < m {
                    m = v;
                }
            }
            tmp[y * w + x] = m;
        }
    }
    for y in 0..h {
        let a = y.saturating_sub(radius);
        let b = (y + radius).min(h - 1);
        for x in 0..w {
            let mut m = 255u8;
            for k in a..=b {
                let v = tmp[k * w + x];
                if v < m {
                    m = v;
                }
            }
            buf[(y * w + x) * 4 + 3] = m;
        }
    }
}

/// Public blur helper shared with the picture adjust code.
pub fn blur_rgba_pub(buf: &mut [u8], w: usize, h: usize, radius: usize) {
    box_blur_rgba(buf, w, h, radius);
}

fn apply_chroma(
    buf: &mut [u8],
    w: u32,
    h: u32,
    key_color: [u8; 3],
    tolerance: f32,
    feather: f32,
    spill: f32,
) {
    let (kb, kr) = rgb_to_cbcr(key_color[0] as f32, key_color[1] as f32, key_color[2] as f32);
    // Chroma distance ranges from 0 to about 180. Default tolerance 0.35
    // gives a radius near 61, which removes the key colour and close shades.
    let tol_px = 8.0 + tolerance * 150.0;
    let inner = (tol_px * (1.0 - 0.35 * feather)).max(0.0);
    let outer = tol_px * (1.0 + 1.2 * feather) + 0.75;
    // Spill suppression only acts when the key colour has one clear dominant
    // channel (green, blue or red screen).
    let (dom, other_max) = dominant_channel(key_color);
    let spill_on = spill > 0.001 && dom.is_some();
    let dom = dom.unwrap_or(0);
    let _ = other_max;
    let n = (w as usize) * (h as usize);
    for i in 0..n {
        let o = i * 4;
        let mut r = buf[o] as f32;
        let mut g = buf[o + 1] as f32;
        let mut b = buf[o + 2] as f32;
        let (cb, cr) = rgb_to_cbcr(r, g, b);
        let d = ((cb - kb) * (cb - kb) + (cr - kr) * (cr - kr)).sqrt();
        let keep = smoothstep(inner, outer, d);
        let alpha = buf[o + 3] as f32 / 255.0 * keep;
        if spill_on && keep > 0.001 {
            let (c, hi) = match dom {
                0 => (r, g.max(b)),
                1 => (g, r.max(b)),
                _ => (b, r.max(g)),
            };
            let excess = (c - hi).max(0.0);
            if excess > 0.0 {
                let cut = spill * excess;
                match dom {
                    0 => r -= cut,
                    1 => g -= cut,
                    _ => b -= cut,
                }
                buf[o] = r.round().clamp(0.0, 255.0) as u8;
                buf[o + 1] = g.round().clamp(0.0, 255.0) as u8;
                buf[o + 2] = b.round().clamp(0.0, 255.0) as u8;
            }
        }
        buf[o + 3] = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// Return (index of a clearly dominant key channel, its gap over the others).
fn dominant_channel(c: [u8; 3]) -> (Option<usize>, i32) {
    let mut sorted = [(c[0] as i32, 0usize), (c[1] as i32, 1usize), (c[2] as i32, 2usize)];
    sorted.sort_by(|a, b| b.0.cmp(&a.0));
    let gap = sorted[0].0 - sorted[1].0;
    if gap >= 18 && sorted[0].0 >= 60 {
        (Some(sorted[0].1), gap)
    } else {
        (None, gap)
    }
}

fn apply_background(buf: &mut [u8], w: u32, h: u32, tolerance: f32, feather: f32) {
    let wi = w as usize;
    let hi = h as usize;
    let border = ((w.min(h) / 40).max(2)).min(16) as usize;
    let step = ((w.min(h) / 180).max(1)) as usize;
    let mut sum = [0.0f64; 3];
    let mut sum_sq = [0.0f64; 3];
    let mut count = 0.0f64;
    let add = |x: usize, y: usize, sum: &mut [f64; 3], sum_sq: &mut [f64; 3], count: &mut f64| {
        let o = (y * wi + x) * 4;
        for c in 0..3 {
            let v = buf[o + c] as f64;
            sum[c] += v;
            sum_sq[c] += v * v;
        }
        *count += 1.0;
    };
    for y in 0..hi {
        for x in 0..wi {
            if x < border || x >= wi.saturating_sub(border) || y < border || y >= hi.saturating_sub(border) {
                if x % step == 0 && y % step == 0 {
                    add(x, y, &mut sum, &mut sum_sq, &mut count);
                }
            }
        }
    }
    if count < 1.0 {
        return;
    }
    let mut lo = [0.0f32; 3];
    let mut hi_c = [255.0f32; 3];
    let extra = tolerance * 120.0;
    for c in 0..3 {
        let mean = sum[c] / count;
        let var = (sum_sq[c] / count - mean * mean).max(0.0);
        let std = var.sqrt() as f32;
        // Range built from the edge pixels, widened by tolerance.
        lo[c] = (mean as f32 - 2.0 * std - extra).clamp(0.0, 255.0);
        hi_c[c] = (mean as f32 + 2.0 * std + extra).clamp(0.0, 255.0);
    }
    // Feather adds a soft ring outside the sampled range.
    let feather_px = feather * 120.0 + 0.5;
    let inv = 1.0 / feather_px;
    let n = wi * hi;
    for i in 0..n {
        let o = i * 4;
        let mut d2 = 0.0f32;
        for c in 0..3 {
            let v = buf[o + c] as f32;
            let d = if v < lo[c] {
                lo[c] - v
            } else if v > hi_c[c] {
                v - hi_c[c]
            } else {
                0.0
            };
            d2 += d * d;
        }
        let d = d2.sqrt();
        let a = (d * inv).clamp(0.0, 1.0);
        buf[o + 3] = (buf[o + 3] as f32 * a).round().clamp(0.0, 255.0) as u8;
    }
}

/// Brightness, contrast, saturation and blur on RGBA bytes. Used by export
/// pre-processing for keyed clips so alpha stays intact.
pub fn apply_look_rgba(buf: &mut [u8], w: u32, h: u32, brightness: f32, contrast: f32, saturation: f32, blur: f32) {
    let n = (w as usize) * (h as usize);
    let needs_color = brightness.abs() > 0.001
        || (contrast - 1.0).abs() > 0.001
        || (saturation - 1.0).abs() > 0.001;
    if needs_color {
        let b = brightness * 255.0;
        for i in 0..n {
            let o = i * 4;
            let mut r = buf[o] as f32;
            let mut g = buf[o + 1] as f32;
            let mut bl = buf[o + 2] as f32;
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
            buf[o] = r.round().clamp(0.0, 255.0) as u8;
            buf[o + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[o + 2] = bl.round().clamp(0.0, 255.0) as u8;
        }
    }
    if blur > 0.05 {
        let radius = blur.round().clamp(1.0, 24.0) as usize;
        box_blur_rgba(buf, w as usize, h as usize, radius);
    }
}

/// Fast two-pass RGBA box blur with sliding window sums (O(pixels)).
fn box_blur_rgba(buf: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let src = buf.to_vec();
    let mut tmp = vec![0u8; src.len()];
    let mut prefix = vec![[0u32; 4]; w.max(h) + 1];
    // Horizontal pass.
    for y in 0..h {
        prefix[0] = [0; 4];
        for x in 0..w {
            let i = (y * w + x) * 4;
            let mut p = prefix[x];
            for c in 0..4 {
                p[c] += src[i + c] as u32;
            }
            prefix[x + 1] = p;
        }
        for x in 0..w {
            let a = x.saturating_sub(radius);
            let b = (x + radius).min(w - 1);
            let count = (b - a + 1) as u32;
            let o = (y * w + x) * 4;
            for c in 0..4 {
                let sum = prefix[b + 1][c] - prefix[a][c];
                tmp[o + c] = (sum / count) as u8;
            }
        }
    }
    // Vertical pass.
    for x in 0..w {
        prefix[0] = [0; 4];
        for y in 0..h {
            let i = (y * w + x) * 4;
            let mut p = prefix[y];
            for c in 0..4 {
                p[c] += tmp[i + c] as u32;
            }
            prefix[y + 1] = p;
        }
        for y in 0..h {
            let a = y.saturating_sub(radius);
            let b = (y + radius).min(h - 1);
            let count = (b - a + 1) as u32;
            let o = (y * w + x) * 4;
            for c in 0..4 {
                let sum = prefix[b + 1][c] - prefix[a][c];
                buf[o + c] = (sum / count) as u8;
            }
        }
    }
}

/// Pixel rectangle for a normalized watermark box inside w x h.
pub fn watermark_rect(box_norm: [f32; 4], w: u32, h: u32) -> (u32, u32, u32, u32) {
    let x = (box_norm[0].clamp(0.0, 1.0) * w as f32).round() as i64;
    let y = (box_norm[1].clamp(0.0, 1.0) * h as f32).round() as i64;
    let bw = (box_norm[2].clamp(0.0, 1.0) * w as f32).round().max(2.0) as i64;
    let bh = (box_norm[3].clamp(0.0, 1.0) * h as f32).round().max(2.0) as i64;
    let x = x.clamp(0, (w as i64 - 2).max(0)) as u32;
    let y = y.clamp(0, (h as i64 - 2).max(0)) as u32;
    let bw = bw.min(w as i64 - x as i64).max(1) as u32;
    let bh = bh.min(h as i64 - y as i64).max(1) as u32;
    (x, y, bw, bh)
}

/// Preview version of the watermark remover. Matches the export modes:
/// Delogo (interpolate from the box border), Blur (box blur inside the box)
/// and Clone (copy the neighbouring patch over the box).
pub fn apply_watermark_preview(img: &mut RgbaImage, mode: WatermarkMode, box_norm: [f32; 4]) {
    if mode == WatermarkMode::Off {
        return;
    }
    let (w, h) = img.dimensions();
    let (x, y, bw, bh) = watermark_rect(box_norm, w, h);
    if bw < 2 || bh < 2 || w < 4 || h < 4 {
        return;
    }
    let src = img.clone();
    let get = |px: i32, py: i32| -> [f32; 3] {
        let cx = px.clamp(0, w as i32 - 1) as u32;
        let cy = py.clamp(0, h as i32 - 1) as u32;
        let p = src.get_pixel(cx, cy);
        [p[0] as f32, p[1] as f32, p[2] as f32]
    };
    match mode {
        WatermarkMode::Off => {}
        WatermarkMode::Delogo => {
            let x0 = x as i32;
            let y0 = y as i32;
            let bw_i = bw as i32;
            let bh_i = bh as i32;
            for j in 0..bh {
                let v = (j as f32 + 1.0) / (bh as f32 + 1.0);
                for i in 0..bw {
                    let u = (i as f32 + 1.0) / (bw as f32 + 1.0);
                    let l = get(x0 - 1, y0 + j as i32);
                    let r = get(x0 + bw_i, y0 + j as i32);
                    let t = get(x0 + i as i32, y0 - 1);
                    let b = get(x0 + i as i32, y0 + bh_i);
                    let mut out = [0u8; 4];
                    for c in 0..3 {
                        let hcol = l[c] + (r[c] - l[c]) * u;
                        let vcol = t[c] + (b[c] - t[c]) * v;
                        out[c] = ((hcol + vcol) * 0.5).round().clamp(0.0, 255.0) as u8;
                    }
                    out[3] = 255;
                    img.put_pixel(x + i, y + j, image::Rgba(out));
                }
            }
        }
        WatermarkMode::Blur => {
            // Blur the whole frame, then copy the blurred box. Surrounding
            // colours outside the box mix into the fill, so a solid watermark
            // does not stay white. Matches boxblur in the export.
            let radius = (bw.max(bh) as usize).clamp(8, 120);
            let mut bytes = src.as_raw().clone();
            box_blur_rgba(&mut bytes, w as usize, h as usize, radius);
            for j in 0..bh {
                let edge_y = j.min(bh - 1 - j) as i32;
                for i in 0..bw {
                    let edge_x = i.min(bw - 1 - i) as i32;
                    let edge = edge_x.min(edge_y);
                    let t = ((edge as f32 + 0.5) / 3.0).clamp(0.0, 1.0);
                    let o = (((y + j) * w + (x + i)) * 4) as usize;
                    let orig = src.get_pixel(x + i, y + j);
                    let mut out = [0u8; 4];
                    for c in 0..3 {
                        out[c] = (bytes[o + c] as f32 * t + orig[c] as f32 * (1.0 - t))
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                    out[3] = 255;
                    img.put_pixel(x + i, y + j, image::Rgba(out));
                }
            }
        }
        WatermarkMode::Clone => {
            let clone_src = clone_source_rect(x, y, bw, bh, w, h);
            if let Some((sx, sy)) = clone_src {
                for j in 0..bh {
                    for i in 0..bw {
                        let p = *src.get_pixel(sx + i, sy + j);
                        img.put_pixel(x + i, y + j, p);
                    }
                }
            } else {
                // No room next to the box: fall back to blur fill.
                apply_watermark_preview(img, WatermarkMode::Blur, box_norm);
            }
        }
    }
}

/// Pick a neighbouring patch of the same size for clone fill. Prefers above,
/// then below, left and right.
pub fn clone_source_rect(x: u32, y: u32, bw: u32, bh: u32, w: u32, h: u32) -> Option<(u32, u32)> {
    if y >= bh {
        return Some((x, y - bh));
    }
    if y + bh * 2 <= h {
        return Some((x, y + bh));
    }
    if x >= bw {
        return Some((x - bw, y));
    }
    if x + bw * 2 <= w {
        return Some((x + bw, y));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, bg: [u8; 3], fg: [u8; 3], r: u32) -> Vec<u8> {
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let o = ((y * w + x) * 4) as usize;
                let c = if x >= w / 2 - r && x < w / 2 + r && y >= h / 2 - r && y < h / 2 + r { fg } else { bg };
                buf[o] = c[0];
                buf[o + 1] = c[1];
                buf[o + 2] = c[2];
                buf[o + 3] = 255;
            }
        }
        buf
    }

    #[test]
    fn chroma_key_removes_green_and_keeps_subject() {
        let (w, h) = (64, 64);
        let mut buf = frame(w, h, [0, 177, 64], [220, 190, 170], 12);
        apply_keyer_rgba(&mut buf, w, h, KeyMode::Chroma, [0, 177, 64], 0.35, 0.15, 0.6);
        let corner = (0 * 4) as usize;
        assert_eq!(buf[corner + 3], 0, "green corner should be cut");
        let c = ((32 * w + 32) * 4) as usize;
        assert_eq!(buf[c + 3], 255, "subject should stay");
    }

    #[test]
    fn color_key_removes_blue_and_background_cutout_removes_plain_bg() {
        let (w, h) = (64, 64);
        let mut buf = frame(w, h, [45, 78, 180], [225, 200, 180], 12);
        apply_keyer_rgba(&mut buf, w, h, KeyMode::Color, [45, 78, 180], 0.3, 0.1, 0.0);
        assert_eq!(buf[3], 0);
        let c = ((32 * w + 32) * 4) as usize;
        assert_eq!(buf[c + 3], 255);

        let mut buf2 = frame(w, h, [58, 58, 58], [216, 168, 168], 12);
        apply_keyer_rgba(&mut buf2, w, h, KeyMode::Background, [0, 0, 0], 0.1, 0.2, 0.0);
        assert_eq!(buf2[3], 0, "plain border colour cut");
        let c2 = ((32 * w + 32) * 4) as usize;
        assert_eq!(buf2[c2 + 3], 255, "subject kept");
    }

    #[test]
    fn spill_suppression_reduces_green_on_edge_pixels() {
        let mut buf = vec![0u8; 4];
        // Greenish skin-tone pixel that is not close to the key chroma.
        buf[0] = 150;
        buf[1] = 200;
        buf[2] = 130;
        buf[3] = 255;
        apply_keyer_rgba(&mut buf, 1, 1, KeyMode::Chroma, [0, 177, 64], 0.1, 0.05, 1.0);
        assert_eq!(buf[3], 255);
        assert!(buf[1] <= 152, "green channel should drop to max(red, blue): {}", buf[1]);
    }

    #[test]
    fn watermark_preview_fills_box() {
        let mut img = RgbaImage::from_pixel(160, 90, image::Rgba([60, 60, 60, 255]));
        for y in 10..30 {
            for x in 120..150 {
                img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        let bx = [0.72, 0.04, 0.22, 0.30];
        let mut blur = img.clone();
        apply_watermark_preview(&mut blur, WatermarkMode::Blur, bx);
        let p = blur.get_pixel(135, 20);
        assert!(p[0] < 220, "white watermark should be blurred away: {:?}", p);
        let mut clone = img.clone();
        apply_watermark_preview(&mut clone, WatermarkMode::Clone, bx);
        let p = clone.get_pixel(135, 20);
        assert!(p[0] < 90, "clone fill should copy the grey patch above: {:?}", p);
        let mut delogo = img.clone();
        apply_watermark_preview(&mut delogo, WatermarkMode::Delogo, bx);
        let p = delogo.get_pixel(135, 20);
        assert!(p[0] < 120, "delogo preview should interpolate border: {:?}", p);
    }
}
