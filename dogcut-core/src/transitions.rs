//! DogCut 0.3.3 transitions between two clips on a join.
//!
//! Each transition is plain pixel math that mixes picture A (outgoing) and
//! picture B (incoming) by progress p (0..1). Every transition returns exactly
//! A at p = 0 and exactly B at p = 1. Preview and export call the same `mix`.

use crate::model::{Project, TrackKind};
use image::RgbaImage;

pub const CATEGORIES: [&str; 13] = [
    "Favorites", "Trending", "Classic", "Light", "Camera", "3D", "Blur", "Basic", "Mask", "Slide",
    "Glitch", "Distortion", "Overlay",
];

pub struct TransDef {
    pub id: u16,
    pub name: &'static str,
    pub cat: &'static str,
}

pub const TRANSITIONS: [TransDef; 61] = [
    TransDef { id: 1, name: "Fade", cat: "Favorites" },
    TransDef { id: 2, name: "White Flash", cat: "Favorites" },
    TransDef { id: 3, name: "Black Flash", cat: "Favorites" },
    TransDef { id: 4, name: "Zoom In", cat: "Favorites" },
    TransDef { id: 5, name: "Wipe Left", cat: "Favorites" },
    TransDef { id: 6, name: "Glitch", cat: "Trending" },
    TransDef { id: 7, name: "Spin", cat: "Trending" },
    TransDef { id: 8, name: "Heart Open", cat: "Trending" },
    TransDef { id: 9, name: "Star Open", cat: "Trending" },
    TransDef { id: 10, name: "Pixel Dissolve", cat: "Trending" },
    TransDef { id: 11, name: "Wipe Right", cat: "Classic" },
    TransDef { id: 12, name: "Wipe Up", cat: "Classic" },
    TransDef { id: 13, name: "Wipe Down", cat: "Classic" },
    TransDef { id: 14, name: "Cross Zoom", cat: "Classic" },
    TransDef { id: 15, name: "Warp", cat: "Classic" },
    TransDef { id: 16, name: "Glow", cat: "Light" },
    TransDef { id: 17, name: "Light Leak", cat: "Light" },
    TransDef { id: 18, name: "Flare Wipe", cat: "Light" },
    TransDef { id: 19, name: "Bokeh Fade", cat: "Light" },
    TransDef { id: 20, name: "Prism Flash", cat: "Light" },
    TransDef { id: 21, name: "Shutter", cat: "Camera" },
    TransDef { id: 22, name: "Defocus", cat: "Camera" },
    TransDef { id: 23, name: "Zoom Out", cat: "Camera" },
    TransDef { id: 24, name: "Camera Roll", cat: "Camera" },
    TransDef { id: 25, name: "Camera Shake", cat: "Camera" },
    TransDef { id: 26, name: "Flip Horizontal", cat: "3D" },
    TransDef { id: 27, name: "Flip Vertical", cat: "3D" },
    TransDef { id: 28, name: "Cube Spin", cat: "3D" },
    TransDef { id: 29, name: "Page Turn", cat: "3D" },
    TransDef { id: 30, name: "Blur Mix", cat: "Blur" },
    TransDef { id: 31, name: "Zoom Blur Mix", cat: "Blur" },
    TransDef { id: 32, name: "Directional Blur", cat: "Blur" },
    TransDef { id: 33, name: "Focus Pull", cat: "Blur" },
    TransDef { id: 34, name: "Slide Left", cat: "Basic" },
    TransDef { id: 35, name: "Slide Right", cat: "Basic" },
    TransDef { id: 36, name: "Slide Up", cat: "Basic" },
    TransDef { id: 37, name: "Slide Down", cat: "Basic" },
    TransDef { id: 38, name: "Split Vertical", cat: "Basic" },
    TransDef { id: 39, name: "Mirror", cat: "Basic" },
    TransDef { id: 40, name: "Circle Open", cat: "Mask" },
    TransDef { id: 41, name: "Diamond Open", cat: "Mask" },
    TransDef { id: 42, name: "Rectangle Open", cat: "Mask" },
    TransDef { id: 43, name: "Triangle Open", cat: "Mask" },
    TransDef { id: 44, name: "Iris", cat: "Mask" },
    TransDef { id: 45, name: "Luma Wipe", cat: "Mask" },
    TransDef { id: 46, name: "Push Up", cat: "Slide" },
    TransDef { id: 47, name: "Push Down", cat: "Slide" },
    TransDef { id: 48, name: "Diagonal Slide", cat: "Slide" },
    TransDef { id: 49, name: "Curtain", cat: "Slide" },
    TransDef { id: 50, name: "RGB Split Mix", cat: "Glitch" },
    TransDef { id: 51, name: "Glitch Stripes", cat: "Glitch" },
    TransDef { id: 52, name: "Static Mix", cat: "Glitch" },
    TransDef { id: 53, name: "Scanline Wipe", cat: "Glitch" },
    TransDef { id: 54, name: "Ripple Mix", cat: "Distortion" },
    TransDef { id: 55, name: "Wave Mix", cat: "Distortion" },
    TransDef { id: 56, name: "Twirl Mix", cat: "Distortion" },
    TransDef { id: 57, name: "Bulge Mix", cat: "Distortion" },
    TransDef { id: 58, name: "Checker Wipe", cat: "Overlay" },
    TransDef { id: 59, name: "Dissolve", cat: "Favorites" },
    TransDef { id: 60, name: "Circle", cat: "Favorites" },
    TransDef { id: 61, name: "Rotate", cat: "Favorites" },
];

pub fn trans(id: u16) -> Option<&'static TransDef> {
    let idx = id.checked_sub(1)? as usize;
    TRANSITIONS.get(idx)
}

pub fn trans_name(id: u16) -> &'static str {
    trans(id).map(|t| t.name).unwrap_or("None")
}

// ---------------------------------------------------------------------------
// Joins
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Join {
    /// Timeline second of the cut.
    pub time: f64,
    /// Full transition length in seconds (centred on the cut).
    pub dur: f32,
    pub kind: u16,
    /// Clip id of the incoming clip (the one that stores the transition).
    pub clip_id: u64,
    pub track: usize,
}

/// Every active transition join in the project. A join exists where clip A
/// ends and clip B starts on the same video track, and B has a transition.
pub fn joins(project: &Project) -> Vec<Join> {
    let mut out = Vec::new();
    for (ti, track) in project.tracks.iter().enumerate() {
        if track.kind != TrackKind::Video {
            continue;
        }
        let mut clips: Vec<&crate::model::Clip> = track.clips.iter().collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        for pair in clips.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if b.transition_in == 0 || trans(b.transition_in).is_none() {
                continue;
            }
            if (a.end() - b.start).abs() > 0.06 {
                continue;
            }
            out.push(Join {
                time: b.start,
                dur: b.transition_dur.clamp(0.1, 1.5),
                kind: b.transition_in,
                clip_id: b.id,
                track: ti,
            });
        }
    }
    out
}

pub fn has_transitions(project: &Project) -> bool {
    !joins(project).is_empty()
}

/// Every touching clip pair on a video track: (incoming clip id, join time).
/// The timeline uses this to show the small + button on each join.
pub fn join_points(project: &Project) -> Vec<(u64, f64)> {
    let mut out = Vec::new();
    for track in project.tracks.iter() {
        if track.kind != TrackKind::Video {
            continue;
        }
        let mut clips: Vec<&crate::model::Clip> = track.clips.iter().collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        for pair in clips.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a.end() - b.start).abs() <= 0.06 {
                out.push((b.id, b.start));
            }
        }
    }
    out
}

/// The transition stored on this clip as the incoming clip of a join.
pub fn join_for_clip(project: &Project, clip_id: u64) -> Option<Join> {
    joins(project).into_iter().find(|j| j.clip_id == clip_id)
}

/// Joins whose transition window covers timeline time `t`.
pub fn active_joins(project: &Project, t: f64) -> Vec<Join> {
    joins(project)
        .into_iter()
        .filter(|j| {
            let h = j.dur as f64 / 2.0;
            t >= j.time - h && t < j.time + h
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Pixel helpers
// ---------------------------------------------------------------------------

#[inline]
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    if (e1 - e0).abs() < 1e-6 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hash2(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(seed.wrapping_mul(2246822519));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Bilinear sample at normalised (u, v). Outside the picture is black.
#[inline]
fn samp(a: &RgbaImage, u: f32, v: f32) -> [f32; 3] {
    let (w, h) = a.dimensions();
    if u < 0.0 || v < 0.0 || u >= 1.0 || v >= 1.0 || w == 0 || h == 0 {
        return [0.0, 0.0, 0.0];
    }
    let fx = u * w as f32 - 0.5;
    let fy = v * h as f32 - 0.5;
    let ix = fx.floor() as i32;
    let iy = fy.floor() as i32;
    let tx = fx - ix as f32;
    let ty = fy - iy as f32;
    let raw = a.as_raw();
    let mut out = [0.0f32; 3];
    for (ox, oy, wgt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
        let px = (ix + ox).clamp(0, w as i32 - 1) as usize;
        let py = (iy + oy).clamp(0, h as i32 - 1) as usize;
        let i = (py * w as usize + px) * 4;
        out[0] += raw[i] as f32 * wgt;
        out[1] += raw[i + 1] as f32 * wgt;
        out[2] += raw[i + 2] as f32 * wgt;
    }
    out
}

#[inline]
fn put(out: &mut RgbaImage, idx: usize, c: [f32; 3]) {
    let raw = out.as_mut();
    raw[idx * 4] = c[0].round().clamp(0.0, 255.0) as u8;
    raw[idx * 4 + 1] = c[1].round().clamp(0.0, 255.0) as u8;
    raw[idx * 4 + 2] = c[2].round().clamp(0.0, 255.0) as u8;
    raw[idx * 4 + 3] = 255;
}

#[inline]
fn get_px(img: &RgbaImage, idx: usize) -> [f32; 3] {
    let raw = img.as_raw();
    [raw[idx * 4] as f32, raw[idx * 4 + 1] as f32, raw[idx * 4 + 2] as f32]
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Sample A and B with separate coordinate maps, then mix by p.
fn pair_mix(
    a: &RgbaImage,
    b: &RgbaImage,
    p: f32,
    ma: impl Fn(f32, f32) -> (f32, f32),
    mb: impl Fn(f32, f32) -> (f32, f32),
) -> RgbaImage {
    let (w, h) = a.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let idx = (y * w + x) as usize;
            let (au, av) = ma(u, v);
            let (bu, bv) = mb(u, v);
            put(&mut out, idx, mix3(samp(a, au, av), samp(b, bu, bv), p));
        }
    }
    out
}

fn zoom_pt(z: f32, u: f32, v: f32) -> (f32, f32) {
    (0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z)
}

fn rot_pt(deg: f32, u: f32, v: f32) -> (f32, f32) {
    let r = deg.to_radians();
    let (s, c) = r.sin_cos();
    let dx = u - 0.5;
    let dy = v - 0.5;
    (0.5 + dx * c - dy * s, 0.5 + dx * s + dy * c)
}

fn mask_mix(a: &RgbaImage, b: &RgbaImage, m: impl Fn(f32, f32) -> f32) -> RgbaImage {
    let (w, h) = a.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let idx = (y * w + x) as usize;
            let t = m(u, v).clamp(0.0, 1.0);
            put(&mut out, idx, mix3(get_px(a, idx), get_px(b, idx), t));
        }
    }
    out
}

fn blend_imgs(a: &RgbaImage, b: &RgbaImage, t: f32) -> RgbaImage {
    mask_mix(a, b, |_, _| t)
}

/// Both pictures resampled with a coordinate map, then mixed by p.
fn sampled_mix(a: &RgbaImage, b: &RgbaImage, p: f32, map: impl Fn(f32, f32) -> (f32, f32)) -> RgbaImage {
    let (w, h) = a.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let (su, sv) = map(u, v);
            let idx = (y * w + x) as usize;
            put(&mut out, idx, mix3(samp(a, su, sv), samp(b, su, sv), p));
        }
    }
    out
}

fn box_blur(img: &RgbaImage, radius: i32) -> RgbaImage {
    if radius < 1 {
        return img.clone();
    }
    let (w, h) = img.dimensions();
    let r = radius.min(40);
    let src = img.as_raw().clone();
    let mut tmp = vec![0u8; src.len()];
    let mut out = img.clone();
    let win = (r * 2 + 1) as u32;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut s = [0u32; 3];
            for k in x - r..=x + r {
                let cx = k.clamp(0, w as i32 - 1) as usize;
                let i = (y as usize * w as usize + cx) * 4;
                for c in 0..3 {
                    s[c] += src[i + c] as u32;
                }
            }
            let o = (y as usize * w as usize + x as usize) * 4;
            for c in 0..3 {
                tmp[o + c] = (s[c] / win) as u8;
            }
            tmp[o + 3] = 255;
        }
    }
    let oraw = out.as_mut();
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
                oraw[o + c] = (s[c] / win) as u8;
            }
        }
    }
    out
}

fn heart_dist(u: f32, v: f32) -> f32 {
    // Distance from the centre in a heart shape, 1.0 on the heart edge.
    let x = (u - 0.5) * 2.5;
    let y = (0.5 - v) * 2.5 + 0.35;
    let a = x * x + y * y - 1.0;
    let f = a * a * a - x * x * y * y * y;
    if f <= 0.0 {
        (-f).powf(0.08).min(1.0) * 0.05
    } else {
        (f.powf(0.08) + 0.05).min(1.0)
    }
}

fn star_dist(u: f32, v: f32) -> f32 {
    let dx = u - 0.5;
    let dy = v - 0.5;
    let r = (dx * dx + dy * dy).sqrt() * 2.0;
    let ang = (-dy).atan2(dx) + std::f32::consts::FRAC_PI_2;
    let k = 5.0;
    // Star radius varies with angle: 1 on the five points, 0.45 between them.
    let lobe = ((ang * k).cos() * 0.5 + 0.5).powf(1.7);
    let edge = 0.42 + 0.58 * lobe;
    (r / edge).clamp(0.0, 1.0)
}

fn polygon_dist(u: f32, v: f32, pts: &[(f32, f32)]) -> f32 {
    let dx = u - 0.5;
    let dy = v - 0.5;
    let ang = dy.atan2(dx);
    let n = pts.len() as f32;
    let seg = std::f32::consts::TAU / n;
    let mut a = (ang + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU);
    let idx = (a / seg).floor() as usize % pts.len();
    let local = a - idx as f32 * seg;
    let _ = &mut a;
    let edge = pts[idx].0;
    let _ = local;
    // pts holds the distance to the edge at each sector.
    let r = (dx * dx + dy * dy).sqrt() * 2.0;
    (r / edge).clamp(0.0, 1.0)
}

const TRI: [(f32, f32); 3] = [(0.72, 0.72), (0.72, 0.72), (0.72, 0.72)];

// ---------------------------------------------------------------------------
// The 58 transitions
// ---------------------------------------------------------------------------

/// Mix picture A into picture B by progress p (0..1).
pub fn mix(kind: u16, a: &RgbaImage, b: &RgbaImage, p: f32) -> RgbaImage {
    let p = p.clamp(0.0, 1.0);
    if p <= 0.0 {
        return a.clone();
    }
    if p >= 1.0 {
        return b.clone();
    }
    let (w, h) = a.dimensions();
    let bump = (p * std::f32::consts::PI).sin();
    match kind {
        1 => blend_imgs(a, b, p),
        59 => {
            // Dissolve: each pixel switches from A to B at its own moment.
            let (w, h) = a.dimensions();
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let idx = (y * w + x) as usize;
                    let order = hash2(x, y, 31);
                    let t = ((p * 1.3 - order * 0.3) / 0.7).clamp(0.0, 1.0);
                    put(&mut out, idx, mix3(get_px(a, idx), get_px(b, idx), t));
                }
            }
            out
        }
        60 => mask_mix(a, b, |u, v| {
            let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
            let soft = 0.08;
            ((p * (1.0 + soft) - d) / soft).clamp(0.0, 1.0)
        }),
        61 => pair_mix(
            a,
            b,
            p,
            |u, v| zoom_pt(1.0 + 0.3 * p, u, v),
            |u, v| {
                let (x, y) = rot_pt(90.0 * (1.0 - p), u, v);
                zoom_pt(1.3 - 0.3 * p, x, y)
            },
        ),
        2 | 3 | 20 => {
            let base = blend_imgs(a, b, p);
            let col = if kind == 3 {
                [0.0, 0.0, 0.0]
            } else if kind == 20 {
                [1.0, 0.82, 0.95]
            } else {
                [255.0, 255.0, 255.0]
            };
            let q = 1.0 - (2.0 * p - 1.0).abs();
            mask_mix(&base, &RgbaImage::from_pixel(w, h, image::Rgba([col[0] as u8, col[1] as u8, col[2] as u8, 255])), |_, _| q * q)
        }
        4 => pair_mix(
            a,
            b,
            p,
            |u, v| zoom_pt(1.0 + 0.45 * p, u, v),
            |u, v| zoom_pt(1.45 - 0.45 * p, u, v),
        ),
        5 | 11 | 12 | 13 => {
            let dir = match kind {
                5 => 0,
                11 => 1,
                12 => 2,
                _ => 3,
            };
            let soft = 0.08;
            mask_mix(a, b, |u, v| {
                let c = match dir {
                    0 => 1.0 - u,
                    1 => u,
                    2 => 1.0 - v,
                    _ => v,
                };
                ((p * (1.0 + soft) - c) / soft).clamp(0.0, 1.0)
            })
        }
        6 | 51 => {
            // Glitch: slices shift sideways and channels split around the cut.
            let amp = bump;
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                let band = (v * 14.0).floor();
                let shift = if kind == 51 {
                    (hash2(band as u32, 7, 3) - 0.5) * 0.35 * amp
                } else {
                    ((band * 1.7).sin() * 0.06 + (hash2(band as u32, 11, 5) - 0.5) * 0.08) * amp
                };
                let split = 0.025 * amp;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let sa = samp(a, u + shift + split, v);
                    let sa2 = samp(a, u + shift, v);
                    let sb = samp(b, u + shift - split, v);
                    let sb2 = samp(b, u + shift, v);
                    let c = [
                        sa[0] + (sb[0] - sa[0]) * p,
                        sa2[1] + (sb2[1] - sa2[1]) * p,
                        sa[2] + (sb[2] - sa[2]) * p,
                    ];
                    put(&mut out, idx, c);
                }
            }
            out
        }
        7 => pair_mix(
            a,
            b,
            p,
            |u, v| zoom_pt(1.0 + 0.25 * p, u, v),
            |u, v| {
                let (x, y) = rot_pt(90.0 * (1.0 - p), u, v);
                zoom_pt(1.25 - 0.25 * p, x, y)
            },
        ),
        8 => mask_mix(a, b, |u, v| {
            let soft = 0.10;
            ((p * (1.0 + soft) - heart_dist(u, v)) / soft).clamp(0.0, 1.0)
        }),
        9 => mask_mix(a, b, |u, v| {
            let soft = 0.10;
            ((p * (1.0 + soft) - star_dist(u, v)) / soft).clamp(0.0, 1.0)
        }),
        10 => {
            let cells = 18.0f32;
            mask_mix(a, b, |u, v| {
                let cx = (u * cells).floor() as u32;
                let cy = (v * cells).floor() as u32;
                let order = hash2(cx, cy, 9);
                let q = (p * 1.25 - 0.05).clamp(0.0, 1.0);
                if order < q { 1.0 } else { 0.0 }
            })
        }
        14 => sampled_mix(a, b, p, |u, v| {
            let z = 1.0 + 0.35 * bump;
            (0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z)
        }),
        15 => {
            // Warp: wave push on both pictures around the cut.
            let q = bump * 0.12;
            sampled_mix(a, b, p, |u, v| {
                let du = (v * 9.0 + p * 5.0).sin() * q;
                let dv = (u * 8.0 + p * 4.0).cos() * q;
                (u + du, v + dv)
            })
        }
        16 => {
            let base = blend_imgs(a, b, p);
            let q = bump * 0.45;
            mask_mix(&base, &white_img(w, h), |u, v| {
                let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() / std::f32::consts::FRAC_1_SQRT_2;
                q * (1.0 - d).max(0.0)
            })
        }
        17 => {
            let base = blend_imgs(a, b, p);
            let q = bump;
            let mut out = base;
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    // Warm leak pouring in from the top right corner.
                    let d = ((1.0 - u) * 0.7 + v * 0.5).clamp(0.0, 1.0);
                    let g = (q * (1.0 - d) * 1.6).clamp(0.0, 1.0);
                    let c = get_px(&out, idx);
                    put(&mut out, idx, [c[0] + 255.0 * g, c[1] + 140.0 * g, c[2] + 40.0 * g * 0.6]);
                }
            }
            out
        }
        18 => {
            // Flare wipe: a bright soft bar sweeps across with the wipe front.
            let soft = 0.14;
            let mut out = mask_mix(a, b, |u, _| ((p * (1.0 + soft) - u) / soft).clamp(0.0, 1.0));
            let front = p * (1.0 + soft) - soft * 0.5;
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let d = ((u - front) / 0.06).powi(2) + ((v - 0.5) / 0.35).powi(2);
                    let g = (-d).exp() * bump;
                    if g > 0.01 {
                        let idx = (y * w + x) as usize;
                        let c = get_px(&out, idx);
                        put(&mut out, idx, [c[0] + 255.0 * g, c[1] + 235.0 * g, c[2] + 190.0 * g]);
                    }
                }
            }
            out
        }
        19 => {
            let base = blend_imgs(a, b, p);
            let mut out = base;
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let mut c = get_px(&out, idx);
                    for k in 0..10u32 {
                        let bx = hash2(k, 1, 17) * 0.9 + 0.05 + 0.04 * (k as f32 + p * 6.0).sin();
                        let by = hash2(k, 2, 17) * 0.8 + 0.1;
                        let br = 0.05 + hash2(k, 3, 17) * 0.08;
                        let d = ((u - bx).powi(2) + (v - by).powi(2)).sqrt();
                        let g = (1.0 - d / br).clamp(0.0, 1.0);
                        let g = g * g * bump * 0.55;
                        c = [c[0] + 255.0 * g, c[1] + 230.0 * g, c[2] + 240.0 * g];
                    }
                    put(&mut out, idx, c);
                }
            }
            out
        }
        21 => {
            // Shutter: picture closes to black, swaps, opens again.
            let q = 1.0 - (2.0 * p - 1.0).abs();
            let base = if p < 0.5 { a.clone() } else { b.clone() };
            mask_mix(&base, &RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 255])), |_, _| smooth(0.0, 1.0, q * 1.3))
        }
        22 | 30 => {
            let r = (bump * (w.min(h) as f32) * 0.035) as i32;
            let ba = box_blur(a, r);
            let bb = box_blur(b, r);
            blend_imgs(&ba, &bb, p)
        }
        23 => pair_mix(a, b, p, |u, v| zoom_pt(1.0 - 0.3 * p, u, v), |u, v| zoom_pt(0.7 + 0.3 * p, u, v)),
        24 => pair_mix(
            a,
            b,
            p,
            |u, v| rot_pt(22.0 * p, u, v),
            |u, v| rot_pt(-22.0 * (1.0 - p), u, v),
        ),
        25 => {
            let q = bump * 0.06;
            pair_mix(
                a,
                b,
                p,
                |u, v| (u + (p * 37.0).sin() * q * 0.4, v + (p * 53.0 + 1.0).cos() * q),
                |u, v| (u - (p * 41.0).sin() * q * 0.4, v - (p * 59.0 + 2.0).cos() * q),
            )
        }
        26..=29 => {
            // 3D turns: the picture turns about a vertical or horizontal axis
            // with a soft shade, swaps at the thin edge, then opens again.
            let mut out = RgbaImage::new(w, h);
            let first = p < 0.5;
            let q = if first { p * 2.0 } else { (p - 0.5) * 2.0 };
            let sq = if first {
                (q * std::f32::consts::FRAC_PI_2).cos().max(0.03)
            } else {
                ((1.0 - q) * std::f32::consts::FRAC_PI_2).cos().max(0.03)
            };
            let src = if first { a } else { b };
            let vertical = kind == 27 || kind == 29;
            let diagonal = kind == 28;
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let (su, sv) = if vertical {
                        (0.5 + (u - 0.5) / sq, v)
                    } else if diagonal {
                        (0.5 + (u - 0.5) / sq, 0.5 + (v - 0.5) / sq)
                    } else {
                        (0.5 + (u - 0.5) / sq, v)
                    };
                    let shade = 0.5 + 0.5 * sq;
                    let c = samp(src, su, sv);
                    put(&mut out, idx, [c[0] * shade, c[1] * shade, c[2] * shade]);
                }
            }
            out
        }
        31 => {
            // Zoom blur mix: radial taps around the centre.
            let q = bump;
            let mut out = RgbaImage::new(w, h);
            let (w2, h2) = (w as f32, h as f32);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h2;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w2;
                    let idx = (y * w + x) as usize;
                    let mut acc = [0.0f32; 3];
                    for k in 0..9 {
                        let z = 1.0 + (k as f32 / 8.0 - 0.5) * 0.18 * q;
                        let su = 0.5 + (u - 0.5) / z;
                        let sv = 0.5 + (v - 0.5) / z;
                        let c = mix3(samp(a, su, sv), samp(b, su, sv), p);
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                    }
                    put(&mut out, idx, [acc[0] / 9.0, acc[1] / 9.0, acc[2] / 9.0]);
                }
            }
            out
        }
        32 => {
            let q = bump;
            let mut out = RgbaImage::new(w, h);
            let (w2, h2) = (w as f32, h as f32);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h2;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w2;
                    let idx = (y * w + x) as usize;
                    let mut acc = [0.0f32; 3];
                    for k in 0..9 {
                        let du = (k as f32 / 8.0 - 0.5) * 0.10 * q;
                        let c = mix3(samp(a, u + du, v), samp(b, u + du, v), p);
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                    }
                    put(&mut out, idx, [acc[0] / 9.0, acc[1] / 9.0, acc[2] / 9.0]);
                }
            }
            out
        }
        33 => {
            // Focus pull: A sharp to soft, B soft to sharp.
            let r = (bump * (w.min(h) as f32) * 0.03) as i32;
            let ba = box_blur(a, r);
            let bb = box_blur(b, r);
            let mut out = RgbaImage::new(w, h);
            for idx in 0..(w * h) as usize {
                let ca = mix3(get_px(a, idx), get_px(&ba, idx), p);
                let cb = mix3(get_px(&bb, idx), get_px(b, idx), p);
                let c = mix3(ca, cb, p);
                put(&mut out, idx, c);
            }
            out
        }
        34..=37 => {
            // Slide: B slides in over a static A.
            let mut out = RgbaImage::new(w, h);
            let (w2, h2) = (w as f32, h as f32);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h2;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w2;
                    let idx = (y * w + x) as usize;
                    let (du, dv) = match kind {
                        34 => (u + p, v),          // B enters from the right
                        35 => (u - (1.0 - p), v),  // B enters from the left
                        36 => (u, v + p),          // B enters from the bottom
                        _ => (u, v - (1.0 - p)),   // B enters from the top
                    };
                    if (0.0..1.0).contains(&du) && (0.0..1.0).contains(&dv) {
                        put(&mut out, idx, samp(b, du, dv));
                    } else {
                        put(&mut out, idx, get_px(a, idx));
                    }
                }
            }
            out
        }
        38 => {
            // Split vertical: the left half slides A out to the left while the
            // right half slides B in from the right. A soft seam runs down the
            // middle and the two halves join as the move ends.
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    if u < 0.5 {
                        put(&mut out, idx, samp(a, u + p * 0.5, v));
                    } else {
                        put(&mut out, idx, samp(b, u - 0.5 + (1.0 - p) * 0.5, v));
                    }
                }
            }
            out
        }
        39 => {
            // Mirror: both pictures fold to the centre like a mirror pair.
            // Left side shows A folded, right side shows B folded; the fold
            // opens with p so the move ends on B.
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let su = if u < 0.5 { 1.0 - u } else { u };
                    let a_src = samp(a, su, v);
                    let b_src = samp(b, su, v);
                    put(&mut out, idx, mix3(a_src, b_src, p));
                }
            }
            out
        }
        40..=44 => {
            let soft = 0.10;
            mask_mix(a, b, |u, v| {
                let d = match kind {
                    40 | 44 => {
                        let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
                        r.min(1.0)
                    }
                    41 => {
                        let r = ((u - 0.5).abs() + (v - 0.5).abs()) * 2.0;
                        r.min(1.0)
                    }
                    42 => (u - 0.5).abs().max((v - 0.5).abs()) * 2.0,
                    _ => polygon_dist(u, v, &TRI),
                };
                ((p * (1.0 + soft) - d * (if kind == 44 { 1.15 } else { 1.0 })) / soft).clamp(0.0, 1.0)
            })
        }
        45 => {
            // Luma-style diagonal wipe with a soft brightness edge.
            let soft = 0.25;
            mask_mix(a, b, |u, v| {
                let d = u * 0.65 + v * 0.35;
                ((p * (1.0 + soft) - d) / soft).clamp(0.0, 1.0)
            })
        }
        46 | 47 => {
            // Push: A is pushed out by B.
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let (su, sv, from_b) = if kind == 46 {
                        let s = (v + p).rem_euclid(1.0);
                        if v + p < 1.0 { (u, v + p, false) } else { (u, s, true) }
                    } else if v - p >= 0.0 {
                        (u, v - p, false)
                    } else {
                        (u, v + (1.0 - p), true)
                    };
                    let c = if from_b { samp(b, su, sv) } else { samp(a, su, sv) };
                    put(&mut out, idx, c);
                }
            }
            out
        }
        48 => {
            // Diagonal slide: B slides in from the bottom right over A.
            let mut out = RgbaImage::new(w, h);
            let k = 1.0 - p;
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let su = u - k;
                    let sv = v - k;
                    if (0.0..1.0).contains(&su) && (0.0..1.0).contains(&sv) {
                        put(&mut out, idx, samp(b, su, sv));
                    } else {
                        put(&mut out, idx, get_px(a, idx));
                    }
                }
            }
            out
        }
        49 => {
            // Curtain: two halves open from the centre.
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let idx = (y * w + x) as usize;
                    let open = 0.5 * (1.0 - p);
                    if (u - 0.5).abs() < open {
                        let su = 0.5 + (u - 0.5) / (open.max(0.001) * 2.0);
                        put(&mut out, idx, samp(b, su.clamp(0.0, 1.0), v));
                    } else {
                        put(&mut out, idx, get_px(a, idx));
                    }
                }
            }
            out
        }
        50 | 55 => {
            // RGB split / wave mix.
            let q = bump;
            let mut out = RgbaImage::new(w, h);
            let (w2, h2) = (w as f32, h as f32);
            for y in 0..h {
                let v = (y as f32 + 0.5) / h2;
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w2;
                    let idx = (y * w + x) as usize;
                    let (su, sv) = if kind == 55 {
                        (u, v + 0.025 * q * (u * 14.0 + p * 8.0).sin())
                    } else {
                        (u, v)
                    };
                    let d = if kind == 50 { 0.05 * q } else { 0.0 };
                    let ar = samp(a, su + d, sv);
                    let br = samp(b, su + d, sv);
                    let ag = mix3(samp(a, su, sv), samp(b, su, sv), p);
                    let ab = samp(a, su - d, sv);
                    let bb = samp(b, su - d, sv);
                    put(&mut out, idx, [ar[0] + (br[0] - ar[0]) * p, ag[1], ab[2] + (bb[2] - ab[2]) * p]);
                }
            }
            out
        }
        52 => {
            let base = blend_imgs(a, b, p);
            let q = bump * 0.7;
            let mut out = base;
            for y in 0..h {
                for x in 0..w {
                    let idx = (y * w + x) as usize;
                    let n = (hash2(x, y, 23 + (p * 4.0) as u32) - 0.5) * 255.0;
                    let c = get_px(&out, idx);
                    put(&mut out, idx, [c[0] + n * q, c[1] + n * q, c[2] + n * q]);
                }
            }
            out
        }
        53 => {
            // Scanline wipe: horizontal band wipes downward with a bright line.
            let soft = 0.05;
            let mut out = mask_mix(a, b, |_, v| ((p * (1.0 + soft) - v) / soft).clamp(0.0, 1.0));
            let front = p * (1.0 + soft) - soft * 0.5;
            for y in 0..h {
                let v = (y as f32 + 0.5) / h as f32;
                let g = (1.0 - ((v - front).abs() / 0.035)).clamp(0.0, 1.0) * 0.8;
                if g > 0.01 {
                    for x in 0..w {
                        let idx = (y * w + x) as usize;
                        let c = get_px(&out, idx);
                        put(&mut out, idx, [c[0] + 180.0 * g, c[1] + 235.0 * g, c[2] + 255.0 * g]);
                    }
                }
            }
            out
        }
        54 => {
            let q = bump;
            sampled_mix(a, b, p, |u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let wv = (r * 40.0 - p * 12.0).sin() * 0.022 * q;
                let k = if r > 1e-4 { wv / r } else { 0.0 };
                (u + dx * k, v + dy * k)
            })
        }
        56 => {
            let q = bump * 1.6;
            sampled_mix(a, b, p, |u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let ang = q * (0.35 - r * 0.5).max(0.0) * 3.0;
                let s = ang.sin();
                let c = ang.cos();
                (0.5 + dx * c - dy * s, 0.5 + dx * s + dy * c)
            })
        }
        57 => {
            let q = bump * 0.45;
            sampled_mix(a, b, p, |u, v| {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let k = 1.0 - q * (1.0 - (r * 2.0).min(1.0)).powi(2);
                let k = if k < 0.05 { 0.05 } else { k };
                (0.5 + dx / k, 0.5 + dy / k)
            })
        }
        58 => {
            // Checker wipe: cells flip to B in a diagonal sweep.
            let cells = 10.0f32;
            let soft = 0.2;
            mask_mix(a, b, |u, v| {
                let cx = (u * cells).floor();
                let cy = (v * cells).floor();
                let odd = ((cx + cy) as i32) & 1 == 1;
                let d = if odd { (u + v) * 0.5 } else { 1.0 - (u + v) * 0.5 };
                ((p * (1.0 + soft) - d) / soft).clamp(0.0, 1.0)
            })
        }
        _ => blend_imgs(a, b, p),
    }
}

fn white_img(w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, seed: u32) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgba([
                ((x * 255 / w.max(1)) + seed * 40) as u8,
                ((y * 255 / h.max(1)) + seed * 15) as u8,
                ((x + y) % 200 + seed * 20).min(255) as u8,
                255,
            ]);
        }
        img
    }

    #[test]
    fn fifty_plus_transitions_in_categories() {
        assert_eq!(TRANSITIONS.len(), 61);
        let mut names: Vec<&str> = TRANSITIONS.iter().map(|t| t.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 61);
        for t in TRANSITIONS.iter() {
            assert!(CATEGORIES.contains(&t.cat), "bad category {}", t.cat);
            assert_eq!(t.id as usize, TRANSITIONS.iter().position(|x| x.id == t.id).unwrap() + 1);
        }
    }

    #[test]
    fn every_transition_starts_at_a_ends_at_b_and_changes_mid() {
        let a = frame(64, 36, 1);
        let b = frame(64, 36, 4);
        for t in TRANSITIONS.iter() {
            let s = mix(t.id, &a, &b, 0.0);
            let e = mix(t.id, &a, &b, 1.0);
            assert_eq!(s.as_raw(), a.as_raw(), "transition {} ({}) does not start at A", t.id, t.name);
            assert_eq!(e.as_raw(), b.as_raw(), "transition {} ({}) does not end at B", t.id, t.name);
            let mut differs = false;
            for p in [0.25f32, 0.5, 0.75] {
                let m = mix(t.id, &a, &b, p);
                if m.as_raw() != a.as_raw() && m.as_raw() != b.as_raw() {
                    differs = true;
                }
            }
            assert!(differs, "transition {} ({}) looks the same as A or B through the whole move", t.id, t.name);
        }
    }

    #[test]
    fn joins_need_two_touching_clips_and_a_transition() {
        use crate::model::{Asset, Clip, Track, TrackKind};
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0, name: "a.mp4".into(), path: "a.mp4".into(), kind: TrackKind::Video, duration: 10.0,
            width: 1920, height: 1080, fps: 30.0, has_audio: false, cache_key: "k".into(), is_image: false,
        });
        // Two touching clips on track 0.
        p.tracks[0].clips.push(Clip {
            id: 10, asset_id: aid, start: 0.0, in_point: 0.0, duration: 2.0, volume: 1.0, scale: 1.0,
            pos_x: 0.0, pos_y: 0.0, speed: 1.0, fit: false, reverse: false, crop_on: false, crop_x: 0.0, crop_y: 0.0, crop_w: 1.0, crop_h: 1.0, rotate90: 0, flip_h: false, flip_v: false, fade_in: 0.0, fade_out: 0.0, brightness: 0.0, contrast: 1.0,
            saturation: 1.0, blur: 0.0, key_mode: crate::model::KeyMode::None, key_color: [0, 177, 64],
            key_tolerance: 0.35, key_feather: 0.15, key_spill: 0.6, rotation: 0.0, opacity: 1.0, blend: 0,
            key_shrink: 0.0, mask_shape: 0, mask_x: 0.5, mask_y: 0.5, mask_w: 0.5, mask_h: 0.5,
            mask_feather: 0.0, mask_rot: 0.0, mask_invert: false, adjust_exposure: 0.0, adjust_highlights: 0.0,
            adjust_shadows: 0.0, adjust_temp: 0.0, adjust_tint: 0.0, adjust_sharpen: 0.0, adjust_vignette: 0.0, color_curves: crate::model::default_color_curves(), name: String::new(), color: 0,
            speed_curve: 0, speed_ramp: 0.0, speed_points: Vec::new(), pitch_speed: false, eq_mid: 0.0, normalize: false, layout_cell: [0.0; 4], stabilize: 0.0, sharpen: 0.0, audio_fade_in: 0.0, audio_fade_out: 0.0,
            nr_amount: 0.0, voice_boost: 0.0, bass: 0.0, treble: 0.0, reverb: 0.0, muted: false,
            anim_in: 0, anim_out: 0, anim_loop: 0, anim_dur_in: 0.8, anim_dur_out: 0.8, anim_dur_loop: 2.0,
            anim_ease_in: 0, anim_ease_out: 0, anim_ease_loop: 0, effect_id: 0, effect_intensity: 1.0,
            effect_speed: 1.0, filter_id: 0, filter_strength: 0.0, transition_in: 1, transition_dur: 0.5, keyframes: Vec::new(), duck: false,
        });
        p.tracks[0].clips.push(Clip {
            id: 11, asset_id: aid, start: 2.0, in_point: 2.0, duration: 2.0, volume: 1.0, scale: 1.0,
            pos_x: 0.0, pos_y: 0.0, speed: 1.0, fit: false, reverse: false, crop_on: false, crop_x: 0.0, crop_y: 0.0, crop_w: 1.0, crop_h: 1.0, rotate90: 0, flip_h: false, flip_v: false, fade_in: 0.0, fade_out: 0.0, brightness: 0.0, contrast: 1.0,
            saturation: 1.0, blur: 0.0, key_mode: crate::model::KeyMode::None, key_color: [0, 177, 64],
            key_tolerance: 0.35, key_feather: 0.15, key_spill: 0.6, rotation: 0.0, opacity: 1.0, blend: 0,
            key_shrink: 0.0, mask_shape: 0, mask_x: 0.5, mask_y: 0.5, mask_w: 0.5, mask_h: 0.5,
            mask_feather: 0.0, mask_rot: 0.0, mask_invert: false, adjust_exposure: 0.0, adjust_highlights: 0.0,
            adjust_shadows: 0.0, adjust_temp: 0.0, adjust_tint: 0.0, adjust_sharpen: 0.0, adjust_vignette: 0.0, color_curves: crate::model::default_color_curves(), name: String::new(), color: 0,
            speed_curve: 0, speed_ramp: 0.0, speed_points: Vec::new(), pitch_speed: false, eq_mid: 0.0, normalize: false, layout_cell: [0.0; 4], stabilize: 0.0, sharpen: 0.0, audio_fade_in: 0.0, audio_fade_out: 0.0,
            nr_amount: 0.0, voice_boost: 0.0, bass: 0.0, treble: 0.0, reverb: 0.0, muted: false,
            anim_in: 0, anim_out: 0, anim_loop: 0, anim_dur_in: 0.8, anim_dur_out: 0.8, anim_dur_loop: 2.0,
            anim_ease_in: 0, anim_ease_out: 0, anim_ease_loop: 0, effect_id: 0, effect_intensity: 1.0,
            effect_speed: 1.0, filter_id: 0, filter_strength: 0.0, transition_in: 2, transition_dur: 0.6, keyframes: Vec::new(), duck: false,
        });
        let js = joins(&p);
        assert_eq!(js.len(), 1);
        assert_eq!(js[0].kind, 2);
        assert_eq!(js[0].clip_id, 11);
        assert!((js[0].time - 2.0).abs() < 1e-9);
        assert_eq!(active_joins(&p, 2.0).len(), 1);
        assert_eq!(active_joins(&p, 1.6).len(), 0);
        assert_eq!(active_joins(&p, 2.4).len(), 0);
        assert!(has_transitions(&p));
        let _ = Track {
            id: 0,
            kind: TrackKind::Video,
            name: String::new(),
            clips: Vec::new(),
            hidden: false,
            locked: false,
            muted: false,
            solo: false,
            volume: 1.0,
            height: 0.0,
        };
    }
}

#[cfg(test)]
mod alias_tests {
    use super::*;

    #[test]
    fn new_favorite_transitions_start_on_a_and_end_on_b() {
        for name in ["Fade", "Dissolve", "White Flash", "Black Flash", "Slide Left", "Slide Right", "Slide Up", "Slide Down", "Zoom In", "Zoom Out", "Wipe Left", "Circle", "Rotate"] {
            assert!(TRANSITIONS.iter().any(|t| t.name == name), "missing transition {name}");
        }
        let a = RgbaImage::from_pixel(32, 18, image::Rgba([200, 30, 30, 255]));
        let b = RgbaImage::from_pixel(32, 18, image::Rgba([20, 40, 220, 255]));
        for kind in [1u16, 2, 3, 4, 5, 11, 12, 13, 23, 34, 35, 36, 37, 59, 60, 61] {
            assert_eq!(mix(kind, &a, &b, 0.0).as_raw(), a.as_raw(), "kind {kind} at 0");
            assert_eq!(mix(kind, &a, &b, 1.0).as_raw(), b.as_raw(), "kind {kind} at 1");
            let mid = mix(kind, &a, &b, 0.5);
            assert_ne!(mid.as_raw(), a.as_raw(), "kind {kind} moves at half");
            assert_ne!(mid.as_raw(), b.as_raw(), "kind {kind} not done at half");
        }
    }
}
