//! One-off tool: turn the flat RGB dog logo into a clean RGBA cutout.
//! The source logo is a dark rounded tile on a white background with no alpha.
//! This finds the white background, rebuilds a soft alpha edge and removes the
//! white fringe ("decontaminate"), then crops to the tile and saves RGBA PNG.
//!
//! Run with: cargo run -p dogcut-core --example fix_logo

use image::{Rgba, RgbaImage};
use std::collections::VecDeque;

fn lum(p: &Rgba<u8>) -> f32 {
    0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
}

fn main() {
    let src_path = std::env::args().nth(1).unwrap_or_else(|| "assets/logo.png".into());
    let dst_path = std::env::args().nth(2).unwrap_or_else(|| "assets/logo.png".into());
    let mut img = image::open(&src_path).expect("open logo").to_rgba8();
    let (w, h) = img.dimensions();
    let n = (w * h) as usize;

    // 1. Light (white background) region connected to the image border.
    let mut light = vec![false; n];
    let mut q = VecDeque::new();
    let push = |x: u32, y: u32, light: &mut Vec<bool>, q: &mut VecDeque<(u32, u32)>| {
        let i = (y * w + x) as usize;
        if !light[i] && lum(img.get_pixel(x, y)) > 170.0 {
            light[i] = true;
            q.push_back((x, y));
        }
    };
    for x in 0..w {
        push(x, 0, &mut light, &mut q);
        push(x, h - 1, &mut light, &mut q);
    }
    for y in 0..h {
        push(0, y, &mut light, &mut q);
        push(w - 1, y, &mut light, &mut q);
    }
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let (nx, ny) = (nx as u32, ny as u32);
            let i = (ny * w + nx) as usize;
            if !light[i] && lum(img.get_pixel(nx, ny)) > 170.0 {
                light[i] = true;
                q.push_back((nx, ny));
            }
        }
    }

    // 2. Fringe zone: everything within 4 px of the light region.
    let mut fringe = light.clone();
    for _ in 0..4 {
        let prev = fringe.clone();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if prev[i] {
                    continue;
                }
                let mut near = false;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32
                        && prev[(ny as u32 * w + nx as u32) as usize]
                    {
                        near = true;
                        break;
                    }
                }
                if near {
                    fringe[i] = true;
                }
            }
        }
    }

    // 3. For every fringe pixel, find the nearest solid interior pixel and use
    //    its colour as the clean edge colour. Alpha comes from how far the
    //    observed pixel is from white towards that interior colour.
    let mut out = img.clone();
    let mut inside_color = vec![[0u8; 3]; n];
    let mut dist = vec![u32::MAX; n];
    let mut bq = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if !fringe[i] {
                let p = img.get_pixel(x, y);
                inside_color[i] = [p[0], p[1], p[2]];
                dist[i] = 0;
                bq.push_back((x, y));
            }
        }
    }
    // Multi-source BFS from solid pixels outward (only needs the fringe ring).
    while let Some((x, y)) = bq.pop_front() {
        let i = (y * w + x) as usize;
        let d = dist[i];
        let col = inside_color[i];
        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let ni = (ny as u32 * w + nx as u32) as usize;
            if fringe[ni] && dist[ni] > d + 1 && d < 12 {
                dist[ni] = d + 1;
                inside_color[ni] = col;
                bq.push_back((nx as u32, ny as u32));
            }
        }
    }

    let mut kept = 0usize;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if !fringe[i] {
                out.put_pixel(x, y, Rgba([img.get_pixel(x, y)[0], img.get_pixel(x, y)[1], img.get_pixel(x, y)[2], 255]));
                continue;
            }
            let p = *img.get_pixel(x, y);
            let fg = inside_color[i];
            let fg_l = 0.299 * fg[0] as f32 + 0.587 * fg[1] as f32 + 0.114 * fg[2] as f32;
            let obs = lum(&p);
            let a = if light[i] {
                // Pure background or nearly so: use the luminance ratio too, so
                // light anti-aliased pixels fade out smoothly.
                let denom = (255.0 - fg_l).max(1.0);
                ((255.0 - obs) / denom).clamp(0.0, 1.0)
            } else {
                let denom = (255.0 - fg_l).max(1.0);
                ((255.0 - obs) / denom).clamp(0.0, 1.0)
            };
            if a < 0.035 {
                out.put_pixel(x, y, Rgba([fg[0], fg[1], fg[2], 0]));
                continue;
            }
            // Decontaminate: remove the white that was blended in.
            let mut c = [0u8; 3];
            for k in 0..3 {
                let v = (p[k] as f32 - (1.0 - a) * 255.0) / a;
                let blended = v.clamp(0.0, 255.0);
                // Keep the clean edge colour close to the interior colour so
                // no white ring can survive rounding errors.
                c[k] = (blended * 0.5 + fg[k] as f32 * 0.5).round().clamp(0.0, 255.0) as u8;
            }
            out.put_pixel(x, y, Rgba([c[0], c[1], c[2], (a * 255.0).round().clamp(0.0, 255.0) as u8]));
            kept += 1;
        }
    }

    // 4. Crop to the visible tile (1 px pad), keep native pixels.
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..h {
        for x in 0..w {
            if out.get_pixel(x, y)[3] > 8 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    let pad = 1u32;
    let x0 = min_x.saturating_sub(pad);
    let y0 = min_y.saturating_sub(pad);
    let x1 = (max_x + pad).min(w - 1);
    let y1 = (max_y + pad).min(h - 1);
    let cropped = image::imageops::crop(&mut out, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    cropped.save(&dst_path).expect("save logo");
    println!(
        "logo: {}x{} -> {}x{} (crop {},{}..{},{}) fringe pixels {}, corner alpha {}, center alpha {}",
        w,
        h,
        cropped.width(),
        cropped.height(),
        x0,
        y0,
        x1,
        y1,
        kept,
        cropped.get_pixel(0, 0)[3],
        cropped.get_pixel(cropped.width() / 2, cropped.height() / 2)[3],
    );
}
