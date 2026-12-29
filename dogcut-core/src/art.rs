//! Shared overlay artwork for preview and export.
//!
//! Everything here is plain local Rust math: font layout with fontdue, text
//! outlines from a distance field, glows, shadows, bubble shapes, text effects,
//! code-drawn stickers and avatars. No AI model, no network, no external text
//! filter. The preview worker and the exporter call the same code, so the
//! exported frame matches the preview.

use crate::model::{Overlay, OverlayKind, StickerShape};
use image::{Rgba, RgbaImage};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::hash::{Hash, Hasher};

/// The embedded Ubuntu-Light font. Used when no system font is picked.
pub const FONT_BYTES: &[u8] = include_bytes!("../../assets/Ubuntu-Light.ttf");

/// 0.4.11 fonts bundled with the app. No system fonts are needed.
pub const BUNDLED_FONTS: [(&str, &[u8]); 9] = [
    ("Bebas Neue", include_bytes!("../../assets/fonts/BebasNeue-Regular.ttf")),
    ("Montserrat", include_bytes!("../../assets/fonts/Montserrat.ttf")),
    ("Oswald", include_bytes!("../../assets/fonts/Oswald.ttf")),
    ("Playfair", include_bytes!("../../assets/fonts/PlayfairDisplay.ttf")),
    ("Lobster", include_bytes!("../../assets/fonts/Lobster-Regular.ttf")),
    ("Pacifico", include_bytes!("../../assets/fonts/Pacifico-Regular.ttf")),
    ("Caveat", include_bytes!("../../assets/fonts/Caveat.ttf")),
    ("Roboto Mono", include_bytes!("../../assets/fonts/RobotoMono.ttf")),
    ("Press Start", include_bytes!("../../assets/fonts/PressStart2P-Regular.ttf")),
];

/// 0.4.11 bundled font bytes for a path like "bundled:Montserrat".
pub fn bundled_font_bytes(key: &str) -> Option<&'static [u8]> {
    let name = key.strip_prefix("bundled:").unwrap_or(key);
    BUNDLED_FONTS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

// ---------------------------------------------------------------------------
// Preset tables
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct StylePreset {
    pub name: &'static str,
    pub fill: [u8; 3],
    pub bold: bool,
    pub italic: bool,
    pub uppercase: bool,
    pub stroke: bool,
    pub stroke_w: f32,
    pub stroke_color: [u8; 3],
    pub bg: bool,
    pub bg_color: [u8; 3],
    pub bg_opacity: f32,
    pub bg_radius: f32,
    pub bg_padding: f32,
    pub glow: bool,
    pub glow_color: [u8; 3],
    pub glow_r: f32,
    pub shadow: bool,
    pub shadow_color: [u8; 3],
    pub shadow_off: f32,
    pub shadow_blur: f32,
    /// Extra text effect from the shared renderer: 0 none, 1 neon, 2 gradient,
    /// 3 fire, 6 3D extrude, 8 outline only, 12 chrome, 13 retro.
    pub effect: u32,
    /// Extra letter spacing in UI steps.
    pub char_spacing: f32,
    /// Fallback typeface shape: 0 normal, 1 condensed, 2 wide, 3 script.
    pub font_style: u8,
    /// Windows font name to use when it exists (real typeface look).
    pub font_hint: &'static str,
}

/// Base preset: white, no extras. Every preset below overrides its own values.
const fn sp_base(name: &'static str) -> StylePreset {
    StylePreset {
        name,
        fill: [255, 255, 255],
        bold: false,
        italic: false,
        uppercase: false,
        stroke: false,
        stroke_w: 4.0,
        stroke_color: [0, 0, 0],
        bg: false,
        bg_color: [0, 0, 0],
        bg_opacity: 1.0,
        bg_radius: 14.0,
        bg_padding: 18.0,
        glow: false,
        glow_color: [255, 255, 255],
        glow_r: 20.0,
        shadow: false,
        shadow_color: [0, 0, 0],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        effect: 0,
        char_spacing: 0.0,
        font_style: 0,
        font_hint: "",
    }
}

/// 36 CapCut-style preset styles. Every preset is a real look built from
/// fill, stroke, drop shadow, glow, rounded background plate, 3D or gradient
/// effect, its own weight, outline thickness, corner radius, contrast, letter
/// spacing and typeface hint. The grid shows real "Aa" previews drawn by the
/// same renderer that paints the preview and the exported MP4.
pub const STYLE_PRESETS: [StylePreset; 36] = [
    // --- Row 1: plain and strong outline looks ---
    StylePreset {
        name: "Classic White",
        bold: true,
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 4.0,
        shadow_blur: 4.0,
        font_hint: "Segoe UI Bold",
        ..sp_base("Classic White")
    },
    StylePreset {
        name: "Bold Outline",
        bold: true,
        uppercase: true,
        stroke: true,
        stroke_w: 8.0,
        stroke_color: [0, 0, 0],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 6.0,
        shadow_blur: 4.0,
        char_spacing: 1.0,
        font_style: 2,
        font_hint: "Impact",
        ..sp_base("Bold Outline")
    },
    StylePreset {
        name: "Heavy Stroke",
        bold: true,
        stroke: true,
        stroke_w: 11.0,
        stroke_color: [0, 0, 0],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 3.0,
        shadow_blur: 2.0,
        char_spacing: 0.5,
        font_hint: "Arial Bold",
        ..sp_base("Heavy Stroke")
    },
    StylePreset {
        name: "Bold Italic",
        bold: true,
        italic: true,
        stroke: true,
        stroke_w: 5.0,
        stroke_color: [12, 12, 14],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 4.0,
        shadow_blur: 3.0,
        char_spacing: 0.5,
        font_hint: "Segoe UI Bold",
        ..sp_base("Bold Italic")
    },
    StylePreset {
        name: "Yellow Outline",
        fill: [255, 221, 45],
        bold: true,
        stroke: true,
        stroke_w: 9.0,
        stroke_color: [0, 0, 0],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 5.0,
        shadow_blur: 3.0,
        font_style: 1,
        font_hint: "Impact",
        ..sp_base("Yellow Outline")
    },
    StylePreset {
        name: "Red Neon",
        bold: true,
        stroke: true,
        stroke_w: 6.0,
        stroke_color: [255, 44, 72],
        glow: true,
        glow_color: [255, 40, 70],
        glow_r: 26.0,
        shadow: true,
        shadow_color: [60, 0, 10],
        shadow_off: 4.0,
        shadow_blur: 4.0,
        ..sp_base("Red Neon")
    },
    // --- Row 2: bright outlines, gradients and boxed looks ---
    StylePreset {
        name: "Orange Outline",
        bold: true,
        stroke: true,
        stroke_w: 8.0,
        stroke_color: [255, 122, 20],
        shadow: true,
        shadow_color: [30, 10, 0],
        shadow_off: 5.0,
        shadow_blur: 4.0,
        font_hint: "Arial Bold",
        ..sp_base("Orange Outline")
    },
    StylePreset {
        name: "Cyan Outline",
        bold: true,
        stroke: true,
        stroke_w: 8.0,
        stroke_color: [40, 200, 255],
        glow: true,
        glow_color: [30, 180, 255],
        glow_r: 18.0,
        shadow: true,
        shadow_color: [0, 10, 30],
        shadow_off: 4.0,
        shadow_blur: 4.0,
        font_hint: "Arial Bold",
        ..sp_base("Cyan Outline")
    },
    StylePreset {
        name: "Neon Green",
        fill: [128, 255, 160],
        bold: true,
        glow: true,
        glow_color: [60, 255, 120],
        glow_r: 32.0,
        stroke: true,
        stroke_w: 3.0,
        stroke_color: [20, 120, 60],
        effect: 1,
        font_hint: "Segoe UI Bold",
        ..sp_base("Neon Green")
    },
    StylePreset {
        name: "Sunset Gradient",
        fill: [255, 190, 60],
        bold: true,
        italic: true,
        effect: 2,
        stroke: true,
        stroke_w: 5.0,
        stroke_color: [40, 10, 50],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 5.0,
        shadow_blur: 4.0,
        ..sp_base("Sunset Gradient")
    },
    StylePreset {
        name: "Chrome",
        fill: [220, 232, 248],
        bold: true,
        effect: 12,
        stroke: true,
        stroke_w: 8.0,
        stroke_color: [16, 22, 38],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 6.0,
        shadow_blur: 5.0,
        char_spacing: 0.5,
        font_style: 1,
        font_hint: "Impact",
        ..sp_base("Chrome")
    },
    StylePreset {
        name: "Fire",
        fill: [255, 150, 30],
        bold: true,
        effect: 3,
        stroke: true,
        stroke_w: 6.0,
        stroke_color: [70, 12, 0],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        font_hint: "Arial Bold",
        ..sp_base("Fire")
    },
    StylePreset {
        name: "Retro Pop",
        fill: [255, 238, 200],
        bold: true,
        italic: true,
        effect: 13,
        stroke: true,
        stroke_w: 4.0,
        stroke_color: [30, 20, 10],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 7.0,
        shadow_blur: 4.0,
        ..sp_base("Retro Pop")
    },
    // --- Row 3: rounded plates and boxes ---
    StylePreset {
        name: "White Plate",
        fill: [20, 20, 24],
        bold: true,
        bg: true,
        bg_color: [255, 255, 255],
        bg_radius: 18.0,
        bg_padding: 22.0,
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 6.0,
        shadow_blur: 6.0,
        font_hint: "Segoe UI Bold",
        ..sp_base("White Plate")
    },
    StylePreset {
        name: "Black Plate",
        bold: true,
        bg: true,
        bg_color: [12, 12, 14],
        bg_radius: 18.0,
        bg_padding: 22.0,
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 6.0,
        shadow_blur: 6.0,
        font_hint: "Segoe UI Bold",
        ..sp_base("Black Plate")
    },
    StylePreset {
        name: "Yellow Plate",
        fill: [18, 16, 8],
        bold: true,
        bg: true,
        bg_color: [255, 214, 42],
        bg_radius: 18.0,
        bg_padding: 22.0,
        shadow: true,
        shadow_color: [40, 30, 0],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        ..sp_base("Yellow Plate")
    },
    StylePreset {
        name: "Purple Plate",
        bold: true,
        bg: true,
        bg_color: [124, 62, 255],
        bg_radius: 18.0,
        bg_padding: 22.0,
        glow: true,
        glow_color: [124, 62, 255],
        glow_r: 22.0,
        shadow: true,
        shadow_color: [20, 0, 60],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        ..sp_base("Purple Plate")
    },
    StylePreset {
        name: "Pink Plate",
        bold: true,
        bg: true,
        bg_color: [255, 92, 162],
        bg_radius: 18.0,
        bg_padding: 22.0,
        shadow: true,
        shadow_color: [70, 0, 30],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        ..sp_base("Pink Plate")
    },
    StylePreset {
        name: "Mint Plate",
        fill: [12, 36, 22],
        bold: true,
        bg: true,
        bg_color: [120, 236, 172],
        bg_radius: 18.0,
        bg_padding: 22.0,
        shadow: true,
        shadow_color: [0, 40, 20],
        shadow_off: 4.0,
        shadow_blur: 4.0,
        ..sp_base("Mint Plate")
    },
    StylePreset {
        name: "Blue Plate",
        bold: true,
        uppercase: true,
        bg: true,
        bg_color: [56, 132, 255],
        bg_radius: 12.0,
        bg_padding: 20.0,
        shadow: true,
        shadow_color: [0, 10, 50],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        char_spacing: 1.0,
        font_hint: "Arial Bold",
        ..sp_base("Blue Plate")
    },
    // --- Row 4: glow, 3D, outline and script looks ---
    StylePreset {
        name: "Red Box",
        bold: true,
        bg: true,
        bg_color: [226, 42, 62],
        bg_radius: 8.0,
        bg_padding: 20.0,
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 6.0,
        shadow_blur: 5.0,
        ..sp_base("Red Box")
    },
    StylePreset {
        name: "Green Outline",
        fill: [236, 255, 242],
        bold: true,
        stroke: true,
        stroke_w: 9.0,
        stroke_color: [40, 214, 110],
        glow: true,
        glow_color: [40, 220, 110],
        glow_r: 24.0,
        ..sp_base("Green Outline")
    },
    StylePreset {
        name: "Gold Glow",
        fill: [255, 226, 96],
        bold: true,
        glow: true,
        glow_color: [255, 190, 40],
        glow_r: 34.0,
        stroke: true,
        stroke_w: 4.0,
        stroke_color: [150, 86, 0],
        shadow: true,
        shadow_color: [60, 30, 0],
        shadow_off: 5.0,
        shadow_blur: 4.0,
        ..sp_base("Gold Glow")
    },
    StylePreset {
        name: "3D Extrude",
        fill: [255, 210, 64],
        bold: true,
        effect: 6,
        stroke: true,
        stroke_w: 4.0,
        stroke_color: [60, 34, 0],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 7.0,
        shadow_blur: 5.0,
        char_spacing: 0.5,
        font_hint: "Arial Bold",
        ..sp_base("3D Extrude")
    },
    StylePreset {
        name: "Outline Only",
        fill: [255, 255, 255],
        bold: true,
        uppercase: true,
        effect: 8,
        stroke: true,
        stroke_w: 10.0,
        stroke_color: [255, 255, 255],
        char_spacing: 1.5,
        font_hint: "Impact",
        ..sp_base("Outline Only")
    },
    StylePreset {
        name: "Script Pink",
        fill: [255, 156, 214],
        italic: true,
        stroke: true,
        stroke_w: 4.0,
        stroke_color: [255, 250, 252],
        glow: true,
        glow_color: [255, 90, 180],
        glow_r: 18.0,
        shadow: true,
        shadow_color: [60, 0, 30],
        shadow_off: 4.0,
        shadow_blur: 4.0,
        char_spacing: 1.0,
        font_style: 3,
        font_hint: "Segoe Script",
        ..sp_base("Script Pink")
    },
    // --- Row 5: hard shadows, glass plate, black-on-white and neon pink ---
    StylePreset {
        name: "Shadow Pop",
        bold: true,
        uppercase: true,
        shadow: true,
        shadow_color: [255, 40, 120],
        shadow_off: 12.0,
        shadow_blur: 0.0,
        font_style: 2,
        font_hint: "Impact",
        ..sp_base("Shadow Pop")
    },
    StylePreset {
        name: "Comic Pop",
        fill: [255, 232, 40],
        bold: true,
        uppercase: true,
        stroke: true,
        stroke_w: 8.0,
        stroke_color: [30, 80, 255],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 7.0,
        shadow_blur: 0.0,
        font_style: 1,
        font_hint: "Impact",
        ..sp_base("Comic Pop")
    },
    StylePreset {
        name: "Glass Plate",
        bg: true,
        bg_color: [18, 18, 22],
        bg_opacity: 0.55,
        bg_radius: 34.0,
        bg_padding: 26.0,
        font_hint: "Segoe UI",
        ..sp_base("Glass Plate")
    },
    StylePreset {
        name: "Gold Plate",
        fill: [26, 18, 6],
        bold: true,
        uppercase: true,
        bg: true,
        bg_color: [255, 196, 48],
        bg_radius: 10.0,
        bg_padding: 20.0,
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 4.0,
        shadow_blur: 3.0,
        char_spacing: 1.0,
        font_hint: "Arial Bold",
        ..sp_base("Gold Plate")
    },
    StylePreset {
        name: "White Glow",
        bold: true,
        glow: true,
        glow_color: [255, 255, 255],
        glow_r: 30.0,
        font_hint: "Segoe UI Bold",
        ..sp_base("White Glow")
    },
    StylePreset {
        name: "Black Stroke",
        fill: [16, 16, 18],
        bold: true,
        uppercase: true,
        stroke: true,
        stroke_w: 7.0,
        stroke_color: [255, 255, 255],
        shadow: true,
        shadow_color: [0, 0, 0],
        shadow_off: 4.0,
        shadow_blur: 2.0,
        font_style: 1,
        font_hint: "Impact",
        ..sp_base("Black Stroke")
    },
    // --- Row 6: pink neon, vaporwave, teal box and blue script ---
    StylePreset {
        name: "Pink Neon",
        fill: [255, 225, 245],
        bold: true,
        italic: true,
        stroke: true,
        stroke_w: 5.0,
        stroke_color: [255, 60, 170],
        glow: true,
        glow_color: [255, 40, 160],
        glow_r: 30.0,
        effect: 1,
        font_hint: "Segoe UI Bold",
        ..sp_base("Pink Neon")
    },
    StylePreset {
        name: "Vaporwave",
        fill: [150, 235, 255],
        bold: true,
        italic: true,
        effect: 2,
        stroke: true,
        stroke_w: 5.0,
        stroke_color: [255, 60, 200],
        glow: true,
        glow_color: [200, 60, 255],
        glow_r: 24.0,
        shadow: true,
        shadow_color: [30, 0, 50],
        shadow_off: 5.0,
        shadow_blur: 5.0,
        ..sp_base("Vaporwave")
    },
    StylePreset {
        name: "Teal Box",
        fill: [232, 255, 252],
        bold: true,
        uppercase: true,
        bg: true,
        bg_color: [10, 120, 120],
        bg_radius: 6.0,
        bg_padding: 18.0,
        shadow: true,
        shadow_color: [0, 20, 20],
        shadow_off: 4.0,
        shadow_blur: 3.0,
        char_spacing: 1.2,
        font_hint: "Arial Bold",
        ..sp_base("Teal Box")
    },
    StylePreset {
        name: "Script Blue",
        fill: [150, 210, 255],
        italic: true,
        stroke: true,
        stroke_w: 4.0,
        stroke_color: [10, 30, 80],
        glow: true,
        glow_color: [60, 150, 255],
        glow_r: 20.0,
        shadow: true,
        shadow_color: [0, 10, 40],
        shadow_off: 4.0,
        shadow_blur: 4.0,
        char_spacing: 1.0,
        font_style: 3,
        font_hint: "Segoe Script",
        ..sp_base("Script Blue")
    },
];

pub fn style_preset(id: u32) -> Option<&'static StylePreset> {
    if id >= 1 && (id as usize) <= STYLE_PRESETS.len() {
        Some(&STYLE_PRESETS[id as usize - 1])
    } else {
        None
    }
}

thread_local! {
    static FONT_LIST: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) };
}

fn font_list_cached() -> Vec<(String, String)> {
    FONT_LIST.with(|c| {
        let mut b = c.borrow_mut();
        if b.is_none() {
            *b = Some(system_fonts());
        }
        b.clone().unwrap_or_default()
    })
}

fn hint_font(hint: &str) -> Option<(String, String)> {
    if hint.is_empty() {
        return None;
    }
    let lh = hint.to_lowercase();
    let fonts = font_list_cached();
    if let Some(f) = fonts.iter().find(|(n, _)| n.to_lowercase() == lh) {
        return Some(f.clone());
    }
    fonts
        .iter()
        .find(|(n, _)| n.to_lowercase().contains(&lh))
        .cloned()
}

/// Apply a preset style tile to an overlay. Every style setting is set to the
/// preset value, so switching from one preset to another never leaves stale
/// outline, plate, glow, shadow or effect settings behind.
pub fn apply_style_preset(ov: &mut Overlay, id: u32) {
    let Some(p) = style_preset(id) else {
        ov.style_preset = 0;
        return;
    };
    ov.style_preset = id;
    ov.color = p.fill;
    ov.bold = p.bold;
    ov.italic = p.italic;
    ov.underline = false;
    ov.case_mode = if p.uppercase { 1 } else { 0 };
    ov.char_spacing = p.char_spacing;
    ov.font_style = p.font_style;
    ov.bubble = 0;
    ov.effect = p.effect;
    ov.stroke_enabled = p.stroke;
    ov.stroke_width = p.stroke_w;
    ov.stroke_color = p.stroke_color;
    ov.bg_enabled = p.bg;
    ov.bg_color = p.bg_color;
    ov.bg_opacity = p.bg_opacity;
    ov.bg_radius = p.bg_radius;
    ov.bg_padding = p.bg_padding;
    ov.glow_enabled = p.glow;
    ov.glow_color = p.glow_color;
    ov.glow_radius = p.glow_r;
    ov.shadow_enabled = p.shadow;
    ov.shadow_color = p.shadow_color;
    ov.shadow_offset = p.shadow_off;
    ov.shadow_blur = p.shadow_blur;
    // Keep a bundled font the user picked. Only a system font hint changes it.
    if let Some((name, path)) = hint_font(p.font_hint) {
        ov.font_path = path;
        ov.font_name = name;
    } else if !ov.font_path.starts_with("bundled:") {
        ov.font_path.clear();
        ov.font_name.clear();
    }
}

/// Render one real "Aa" preview of a preset style on a transparent tile.
/// Uses the same text renderer as the preview and the exported MP4, so the
/// tile shows the true fill, outline, shadow, glow, plate, 3D and gradient.
pub fn render_style_preview(id: u32, w: u32, h: u32) -> RgbaImage {
    let mut project = crate::model::Project::new();
    let oid = project.add_overlay(OverlayKind::Text, "Aa", StickerShape::Circle, 0.0, 3.0, 0.5, 0.5, 0.10);
    let mut ov = project.overlay(oid).cloned().unwrap_or_else(|| {
        let mut p = crate::model::Project::new();
        let i = p.add_overlay(OverlayKind::Text, "Aa", StickerShape::Circle, 0.0, 3.0, 0.5, 0.5, 0.10);
        p.overlay(i).unwrap().clone()
    });
    apply_style_preset(&mut ov, id);
    ov.size = 0.10;
    ov.x = 0.5;
    ov.y = 0.5;
    ov.scale = 1.0;
    ov.rotation = 0.0;
    ov.opacity = 1.0;
    ov.align = 1;
    ov.valign = 1;
    ov.keyframes.clear();
    let (cw, ch) = (512u32, 288u32);
    let frame = render_overlay_frame(&ov, 0.0, cw, ch);
    // Crop to the drawn content so the tile is filled by the "Aa" look.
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
    let mut out = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    if x1 <= x0 || y1 <= y0 {
        return out;
    }
    let margin = 4u32;
    x0 = x0.saturating_sub(margin);
    y0 = y0.saturating_sub(margin);
    x1 = (x1 + margin).min(cw - 1);
    y1 = (y1 + margin).min(ch - 1);
    let bw = x1 - x0 + 1;
    let bh = y1 - y0 + 1;
    let crop = image::imageops::crop_imm(&frame, x0, y0, bw, bh).to_image();
    let max_w = w.saturating_sub(6).max(8) as f32;
    let max_h = h.saturating_sub(6).max(8) as f32;
    let scale = (max_w / bw as f32).min(max_h / bh as f32).max(0.05);
    let rw = ((bw as f32 * scale).round() as u32).clamp(1, w);
    let rh = ((bh as f32 * scale).round() as u32).clamp(1, h);
    let resized = image::imageops::resize(&crop, rw, rh, image::imageops::FilterType::Lanczos3);
    let ox = (w - rw) / 2;
    let oy = (h - rh) / 2;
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

#[derive(Clone, Copy)]
pub struct BubblePreset {
    pub name: &'static str,
    pub shape: u32,
    pub bg_color: [u8; 3],
    pub bg_opacity: f32,
    pub radius: f32,
    pub padding: f32,
    pub fill: [u8; 3],
    pub stroke: bool,
    pub stroke_color: [u8; 3],
    pub stroke_w: f32,
    pub glow: bool,
    pub glow_color: [u8; 3],
}

const fn bp(
    name: &'static str,
    shape: u32,
    bg: [u8; 3],
    op: f32,
    radius: f32,
    fill: [u8; 3],
) -> BubblePreset {
    BubblePreset {
        name,
        shape,
        bg_color: bg,
        bg_opacity: op,
        radius,
        padding: 20.0,
        fill,
        stroke: false,
        stroke_color: [255, 255, 255],
        stroke_w: 4.0,
        glow: false,
        glow_color: bg,
    }
}

/// 16 bubble presets drawn in code. Clicking one turns the background and
/// stroke on with preset values; the shape comes from `bubble`.
pub const BUBBLES: [BubblePreset; 16] = [
    bp("White Bubble", 1, [255, 255, 255], 1.0, 26.0, [18, 18, 18]),
    BubblePreset {
        name: "Outline Bubble",
        shape: 2,
        bg_color: [255, 255, 255],
        bg_opacity: 0.0,
        radius: 26.0,
        padding: 20.0,
        fill: [255, 255, 255],
        stroke: true,
        stroke_color: [255, 255, 255],
        stroke_w: 4.0,
        glow: false,
        glow_color: [255, 255, 255],
    },
    BubblePreset {
        name: "Cloud",
        shape: 3,
        stroke: true,
        stroke_color: [130, 150, 200],
        stroke_w: 3.0,
        padding: 24.0,
        ..bp("Cloud", 3, [250, 252, 255], 1.0, 26.0, [30, 40, 70])
    },
    BubblePreset {
        name: "Speech",
        shape: 4,
        stroke: true,
        stroke_color: [30, 30, 30],
        stroke_w: 3.0,
        padding: 24.0,
        ..bp("Speech", 4, [255, 255, 255], 1.0, 30.0, [24, 24, 24])
    },
    BubblePreset {
        name: "Burst",
        shape: 5,
        stroke: true,
        stroke_color: [20, 20, 20],
        stroke_w: 3.0,
        padding: 26.0,
        ..bp("Burst", 5, [255, 220, 60], 1.0, 0.0, [24, 20, 0])
    },
    BubblePreset {
        name: "Stamp",
        shape: 6,
        stroke: true,
        stroke_color: [255, 255, 255],
        stroke_w: 3.0,
        padding: 22.0,
        ..bp("Stamp", 6, [220, 50, 60], 1.0, 8.0, [255, 255, 255])
    },
    BubblePreset {
        name: "Banner",
        shape: 7,
        stroke: true,
        stroke_color: [60, 60, 60],
        stroke_w: 2.0,
        padding: 22.0,
        ..bp("Banner", 7, [228, 228, 230], 1.0, 0.0, [20, 20, 20])
    },
    BubblePreset {
        name: "Tag",
        shape: 8,
        stroke: true,
        stroke_color: [255, 255, 255],
        stroke_w: 2.0,
        padding: 20.0,
        ..bp("Tag", 8, [44, 44, 48], 1.0, 8.0, [245, 245, 245])
    },
    bp("Highlight", 9, [255, 230, 80], 1.0, 4.0, [22, 20, 0]),
    BubblePreset {
        name: "Neon Frame",
        shape: 10,
        bg_color: [14, 16, 18],
        bg_opacity: 0.8,
        radius: 10.0,
        padding: 22.0,
        fill: [236, 255, 244],
        stroke: true,
        stroke_color: [110, 255, 170],
        stroke_w: 4.0,
        glow: true,
        glow_color: [90, 255, 160],
    },
    BubblePreset {
        name: "Outline Box",
        shape: 11,
        bg_color: [0, 0, 0],
        bg_opacity: 0.0,
        radius: 4.0,
        padding: 20.0,
        fill: [255, 255, 255],
        stroke: true,
        stroke_color: [255, 255, 255],
        stroke_w: 3.0,
        glow: false,
        glow_color: [255, 255, 255],
    },
    bp("Dark Box", 12, [8, 8, 10], 0.82, 8.0, [245, 245, 245]),
    bp("Tape", 13, [232, 222, 190], 0.88, 2.0, [26, 22, 14]),
    BubblePreset {
        name: "Label",
        shape: 14,
        stroke: true,
        stroke_color: [24, 24, 24],
        stroke_w: 3.0,
        padding: 22.0,
        ..bp("Label", 14, [250, 250, 250], 1.0, 12.0, [22, 22, 22])
    },
    BubblePreset {
        name: "Ghost",
        shape: 15,
        stroke: true,
        stroke_color: [20, 20, 20],
        stroke_w: 3.0,
        padding: 20.0,
        ..bp("Ghost", 15, [40, 40, 44], 0.72, 18.0, [225, 225, 225])
    },
    BubblePreset {
        name: "Glow Pill",
        shape: 16,
        bg_color: [110, 66, 220],
        bg_opacity: 1.0,
        radius: 26.0,
        padding: 22.0,
        fill: [255, 255, 255],
        stroke: true,
        stroke_color: [190, 160, 255],
        stroke_w: 2.0,
        glow: true,
        glow_color: [140, 90, 255],
    },
];

pub fn apply_bubble_preset(ov: &mut Overlay, id: u32) {
    if id == 0 || id as usize > BUBBLES.len() {
        ov.bubble = 0;
        ov.bg_enabled = false;
        ov.stroke_enabled = false;
        ov.glow_enabled = false;
        return;
    }
    let b = BUBBLES[id as usize - 1];
    ov.bubble = id;
    ov.bg_enabled = true;
    ov.bg_color = b.bg_color;
    ov.bg_opacity = b.bg_opacity;
    ov.bg_padding = b.padding;
    ov.bg_radius = b.radius;
    ov.color = b.fill;
    ov.stroke_enabled = true;
    ov.stroke_color = b.stroke_color;
    ov.stroke_width = b.stroke_w;
    ov.glow_enabled = b.glow;
    ov.glow_color = b.glow_color;
    ov.glow_radius = 18.0;
    ov.shadow_enabled = false;
    ov.effect = 0;
    ov.style_preset = 0;
}

/// Names of the 16 text effect presets. The effect id in the model is the
/// 1-based index plus one (0 means no effect).
pub const EFFECTS: [&str; 16] = [
    "Neon",
    "Gradient",
    "Fire",
    "Glitch",
    "Pixel",
    "3D Extrude",
    "Drop Shadow",
    "Outline Only",
    "Reflection",
    "Stamp",
    "Film Grain",
    "Chrome",
    "Retro",
    "Water",
    "Rainbow",
    "Sketch",
];

pub fn apply_effect_preset(ov: &mut Overlay, id: u32) {
    if id == 0 || id as usize > EFFECTS.len() {
        ov.effect = 0;
        return;
    }
    ov.effect = id;
    ov.style_preset = 0;
    // Neutral starting point for the effect. The user can still add stroke,
    // glow and shadow on top.
    if ov.color == [0, 0, 0] {
        ov.color = [245, 245, 245];
    }
    match id {
        1 => {
            ov.glow_enabled = true;
            ov.glow_color = ov.color;
            ov.glow_radius = 22.0;
        }
        7 => {
            ov.shadow_enabled = true;
            ov.shadow_color = [0, 0, 0];
            ov.shadow_offset = 9.0;
            ov.shadow_blur = 8.0;
        }
        8 => {
            ov.stroke_enabled = true;
            ov.stroke_width = 8.0;
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

thread_local! {
    static FONT_CACHE: RefCell<HashMap<String, std::rc::Rc<fontdue::Font>>> = RefCell::new(HashMap::new());
}

fn load_font(path: &str) -> Option<std::rc::Rc<fontdue::Font>> {
    FONT_CACHE.with(|cache| {
        if let Some(f) = cache.borrow().get(path) {
            return Some(f.clone());
        }
        let bytes: Vec<u8> = if path.is_empty() {
            FONT_BYTES.to_vec()
        } else if let Some(b) = bundled_font_bytes(path) {
            b.to_vec()
        } else {
            std::fs::read(path).ok()?
        };
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()?;
        let rc = std::rc::Rc::new(font);
        cache.borrow_mut().insert(path.to_string(), rc.clone());
        Some(rc)
    })
}

fn overlay_font(ov: &Overlay) -> std::rc::Rc<fontdue::Font> {
    if !ov.font_path.is_empty() {
        if let Some(f) = load_font(&ov.font_path) {
            return f;
        }
    }
    load_font("").or_else(|| load_font("")).unwrap_or_else(|| {
        // The embedded font is valid, so this cannot fail in practice.
        std::rc::Rc::new(
            fontdue::Font::from_bytes(FONT_BYTES, fontdue::FontSettings::default())
                .expect("embedded font"),
        )
    })
}

/// System fonts for the font picker: (display name, file path).
/// On Windows this lists common Windows fonts plus the rest of the Fonts
/// folder. Set DOGCUT_FONTS_DIR to test another folder.
pub fn system_fonts() -> Vec<(String, String)> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("DOGCUT_FONTS_DIR") {
        dirs.push(std::path::PathBuf::from(d));
    }
    if cfg!(windows) {
        let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("C:\\Windows"));
        dirs.push(windir.join("Fonts"));
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let curated: [(&str, &str); 18] = [
        ("Arial", "arial.ttf"),
        ("Arial Bold", "arialbd.ttf"),
        ("Segoe UI", "segoeui.ttf"),
        ("Segoe UI Bold", "segoeuib.ttf"),
        ("Calibri", "calibri.ttf"),
        ("Cambria", "cambria.ttc"),
        ("Consolas", "consola.ttf"),
        ("Courier New", "cour.ttf"),
        ("Georgia", "georgia.ttf"),
        ("Impact", "impact.ttf"),
        ("Times New Roman", "times.ttf"),
        ("Trebuchet MS", "trebuc.ttf"),
        ("Verdana", "verdana.ttf"),
        ("Comic Sans MS", "comic.ttf"),
        ("Tahoma", "tahoma.ttf"),
        ("Bahnschrift", "bahnschrift.ttf"),
        ("Rockwell", "rock.ttf"),
        ("Segoe Script", "segoesc.ttf"),
    ];
    for dir in &dirs {
        for (name, file) in curated {
            let p = dir.join(file);
            if p.is_file() {
                out.push((name.to_string(), p.to_string_lossy().to_string()));
                seen.push(file.to_lowercase());
            }
        }
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut names: Vec<String> = rd
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
                    if ext == "ttf" || ext == "otf" {
                        Some(p.to_string_lossy().to_string())
                    } else {
                        None
                    }
                })
                .collect();
            names.sort();
            for p in names {
                let fname = std::path::Path::new(&p)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if seen.iter().any(|s| *s == fname.to_lowercase()) {
                    continue;
                }
                let display = fname.trim_end_matches(".ttf").trim_end_matches(".TTF").trim_end_matches(".otf").to_string();
                if display.is_empty() {
                    continue;
                }
                out.push((display, p));
                seen.push(fname.to_lowercase());
                if out.len() >= 80 {
                    break;
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Small pixel helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
struct Col([f32; 3]);

impl Col {
    fn from_u8(c: [u8; 3]) -> Self {
        Col([c[0] as f32, c[1] as f32, c[2] as f32])
    }
    fn scale(self, k: f32) -> Self {
        Col([self.0[0] * k, self.0[1] * k, self.0[2] * k])
    }
    fn mix(self, other: Col, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Col([
            self.0[0] + (other.0[0] - self.0[0]) * t,
            self.0[1] + (other.0[1] - self.0[1]) * t,
            self.0[2] + (other.0[2] - self.0[2]) * t,
        ])
    }
    fn hsv(h: f32, s: f32, v: f32) -> Self {
        let h = (h % 360.0 + 360.0) % 360.0 / 60.0;
        let c = v * s;
        let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match h as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Col([(r + m) * 255.0, (g + m) * 255.0, (b + m) * 255.0])
    }
}

/// Blend one straight-alpha color over a pixel with alpha `a` in 0..1.
fn blend_px(buf: &mut [u8], idx: usize, col: Col, a: f32) {
    if a <= 0.0 {
        return;
    }
    let sa = a.clamp(0.0, 1.0);
    let dst = &mut buf[idx * 4..idx * 4 + 4];
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return;
    }
    let c = &col.0;
    for k in 0..3 {
        let sc = c[k].clamp(0.0, 255.0);
        let dc = dst[k] as f32;
        dst[k] = ((sc * sa + dc * da * (1.0 - sa)) / out_a).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn blend_rgba_px(buf: &mut [u8], idx: usize, src: [f32; 4], mul: f32) {
    let sa = (src[3] / 255.0) * mul;
    if sa <= 0.0 {
        return;
    }
    blend_px(buf, idx, Col([src[0], src[1], src[2]]), sa);
}

fn is_fg(mask: &[f32], i: usize) -> bool {
    mask[i] > 0.45
}

/// Cheap octagonal distance to the nearest filled mask pixel, in pixels.
fn distance_field(mask: &[f32], w: usize, h: usize) -> Vec<f32> {
    let inf = 1.0e9f32;
    let mut d = vec![inf; w * h];
    let mut any = false;
    for i in 0..w * h {
        if is_fg(mask, i) {
            d[i] = 0.0;
            any = true;
        }
    }
    if !any {
        return d;
    }
    let diag = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut best = d[i];
            if x > 0 {
                best = best.min(d[i - 1] + 1.0);
            }
            if y > 0 {
                best = best.min(d[i - w] + 1.0);
                if x > 0 {
                    best = best.min(d[i - w - 1] + diag);
                }
                if x + 1 < w {
                    best = best.min(d[i - w + 1] + diag);
                }
            }
            d[i] = best;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut best = d[i];
            if x + 1 < w {
                best = best.min(d[i + 1] + 1.0);
            }
            if y + 1 < h {
                best = best.min(d[i + w] + 1.0);
                if x + 1 < w {
                    best = best.min(d[i + w + 1] + diag);
                }
                if x > 0 {
                    best = best.min(d[i + w - 1] + diag);
                }
            }
            d[i] = best;
        }
    }
    d
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    if (e1 - e0).abs() < 1e-6 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------
// Signed distance helpers for shapes
// ---------------------------------------------------------------------------

type Pt = (f32, f32);

fn sd_circle(p: Pt, c: Pt, r: f32) -> f32 {
    ((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt() - r
}

fn sd_box(p: Pt, c: Pt, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (p.0 - c.0).abs() - (hw - r).max(0.0);
    let qy = (p.1 - c.1).abs() - (hh - r).max(0.0);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn sd_ellipse(p: Pt, c: Pt, rx: f32, ry: f32) -> f32 {
    let dx = (p.0 - c.0) / rx;
    let dy = (p.1 - c.1) / ry;
    let k = (dx * dx + dy * dy).sqrt().max(1e-5);
    (k - 1.0) * rx.min(ry)
}

fn sd_polygon(p: Pt, pts: &[Pt]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 1e9;
    }
    let mut d = (p.0 - pts[0].0).powi(2) + (p.1 - pts[0].1).powi(2);
    let mut s = 1.0f32;
    let mut j = n - 1;
    for i in 0..n {
        let e = (pts[j].0 - pts[i].0, pts[j].1 - pts[i].1);
        let w = (p.0 - pts[i].0, p.1 - pts[i].1);
        let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-9)).clamp(0.0, 1.0);
        let b = (w.0 - e.0 * t, w.1 - e.1 * t);
        d = d.min(b.0 * b.0 + b.1 * b.1);
        let c1 = p.1 >= pts[i].1;
        let c2 = p.1 < pts[j].1;
        let c3 = e.0 * w.1 > e.1 * w.0;
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

fn sd_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let e = (b.0 - a.0, b.1 - a.1);
    let w = (p.0 - a.0, p.1 - a.1);
    let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-9)).clamp(0.0, 1.0);
    let b2 = (w.0 - e.0 * t, w.1 - e.1 * t);
    (b2.0 * b2.0 + b2.1 * b2.1).sqrt()
}

// ---------------------------------------------------------------------------
// Text layout
// ---------------------------------------------------------------------------

struct GlyphDraw {
    x: f32,
    y: f32,
    m: fontdue::Metrics,
    bmp: Vec<u8>,
}

struct TextLayout {
    px: f32,
    block_w: f32,
    block_h: f32,
    glyphs: Vec<GlyphDraw>,
    underlines: Vec<(f32, f32, f32, f32)>,
}

fn case_text(text: &str, mode: u8) -> String {
    match mode {
        1 => text.to_uppercase(),
        2 => text.to_lowercase(),
        3 => text
            .split(' ')
            .map(|w| {
                let mut cs = w.chars();
                match cs.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => text.to_string(),
    }
}

fn layout_text(ov: &Overlay, out_h: u32) -> TextLayout {
    let font = overlay_font(ov);
    let px = (out_h as f32 * ov.size).round().clamp(10.0, out_h as f32 * 2.0);
    let metric = font.horizontal_line_metrics(px);
    let (ascent, base_line) = match metric {
        Some(m) => (m.ascent, m.new_line_size.max(px * 1.20)),
        None => (px * 0.80, px * 1.25),
    };
    let line_h = (base_line + ov.line_spacing * px * 0.10).max(px * 0.85);
    let char_gap = ov.char_spacing * px * 0.045;
    let text = case_text(&ov.text, ov.case_mode);
    let mut lines: Vec<String> = if text.is_empty() {
        vec![" ".to_string()]
    } else {
        text.split('\n').map(|s| s.to_string()).collect()
    };
    // 0.3.3 captions: a two-line caption splits long text at a word break.
    if ov.caption_two_lines && lines.len() == 1 {
        let words: Vec<&str> = lines[0].split(' ').filter(|w| !w.is_empty()).collect();
        if words.len() > 1 {
            let mid = words.len().div_ceil(2);
            lines = vec![words[..mid].join(" "), words[mid..].join(" ")];
        }
    }
    let bold_off = if ov.bold { (px * 0.045).max(1.0) } else { 0.0 };
    // Preset typeface shapes: condensed, wide or script-like spacing.
    let style_adv = match ov.font_style {
        1 => 0.80,
        2 => 1.14,
        3 => 1.03,
        _ => 1.0,
    };

    // First pass: positions per line.
    let mut laid: Vec<(f32, Vec<(f32, fontdue::Metrics, Vec<u8>)>)> = Vec::new();
    let mut block_w = 0.0f32;
    for line in &lines {
        let chars: Vec<char> = line.chars().collect();
        let mut pen = 0.0f32;
        let mut glyphs = Vec::new();
        for (ci, ch) in chars.iter().enumerate() {
            let (m, bmp) = font.rasterize(*ch, px);
            glyphs.push((pen, m, bmp));
            let adv = m.advance_width * style_adv;
            pen += adv + char_gap;
            if ci + 1 < chars.len() {
                let _ = ci;
            }
        }
        if !chars.is_empty() {
            pen -= char_gap;
        }
        pen += bold_off;
        block_w = block_w.max(pen.max(1.0));
        laid.push((pen.max(1.0), glyphs));
    }
    let block_h = line_h * lines.len() as f32;

    let mut out_glyphs: Vec<GlyphDraw> = Vec::new();
    let mut underlines: Vec<(f32, f32, f32, f32)> = Vec::new();
    for (li, (line_w, glyphs)) in laid.iter().enumerate() {
        let extra = (block_w - *line_w).max(0.0);
        let justify = ov.align == 3 && li + 1 < laid.len() && glyphs.len() > 1;
        let (xoff, spread) = if justify {
            (0.0, extra / (glyphs.len() - 1) as f32)
        } else if ov.align == 2 {
            (extra, 0.0)
        } else if ov.align == 1 {
            (extra / 2.0, 0.0)
        } else {
            (0.0, 0.0)
        };
        let baseline = ascent + li as f32 * line_h;
        for (gi, (pen, m, bmp)) in glyphs.iter().enumerate() {
            let gx = xoff + *pen + spread * gi as f32;
            let gy = baseline - (m.ymin + m.height as i32) as f32;
            out_glyphs.push(GlyphDraw {
                x: gx,
                y: gy,
                m: *m,
                bmp: bmp.clone(),
            });
            if bold_off > 0.0 {
                out_glyphs.push(GlyphDraw {
                    x: gx + bold_off,
                    y: gy,
                    m: *m,
                    bmp: bmp.clone(),
                });
            }
        }
        if ov.underline {
            let uy = baseline + px * 0.12;
            let th = (px * 0.07).max(1.5);
            underlines.push((xoff, uy, *line_w, th));
        }
    }
    TextLayout {
        px,
        block_w,
        block_h,
        glyphs: out_glyphs,
        underlines,
    }
}

// ---------------------------------------------------------------------------
// Layer artwork
// ---------------------------------------------------------------------------

/// Cached artwork of one overlay at one canvas size. The preview keeps these
/// so a 30 fps playback only re-transforms the layer instead of rebuilding it.
pub struct OverlayLayer {
    pub img: RgbaImage,
    pub block_w: f32,
    pub block_h: f32,
    pub px: f32,
    pub key: u64,
    pub text: bool,
    /// Text line boxes in layer pixels: (y0, y1, x0, x1). Used by the
    /// Typewriter / Erase reveal animation.
    pub lines: Vec<(f32, f32, f32, f32)>,
}

/// Hash of everything that affects the layer pixels (not the animated
/// transform, which changes per frame).
pub fn layer_key(ov: &Overlay, out_w: u32, out_h: u32) -> u64 {
    let mut clone = ov.clone();
    clone.x = 0.0;
    clone.y = 0.0;
    clone.scale = 1.0;
    clone.rotation = 0.0;
    clone.opacity = 1.0;
    clone.keyframes.clear();
    clone.gray = 0;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    out_w.hash(&mut h);
    out_h.hash(&mut h);
    serde_json::to_string(&clone).unwrap_or_default().hash(&mut h);
    h.finish()
}

/// Build the artwork layer for an overlay at canvas size `out_w` x `out_h`.
pub fn build_layer(ov: &Overlay, out_w: u32, out_h: u32) -> OverlayLayer {
    let key = layer_key(ov, out_w, out_h);
    match ov.kind {
        OverlayKind::Sticker => build_sticker_layer(ov, out_h, key),
        OverlayKind::Text | OverlayKind::Caption => build_text_layer(ov, out_w, out_h, key),
    }
}

fn build_text_layer(ov: &Overlay, _out_w: u32, out_h: u32, key: u64) -> OverlayLayer {
    let layout = layout_text(ov, out_h);
    let px = layout.px;
    let k = out_h as f32 / 1080.0;
    let effect = ov.effect;
    let bubble = if ov.bubble > 0 && ov.bg_enabled { ov.bubble } else { 0 };
    let stroke_on = ov.stroke_enabled || effect == 8;
    let stroke_px = if stroke_on && bubble == 0 {
        ov.stroke_width.max(1.0) * k
    } else if effect == 8 {
        (ov.stroke_width.max(6.0)) * k
    } else {
        0.0
    };
    let glow_px = if ov.glow_enabled || effect == 1 || effect == 3 {
        let mut r = ov.glow_radius.max(4.0) * k;
        if effect == 1 {
            r = r.max(px * 0.35);
        }
        if effect == 3 {
            r = r.max(px * 0.30);
        }
        r
    } else {
        0.0
    };
    let shadow_px = if ov.shadow_enabled || effect == 7 {
        (ov.shadow_offset.max(0.0) + ov.shadow_blur.max(1.0) * 2.0) * k
    } else {
        0.0
    };
    let bg_pad = if ov.bg_enabled || bubble > 0 {
        ov.bg_padding * k + stroke_px * 2.0 + 14.0
    } else {
        6.0
    };
    let bubble_extra = match bubble {
        3 => px * 0.22,
        4 => px * 0.55,
        5 => px * 0.42,
        6 => px * 0.16,
        7 => px * 0.16,
        8 => px * 0.30,
        10 => px * 0.10,
        14 => px * 0.28,
        _ => 0.0,
    };
    let reflect_extra = if effect == 9 { layout.block_h * 0.85 } else { 0.0 };
    let pad = (stroke_px * 1.2 + glow_px * 1.25 + shadow_px + bg_pad + bubble_extra + 10.0).ceil();
    let lw = (layout.block_w + pad * 2.0).ceil().max(8.0) as u32;
    let lh = (layout.block_h + reflect_extra + pad * 2.0).ceil().max(8.0) as u32;
    let (lwi, lhi) = (lw as usize, lh as usize);
    let mut img = RgbaImage::from_pixel(lw, lh, Rgba([0, 0, 0, 0]));

    // Text mask at layer coordinates. The text block is centered horizontally
    // and sits at the top of the layer, so the reflection fits below it.
    let block_x = pad;
    let block_y = pad;
    let mut mask = vec![0.0f32; lwi * lhi];
    for g in &layout.glyphs {
        if g.m.width == 0 || g.m.height == 0 {
            continue;
        }
        let gx = (block_x + g.x).round() as i32 + g.m.xmin;
        let gy = (block_y + g.y).round() as i32;
        for row in 0..g.m.height {
            for col in 0..g.m.width {
                let cov = g.bmp[row * g.m.width + col];
                if cov == 0 {
                    continue;
                }
                let x = gx + col as i32;
                let y = gy + row as i32;
                if x < 0 || y < 0 || x as usize >= lwi || y as usize >= lhi {
                    continue;
                }
                let idx = y as usize * lwi + x as usize;
                mask[idx] = mask[idx].max(cov as f32 / 255.0);
            }
        }
    }
    for (ux, uy, uw, uh) in &layout.underlines {
        let x0 = (block_x + *ux).round() as i32;
        let x1 = (block_x + *ux + *uw).round() as i32;
        let y0 = (block_y + *uy).round() as i32;
        let y1 = (block_y + *uy + *uh).ceil() as i32;
        for y in y0.max(0)..y1.min(lhi as i32) {
            for x in x0.max(0)..x1.min(lwi as i32) {
                mask[y as usize * lwi + x as usize] = 1.0;
            }
        }
    }

    let dist = distance_field(&mask, lwi, lhi);
    let fill_col = Col::from_u8(ov.color);
    let buf = img.as_mut();

    // Pixel-position helpers.
    let block_rect = (block_x, block_y, layout.block_w, layout.block_h);

    // Precompute effect sampling closure inputs.
    fn dist_at(dist: &[f32], w: usize, h: usize, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
            return 1.0e9;
        }
        dist[y as usize * w + x as usize]
    }

    // ---- 1. Glow behind everything ----
    if glow_px > 0.5 {
        let glow_col = if effect == 3 {
            Col::from_u8([255, 116, 20])
        } else if effect == 1 {
            fill_col
        } else {
            Col::from_u8(ov.glow_color)
        };
        let strength = if effect == 1 || effect == 3 { 0.95 } else { 0.85 };
        for y in 0..lhi {
            for x in 0..lwi {
                let d = dist[y * lwi + x];
                if d <= 0.0 || d >= glow_px {
                    continue;
                }
                let a = (1.0 - d / glow_px).powf(2.0) * strength;
                blend_px(buf, y * lwi + x, glow_col, a);
            }
        }
    }

    // ---- 2. Shadow (user shadow or Drop Shadow effect) ----
    if shadow_px > 0.5 {
        let off = if effect == 7 {
            let d = (9.0 * k).max(3.0);
            (d, d)
        } else {
            (ov.shadow_offset * k, ov.shadow_offset * k)
        };
        let radius = (ov.shadow_blur.max(1.0) * k).max(1.0);
        let sc = if effect == 7 {
            Col::from_u8([0, 0, 0])
        } else {
            Col::from_u8(ov.shadow_color)
        };
        let strength = if effect == 7 { 0.88 } else { 0.72 };
        let ox = off.0.round() as i32;
        let oy = off.1.round() as i32;
        for y in 0..lhi {
            for x in 0..lwi {
                let sx = x as i32 - ox;
                let sy = y as i32 - oy;
                let d = dist_at(&dist, lwi, lhi, sx, sy);
                if d > radius {
                    continue;
                }
                let a = smoothstep(radius, radius - 1.2, d) * strength;
                if a > 0.0 {
                    blend_px(buf, y * lwi + x, sc, a);
                }
            }
        }
    }

    // ---- 3. Background box or bubble shape ----
    if ov.bg_enabled || bubble > 0 {
        let bgc = Col::from_u8(ov.bg_color);
        let bg_a = if bubble > 0 {
            if ov.bg_opacity <= 0.001 { 0.0 } else { ov.bg_opacity }
        } else {
            ov.bg_opacity
        };
        let bg_radius_px = ov.bg_radius * k;
        let bw = layout.block_w + ov.bg_padding * k * 2.0;
        let bh = layout.block_h + ov.bg_padding * k * 2.0;
        let cx = block_x + layout.block_w / 2.0;
        let cy = block_y + layout.block_h / 2.0;
        let hw = bw / 2.0;
        let hh = bh / 2.0;
        let stroke_b = if (bubble > 0 || ov.bubble > 0) && ov.stroke_enabled {
            (ov.stroke_width.max(1.0) * k).max(1.5)
        } else {
            0.0
        };
        let sc_col = Col::from_u8(ov.stroke_color);
        // Glow around the bubble shape when the bubble asks for it.
        let bubble_glow = if ov.glow_enabled && bubble > 0 { ov.glow_radius * k } else { 0.0 };
        let gc = Col::from_u8(ov.glow_color);
        for y in 0..lhi {
            for x in 0..lwi {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let sd = bubble_sdf(bubble, p, (cx, cy), hw, hh, bg_radius_px, layout.block_h, layout.px);
                if bubble_glow > 0.5 && sd > 0.0 && sd < bubble_glow {
                    let a = (1.0 - sd / bubble_glow).powf(2.0) * 0.75;
                    blend_px(buf, y * lwi + x, gc, a);
                }
                if bg_a > 0.001 {
                    let cov = (0.5 - sd).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        // Tape strip gets subtle shading stripes.
                        let c = if bubble == 13 {
                            let stripe = if (x / 9) % 2 == 0 { 0.97 } else { 1.0 };
                            bgc.scale(stripe)
                        } else {
                            bgc
                        };
                        blend_px(buf, y * lwi + x, c, cov * bg_a);
                    }
                }
                if stroke_b > 0.0 {
                    let a = (stroke_b * 0.5 + 0.5 - sd.abs()).clamp(0.0, 1.0);
                    if a > 0.0 {
                        blend_px(buf, y * lwi + x, sc_col, a);
                    }
                }
            }
        }
    }

    // ---- 4. Effect extras behind the fill ----
    match effect {
        6 => {
            // 3D extrusion: stacked copies down-right in a dark shade.
            let depth = (px * 0.10).max(3.0);
            let steps = depth.round().max(2.0) as i32;
            let ec = fill_col.scale(0.35);
            for s in (1..=steps).rev() {
                let ox = (s as f32 * 0.65).round() as i32;
                let oy = s;
                for y in 0..lhi {
                    for x in 0..lwi {
                        let sx = x as i32 - ox;
                        let sy = y as i32 - oy;
                        if sx < 0 || sy < 0 || sx as usize >= lwi || sy as usize >= lhi {
                            continue;
                        }
                        let m = mask[sy as usize * lwi + sx as usize];
                        if m > 0.02 {
                            let c = fill_col.scale(0.22 + 0.4 * (1.0 - s as f32 / steps as f32));
                            blend_px(buf, y * lwi + x, c, m);
                        }
                    }
                }
            }
            let _ = ec;
        }
        9 => {
            // Reflection: flipped faded copy below the text.
            let top = block_y + layout.block_h;
            let refl_h = (layout.block_h * 0.85).min(lhi as f32 - top - 2.0);
            if refl_h > 1.0 {
                for yy in 0..(refl_h as i32) {
                    let y = top as i32 + 2 + yy;
                    if y < 0 || y as usize >= lhi {
                        continue;
                    }
                    let src_y = (top - 1.0 - yy as f32).round() as i32;
                    if src_y < 0 || src_y as usize >= lhi {
                        continue;
                    }
                    let fade = (1.0 - yy as f32 / refl_h).clamp(0.0, 1.0) * 0.42;
                    for x in 0..lwi {
                        let m = mask[src_y as usize * lwi + x];
                        if m > 0.02 {
                            blend_px(buf, y as usize * lwi + x, fill_col.scale(0.85), m * fade);
                        }
                    }
                }
            }
        }
        13 => {
            // Retro: orange and teal offset copies behind the text.
            for (ox, oy, col) in [(-4.0f32, 3.0f32, [255, 120, 40]), (4.0, -3.0, [40, 220, 210])] {
                let ox = (ox * k).round() as i32;
                let oy = (oy * k).round() as i32;
                let c = Col::from_u8(col);
                for y in 0..lhi {
                    for x in 0..lwi {
                        let m = mask_at(&mask, lwi, lhi, (x as i32 - ox) as f32, (y as i32 - oy) as f32);
                        if m > 0.02 {
                            blend_px(buf, y * lwi + x, c, m * 0.85);
                        }
                    }
                }
            }
        }
        10 => {
            // Stamp: a whitish block the text later erodes with grain.
            let _ = &block_rect;
        }
        _ => {}
    }

    // ---- 5. Text stroke (not for bubbles: their stroke draws the bubble) ----
    if stroke_on && bubble == 0 && effect != 8 {
        let r = (ov.stroke_width.max(1.0) * k).max(1.0);
        let sc = Col::from_u8(ov.stroke_color);
        for y in 0..lhi {
            for x in 0..lwi {
                let d = dist[y * lwi + x];
                if d <= r + 1.0 {
                    let a = (r + 0.5 - d).clamp(0.0, 1.0);
                    if a > 0.0 {
                        blend_px(buf, y * lwi + x, sc, a);
                    }
                }
            }
        }
    }

    // ---- 6. Fill and fill effects ----
    if effect == 8 {
        // Outline only: the stroke becomes the visible shape.
        let r = (ov.stroke_width.max(6.0) * k).max(2.0);
        let c = fill_col;
        for y in 0..lhi {
            for x in 0..lwi {
                let d = dist[y * lwi + x];
                // Inside the text stays clear; only a ring at distance r.
                let ring = (1.0 - (d - r).abs()).clamp(0.0, 1.0);
                if ring > 0.0 {
                    blend_px(buf, y * lwi + x, c, ring);
                }
            }
        }
    } else {
        let bx0 = block_x;
        let bx1 = block_x + layout.block_w;
        let by0 = block_y;
        let by1 = block_y + layout.block_h;
        let px_safe = px.max(1.0);
        for y in 0..lhi {
            for x in 0..lwi {
                let idx = y * lwi + x;
                let mut m = mask[idx];
                // Pixel effect: quantize coverage into blocks.
                if effect == 5 {
                    let blur = (px_safe * 0.16).max(3.0);
                    let qx = ((x as f32 / blur).floor() + 0.5) * blur;
                    let qy = ((y as f32 / blur).floor() + 0.5) * blur;
                    m = mask_at(&mask, lwi, lhi, qx, qy);
                }
                // Water effect: sine wave displacement.
                if effect == 14 {
                    let amp = (px_safe * 0.08).max(2.0);
                    let wave = ((y as f32 * 0.09) + (x as f32 * 0.015)).sin() * amp;
                    m = mask_at(&mask, lwi, lhi, x as f32 + wave, y as f32);
                }
                if effect == 10 {
                    // Stamp: small holes from a stable hash, plus grain.
                    let hsh = hash2(x as u32, y as u32);
                    if hsh < 0.10 {
                        m *= 0.0;
                    } else {
                        m *= 0.72 + 0.28 * hsh;
                    }
                }
                if effect == 11 {
                    // Film grain: salt and pepper holes and bright specks.
                    let hsh = hash2(x as u32, y as u32);
                    if hsh < 0.045 {
                        m *= 0.15;
                    } else if hsh > 0.965 {
                        m = (m + 0.35).min(1.0);
                    }
                }
                if effect == 16 {
                    // Sketch: hatch lines.
                    let hatch = ((x as i32 + y as i32 * 2) % 7 + 7) % 7;
                    if hatch < 2 {
                        m *= 0.9;
                    } else {
                        m *= 0.22;
                    }
                }
                if m <= 0.003 {
                    continue;
                }
                let fy = ((y as f32 - by0) / (by1 - by0).max(1.0)).clamp(0.0, 1.0);
                let fx = ((x as f32 - bx0) / (bx1 - bx0).max(1.0)).clamp(0.0, 1.0);
                let col = match effect {
                    1 => fill_col.scale(1.0).mix(Col([255.0, 255.0, 255.0]), 0.35),
                    2 => {
                        let top = fill_col.mix(Col([255.0, 255.0, 255.0]), 0.45);
                        let bottom = Col([fill_col.0[2], fill_col.0[0] * 0.6, 255.0 - fill_col.0[1] * 0.5]);
                        top.mix(bottom, fy)
                    }
                    3 => {
                        let hot = Col::from_u8([255, 240, 110]);
                        let mid = Col::from_u8([255, 136, 24]);
                        let low = Col::from_u8([196, 28, 12]);
                        if fy < 0.5 {
                            hot.mix(mid, fy * 2.0)
                        } else {
                            mid.mix(low, (fy - 0.5) * 2.0)
                        }
                    }
                    5 => fill_col.scale(0.9),
                    6 => fill_col.scale(0.92),
                    7 => fill_col,
                    9 => fill_col.scale(0.92),
                    10 => fill_col.mix(Col([90.0, 20.0, 20.0]), 0.35),
                    11 => {
                        let n = 0.78 + 0.35 * hash2(x as u32 * 7 + 3, y as u32 * 3 + 1);
                        fill_col.scale(n)
                    }
                    12 => {
                        // Chrome: bands across the letter height.
                        let band = (fy * 3.0).fract();
                        let stops = [
                            Col::from_u8([255, 255, 255]),
                            Col::from_u8([160, 176, 196]),
                            Col::from_u8([52, 60, 80]),
                            Col::from_u8([228, 236, 246]),
                        ];
                        let seg = (fy * 3.0).floor().clamp(0.0, 2.0) as usize;
                        stops[seg].mix(stops[seg + 1], band).mix(fill_col, 0.15)
                    }
                    13 => fill_col.mix(Col::from_u8([250, 238, 200]), 0.55),
                    14 => {
                        let shim = ((x as f32 * 0.06).sin() * 0.5 + 0.5) * 0.3;
                        fill_col.mix(Col::from_u8([150, 220, 255]), 0.25 + 0.15 * fy).scale(0.9 + shim)
                    }
                    15 => Col::hsv(fx * 300.0 + fy * 40.0, 0.85, 1.0),
                    16 => {
                        let g = (fill_col.0[0] + fill_col.0[1] + fill_col.0[2]) / 3.0;
                        Col([g, g, g])
                    }
                    4 => fill_col,
                    _ => fill_col,
                };
                let alpha = if effect == 15 || effect == 3 {
                    m
                } else if effect == 11 {
                    m.min(1.0)
                } else {
                    m
                };
                blend_px(buf, idx, col, alpha);
            }
        }
        // Glitch copies (red / cyan offsets and slice jumps).
        if effect == 4 {
            let off = (px * 0.05).max(2.0).round() as i32;
            let rc = Col::from_u8([255, 40, 60]);
            let cc = Col::from_u8([40, 240, 255]);
            for y in 0..lhi {
                let slice = if ((y / ((px * 0.45).max(6.0) as usize)) % 3) == 1 {
                    (px * 0.10) as i32 * if (y / 9) % 2 == 0 { 1 } else { -1 }
                } else {
                    0
                };
                for x in 0..lwi {
                    let m_main = mask[y * lwi + x];
                    if m_main > 0.02 {
                        continue;
                    }
                    let m_r = mask_at(&mask, lwi, lhi, (x as i32 - off - slice) as f32, y as f32);
                    let m_c = mask_at(&mask, lwi, lhi, (x as i32 + off - slice) as f32, y as f32);
                    if m_r > 0.05 {
                        blend_px(buf, y * lwi + x, rc, m_r * 0.8);
                    }
                    if m_c > 0.05 {
                        blend_px(buf, y * lwi + x, cc, m_c * 0.8);
                    }
                }
            }
        }
    }

    // Text line boxes in layer pixels for the Typewriter reveal.
    let mut lines: Vec<(f32, f32, f32, f32)> = Vec::new();
    for g in &layout.glyphs {
        if g.m.width == 0 || g.m.height == 0 {
            continue;
        }
        let gy0 = block_y + g.y;
        let gy1 = gy0 + g.m.height as f32;
        let gx0 = block_x + g.x + g.m.xmin as f32;
        let gx1 = gx0 + g.m.width as f32;
        if let Some(l) = lines.iter_mut().find(|l| gy0 < l.1 - 1.0 && gy1 > l.0 + 1.0) {
            l.0 = l.0.min(gy0);
            l.1 = l.1.max(gy1);
            l.2 = l.2.min(gx0);
            l.3 = l.3.max(gx1);
        } else {
            lines.push((gy0, gy1, gx0, gx1));
        }
    }
    for (ux, uy, uw, uh) in &layout.underlines {
        let gy0 = block_y + *uy;
        let gy1 = gy0 + *uh;
        let gx0 = block_x + *ux;
        let gx1 = gx0 + *uw;
        if let Some(l) = lines.iter_mut().find(|l| gy0 < l.1 && gy1 > l.0) {
            l.0 = l.0.min(gy0);
            l.1 = l.1.max(gy1);
            l.2 = l.2.min(gx0);
            l.3 = l.3.max(gx1);
        } else {
            lines.push((gy0, gy1, gx0, gx1));
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));

    OverlayLayer {
        img,
        block_w: layout.block_w,
        block_h: layout.block_h,
        px,
        key,
        text: true,
        lines,
    }
}

fn mask_at(mask: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let xi = x.round() as i32;
    let yi = y.round() as i32;
    if xi < 0 || yi < 0 || xi as usize >= w || yi as usize >= h {
        return 0.0;
    }
    mask[yi as usize * w + xi as usize]
}

fn hash2(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Signed distance to a bubble shape. `shape` is the bubble id (0 = plain
/// rounded box). The box is centered on `c` with half sizes `hw`, `hh`.
fn bubble_sdf(shape: u32, p: Pt, c: Pt, hw: f32, hh: f32, radius: f32, block_h: f32, px: f32) -> f32 {
    let r = radius.clamp(0.0, hw.min(hh));
    match shape {
        0 => sd_box(p, c, hw, hh, r),
        1 | 2 => sd_box(p, c, hw, hh, r.max(hh * 0.45)),
        3 => {
            // Cloud: union of round bumps.
            let mut d = sd_ellipse(p, c, hw, hh * 0.92);
            let bumps = [
                (-0.62f32, -0.10f32, 0.38f32),
                (-0.28, -0.42, 0.42),
                (0.16, -0.44, 0.44),
                (0.60, -0.16, 0.38),
                (0.30, 0.34, 0.36),
                (-0.34, 0.32, 0.36),
            ];
            for (bx, by, br) in bumps {
                d = d.min(sd_circle(p, (c.0 + bx * hw, c.1 + by * hh), br * hh));
            }
            d
        }
        4 => {
            // Oval speech balloon with a tail at the bottom left.
            let body = sd_ellipse(p, (c.0, c.1 - block_h * 0.08), hw * 1.02, hh * 1.02);
            let tx = c.0 - hw * 0.42;
            let ty = c.1 + hh * 0.72;
            let tail = sd_polygon(
                p,
                &[
                    (tx - px * 0.22, ty),
                    (tx + px * 0.30, ty - px * 0.12),
                    (tx - px * 0.10, ty + px * 0.42),
                ],
            );
            body.min(tail)
        }
        5 => {
            // Burst: spiky star.
            let pts = star_points(c, hw * 1.24, hh * 1.28, 12, 0.72);
            sd_polygon(p, &pts)
        }
        6 => {
            // Stamp: scalloped edge from repeated circles around the box.
            let mut d = sd_box(p, c, hw * 0.96, hh * 0.96, r.max(4.0));
            let n = 18;
            for i in 0..n {
                let a = i as f32 / n as f32 * 2.0 * PI;
                let bx = c.0 + a.cos() * hw * 0.94;
                let by = c.1 + a.sin() * hh * 0.90;
                d = d.min(sd_circle(p, (bx, by), hh * 0.22));
            }
            d
        }
        7 => {
            // Banner: center box with notched ribbon ends.
            let mut d = sd_box(p, c, hw, hh * 0.86, 3.0);
            let notch = hh * 0.34;
            // Cut a V from both ends.
            let left_tri = sd_polygon(
                p,
                &[
                    (c.0 - hw - 2.0, c.1),
                    (c.0 - hw + notch, c.1 - hh * 0.5),
                    (c.0 - hw + notch, c.1 + hh * 0.5),
                ],
            );
            let right_tri = sd_polygon(
                p,
                &[
                    (c.0 + hw + 2.0, c.1),
                    (c.0 + hw - notch, c.1 - hh * 0.5),
                    (c.0 + hw - notch, c.1 + hh * 0.5),
                ],
            );
            let cut = left_tri.min(right_tri);
            d = d.max(-cut);
            d
        }
        8 => {
            // Tag: box with a pointed right end and a hole.
            let mut d = sd_box(p, (c.0 - hw * 0.16, c.1), hw * 0.86, hh, r.max(4.0));
            let tip = sd_polygon(
                p,
                &[
                    (c.0 + hw * 0.66, c.1 - hh),
                    (c.0 + hw * 1.06, c.1),
                    (c.0 + hw * 0.66, c.1 + hh),
                    (c.0 + hw * 0.66, c.1 + hh),
                ],
            );
            d = d.min(tip);
            let hole = sd_circle(p, (c.0 - hw * 0.72, c.1), hh * 0.16);
            d.max(-hole - 0.5)
        }
        9 => {
            // Highlight stripe: wide, slightly slanted band.
            let slant = (p.1 - c.1) * 0.28;
            sd_box((p.0 - slant, p.1), c, hw * 1.04, hh * 0.72, 3.0)
        }
        10 => sd_box(p, c, hw, hh, r),
        11 => sd_box(p, c, hw, hh, 4.0),
        12 => sd_box(p, c, hw, hh, r.max(6.0)),
        13 => {
            // Tape: strip with jagged ends.
            let jag = (p.1 * 0.55).sin() * 3.0;
            sd_box((p.0, p.1), c, hw * 1.02 + jag, hh * 0.70, 1.5)
        }
        14 => {
            // Label: rounded box with an arrow cut at the left.
            let mut d = sd_box(p, c, hw, hh, r.max(8.0));
            let notch = hh * 0.30;
            let cut = sd_polygon(
                p,
                &[
                    (c.0 - hw - 2.0, c.1),
                    (c.0 - hw + notch, c.1 - hh * 0.34),
                    (c.0 - hw + notch, c.1 + hh * 0.34),
                ],
            );
            d = d.max(-cut);
            d
        }
        15 => sd_box(p, c, hw, hh, r.max(hh * 0.45)),
        16 => sd_box(p, c, hw, hh, r.max(hh * 0.45)),
        _ => sd_box(p, c, hw, hh, r),
    }
}

fn star_points(c: Pt, rx: f32, ry: f32, points: usize, inner: f32) -> Vec<Pt> {
    let mut pts = Vec::new();
    let n = points * 2;
    for i in 0..n {
        let a = -PI / 2.0 + i as f32 * 2.0 * PI / n as f32;
        let k = if i % 2 == 0 { 1.0 } else { inner };
        pts.push((c.0 + a.cos() * rx * k, c.1 + a.sin() * ry * k));
    }
    pts
}

// ---------------------------------------------------------------------------
// Sticker and avatar layers (plain code drawings)
// ---------------------------------------------------------------------------

fn build_sticker_layer(ov: &Overlay, out_h: u32, key: u64) -> OverlayLayer {
    let d = (out_h as f32 * ov.size).round().clamp(8.0, out_h as f32 * 4.0);
    // 0.3.3: vector sticker from the sticker set, drawn in code.
    if ov.sticker != 0 {
        let img = crate::stickers::render_sticker(ov.sticker, d.round() as u32, ov.tint, ov.tint_amount);
        return OverlayLayer {
            img,
            block_w: d,
            block_h: d,
            px: d,
            key,
            text: false,
            lines: Vec::new(),
        };
    }
    let pad = (d * 0.12 + 4.0).ceil();
    let size = (d + pad * 2.0).ceil() as u32;
    let s = size as usize;
    let mut img = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    let buf = img.as_mut();
    let c = (s as f32 / 2.0, s as f32 / 2.0);
    let r = d / 2.0;
    let base = Col::from_u8(ov.color);
    let dark = base.scale(0.12);
    let accent = match ov.shape {
        StickerShape::AvatarCat => Col::from_u8([255, 190, 90]),
        StickerShape::AvatarBot => Col::from_u8([120, 200, 255]),
        StickerShape::AvatarStar => Col::from_u8([255, 220, 80]),
        _ => Col::from_u8([255, 170, 120]),
    };
    let bg = match ov.kind {
        OverlayKind::Sticker if matches!(ov.shape, StickerShape::AvatarRound | StickerShape::AvatarCat | StickerShape::AvatarBot | StickerShape::AvatarStar) => {
            Col::from_u8([38, 40, 56])
        }
        _ => base,
    };
    for y in 0..s {
        for x in 0..s {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let idx = y * s + x;
            match ov.shape {
                StickerShape::Circle => {
                    let sd = sd_circle(p, c, r);
                    let a = (0.5 - sd).clamp(0.0, 1.0);
                    blend_px(buf, idx, base, a);
                }
                StickerShape::Square => {
                    let sd = sd_box(p, c, r * 0.86, r * 0.86, r * 0.12);
                    let a = (0.5 - sd).clamp(0.0, 1.0);
                    blend_px(buf, idx, base, a);
                }
                StickerShape::Triangle => {
                    let pts = [(c.0, c.1 - r * 0.95), (c.0 + r * 0.92, c.1 + r * 0.78), (c.0 - r * 0.92, c.1 + r * 0.78)];
                    let sd = sd_polygon(p, &pts);
                    blend_px(buf, idx, base, (0.5 - sd).clamp(0.0, 1.0));
                }
                StickerShape::Star => {
                    let pts = star_points(c, r * 1.02, r * 1.02, 5, 0.42);
                    let sd = sd_polygon(p, &pts);
                    blend_px(buf, idx, base, (0.5 - sd).clamp(0.0, 1.0));
                }
                StickerShape::AvatarRound => {
                    // Round avatar badge: colored ring, face, eyes, smile.
                    let ring = sd_circle(p, c, r);
                    blend_px(buf, idx, bg, (0.5 - ring).clamp(0.0, 1.0));
                    let face = sd_circle(p, (c.0, c.1 - r * 0.04), r * 0.68);
                    blend_px(buf, idx, accent, (0.5 - face).clamp(0.0, 1.0));
                    let e1 = sd_circle(p, (c.0 - r * 0.24, c.1 - r * 0.12), r * 0.085);
                    let e2 = sd_circle(p, (c.0 + r * 0.24, c.1 - r * 0.12), r * 0.085);
                    blend_px(buf, idx, dark, (0.5 - e1.min(e2)).clamp(0.0, 1.0));
                    // Smile: lower ring of a circle.
                    let sm = ((p.0 - c.0).powi(2) + (p.1 - (c.1 + r * 0.02)).powi(2)).sqrt() - r * 0.34;
                    let thick = (sm.abs() - r * 0.055).max(0.0);
                    let mask = if p.1 > c.1 + r * 0.14 && ((p.0 - c.0).abs() < r * 0.32) {
                        (0.5 - thick).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    blend_px(buf, idx, dark, mask);
                }
                StickerShape::AvatarCat => {
                    // Cat face badge with ears, eyes, nose and whiskers.
                    let ring = sd_circle(p, c, r);
                    blend_px(buf, idx, bg, (0.5 - ring).clamp(0.0, 1.0));
                    let left_ear = sd_polygon(
                        p,
                        &[
                            (c.0 - r * 0.62, c.1 - r * 0.30),
                            (c.0 - r * 0.52, c.1 - r * 0.92),
                            (c.0 - r * 0.14, c.1 - r * 0.54),
                        ],
                    );
                    let right_ear = sd_polygon(
                        p,
                        &[
                            (c.0 + r * 0.62, c.1 - r * 0.30),
                            (c.0 + r * 0.52, c.1 - r * 0.92),
                            (c.0 + r * 0.14, c.1 - r * 0.54),
                        ],
                    );
                    let head = sd_circle(p, (c.0, c.1 + r * 0.04), r * 0.64);
                    blend_px(buf, idx, accent, (0.5 - head.min(left_ear).min(right_ear)).clamp(0.0, 1.0));
                    let e1 = sd_circle(p, (c.0 - r * 0.24, c.1 - r * 0.04), r * 0.09);
                    let e2 = sd_circle(p, (c.0 + r * 0.24, c.1 - r * 0.04), r * 0.09);
                    blend_px(buf, idx, dark, (0.5 - e1.min(e2)).clamp(0.0, 1.0));
                    let nose = sd_polygon(
                        p,
                        &[
                            (c.0 - r * 0.08, c.1 + r * 0.16),
                            (c.0 + r * 0.08, c.1 + r * 0.16),
                            (c.0, c.1 + r * 0.28),
                        ],
                    );
                    blend_px(buf, idx, Col::from_u8([255, 120, 150]), (0.5 - nose).clamp(0.0, 1.0));
                    for (a, b) in [
                        ((c.0 - r * 0.30, c.1 + r * 0.22), (c.0 - r * 0.72, c.1 + r * 0.16)),
                        ((c.0 - r * 0.30, c.1 + r * 0.30), (c.0 - r * 0.72, c.1 + r * 0.36)),
                        ((c.0 + r * 0.30, c.1 + r * 0.22), (c.0 + r * 0.72, c.1 + r * 0.16)),
                        ((c.0 + r * 0.30, c.1 + r * 0.30), (c.0 + r * 0.72, c.1 + r * 0.36)),
                    ] {
                        let sd = sd_segment(p, a, b) - r * 0.02;
                        blend_px(buf, idx, dark, (0.5 - sd).clamp(0.0, 1.0) * 0.9);
                    }
                }
                StickerShape::AvatarBot => {
                    // Robot head: rounded box, antenna, eyes, mouth.
                    let ring = sd_circle(p, c, r);
                    blend_px(buf, idx, bg, (0.5 - ring).clamp(0.0, 1.0));
                    let ant = sd_segment(p, (c.0, c.1 - r * 0.50), (c.0, c.1 - r * 0.82)) - r * 0.04;
                    blend_px(buf, idx, accent, (0.5 - ant).clamp(0.0, 1.0));
                    let bulb = sd_circle(p, (c.0, c.1 - r * 0.86), r * 0.10);
                    blend_px(buf, idx, accent, (0.5 - bulb).clamp(0.0, 1.0));
                    let head = sd_box(p, (c.0, c.1 + r * 0.08), r * 0.58, r * 0.46, r * 0.18);
                    blend_px(buf, idx, accent, (0.5 - head).clamp(0.0, 1.0));
                    let e1 = sd_box(p, (c.0 - r * 0.24, c.1 + r * 0.02), r * 0.10, r * 0.10, r * 0.03);
                    let e2 = sd_box(p, (c.0 + r * 0.24, c.1 + r * 0.02), r * 0.10, r * 0.10, r * 0.03);
                    blend_px(buf, idx, dark, (0.5 - e1.min(e2)).clamp(0.0, 1.0));
                    let mouth = sd_box(p, (c.0, c.1 + r * 0.26), r * 0.24, r * 0.035, r * 0.02);
                    blend_px(buf, idx, dark, (0.5 - mouth).clamp(0.0, 1.0));
                    let ear1 = sd_box(p, (c.0 - r * 0.66, c.1 + r * 0.08), r * 0.07, r * 0.16, r * 0.03);
                    let ear2 = sd_box(p, (c.0 + r * 0.66, c.1 + r * 0.08), r * 0.07, r * 0.16, r * 0.03);
                    blend_px(buf, idx, accent, (0.5 - ear1.min(ear2)).clamp(0.0, 1.0));
                }
                StickerShape::AvatarStar => {
                    // Star badge with a smiling face.
                    let ring = sd_circle(p, c, r);
                    blend_px(buf, idx, bg, (0.5 - ring).clamp(0.0, 1.0));
                    let pts = star_points(c, r * 0.72, r * 0.74, 5, 0.46);
                    let sd = sd_polygon(p, &pts);
                    blend_px(buf, idx, accent, (0.5 - sd).clamp(0.0, 1.0));
                    let e1 = sd_circle(p, (c.0 - r * 0.18, c.1 - r * 0.06), r * 0.07);
                    let e2 = sd_circle(p, (c.0 + r * 0.18, c.1 - r * 0.06), r * 0.07);
                    blend_px(buf, idx, dark, (0.5 - e1.min(e2)).clamp(0.0, 1.0));
                    let smile = sd_segment(p, (c.0 - r * 0.14, c.1 + r * 0.12), (c.0 - r * 0.04, c.1 + r * 0.18)) - r * 0.035;
                    let smile2 = sd_segment(p, (c.0 - r * 0.04, c.1 + r * 0.18), (c.0 + r * 0.08, c.1 + r * 0.16)) - r * 0.035;
                    blend_px(buf, idx, dark, (0.5 - smile.min(smile2)).clamp(0.0, 1.0));
                }
            }
        }
    }
    OverlayLayer {
        img,
        block_w: d,
        block_h: d,
        px: d,
        key,
        text: false,
        lines: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Drawing a layer on a canvas with keyframe animation
// ---------------------------------------------------------------------------

/// Draw one cached layer onto `canvas` using the overlay transform at
/// `t_local` seconds from the overlay start. Rotation, scale, opacity and
/// keyframes are all applied here for preview and export alike.
pub fn draw_layer(canvas: &mut RgbaImage, layer: &OverlayLayer, ov: &Overlay, t_local: f64) {
    let state = ov.state_at(t_local);
    let fx = crate::anim::overlay_fx(ov, t_local);
    let opacity = (state.opacity * fx.alpha).clamp(0.0, 1.0);
    if opacity <= 0.003 || fx.reveal <= 0.001 {
        return;
    }
    let scale = state.scale.max(0.02) * fx.zoom;
    let scale_x = (scale * fx.sx).max(0.004);
    let scale_y = (scale * fx.sy).max(0.004);
    let (cw, ch) = canvas.dimensions();
    let (cwf, chf) = (cw as f32, ch as f32);
    let (lw, lh) = layer.img.dimensions();
    let (lwf, lhf) = (lw as f32, lh as f32);
    // Vertical alignment shifts the anchor point for text overlays.
    let valign_shift = if layer.text {
        match ov.valign {
            0 => layer.block_h * 0.5,
            2 => -layer.block_h * 0.5,
            _ => 0.0,
        }
    } else {
        0.0
    };
    let cx = (state.x + fx.dx) * cwf;
    let cy = (state.y + fx.dy) * chf + valign_shift * scale_y;
    let theta = (state.rotation + fx.rot).to_radians();
    let (sn, cs) = theta.sin_cos();
    // Shear: italic lean plus the animation skew (degrees).
    let shear = if layer.text {
        (if ov.italic { -0.20f32 } else { 0.0 }) - fx.skew.to_radians().tan()
    } else {
        0.0
    };
    let smax = scale_x.max(scale_y);
    // Bounding box of the transformed layer.
    let half_diag = ((lwf * lwf + lhf * lhf).sqrt() * 0.5 * smax * (1.0 + shear.abs())) + 2.0;
    let x0 = ((cx - half_diag).floor().max(0.0)) as i32;
    let x1 = ((cx + half_diag).ceil().min(cwf - 1.0)) as i32;
    let y0 = ((cy - half_diag).floor().max(0.0)) as i32;
    let y1 = ((cy + half_diag).ceil().min(chf - 1.0)) as i32;
    if x1 < 0 || y1 < 0 || x0 >= cw as i32 || y0 >= ch as i32 {
        return;
    }
    let src = layer.img.as_raw();
    let inv_sx = 1.0 / scale_x;
    let inv_sy = 1.0 / scale_y;
    let half_lw = lwf / 2.0;
    let half_lh = lhf / 2.0;
    let sw = lw as i32;
    let sh = lh as i32;
    let no_rot = theta.abs() < 1e-6;

    // Blur (text animation). A cheap ring of nine taps in canvas pixels.
    let blur_canvas = if layer.text { fx.blur * chf / 1080.0 } else { 0.0 };
    let mut taps: Vec<(f32, f32, f32)> = Vec::new();
    if blur_canvas > 0.6 {
        let r = blur_canvas.min(48.0);
        let d = r * std::f32::consts::FRAC_1_SQRT_2;
        let w = 1.0 / 9.0;
        taps.extend_from_slice(&[
            (0.0, 0.0, w), (r, 0.0, w), (-r, 0.0, w), (0.0, r, w), (0.0, -r, w),
            (d, d, w), (-d, d, w), (d, -d, w), (-d, -d, w),
        ]);
    } else {
        taps.push((0.0, 0.0, 1.0));
    }
    let bright = fx.bright * 255.0;
    let hue = fx.hue;
    let wipe = fx.wipe;
    let reveal = fx.reveal;
    let wipe_ok = |sx: f32, sy: f32| -> bool {
        if let Some((dir, size)) = wipe {
            let u = sx / lwf;
            let v = sy / lhf;
            match dir {
                1 => u <= size,
                2 => u >= 1.0 - size,
                3 => v <= size,
                _ => v >= 1.0 - size,
            }
        } else {
            true
        }
    };

    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let mut acc = [0.0f32; 4];
            for &(tx, ty, tw) in &taps {
                let ux = dx + tx;
                let uy = dy + ty;
                let (x1r, y1r) = if no_rot {
                    (ux, uy)
                } else {
                    (ux * cs + uy * sn, -ux * sn + uy * cs)
                };
                let lx1 = x1r * inv_sx;
                let ly = y1r * inv_sy;
                let lx = lx1 - shear * ly;
                let sx = lx + half_lw - 0.5;
                let sy = ly + half_lh - 0.5;
                if sx < -1.0 || sy < -1.0 || sx > lwf || sy > lhf {
                    continue;
                }
                if !wipe_ok(sx, sy) {
                    continue;
                }
                if reveal < 0.999 && layer.text && !reveal_visible(layer, sx, sy, reveal) {
                    continue;
                }
                let ix = sx.floor() as i32;
                let iy = sy.floor() as i32;
                let fx = sx - ix as f32;
                let fy = sy - iy as f32;
                // Bilinear sample of premultiplied layer pixels.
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
                    let w2 = wgt * tw * a / 255.0;
                    acc[0] += src[si] as f32 * w2;
                    acc[1] += src[si + 1] as f32 * w2;
                    acc[2] += src[si + 2] as f32 * w2;
                    acc[3] += a * wgt * tw;
                }
            }
            if acc[3] <= 0.5 {
                continue;
            }
            let dst_i = (y as usize * cw as usize + x as usize) * 4;
            let a_norm = (acc[3] / 255.0).clamp(0.0, 1.0);
            // acc[0..3] are premultiplied color * alpha (no /255 for color).
            let mut col = [
                if a_norm > 1e-5 { acc[0] / a_norm } else { 0.0 },
                if a_norm > 1e-5 { acc[1] / a_norm } else { 0.0 },
                if a_norm > 1e-5 { acc[2] / a_norm } else { 0.0 },
                a_norm * 255.0,
            ];
            if bright.abs() > 0.5 {
                for c in 0..3 {
                    col[c] = (col[c] + bright).clamp(0.0, 255.0);
                }
            }
            if hue.abs() > 0.5 {
                let h = rotate_hue_rgb([col[0], col[1], col[2]], hue);
                col[0] = h[0];
                col[1] = h[1];
                col[2] = h[2];
            }
            if ov.blend {
                // Screen blend: brighten the picture under the overlay.
                let sa = a_norm * opacity;
                if sa > 0.0 {
                    let dst = &mut canvas.as_mut()[dst_i..dst_i + 4];
                    let da = dst[3] as f32 / 255.0;
                    let out_a = sa + da * (1.0 - sa);
                    for c in 0..3 {
                        let s = (col[c] / 255.0).clamp(0.0, 1.0);
                        let d = dst[c] as f32 / 255.0;
                        let screen = 1.0 - (1.0 - d) * (1.0 - s);
                        let v = screen * sa + d * da * (1.0 - sa);
                        dst[c] = ((v / out_a.max(1e-5)) * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            } else {
                blend_rgba_px(canvas.as_mut(), dst_i / 4, col, opacity);
            }
        }
    }
}

/// True when the text pixel at layer point (sx, sy) is revealed at `frac`
/// (Typewriter / Erase). Lines are filled top to bottom, left to right.
fn reveal_visible(layer: &OverlayLayer, sx: f32, sy: f32, frac: f32) -> bool {
    if layer.lines.is_empty() {
        return true;
    }
    let total: f32 = layer.lines.iter().map(|l| (l.3 - l.2).max(1.0)).sum();
    let mut cum = 0.0f32;
    // Find the line at this row; if the pixel is between lines, pick the nearest.
    let mut best = 0usize;
    let mut best_d = f32::MAX;
    for (i, l) in layer.lines.iter().enumerate() {
        if sy >= l.0 && sy <= l.1 {
            best = i;
            break;
        }
        let d = (l.0 - sy).abs().min((l.1 - sy).abs());
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    for (i, l) in layer.lines.iter().enumerate() {
        let w = (l.3 - l.2).max(1.0);
        if i == best {
            let within = (sx - l.2).clamp(0.0, w);
            return (cum + within) / total <= frac * 1.0001;
        }
        cum += w;
    }
    true
}

/// Rotate a straight RGB colour around the hue wheel by `deg` degrees.
pub fn rotate_hue_rgb(c: [f32; 3], deg: f32) -> [f32; 3] {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d < 0.02 {
        // Gray / white text: tint it with the hue angle instead of doing nothing.
        let h = (deg / 360.0).rem_euclid(1.0);
        let (nr, ng, nb) = hsv_to_rgb(h, 0.82, max);
        return [nr * 255.0, ng * 255.0, nb * 255.0];
    }
    let mut h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    h = (h + deg / 360.0).rem_euclid(1.0);
    let s = if max > 1e-6 { d / max } else { 0.0 };
    let v = max;
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (nr, ng, nb) = hsv_to_rgb(h, 1.0, v);
    let _ = (p, q, t);
    [nr * 255.0, ng * 255.0, nb * 255.0]
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match (i as i32).rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// Render one overlay onto a transparent canvas at `t_local`. Used by the
/// exporter to write PNG frames and by the self-test.
pub fn render_overlay_frame(
    ov: &Overlay,
    t_local: f64,
    width: u32,
    height: u32,
) -> RgbaImage {
    let layer = build_layer(ov, width, height);
    let mut canvas = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    draw_layer(&mut canvas, &layer, ov, t_local);
    canvas
}

/// Composite one overlay directly onto a video frame (used for tests).
pub fn composite_overlay(canvas: &mut RgbaImage, ov: &Overlay, t_local: f64) {
    let (w, h) = canvas.dimensions();
    let layer = build_layer(ov, w, h);
    draw_layer(canvas, &layer, ov, t_local);
}

/// True when the overlay transform animates with keyframes.
pub fn has_animation(ov: &Overlay) -> bool {
    !ov.keyframes.is_empty()
}

/// Approximate bounding box (in canvas pixels) of an overlay at `t_local`,
/// used for click and drag hit testing in the preview.
pub fn overlay_hit_rect(ov: &Overlay, t_local: f64, width: u32, height: u32) -> (f32, f32, f32, f32) {
    let state = ov.state_at(t_local);
    let fx = crate::anim::overlay_fx(ov, t_local);
    let (bw, bh) = if ov.kind == OverlayKind::Sticker {
        let d = height as f32 * ov.size;
        (d, d)
    } else {
        let l = layout_text(ov, height);
        let k = height as f32 / 1080.0;
        (
            l.block_w + ov.bg_padding * k * 2.0 + 12.0,
            l.block_h + ov.bg_padding * k * 2.0 + 12.0,
        )
    };
    let scale_x = state.scale.max(0.05) * fx.zoom * fx.sx;
    let scale_y = state.scale.max(0.05) * fx.zoom * fx.sy;
    let valign_shift = if ov.kind != OverlayKind::Sticker {
        match ov.valign {
            0 => bh * 0.5,
            2 => -bh * 0.5,
            _ => 0.0,
        }
    } else {
        0.0
    };
    let cx = (state.x + fx.dx) * width as f32;
    let cy = (state.y + fx.dy) * height as f32 + valign_shift * scale_y;
    let (hx, hy) = (bw * scale_x * 0.5, bh * scale_y * 0.5);
    let theta = (state.rotation + fx.rot).to_radians();
    let (sn, cs) = theta.sin_cos();
    let mut minx = f32::MAX;
    let mut miny = f32::MAX;
    let mut maxx = f32::MIN;
    let mut maxy = f32::MIN;
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let x = sx * hx;
        let y = sy * hy;
        let rx = x * cs - y * sn;
        let ry = x * sn + y * cs;
        minx = minx.min(cx + rx);
        maxx = maxx.max(cx + rx);
        miny = miny.min(cy + ry);
        maxy = maxy.max(cy + ry);
    }
    (minx, miny, maxx, maxy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay(text: &str) -> Overlay {
        let mut p = crate::model::Project::new();
        let id = p.add_overlay(OverlayKind::Text, text, StickerShape::Circle, 0.0, 3.0, 0.5, 0.5, 0.10);
        p.overlay(id).unwrap().clone()
    }

    #[test]
    fn presets_have_expected_counts() {
        assert_eq!(STYLE_PRESETS.len(), 36);
        assert_eq!(BUBBLES.len(), 16);
        assert_eq!(EFFECTS.len(), 16);
    }

    #[test]
    fn style_presets_are_real_distinct_looks() {
        // Every preset sets its own mix of plate, outline, glow, shadow,
        // effect, spacing, weight and typeface shape.
        // Every preset renders to its own real "Aa" image.
        let mut hashes: Vec<u64> = Vec::new();
        for (i, p) in STYLE_PRESETS.iter().enumerate() {
            let mut ov = overlay("Aa");
            apply_style_preset(&mut ov, i as u32 + 1);
            assert_eq!(ov.style_preset as usize, i + 1);
            assert_eq!(ov.color, p.fill);
            assert_eq!(ov.stroke_enabled, p.stroke);
            assert_eq!(ov.bg_enabled, p.bg);
            assert_eq!(ov.glow_enabled, p.glow);
            assert_eq!(ov.shadow_enabled, p.shadow);
            assert_eq!(ov.effect, p.effect);
            assert_eq!(ov.font_style, p.font_style);
            let img = render_style_preview(i as u32 + 1, 96, 54);
            assert!(img.pixels().filter(|q| q[3] > 8).count() > 120, "preset {} draws too little", p.name);
            let mut h: u64 = 0xcbf29ce484222325;
            for q in img.pixels() {
                for c in q.0.iter() {
                    h ^= *c as u64;
                    h = h.wrapping_mul(0x100000001b3);
                }
            }
            hashes.push(h);
        }
        let total = hashes.len();
        hashes.sort();
        hashes.dedup();
        assert_eq!(hashes.len(), total, "preset previews are not all different: {} of {} unique", hashes.len(), total);
        let mut kinds: Vec<u32> = Vec::new();
        for p in STYLE_PRESETS.iter() {
            if p.bg { kinds.push(1); }
            if p.stroke { kinds.push(2); }
            if p.glow { kinds.push(3); }
            if p.shadow { kinds.push(4); }
            if p.effect != 0 { kinds.push(5); }
            if p.font_style != 0 { kinds.push(6); }
        }
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), 6, "presets must cover plate, outline, glow, shadow, effect and font shape");
        // A real preview draws visible pixels for both plain and boxed looks.
        for id in [1u32, 2, 9, 14, 24, 25] {
            let img = render_style_preview(id, 104, 64);
            let solid = img.pixels().filter(|p| p[3] > 8).count();
            assert!(solid > 120, "style preview {id} is nearly empty ({solid} px)");
        }
        // Switching preset clears stale settings from the previous preset.
        let mut ov = overlay("Aa");
        apply_style_preset(&mut ov, 14);
        assert!(ov.bg_enabled);
        apply_style_preset(&mut ov, 1);
        assert!(!ov.bg_enabled && !ov.stroke_enabled && !ov.glow_enabled);
    }

    #[test]
    fn keyframes_interpolate_smoothly() {
        let mut ov = overlay("Key");
        ov.scale = 1.0;
        ov.x = 0.2;
        ov.opacity = 1.0;
        assert_eq!(ov.state_at(1.0).x, 0.2);
        let i = ov.add_keyframe(0.0);
        ov.keyframes[i].scale = 1.0;
        ov.keyframes[i].x = 0.2;
        let j = ov.add_keyframe(1.0);
        ov.keyframes[j].scale = 2.0;
        ov.keyframes[j].x = 0.8;
        let mid = ov.state_at(0.5);
        assert!((mid.scale - 1.5).abs() < 1e-3, "mid scale {}", mid.scale);
        assert!((mid.x - 0.5).abs() < 1e-3, "mid x {}", mid.x);
        assert!((ov.state_at(0.0).scale - 1.0).abs() < 1e-3);
        assert!((ov.state_at(1.0).scale - 2.0).abs() < 1e-3);
    }

    #[test]
    fn style_bubble_and_effect_change_pixels() {
        let base = overlay("DogCut");
        let plain = render_overlay_frame(&base, 0.0, 480, 270);
        let mut styled = base.clone();
        apply_style_preset(&mut styled, 3);
        let styled_img = render_overlay_frame(&styled, 0.0, 480, 270);
        assert_ne!(plain.as_raw(), styled_img.as_raw(), "style preset changed nothing");

        let mut bubble = base.clone();
        apply_bubble_preset(&mut bubble, 4);
        let bubble_img = render_overlay_frame(&bubble, 0.0, 480, 270);
        assert_ne!(plain.as_raw(), bubble_img.as_raw(), "bubble preset changed nothing");

        let mut last: Vec<u8> = plain.as_raw().clone();
        for id in 1..=EFFECTS.len() as u32 {
            let mut eff = base.clone();
            apply_effect_preset(&mut eff, id);
            let img = render_overlay_frame(&eff, 0.0, 480, 270);
            assert_ne!(img.as_raw(), plain.as_raw(), "effect {id} changed nothing");
            assert_ne!(img.as_raw(), &last, "effect {id} looks the same as the previous one");
            last = img.as_raw().clone();
        }
    }

    #[test]
    fn keyframe_animation_changes_frames() {
        let mut ov = overlay("Move");
        ov.add_keyframe(0.0);
        let j = ov.add_keyframe(1.0);
        ov.keyframes[j].x = 0.8;
        ov.keyframes[j].scale = 2.0;
        let f0 = render_overlay_frame(&ov, 0.0, 480, 270);
        let f1 = render_overlay_frame(&ov, 0.5, 480, 270);
        let f2 = render_overlay_frame(&ov, 1.0, 480, 270);
        assert_ne!(f0.as_raw(), f1.as_raw());
        assert_ne!(f1.as_raw(), f2.as_raw());
    }
}

#[cfg(test)]
mod bundled_font_tests {
    use super::*;

    #[test]
    fn all_bundled_fonts_parse_and_draw_letters() {
        assert!(BUNDLED_FONTS.len() >= 8);
        for (name, bytes) in BUNDLED_FONTS.iter() {
            let font = fontdue::Font::from_bytes(*bytes, fontdue::FontSettings::default())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let (m, _) = font.rasterize('A', 48.0);
            assert!(m.advance_width > 1.0, "{name} has no A glyph");
            assert!(load_font(&format!("bundled:{name}")).is_some());
        }
    }
}
