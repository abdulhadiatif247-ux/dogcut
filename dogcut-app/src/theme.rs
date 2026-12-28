use eframe::egui::{
    self, Color32, FontFamily, FontId, Frame, Margin, Response, RichText, Rounding, Stroke,
    TextStyle, Ui,
};
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use std::cell::Cell;

// ----------------------------------------------------------------------
// 0.4.x themes: black (default), white, light azure and light rose.
// 0.4.1: Light Azure and Light Rose are tinted on every surface. The colour
// is a mix with more azure or pink than white, so the theme reads as blue or
// pink at a glance.
//
// Every surface, panel, timeline, dialog, icon and text colour in DogCut
// reads from the active palette, so a theme styles the whole app. The dark
// theme keeps the original black / white / gray gradient look.
// ----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeKind {
    Black,
    White,
    LightAzure,
    LightRose,
}

impl Default for ThemeKind {
    fn default() -> Self {
        ThemeKind::Black
    }
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 4] = [
        ThemeKind::Black,
        ThemeKind::White,
        ThemeKind::LightAzure,
        ThemeKind::LightRose,
    ];

    pub fn id(self) -> u8 {
        match self {
            ThemeKind::Black => 0,
            ThemeKind::White => 1,
            ThemeKind::LightAzure => 2,
            ThemeKind::LightRose => 3,
        }
    }

    pub fn from_id(id: u8) -> Self {
        match id {
            1 => ThemeKind::White,
            2 => ThemeKind::LightAzure,
            3 => ThemeKind::LightRose,
            _ => ThemeKind::Black,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Black => "Black",
            ThemeKind::White => "White",
            ThemeKind::LightAzure => "Light Azure",
            ThemeKind::LightRose => "Light Rose",
        }
    }

    /// Small colour dot shown in the theme picker.
    pub fn dot(self) -> Color32 {
        match self {
            ThemeKind::Black => Color32::from_rgb(24, 24, 26),
            ThemeKind::White => Color32::from_rgb(248, 248, 250),
            ThemeKind::LightAzure => Color32::from_rgb(126, 190, 240),
            ThemeKind::LightRose => Color32::from_rgb(240, 130, 176),
        }
    }

    pub fn is_light(self) -> bool {
        self != ThemeKind::Black
    }
}

struct Palette {
    bg: Color32,
    panel: Color32,
    panel_2: Color32,
    raised: Color32,
    hover: Color32,
    active: Color32,
    border: Color32,
    border_soft: Color32,
    text: Color32,
    text_2: Color32,
    text_3: Color32,
    on_primary: Color32,
    bright: Color32,
}

const BLACK_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(11, 11, 12),
    panel: Color32::from_rgb(17, 17, 18),
    panel_2: Color32::from_rgb(23, 23, 24),
    raised: Color32::from_rgb(30, 30, 31),
    hover: Color32::from_rgb(42, 42, 43),
    active: Color32::from_rgb(54, 54, 55),
    border: Color32::from_rgb(44, 44, 46),
    border_soft: Color32::from_rgb(33, 33, 35),
    text: Color32::from_rgb(242, 242, 242),
    text_2: Color32::from_rgb(170, 170, 170),
    text_3: Color32::from_rgb(118, 118, 118),
    on_primary: Color32::from_rgb(6, 6, 7),
    bright: Color32::WHITE,
};

const WHITE_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(243, 243, 246),
    panel: Color32::from_rgb(250, 250, 252),
    panel_2: Color32::from_rgb(254, 254, 255),
    raised: Color32::from_rgb(238, 238, 242),
    hover: Color32::from_rgb(230, 230, 235),
    active: Color32::from_rgb(219, 219, 226),
    border: Color32::from_rgb(214, 214, 220),
    border_soft: Color32::from_rgb(229, 229, 234),
    text: Color32::from_rgb(24, 24, 28),
    text_2: Color32::from_rgb(92, 92, 102),
    text_3: Color32::from_rgb(140, 140, 150),
    on_primary: Color32::from_rgb(250, 250, 252),
    bright: Color32::from_rgb(24, 24, 28),
};

// 0.4.1 Light Azure: mostly azure, a little white. Every surface is blue.
const AZURE_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(158, 208, 247),
    panel: Color32::from_rgb(168, 214, 249),
    panel_2: Color32::from_rgb(179, 221, 251),
    raised: Color32::from_rgb(146, 199, 243),
    hover: Color32::from_rgb(134, 191, 240),
    active: Color32::from_rgb(118, 179, 236),
    border: Color32::from_rgb(104, 162, 224),
    border_soft: Color32::from_rgb(130, 184, 234),
    text: Color32::from_rgb(10, 28, 56),
    text_2: Color32::from_rgb(32, 62, 100),
    text_3: Color32::from_rgb(48, 82, 120),
    on_primary: Color32::from_rgb(240, 248, 255),
    bright: Color32::from_rgb(10, 28, 56),
};

// 0.4.1 Light Rose: mostly pink, a little white. Every surface is pink.
const ROSE_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(246, 176, 208),
    panel: Color32::from_rgb(248, 186, 216),
    panel_2: Color32::from_rgb(251, 196, 224),
    raised: Color32::from_rgb(243, 162, 199),
    hover: Color32::from_rgb(241, 150, 191),
    active: Color32::from_rgb(236, 136, 181),
    border: Color32::from_rgb(224, 118, 166),
    border_soft: Color32::from_rgb(233, 141, 185),
    text: Color32::from_rgb(58, 16, 38),
    text_2: Color32::from_rgb(98, 40, 70),
    text_3: Color32::from_rgb(116, 58, 86),
    on_primary: Color32::from_rgb(255, 242, 249),
    bright: Color32::from_rgb(58, 16, 38),
};

thread_local! {
    static CURRENT: Cell<ThemeKind> = Cell::new(ThemeKind::Black);
}

pub fn current() -> ThemeKind {
    CURRENT.with(|c| c.get())
}

pub fn set_current(kind: ThemeKind) {
    CURRENT.with(|c| c.set(kind));
}

fn pal() -> &'static Palette {
    match current() {
        ThemeKind::Black => &BLACK_PALETTE,
        ThemeKind::White => &WHITE_PALETTE,
        ThemeKind::LightAzure => &AZURE_PALETTE,
        ThemeKind::LightRose => &ROSE_PALETTE,
    }
}

pub fn bg() -> Color32 { pal().bg }
pub fn panel() -> Color32 { pal().panel }
pub fn panel_2() -> Color32 { pal().panel_2 }
pub fn raised() -> Color32 { pal().raised }
pub fn hover() -> Color32 { pal().hover }
pub fn active() -> Color32 { pal().active }
pub fn border() -> Color32 { pal().border }
pub fn border_soft() -> Color32 { pal().border_soft }
pub fn text() -> Color32 { pal().text }
pub fn text_2() -> Color32 { pal().text_2 }
pub fn text_3() -> Color32 { pal().text_3 }
pub fn on_primary() -> Color32 { pal().on_primary }
pub fn bright() -> Color32 { pal().bright }

/// Map a gray tone written for the dark theme onto the active theme.
/// Black returns the tone unchanged. Light themes fade the same tone between
/// the theme background and the theme text colour, so dark surfaces become
/// soft light surfaces and light text becomes dark text.
pub fn shade(r: u8, g: u8, b: u8) -> Color32 {
    match current() {
        ThemeKind::Black => Color32::from_rgb(r, g, b),
        _ => {
            let p = pal();
            let lum = (r as f32 * 0.299 + g as f32 * 0.587 + b as f32 * 0.114) / 255.0;
            let t = ((lum - 0.04) / 0.91).clamp(0.0, 1.0);
            let mixc = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
            Color32::from_rgb(
                mixc(p.bg.r(), p.text.r()),
                mixc(p.bg.g(), p.text.g()),
                mixc(p.bg.b(), p.text.b()),
            )
        }
    }
}

pub fn setup(ctx: &egui::Context) {
    // Keep the built-in font set. It needs no system font and no font download.
    ctx.set_fonts(egui::FontDefinitions::default());
    apply(ctx, current());
}

/// Apply one full theme to egui and all DogCut drawing helpers.
pub fn apply(ctx: &egui::Context, kind: ThemeKind) {
    set_current(kind);
    let p = pal();

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(14.0);
    style.spacing.scroll.bar_width = 8.0;
    style.text_styles = [
        (TextStyle::Heading, FontId::new(21.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(12.5, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ]
    .into();

    let mut v = if kind == ThemeKind::Black {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.override_text_color = Some(p.text);
    v.panel_fill = p.panel;
    v.window_fill = p.panel_2;
    v.window_stroke = Stroke::new(1.0, p.border_soft);
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(10.0);
    v.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 28.0,
        spread: 0.0,
        color: if kind.is_light() {
            Color32::from_black_alpha(36)
        } else {
            Color32::from_black_alpha(120)
        },
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 14.0,
        spread: 0.0,
        color: if kind.is_light() {
            Color32::from_black_alpha(30)
        } else {
            Color32::from_black_alpha(100)
        },
    };
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.panel_2;
    v.selection.bg_fill = if kind.is_light() { p.active } else { shade(68, 68, 70) };
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.hyperlink_color = p.text;
    v.widgets.noninteractive.bg_fill = p.panel_2;
    v.widgets.noninteractive.weak_bg_fill = p.panel_2;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_soft);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.rounding = Rounding::same(8.0);
    v.widgets.inactive.bg_fill = p.raised;
    v.widgets.inactive.weak_bg_fill = p.raised;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_soft);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.rounding = Rounding::same(8.0);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.rounding = Rounding::same(8.0);
    v.widgets.active.bg_fill = p.active;
    v.widgets.active.weak_bg_fill = p.active;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.rounding = Rounding::same(8.0);
    v.widgets.open.bg_fill = p.raised;
    v.widgets.open.weak_bg_fill = p.raised;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.border_soft);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.open.rounding = Rounding::same(8.0);
    style.visuals = v;
    ctx.set_style(style);
}

// ----------------------------------------------------------------------
// Rounded drawing helpers.
//
// Every rounded shape in DogCut goes through these helpers. They build a
// triangle mesh with real rounded corners and a one pixel anti-aliased edge.
// The fill stays inside the rounded shape, so no square colour or square
// image can stick out past a rounded corner. Nothing here has a square
// background rectangle under the corners.
// ----------------------------------------------------------------------

/// A rounded outline, clockwise. Each point carries its outward normal.
fn rr_outline(rect: egui::Rect, radii: [f32; 4]) -> Vec<(egui::Pos2, egui::Vec2)> {
    // radii: north-west, north-east, south-east, south-west.
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let max_r = (rect.width().min(rect.height()) * 0.5).max(0.0);
    let [nw, ne, se, sw] = radii.map(|v| v.max(0.0).min(max_r));
    let mut pts: Vec<(egui::Pos2, egui::Vec2)> = Vec::with_capacity(40);
    let arcs: [(f32, f32, f32, f32, f32); 4] = [
        (l + nw, t + nw, nw, 180.0, 270.0),
        (r - ne, t + ne, ne, 270.0, 360.0),
        (r - se, b - se, se, 0.0, 90.0),
        (l + sw, b - sw, sw, 90.0, 180.0),
    ];
    for (cx, cy, rad, a0, a1) in arcs {
        if rad <= 0.01 {
            let am = ((a0 + a1) * 0.5).to_radians();
            let n = egui::vec2(am.cos(), am.sin());
            let p = egui::pos2(cx, cy);
            let dup = pts
                .last()
                .map(|(lp, _)| (lp.x - p.x).abs() < 0.01 && (lp.y - p.y).abs() < 0.01)
                .unwrap_or(false);
            if !dup {
                pts.push((p, n));
            }
            continue;
        }
        let steps = ((rad * 1.1).ceil() as usize).clamp(4, 14);
        for i in 0..=steps {
            let a = (a0 + (a1 - a0) * i as f32 / steps as f32).to_radians();
            let n = egui::vec2(a.cos(), a.sin());
            let p = egui::pos2(cx + n.x * rad, cy + n.y * rad);
            let dup = pts
                .last()
                .map(|(lp, _)| (lp.x - p.x).abs() < 0.01 && (lp.y - p.y).abs() < 0.01)
                .unwrap_or(false);
            if !dup {
                pts.push((p, n));
            }
        }
    }
    pts
}

/// Left and right edge of the rounded shape at height `y`.
fn rr_span(rect: egui::Rect, radii: [f32; 4], y: f32) -> (f32, f32) {
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let max_r = (rect.width().min(rect.height()) * 0.5).max(0.0);
    let [nw, ne, se, sw] = radii.map(|v| v.max(0.0).min(max_r));
    let mut xl = l;
    if nw > 0.01 && y < t + nw {
        let dy = (t + nw - y).max(0.0).min(nw);
        xl = l + nw - (nw * nw - dy * dy).max(0.0).sqrt();
    } else if sw > 0.01 && y > b - sw {
        let dy = (y - (b - sw)).max(0.0).min(sw);
        xl = l + sw - (sw * sw - dy * dy).max(0.0).sqrt();
    }
    let mut xr = r;
    if ne > 0.01 && y < t + ne {
        let dy = (t + ne - y).max(0.0).min(ne);
        xr = r - ne + (ne * ne - dy * dy).max(0.0).sqrt();
    } else if se > 0.01 && y > b - se {
        let dy = (y - (b - se)).max(0.0).min(se);
        xr = r - se + (se * se - dy * dy).max(0.0).sqrt();
    }
    (xl, xr)
}

fn mix_color(top: Color32, bottom: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(top.r(), bottom.r()),
        mix(top.g(), bottom.g()),
        mix(top.b(), bottom.b()),
        mix(top.a(), bottom.a()),
    )
}

fn color_at(top: Color32, bottom: Color32, rect: egui::Rect, y: f32) -> Color32 {
    let t = (y - rect.top()) / rect.height().max(0.001);
    mix_color(top, bottom, t)
}

fn clear_color(c: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 0)
}

struct UvMap {
    uv: egui::Rect,
    rect: egui::Rect,
}

impl UvMap {
    fn at(&self, p: egui::Pos2) -> egui::Pos2 {
        let u = (p.x - self.rect.left()) / self.rect.width().max(0.001);
        let v = (p.y - self.rect.top()) / self.rect.height().max(0.001);
        egui::pos2(
            self.uv.min.x + u * self.uv.width(),
            self.uv.min.y + v * self.uv.height(),
        )
    }
}

/// Add a rounded rectangle fill to `mesh`, with an anti-aliased edge.
/// Without `tex` this is a colour fill (or a vertical gradient from `top`
/// to `bottom`). With `tex` the rectangle is painted with the texture and
/// tinted by `top`, clipped to the rounded shape.
fn add_rr_fill(
    mesh: &mut Mesh,
    rect: egui::Rect,
    radii: [f32; 4],
    top: Color32,
    bottom: Color32,
    tex: Option<(&UvMap, egui::TextureId)>,
    feather: f32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    if let Some((_, id)) = tex {
        mesh.texture_id = id;
    }
    let outline = rr_outline(rect, radii);
    let color_y = |y: f32| -> Color32 {
        if tex.is_some() {
            top
        } else {
            color_at(top, bottom, rect, y)
        }
    };
    let uv_at = |p: egui::Pos2| -> egui::Pos2 {
        match tex {
            Some((map, _)) => map.at(p),
            None => WHITE_UV,
        }
    };

    // Interior: horizontal rows follow the rounded outline exactly.
    let mut ys: Vec<f32> = Vec::with_capacity(outline.len() + 2);
    ys.push(rect.top());
    ys.push(rect.bottom());
    for (p, _) in &outline {
        ys.push(p.y.clamp(rect.top(), rect.bottom()));
    }
    ys.sort_by(|a, b| a.total_cmp(b));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let mut prev: Option<(f32, f32, f32)> = None;
    for y in ys {
        let (xl, xr) = rr_span(rect, radii, y);
        if xr <= xl + 0.001 {
            prev = None;
            continue;
        }
        if let Some((py, pxl, pxr)) = prev {
            let base = mesh.vertices.len() as u32;
            let c0 = color_y(py);
            let c1 = color_y(y);
            for (p, c) in [
                (egui::pos2(pxl, py), c0),
                (egui::pos2(pxr, py), c0),
                (egui::pos2(xr, y), c1),
                (egui::pos2(xl, y), c1),
            ] {
                mesh.vertices.push(Vertex { pos: p, uv: uv_at(p), color: c });
            }
            mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        prev = Some((y, xl, xr));
    }

    // Anti-aliased edge ring: inner point is the shape, outer point fades out.
    let n = outline.len();
    if n >= 2 && feather > 0.0 {
        for i in 0..n {
            let (p0, n0) = outline[i];
            let (p1, n1) = outline[(i + 1) % n];
            let c0 = color_y(p0.y);
            let c1 = color_y(p1.y);
            let base = mesh.vertices.len() as u32;
            let vin0 = p0 - n0 * 0.15;
            let vin1 = p1 - n1 * 0.15;
            let vout0 = p0 + n0 * feather;
            let vout1 = p1 + n1 * feather;
            for (p, c) in [
                (vin0, c0),
                (vout0, clear_color(c0)),
                (vout1, clear_color(c1)),
                (vin1, c1),
            ] {
                let col = if tex.is_some() && c.a() == 0 {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 0)
                } else {
                    c
                };
                mesh.vertices.push(Vertex { pos: p, uv: uv_at(p), color: col });
            }
            mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}

fn add_rr_stroke(mesh: &mut Mesh, rect: egui::Rect, radii: [f32; 4], stroke: Stroke, feather: f32) {
    if stroke.width <= 0.0 || stroke.color.a() == 0 {
        return;
    }
    let outline = rr_outline(rect, radii);
    let n = outline.len();
    if n < 2 {
        return;
    }
    let hw = stroke.width * 0.5;
    let c = stroke.color;
    let ca = clear_color(c);
    for i in 0..n {
        let (p0, n0) = outline[i];
        let (p1, n1) = outline[(i + 1) % n];
        let base = mesh.vertices.len() as u32;
        let pts = [
            (p0 - n0 * (hw + feather), ca),
            (p0 - n0 * hw, c),
            (p0 + n0 * hw, c),
            (p0 + n0 * (hw + feather), ca),
            (p1 - n1 * (hw + feather), ca),
            (p1 - n1 * hw, c),
            (p1 + n1 * hw, c),
            (p1 + n1 * (hw + feather), ca),
        ];
        for (p, col) in pts {
            mesh.vertices.push(Vertex { pos: p, uv: WHITE_UV, color: col });
        }
        for k in 0..3u32 {
            mesh.indices.extend_from_slice(&[
                base + k,
                base + 4 + k,
                base + 5 + k,
                base + k,
                base + 5 + k,
                base + 1 + k,
            ]);
        }
    }
}

/// Fill a rounded rectangle with one colour and a clean anti-aliased edge.
pub fn rr_fill(painter: &egui::Painter, rect: egui::Rect, radius: f32, color: Color32) {
    let mut mesh = Mesh::default();
    add_rr_fill(&mut mesh, rect, [radius; 4], color, color, None, 1.0);
    painter.add(egui::Shape::mesh(mesh));
}

/// Fill a rounded rectangle with a vertical gradient. The gradient is clipped
/// to the rounded shape, with an anti-aliased edge.
pub fn rr_gradient(painter: &egui::Painter, rect: egui::Rect, radius: f32, top: Color32, bottom: Color32) {
    if radius <= 0.01 {
        let mut mesh = Mesh::default();
        add_rr_fill(&mut mesh, rect, [0.0; 4], top, bottom, None, 0.0);
        painter.add(egui::Shape::mesh(mesh));
        return;
    }
    let mut mesh = Mesh::default();
    add_rr_fill(&mut mesh, rect, [radius; 4], top, bottom, None, 1.0);
    painter.add(egui::Shape::mesh(mesh));
}

/// Stroke a rounded rectangle with an anti-aliased line.
pub fn rr_stroke(painter: &egui::Painter, rect: egui::Rect, radius: f32, stroke: Stroke) {
    let mut mesh = Mesh::default();
    add_rr_stroke(&mut mesh, rect, [radius; 4], stroke, 1.0);
    painter.add(egui::Shape::mesh(mesh));
}

/// Paint a texture inside a rounded rectangle. The image is clipped to the
/// rounded corners, so no square image corner can show outside the shape.
pub fn rr_image(
    painter: &egui::Painter,
    tex: egui::TextureId,
    rect: egui::Rect,
    radius: f32,
    uv: egui::Rect,
    tint: Color32,
) {
    rr_image_corners(painter, tex, rect, [radius; 4], uv, tint);
}

pub fn rr_image_corners(
    painter: &egui::Painter,
    tex: egui::TextureId,
    rect: egui::Rect,
    radii: [f32; 4],
    uv: egui::Rect,
    tint: Color32,
) {
    let mut mesh = Mesh::default();
    let map = UvMap { uv, rect };
    add_rr_fill(&mut mesh, rect, radii, tint, tint, Some((&map, tex)), 1.0);
    painter.add(egui::Shape::mesh(mesh));
}

/// A calm vertical gray gradient. Used on the top bar, preview backdrop and
/// other surfaces. No color stops and no glossy highlights. The corners are
/// real rounded corners and the gradient never paints outside them.
pub fn gradient_rect(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32, rounding: Rounding) {
    let radius = rounding.nw.max(rounding.ne).max(rounding.sw).max(rounding.se);
    rr_gradient(painter, rect, radius, top, bottom);
}

pub fn panel_frame() -> Frame {
    Frame::none().fill(panel()).inner_margin(Margin::same(12.0))
}

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text.to_uppercase()).size(10.0).color(text_3()).strong());
    ui.add_space(1.0);
}

/// Primary button: light pill with dark text in the dark theme, dark pill
/// with light text in the light themes. Same role, full theme support.
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    let enabled = ui.is_enabled();
    let text_color = if enabled { on_primary() } else { text_3() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(12.5, FontFamily::Proportional), text_color);
    let size = galley.size() + egui::vec2(26.0, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if !enabled {
        shade(58, 58, 60)
    } else if response.is_pointer_button_down_on() {
        shade(205, 205, 205)
    } else if response.hovered() {
        shade(255, 255, 255)
    } else {
        shade(235, 235, 235)
    };
    let painter = ui.painter_at(rect);
    rr_fill(&painter, rect, 8.0, fill);
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Big home-screen primary button.
pub fn big_primary_button(ui: &mut Ui, label: &str, width: f32) -> Response {
    let enabled = ui.is_enabled();
    let text_color = if enabled { on_primary() } else { text_3() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(15.0, FontFamily::Proportional), text_color);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 42.0), Sense::click());
    let fill = if !enabled {
        shade(58, 58, 60)
    } else if response.is_pointer_button_down_on() {
        shade(205, 205, 205)
    } else if response.hovered() {
        shade(255, 255, 255)
    } else {
        shade(238, 238, 238)
    };
    let painter = ui.painter_at(rect);
    rr_fill(&painter, rect, 10.0, fill);
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    response
}

pub fn ghost_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let text_color = if selected { on_primary() } else { text() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(12.5, FontFamily::Proportional), text_color);
    let size = galley.size() + egui::vec2(20.0, 11.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        shade(228, 228, 228)
    } else if response.is_pointer_button_down_on() {
        active()
    } else if response.hovered() {
        hover()
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter_at(rect);
    if fill != Color32::TRANSPARENT {
        rr_fill(&painter, rect, 8.0, fill);
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    response
}

/// Small bordered button, used on tool panels.
pub fn chip_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let text_color = if selected { on_primary() } else { text() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(12.0, FontFamily::Proportional), text_color);
    let size = galley.size() + egui::vec2(20.0, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        shade(228, 228, 228)
    } else if response.is_pointer_button_down_on() {
        active()
    } else if response.hovered() {
        hover()
    } else {
        raised()
    };
    let painter = ui.painter_at(rect);
    rr_fill(&painter, rect, 8.0, fill);
    rr_stroke(&painter, rect, 8.0, Stroke::new(1.0, if selected { shade(228, 228, 228) } else { border_soft() }));
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::ZERO, border_soft());
}

pub fn format_time(seconds: f64) -> String {
    let s = seconds.max(0.0);
    let total = s.floor() as u64;
    let m = total / 60;
    let sec = total % 60;
    let cs = ((s - total as f64) * 100.0).floor() as u64;
    format!("{:02}:{:02}.{:02}", m, sec, cs)
}

pub fn format_short(seconds: f64) -> String {
    let s = seconds.max(0.0);
    let m = (s / 60.0).floor() as u64;
    let sec = (s % 60.0).floor() as u64;
    format!("{:02}:{:02}", m, sec)
}

/// Timecode like 00:00:12:15 (hours:minutes:seconds:frames).
pub fn format_timecode(seconds: f64, fps: u32) -> String {
    let fps = fps.max(1) as f64;
    let s = seconds.max(0.0);
    let total_frames = (s * fps).floor() as u64;
    let f = total_frames % fps as u64;
    let secs = total_frames / fps as u64;
    let m = secs / 60;
    let h = m / 60;
    format!("{:02}:{:02}:{:02}:{:02}", h, m % 60, secs % 60, f)
}

/// Dimension helper for eframe 0.29.
use eframe::egui::Sense;

/// Rasterise the paint output of one headless frame and return RGBA pixels.
fn render(ctx: &egui::Context, size: usize, paint: impl FnOnce(&egui::Painter)) -> Vec<[u8; 4]> {
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size as f32, size as f32)));
        let mut paint = Some(paint);
        let output = ctx.run(input, |ctx| {
            if let Some(f) = paint.take() {
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("rr_test")));
                f(&p);
            }
        });
        let prims = ctx.tessellate(output.shapes, 1.0);
        let mut px = vec![[0u8; 4]; size * size];
        for prim in prims {
            if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
                if mesh.texture_id != egui::TextureId::Managed(0) {
                    continue;
                }
                for tri in mesh.indices.chunks_exact(3) {
                    let v: Vec<_> = tri.iter().map(|&i| mesh.vertices[i as usize]).collect();
                    raster_tri(&v, &mut px, size, size);
                }
            }
        }
        px
    }

    fn raster_tri(v: &[Vertex], px: &mut [[u8; 4]], w: usize, h: usize) {
        let minx = v.iter().map(|q| q.pos.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let maxx = (v.iter().map(|q| q.pos.x).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(w.saturating_sub(1));
        let miny = v.iter().map(|q| q.pos.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let maxy = (v.iter().map(|q| q.pos.y).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(h.saturating_sub(1));
        let area = (v[1].pos.x - v[0].pos.x) * (v[2].pos.y - v[0].pos.y)
            - (v[2].pos.x - v[0].pos.x) * (v[1].pos.y - v[0].pos.y);
        if area.abs() < 1e-6 {
            return;
        }
        for y in miny..=maxy {
            for x in minx..=maxx {
                let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((v[1].pos.x - p.x) * (v[2].pos.y - p.y) - (v[2].pos.x - p.x) * (v[1].pos.y - p.y)) / area;
                let w1 = ((v[2].pos.x - p.x) * (v[0].pos.y - p.y) - (v[0].pos.x - p.x) * (v[2].pos.y - p.y)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.0001 || w1 < -0.0001 || w2 < -0.0001 {
                    continue;
                }
                let cov = w0 * v[0].color.a() as f32 + w1 * v[1].color.a() as f32 + w2 * v[2].color.a() as f32;
                let dst = &mut px[y * w + x];
                let sa = cov / 255.0;
                if sa <= 0.0 {
                    continue;
                }
                let c = |i: usize| w0 * v[0].color[i] as f32 + w1 * v[1].color[i] as f32 + w2 * v[2].color[i] as f32;
                let out_a = sa + dst[3] as f32 / 255.0 * (1.0 - sa);
                if out_a <= 0.0 {
                    continue;
                }
                for k in 0..3 {
                    dst[k] = ((c(k) + dst[k] as f32 * (1.0 - sa)) / out_a).round().clamp(0.0, 255.0) as u8;
                }
                dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

#[cfg(test)]
#[test]
fn rounded_helpers_do_not_leak_and_are_antialiased() {
    if let Err(e) = rounded_corner_check() {
        panic!("{e}");
    }
}

/// Render a whole headless frame (flat colour shapes and text) to an image.
/// Used by the visual review test; textured meshes (logo, thumbnails,
/// preview video) are skipped because this is a CPU rasteriser.
#[cfg(test)]
pub(crate) fn render_output(
    ctx: &egui::Context,
    w: usize,
    h: usize,
    run: impl FnOnce(&egui::Context),
) -> image::RgbaImage {
    let mut input = egui::RawInput::default();
    input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32)));
    let mut run = Some(run);
    let output = ctx.run(input, |c| {
        if let Some(f) = run.take() {
            f(c);
        }
    });
    let prims = ctx.tessellate(output.shapes, 1.0);
    let mut px = vec![[0u8; 4]; w * h];
    for prim in prims {
        if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
            if mesh.texture_id != egui::TextureId::Managed(0) {
                continue;
            }
            for tri in mesh.indices.chunks_exact(3) {
                let v: Vec<_> = tri.iter().map(|&i| mesh.vertices[i as usize]).collect();
                raster_tri(&v, &mut px, w, h);
            }
        }
    }
    image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let p = px[y as usize * w + x as usize];
        if p[3] == 0 {
            image::Rgba([11, 11, 12, 255])
        } else {
            image::Rgba([p[0], p[1], p[2], 255])
        }
    })
}

/// Headless check used by the app self-test: draws rounded fills, gradients,
/// strokes and a built-in egui rounded rectangle, rasterises the real paint
/// output and checks that no square colour leaks past a rounded corner and
/// that the edge is soft (anti-aliased).
pub fn rounded_corner_check() -> Result<(), String> {
    let ctx = egui::Context::default();
    setup(&ctx);
    let size = 64usize;
    let rect = egui::Rect::from_min_max(egui::pos2(8.0, 8.0), egui::pos2(56.0, 56.0));

    // Solid rounded fill: corner pixel must be empty, outer area empty,
    // corner edge partly covered (AA), and the centre fully filled.
    let solid = render(&ctx, size, |p| rr_fill(p, rect, 12.0, Color32::WHITE));
    if solid[8 * size + 8][3] != 0 {
        return Err("square pixel leaked at a rounded corner (solid fill)".into());
    }
    if solid[7 * size + 7][3] != 0 {
        return Err("fill leaked outside the rounded shape".into());
    }
    let edge = solid[11 * size + 11][3];
    if edge <= 20 || edge >= 255 {
        return Err(format!("rounded edge is not anti-aliased (alpha {edge})"));
    }
    if solid[32 * size + 32][3] != 255 {
        return Err("rounded fill is not solid in the centre".into());
    }

    // Gradient rounded fill: same corner rule, and it fades top to bottom.
    let grad = render(&ctx, size, |p| {
        rr_gradient(p, rect, 12.0, Color32::from_gray(255), Color32::from_gray(0))
    });
    if grad[8 * size + 8][3] != 0 || grad[7 * size + 8][3] != 0 {
        return Err("gradient leaked outside a rounded corner".into());
    }
    if grad[14 * size + 32][0] <= grad[50 * size + 32][0] {
        return Err("rounded gradient direction is wrong".into());
    }

    // Rounded stroke: the corner pixel outside the arc stays empty and the
    // arc itself is painted.
    let ring = render(&ctx, size, |p| {
        rr_stroke(p, rect, 12.0, Stroke::new(2.0, Color32::WHITE))
    });
    if ring[8 * size + 8][3] != 0 {
        return Err("stroke leaked at a rounded corner".into());
    }
    if ring[8 * size + 32][3] <= 100 {
        return Err("rounded stroke is missing on the top edge".into());
    }
    if ring[32 * size + 32][3] != 0 {
        return Err("rounded stroke filled its centre".into());
    }

    // Built-in egui rounded rectangle (window frame, popup, built-in widgets).
    let ctx2 = egui::Context::default();
    setup(&ctx2);
    let frame_px = render(&ctx2, size, |p| {
        p.rect_filled(
            egui::Rect::from_min_max(egui::pos2(8.0, 8.0), egui::pos2(56.0, 56.0)),
            Rounding::same(12.0),
            Color32::WHITE,
        );
    });
    if frame_px[8 * size + 8][3] != 0 {
        return Err("egui rounded rect leaked at the corner".into());
    }
    if frame_px[11 * size + 11][3] == 0 {
        return Err("egui rounded rect is missing its edge".into());
    }
    Ok(())
}
