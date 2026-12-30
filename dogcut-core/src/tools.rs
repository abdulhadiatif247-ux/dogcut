//! DogCut 0.3.2 video tools: speed curves, masks, picture adjust and audio
//! effect filters. All plain math, no models. The preview and the exporter
//! use the same parameter tables from this module.

use crate::model::Clip;

// ---------------------------------------------------------------------------
// Speed curves
// ---------------------------------------------------------------------------

pub const CURVE_NAMES: [&str; 6] = ["None", "Montage", "Hero", "Bullet", "Jump", "Custom"];

/// Default points for a new custom speed curve (slow, fast, slow).
pub fn default_speed_points() -> Vec<f32> {
    vec![0.6, 1.8, 0.6]
}

/// Relative speed of a piecewise straight curve at timeline fraction u.
pub fn point_speed_at(points: &[f32], u: f32) -> f32 {
    if points.is_empty() {
        return 1.0;
    }
    let u = u.clamp(0.0, 1.0);
    let n = points.len();
    if n == 1 {
        return points[0].clamp(0.08, 8.0);
    }
    let pos = u * (n - 1) as f32;
    let k = (pos.floor() as usize).min(n - 2);
    let f = pos - k as f32;
    let a = points[k].clamp(0.08, 8.0);
    let b = points[k + 1].clamp(0.08, 8.0);
    a + (b - a) * f
}

/// Eight timeline weights from a 3 to 5 point speed curve, average 1.0.
pub fn weights_from_points(points: &[f32]) -> [f32; 8] {
    let mut w = [1.0f32; 8];
    for (i, v) in w.iter_mut().enumerate() {
        let u = (i as f32 + 0.5) / 8.0;
        *v = point_speed_at(points, u);
    }
    let sum: f32 = w.iter().sum();
    if sum > 0.0 {
        for v in w.iter_mut() {
            *v *= 8.0 / sum;
        }
    }
    w
}

/// The curve weights a clip uses. Presets come from the table above; a custom
/// curve (5) comes from its own 3 to 5 points.
pub fn clip_curve_weights(clip: &Clip) -> [f32; 8] {
    if clip.speed_curve == 5 {
        let pts = if (3..=5).contains(&clip.speed_points.len()) {
            clip.speed_points.clone()
        } else {
            default_speed_points()
        };
        weights_from_points(&pts)
    } else {
        curve_weights(clip.speed_curve, clip.speed_ramp)
    }
}

/// Source fraction at timeline fraction u for fixed weights.
pub fn weights_fraction_at(w: &[f32; 8], u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    let pos = u * 8.0;
    let k = (pos.floor() as usize).min(7);
    let frac = pos - k as f32;
    let mut cum = 0.0f32;
    for v in w.iter().take(k) {
        cum += *v;
    }
    ((cum + frac * w[k]) / 8.0).clamp(0.0, 1.0)
}

/// Timeline fraction for a source fraction with fixed weights.
pub fn weights_for_source(w: &[f32; 8], v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0) * 8.0;
    let mut cum = 0.0f32;
    for (k, wk) in w.iter().enumerate() {
        if v <= cum + *wk || k == 7 {
            let frac = ((v - cum) / wk.max(0.0001)).clamp(0.0, 1.0);
            return ((k as f32 + frac) / 8.0).clamp(0.0, 1.0);
        }
        cum += *wk;
    }
    1.0
}

/// Eight equal timeline slices. Values are speed multipliers, normalized so
/// the average is 1.0. That keeps the clip length unchanged while the timing
/// inside the clip really changes.
pub fn curve_weights(curve: u8, ramp: f32) -> [f32; 8] {
    let mut w = match curve {
        1 => [2.4, 0.55, 2.8, 0.55, 2.4, 0.55, 2.8, 0.55],
        2 => [0.4, 0.4, 1.2, 2.4, 2.8, 2.0, 0.6, 0.4],
        3 => [2.2, 1.6, 0.5, 0.2, 0.2, 0.5, 1.8, 2.4],
        4 => [3.6, 3.0, 2.0, 1.0, 0.6, 0.45, 0.45, 0.5],
        5 => {
            let r = ramp.clamp(-1.0, 1.0);
            let mut a = [1.0f32; 8];
            for (i, v) in a.iter_mut().enumerate() {
                let u = (i as f32 + 0.5) / 8.0;
                *v = 2.0f32.powf(r * (2.0 * u - 1.0));
            }
            a
        }
        _ => [1.0; 8],
    };
    let sum: f32 = w.iter().sum();
    if sum > 0.0 {
        for v in w.iter_mut() {
            *v *= 8.0 / sum;
        }
    }
    w
}

/// Source fraction (0..1) used at timeline fraction u (0..1).
pub fn source_fraction_at(curve: u8, ramp: f32, u: f32) -> f32 {
    let w = curve_weights(curve, ramp);
    weights_fraction_at(&w, u)
}

/// Timeline fraction (0..1) for a source fraction (0..1).
pub fn timeline_fraction_for_source(curve: u8, ramp: f32, v: f32) -> f32 {
    let w = curve_weights(curve, ramp);
    weights_for_source(&w, v)
}

/// Source offset in seconds inside the clip for a local timeline time.
pub fn source_offset_for_local(clip: &Clip, local: f64) -> f64 {
    let dur = clip.duration.max(0.0001);
    let speed = clip.speed.clamp(0.05, 10.0) as f64;
    if clip.speed_curve == 0 {
        return local * speed;
    }
    let u = (local / dur).clamp(0.0, 1.0) as f32;
    let w = clip_curve_weights(clip);
    let frac = weights_fraction_at(&w, u);
    frac as f64 * clip.source_span()
}

/// Local timeline time for a source offset in seconds. Used by the exporter.
pub fn local_for_source_offset(clip: &Clip, src_off: f64) -> f64 {
    let span = clip.source_span().max(0.0001);
    if clip.speed_curve == 0 {
        return src_off / clip.speed.clamp(0.05, 10.0) as f64;
    }
    let v = (src_off / span).clamp(0.0, 1.0) as f32;
    let w = clip_curve_weights(clip);
    let u = weights_for_source(&w, v);
    u as f64 * clip.duration
}

/// FFmpeg `setpts` value (without the trailing /TB) that remaps source time T
/// (seconds, after PTS-STARTPTS) onto the clip timeline.
pub fn video_remap_expr(clip: &Clip, src_len: f64) -> Option<String> {
    if clip.speed_curve == 0 {
        return None;
    }
    let dur = clip.duration.max(0.0001);
    let src_len = src_len.max(0.0001);
    let w = clip_curve_weights(clip);
    let mut cum = 0.0f32;
    let mut parts: Vec<(f64, String)> = Vec::new();
    for k in 0..8usize {
        let v_k = cum / 8.0;
        cum += w[k];
        let t_k = v_k as f64 * src_len;
        let u_k = k as f32 / 8.0;
        // out = dur * (k/8 + (T/src_len - v_k) / w_k)
        let a = 1.0 / (w[k] as f64 * src_len);
        let b = dur * (u_k as f64 - v_k as f64 / w[k] as f64);
        parts.push((t_k, format!("({a:.6}*T+{b:.6})")));
    }
    let mut expr = parts[7].1.clone();
    for k in (0..7).rev() {
        expr = format!("if(lt(T,{:.6}),{},{})", parts[k + 1].0, parts[k].1, expr);
    }
    Some(expr)
}

/// Audio timeline segments: (source offset, source length, playback speed).
pub fn audio_curve_segments(clip: &Clip) -> Vec<(f64, f64, f32)> {
    let span = clip.source_span().max(0.0001);
    let speed = clip.speed.clamp(0.05, 10.0);
    if clip.speed_curve == 0 {
        return vec![(0.0, span, speed)];
    }
    let w = clip_curve_weights(clip);
    let mut cum = 0.0f32;
    let mut out = Vec::with_capacity(8);
    for wk in w.iter() {
        let start = cum as f64 / 8.0 * span;
        let len = *wk as f64 / 8.0 * span;
        cum += *wk;
        out.push((start, len.max(0.001), (speed * *wk).clamp(0.05, 40.0)));
    }
    out
}

// ---------------------------------------------------------------------------
// Masks
// ---------------------------------------------------------------------------

pub const MASK_NAMES: [&str; 8] = [
    "None", "Linear", "Mirror", "Circle", "Rectangle", "Heart", "Star", "Triangle",
];

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 + 1e-5 {
        if edge0 > edge1 + 1e-5 {
            // Reversed edges: 1 inside, 0 outside.
            let t = ((x - edge1) / (edge0 - edge1)).clamp(0.0, 1.0);
            return 1.0 - t * t * (3.0 - 2.0 * t);
        }
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Alpha (0..1) of the clip mask at a normalized frame point (nx, ny).
/// `aspect` is frame width / height so circles and stars stay round.
pub fn mask_alpha_at(clip: &Clip, aspect: f32, nx: f32, ny: f32) -> f32 {
    let shape = clip.mask_shape;
    if shape == 0 {
        return 1.0;
    }
    let theta = clip.mask_rot.to_radians();
    let (sn, cs) = theta.sin_cos();
    // Rotate in frame-height units so circles stay round in pixels.
    let dx = (nx - clip.mask_x) * aspect;
    let dy = ny - clip.mask_y;
    let x = dx * cs + dy * sn;
    let y = -dx * sn + dy * cs;
    let hw = (clip.mask_w.clamp(0.02, 2.0) * aspect * 0.5).max(0.005);
    let hh = (clip.mask_h.clamp(0.02, 2.0) * 0.5).max(0.005);
    let feather = clip.mask_feather.clamp(0.0, 1.0);
    let soft = (feather * 0.30 * hh.min(hw) + 0.0008).max(0.0008);
    let mut a;
    match shape {
        1 => {
            // Linear: half plane left of the centre point, softness from
            // feather and width.
            let s = (0.015 + feather * 0.35) * (0.35 + clip.mask_w.clamp(0.0, 1.0) * 0.65);
            a = smoothstep(s, -s, x);
        }
        2 => {
            // Mirror: symmetric superellipse (two mirrored lobes).
            let ax = x.abs() / hw;
            let ay = y.abs() / hh;
            let r = (ax.powf(2.4) + ay.powf(2.4)).powf(1.0 / 2.4);
            a = smoothstep(soft, -soft, (r - 1.0) * hh.min(hw));
        }
        3 => {
            let r = ((x / hw).powi(2) + (y / hh).powi(2)).sqrt();
            a = smoothstep(soft, -soft, (r - 1.0) * hh.min(hw));
        }
        4 => {
            let d = (x.abs() - hw).max(y.abs() - hh);
            a = smoothstep(soft, -soft, d);
        }
        5 => {
            // Heart curve: (x^2 + y^2 - 1)^3 - x^2 y^3 = 0.
            let px = x / hw;
            let py = -(y / hh);
            let f = (px * px + py * py - 1.0).powi(3) - px * px * py * py * py;
            let eps = 0.02 + feather * 0.7;
            a = smoothstep(eps, -eps, f);
        }
        6 => {
            // Five point star.
            let px = x / hw;
            let py = y / hh;
            let rt = (px * px + py * py).sqrt();
            let ang = py.atan2(px) + std::f32::consts::FRAC_PI_2;
            let rad = 0.62 + 0.38 * (5.0 * ang).cos();
            a = smoothstep(soft, -soft, (rt - rad) * hh.min(hw));
        }
        _ => {
            // Triangle pointing up.
            let px = x / hw;
            let py = y / hh;
            let d = (px.abs() - 0.85 * (py + 1.0) / 1.7)
                .max(py - 0.75)
                .max(-py - 1.0);
            a = smoothstep(soft, -soft, d * hh.min(hw));
        }
    }
    if clip.mask_invert {
        a = 1.0 - a;
    }
    a.clamp(0.0, 1.0)
}

/// Full mask matte for a w x h frame, as 8-bit gray values. None when off.
pub fn mask_matte(clip: &Clip, w: u32, h: u32) -> Option<Vec<u8>> {
    if clip.mask_shape == 0 || w == 0 || h == 0 {
        return None;
    }
    let aspect = w as f32 / h as f32;
    let mut out = vec![0u8; (w as usize) * (h as usize)];
    for y in 0..h {
        let ny = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let nx = (x as f32 + 0.5) / w as f32;
            let a = mask_alpha_at(clip, aspect, nx, ny);
            out[(y * w + x) as usize] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Some(out)
}

/// Write the mask matte as a gray PNG for FFmpeg alphamerge.
pub fn write_mask_png(clip: &Clip, w: u32, h: u32, path: &std::path::Path) -> Result<bool, String> {
    let Some(bytes) = mask_matte(clip, w, h) else {
        return Ok(false);
    };
    let img = image::GrayImage::from_raw(w, h, bytes).ok_or("Could not build mask image.")?;
    img.save(path).map_err(|e| format!("Could not write mask image: {e}"))?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Picture adjust
// ---------------------------------------------------------------------------

fn curve_points(clip: &Clip) -> (f32, f32) {
    let sh = clip.adjust_shadows.clamp(-1.0, 1.0);
    let hi = clip.adjust_highlights.clamp(-1.0, 1.0);
    let y1 = (0.25 + sh * 0.20).clamp(0.03, 0.97);
    let y2 = (0.75 + hi * 0.20).clamp(0.03, 0.97);
    (y1, y2)
}

#[inline]
fn curve_eval(v: f32, y1: f32, y2: f32) -> f32 {
    let x = v.clamp(0.0, 1.0);
    if x < 0.25 {
        x / 0.25 * y1
    } else if x < 0.75 {
        y1 + (x - 0.25) / 0.5 * (y2 - y1)
    } else {
        y2 + (x - 0.75) / 0.25 * (1.0 - y2)
    }
}

/// 0.4.13 true when any colour curve is not the identity line.
pub fn curves_active(curves: &[[[f32; 2]; 3]; 4]) -> bool {
    curves.iter().any(|ch| ch.iter().any(|p| (p[1] - p[0]).abs() > 0.002))
}

fn eval_curve_knots(points: &[[f32; 2]; 3], x: f32) -> f32 {
    // Knots: fixed (0,0), three interior points sorted by x, fixed (1,1).
    let mut knots: Vec<(f32, f32)> = Vec::with_capacity(5);
    knots.push((0.0, 0.0));
    for p in points {
        let px = p[0].clamp(0.001, 0.999);
        let py = p[1].clamp(0.0, 1.0);
        if let Some(last) = knots.last() {
            if px <= last.0 + 0.001 {
                continue;
            }
        }
        knots.push((px, py));
    }
    knots.push((1.0, 1.0));
    let x = x.clamp(0.0, 1.0);
    for pair in knots.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if x <= x1 {
            let t = ((x - x0) / (x1 - x0).max(1e-6)).clamp(0.0, 1.0);
            return (y0 + (y1 - y0) * t).clamp(0.0, 1.0);
        }
    }
    1.0
}

/// 0.4.13 sample a curve for drawing the editor graph.
pub fn curve_preview_value(points: &[[f32; 2]; 3], x: f32) -> f32 {
    eval_curve_knots(points, x)
}

fn curve_lut(points: &[[f32; 2]; 3]) -> [f32; 256] {
    let mut out = [0.0f32; 256];
    for (i, v) in out.iter_mut().enumerate() {
        *v = eval_curve_knots(points, i as f32 / 255.0) * 255.0;
    }
    out
}

/// 0.4.13 FFmpeg curves filter for user colour curves, or None when identity.
pub fn color_curve_filter(curves: &[[[f32; 2]; 3]; 4]) -> Option<String> {
    if !curves_active(curves) {
        return None;
    }
    let names = ["all", "r", "g", "b"];
    let mut parts: Vec<String> = Vec::new();
    for (ci, name) in names.iter().enumerate() {
        let ch = &curves[ci];
        if !ch.iter().any(|p| (p[1] - p[0]).abs() > 0.002) {
            continue;
        }
        let mut pts = vec!["0/0".to_string()];
        for p in ch {
            pts.push(format!("{:.4}/{:.4}", p[0].clamp(0.001, 0.999), p[1].clamp(0.0, 1.0)));
        }
        pts.push("1/1".to_string());
        parts.push(format!("{name}='{}'", pts.join(" ")));
    }
    if parts.is_empty() {
        None
    } else {
        Some(format!("curves={}", parts.join(":")))
    }
}

/// Full picture adjust on RGBA bytes. Preview and keyed export use this same
/// function so the values match.
pub fn apply_adjust_rgba(buf: &mut [u8], w: u32, h: u32, clip: &Clip) {
    let n = (w as usize) * (h as usize);
    if n == 0 || buf.len() < n * 4 {
        return;
    }
    let exposure = clip.adjust_exposure.clamp(-2.0, 2.0);
    let temp = clip.adjust_temp.clamp(-1.0, 1.0);
    let tint = clip.adjust_tint.clamp(-1.0, 1.0);
    let brightness = clip.brightness.clamp(-0.5, 0.5);
    let contrast = clip.contrast.clamp(0.1, 3.0);
    let saturation = clip.saturation.clamp(0.0, 3.0);
    let (y1, y2) = curve_points(clip);
    let curve_on = (y1 - 0.25).abs() > 0.002 || (y2 - 0.75).abs() > 0.002;
    let vig = clip.adjust_vignette.clamp(0.0, 1.0);
    let curves_on = curves_active(&clip.color_curves);
    let color_on = curves_on
        || exposure.abs() > 0.001
        || temp.abs() > 0.001
        || tint.abs() > 0.001
        || brightness.abs() > 0.001
        || (contrast - 1.0).abs() > 0.001
        || (saturation - 1.0).abs() > 0.001
        || curve_on;
    if color_on {
        let luts = if curves_on {
            Some([
                curve_lut(&clip.color_curves[0]),
                curve_lut(&clip.color_curves[1]),
                curve_lut(&clip.color_curves[2]),
                curve_lut(&clip.color_curves[3]),
            ])
        } else {
            None
        };
        let gain = 2.0f32.powf(exposure);
        let lr = 1.0 + temp * 0.25 + tint * 0.10;
        let lg = 1.0 - tint * 0.25;
        let lb = 1.0 - temp * 0.25 + tint * 0.10;
        let b = brightness * 255.0;
        let wf = w as f32;
        let hf = h as f32;
        for y in 0..h {
            for x in 0..w {
                let o = ((y as usize) * (w as usize) + x as usize) * 4;
                let mut r = buf[o] as f32;
                let mut g = buf[o + 1] as f32;
                let mut bl = buf[o + 2] as f32;
                if exposure.abs() > 0.001 {
                    r *= gain;
                    g *= gain;
                    bl *= gain;
                }
                if temp.abs() > 0.001 || tint.abs() > 0.001 {
                    r *= lr;
                    g *= lg;
                    bl *= lb;
                }
                if brightness.abs() > 0.001 || (contrast - 1.0).abs() > 0.0001 {
                    r = (r - 128.0) * contrast + 128.0 + b;
                    g = (g - 128.0) * contrast + 128.0 + b;
                    bl = (bl - 128.0) * contrast + 128.0 + b;
                }
                if curve_on {
                    r = curve_eval(r / 255.0, y1, y2) * 255.0;
                    g = curve_eval(g / 255.0, y1, y2) * 255.0;
                    bl = curve_eval(bl / 255.0, y1, y2) * 255.0;
                }
                if let Some(lut) = &luts {
                    let idx = |v: f32| v.clamp(0.0, 255.0) as usize;
                    r = lut[0][idx(r)];
                    g = lut[0][idx(g)];
                    bl = lut[0][idx(bl)];
                    r = lut[1][idx(r)];
                    g = lut[2][idx(g)];
                    bl = lut[3][idx(bl)];
                }
                if (saturation - 1.0).abs() > 0.0001 {
                    let luma = 0.299 * r + 0.587 * g + 0.114 * bl;
                    r = luma + (r - luma) * saturation;
                    g = luma + (g - luma) * saturation;
                    bl = luma + (bl - luma) * saturation;
                }
                if vig > 0.001 {
                    let dx = (x as f32 + 0.5) / wf - 0.5;
                    let dy = (y as f32 + 0.5) / hf - 0.5;
                    let rr = (dx * dx + dy * dy).sqrt() / std::f32::consts::FRAC_1_SQRT_2;
                    let k = 1.0 - vig * 0.90 * smoothstep(0.30, 0.80, rr);
                    r *= k;
                    g *= k;
                    bl *= k;
                }
                buf[o] = r.round().clamp(0.0, 255.0) as u8;
                buf[o + 1] = g.round().clamp(0.0, 255.0) as u8;
                buf[o + 2] = bl.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    if clip.adjust_sharpen > 0.01 {
        let a = clip.adjust_sharpen.clamp(0.0, 1.0) * 1.4;
        let src = buf.to_vec();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let o = ((y as usize) * (w as usize) + x as usize) * 4;
                for c in 0..3 {
                    let at = |xx: i32, yy: i32| -> f32 {
                        let xx = xx.clamp(0, w as i32 - 1) as usize;
                        let yy = yy.clamp(0, h as i32 - 1) as usize;
                        src[(yy * w as usize + xx) * 4 + c] as f32
                    };
                    let center = at(x, y);
                    let nb = (at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1)) * 0.25;
                    buf[o + c] = (center + a * (center - nb)).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    if clip.sharpen > 0.01 {
        let a = clip.sharpen.clamp(0.0, 1.0) * 2.0;
        let src = buf.to_vec();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let o = ((y as usize) * (w as usize) + x as usize) * 4;
                for c in 0..3 {
                    let at = |xx: i32, yy: i32| -> f32 {
                        let xx = xx.clamp(0, w as i32 - 1) as usize;
                        let yy = yy.clamp(0, h as i32 - 1) as usize;
                        src[(yy * w as usize + xx) * 4 + c] as f32
                    };
                    let center = at(x, y);
                    let nb = (at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1)) * 0.25;
                    buf[o + c] = (center + a * (center - nb)).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    if clip.blur > 0.05 {
        let radius = ((clip.blur * h as f32 / 1080.0).round() as i32).clamp(1, 24) as usize;
        crate::keyer::blur_rgba_pub(buf, w as usize, h as usize, radius);
    }
}

/// 0.4.10 stabilize preview pass: plain math. Crop a small border and scale it
/// back to calm small shakes. Strength 0..1 gives 0..8 percent crop.
pub fn apply_stabilize_rgba(img: &mut image::RgbaImage, strength: f32) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 {
        return;
    }
    let (w, h) = img.dimensions();
    if w < 8 || h < 8 {
        return;
    }
    let k = 1.0 + s * 0.08;
    let cw = ((w as f32 / k).round() as u32).clamp(4, w);
    let ch = ((h as f32 / k).round() as u32).clamp(4, h);
    let cx = (w - cw) / 2;
    let cy = (h - ch) / 2;
    let crop = image::imageops::crop_imm(img, cx, cy, cw, ch).to_image();
    *img = image::imageops::resize(&crop, w, h, image::imageops::FilterType::Lanczos3);
}

/// FFmpeg reshape of the sharpen / stabilize tools (export).
pub fn video_tool_filters(clip: &Clip) -> Vec<String> {
    let mut out = Vec::new();
    if clip.sharpen > 0.01 {
        out.push(format!("unsharp=5:5:{:.4}:3:3:0", clip.sharpen.clamp(0.0, 1.0) * 2.0));
    }
    if clip.stabilize > 0.01 {
        let s = clip.stabilize.clamp(0.0, 1.0);
        let r = (4.0 + s * 20.0).round() as i32;
        out.push(format!("deshake=rx={r}:ry={r}:edge=clamp"));
    }
    out
}

/// FFmpeg filters that match `apply_adjust_rgba` for normal (non-keyed) clips.
pub fn adjust_filters(clip: &Clip) -> Vec<String> {
    let mut out = Vec::new();
    let exposure = clip.adjust_exposure.clamp(-2.0, 2.0);
    if exposure.abs() > 0.001 {
        out.push(format!("exposure=exposure={exposure:.4}:black=0"));
    }
    let temp = clip.adjust_temp.clamp(-1.0, 1.0);
    let tint = clip.adjust_tint.clamp(-1.0, 1.0);
    if temp.abs() > 0.001 || tint.abs() > 0.001 {
        out.push(format!(
            "colorbalance=rs={:.4}:gs={:.4}:bs={:.4}:rm={:.4}:gm={:.4}:bm={:.4}:rh={:.4}:gh={:.4}:bh={:.4}",
            temp * 0.32 + tint * 0.12,
            -tint * 0.36,
            -temp * 0.32 + tint * 0.12,
            temp * 0.26 + tint * 0.10,
            -tint * 0.30,
            -temp * 0.26 + tint * 0.10,
            temp * 0.14 + tint * 0.05,
            -tint * 0.16,
            -temp * 0.14 + tint * 0.05
        ));
    }
    let b = clip.brightness.clamp(-0.5, 0.5);
    let ct = clip.contrast.clamp(0.1, 3.0);
    if b.abs() > 0.001 || (ct - 1.0).abs() > 0.001 {
        out.push(format!("eq=brightness={b:.4}:contrast={ct:.4}"));
    }
    let (y1, y2) = curve_points(clip);
    if (y1 - 0.25).abs() > 0.002 || (y2 - 0.75).abs() > 0.002 {
        out.push(format!(
            "curves=all='0/0 0.25/{y1:.4} 0.75/{y2:.4} 1/1'"
        ));
    }
    if let Some(cf) = color_curve_filter(&clip.color_curves) {
        out.push(cf);
    }
    let sat = clip.saturation.clamp(0.0, 3.0);
    if (sat - 1.0).abs() > 0.001 {
        out.push(format!("eq=saturation={sat:.4}"));
    }
    let vig = clip.adjust_vignette.clamp(0.0, 1.0);
    if vig > 0.01 {
        out.push(format!("vignette=angle='{:.4}*PI/3'", vig));
    }
    let sharp = clip.adjust_sharpen.clamp(0.0, 1.0);
    if sharp > 0.01 {
        out.push(format!("unsharp=5:5:{:.4}:3:3:0", sharp * 1.4));
    }
    if clip.blur > 0.05 {
        let r = clip.blur.clamp(0.1, 40.0);
        out.push(format!("boxblur={r:.3}:1"));
    }
    out
}

/// Extra audio filters for the Audio tab (export). Preview playback mirrors
/// these effects with light-weight Rust filters in audio.rs.
pub fn audio_fx_filters(clip: &Clip) -> Vec<String> {
    let mut out = Vec::new();
    let nr = clip.nr_amount.clamp(0.0, 1.0);
    if nr > 0.01 {
        out.push(format!("afftdn=nr={:.2}:nf=-40", nr * 30.0));
    }
    let voice = clip.voice_boost.clamp(0.0, 1.0);
    if voice > 0.01 {
        out.push(format!("equalizer=f=2600:t=q:w=1.4:g={:.2}", voice * 9.0));
    }
    let bass = clip.bass.clamp(0.0, 1.0);
    if bass > 0.01 {
        out.push(format!("bass=g={:.2}", bass * 12.0));
    }
    let treble = clip.treble.clamp(0.0, 1.0);
    if treble > 0.01 {
        out.push(format!("treble=g={:.2}", treble * 12.0));
    }
    let mid = clip.eq_mid.clamp(0.0, 1.0);
    if mid > 0.01 {
        out.push(format!("equalizer=f=1200:t=q:w=1.0:g={:.2}", mid * 12.0));
    }
    if clip.normalize {
        // Plain EBU R128 loudness normaliser in FFmpeg. Not a model.
        out.push("loudnorm=I=-16:TP=-1.5:LRA=11".into());
        out.push("aresample=48000".into());
    }
    let rev = clip.reverb.clamp(0.0, 1.0);
    if rev > 0.01 {
        out.push(format!(
            "aecho=0.8:{:.3}:{:.1}:{:.3}",
            0.55 + rev * 0.35,
            45.0 + rev * 35.0,
            0.12 + rev * 0.40
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_weights_average_one_and_change_timing() {
        for c in 0..6 {
            let w = curve_weights(c, 0.5);
            let sum: f32 = w.iter().sum();
            assert!((sum - 8.0).abs() < 0.01, "curve {c} not normalized");
        }
        let a = source_fraction_at(2, 0.0, 0.25);
        let b = source_fraction_at(0, 0.0, 0.25);
        assert!((b - 0.25).abs() < 1e-4);
        assert!((a - b).abs() > 0.02, "hero curve should change timing");
        let inv = timeline_fraction_for_source(2, 0.0, a);
        assert!((inv - 0.25).abs() < 0.01);
    }

    #[test]
    fn masks_cut_pixels_and_invert() {
        let mut p = crate::model::Project::new();
        let aid = p.add_asset(crate::model::Asset {
            id: 0,
            name: "a".into(),
            path: "a.mp4".into(),
            kind: crate::model::TrackKind::Video,
            duration: 2.0,
            width: 16,
            height: 9,
            fps: 30.0,
            has_audio: false,
            cache_key: "a".into(),
            is_image: false,
        });
        let cid = p.add_clip(0, aid, 0.0, 0.0, 1.0, 1.0).unwrap();
        let clip = p.clip_mut(cid).unwrap();
        clip.mask_shape = 3;
        clip.mask_w = 0.5;
        clip.mask_h = 0.5;
        clip.mask_feather = 0.0;
        let center = mask_alpha_at(clip, 16.0 / 9.0, 0.5, 0.5);
        let corner = mask_alpha_at(clip, 16.0 / 9.0, 0.02, 0.02);
        assert!(center > 0.9, "center should stay: {center}");
        assert!(corner < 0.1, "corner should be cut: {corner}");
        clip.mask_invert = true;
        assert!(mask_alpha_at(clip, 16.0 / 9.0, 0.5, 0.5) < 0.1);
        assert!(mask_alpha_at(clip, 16.0 / 9.0, 0.02, 0.02) > 0.9);
        let matte = mask_matte(clip, 64, 36).unwrap();
        assert_eq!(matte.len(), 64 * 36);
        assert!(matte.iter().any(|v| *v < 20));
        assert!(matte.iter().any(|v| *v > 200));
    }
}

#[cfg(test)]
mod custom_curve_tests {
    use super::*;

    #[test]
    fn custom_points_drive_weights_and_source_mapping() {
        let pts = vec![0.25, 2.0, 4.0, 0.5, 1.0];
        let w = weights_from_points(&pts);
        let sum: f32 = w.iter().sum();
        assert!((sum - 8.0).abs() < 0.001, "weights average to one");
        // First slice is slow, middle is fast, so the start uses less source.
        assert!(w[0] < w[3] && w[3] > w[6]);
        // A custom clip uses its own points, not the ramp fallback.
        let mut proj = crate::model::Project::new();
        let aid = proj.add_asset(crate::model::Asset {
            id: 0,
            name: "a".into(),
            path: "a.mp4".into(),
            kind: crate::model::TrackKind::Video,
            duration: 2.0,
            width: 16,
            height: 9,
            fps: 30.0,
            has_audio: true,
            cache_key: "cust".into(),
            is_image: false,
        });
        let cid = proj.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let clip = proj.clip_mut(cid).unwrap();
        clip.speed_points = pts.clone();
        clip.speed_curve = 5;
        clip.speed = 1.0;
        let cw = clip_curve_weights(clip);
        assert_eq!(cw, w);
        // Source mapping starts at zero and spans the whole source exactly.
        let a = source_offset_for_local(clip, 0.0);
        let b = source_offset_for_local(clip, 2.0);
        assert!(a.abs() < 1e-6 && (b - clip.source_span()).abs() < 1e-4);
        // Export audio slices cover the source in order with real speed changes.
        let segs = audio_curve_segments(clip);
        assert_eq!(segs.len(), 8);
        assert!(segs.iter().any(|s| s.2 > 1.2) && segs.iter().any(|s| s.2 < 0.8));
        // Default 3 point curve and 3 to 5 point limits.
        clip.speed_points.clear();
        assert_eq!(clip_curve_weights(clip), weights_from_points(&default_speed_points()));
    }
    #[test]
    fn color_curves_change_pixels_and_filters() {
        let mut p = crate::model::Project::new();
        let aid = p.add_asset(crate::model::Asset {
            id: 0,
            name: "a".into(),
            path: "a.mp4".into(),
            kind: crate::model::TrackKind::Video,
            duration: 2.0,
            width: 2,
            height: 2,
            fps: 30.0,
            has_audio: false,
            cache_key: "a".into(),
            is_image: false,
        });
        let cid = p.add_clip(0, aid, 0.0, 0.0, 1.0, 1.0).unwrap();
        let clip = p.clip_mut(cid).unwrap();
        let mut base = vec![128u8, 128, 128, 255, 200, 80, 40, 255, 40, 80, 200, 255, 10, 20, 30, 255];
        let orig = base.clone();
        apply_adjust_rgba(&mut base, 2, 2, clip);
        assert_eq!(base, orig, "identity curves must not change pixels");
        assert!(color_curve_filter(&clip.color_curves).is_none());
        assert!(adjust_filters(clip).iter().all(|f| !f.starts_with("curves=")));
        // Lift the Red channel with its middle point.
        clip.color_curves[1][2][1] = 0.95;
        let mut lifted = orig.clone();
        apply_adjust_rgba(&mut lifted, 2, 2, clip);
        assert_ne!(lifted, orig, "red curve must change pixels");
        assert!(lifted[4] > orig[4], "red pixel should get brighter");
        let fs = adjust_filters(clip);
        assert!(fs.iter().any(|f| f.contains("curves=") && f.contains("r='")), "filters: {fs:?}");
    }

}

// ---------------------------------------------------------------------------
// 0.4.14 Auto enhance: plain histogram and level math, no models.
// ---------------------------------------------------------------------------

/// Values set by Auto enhance. All are in the same units as the clip sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AutoEnhance {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub sharpen: f32,
    /// Linear volume gain for audio clips (1.0 = no change).
    pub gain: f32,
    pub has_video: bool,
    pub has_audio: bool,
}

/// Raw picture and sound numbers from one analysed clip.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnhanceStats {
    pub mean_luma: f32,
    pub luma_std: f32,
    pub mean_r: f32,
    pub mean_b: f32,
    pub chroma: f32,
    pub sharpness: f32,
    pub mean_db: Option<f32>,
}

/// Turn plain statistics into gentle slider values.
pub fn enhance_from_stats(s: &EnhanceStats, has_video: bool, has_audio: bool) -> AutoEnhance {
    let mut out = AutoEnhance { contrast: 1.0, saturation: 1.0, gain: 1.0, has_video, has_audio, ..Default::default() };
    if has_video {
        out.brightness = ((0.48 - s.mean_luma) * 0.85).clamp(-0.30, 0.30);
        out.contrast = (1.0 + (0.20 - s.luma_std) * 1.20).clamp(0.80, 1.32);
        out.temperature = (-(s.mean_r - s.mean_b) * 0.85).clamp(-0.35, 0.35);
        out.saturation = (1.0 + (0.20 - s.chroma) * 1.50).clamp(0.80, 1.40);
        out.sharpen = ((0.050 - s.sharpness) * 7.0).clamp(0.0, 0.55);
    }
    if let Some(db) = s.mean_db {
        let gain_db = (-14.0 - db).clamp(-12.0, 12.0);
        out.gain = 10f32.powf(gain_db / 20.0).clamp(0.25, 2.0);
    }
    out
}

/// Statistics from an RGB24 frame. A plain histogram gives brightness and
/// spread; channel averages give white balance; chroma spread gives
/// saturation; neighbour differences give sharpness.
pub fn stats_from_rgb(pixels: &[u8], w: usize, h: usize) -> Option<EnhanceStats> {
    if w < 2 || h < 2 || pixels.len() < w * h * 3 {
        return None;
    }
    let n = (w * h) as f32;
    let mut hist = [0u32; 32];
    let mut sum_r = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut sum_y = 0.0f32;
    let mut sum_y2 = 0.0f32;
    let mut sum_chroma = 0.0f32;
    let mut sum_diff = 0.0f32;
    let mut diffs = 0.0f32;
    let luma = |x: usize, y: usize| -> f32 {
        let i = (y * w + x) * 3;
        (0.299 * pixels[i] as f32 + 0.587 * pixels[i + 1] as f32 + 0.114 * pixels[i + 2] as f32) / 255.0
    };
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 3;
            let r = pixels[i] as f32 / 255.0;
            let g = pixels[i + 1] as f32 / 255.0;
            let b = pixels[i + 2] as f32 / 255.0;
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            sum_r += r;
            sum_b += b;
            sum_y += l;
            sum_y2 += l * l;
            hist[((l * 31.0).round() as usize).min(31)] += 1;
            let mx = r.max(g).max(b);
            let mn = r.min(g).min(b);
            sum_chroma += mx - mn;
            if x + 1 < w {
                sum_diff += (l - luma(x + 1, y)).abs();
                diffs += 1.0;
            }
            if y + 1 < h {
                sum_diff += (l - luma(x, y + 1)).abs();
                diffs += 1.0;
            }
        }
    }
    let _ = hist;
    let mean_y = sum_y / n;
    let var = (sum_y2 / n - mean_y * mean_y).max(0.0);
    Some(EnhanceStats {
        mean_luma: mean_y,
        luma_std: var.sqrt(),
        mean_r: sum_r / n,
        mean_b: sum_b / n,
        chroma: sum_chroma / n,
        sharpness: if diffs > 0.0 { sum_diff / diffs } else { 0.0 },
        mean_db: None,
    })
}

/// Analyse one media file at `time` seconds with FFmpeg and return slider
/// values. Picture uses one small RGB frame; audio uses a short loudness scan.
pub fn auto_enhance_asset(
    tools: &crate::media::MediaTools,
    path: &std::path::Path,
    time: f64,
    want_video: bool,
    want_audio: bool,
) -> Result<AutoEnhance, String> {
    if !path.is_file() {
        return Err("The media file is missing.".into());
    }
    let mut st = EnhanceStats::default();
    let mut has_video = false;
    if want_video {
        let mut cmd = crate::process::hidden_command(&tools.ffmpeg);
        cmd.args(["-hide_banner", "-v", "error", "-ss", &format!("{time:.3}"), "-i"])
            .arg(path)
            .args(["-frames:v", "1", "-vf", "scale=64:36", "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let px = out.stdout;
                if let Some(s) = stats_from_rgb(&px, 64, 36) {
                    st = s;
                    has_video = true;
                }
            }
        }
    }
    if want_audio {
        let mut cmd = crate::process::hidden_command(&tools.ffmpeg);
        cmd.args(["-hide_banner", "-v", "info", "-t", "4", "-i"])
            .arg(path)
            .args(["-vn", "-af", "volumedetect", "-f", "null", "-"]);
        if let Ok(out) = cmd.output() {
            let text = String::from_utf8_lossy(&out.stderr);
            for line in text.lines() {
                if let Some(pos) = line.find("mean_volume:") {
                    let num = line[pos + "mean_volume:".len()..].split_whitespace().next().unwrap_or("");
                    if let Ok(db) = num.parse::<f32>() {
                        st.mean_db = Some(db);
                    }
                }
            }
        }
    }
    Ok(enhance_from_stats(&st, has_video, st.mean_db.is_some()))
}

#[cfg(test)]
mod auto_enhance_tests {
    use super::*;

    #[test]
    fn auto_enhance_moves_sliders_toward_sensible_values() {
        // Dark, flat, red, dull picture with poor audio.
        let s = EnhanceStats {
            mean_luma: 0.20, luma_std: 0.08, mean_r: 0.45, mean_b: 0.20,
            chroma: 0.06, sharpness: 0.01, mean_db: Some(-28.0),
        };
        let v = enhance_from_stats(&s, true, true);
        assert!(v.brightness > 0.10, "dark frame needs more brightness: {}", v.brightness);
        assert!(v.contrast > 1.05, "flat frame needs more contrast: {}", v.contrast);
        assert!(v.temperature < -0.05, "red frame needs cooling: {}", v.temperature);
        assert!(v.saturation > 1.05, "dull frame needs more saturation: {}", v.saturation);
        assert!(v.sharpen > 0.05, "soft frame needs sharpening: {}", v.sharpen);
        assert!(v.gain > 1.5, "quiet audio needs gain: {}", v.gain);
        // A bright, busy, neutral clip stays near neutral.
        let s2 = EnhanceStats {
            mean_luma: 0.48, luma_std: 0.20, mean_r: 0.20, mean_b: 0.20,
            chroma: 0.20, sharpness: 0.05, mean_db: Some(-14.0),
        };
        let n = enhance_from_stats(&s2, true, true);
        assert!(n.brightness.abs() < 0.01 && (n.contrast - 1.0).abs() < 0.01);
        assert!((n.saturation - 1.0).abs() < 0.01 && n.sharpen < 0.01);
        assert!((n.gain - 1.0).abs() < 0.01 && (n.temperature).abs() < 0.01);
        // Audio-only clip changes gain only.
        let a = enhance_from_stats(&s, false, true);
        assert!(a.gain > 1.5 && a.brightness == 0.0 && a.sharpen == 0.0);
        // Pixel statistics from a dark image and a white image.
        let dark = vec![20u8; 64 * 36 * 3];
        let ds = stats_from_rgb(&dark, 64, 36).unwrap();
        assert!(ds.mean_luma < 0.1 && ds.luma_std < 0.01 && ds.sharpness < 0.001);
        let mut split = vec![0u8; 64 * 36 * 3];
        for y in 0..36 { for x in 0..64 {
            let i = (y * 64 + x) * 3;
            let v = if (x / 8 + y / 8) % 2 == 0 { 220u8 } else { 30u8 };
            split[i] = v; split[i + 1] = v; split[i + 2] = v;
        }}
        let ss = stats_from_rgb(&split, 64, 36).unwrap();
        assert!(ss.luma_std > 0.25 && ss.sharpness > 0.05 && ss.mean_r > 0.2);
    }
}
