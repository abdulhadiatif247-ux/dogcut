//! DogCut 0.3.3 caption helpers: 8 template style tiles.
//!
//! Each template sets the caption look (font size, colour, outline, box,
//! position and line count). Preview and export both draw captions with the
//! shared `art` renderer, so a template changes both the same way.

use crate::model::Overlay;

pub struct CaptionTemplate {
    pub id: u8,
    pub name: &'static str,
    pub size: f32,
    pub color: [u8; 3],
    pub bold: bool,
    pub uppercase: bool,
    pub stroke: bool,
    pub stroke_w: f32,
    pub stroke_color: [u8; 3],
    pub bg: bool,
    pub bg_color: [u8; 3],
    pub bg_opacity: f32,
    pub bg_padding: f32,
    pub bg_radius: f32,
    pub glow: bool,
    pub glow_color: [u8; 3],
    pub x: f32,
    pub y: f32,
    pub align: u8,
    pub two_lines: bool,
}

pub const TEMPLATES: [CaptionTemplate; 8] = [
    CaptionTemplate {
        id: 1, name: "Clean", size: 0.055, color: [250, 250, 250], bold: false, uppercase: false,
        stroke: false, stroke_w: 4.0, stroke_color: [0, 0, 0], bg: true, bg_color: [0, 0, 0],
        bg_opacity: 0.55, bg_padding: 10.0, bg_radius: 6.0, glow: false, glow_color: [255, 255, 255],
        x: 0.5, y: 0.88, align: 1, two_lines: false,
    },
    CaptionTemplate {
        id: 2, name: "Bold Outline", size: 0.06, color: [255, 255, 255], bold: true, uppercase: false,
        stroke: true, stroke_w: 7.0, stroke_color: [0, 0, 0], bg: false, bg_color: [0, 0, 0],
        bg_opacity: 0.0, bg_padding: 10.0, bg_radius: 0.0, glow: false, glow_color: [255, 255, 255],
        x: 0.5, y: 0.86, align: 1, two_lines: false,
    },
    CaptionTemplate {
        id: 3, name: "Yellow Pop", size: 0.064, color: [255, 224, 60], bold: true, uppercase: true,
        stroke: true, stroke_w: 6.0, stroke_color: [0, 0, 0], bg: false, bg_color: [0, 0, 0],
        bg_opacity: 0.0, bg_padding: 10.0, bg_radius: 0.0, glow: false, glow_color: [255, 224, 60],
        x: 0.5, y: 0.87, align: 1, two_lines: false,
    },
    CaptionTemplate {
        id: 4, name: "Boxed", size: 0.055, color: [255, 255, 255], bold: true, uppercase: false,
        stroke: false, stroke_w: 4.0, stroke_color: [0, 0, 0], bg: true, bg_color: [18, 18, 22],
        bg_opacity: 0.92, bg_padding: 14.0, bg_radius: 4.0, glow: false, glow_color: [255, 255, 255],
        x: 0.5, y: 0.88, align: 1, two_lines: true,
    },
    CaptionTemplate {
        id: 5, name: "Pill", size: 0.05, color: [255, 255, 255], bold: true, uppercase: false,
        stroke: false, stroke_w: 4.0, stroke_color: [0, 0, 0], bg: true, bg_color: [30, 30, 34],
        bg_opacity: 0.78, bg_padding: 15.0, bg_radius: 38.0, glow: false, glow_color: [255, 255, 255],
        x: 0.5, y: 0.9, align: 1, two_lines: false,
    },
    CaptionTemplate {
        id: 6, name: "Neon", size: 0.056, color: [255, 255, 255], bold: true, uppercase: false,
        stroke: false, stroke_w: 4.0, stroke_color: [0, 0, 0], bg: true, bg_color: [8, 8, 14],
        bg_opacity: 0.7, bg_padding: 12.0, bg_radius: 10.0, glow: true, glow_color: [80, 230, 255],
        x: 0.5, y: 0.88, align: 1, two_lines: false,
    },
    CaptionTemplate {
        id: 7, name: "Top Bar", size: 0.048, color: [250, 250, 250], bold: true, uppercase: false,
        stroke: false, stroke_w: 4.0, stroke_color: [0, 0, 0], bg: true, bg_color: [0, 0, 0],
        bg_opacity: 0.85, bg_padding: 12.0, bg_radius: 2.0, glow: false, glow_color: [255, 255, 255],
        x: 0.5, y: 0.12, align: 1, two_lines: false,
    },
    CaptionTemplate {
        id: 8, name: "Lower Third", size: 0.05, color: [255, 220, 100], bold: true, uppercase: false,
        stroke: false, stroke_w: 4.0, stroke_color: [0, 0, 0], bg: true, bg_color: [10, 10, 14],
        bg_opacity: 0.85, bg_padding: 13.0, bg_radius: 4.0, glow: false, glow_color: [255, 220, 100],
        x: 0.3, y: 0.82, align: 1, two_lines: false,
    },
];

pub fn template(id: u8) -> Option<&'static CaptionTemplate> {
    if id == 0 {
        return None;
    }
    TEMPLATES.get(id as usize - 1)
}

/// Apply a caption template to an overlay. Text and timing stay the same.
pub fn apply_template(ov: &mut Overlay, id: u8) {
    let Some(t) = template(id) else {
        ov.caption_style = 0;
        return;
    };
    ov.caption_style = id;
    ov.size = t.size;
    ov.color = t.color;
    ov.bold = t.bold;
    ov.uppercase_style(t.uppercase);
    ov.stroke_enabled = t.stroke;
    ov.stroke_width = t.stroke_w;
    ov.stroke_color = t.stroke_color;
    ov.bg_enabled = t.bg;
    ov.bg_color = t.bg_color;
    ov.bg_opacity = t.bg_opacity;
    ov.bg_padding = t.bg_padding;
    ov.bg_radius = t.bg_radius;
    ov.glow_enabled = t.glow;
    ov.glow_color = t.glow_color;
    ov.glow_radius = 16.0;
    ov.x = t.x;
    ov.y = t.y;
    ov.align = t.align;
    ov.caption_two_lines = t.two_lines;
    ov.bubble = 0;
    ov.effect = 0;
    ov.style_preset = 0;
    ov.scale = 1.0;
    ov.rotation = 0.0;
    ov.opacity = 1.0;
}

impl Overlay {
    fn uppercase_style(&mut self, on: bool) {
        self.case_mode = if on { 1 } else { 0 };
    }
}

/// Render a real preview of one caption template ("Aa" with the template's
/// font size, colour, outline, box, glow and position) on a transparent tile.
pub fn preview_image(id: u8, w: u32, h: u32) -> image::RgbaImage {
    use crate::model::{OverlayKind, Project, StickerShape};
    let mut project = Project::new();
    let oid = project.add_overlay(OverlayKind::Caption, "Aa", StickerShape::Circle, 0.0, 3.0, 0.5, 0.88, 0.055);
    let mut ov = match project.overlay(oid) {
        Some(o) => o.clone(),
        None => return image::RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 0])),
    };
    apply_template(&mut ov, id);
    ov.text = "Aa".into();
    ov.size = 0.11;
    ov.x = 0.5;
    ov.y = 0.5;
    ov.align = 1;
    ov.caption_two_lines = false;
    ov.keyframes.clear();
    let (cw, ch) = (512u32, 288u32);
    let frame = crate::art::render_overlay_frame(&ov, 0.0, cw, ch);
    let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, 0u32, 0u32);
    for y in 0..ch {
        for x in 0..cw {
            if frame.get_pixel(x, y)[3] > 6 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 0]));
    if x1 <= x0 || y1 <= y0 {
        return out;
    }
    let m = 4u32;
    x0 = x0.saturating_sub(m);
    y0 = y0.saturating_sub(m);
    x1 = (x1 + m).min(cw - 1);
    y1 = (y1 + m).min(ch - 1);
    let bw = x1 - x0 + 1;
    let bh = y1 - y0 + 1;
    let crop = image::imageops::crop_imm(&frame, x0, y0, bw, bh).to_image();
    let max_w = w.saturating_sub(6).max(8) as f32;
    let max_h = h.saturating_sub(6).max(8) as f32;
    let scale = (max_w / bw as f32).min(max_h / bh as f32).max(0.05);
    let rw = ((bw as f32 * scale).round() as u32).clamp(1, w);
    let rh = ((bh as f32 * scale).round() as u32).clamp(1, h);
    let resized = image::imageops::resize(&crop, rw, rh, image::imageops::FilterType::Lanczos3);
    let (ox, oy) = ((w - rw) / 2, (h - rh) / 2);
    for y in 0..rh {
        for x in 0..rw {
            let p = *resized.get_pixel(x, y);
            if p[3] > 0 {
                out.put_pixel(ox + x, oy + y, p);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{OverlayKind, Project, StickerShape};

    #[test]
    fn eight_templates_change_caption_frames() {
        assert_eq!(TEMPLATES.len(), 8);
        let mut p = Project::new();
        let id = p.add_overlay(OverlayKind::Caption, "Hello there DogCut", StickerShape::Circle, 0.0, 3.0, 0.5, 0.88, 0.055);
        let base_ov = p.overlay(id).unwrap().clone();
        let base = crate::art::render_overlay_frame(&base_ov, 0.0, 480, 270);
        let mut frames: Vec<Vec<u8>> = Vec::new();
        for t in TEMPLATES.iter() {
            let mut ov = base_ov.clone();
            apply_template(&mut ov, t.id);
            assert_eq!(ov.caption_style, t.id);
            let img = crate::art::render_overlay_frame(&ov, 0.0, 480, 270);
            assert_ne!(img.as_raw(), base.as_raw(), "caption template {} ({}) changed nothing", t.id, t.name);
            frames.push(img.into_raw());
        }
        for i in 0..frames.len() {
            for j in i + 1..frames.len() {
                let same = frames[i] == frames[j];
                // Templates may look close in tiny frames but never identical.
                assert!(!same, "caption templates {} and {} render the same", i + 1, j + 1);
            }
        }
    }
}
