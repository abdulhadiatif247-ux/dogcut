//! Render the 36 text preset tiles exactly as the app grid shows them.
//! Usage: cargo run -p dogcut-core --example style_grid -- [out.png]

use dogcut_core::art;
use image::{Rgba, RgbaImage};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "text-presets.png".to_string());
    let cols = 6usize;
    let rows = art::STYLE_PRESETS.len().div_ceil(cols);
    let tile_w = 150u32;
    let tile_h = 92u32;
    let gap = 10u32;
    let pad = 22u32;
    let title_h = 48u32;
    let w = pad * 2 + cols as u32 * tile_w + (cols as u32 - 1) * gap;
    let h = title_h + pad + rows as u32 * tile_h + (rows as u32 - 1) * gap + pad;
    let mut img = RgbaImage::from_pixel(w, h, Rgba([17, 17, 19, 255]));
    let draw_text = |_img: &mut RgbaImage, _x: u32, _y: u32, _s: &str| {};
    let _ = draw_text;
    for (i, _preset) in art::STYLE_PRESETS.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x0 = pad + col as u32 * (tile_w + gap);
        let y0 = title_h + pad + row as u32 * (tile_h + gap);
        // Rounded dark tile.
        for y in 0..tile_h {
            for x in 0..tile_w {
                let r = 12.0f32;
                let (lx, ly) = (x as f32 + 0.5, y as f32 + 0.5);
                let dx = (r - lx).max(lx - (tile_w as f32 - r)).max(0.0);
                let dy = (r - ly).max(ly - (tile_h as f32 - r)).max(0.0);
                let inside = (dx * dx + dy * dy).sqrt() <= r;
                if inside {
                    img.put_pixel(x0 + x, y0 + y, Rgba([26, 26, 29, 255]));
                }
            }
        }
        let preview = art::render_style_preview(i as u32 + 1, tile_w - 6, tile_h - 6);
        for y in 0..preview.height() {
            for x in 0..preview.width() {
                let p = *preview.get_pixel(x, y);
                if p[3] > 0 {
                    let dst = img.get_pixel_mut(x0 + 3 + x, y0 + 3 + y);
                    let a = p[3] as f32 / 255.0;
                    for k in 0..3 {
                        dst[k] = (p[k] as f32 * a + dst[k] as f32 * (1.0 - a)) as u8;
                    }
                }
            }
        }
    }
    img.save(&out).expect("save style grid");
    println!("wrote {out} ({}x{})", w, h);
}
