//! DogCut 0.3.3 video effects: 72 effects in plain math.
//!
//! Every effect is deterministic and works on one RGBA frame at a time.
//! `t` is the local clip time in seconds and `speed` scales its motion.
//! The preview and the exporter call the same `apply_effect`, so exported
//! frames match the preview. No AI model, no downloads.

use image::RgbaImage;
use std::f32::consts::PI;

pub const CATEGORIES: [&str; 12] = [
    "Trending", "Classic", "Light", "Camera", "3D", "Blur", "Mask", "Glitch", "Distortion", "Party",
    "Motion", "Edits",
];

pub struct EffectDef {
    pub id: u16,
    pub name: &'static str,
    pub cat: &'static str,
    /// Name of the speed or size control for this effect.
    pub param: &'static str,
}

macro_rules! fx {
    ($id:expr, $name:expr, $cat:expr, $param:expr) => {
        EffectDef { id: $id, name: $name, cat: $cat, param: $param }
    };
}

pub const EFFECTS: [EffectDef; 72] = [
    fx!(1, "Rose Petals", "Trending", "Speed"),
    fx!(2, "Love Hearts", "Trending", "Speed"),
    fx!(3, "Confetti", "Trending", "Speed"),
    fx!(4, "Bubbles", "Trending", "Speed"),
    fx!(5, "Snow", "Trending", "Speed"),
    fx!(6, "Rain", "Trending", "Speed"),
    fx!(7, "Sparkle", "Trending", "Speed"),
    fx!(8, "Fireflies", "Trending", "Speed"),
    fx!(9, "Sun Rays", "Light", "Speed"),
    fx!(10, "Spotlight", "Light", "Size"),
    fx!(11, "Lens Flare", "Light", "Size"),
    fx!(12, "Light Leak", "Light", "Speed"),
    fx!(13, "Prism Light", "Light", "Speed"),
    fx!(14, "Rainbow Glow", "Light", "Speed"),
    fx!(15, "Soft Glow", "Light", "Size"),
    fx!(16, "Bokeh", "Light", "Speed"),
    fx!(17, "Old Film", "Classic", "Speed"),
    fx!(18, "VHS", "Classic", "Speed"),
    fx!(19, "Film Grain", "Classic", "Size"),
    fx!(20, "Sepia Film", "Classic", "Size"),
    fx!(21, "Polaroid", "Classic", "Size"),
    fx!(22, "Retro TV", "Classic", "Speed"),
    fx!(23, "Scanlines", "Classic", "Size"),
    fx!(24, "Shake", "Camera", "Speed"),
    fx!(25, "Rotate Wobble", "Camera", "Speed"),
    fx!(26, "Zoom Pulse", "Camera", "Speed"),
    fx!(27, "Flash Flicker", "Camera", "Speed"),
    fx!(28, "Tilt Shift", "Camera", "Size"),
    fx!(29, "Dream Blur", "Camera", "Size"),
    fx!(30, "Handheld", "Camera", "Speed"),
    fx!(31, "Halftone", "Edits", "Size"),
    fx!(32, "Posterize", "Edits", "Size"),
    fx!(33, "Edge Detect", "Edits", "Size"),
    fx!(34, "Sketch", "Edits", "Size"),
    fx!(35, "Crosshatch", "Edits", "Size"),
    fx!(36, "Underwater", "Edits", "Speed"),
    fx!(37, "Heat Haze", "Edits", "Speed"),
    fx!(38, "Zoom Blur", "Blur", "Size"),
    fx!(39, "Motion Blur", "Blur", "Size"),
    fx!(40, "Radial Blur", "Blur", "Size"),
    fx!(41, "Soft Blur", "Blur", "Size"),
    fx!(42, "Streak Blur", "Blur", "Size"),
    fx!(43, "3D Tilt", "3D", "Speed"),
    fx!(44, "Cube Swing", "3D", "Speed"),
    fx!(45, "Depth Zoom", "3D", "Speed"),
    fx!(46, "Emboss 3D", "3D", "Size"),
    fx!(47, "Heart Mask", "Mask", "Size"),
    fx!(48, "Star Mask", "Mask", "Size"),
    fx!(49, "Circle Mask", "Mask", "Size"),
    fx!(50, "Vignette Mask", "Mask", "Size"),
    fx!(51, "Blinds", "Mask", "Speed"),
    fx!(52, "RGB Split", "Glitch", "Size"),
    fx!(53, "Glitch Stripes", "Glitch", "Speed"),
    fx!(54, "Digital Noise", "Glitch", "Speed"),
    fx!(55, "Datamosh Blocks", "Glitch", "Speed"),
    fx!(56, "Signal Loss", "Glitch", "Speed"),
    fx!(57, "Pixel Sort", "Glitch", "Size"),
    fx!(58, "Kaleidoscope", "Distortion", "Speed"),
    fx!(59, "Mirror", "Distortion", "Speed"),
    fx!(60, "Ripple", "Distortion", "Speed"),
    fx!(61, "Wave", "Distortion", "Speed"),
    fx!(62, "Fisheye", "Distortion", "Size"),
    fx!(63, "Twirl", "Distortion", "Speed"),
    fx!(64, "Party Lights", "Party", "Speed"),
    fx!(65, "Disco Ball", "Party", "Speed"),
    fx!(66, "Neon Pulse", "Party", "Speed"),
    fx!(67, "Fireworks", "Party", "Speed"),
    fx!(68, "Spin Zoom", "Motion", "Speed"),
    fx!(69, "Echo Trail", "Motion", "Speed"),
    fx!(70, "Slide Shake", "Motion", "Speed"),
    fx!(71, "Zoom Blur Pulse", "Motion", "Speed"),
    fx!(72, "Swing", "Motion", "Speed"),
];

pub fn effect(id: u16) -> Option<&'static EffectDef> {
    let idx = id.checked_sub(1)? as usize;
    EFFECTS.get(idx)
}

pub fn effect_name(id: u16) -> &'static str {
    effect(id).map(|e| e.name).unwrap_or("None")
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[inline]
fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(2246822519));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

#[inline]
fn fract(x: f32) -> f32 {
    x - x.floor()
}

#[inline]
fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[inline]
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    if (e1 - e0).abs() < 1e-6 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn get(img: &RgbaImage, x: u32, y: u32) -> [f32; 3] {
    let (w, h) = img.dimensions();
    let i = ((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize;
    let raw = img.as_raw();
    [raw[i] as f32, raw[i + 1] as f32, raw[i + 2] as f32]
}

/// Bilinear sample with edge clamp at normalised (u, v).
#[inline]
fn sample(img: &RgbaImage, u: f32, v: f32) -> [f32; 3] {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return [0.0; 3];
    }
    let fx = (u * w as f32 - 0.5).clamp(0.0, w as f32 - 1.0);
    let fy = (v * h as f32 - 0.5).clamp(0.0, h as f32 - 1.0);
    let ix = fx.floor() as u32;
    let iy = fy.floor() as u32;
    let ix1 = (ix + 1).min(w - 1);
    let iy1 = (iy + 1).min(h - 1);
    let tx = fx - ix as f32;
    let ty = fy - iy as f32;
    let a = get(img, ix, iy);
    let b = get(img, ix1, iy);
    let c = get(img, ix, iy1);
    let d = get(img, ix1, iy1);
    let mut o = [0.0f32; 3];
    for k in 0..3 {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bot = c[k] + (d[k] - c[k]) * tx;
        o[k] = top + (bot - top) * ty;
    }
    o
}

#[inline]
fn put(img: &mut RgbaImage, x: u32, y: u32, c: [f32; 3]) {
    let w = img.width();
    let i = ((y * w + x) * 4) as usize;
    let raw = img.as_mut();
    raw[i] = c[0].round().clamp(0.0, 255.0) as u8;
    raw[i + 1] = c[1].round().clamp(0.0, 255.0) as u8;
    raw[i + 2] = c[2].round().clamp(0.0, 255.0) as u8;
    raw[i + 3] = 255;
}

#[inline]
fn add_px(img: &mut RgbaImage, x: i32, y: i32, col: [f32; 3], a: f32) {
    if a <= 0.001 {
        return;
    }
    let (w, h) = img.dimensions();
    if x < 0 || y < 0 || x as u32 >= w || y as u32 >= h {
        return;
    }
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    let raw = img.as_mut();
    let a = a.clamp(0.0, 1.0);
    for k in 0..3 {
        raw[i + k] = (raw[i + k] as f32 + (col[k] - raw[i + k] as f32) * a).round().clamp(0.0, 255.0) as u8;
    }
}

#[inline]
fn add_light(img: &mut RgbaImage, x: i32, y: i32, col: [f32; 3], a: f32) {
    if a <= 0.001 {
        return;
    }
    let (w, h) = img.dimensions();
    if x < 0 || y < 0 || x as u32 >= w || y as u32 >= h {
        return;
    }
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    let raw = img.as_mut();
    for k in 0..3 {
        raw[i + k] = (raw[i + k] as f32 + col[k] * a).round().clamp(0.0, 255.0) as u8;
    }
}

fn disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, col: [f32; 3], a: f32) {
    if r <= 0.0 || a <= 0.001 {
        return;
    }
    let x0 = (cx - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = clamp01(r - d + 0.5);
            add_px(img, x, y, col, cov * a);
        }
    }
}

fn heart_cover(px: f32, py: f32, cx: f32, cy: f32, s: f32) -> f32 {
    let x = (px - cx) / s;
    let y = (cy - py) / s - 0.25;
    let a = x * x + y * y - 1.0;
    let f = a * a * a - x * x * y * y * y;
    clamp01(0.5 - f * s * 1.6)
}

fn heart(img: &mut RgbaImage, cx: f32, cy: f32, s: f32, col: [f32; 3], a: f32) {
    if s <= 0.0 || a <= 0.001 {
        return;
    }
    let x0 = (cx - s * 1.3).floor() as i32;
    let x1 = (cx + s * 1.3).ceil() as i32;
    let y0 = (cy - s * 1.4).floor() as i32;
    let y1 = (cy + s * 1.3).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let cov = heart_cover(x as f32 + 0.5, y as f32 + 0.5, cx, cy, s);
            add_px(img, x, y, col, cov * a);
        }
    }
}

fn star(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, col: [f32; 3], a: f32, rot: f32) {
    if r <= 0.0 || a <= 0.001 {
        return;
    }
    let x0 = (cx - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx) + rot;
            let edge = r * (0.45 + 0.55 * ((ang * 5.0).cos() * 0.5 + 0.5).powf(2.0));
            add_px(img, x, y, col, clamp01(edge - d + 0.5) * a);
        }
    }
}

/// Box blur of the RGB channels in place.
fn blur_rgb(img: &mut RgbaImage, radius: i32) {
    if radius < 1 {
        return;
    }
    let (w, h) = img.dimensions();
    let r = radius.min(48);
    let raw = img.as_raw().clone();
    let mut tmp = raw.clone();
    let win = (r * 2 + 1) as u32;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut s = [0u32; 3];
            for k in x - r..=x + r {
                let cx = k.clamp(0, w as i32 - 1) as usize;
                let i = (y as usize * w as usize + cx) * 4;
                for c in 0..3 {
                    s[c] += raw[i + c] as u32;
                }
            }
            let o = (y as usize * w as usize + x as usize) * 4;
            for c in 0..3 {
                tmp[o + c] = (s[c] / win) as u8;
            }
        }
    }
    let out = img.as_mut();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut s = [0u32; 3];
            for k in y - r..=y + r {
                let cy = k.clamp(0, h as i32 - 1) as usize;
                let i = (cy * w as usize + x as usize) * 4;
                for c in 0..3 {
                    s[c] += tmp[i + c] as u32;
                }
            }
            let o = (y as usize * w as usize + x as usize) * 4;
            for c in 0..3 {
                out[o + c] = (s[c] / win) as u8;
            }
        }
    }
}

fn warp(img: &mut RgbaImage, map: impl Fn(f32, f32) -> (f32, f32)) {
    let (w, h) = img.dimensions();
    let src = img.clone();
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let (su, sv) = map(u, v);
            put(img, x, y, sample(&src, su, sv));
        }
    }
}

fn grade(img: &mut RgbaImage, f: impl Fn([f32; 3], f32, f32) -> [f32; 3]) {
    let (w, h) = img.dimensions();
    let raw = img.as_mut();
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let i = ((y * w + x) * 4) as usize;
            let c = f([raw[i] as f32, raw[i + 1] as f32, raw[i + 2] as f32], u, v);
            raw[i] = c[0].round().clamp(0.0, 255.0) as u8;
            raw[i + 1] = c[1].round().clamp(0.0, 255.0) as u8;
            raw[i + 2] = c[2].round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Soft light blob (used by glows and leaks).
fn glow_add(img: &mut RgbaImage, fx: f32, fy: f32, r: f32, col: [f32; 3], a: f32) {
    if a <= 0.001 || r <= 0.0 {
        return;
    }
    let (w, h) = img.dimensions();
    let x0 = ((fx - r) * w as f32).max(0.0) as i32;
    let x1 = ((fx + r) * w as f32).min(w as f32) as i32;
    let y0 = ((fy - r) * h as f32).max(0.0) as i32;
    let y1 = ((fy + r) * h as f32).min(h as f32) as i32;
    for y in y0..y1 {
        let v = (y as f32 + 0.5) / h as f32;
        for x in x0..x1 {
            let u = (x as f32 + 0.5) / w as f32;
            let d = ((u - fx).powi(2) + (v - fy).powi(2)).sqrt() / r;
            if d < 1.0 {
                let g = (1.0 - d).powi(2) * a;
                add_light(img, x, y, col, g);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Apply one effect
// ---------------------------------------------------------------------------

/// Apply effect `id` to one RGBA frame at local time `t` seconds.
pub fn apply_effect(frame: &mut RgbaImage, id: u16, t: f32, intensity: f32, speed: f32) {
    let k = clamp01(intensity);
    if k <= 0.001 || id == 0 {
        return;
    }
    let tt = t * speed.clamp(0.1, 4.0);
    let (w, h) = frame.dimensions();
    if w < 2 || h < 2 {
        return;
    }
    let (wf, hf) = (w as f32, h as f32);
    match id {
        // ---------------- Trending ----------------
        1 => {
            // Rose petals drifting down.
            let n = 22;
            for i in 0..n {
                let sx = hash(i, 1, 3);
                let sp = 0.10 + hash(i, 2, 3) * 0.16;
                let u = fract(sx + (tt * 0.05) * (0.4 + hash(i, 3, 3)) + 0.04 * (tt * 1.3 + i as f32).sin());
                let v = fract(hash(i, 4, 3) + tt * sp);
                let size = hf * (0.022 + hash(i, 5, 3) * 0.018);
                let cx = u * wf;
                let cy = v * hf;
                let tone = 0.75 + hash(i, 6, 3) * 0.25;
                let col = [236.0 * tone, 70.0 * tone, 104.0 * tone];
                let ang = tt * (1.2 + hash(i, 7, 3)) + i as f32;
                let (sa, ca) = ang.sin_cos();
                let si = size as i32;
                for dyi in -si..=si {
                    for dxi in -si..=si {
                        let dx = dxi as f32;
                        let dy = dyi as f32;
                        let rx = dx * ca - dy * sa * 2.0;
                        let ry = dx * sa + dy * ca * 0.6;
                        let d = (rx * rx + ry * ry).sqrt() / size;
                        if d < 1.0 {
                            add_px(frame, (cx + dxi as f32) as i32, (cy + dyi as f32) as i32, col, clamp01(1.0 - d) * k * 0.92);
                        }
                    }
                }
            }
        }
        2 => {
            // Floating hearts rising and pulsing.
            let n = 16;
            for i in 0..n {
                let u = hash(i, 11, 5) + 0.05 * (tt * 1.7 + i as f32).sin();
                let v = 1.0 - fract(hash(i, 12, 5) + tt * (0.08 + hash(i, 13, 5) * 0.09));
                let s = hf * (0.024 + hash(i, 14, 5) * 0.022) * (0.85 + 0.15 * (tt * 4.0 + i as f32).sin());
                let pal = [[255.0, 64.0, 96.0], [255.0, 120.0, 160.0], [255.0, 40.0, 40.0], [255.0, 170.0, 190.0]];
                let col = pal[(i % 4) as usize];
                heart(frame, u * wf, v * hf, s, col, k * 0.95);
            }
        }
        3 => {
            // Confetti pieces tumbling down.
            let n = 46;
            for i in 0..n {
                let u = fract(hash(i, 21, 7) + tt * 0.06 * (hash(i, 22, 7) - 0.5) + 0.03 * (tt * 2.0 + i as f32).sin());
                let v = fract(hash(i, 23, 7) + tt * (0.18 + hash(i, 24, 7) * 0.22));
                let cw = hf * 0.014;
                let ch = cw * (1.0 + 1.4 * (tt * 5.0 + i as f32).sin().abs());
                let ang = tt * (2.0 + hash(i, 25, 7) * 3.0) * (if i % 2 == 0 { 1.0 } else { -1.0 }) + i as f32;
                let (sa, ca) = ang.sin_cos();
                let cols = [[255.0, 210.0, 60.0], [80.0, 200.0, 255.0], [255.0, 90.0, 120.0], [120.0, 230.0, 110.0], [190.0, 130.0, 255.0], [255.0, 150.0, 60.0]];
                let col = cols[(i % 6) as usize];
                let cx = u * wf;
                let cy = v * hf;
                for dy in -(ch as i32 + 1)..=(ch as i32 + 1) {
                    for dx in -(cw as i32 + 1)..=(cw as i32 + 1) {
                        let rx = (dx as f32 * ca + dy as f32 * sa).abs();
                        let ry = (-dx as f32 * sa + dy as f32 * ca).abs();
                        if rx < cw && ry < ch {
                            add_px(frame, (cx + dx as f32) as i32, (cy + dy as f32) as i32, col, k * 0.95);
                        }
                    }
                }
            }
        }
        4 => {
            // Bubbles rising with a bright rim.
            let n = 18;
            for i in 0..n {
                let u = fract(hash(i, 31, 9) + 0.03 * (tt * 1.1 + i as f32).sin());
                let v = 1.0 - fract(hash(i, 32, 9) + tt * (0.05 + hash(i, 33, 9) * 0.08));
                let r = hf * (0.025 + hash(i, 34, 9) * 0.05);
                let cx = u * wf + 0.01 * (tt * 3.0 + i as f32).sin() * r;
                let cy = v * hf;
                let x0 = (cx - r - 1.0) as i32;
                let x1 = (cx + r + 1.0) as i32;
                let y0 = (cy - r - 1.0) as i32;
                let y1 = (cy + r + 1.0) as i32;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                        let rim = clamp01(1.0 - (d - r * 0.82).abs() / (r * 0.16)) * 0.75;
                        let inside = clamp01(r - d) * 0.10;
                        let a = (rim + inside) * k;
                        if a > 0.01 {
                            add_px(frame, x, y, [200.0, 235.0, 255.0], a);
                        }
                        let hx = x as f32 + 0.5 - (cx - r * 0.35);
                        let hy = y as f32 + 0.5 - (cy - r * 0.35);
                        let hl = clamp01(1.0 - (hx * hx + hy * hy).sqrt() / (r * 0.16)) * k * 0.85;
                        if hl > 0.01 {
                            add_px(frame, x, y, [255.0, 255.0, 255.0], hl);
                        }
                    }
                }
            }
        }
        5 => {
            // Snow: soft flakes of three sizes.
            let n = 70;
            for i in 0..n {
                let u = fract(hash(i, 41, 11) + 0.025 * (tt * (0.6 + hash(i, 42, 11)) + i as f32).sin());
                let v = fract(hash(i, 43, 11) + tt * (0.04 + hash(i, 44, 11) * 0.09));
                let r = hf * (0.006 + hash(i, 45, 11) * 0.013);
                disc(frame, u * wf, v * hf, r, [250.0, 252.0, 255.0], k * (0.65 + 0.3 * hash(i, 46, 11)));
            }
        }
        6 => {
            // Rain streaks falling fast with a slight slant.
            let n = 90;
            for i in 0..n {
                let u = fract(hash(i, 51, 13) + tt * 0.12 - 0.05);
                let v = fract(hash(i, 52, 13) + tt * (0.9 + hash(i, 53, 13) * 0.8));
                let len = hf * (0.035 + hash(i, 54, 13) * 0.05);
                let x = u * wf;
                let y = v * hf;
                for s in 0..len as i32 {
                    let yy = y - s as f32;
                    let xx = x - s as f32 * 0.16;
                    add_px(frame, xx as i32, yy as i32, [200.0, 220.0, 245.0], k * 0.45 * (1.0 - s as f32 / len));
                }
            }
            grade(frame, |c, _, _| {
                let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                [c[0] * (1.0 - 0.18 * k) + l * 0.05 * k, c[1] * (1.0 - 0.10 * k) + l * 0.06 * k, c[2] + l * 0.10 * k]
            });
        }
        7 => {
            // Sparkle stars twinkling.
            let n = 28;
            for i in 0..n {
                let u = hash(i, 61, 15);
                let v = hash(i, 62, 15);
                let tw = ((tt * (2.0 + hash(i, 63, 15) * 3.0) + i as f32 * 1.7).sin() * 0.5 + 0.5).powi(2);
                let r = hf * (0.014 + hash(i, 64, 15) * 0.02) * (0.4 + tw);
                star(frame, u * wf, v * hf, r, [255.0, 250.0, 220.0], k * (0.4 + tw * 0.6), i as f32);
            }
        }
        8 => {
            // Fireflies wandering in a dark scene.
            let n = 26;
            grade(frame, |c, _, _| [c[0] * (1.0 - 0.35 * k), c[1] * (1.0 - 0.25 * k), c[2] * (1.0 - 0.15 * k)]);
            for i in 0..n {
                let u = hash(i, 71, 17) + 0.10 * (tt * (0.5 + hash(i, 72, 17)) + i as f32).sin();
                let v = hash(i, 73, 17) + 0.08 * (tt * (0.4 + hash(i, 74, 17)) + i as f32 * 2.0).cos();
                let pulse = (tt * 3.0 + i as f32).sin() * 0.35 + 0.65;
                let cx = u * wf;
                let cy = v * hf;
                let r = hf * 0.02 * pulse;
                let x0 = (cx - r * 4.0) as i32;
                let x1 = (cx + r * 4.0) as i32;
                let y0 = (cy - r * 4.0) as i32;
                let y1 = (cy + r * 4.0) as i32;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / (r * 4.0);
                        if d < 1.0 {
                            add_light(frame, x, y, [255.0, 232.0, 90.0], (1.0 - d).powi(3) * k * pulse * 1.1);
                        }
                    }
                }
            }
        }
        // ---------------- Light ----------------
        9 => {
            // Sun rays rotating from the top corner.
            let ang0 = tt * 0.6;
            grade(frame, |c, u, v| {
                let dx = u - 0.15;
                let dy = v + 0.1;
                let ang = dy.atan2(dx);
                let r = (dx * dx + dy * dy).sqrt();
                let rays = ((ang * 9.0 + ang0).sin() * 0.5 + 0.5).powf(3.0);
                let fall = clamp01(1.0 - r * 0.9);
                let g = rays * fall * k * 0.85;
                [c[0] + 255.0 * g, c[1] + 214.0 * g, c[2] + 130.0 * g]
            });
        }
        10 => {
            // Spotlight: a soft oval of light with a dark surround.
            let rad = 0.42 * speed.clamp(0.2, 3.0);
            grade(frame, |c, u, v| {
                let d = (((u - 0.5) / rad).powi(2) + ((v - 0.5) / (rad * 0.7)).powi(2)).sqrt();
                let lit = 1.0 - smooth(0.55, 1.15, d);
                let m = 1.0 - k + k * (0.18 + 0.95 * lit);
                [c[0] * m + 18.0 * lit * k, c[1] * m + 16.0 * lit * k, c[2] * m + 12.0 * lit * k]
            });
        }
        11 => {
            // Lens flare with ghost circles along the axis.
            let fxp = 0.5 + 0.28 * (tt * 0.8).sin();
            let fyp = 0.5 + 0.22 * (tt * 0.6 + 1.0).cos();
            grade(frame, |c, u, v| {
                let d = ((u - fxp).powi(2) + (v - fyp).powi(2)).sqrt();
                let core = clamp01(1.0 - d * 8.0) * k;
                let halo = (1.0 - clamp01(d * 1.8)).powi(3) * k * 0.5;
                let mut o = [
                    c[0] + 255.0 * core + 160.0 * halo,
                    c[1] + 240.0 * core + 130.0 * halo,
                    c[2] + 200.0 * core + 120.0 * halo,
                ];
                // Ghosts on the opposite side of the centre.
                for (g, cr, cg, cb) in [(0.9f32, 80.0, 200.0, 255.0), (1.35, 255.0, 120.0, 200.0), (1.7, 255.0, 210.0, 90.0)] {
                    let gx = 0.5 - (fxp - 0.5) * g;
                    let gy = 0.5 - (fyp - 0.5) * g;
                    let gr = 0.05 / speed.clamp(0.5, 2.0);
                    let gd = ((u - gx).powi(2) + (v - gy).powi(2)).sqrt() / gr;
                    let ga = clamp01(1.0 - gd) * k * 0.35;
                    o[0] += cr * ga;
                    o[1] += cg * ga;
                    o[2] += cb * ga;
                }
                o
            });
        }
        12 => {
            // Warm light leak sweeping across the frame.
            let lead = fract(tt * 0.12);
            grade(frame, |c, u, v| {
                let d = ((u - (0.2 + lead * 0.8)).powi(2) * 1.4 + (v - 0.35).powi(2)).sqrt();
                let g = clamp01(1.0 - d * 1.7).powi(2) * k;
                [c[0] + 255.0 * g * 0.9, c[1] + 130.0 * g * 0.65, c[2] + 50.0 * g * 0.35]
            });
        }
        13 => {
            // Prism: three colour bands sliding over the picture.
            let ph = tt * 0.5;
            grade(frame, |c, u, v| {
                let b = fract((u + v) * 1.2 + ph);
                let r = smooth(0.0, 0.25, b) * smooth(0.75, 1.0, 1.0 - b) * 0.0 + clamp01(1.0 - (b - 0.2).abs() * 5.0);
                let g = clamp01(1.0 - (b - 0.5).abs() * 5.0);
                let bl = clamp01(1.0 - (b - 0.8).abs() * 5.0);
                [c[0] + 120.0 * r * r * k, c[1] + 120.0 * g * g * k, c[2] + 140.0 * bl * bl * k]
            });
        }
        14 => {
            // Rainbow glow around the bright parts.
            let src = frame.clone();
            let mut blurred = frame.clone();
            blur_rgb(&mut blurred, (hf * 0.03).max(2.0) as i32);
            let (_, _) = (wf, hf);
            let _ = &src;
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let c = get(frame, x, y);
                    let b = get(&blurred, x, y);
                    let l = (0.3 * b[0] + 0.59 * b[1] + 0.11 * b[2]) / 255.0;
                    let ang = (u + v) * 2.0 + tt * 0.4;
                    let hue = (ang.fract() * 6.0).floor() as i32;
                    let col = match hue {
                        0 => [255.0, 60.0, 60.0],
                        1 => [255.0, 180.0, 40.0],
                        2 => [240.0, 255.0, 60.0],
                        3 => [70.0, 230.0, 120.0],
                        4 => [70.0, 170.0, 255.0],
                        _ => [180.0, 90.0, 255.0],
                    };
                    let g = l * l * k * 1.3;
                    put(frame, x, y, [c[0] + col[0] * g, c[1] + col[1] * g, c[2] + col[2] * g]);
                }
            }
        }
        15 => {
            // Soft glow (bloom) of the bright areas.
            let mut blurred = frame.clone();
            blur_rgb(&mut blurred, ((hf * 0.022) * speed.clamp(0.3, 3.0)).max(2.0) as i32);
            for y in 0..h {
                for x in 0..w {
                    let c = get(frame, x, y);
                    let b = get(&blurred, x, y);
                    let l = clamp01((0.3 * b[0] + 0.59 * b[1] + 0.11 * b[2]) / 255.0 * 1.4);
                    let g = l * k * 0.9;
                    let o = [
                        c[0] + (255.0 - c[0]) * g * 0.75 * (b[0] / 255.0 + 0.25),
                        c[1] + (255.0 - c[1]) * g * 0.75 * (b[1] / 255.0 + 0.25),
                        c[2] + (255.0 - c[2]) * g * 0.75 * (b[2] / 255.0 + 0.25),
                    ];
                    put(frame, x, y, o);
                }
            }
        }
        16 => {
            // Bokeh light discs drifting.
            let n = 20;
            for i in 0..n {
                let u = fract(hash(i, 81, 19) + 0.04 * (tt * (0.5 + hash(i, 82, 19)) + i as f32).sin());
                let v = fract(hash(i, 83, 19) + 0.03 * (tt * 0.5 + i as f32).cos());
                let r = hf * (0.04 + hash(i, 84, 19) * 0.07);
                let pal = [[255.0, 200.0, 120.0], [120.0, 200.0, 255.0], [255.0, 140.0, 200.0], [180.0, 255.0, 190.0]];
                let col = pal[(i % 4) as usize];
                let cx = u * wf;
                let cy = v * hf;
                let x0 = (cx - r) as i32;
                let x1 = (cx + r) as i32;
                let y0 = (cy - r) as i32;
                let y1 = (cy + r) as i32;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / r;
                        if d < 1.0 {
                            let rim = smooth(0.7, 0.95, d) * (1.0 - smooth(0.95, 1.0, d));
                            add_light(frame, x, y, col, (0.12 + rim * 0.5) * k);
                        }
                    }
                }
            }
        }
        // ---------------- Classic ----------------
        17 => {
            // Old film: sepia, grain, flicker, scratches and a dust speck.
            let flick = 1.0 - 0.10 * k * ((tt * 13.0).sin() * 0.5 + 0.5);
            let frame_no = (tt * 24.0) as u32;
            grade(frame, |c, u, v| {
                let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                let sr = l * 1.12 + 18.0;
                let sg = l * 0.98 + 8.0;
                let sb = l * 0.74;
                let n = (hash((u * wf) as u32, (v * hf) as u32, 101 + frame_no) - 0.5) * 46.0 * k;
                let sep = [sr * flick + n, sg * flick + n, sb * flick + n];
                let vig = 1.0 - k * 0.55 * smooth(0.35, 0.85, ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() / std::f32::consts::FRAC_1_SQRT_2);
                [c[0] + (sep[0] - c[0]) * k, (c[1] + (sep[1] - c[1]) * k) * vig, (c[2] + (sep[2] - c[2]) * k) * vig]
            });
            // Vertical scratches.
            for s in 0..4 {
                let sx = (fract(hash(s, frame_no / 3, 103)) * wf) as i32;
                if hash(s, frame_no, 104) > 0.45 {
                    for y in 0..h {
                        if hash(s, y / 6 + frame_no, 105) > 0.35 {
                            add_light(frame, sx, y as i32, [235.0, 225.0, 200.0], k * 0.35);
                        }
                    }
                }
            }
            // Dust specks.
            for d in 0..5 {
                if hash(d, frame_no, 106) > 0.55 {
                    let dx = hash(d, frame_no, 107) * wf;
                    let dy = hash(d, frame_no, 108) * hf;
                    disc(frame, dx, dy, hf * 0.006, [30.0, 24.0, 16.0], k * 0.7);
                }
            }
        }
        18 => {
            // VHS: chroma bleed, tracking band, scanlines and noise.
            let src = frame.clone();
            let band_y = fract(tt * 0.35) * hf;
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                let track = clamp01(1.0 - (y as f32 - band_y).abs() / (hf * 0.05));
                let jitter = (hash(0, (y as f32 / 3.0) as u32, 111 + (tt * 30.0) as u32) - 0.5) * 0.015 * k * (0.4 + track * 3.0);
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let r = sample(&src, u + jitter + 0.006 * k, v);
                    let g = sample(&src, u + jitter, v);
                    let b = sample(&src, u + jitter - 0.010 * k, v);
                    let noise = (hash(x, y, 113 + (tt * 30.0) as u32) - 0.5) * 60.0 * k * (0.25 + track);
                    let scan = 1.0 - 0.16 * k * ((y as f32 * PI / 2.0).sin() * 0.5 + 0.5);
                    let c = [
                        (r[0] * (1.0 - 0.15 * k) + noise + track * 90.0 * k) * scan,
                        (g[1] * (1.0 - 0.10 * k) + noise + track * 90.0 * k) * scan,
                        (b[2] * (1.0 - 0.08 * k) + noise + track * 110.0 * k) * scan,
                    ];
                    put(frame, x, y, c);
                }
            }
        }
        19 => {
            // Film grain.
            let seed = 121 + (tt * 24.0) as u32;
            let sz = speed.clamp(0.3, 3.0);
            grade(frame, |c, u, v| {
                let gx = (u * wf / sz.max(1.0)) as u32;
                let gy = (v * hf / sz.max(1.0)) as u32;
                let n = (hash(gx, gy, seed) - 0.5) * 110.0 * k;
                [c[0] + n, c[1] + n, c[2] + n]
            });
        }
        20 => {
            // Sepia film with a soft vignette.
            let lift = 1.0 - speed.clamp(0.2, 3.0) * 0.12;
            grade(frame, |c, u, v| {
                let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                let s = [l * 1.18 + 22.0, l * 1.02 + 10.0, l * 0.76];
                let vig = 1.0 - k * 0.5 * smooth(0.3, 0.85, ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() / std::f32::consts::FRAC_1_SQRT_2);
                [c[0] + (s[0] - c[0]) * k, (c[1] + (s[1] - c[1]) * k) * vig, (c[2] + (s[2] - c[2]) * k) * vig]
            });
            let _ = lift;
        }
        21 => {
            // Polaroid: warm fade, soft border and rounded corner shade.
            let bd = 0.055 * speed.clamp(0.5, 2.5);
            grade(frame, |c, u, v| {
                let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                let w = [l * 1.05 + 26.0, l * 1.0 + 22.0, l * 0.89 + 18.0];
                let mut o = [c[0] + (w[0] - c[0]) * k * 0.85, c[1] + (w[1] - c[1]) * k * 0.85, c[2] + (w[2] - c[2]) * k * 0.85];
                let edge = u.min(1.0 - u).min(v.min(1.0 - v) * 1.3);
                let border = 1.0 - smooth(bd * 0.7, bd, edge);
                let b = border * k;
                o = [o[0] + (244.0 - o[0]) * b, o[1] + (240.0 - o[1]) * b, o[2] + (228.0 - o[2]) * b];
                o
            });
        }
        22 => {
            // Retro TV: RGB phosphor triads, curvature and a rolling bar.
            let src = frame.clone();
            let bar = fract(tt * 0.25);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    // Barrel curve.
                    let dx = (u - 0.5) * 2.0;
                    let dy = (v - 0.5) * 2.0;
                    let r2 = dx * dx + dy * dy;
                    let f = 1.0 + 0.10 * k * r2;
                    let su = 0.5 + (u - 0.5) / f;
                    let sv = 0.5 + (v - 0.5) / f;
                    // Phosphor mask.
                    let ph = (x % 3) as u8;
                    let mut c = sample(&src, su, sv);
                    c[0] *= if ph == 0 { 1.0 } else { 1.0 - 0.35 * k };
                    c[1] *= if ph == 1 { 1.0 } else { 1.0 - 0.35 * k };
                    c[2] *= if ph == 2 { 1.0 } else { 1.0 - 0.35 * k };
                    let roll = 1.0 + 0.28 * k * (1.0 - (fract(v - bar) * 6.0).min(1.0));
                    let scan = 1.0 - 0.20 * k * (y % 2) as f32;
                    let vig = 1.0 - 0.45 * k * smooth(0.6, 1.3, r2.sqrt());
                    put(frame, x, y, [c[0] * roll * scan * vig, c[1] * roll * scan * vig, c[2] * roll * scan * vig]);
                }
            }
        }
        23 => {
            // Scanlines with a soft horizontal darkening.
            let gap = speed.clamp(0.3, 3.0);
            grade(frame, |c, u, v| {
                let line = ((v * hf * gap) as i32 % 2 == 0) as u32 as f32;
                let m = 1.0 - k * 0.42 * line;
                let _ = u;
                [c[0] * m, c[1] * m, c[2] * m]
            });
        }
        // ---------------- Camera ----------------
        24 => {
            // Shake: whole picture jitters.
            let amp = 0.022 * k;
            let ox = ((tt * 47.0).sin() * 0.6 + (tt * 71.0).cos() * 0.4) * amp;
            let oy = ((tt * 59.0).cos() * 0.6 + (tt * 83.0).sin() * 0.4) * amp;
            warp(frame, |u, v| (u + ox, v + oy));
        }
        25 => {
            // Rotate wobble around the centre.
            let ang = ((tt * 3.5).sin() * 6.0 + (tt * 7.3).sin() * 2.0) * k;
            let r = ang.to_radians();
            let (s, c) = r.sin_cos();
            warp(frame, |u, v| {
                let dx = (u - 0.5) * 1.12;
                let dy = (v - 0.5) * 1.12;
                (0.5 + dx * c - dy * s, 0.5 + dx * s + dy * c)
            });
        }
        26 => {
            // Zoom pulse in and out.
            let z = 1.0 + 0.16 * k * (tt * 3.0).sin().abs();
            warp(frame, |u, v| (0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z));
        }
        27 => {
            // Flash flicker: brightness and white flashes.
            let pulse = ((tt * 9.0).sin() * 0.5 + 0.5).powi(3);
            let kk = k * pulse;
            grade(frame, |c, _, _| [c[0] + (255.0 - c[0]) * kk * 0.75, c[1] + (255.0 - c[1]) * kk * 0.75, c[2] + (255.0 - c[2]) * kk * 0.75]);
        }
        28 => {
            // Tilt shift: top and bottom bands are blurred.
            let mut blurred = frame.clone();
            let band = (hf * 0.22).max(2.0) * speed.clamp(0.3, 3.0);
            blur_rgb(&mut blurred, (band * 0.25) as i32);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                let d = (v - 0.5).abs() * 2.0;
                let m = smooth(0.45, 1.0, d) * k;
                for x in 0..w {
                    let a = get(frame, x, y);
                    let b = get(&blurred, x, y);
                    put(frame, x, y, [a[0] + (b[0] - a[0]) * m, a[1] + (b[1] - a[1]) * m, a[2] + (b[2] - a[2]) * m]);
                }
            }
        }
        29 => {
            // Dream blur: soft focus with a warm haze.
            let r = ((hf * 0.018) * speed.clamp(0.3, 3.0)).max(2.0) as i32;
            let orig = frame.clone();
            blur_rgb(frame, r);
            for y in 0..h {
                for x in 0..w {
                    let a = get(&orig, x, y);
                    let b = get(frame, x, y);
                    let o = [
                        a[0] + (b[0] - a[0]) * k + 20.0 * k,
                        a[1] + (b[1] - a[1]) * k + 12.0 * k,
                        a[2] + (b[2] - a[2]) * k + 24.0 * k,
                    ];
                    put(frame, x, y, o);
                }
            }
        }
        30 => {
            // Handheld drift with a touch of rotation.
            let ox = (tt * 0.9).sin() * 0.018 * k + (tt * 2.3).sin() * 0.006 * k;
            let oy = (tt * 0.7 + 1.0).cos() * 0.012 * k + (tt * 1.9).sin() * 0.005 * k;
            let ang = (tt * 0.8).sin() * 2.2 * k * PI / 180.0;
            let (s, c) = ang.sin_cos();
            warp(frame, |u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                (0.5 + dx * c - dy * s + ox, 0.5 + dx * s + dy * c + oy)
            });
        }
        // ---------------- Edits ----------------
        31 => {
            // Halftone dots.
            let cells = (18.0 / speed.clamp(0.3, 3.0)).max(4.0);
            grade(frame, |c, u, v| {
                let cx = (u * cells).floor();
                let cy = (v * cells).floor();
                let fx = u * cells - cx - 0.5;
                let fy = v * cells - cy - 0.5;
                let l = (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / 255.0;
                let r = (1.0 - l).sqrt() * 0.62;
                let d = (fx * fx + fy * fy).sqrt();
                let dot = if d < r { 1.0 } else { 0.0 };
                // Sample tone from the cell colour, then print dark dots.
                let cell_l = l;
                let ink = (1.0 - cell_l) * 255.0;
                
                [
                    (c[0] * (1.0 - 0.85 * k)) + if dot > 0.5 { -ink * k * 0.85 } else { ink * k * 0.35 },
                    (c[1] * (1.0 - 0.85 * k)) + if dot > 0.5 { -ink * k * 0.85 } else { ink * k * 0.35 },
                    (c[2] * (1.0 - 0.85 * k)) + if dot > 0.5 { -ink * k * 0.85 } else { ink * k * 0.35 },
                ]
            });
        }
        32 => {
            // Posterize levels.
            let levels = (10.0 / speed.clamp(0.3, 3.0)).clamp(2.0, 10.0);
            grade(frame, |c, _, _| {
                let q = |v: f32| (v / 255.0 * levels).floor() / (levels - 1.0) * 255.0;
                [c[0] + (q(c[0]) - c[0]) * k, c[1] + (q(c[1]) - c[1]) * k, c[2] + (q(c[2]) - c[2]) * k]
            });
        }
        33 => {
            // Edge detect on luma.
            let src = frame.clone();
            let thr = 1.0 + speed.clamp(0.3, 3.0) * 0.5;
            for y in 0..h {
                for x in 0..w {
                    let l = |xx: u32, yy: u32| {
                        let c = get(&src, xx.min(w - 1), yy.min(h - 1));
                        0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
                    };
                    let xl = x.saturating_sub(1);
                    let yt = y.saturating_sub(1);
                    let xr = (x + 1).min(w - 1);
                    let yb = (y + 1).min(h - 1);
                    let gx = -l(xl, yt) - 2.0 * l(xl, y) - l(xl, yb) + l(xr, yt) + 2.0 * l(xr, y) + l(xr, yb);
                    let gy = -l(xl, yt) - 2.0 * l(x, yt) - l(xr, yt) + l(xl, yb) + 2.0 * l(x, yb) + l(xr, yb);
                    let e = ((gx * gx + gy * gy).sqrt() * thr).clamp(0.0, 255.0);
                    let c = get(&src, x, y);
                    put(frame, x, y, [c[0] + (e - c[0]) * k, c[1] + (e - c[1]) * k, c[2] + (e - c[2]) * k]);
                }
            }
        }
        34 => {
            // Sketch: inverted edge lines on a light paper tone.
            let src = frame.clone();
            let strength = speed.clamp(0.3, 3.0);
            for y in 0..h {
                for x in 0..w {
                    let l = |xx: u32, yy: u32| {
                        let c = get(&src, xx.min(w - 1), yy.min(h - 1));
                        0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
                    };
                    let xl = x.saturating_sub(1);
                    let yt = y.saturating_sub(1);
                    let xr = (x + 1).min(w - 1);
                    let yb = (y + 1).min(h - 1);
                    let gx = -l(xl, yt) - 2.0 * l(xl, y) - l(xl, yb) + l(xr, yt) + 2.0 * l(xr, y) + l(xr, yb);
                    let gy = -l(xl, yt) - 2.0 * l(x, yt) - l(xr, yt) + l(xl, yb) + 2.0 * l(x, yb) + l(xr, yb);
                    let e = ((gx * gx + gy * gy).sqrt() * 0.9 * strength).clamp(0.0, 255.0);
                    let paper = (238.0 - e).clamp(0.0, 255.0);
                    let c = get(&src, x, y);
                    put(frame, x, y, [(c[0] + (paper - c[0]) * k) * 1.0, c[1] + (paper - c[1]) * k, c[2] + (paper - c[2]) * k]);
                }
            }
        }
        35 => {
            // Crosshatch: diagonal line shading by brightness.
            let spacing = (5.0 * speed.clamp(0.4, 2.5)).max(2.0);
            grade(frame, |c, u, v| {
                let l = (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / 255.0;
                let x = u * wf;
                let y = v * hf;
                let d1 = ((x + y) / spacing).fract();
                let d2 = ((x - y) / spacing).fract();
                let line1: f32 = if d1 < 0.28 { 1.0 } else { 0.0 };
                let line2: f32 = if d2 < 0.22 { 1.0 } else { 0.0 };
                let dark = if l < 0.35 { 1.0 } else if l < 0.65 { line1.max(line2) } else if l < 0.85 { line1 * line2 } else { 0.0 };
                let target = 245.0 - dark * 200.0;
                let lum = c[0] + (target - c[0]) * k;
                [c[0] + (lum - c[0]) * k.max(0.6), c[1] + (lum - c[1]) * k.max(0.6), c[2] + (lum - c[2]) * k.max(0.6)]
            });
        }
        36 => {
            // Underwater: blue-green grade, gentle sway and caustic light.
            warp(frame, |u, v| {
                (u + 0.012 * k * (v * 18.0 + tt * 2.0).sin(), v + 0.006 * k * (u * 12.0 + tt * 1.5).cos())
            });
            grade(frame, |c, u, v| {
                let caust = ((u * 22.0 + tt * 1.2).sin() * (v * 17.0 - tt * 0.9).sin()).abs().powf(2.0);
                
                [
                    c[0] * (1.0 - 0.42 * k) + caust * 70.0 * k,
                    c[1] * (1.0 - 0.10 * k) + caust * 95.0 * k,
                    c[2] * (1.0 + 0.05 * k) + caust * 80.0 * k,
                ]
            });
        }
        37 => {
            // Heat haze: vertical shimmer.
            warp(frame, |u, v| (u + 0.012 * k * (v * 30.0 + tt * 5.0).sin(), v + 0.004 * k * (u * 20.0 + tt * 3.0).cos()));
        }
        // ---------------- Blur ----------------
        38 => {
            // Zoom blur: radial taps from the centre.
            let src = frame.clone();
            let amt = 0.22 * k * speed.clamp(0.3, 3.0);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let mut acc = [0.0f32; 3];
                    for s in 0..9 {
                        let z = 1.0 + amt * (s as f32 / 8.0 - 0.5);
                        let c = sample(&src, 0.5 + (u - 0.5) * z, 0.5 + (v - 0.5) * z);
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                    }
                    put(frame, x, y, [acc[0] / 9.0, acc[1] / 9.0, acc[2] / 9.0]);
                }
            }
        }
        39 => {
            // Horizontal motion blur.
            let src = frame.clone();
            let amt = 0.07 * k * speed.clamp(0.3, 3.0);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let mut acc = [0.0f32; 3];
                    for s in 0..9 {
                        let du = amt * (s as f32 / 8.0 - 0.5);
                        let c = sample(&src, u + du, v);
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                    }
                    put(frame, x, y, [acc[0] / 9.0, acc[1] / 9.0, acc[2] / 9.0]);
                }
            }
        }
        40 => {
            // Radial spin blur about the centre.
            let src = frame.clone();
            let amt = 0.09 * k * speed.clamp(0.3, 3.0);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let mut acc = [0.0f32; 3];
                    for s in 0..9 {
                        let a = amt * (s as f32 / 8.0 - 0.5) * 2.0;
                        let (sa, ca) = a.sin_cos();
                        let dx = u - 0.5;
                        let dy = v - 0.5;
                        let c = sample(&src, 0.5 + dx * ca - dy * sa, 0.5 + dx * sa + dy * ca);
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                    }
                    put(frame, x, y, [acc[0] / 9.0, acc[1] / 9.0, acc[2] / 9.0]);
                }
            }
        }
        41 => {
            // Soft blur.
            let r = (hf * 0.012 * k * speed.clamp(0.3, 3.0)).max(1.0) as i32;
            blur_rgb(frame, r);
        }
        42 => {
            // Streak blur: long horizontal smears on bright parts.
            let src = frame.clone();
            let len = (wf * 0.10 * k * speed.clamp(0.3, 3.0)).max(2.0);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let c = get(&src, x, y);
                    let l = (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / 255.0;
                    let n = 7;
                    let mut acc = [0.0f32; 3];
                    let base = sample(&src, u, v);
                    for s in 0..n {
                        let kk = s as f32 / (n - 1) as f32;
                        let sx = sample(&src, u - kk * len / wf, v);
                        let wgt = (1.0 - kk) * l;
                        acc[0] += sx[0] * wgt;
                        acc[1] += sx[1] * wgt;
                        acc[2] += sx[2] * wgt;
                    }
                    let norm = 0.55 + 0.45 * l;
                    put(frame, x, y, [
                        base[0] + (acc[0] / (n as f32) * 2.2 * l - base[0] * 0.4) * k + (acc[0] / n as f32) * k * 0.5,
                        base[1] + (acc[1] / (n as f32) * 2.2 * l - base[1] * 0.4) * k + (acc[1] / n as f32) * k * 0.5,
                        base[2] + (acc[2] / (n as f32) * 2.2 * l - base[2] * 0.4) * k + (acc[2] / n as f32) * k * 0.5,
                    ]);
                    let _ = norm;
                }
            }
        }
        // ---------------- 3D ----------------
        43 => {
            // 3D tilt: picture leans on a rotating vertical axis with shading.
            let ang = ((tt * 1.4).sin() * 28.0 * k).to_radians();
            let (s, c) = ang.sin_cos();
            let src = frame.clone();
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let dx = u - 0.5;
                    // Perspective: nearer side grows.
                    let z = 1.0 + dx * s * 0.9;
                    let su = 0.5 + (dx * c) / z.max(0.2);
                    let sv = 0.5 + (v - 0.5) / z.max(0.2);
                    if su < 0.0 || su > 1.0 || sv < 0.0 || sv > 1.0 {
                        put(frame, x, y, [0.0, 0.0, 0.0]);
                    } else {
                        let cc = sample(&src, su, sv);
                        let shade = 0.62 + 0.38 * (0.5 + dx * s);
                        put(frame, x, y, [cc[0] * shade, cc[1] * shade, cc[2] * shade]);
                    }
                }
            }
        }
        44 => {
            // Cube swing: horizontal squeeze with two shaded faces.
            let ang = (tt * 1.6).sin() * 0.9 * k;
            let (s, c) = ang.sin_cos();
            let src = frame.clone();
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let dx = u - 0.5;
                    let breathe = 1.0 + (tt * 1.6).sin() * 0.06 * k;
                    let su = 0.5 + dx * breathe / c.max(0.35) * 0.85;
                    let sv = 0.5 + (v - 0.5) * breathe;
                    let mut cc = if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
                        sample(&src, su, sv)
                    } else {
                        [14.0, 14.0, 18.0]
                    };
                    let shade = 0.55 + 0.45 * c + 0.25 * dx * s;
                    cc = [cc[0] * shade, cc[1] * shade, cc[2] * shade];
                    put(frame, x, y, cc);
                }
            }
        }
        45 => {
            // Depth zoom: the picture pushes toward the viewer and back with edge shade.
            let z = 1.0 + 0.28 * k * (tt * 1.5).sin().abs();
            let src = frame.clone();
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let cc = sample(&src, 0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z);
                    let edge = 1.0 - 0.45 * k * smooth(0.55, 1.05, ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0);
                    put(frame, x, y, [cc[0] * edge, cc[1] * edge, cc[2] * edge]);
                }
            }
        }
        46 => {
            // Emboss 3D: grey relief from luma differences.
            let src = frame.clone();
            let depth = 1.0 + speed.clamp(0.3, 3.0);
            let d = depth as u32;
            for y in 0..h {
                for x in 0..w {
                    let l = |xx: u32, yy: u32| {
                        let cc = get(&src, xx.min(w - 1), yy.min(h - 1));
                        0.3 * cc[0] + 0.59 * cc[1] + 0.11 * cc[2]
                    };
                    let g = 128.0 + (l(x, y) - l(x.saturating_sub(d), y.saturating_sub(d))) * 2.0;
                    let c = get(&src, x, y);
                    put(frame, x, y, [c[0] + (g - c[0]) * k, c[1] + (g - c[1]) * k, c[2] + (g - c[2]) * k]);
                }
            }
        }
        // ---------------- Mask ----------------
        47 => {
            // Heart mask: outside the heart fades to black.
            let s = 0.78 / speed.clamp(0.5, 2.5);
            grade(frame, |c, u, v| {
                let x = (u - 0.5) * 2.4 / s;
                let y = (0.5 - v) * 2.4 / s + 0.35;
                let a = x * x + y * y - 1.0;
                let f = a * a * a - x * x * y * y * y;
                let inside = if f <= 0.0 { 1.0 } else { 0.0 };
                let edge = clamp01(1.0 - f.abs() * 6.0 * s);
                let m = inside * (0.75 + 0.25 * edge);
                let mm = 1.0 - k * (1.0 - m);
                [c[0] * mm, c[1] * mm, c[2] * mm]
            });
        }
        48 => {
            // Star mask: star-shaped window.
            let rmax = 0.72 / speed.clamp(0.5, 2.5);
            grade(frame, |c, u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt() * 2.0;
                let ang = dy.atan2(dx);
                let edge = rmax * (0.42 + 0.58 * ((ang * 5.0).cos() * 0.5 + 0.5).powf(2.0));
                let m = 1.0 - smooth(edge * 0.9, edge * 1.02, r);
                let mm = 1.0 - k * (1.0 - m);
                [c[0] * mm, c[1] * mm, c[2] * mm]
            });
        }
        49 => {
            // Circle mask.
            let rmax = 0.42 / speed.clamp(0.5, 2.5) * 0.6;
            grade(frame, |c, u, v| {
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                let m = 1.0 - smooth(rmax * 0.92, rmax * 1.03, r);
                let mm = 1.0 - k * (1.0 - m);
                [c[0] * mm, c[1] * mm, c[2] * mm]
            });
        }
        50 => {
            // Vignette mask.
            let strength = speed.clamp(0.3, 3.0);
            grade(frame, |c, u, v| {
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() / std::f32::consts::FRAC_1_SQRT_2;
                let m = 1.0 - smooth(0.55 / strength.max(0.5), 0.95, r);
                let mm = 1.0 - k * (1.0 - m);
                [c[0] * mm, c[1] * mm, c[2] * mm]
            });
        }
        51 => {
            // Blinds: slats closing and opening.
            let open = 0.5 + 0.5 * (tt * 2.0).sin();
            let slats = 10.0f32;
            grade(frame, |c, _, v| {
                let local = (v * slats).fract();
                let lip = open.max(0.08) * speed.clamp(0.4, 2.0).min(1.0);
                let m = if local < lip { 1.0 } else { 0.0 };
                let mm = 1.0 - k * (1.0 - m);
                [c[0] * mm, c[1] * mm, c[2] * mm]
            });
        }
        // ---------------- Glitch ----------------
        52 => {
            // RGB split.
            let src = frame.clone();
            let d = (wf * 0.018 * k * speed.clamp(0.3, 3.0)).max(0.5);
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let r = sample(&src, u - d / wf, v);
                    let g = get(&src, x, y);
                    let b = sample(&src, u + d / wf, v);
                    put(frame, x, y, [r[0], g[1], b[2]]);
                }
            }
        }
        53 => {
            // Glitch stripes: random horizontal slices shift sideways.
            let src = frame.clone();
            let seed = (tt * 12.0) as u32;
            let slices = 16;
            for y in 0..h {
                let band = (y as f32 / hf * slices as f32) as u32;
                let shift = if hash(band, seed, 131) > 0.55 {
                    (hash(band, seed, 132) - 0.5) * 0.30 * k
                } else {
                    0.0
                };
                let invert = hash(band, seed, 133) > 0.85;
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let mut c = sample(&src, u + shift, v);
                    if invert {
                        c = [255.0 - c[0], 255.0 - c[1], 255.0 - c[2]];
                    }
                    let c2 = get(&src, x, y);
                    put(frame, x, y, [c2[0] + (c[0] - c2[0]) * k, c2[1] + (c[1] - c2[1]) * k, c2[2] + (c[2] - c2[2]) * k]);
                }
            }
        }
        54 => {
            // Digital noise.
            let seed = 141 + (tt * 30.0) as u32;
            grade(frame, |c, u, v| {
                let n = (hash((u * wf) as u32 / 2, (v * hf) as u32 / 2, seed) - 0.5) * 180.0 * k;
                let m = if hash((u * wf) as u32, (v * hf) as u32, seed + 7) > 0.985 { 1.0 } else { 0.0 };
                [c[0] + n + m * 90.0 * k, c[1] + n + m * 90.0 * k, c[2] + n + m * 90.0 * k]
            });
        }
        55 => {
            // Datamosh: blocky blocks copied from elsewhere.
            let src = frame.clone();
            let bs = 16u32;
            let seed = (tt * 6.0) as u32;
            let bw = w.div_ceil(bs);
            let bh = h.div_ceil(bs);
            for by in 0..bh {
                for bx in 0..bw {
                    if hash(bx, by, seed + 151) > 0.72 {
                        let sx = (hash(bx, by, seed + 152) * (bw.saturating_sub(1)) as f32) as u32;
                        let sy = (hash(bx, by, seed + 153) * (bh.saturating_sub(1)) as f32) as u32;
                        for yy in 0..bs {
                            for xx in 0..bs {
                                let x = bx * bs + xx;
                                let y = by * bs + yy;
                                if x >= w || y >= h {
                                    continue;
                                }
                                let fx = (sx * bs + xx).min(w - 1);
                                let fy = (sy * bs + yy).min(h - 1);
                                let a = get(&src, x, y);
                                let b = get(&src, fx, fy);
                                put(frame, x, y, [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]);
                            }
                        }
                    }
                }
            }
        }
        56 => {
            // Signal loss: heavy static with rolling bars and a dropped band.
            let src = frame.clone();
            let seed = (tt * 24.0) as u32;
            let drop = fract(tt * 0.4) * hf;
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                let in_drop = (y as f32 - drop).abs() < hf * 0.04;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let base = get(&src, x, y);
                    let n = hash(x, y, seed) * 255.0;
                    let bar = if (v * 40.0 + tt * 3.0).sin() > 0.7 { 60.0 } else { 0.0 };
                    let target = if in_drop { [(n + bar).min(255.0), n * 0.9, n * 0.8] } else { [n, n, n] };
                    put(frame, x, y, [base[0] + (target[0] - base[0]) * k, base[1] + (target[1] - base[1]) * k, base[2] + (target[2] - base[2]) * k]);
                    let _ = u;
                }
            }
        }
        57 => {
            // Pixel sort: bright streaks pulled along rows.
            let src = frame.clone();
            let run = ((wf * 0.25) * (1.0 / speed.clamp(0.4, 2.5))) as usize;
            for y in 0..h {
                for x in 0..w {
                    let c = get(&src, x, y);
                    let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                    if l > 140.0 && run > 1 {
                        let start = (x as usize).saturating_sub(run / 2);
                        let mut best = c;
                        let mut bl = l;
                        for s in start..(x as usize).min(w as usize - 1) {
                            let cc = get(&src, s as u32, y);
                            let ll = 0.3 * cc[0] + 0.59 * cc[1] + 0.11 * cc[2];
                            if ll > bl {
                                bl = ll;
                                best = cc;
                            }
                        }
                        put(frame, x, y, [c[0] + (best[0] - c[0]) * k, c[1] + (best[1] - c[1]) * k, c[2] + (best[2] - c[2]) * k]);
                    }
                }
            }
        }
        // ---------------- Distortion ----------------
        58 => {
            // Kaleidoscope: mirrored wedges around the centre.
            let src = frame.clone();
            let segs = (6.0 + (tt * 0.5).sin() * 2.0).round().max(3.0) * speed.clamp(0.5, 2.0).round().max(1.0);
            let n = segs.max(3.0);
            let sx = wf / hf;
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf * 2.0 - 1.0;
                for x in 0..w {
                    let u = ((x as f32 + 0.5) / wf * 2.0 - 1.0) * sx;
                    let r = (u * u + v * v).sqrt();
                    let ang = v.atan2(u) + tt * 0.3;
                    let a = (ang.rem_euclid(2.0 * PI / n) - PI / n).abs();
                    let kx = (r * a.cos() / sx * 0.5 + 0.5).clamp(0.0, 1.0);
                    let ky = (r * a.sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                    let c = sample(&src, kx, ky);
                    let o = get(&src, x, y);
                    put(frame, x, y, [o[0] + (c[0] - o[0]) * k, o[1] + (c[1] - o[1]) * k, o[2] + (c[2] - o[2]) * k]);
                }
            }
        }
        59 => {
            // Mirror: left half reflected onto the right, sliding with time.
            let src = frame.clone();
            let flip = (tt * 0.5).sin() * 0.5 + 0.5;
            grade(frame, |c, u, v| {
                let ml = u.min(1.0 - u);
                let m = sample(&src, 0.5 - ml, v);
                let h = if flip > 0.5 { sample(&src, 0.5 + ml, v) } else { m };
                [c[0] + (h[0] - c[0]) * k, c[1] + (h[1] - c[1]) * k, c[2] + (h[2] - c[2]) * k]
            });
        }
        60 => {
            // Ripple.
            warp(frame, |u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let wv = (r * 55.0 * speed.clamp(0.3, 3.0) - tt * 8.0).sin() * 0.022 * k;
                let q = if r > 1e-4 { wv / r } else { 0.0 };
                (u + dx * q, v + dy * q)
            });
        }
        61 => {
            // Wave.
            warp(frame, |u, v| {
                let du = (v * 10.0 + tt * 3.0 * speed.clamp(0.3, 3.0)).sin() * 0.045 * k;
                let dv = (u * 8.0 + tt * 2.4 * speed.clamp(0.3, 3.0)).cos() * 0.025 * k;
                (u + du, v + dv)
            });
        }
        62 => {
            // Fisheye.
            let strn = speed.clamp(0.3, 3.0) * 0.75;
            warp(frame, |u, v| {
                let dx = (u - 0.5) * 2.0;
                let dy = (v - 0.5) * 2.0;
                let r = (dx * dx + dy * dy).sqrt();
                let f = 1.0 + strn * k * r * r * 0.55;
                (0.5 + dx / f * 0.5, 0.5 + dy / f * 0.5)
            });
        }
        63 => {
            // Twirl.
            let amt = 2.4 * k * speed.clamp(0.3, 2.5);
            warp(frame, |u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let a = amt * (0.58 - r).max(0.0);
                let (s, c) = a.sin_cos();
                (0.5 + dx * c - dy * s, 0.5 + dx * s + dy * c)
            });
        }
        // ---------------- Party ----------------
        64 => {
            // Party lights: coloured beams sweeping.
            let n = 5;
            for i in 0..n {
                let sx = 0.5 + 0.42 * (tt * (0.9 + i as f32 * 0.23) + i as f32 * 1.3).sin();
                let pal = [[255.0, 60.0, 160.0], [60.0, 200.0, 255.0], [255.0, 210.0, 50.0], [110.0, 255.0, 110.0], [180.0, 100.0, 255.0]];
                let col = pal[i % 5];
                grade(frame, |c, u, v| {
                    let d = (u - sx).abs() * 2.2 + (1.0 - v) * 0.2;
                    let beam = clamp01(1.0 - d).powf(2.5) * k * 0.85;
                    [c[0] + col[0] * beam, c[1] + col[1] * beam, c[2] + col[2] * beam]
                });
            }
        }
        65 => {
            // Disco ball: rotating bright spots.
            let n = 26;
            grade(frame, |c, _u, _v| {
                let mut o = [c[0] * (1.0 - 0.35 * k), c[1] * (1.0 - 0.35 * k), c[2] * (1.0 - 0.30 * k)];
                let _ = &mut o;
                o
            });
            for i in 0..n {
                let a = tt * 0.8 + i as f32 * 2.399;
                let r = 0.15 + hash(i, 171, 19) * 0.55;
                let u = 0.5 + r * a.cos();
                let v = 0.5 + r * a.sin() * 0.75;
                let pal = [[255.0, 255.0, 255.0], [255.0, 160.0, 220.0], [160.0, 220.0, 255.0], [255.0, 240.0, 150.0]];
                glow_add(frame, u, v, 0.07, pal[(i % 4) as usize], k * 0.9);
            }
        }
        66 => {
            // Neon pulse: bright colour outline glow breathing.
            let pulse = 0.65 + 0.35 * (tt * 4.0).sin();
            let mut blurred = frame.clone();
            blur_rgb(&mut blurred, (hf * 0.018).max(2.0) as i32);
            for y in 0..h {
                for x in 0..w {
                    let c = get(frame, x, y);
                    let b = get(&blurred, x, y);
                    let dx = (x as i32 - w as i32 / 2).abs();
                    let edge = smooth(0.55, 1.0, ((x as f32 + 0.5 - wf / 2.0).powi(2) + (y as f32 + 0.5 - hf / 2.0).powi(2)).sqrt() / (hf * 0.7));
                    let g = (0.35 + edge) * pulse * k;
                    put(frame, x, y, [
                        c[0] + b[2] * g * 0.9 + 30.0 * g,
                        c[1] + b[0] * g * 0.5 + 10.0 * g,
                        c[2] + b[1] * g * 1.1 + 70.0 * g,
                    ]);
                    let _ = dx;
                }
            }
        }
        67 => {
            // Fireworks bursts in the sky.
            let n = 4;
            grade(frame, |c, _, _| [c[0] * (1.0 - 0.4 * k), c[1] * (1.0 - 0.3 * k), c[2] * (1.0 - 0.15 * k)]);
            for i in 0..n {
                let ph = fract(tt * (0.45 + hash(i, 181, 21) * 0.25) + hash(i, 182, 21));
                let cx = (0.2 + hash(i, 183, 21) * 0.6) * wf;
                let cy = (0.18 + hash(i, 184, 21) * 0.3) * hf;
                let pal = [[255.0, 190.0, 70.0], [255.0, 90.0, 120.0], [110.0, 200.0, 255.0], [190.0, 255.0, 140.0]];
                let col = pal[(i % 4) as usize];
                let rays = 24;
                let rad = hf * 0.26 * ph.sqrt();
                let fade = (1.0 - ph).powf(1.2) * k;
                for r in 0..rays {
                    let a = r as f32 / rays as f32 * 2.0 * PI + i as f32;
                    let px = cx + rad * a.cos() * (0.75 + 0.25 * (ph * 6.0 + r as f32).sin());
                    let py = cy + rad * a.sin() + ph * ph * hf * 0.08;
                    disc(frame, px, py, (hf * 0.008).max(1.0), col, fade);
                }
            }
        }
        // ---------------- Motion ----------------
        68 => {
            // Spin zoom.
            let z = 1.0 + 0.12 * k * (tt * 2.0).sin().abs();
            let ang = tt * 0.45 * k;
            let (s, c) = ang.sin_cos();
            warp(frame, |u, v| {
                let dx = (u - 0.5) / z;
                let dy = (v - 0.5) / z;
                (0.5 + dx * c - dy * s, 0.5 + dx * s + dy * c)
            });
        }
        69 => {
            // Echo trail: ghost copies sliding away.
            let src = frame.clone();
            let d = 0.045 * k;
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let a = get(&src, x, y);
                    let mut acc = a;
                    for g in 1..=3 {
                        let gf = g as f32;
                        let z = 1.0 + gf * d * 0.6;
                        let cc = sample(&src, 0.5 + (u - 0.5) / z - gf * d * 0.25, 0.5 + (v - 0.5) / z);
                        let wgt = (1.0 - gf * 0.25) * 0.3;
                        acc[0] = acc[0] * (1.0 - wgt) + cc[0] * wgt;
                        acc[1] = acc[1] * (1.0 - wgt) + cc[1] * wgt;
                        acc[2] = acc[2] * (1.0 - wgt) + cc[2] * wgt;
                    }
                    put(frame, x, y, [a[0] + (acc[0] - a[0]) * k * 1.7, a[1] + (acc[1] - a[1]) * k * 1.7, a[2] + (acc[2] - a[2]) * k * 1.7]);
                }
            }
        }
        70 => {
            // Slide shake: sudden sideways push with recoil.
            let q = (tt * 6.0).sin() * 0.06 * k;
            warp(frame, |u, v| (u + q, v + (tt * 8.0).cos() * 0.02 * k));
        }
        71 => {
            // Zoom blur pulse.
            let q = (tt * 3.0).sin().abs();
            let src = frame.clone();
            let amt = 0.20 * q * k;
            for y in 0..h {
                let v = (y as f32 + 0.5) / hf;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / wf;
                    let mut acc = [0.0f32; 3];
                    for s in 0..7 {
                        let z = 1.0 + amt * (s as f32 / 6.0 - 0.5);
                        let cc = sample(&src, 0.5 + (u - 0.5) * z, 0.5 + (v - 0.5) * z);
                        acc[0] += cc[0];
                        acc[1] += cc[1];
                        acc[2] += cc[2];
                    }
                    put(frame, x, y, [acc[0] / 7.0, acc[1] / 7.0, acc[2] / 7.0]);
                }
            }
        }
        72 => {
            // Swing: gentle pendulum tilt with zoom.
            let ang = (tt * 2.2).sin() * 8.0 * k;
            let r = ang.to_radians();
            let (s, c) = r.sin_cos();
            let z = 1.08;
            warp(frame, |u, v| {
                let dx = (u - 0.5) * z;
                let dy = (v - 0.5) * z;
                (0.5 + dx * c - dy * s, 0.5 + dx * s + dy * c)
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_frame() -> RgbaImage {
        let (w, h) = (96u32, 54u32);
        let mut img = RgbaImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgba([
                (x * 255 / w) as u8,
                (y * 255 / h) as u8,
                (((x * 3 + y * 5) % 200) + 30) as u8,
                255,
            ]);
        }
        img
    }

    #[test]
    fn seventy_plus_effects_in_categories() {
        assert!(EFFECTS.len() >= 60);
        let mut names: Vec<&str> = EFFECTS.iter().map(|e| e.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), EFFECTS.len());
        for (i, e) in EFFECTS.iter().enumerate() {
            assert_eq!(e.id as usize, i + 1);
            assert!(CATEGORIES.contains(&e.cat), "bad category {}", e.cat);
        }
    }

    #[test]
    fn every_effect_changes_pixels_and_intensity_matters() {
        let base = test_frame();
        for e in EFFECTS.iter() {
            let mut changed = false;
            for t in [0.12f32, 0.35, 0.62, 0.91] {
                let mut a = base.clone();
                apply_effect(&mut a, e.id, t, 1.0, 1.0);
                if a.as_raw() != base.as_raw() {
                    changed = true;
                }
                // Deterministic.
                let mut b = base.clone();
                apply_effect(&mut b, e.id, t, 1.0, 1.0);
                assert_eq!(a.as_raw(), b.as_raw(), "effect {} ({}) is not deterministic", e.id, e.name);
            }
            assert!(changed, "effect {} ({}) changed nothing", e.id, e.name);
            let mut z = base.clone();
            apply_effect(&mut z, e.id, 0.35, 0.0, 1.0);
            assert_eq!(z.as_raw(), base.as_raw(), "effect {} at zero intensity changed pixels", e.id);
        }
    }
}
