//! Tiny CPU previews for the 0.3.1 animation tiles (text "Aa" and a small
//! video scene). Uses the same `anim::Fx` values as the preview and export,
//! so a tile shows exactly what the preset does. Plain math, no files.

use crate::anim::{eval_loop, eval_slot, Fx, FxDef};
use crate::art::rotate_hue_rgb;
use crate::art::FONT_BYTES;
use std::sync::OnceLock;

/// Alpha mask of "Aa" at the requested logical size, cached for 4 sizes.
fn aa_mask(w: usize, h: usize) -> &'static [f32] {
    // Cache by (w, h) in a small leak-free table.
    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<(usize, usize), &'static [f32]>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(map) = cache.lock() {
        if let Some(m) = map.get(&(w, h)) {
            return m;
        }
    }
    let mask: &'static [f32] = build_aa_mask(w, h).leak();
    if let Ok(mut map) = cache.lock() {
        map.insert((w, h), mask);
    }
    mask
}

fn build_aa_mask(w: usize, h: usize) -> Vec<f32> {
    let font = fontdue::Font::from_bytes(FONT_BYTES, fontdue::FontSettings::default());
    let mut mask = vec![0.0f32; w * h];
    let Ok(font) = font else {
        return mask;
    };
    // Fit "Aa" into the box with a small margin.
    let target_h = (h as f32 * 0.52).max(8.0);
    let px = target_h / 0.72;
    let (ma, mb) = {
        let (a, _) = font.rasterize('A', px);
        let (b, _) = font.rasterize('a', px);
        (a, b)
    };
    let gap = (px * 0.04).max(1.0);
    let total_w = ma.width as f32 + gap + mb.width as f32;
    let x0 = (w as f32 - total_w) / 2.0;
    let base_y = ((h as f32 - target_h) / 2.0 + target_h * 0.93).round();
    let place = |out: &mut Vec<f32>, ch: char, ox: f32| {
        let (r, m) = font.rasterize(ch, px);
        for gy in 0..r.height {
            for gx in 0..r.width {
                let a = m[gy * r.width + gx] as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let dx = ox + r.xmin as f32 + gx as f32;
                let dy = base_y - r.height as f32 + r.ymin as f32 + gy as f32;
                let ix = dx.round() as i32;
                let iy = dy.round() as i32;
                if ix < 0 || iy < 0 || ix >= w as i32 || iy >= h as i32 {
                    continue;
                }
                let idx = iy as usize * w + ix as usize;
                out[idx] = out[idx].max(a);
            }
        }
    };
    place(&mut mask, 'A', x0);
    place(&mut mask, 'a', x0 + ma.width as f32 + gap);
    mask
}

/// Small landscape scene (sky, sun, two hills, ground) as straight RGB.
fn scene(w: usize, h: usize) -> Vec<[u8; 3]> {
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let v = (y as f32 + 0.5) / h as f32;
            // Sky gradient.
            let t = (v / 0.8).clamp(0.0, 1.0);
            let mut c = [
                40.0 + (108.0 - 40.0) * t,
                62.0 + (142.0 - 62.0) * t,
                92.0 + (170.0 - 92.0) * t,
            ];
            // Sun with a soft edge.
            let du = u - 0.74;
            let dv = (v - 0.24) * (h as f32 / w as f32) * 1.0;
            let sd = (du * du + (v - 0.24) * (v - 0.24) * 1.6).sqrt();
            let _ = dv;
            if sd < 0.14 {
                let k = ((0.14 - sd) / 0.02).clamp(0.0, 1.0);
                c = [
                    c[0] + (255.0 - c[0]) * k,
                    c[1] + (196.0 - c[1]) * k,
                    c[2] + (92.0 - c[2]) * k,
                ];
            }
            // Far hill (left).
            let h1 = 0.66 - 0.32 * (1.0 - ((u - 0.30) / 0.36).abs()).max(0.0);
            if v > h1 {
                let shade = 1.0 - 0.25 * (v - h1) / 0.34;
                c = [52.0 * shade, 78.0 * shade, 94.0 * shade];
            }
            // Near hill (right).
            let h2 = 0.74 - 0.28 * (1.0 - ((u - 0.76) / 0.34).abs()).max(0.0);
            if v > h2 {
                let shade = 1.0 - 0.22 * (v - h2) / 0.26;
                c = [74.0 * shade, 126.0 * shade, 98.0 * shade];
            }
            // Ground strip.
            if v > 0.86 {
                c = [34.0, 52.0, 44.0];
            }
            out[y * w + x] = [
                c[0].clamp(0.0, 255.0) as u8,
                c[1].clamp(0.0, 255.0) as u8,
                c[2].clamp(0.0, 255.0) as u8,
            ];
        }
    }
    out
}

fn base_rgba(kind_clip: bool, w: usize, h: usize) -> Vec<f32> {
    // RGBA straight, 0..255.
    let mut out = vec![0.0f32; w * h * 4];
    if kind_clip {
        let sc = scene(w, h);
        for (i, c) in sc.iter().enumerate() {
            out[i * 4] = c[0] as f32;
            out[i * 4 + 1] = c[1] as f32;
            out[i * 4 + 2] = c[2] as f32;
            out[i * 4 + 3] = 255.0;
        }
    } else {
        let mask = aa_mask(w, h);
        for (i, a) in mask.iter().enumerate() {
            out[i * 4] = 255.0;
            out[i * 4 + 1] = 255.0;
            out[i * 4 + 2] = 255.0;
            out[i * 4 + 3] = a * 255.0;
        }
    }
    out
}

/// Render one tile preview with the given effect.
pub fn tile_image(kind_clip: bool, fx: &Fx, w: usize, h: usize) -> Vec<u8> {
    let src = base_rgba(kind_clip, w, h);
    let mut out = vec![0u8; w * h * 4];
    let (wf, hf) = (w as f32, h as f32);
    let zoom = fx.zoom.max(0.02);
    let sx = (zoom * fx.sx).max(0.004);
    let sy = (zoom * fx.sy).max(0.004);
    let theta = fx.rot.to_radians();
    let (sn, cs) = theta.sin_cos();
    let shear = if kind_clip { 0.0 } else { -fx.skew.to_radians().tan() };
    let cx = wf / 2.0 + fx.dx * wf;
    let cy = hf / 2.0 + fx.dy * hf;
    let blur = fx.blur * 0.22;
    let mut taps: Vec<(f32, f32, f32)> = Vec::new();
    if blur > 0.6 {
        let r = blur.min(9.0);
        let d = r * std::f32::consts::FRAC_1_SQRT_2;
        let wgt = 1.0 / 9.0;
        taps.extend_from_slice(&[
            (0.0, 0.0, wgt),
            (r, 0.0, wgt),
            (-r, 0.0, wgt),
            (0.0, r, wgt),
            (0.0, -r, wgt),
            (d, d, wgt),
            (-d, d, wgt),
            (d, -d, wgt),
            (-d, -d, wgt),
        ]);
    } else {
        taps.push((0.0, 0.0, 1.0));
    }
    let bright = fx.bright * 255.0;
    let reveal = fx.reveal;
    for y in 0..h {
        for x in 0..w {
            let dx0 = x as f32 + 0.5 - cx;
            let dy0 = y as f32 + 0.5 - cy;
            let mut acc = [0.0f32; 4];
            for &(tx, ty, tw) in &taps {
                let ux = dx0 + tx;
                let uy = dy0 + ty;
                let rx = ux * cs + uy * sn;
                let ry = -ux * sn + uy * cs;
                let mut lx = rx / sx;
                let ly = ry / sy;
                if shear != 0.0 {
                    lx -= shear * ly;
                }
                let sx_f = lx + wf / 2.0 - 0.5;
                let sy_f = ly + hf / 2.0 - 0.5;
                if sx_f < -1.0 || sy_f < -1.0 || sx_f > wf || sy_f > hf {
                    continue;
                }
                // Source-space wipe and typewriter reveal.
                if let Some((dir, size)) = fx.wipe {
                    let u = sx_f / wf;
                    let v = sy_f / hf;
                    let ok = match dir {
                        1 => u <= size,
                        2 => u >= 1.0 - size,
                        3 => v <= size,
                        _ => v >= 1.0 - size,
                    };
                    if !ok {
                        continue;
                    }
                }
                if !kind_clip && reveal < 0.999 && (sx_f / wf) > reveal {
                    continue;
                }
                let ix = sx_f.floor() as i32;
                let iy = sy_f.floor() as i32;
                let fxr = sx_f - ix as f32;
                let fyr = sy_f - iy as f32;
                for (ox2, oy2, wgt) in [
                    (0, 0, (1.0 - fxr) * (1.0 - fyr)),
                    (1, 0, fxr * (1.0 - fyr)),
                    (0, 1, (1.0 - fxr) * fyr),
                    (1, 1, fxr * fyr),
                ] {
                    let px = ix + ox2;
                    let py = iy + oy2;
                    if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 || wgt <= 0.0 {
                        continue;
                    }
                    let si = (py as usize * w + px as usize) * 4;
                    let a = src[si + 3] / 255.0;
                    let w2 = wgt * tw * a;
                    acc[0] += src[si] * w2;
                    acc[1] += src[si + 1] * w2;
                    acc[2] += src[si + 2] * w2;
                    acc[3] += a * wgt * tw;
                }
            }
            let a = (acc[3] * fx.alpha).clamp(0.0, 1.0);
            if a <= 0.004 {
                continue;
            }
            let mut col = [
                acc[0] / acc[3].max(1e-5) + bright,
                acc[1] / acc[3].max(1e-5) + bright,
                acc[2] / acc[3].max(1e-5) + bright,
            ];
            for c in col.iter_mut() {
                *c = c.clamp(0.0, 255.0);
            }
            if fx.hue.abs() > 0.5 {
                col = rotate_hue_rgb(col, fx.hue);
            }
            let di = (y * w + x) * 4;
            out[di] = col[0].round().clamp(0.0, 255.0) as u8;
            out[di + 1] = col[1].round().clamp(0.0, 255.0) as u8;
            out[di + 2] = col[2].round().clamp(0.0, 255.0) as u8;
            out[di + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

/// Fx for a tile at preview progress. `sub`: 0 In, 1 Out, 2 Loop.
pub fn tile_fx(def: &FxDef, sub: u8, t: f32) -> Fx {
    match sub {
        0 => {
            // Play the In animation twice per second, with a short rest at the end.
            let cycle = 1.25f32;
            let ph = (t % cycle) / cycle;
            let p = (ph / 0.8).clamp(0.0, 1.0);
            let e = crate::anim::ease(0, p);
            eval_slot(def, p, e, 0.6, false)
        }
        1 => {
            let cycle = 1.25f32;
            let ph = (t % cycle) / cycle;
            let p = ((ph - 0.2) / 0.8).clamp(0.0, 1.0);
            let e = crate::anim::ease(0, p);
            eval_slot(def, p, e, 0.6, true)
        }
        _ => eval_loop(def, t, 1.6),
    }
}

/// Pair preview (In + Out) for the video Mix tiles.
pub fn tile_combo_fx(in_def: &FxDef, out_def: &FxDef, t: f32) -> Fx {
    let cycle = 2.4f32;
    let ph = (t % cycle) / cycle;
    // 0..0.35: play In; 0.5..0.85: play Out; else hold.
    let mut fx = Fx::IDENTITY;
    if ph < 0.42 {
        let p = (ph / 0.36).clamp(0.0, 1.0);
        fx = eval_slot(in_def, p, crate::anim::ease(0, p), 0.6, false);
    } else if ph > 0.52 {
        let p = ((ph - 0.52) / 0.36).clamp(0.0, 1.0);
        fx = eval_slot(out_def, p, crate::anim::ease(0, p), 0.6, true);
    }
    fx
}
