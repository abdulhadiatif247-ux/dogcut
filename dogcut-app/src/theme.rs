use eframe::egui::{
    self, Color32, FontFamily, FontId, Frame, Margin, Response, RichText, Rounding, Stroke,
    TextStyle, Ui,
};

// DogCut uses only black, white and gray. No accent color.
pub const BLACK: Color32 = Color32::from_rgb(6, 6, 7);
pub const BG: Color32 = Color32::from_rgb(11, 11, 12);
pub const PANEL: Color32 = Color32::from_rgb(17, 17, 18);
pub const PANEL_2: Color32 = Color32::from_rgb(23, 23, 24);
pub const RAISED: Color32 = Color32::from_rgb(30, 30, 31);
pub const HOVER: Color32 = Color32::from_rgb(42, 42, 43);
pub const ACTIVE: Color32 = Color32::from_rgb(54, 54, 55);
pub const BORDER: Color32 = Color32::from_rgb(46, 46, 47);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(34, 34, 35);
pub const TEXT: Color32 = Color32::from_rgb(242, 242, 242);
pub const TEXT_2: Color32 = Color32::from_rgb(164, 164, 164);
pub const TEXT_3: Color32 = Color32::from_rgb(110, 110, 110);

pub fn setup(ctx: &egui::Context) {
    // Keep the built-in font set. It needs no system font and no font download.
    ctx.set_fonts(egui::FontDefinitions::default());

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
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

    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = PANEL;
    v.window_fill = PANEL_2;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_rounding = Rounding::same(8.0);
    v.window_shadow = egui::epaint::Shadow { offset: egui::vec2(0.0, 8.0), blur: 28.0, spread: 0.0, color: Color32::from_black_alpha(120) };
    v.popup_shadow = egui::epaint::Shadow { offset: egui::vec2(0.0, 4.0), blur: 14.0, spread: 0.0, color: Color32::from_black_alpha(100) };
    v.extreme_bg_color = BG;
    v.faint_bg_color = PANEL_2;
    v.selection.bg_fill = Color32::from_rgb(68, 68, 70);
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.hyperlink_color = TEXT;
    v.widgets.noninteractive.bg_fill = PANEL_2;
    v.widgets.noninteractive.weak_bg_fill = PANEL_2;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.rounding = Rounding::same(5.0);
    v.widgets.inactive.bg_fill = RAISED;
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.rounding = Rounding::same(5.0);
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(80, 80, 82));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.rounding = Rounding::same(5.0);
    v.widgets.active.bg_fill = ACTIVE;
    v.widgets.active.weak_bg_fill = ACTIVE;
    v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(108, 108, 110));
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.rounding = Rounding::same(5.0);
    v.widgets.open.bg_fill = RAISED;
    v.widgets.open.weak_bg_fill = RAISED;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.open.rounding = Rounding::same(5.0);
    style.visuals = v;
    ctx.set_style(style);
}

/// A calm vertical gray gradient. Used on the top bar, preview backdrop and
/// other surfaces. No color stops and no glossy highlights.
pub fn gradient_rect(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32, _rounding: Rounding) {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

pub fn panel_frame() -> Frame {
    Frame::none().fill(PANEL).inner_margin(Margin::same(12.0))
}

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text.to_uppercase()).size(10.0).color(TEXT_3).strong());
    ui.add_space(1.0);
}

/// White primary button with black text. This is the only strong action style.
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    let enabled = ui.is_enabled();
    let text_color = if enabled { BLACK } else { TEXT_3 };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(12.5, FontFamily::Proportional), text_color);
    let size = galley.size() + egui::vec2(24.0, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if !enabled {
        Color32::from_rgb(58, 58, 60)
    } else if response.is_pointer_button_down_on() {
        Color32::from_rgb(205, 205, 205)
    } else if response.hovered() {
        Color32::from_rgb(255, 255, 255)
    } else {
        Color32::from_rgb(235, 235, 235)
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(5.0), fill);
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    response
}

/// Big home-screen primary button.
pub fn big_primary_button(ui: &mut Ui, label: &str, width: f32) -> Response {
    let enabled = ui.is_enabled();
    let text_color = if enabled { BLACK } else { TEXT_3 };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(15.0, FontFamily::Proportional), text_color);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 42.0), Sense::click());
    let fill = if !enabled {
        Color32::from_rgb(58, 58, 60)
    } else if response.is_pointer_button_down_on() {
        Color32::from_rgb(205, 205, 205)
    } else if response.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(238, 238, 238)
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(7.0), fill);
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    response
}

pub fn ghost_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let text_color = if selected { BLACK } else { TEXT };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(12.5, FontFamily::Proportional), text_color);
    let size = galley.size() + egui::vec2(20.0, 11.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        Color32::from_rgb(228, 228, 228)
    } else if response.is_pointer_button_down_on() {
        ACTIVE
    } else if response.hovered() {
        HOVER
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter_at(rect);
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, Rounding::same(5.0), fill);
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    response
}

/// Small bordered button, used on tool panels.
pub fn chip_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let text_color = if selected { BLACK } else { TEXT };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(12.0, FontFamily::Proportional), text_color);
    let size = galley.size() + egui::vec2(18.0, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        Color32::from_rgb(228, 228, 228)
    } else if response.is_pointer_button_down_on() {
        ACTIVE
    } else if response.hovered() {
        HOVER
    } else {
        RAISED
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(5.0), fill);
    painter.rect_stroke(rect, Rounding::same(5.0), Stroke::new(1.0, if selected { TEXT } else { BORDER }));
    painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    response
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::ZERO, BORDER_SOFT);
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
