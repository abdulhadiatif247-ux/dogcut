//! Right sidebar (inspector), rebuilt for 0.3.0 in the CapCut style: a fixed
//! 330 px panel with icon tabs, vertical scrolling and the full text panel
//! (Basic / Bubble / Effects + Transform with keyframes).

use crate::app::{sanitize_name, truncate_name, DogCutApp, InspectorTab};
use crate::icons::{draw_icon, icon_button, icon_tab, Icon};
use crate::theme::*;
use dogcut_core::art;
use dogcut_core::model::{Clip, KeyMode, Overlay, OverlayKind, StickerShape};
use dogcut_core::tools;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
use std::ops::RangeInclusive;

const PALETTE: [[u8; 3]; 12] = [
    [255, 255, 255],
    [0, 0, 0],
    [255, 80, 80],
    [255, 150, 40],
    [255, 226, 60],
    [110, 230, 120],
    [70, 210, 230],
    [96, 160, 255],
    [160, 110, 255],
    [255, 110, 200],
    [160, 160, 160],
    [48, 48, 52],
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorField {
    Fill,
    Stroke,
    Bg,
    Glow,
    Shadow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AnimProp {
    Scale,
    X,
    Y,
    Rotation,
    Opacity,
}

fn label_text(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(11.5).color(text_2())
}

fn small_label(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(10.5).color(text_3())
}

impl DogCutApp {
    pub(crate) fn inspector_panel(&mut self, ctx: &egui::Context) {
        let mut content_right = 0.0f32;
        egui::SidePanel::right("inspector")
            .exact_width(330.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(shade(19, 19, 20))
                    .inner_margin(Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 10.0,
                        bottom: 12.0,
                    }),
            )
            .show(ctx, |ui| {
                self.inspector_rect = ui.max_rect().expand2(Vec2::new(10.0, 8.0));
                let overlay_sel = self
                    .selected_overlay
                    .and_then(|id| self.project.overlay(id))
                    .map(|o| (o.id, o.kind));
                let clip_sel = self.selected_clip.filter(|id| self.project.clip(*id).is_some());

                // Mode: text overlay, sticker overlay, clip or details.
                enum Mode {
                    Text(u64),
                    Sticker(u64),
                    Clip(u64),
                    Details,
                }
                let mode = match overlay_sel {
                    Some((id, OverlayKind::Sticker)) => Mode::Sticker(id),
                    Some((id, _)) => Mode::Text(id),
                    None => match clip_sel {
                        Some(id) => Mode::Clip(id),
                        None => Mode::Details,
                    },
                };

                // Icon tab strip at the top of the panel. Clip tabs depend on
                // the clip: Audio only appears when the file has sound, and
                // there is no AI tab.
                let mut clip_tabs: Vec<(InspectorTab, Icon, &str)> = Vec::new();
                let tabs: &[(InspectorTab, Icon, &str)] = match mode {
                    Mode::Text(_) => &[
                        (InspectorTab::Text, Icon::Text, "Text"),
                        (InspectorTab::Animation, Icon::Animation, "Animation"),
                        (InspectorTab::Tracking, Icon::Tracking, "Tracking"),
                        (InspectorTab::Tts, Icon::Tts, "Text to speech"),
                        (InspectorTab::Avatar, Icon::Avatar, "AI avatar"),
                    ],
                    Mode::Clip(_) => {
                        let has_audio = self
                            .selected_clip
                            .and_then(|id| self.project.clip(id))
                            .and_then(|c| self.project.asset(c.asset_id))
                            .map(|a| a.has_audio)
                            .unwrap_or(false);
                        clip_tabs.push((InspectorTab::Video, Icon::Video, "Video"));
                        clip_tabs.push((InspectorTab::Speed, Icon::Speed, "Speed"));
                        clip_tabs.push((InspectorTab::Animation, Icon::Animation, "Animation"));
                        clip_tabs.push((InspectorTab::Adjust, Icon::Adjust, "Adjust"));
                        clip_tabs.push((InspectorTab::Keyframe, Icon::Diamond, "Keyframe"));
                        if has_audio {
                            clip_tabs.push((InspectorTab::Audio, Icon::Audio, "Audio"));
                        }
                        &clip_tabs
                    }
                    Mode::Sticker(_) => &[
                        (InspectorTab::Video, Icon::Stickers, "Sticker"),
                        (InspectorTab::Animation, Icon::Animation, "Animation"),
                    ],
                    Mode::Details => &[],
                };
                if !tabs.is_empty() {
                    if !tabs.iter().any(|(t, _, _)| *t == self.inspector_tab) {
                        self.inspector_tab = tabs[0].0;
                    }
                    let avail = ui.available_width();
                    let tw = (avail / tabs.len() as f32).floor().clamp(34.0, 70.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (tab, icon, label) in tabs {
                            let active = self.inspector_tab == *tab;
                            if icon_tab(ui, *icon, label, active, tw).clicked() {
                                self.inspector_tab = *tab;
                            }
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        draw_icon(ui.painter(), Pos2::new(ui.cursor().left() + 10.0, ui.cursor().top() + 12.0), Icon::Info, 16.0, text());
                        ui.add_space(22.0);
                        ui.label(egui::RichText::new("Details").size(14.0).strong().color(text()));
                    });
                }
                ui.add_space(3.0);
                divider(ui);
                ui.add_space(4.0);

                // 0.4.14 clip name row: custom name shows here and on the timeline.
                if let Mode::Clip(cid) = &mode {
                    let cid = *cid;
                    let clip_now = self.project.clip(cid).cloned();
                    if let Some(c) = clip_now {
                        let custom = !c.name.trim().is_empty();
                        let shown = if custom {
                            c.name.clone()
                        } else {
                            self.project.asset(c.asset_id).map(|a| a.name.clone()).unwrap_or_else(|| "Clip".into())
                        };
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(small_label("Clip name"));
                                ui.label(egui::RichText::new(truncate_name(&shown, 28)).size(12.5).strong().color(text()));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if chip_button(ui, "Rename", false).clicked() {
                                    self.clip_name_buf = c.name.clone();
                                    self.renaming_clip = Some(cid);
                                }
                            });
                        });
                        if self.renaming_clip == Some(cid) {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.clip_name_buf)
                                    .hint_text("Clip name (empty = media name)")
                                    .desired_width(ui.available_width()),
                            );
                            let mut save = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            ui.horizontal(|ui| {
                                if primary_button(ui, "Save name").clicked() {
                                    save = true;
                                }
                                if ghost_button(ui, "Cancel", false).clicked() {
                                    self.renaming_clip = None;
                                }
                            });
                            if save {
                                self.apply_clip_rename(cid);
                            }
                        }
                        ui.add_space(3.0);
                        divider(ui);
                        ui.add_space(4.0);
                    }
                }

                // 0.3.1: pinned animation sub-tabs (In | Out | Loop | Mix) stay
                // at the top while the tile grid scrolls below.
                if matches!(self.inspector_tab, InspectorTab::Animation) {
                    match &mode {
                        Mode::Text(_) => {
                            if self.anim_sub > 2 {
                                self.anim_sub = 0;
                            }
                            if let Some(v) = anim_sub_tabs(ui, false, self.anim_sub) {
                                self.anim_sub = v;
                            }
                            ui.add_space(4.0);
                        }
                        Mode::Clip(_) => {
                            if let Some(v) = anim_sub_tabs(ui, true, self.anim_sub) {
                                self.anim_sub = v;
                            }
                            ui.add_space(4.0);
                        }
                        _ => {}
                    }
                }

                // 0.4.25: always show a slim scroll bar and keep a bottom
                // gap so the last row can scroll fully into view.
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.0;
                        match mode {
                            Mode::Text(oid) => self.text_inspector(ui, oid),
                            Mode::Sticker(oid) => self.sticker_inspector(ui, oid),
                            Mode::Clip(cid) => self.clip_inspector(ui, cid),
                            Mode::Details => self.inspector_details(ui),
                        }
                        ui.add_space(18.0);
                        let r = ui.min_rect().right();
                        content_right = content_right.max(r);
                    });
            });
        self.inspector_content_right = content_right;
    }

    fn after_text_edit(&mut self) {
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// Real "Aa" preview of one preset style, drawn by the shared art
    /// renderer and cached as a small texture for the preset grid.
    fn style_tile_tex(&mut self, ctx: &egui::Context, id: u32) -> egui::TextureHandle {
        let key = format!("style_preset_{id}");
        if let Some(t) = self.content_tex.get(&key) {
            return t.clone();
        }
        let img = art::render_style_preview(id, 104, 64);
        let ci = egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        );
        let t = ctx.load_texture(key.clone(), ci, egui::TextureOptions::LINEAR);
        self.content_tex.insert(key, t.clone());
        t
    }

    // ------------------------------------------------------------------
    // Text overlay inspector
    // ------------------------------------------------------------------

    fn text_inspector(&mut self, ui: &mut Ui, oid: u64) {
        match self.inspector_tab {
            InspectorTab::Tracking => self.tracking_tab(ui),
            InspectorTab::Tts => self.tts_tab(ui, oid),
            InspectorTab::Avatar => self.avatar_tab(ui),
            InspectorTab::Animation => self.overlay_animation_tab(ui, oid),
            _ => self.text_panel(ui, oid),
        }
    }

    fn text_panel(&mut self, ui: &mut Ui, oid: u64) {
        let Some(ov) = self.project.overlay(oid).cloned() else {
            return;
        };

        // --- Text box (editable live) ---
        let mut text = ov.text.clone();
        let resp = ui.add(
            egui::TextEdit::multiline(&mut text)
                .desired_width(ui.available_width())
                .desired_rows(2)
                .hint_text("Default text"),
        );
        if resp.gained_focus() {
            self.push_undo();
        }
        if resp.changed() {
            if let Some(o) = self.project.overlay_mut(oid) {
                o.text = text;
            }
            self.after_text_edit();
        }
        let ov = self.project.overlay(oid).cloned().unwrap_or(ov);
        ui.add_space(2.0);

        // --- Sub-tabs: Basic | Bubble | Effects ---
        let avail = ui.available_width();
        let seg_w = ((avail - 8.0) / 3.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (idx, label) in ["Basic", "Bubble", "Effects"].iter().enumerate() {
                let active = self.text_subtab == idx as u8;
                if segment_label(ui, label, active, seg_w).clicked() {
                    self.text_subtab = idx as u8;
                }
            }
        });
        ui.add_space(2.0);

        match self.text_subtab {
            1 => self.text_bubble_subtab(ui, oid, &ov),
            2 => self.text_effects_subtab(ui, oid, &ov),
            _ => self.text_basic_subtab(ui, oid, &ov),
        }

        // --- Transform section ---
        ui.add_space(6.0);
        divider(ui);
        ui.add_space(2.0);
        self.text_transform_section(ui, oid, &ov);
    }

    fn text_basic_subtab(&mut self, ui: &mut Ui, oid: u64, ov: &Overlay) {
        // 0.4.11 bundled font row: nine fonts stored in the app's own files.
        section_label(ui, "Font");
        let mut pick_bundled: Option<&'static str> = None;
        ScrollArea::horizontal()
            .id_salt("text_font_row")
            .max_width(ui.available_width())
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (name, _) in art::BUNDLED_FONTS.iter() {
                    let key = format!("bundled:{name}");
                    if chip_button(ui, name, ov.font_path == key).clicked() {
                        pick_bundled = Some(name);
                    }
                }
            });
        });
        if let Some(name) = pick_bundled {
            self.edit_overlay(oid, true, |o| {
                o.font_path = format!("bundled:{name}");
                o.font_name = name.to_string();
                o.font_style = 0;
            });
        }
        ui.add_space(2.0);
        // Font picker for system fonts. 0.4.25: the chip is drawn inside the
        // row rect and its label is cut to fit, so long names never clip at
        // the panel edge. The full name shows on hover.
        {
            let full_name = if ov.font_name.is_empty() { "System".to_string() } else { ov.font_name.clone() };
            let row_w = ui.available_width().max(80.0);
            let (row, _) = ui.allocate_exact_size(Vec2::new(row_w, 26.0), Sense::hover());
            let p = ui.painter_at(row);
            p.text(
                Pos2::new(row.left(), row.center().y),
                Align2::LEFT_CENTER,
                "System font",
                FontId::new(11.5, egui::FontFamily::Proportional),
                text_3(),
            );
            let max_chip = (row.width() - 96.0).max(48.0);
            let mut shown = truncate_name(&full_name, 14);
            let mut gal = p.layout_no_wrap(shown.clone(), FontId::new(12.0, egui::FontFamily::Proportional), text());
            while gal.size().x + 20.0 > max_chip && shown.chars().count() > 2 {
                let keep = shown.chars().count().saturating_sub(2);
                shown = truncate_name(&full_name, keep);
                gal = p.layout_no_wrap(shown.clone(), FontId::new(12.0, egui::FontFamily::Proportional), text());
            }
            let chip_w = (gal.size().x + 20.0).min(max_chip).max(40.0);
            let chip = Rect::from_min_size(Pos2::new(row.right() - chip_w, row.top() + 2.0), Vec2::new(chip_w, 22.0));
            let resp = ui.interact(chip, ui.id().with("dogcut_font_chip"), Sense::click());
            let sel = self.font_picker_open;
            let fill = if sel {
                shade(228, 228, 228)
            } else if resp.hovered() {
                hover()
            } else {
                raised()
            };
            rr_fill(&p, chip, 8.0, fill);
            rr_stroke(&p, chip, 8.0, Stroke::new(1.0_f32, if sel { shade(228, 228, 228) } else { border_soft() }));
            let tcol = if sel { on_primary() } else { text() };
            let g2 = p.layout_no_wrap(shown, FontId::new(12.0, egui::FontFamily::Proportional), tcol);
            p.galley(chip.center() - g2.size() / 2.0, g2, tcol);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.on_hover_text(format!("Font: {full_name}")).clicked() {
                self.font_picker_open = !self.font_picker_open;
                if self.font_picker_open && self.font_list.is_none() {
                    self.font_list = Some(art::system_fonts());
                }
            }
        }
        if self.font_picker_open {
            self.ensure_font_previews(ui.ctx());
            let fonts = self.font_list.clone().unwrap_or_default();
            let mut pick: Option<(String, String)> = None;
            Frame::none()
                .fill(shade(25, 25, 26))
                .stroke(Stroke::new(1.0_f32, border()))
                .rounding(Rounding::same(7.0))
                .inner_margin(Margin::same(5.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical().max_height(210.0).auto_shrink([false, false]).show(ui, |ui| {
                        if font_row(ui, "System (Ubuntu Light)", None, ov.font_name.is_empty()) {
                            pick = Some((String::new(), String::new()));
                        }
                        for (i, (name, path)) in fonts.iter().enumerate() {
                            let fam = format!("dogcut-font-{i}");
                            let has_preview = self.fonts_def.as_ref().map(|d| d.font_data.contains_key(&fam)).unwrap_or(false);
                            let family = if has_preview { Some(fam.as_str()) } else { None };
                            if font_row(ui, name, family, ov.font_path == *path) {
                                pick = Some((name.clone(), path.clone()));
                            }
                        }
                        if fonts.is_empty() {
                            ui.label(small_label("No system font files were found. The built-in Ubuntu Light font is used."));
                        }
                    });
                });
            if let Some((name, path)) = pick {
                self.font_picker_open = false;
                self.edit_overlay(oid, true, |o| {
                    o.font_path = path;
                    o.font_name = name;
                });
            }
        }

        // Font size: slider + number box.
        let size_ui = (ov.size * 176.0).round();
        let mut set_size: Option<f32> = None;
        ui.horizontal(|ui| {
            ui.label(label_text("Font size"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut v = size_ui;
                let r = ui.add(egui::DragValue::new(&mut v).range(4.0..=120.0).speed(0.4).max_decimals(0));
                if r.changed() {
                    set_size = Some((v / 176.0).clamp(0.02, 0.8));
                }
            });
        });
        let mut sv = size_ui.clamp(4.0, 120.0);
        let sr = ui.add(egui::Slider::new(&mut sv, 4.0..=120.0).show_value(false).trailing_fill(true));
        if sr.drag_started() || (sr.changed() && !sr.dragged()) {
            self.push_undo();
        }
        if sr.changed() && set_size.is_none() {
            set_size = Some((sv / 176.0).clamp(0.02, 0.8));
        }
        if let Some(v) = set_size {
            self.edit_overlay(oid, false, |o| o.size = v);
        }

        // Pattern: B / U / I.
        let mut toggle_bold = false;
        let mut toggle_underline = false;
        let mut toggle_italic = false;
        ui.horizontal(|ui| {
            ui.label(label_text("Pattern"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Italic, Vec2::new(28.0, 24.0), ov.italic, "Italic").clicked() {
                    toggle_italic = true;
                }
                if icon_button(ui, Icon::Underline, Vec2::new(28.0, 24.0), ov.underline, "Underline").clicked() {
                    toggle_underline = true;
                }
                if icon_button(ui, Icon::Bold, Vec2::new(28.0, 24.0), ov.bold, "Bold").clicked() {
                    toggle_bold = true;
                }
            });
        });
        if toggle_bold {
            self.edit_overlay(oid, true, |o| o.bold = !o.bold);
        }
        if toggle_underline {
            self.edit_overlay(oid, true, |o| o.underline = !o.underline);
        }
        if toggle_italic {
            self.edit_overlay(oid, true, |o| o.italic = !o.italic);
        }

        // Case: AA / aa / Aa.
        let mut set_case: Option<u8> = None;
        ui.horizontal(|ui| {
            ui.label(label_text("Case"));
            ui.spacing_mut().item_spacing.x = 4.0;
            for (label, mode) in [("AA", 1u8), ("aa", 2), ("Aa", 3)] {
                let active = ov.case_mode == mode;
                if chip_button(ui, label, active).clicked() {
                    set_case = Some(if active { 0 } else { mode });
                }
            }
        });
        if let Some(m) = set_case {
            self.edit_overlay(oid, true, |o| o.case_mode = m);
        }

        // Color: current swatch + custom picker + palette.
        self.color_picker_block(ui, oid, ov.color, ColorField::Fill);

        // Character and line spacing number boxes.
        let mut set_char: Option<f32> = None;
        let mut set_line: Option<f32> = None;
        ui.horizontal(|ui| {
            ui.label(label_text("Letter spacing"));
            let mut c = ov.char_spacing;
            if ui.add(egui::DragValue::new(&mut c).range(-5.0..=30.0).speed(0.1).max_decimals(1)).changed() {
                set_char = Some(c);
            }
            ui.add_space(6.0);
            ui.label(label_text("Line spacing"));
            let mut l = ov.line_spacing;
            if ui.add(egui::DragValue::new(&mut l).range(-5.0..=20.0).speed(0.1).max_decimals(1)).changed() {
                set_line = Some(l);
            }
        });
        if let Some(v) = set_char {
            self.edit_overlay(oid, false, |o| o.char_spacing = v);
        }
        if let Some(v) = set_line {
            self.edit_overlay(oid, false, |o| o.line_spacing = v);
        }

        // Alignment: horizontal + vertical icons.
        ui.horizontal(|ui| {
            ui.label(label_text("Alignment"));
        });
        self.align_row(ui, oid, ov);

        // Preset style grid: 36 tiles. 0.4.23 adds a name search box.
        ui.add_space(2.0);
        section_label(ui, "Preset style");
        let mut q = self.style_search.clone();
        let resp = ui.add(
            egui::TextEdit::singleline(&mut q)
                .hint_text("Search styles")
                .desired_width(ui.available_width()),
        );
        if resp.changed() {
            self.style_search = q;
        }
        let query = self.style_search.trim().to_ascii_lowercase();
        let list: Vec<(u32, usize)> = art::STYLE_PRESETS
            .iter()
            .enumerate()
            .filter(|(_, p)| query.is_empty() || p.name.to_ascii_lowercase().contains(&query))
            .map(|(i, _)| ((i + 1) as u32, i))
            .collect();
        if list.is_empty() {
            ui.label(small_label("No style matches this name."));
        }
        // 0.4.25: 4 larger tiles per row (like CapCut) with the style name
        // readable under every tile.
        let cols = 4usize;
        let gap = 6.0f32;
        let avail = ui.available_width();
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(40.0);
        // 0.4.26: taller tiles with the full style name under each tile,
        // wrapped to two lines when needed.
        let th = 90.0;
        let max_chars = (((tw - 6.0) / 5.9).floor() as usize).clamp(7, 14);
        let name_font = FontId::new(9.5, egui::FontFamily::Proportional);
        let mut apply: Option<u32> = None;
        for chunk in list.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(id, idx) in chunk.iter() {
                    let preset = &art::STYLE_PRESETS[idx];
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, th), Sense::click());
                    let p = ui.painter_at(rect);
                    let tile = Rect::from_min_size(rect.min, Vec2::new(tw, 54.0));
                    let tex = self.style_tile_tex(ui.ctx(), id);
                    draw_style_tile(&p, tile, &tex, preset, ov.style_preset == id, resp.hovered());
                    let sel = ov.style_preset == id;
                    let tcol = if sel { text() } else { text_2() };
                    // Wrap the full name to at most two lines.
                    let mut lines: Vec<String> = Vec::new();
                    let mut cur = String::new();
                    for word in preset.name.split_whitespace() {
                        if cur.is_empty() {
                            cur.push_str(word);
                        } else if cur.chars().count() + 1 + word.chars().count() <= max_chars {
                            cur.push(' ');
                            cur.push_str(word);
                        } else {
                            lines.push(std::mem::take(&mut cur));
                            cur.push_str(word);
                        }
                    }
                    if !cur.is_empty() {
                        lines.push(cur);
                    }
                    if lines.len() > 2 {
                        lines.truncate(2);
                    }
                    for (li, line) in lines.iter().enumerate() {
                        let shown = if line.chars().count() > max_chars { truncate_name(line, max_chars) } else { line.clone() };
                        let y = if lines.len() == 1 { rect.bottom() - 16.0 } else { rect.bottom() - 24.0 + li as f32 * 11.0 };
                        p.text(Pos2::new(rect.center().x, y), Align2::CENTER_CENTER, shown, name_font.clone(), tcol);
                    }
                    if resp.clicked() {
                        apply = Some(id);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    resp.on_hover_text(preset.name);
                }
            });
            ui.add_space(gap);
        }
        if let Some(id) = apply {
            self.edit_overlay(oid, true, |o| art::apply_style_preset(o, id));
        }
        ui.add_space(6.0);
        section_label(ui, "My presets");
        if self.my_text_presets.is_empty() {
            ui.label(small_label("Right-click a text clip on the timeline and choose Save as my preset to keep its style here."));
        } else {
            let mut use_idx: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                for (i, _) in self.my_text_presets.iter().enumerate() {
                    let r = ui.add(egui::Button::new(egui::RichText::new(format!("My {}", i + 1)).size(11.0).color(text())).fill(shade(34, 34, 37)).rounding(Rounding::same(6.0)).min_size(Vec2::new(58.0, 26.0)));
                    if r.clicked() {
                        use_idx = Some(i);
                    }
                }
            });
            if let Some(i) = use_idx {
                if let Some(p) = self.my_text_presets.get(i).cloned() {
                    self.edit_overlay(oid, true, |o| {
                        let keep_id = o.id;
                        let keep_start = o.start;
                        let keep_dur = o.duration;
                        let keep_text = o.text.clone();
                        *o = p.clone();
                        o.id = keep_id;
                        o.start = keep_start;
                        o.duration = keep_dur;
                        o.text = keep_text;
                        o.keyframes.clear();
                    });
                    self.status = format!("Applied My preset {}", i + 1);
                }
            }
        }
    }

    fn text_bubble_subtab(&mut self, ui: &mut Ui, oid: u64, ov: &Overlay) {
        ui.label(small_label("Bubble presets. Click one to set the bubble, background and outline. You can still edit every value below."));
        ui.add_space(2.0);
        let cols = 4usize;
        let gap = 6.0f32;
        let avail = ui.available_width();
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(30.0);
        let items: Vec<(u32, &str)> = std::iter::once((0u32, "None"))
            .chain(art::BUBBLES.iter().enumerate().map(|(i, b)| (i as u32 + 1, b.name)))
            .collect();
        let mut apply: Option<u32> = None;
        for (row_idx, chunk) in items.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (col_idx, (id, name)) in chunk.iter().enumerate() {
                    let _ = (row_idx, col_idx);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, 56.0), Sense::click());
                    let p = ui.painter_at(rect);
                    draw_bubble_tile(&p, rect, *id, ov.bubble == *id, resp.hovered());
                    if resp.clicked() {
                        apply = Some(*id);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    resp.on_hover_text(*name);
                }
            });
            ui.add_space(gap);
        }
        if let Some(id) = apply {
            self.edit_overlay(oid, true, |o| art::apply_bubble_preset(o, id));
        }
    }

    fn text_effects_subtab(&mut self, ui: &mut Ui, oid: u64, ov: &Overlay) {
        ui.label(small_label("Text effects. Each one is drawn in DogCut and appears in the preview and the exported MP4."));
        ui.add_space(2.0);
        let cols = 4usize;
        let gap = 6.0f32;
        let avail = ui.available_width();
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(30.0);
        let items: Vec<(u32, &str)> = std::iter::once((0u32, "None"))
            .chain(art::EFFECTS.iter().enumerate().map(|(i, name)| (i as u32 + 1, *name)))
            .collect();
        let mut apply: Option<u32> = None;
        for chunk in items.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (id, name) in chunk {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, 56.0), Sense::click());
                    let p = ui.painter_at(rect);
                    draw_effect_tile(&p, rect, *id, ov.effect == *id, resp.hovered());
                    if resp.clicked() {
                        apply = Some(*id);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    resp.on_hover_text(*name);
                }
            });
            ui.add_space(gap);
        }
        if let Some(id) = apply {
            self.edit_overlay(oid, true, |o| art::apply_effect_preset(o, id));
        }
    }

    fn align_row(&mut self, ui: &mut Ui, oid: u64, ov: &Overlay) {
        let mut set_align: Option<u8> = None;
        let mut set_valign: Option<u8> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for (icon, mode, tip) in [
                (Icon::AlignLeft, 0u8, "Align left"),
                (Icon::AlignCenter, 1, "Align center"),
                (Icon::AlignRight, 2, "Align right"),
                (Icon::AlignJustify, 3, "Justify"),
            ] {
                if icon_button(ui, icon, Vec2::new(28.0, 24.0), ov.align == mode, tip).clicked() {
                    set_align = Some(mode);
                }
            }
            ui.add_space(4.0);
            for (icon, mode, tip) in [
                (Icon::AlignTop, 0u8, "Vertical: top"),
                (Icon::AlignMiddle, 1, "Vertical: middle"),
                (Icon::AlignBottom, 2, "Vertical: bottom"),
            ] {
                if icon_button(ui, icon, Vec2::new(28.0, 24.0), ov.valign == mode, tip).clicked() {
                    set_valign = Some(mode);
                }
            }
        });
        if let Some(m) = set_align {
            self.edit_overlay(oid, true, |o| o.align = m);
        }
        if let Some(m) = set_valign {
            self.edit_overlay(oid, true, |o| o.valign = m);
        }
    }

    // ------------------------------------------------------------------
    // Transform + keyframes
    // ------------------------------------------------------------------

    fn text_transform_section(&mut self, ui: &mut Ui, oid: u64, ov: &Overlay) {
        let t_local = self.overlay_local_time(oid);
        let state = ov.state_at(t_local);
        let has_at = ov.keyframe_index_at(t_local).is_some();
        let has_any = !ov.keyframes.is_empty();

        // Header row: collapse arrow, title, reset, keyframe diamond.
        let mut toggle_open = false;
        let mut reset = false;
        let mut kf_click = false;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
        {
            let p = ui.painter_at(rect);
            let chev = if self.transform_open { Icon::ChevronDown } else { Icon::ChevronRight };
            draw_icon(&p, Pos2::new(rect.left() + 8.0, rect.center().y), chev, 12.0, text_2());
            p.text(
                Pos2::new(rect.left() + 22.0, rect.center().y),
                Align2::LEFT_CENTER,
                "Transform",
                FontId::new(12.5, egui::FontFamily::Proportional),
                text(),
            );
            let reset_r = Rect::from_center_size(Pos2::new(rect.right() - 48.0, rect.center().y), Vec2::splat(22.0));
            let kf_r = Rect::from_center_size(Pos2::new(rect.right() - 18.0, rect.center().y), Vec2::splat(22.0));
            let reset_resp = ui.interact(reset_r, ui.id().with(("tr_reset", oid)), Sense::click());
            let kf_resp = ui.interact(kf_r, ui.id().with(("tr_kf", oid)), Sense::click());
            draw_icon(&p, reset_r.center(), Icon::Reset, 14.0, if reset_resp.hovered() { bright() } else { text_2() });
            draw_icon(
                &p,
                kf_r.center(),
                if has_at { Icon::DiamondFilled } else { Icon::Diamond },
                15.0,
                if has_at { bright() } else if has_any { text() } else { text_2() },
            );
            if reset_resp.on_hover_text("Reset transform").clicked() {
                reset = true;
            }
            if kf_resp.on_hover_text("Add or remove keyframe at the playhead").clicked() {
                kf_click = true;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                toggle_open = true;
            }
        }
        if toggle_open {
            self.transform_open = !self.transform_open;
        }
        if reset {
            self.edit_overlay(oid, true, |o| {
                o.scale = 1.0;
                o.x = 0.5;
                o.y = 0.5;
                o.rotation = 0.0;
            });
        }
        if kf_click {
            self.toggle_overlay_keyframe(oid);
        }
        if !self.transform_open {
            return;
        }

        // --- Scale ---
        let mut set_scale: Option<f32> = None;
        let mut kf_scale = false;
        ui.horizontal(|ui| {
            ui.label(label_text("Scale"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if diamond_button(ui, ("kf_scale", oid), has_at, has_any) {
                    kf_scale = true;
                }
                let mut v = (state.scale * 100.0).round();
                if ui.add(egui::DragValue::new(&mut v).range(10.0..=400.0).speed(0.5).suffix("%").max_decimals(0)).changed() {
                    set_scale = Some((v / 100.0).clamp(0.1, 4.0));
                }
            });
        });
        let mut sv = (state.scale * 100.0).clamp(10.0, 400.0);
        let sr = ui.add(egui::Slider::new(&mut sv, 10.0..=400.0).show_value(false).trailing_fill(true));
        if sr.drag_started() || (sr.changed() && !sr.dragged()) {
            self.push_undo();
        }
        if sr.changed() && set_scale.is_none() {
            set_scale = Some((sv / 100.0).clamp(0.1, 4.0));
        }
        if kf_scale {
            self.toggle_overlay_keyframe(oid);
        }
        if let Some(v) = set_scale {
            self.edit_anim(oid, false, AnimProp::Scale, v);
        }

        // --- Uniform scale toggle ---
        let mut uniform = self.uniform_scale;
        ui.horizontal(|ui| {
            ui.label(label_text("Uniform scale"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, uniform) {
                    uniform = !uniform;
                }
            });
        });
        if uniform != self.uniform_scale {
            self.uniform_scale = uniform;
        }

        // --- Position X / Y ---
        let mut set_x: Option<f32> = None;
        let mut set_y: Option<f32> = None;
        let mut kf_pos = false;
        ui.horizontal(|ui| {
            ui.label(label_text("Position"));
            let mut x = ((state.x - 0.5) * 100.0).round();
            if ui.add(egui::DragValue::new(&mut x).range(-50.0..=50.0).speed(0.3).prefix("X ").suffix("%").max_decimals(0)).changed() {
                set_x = Some(((x / 100.0) + 0.5).clamp(0.0, 1.0));
            }
            let mut y = ((state.y - 0.5) * 100.0).round();
            if ui.add(egui::DragValue::new(&mut y).range(-50.0..=50.0).speed(0.3).prefix("Y ").suffix("%").max_decimals(0)).changed() {
                set_y = Some(((y / 100.0) + 0.5).clamp(0.0, 1.0));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if diamond_button(ui, ("kf_pos", oid), has_at, has_any) {
                    kf_pos = true;
                }
            });
        });
        if kf_pos {
            self.toggle_overlay_keyframe(oid);
        }
        if let Some(v) = set_x {
            self.edit_anim(oid, false, AnimProp::X, v);
        }
        if let Some(v) = set_y {
            self.edit_anim(oid, false, AnimProp::Y, v);
        }

        // --- Plane rotation ---
        let mut set_rot: Option<f32> = None;
        let mut kf_rot = false;
        ui.horizontal(|ui| {
            ui.label(label_text("Plane rotation"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if diamond_button(ui, ("kf_rot", oid), has_at, has_any) {
                    kf_rot = true;
                }
                let mut v = state.rotation;
                if ui.add(egui::DragValue::new(&mut v).range(-180.0..=180.0).speed(0.5).suffix("°").max_decimals(0)).changed() {
                    set_rot = Some(v);
                }
            });
        });
        if kf_rot {
            self.toggle_overlay_keyframe(oid);
        }
        if let Some(v) = set_rot {
            self.edit_anim(oid, false, AnimProp::Rotation, v);
        }

        // --- Alignment icon row (repeated inside Transform, like CapCut) ---
        self.align_row(ui, oid, ov);

        // --- Blend ---
        let mut blend = false;
        ui.horizontal(|ui| {
            ui.label(label_text("Blend"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, ov.blend) {
                    blend = true;
                }
            });
        });
        if blend {
            self.edit_overlay(oid, true, |o| o.blend = !o.blend);
        }
        ui.label(small_label("Blend on: the text brightens the picture under it instead of covering it."));

        // --- Opacity ---
        let mut set_op: Option<f32> = None;
        let mut kf_op = false;
        ui.horizontal(|ui| {
            ui.label(label_text("Opacity"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if diamond_button(ui, ("kf_op", oid), has_at, has_any) {
                    kf_op = true;
                }
                let mut v = (state.opacity * 100.0).round();
                if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.5).suffix("%").max_decimals(0)).changed() {
                    set_op = Some((v / 100.0).clamp(0.0, 1.0));
                }
            });
        });
        let mut so = (state.opacity * 100.0).clamp(0.0, 100.0);
        let sro = ui.add(egui::Slider::new(&mut so, 0.0..=100.0).show_value(false).trailing_fill(true));
        if sro.drag_started() || (sro.changed() && !sro.dragged()) {
            self.push_undo();
        }
        if sro.changed() && set_op.is_none() {
            set_op = Some((so / 100.0).clamp(0.0, 1.0));
        }
        if kf_op {
            self.toggle_overlay_keyframe(oid);
        }
        if let Some(v) = set_op {
            self.edit_anim(oid, false, AnimProp::Opacity, v);
        }

        // --- Stroke ---
        ui.add_space(2.0);
        divider(ui);
        let mut stroke_toggle = false;
        ui.horizontal(|ui| {
            if check_row(ui, "Stroke", ov.stroke_enabled) {
                stroke_toggle = true;
            }
        });
        if stroke_toggle {
            self.edit_overlay(oid, true, |o| o.stroke_enabled = !o.stroke_enabled);
        }
        if ov.stroke_enabled {
            self.slider_field(ui, "Stroke width", ov.stroke_width, 1.0..=24.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.stroke_width = v));
            self.color_picker_block(ui, oid, ov.stroke_color, ColorField::Stroke);
        }

        // --- Background ---
        let mut bg_toggle = false;
        ui.horizontal(|ui| {
            if check_row(ui, "Background box", ov.bg_enabled) {
                bg_toggle = true;
            }
        });
        if bg_toggle {
            self.edit_overlay(oid, true, |o| o.bg_enabled = !o.bg_enabled);
        }
        if ov.bg_enabled {
            self.color_picker_block(ui, oid, ov.bg_color, ColorField::Bg);
            self.slider_field(ui, "Background opacity", ov.bg_opacity * 100.0, 0.0..=100.0, "{:.0}%", |s, v| s.edit_overlay(oid, false, |o| o.bg_opacity = v / 100.0));
            self.slider_field(ui, "Background padding", ov.bg_padding, 0.0..=60.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.bg_padding = v));
            self.slider_field(ui, "Corner radius", ov.bg_radius, 0.0..=60.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.bg_radius = v));
        }

        // --- Glow ---
        let mut glow_toggle = false;
        ui.horizontal(|ui| {
            if check_row(ui, "Glow", ov.glow_enabled) {
                glow_toggle = true;
            }
        });
        if glow_toggle {
            self.edit_overlay(oid, true, |o| o.glow_enabled = !o.glow_enabled);
        }
        if ov.glow_enabled {
            self.color_picker_block(ui, oid, ov.glow_color, ColorField::Glow);
            self.slider_field(ui, "Glow radius", ov.glow_radius, 2.0..=60.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.glow_radius = v));
        }

        // --- Shadow ---
        let mut shadow_toggle = false;
        ui.horizontal(|ui| {
            if check_row(ui, "Shadow", ov.shadow_enabled) {
                shadow_toggle = true;
            }
        });
        if shadow_toggle {
            self.edit_overlay(oid, true, |o| o.shadow_enabled = !o.shadow_enabled);
        }
        if ov.shadow_enabled {
            self.color_picker_block(ui, oid, ov.shadow_color, ColorField::Shadow);
            self.slider_field(ui, "Shadow offset", ov.shadow_offset, 0.0..=40.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.shadow_offset = v));
            self.slider_field(ui, "Shadow blur", ov.shadow_blur, 0.0..=40.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.shadow_blur = v));
        }
        ui.add_space(8.0);
    }

    fn edit_anim(&mut self, oid: u64, push_undo: bool, prop: AnimProp, value: f32) {
        let t = self.overlay_local_time(oid);
        self.edit_overlay(oid, push_undo, |ov| {
            if ov.keyframes.is_empty() {
                match prop {
                    AnimProp::Scale => ov.scale = value,
                    AnimProp::X => ov.x = value,
                    AnimProp::Y => ov.y = value,
                    AnimProp::Rotation => ov.rotation = value,
                    AnimProp::Opacity => ov.opacity = value,
                }
            } else {
                let i = ov.add_keyframe(t.clamp(0.0, ov.duration.max(0.0)));
                match prop {
                    AnimProp::Scale => ov.keyframes[i].scale = value,
                    AnimProp::X => ov.keyframes[i].x = value,
                    AnimProp::Y => ov.keyframes[i].y = value,
                    AnimProp::Rotation => ov.keyframes[i].rotation = value,
                    AnimProp::Opacity => ov.keyframes[i].opacity = value,
                }
            }
        });
    }

    fn slider_field(
        &mut self,
        ui: &mut Ui,
        label: &str,
        value: f32,
        range: RangeInclusive<f32>,
        fmt: &str,
        apply: impl FnOnce(&mut Self, f32),
    ) {
        let mut v = value.clamp(*range.start(), *range.end());
        ui.horizontal(|ui| {
            ui.label(label_text(label));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small_label(&fmt.replace("{}", &format!("{:.0}", v))));
            });
        });
        let resp = ui.add(egui::Slider::new(&mut v, range).show_value(false).trailing_fill(true));
        if resp.drag_started() {
            self.push_undo();
        }
        if resp.changed() {
            apply(self, v);
        }
    }

    fn color_picker_block(&mut self, ui: &mut Ui, oid: u64, current: [u8; 3], field: ColorField) {
        let mut chosen: Option<[u8; 3]> = None;
        ui.horizontal(|ui| {
            ui.label(label_text(match field {
                ColorField::Fill => "Color",
                ColorField::Stroke => "Stroke color",
                ColorField::Bg => "Background color",
                ColorField::Glow => "Glow color",
                ColorField::Shadow => "Shadow color",
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // 0.4.24 one compact swatch per colour row, like CapCut. Click
                // it to open the picker popup. Before this, the stock egui
                // button was as wide as the row and showed two swatches.
                let popup_id = ui.make_persistent_id(("dogcut_color_pick", field as u8));
                let (r, resp) = ui.allocate_exact_size(Vec2::new(46.0, 20.0), Sense::click());
                let p = ui.painter_at(r);
                rr_fill(&p, r, 5.0, Color32::from_rgb(current[0], current[1], current[2]));
                rr_stroke(
                    &p,
                    r,
                    5.0,
                    Stroke::new(1.0_f32, if resp.hovered() { bright() } else { shade(96, 96, 98) }),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                if ui.memory(|m| m.is_popup_open(popup_id)) {
                    let area = egui::Area::new(popup_id)
                        .order(egui::Order::Foreground)
                        .fixed_pos(Pos2::new((r.right() - 236.0).max(8.0), r.bottom() + 4.0))
                        .show(ui.ctx(), |ui| {
                            Frame::none()
                                .fill(panel_2())
                                .stroke(Stroke::new(1.0_f32, border_soft()))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.spacing_mut().slider_width = 210.0;
                                    let mut c = Color32::from_rgb(current[0], current[1], current[2]);
                                    if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
                                        chosen = Some([c.r(), c.g(), c.b()]);
                                    }
                                });
                        });
                    if area.response.clicked_elsewhere() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for c in PALETTE {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                let p = ui.painter_at(r);
                rr_fill(&p, r, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                let sel = c == current;
                rr_stroke(
                    &p,
                    r,
                    4.0,
                    Stroke::new(if sel { 2.0 } else { 1.0_f32 }, if sel { bright() } else { shade(80, 80, 82) }),
                );
                if resp.clicked() {
                    chosen = Some(c);
                }
            }
        });
        if let Some(rgb) = chosen {
            self.set_overlay_color(oid, field, rgb);
        }
    }

    fn set_overlay_color(&mut self, oid: u64, field: ColorField, rgb: [u8; 3]) {
        self.edit_overlay(oid, true, |o| match field {
            ColorField::Fill => o.color = rgb,
            ColorField::Stroke => o.stroke_color = rgb,
            ColorField::Bg => o.bg_color = rgb,
            ColorField::Glow => o.glow_color = rgb,
            ColorField::Shadow => o.shadow_color = rgb,
        });
    }

    // ------------------------------------------------------------------
    // Font picker previews
    // ------------------------------------------------------------------

    fn ensure_font_previews(&mut self, ctx: &egui::Context) {
        if self.fonts_def.is_some() {
            return;
        }
        let Some(list) = self.font_list.clone() else { return };
        let mut defs = egui::FontDefinitions::default();
        let fallback = defs
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        let mut loaded = 0usize;
        for (i, (_name, path)) in list.iter().enumerate() {
            if loaded >= 16 {
                break;
            }
            let Ok(meta) = std::fs::metadata(path) else { continue };
            if meta.len() > 4_500_000 {
                continue;
            }
            let Ok(bytes) = std::fs::read(path) else { continue };
            let key = format!("dogcut-font-{i}");
            let data = egui::FontData::from_owned(bytes);
            defs.font_data.insert(key.clone(), data);
            let mut fam = vec![key.clone()];
            fam.extend(fallback.iter().cloned());
            defs.families.insert(egui::FontFamily::Name(key.clone().into()), fam);
            loaded += 1;
        }
        ctx.set_fonts(defs.clone());
        self.fonts_def = Some(defs);
    }

    // ------------------------------------------------------------------
    // Overlay Animation / Tracking / TTS / Avatar tabs
    // ------------------------------------------------------------------

    fn overlay_animation_tab(&mut self, ui: &mut Ui, oid: u64) {
        let Some(ov) = self.project.overlay(oid).cloned() else {
            return;
        };
        let mut vals = AnimVals {
            a_in: ov.anim_in,
            a_out: ov.anim_out,
            a_loop: ov.anim_loop,
            d_in: ov.anim_dur_in,
            d_out: ov.anim_dur_out,
            d_loop: ov.anim_dur_loop,
            e_in: ov.anim_ease_in,
            e_out: ov.anim_ease_out,
            e_loop: ov.anim_ease_loop,
        };
        let sub = self.anim_sub.min(2);
        ui.label(small_label("Hover a tile to preview it. Click to apply."));
        ui.add_space(2.0);
        let (changed, clicked) = self.anim_panel(ui, false, sub, &mut vals, ov.duration as f32);
        if changed {
            self.edit_overlay(oid, clicked, |o| {
                o.anim_in = vals.a_in;
                o.anim_out = vals.a_out;
                o.anim_loop = vals.a_loop;
                o.anim_dur_in = vals.d_in.clamp(0.1, 3.0);
                o.anim_dur_out = vals.d_out.clamp(0.1, 3.0);
                o.anim_dur_loop = vals.d_loop.clamp(0.1, 3.0);
                o.anim_ease_in = vals.e_in;
                o.anim_ease_out = vals.e_out;
                o.anim_ease_loop = vals.e_loop;
            });
        }
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(6.0);
        let header = egui::RichText::new(format!("Keyframes on this overlay ({})", ov.keyframes.len()))
            .size(11.5)
            .color(text_2());
        egui::CollapsingHeader::new(header)
            .default_open(!ov.keyframes.is_empty())
            .show(ui, |ui| {
                self.overlay_keyframes_ui(ui, oid, &ov);
            });
    }

    fn overlay_keyframes_ui(&mut self, ui: &mut Ui, oid: u64, ov: &Overlay) {
        ui.label(small_label("Keyframes animate scale, position, rotation and opacity between two points in time."));
        ui.add_space(4.0);
        if primary_button(ui, "Add keyframe at playhead").clicked() {
            self.toggle_overlay_keyframe(oid);
        }
        ui.add_space(6.0);
        section_label(ui, &format!("Keyframes on this overlay ({})", ov.keyframes.len()));
        if ov.keyframes.is_empty() {
            ui.label(small_label("None yet. Move the playhead, use the diamonds in Transform, then move the playhead again and change Scale, Position, Rotation or Opacity."));
        }
        let mut kfs = ov.keyframes.clone();
        kfs.sort_by(|a, b| a.time.total_cmp(&b.time));
        let mut seek: Option<f64> = None;
        let mut remove: Option<f64> = None;
        for kf in &kfs {
            ui.horizontal(|ui| {
                let active = (self.playhead - (ov.start + kf.time)).abs() < 0.06;
                if chip_button(ui, &format!("{:.2}s", kf.time), active).clicked() {
                    seek = Some(ov.start + kf.time);
                }
                ui.label(small_label(&format!(
                    "{}%  x{}  y{}  {}°",
                    (kf.scale * 100.0).round(),
                    ((kf.x - 0.5) * 100.0).round(),
                    ((kf.y - 0.5) * 100.0).round(),
                    kf.rotation.round()
                )));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Trash, Vec2::new(24.0, 22.0), false, "Remove keyframe").clicked() {
                        remove = Some(kf.time);
                    }
                });
            });
        }
        if let Some(t) = seek {
            self.pause();
            self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
        }
        if let Some(t) = remove {
            self.edit_overlay(oid, true, |o| {
                o.remove_keyframe_at(t);
            });
        }
        if !ov.keyframes.is_empty() {
            ui.add_space(4.0);
            if ghost_button(ui, "Clear all keyframes", false).clicked() {
                self.edit_overlay(oid, true, |o| o.keyframes.clear());
            }
        }
        ui.add_space(6.0);
        ui.label(small_label("Preview and export both ease smoothly between keyframes."));
    }

    fn tracking_tab(&mut self, ui: &mut Ui) {
        self.soon_panel(ui, Icon::Tracking, "Tracking", "Not available yet", "Motion tracking is planned for a later round. Until then, use position keyframes in Transform to follow a subject by hand.");
    }

    fn soon_panel(&mut self, ui: &mut Ui, icon: Icon, title: &str, line: &str, note: &str) {
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 168.0), Sense::hover());
        let p = ui.painter_at(rect);
        rr_fill(&p, rect, 10.0, shade(23, 23, 25));
        rr_stroke(&p, rect, 10.0, Stroke::new(1.0_f32, border_soft()));
        let c = Pos2::new(rect.center().x, rect.top() + 44.0);
        p.circle_stroke(c, 24.0, Stroke::new(1.3_f32, border()));
        draw_icon(&p, c, icon, 26.0, text_2());
        p.text(
            Pos2::new(rect.center().x, rect.top() + 88.0),
            Align2::CENTER_CENTER,
            title,
            FontId::new(13.5, egui::FontFamily::Proportional),
            text(),
        );
        p.text(
            Pos2::new(rect.center().x, rect.top() + 108.0),
            Align2::CENTER_CENTER,
            line,
            FontId::new(11.5, egui::FontFamily::Proportional),
            text_2(),
        );
        let gal = p.layout(
            note.to_owned(),
            FontId::new(10.5, egui::FontFamily::Proportional),
            text_3(),
            rect.width() - 36.0,
        );
        p.galley(Pos2::new(rect.center().x - gal.size().x / 2.0, rect.top() + 124.0), gal, text_3());
    }

    fn tts_tab(&mut self, ui: &mut Ui, oid: u64) {
        let Some(ov) = self.project.overlay(oid).cloned() else {
            return;
        };
        ui.label(small_label("Text to speech. Uses the built-in Windows voices, offline. No internet."));
        ui.add_space(4.0);
        section_label(ui, "Text");
        Frame::none()
            .fill(shade(13, 13, 14))
            .stroke(Stroke::new(1.0_f32, border_soft()))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let t = if ov.text.trim().is_empty() { "(empty text)" } else { ov.text.as_str() };
                ui.label(egui::RichText::new(truncate_name(t, 160)).size(12.0).color(text()));
            });
        ui.add_space(4.0);
        if self.tts_voices.is_none() {
            self.tts_voices = Some(crate::tts::list_voices());
            self.tts_voice = 0;
        }
        let voices = self.tts_voices.clone().unwrap_or_default();
        if voices.is_empty() {
            let msg = if cfg!(windows) {
                "No Windows voices were found on this PC. Open Windows Settings > Time & Language > Speech and add a voice, then reopen DogCut."
            } else {
                "Text to speech uses the built-in Windows voices. It is only available on Windows."
            };
            ui.add_space(4.0);
            ui.label(small_label(msg));
        } else {
            section_label(ui, "Voice");
            if self.tts_voice >= voices.len() {
                self.tts_voice = 0;
            }
            let current = voices.get(self.tts_voice).map(|v| v.name.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("tts_voice_box")
                .width(ui.available_width().min(272.0))
                .selected_text(truncate_name(&current, 30))
                .show_ui(ui, |ui| {
                    for (i, v) in voices.iter().enumerate() {
                        ui.selectable_value(&mut self.tts_voice, i, &v.name);
                    }
                });
            ui.add_space(4.0);
            section_label(ui, "Speed");
            let mut rate = self.tts_rate as f32;
            let r = ui.add(egui::Slider::new(&mut rate, -5.0..=5.0).show_value(true).trailing_fill(true));
            if r.changed() {
                self.tts_rate = rate.round() as i32;
            }
            ui.add_space(6.0);
            let can = !self.tts_busy && !ov.text.trim().is_empty();
            ui.add_enabled_ui(can, |ui| {
                if primary_button(ui, "Generate voice").clicked() {
                    let vid = voices.get(self.tts_voice).map(|v| v.id.clone());
                    self.start_tts(ov.text.clone(), vid, ov.start);
                }
            });
            if !can && ov.text.trim().is_empty() {
                ui.label(small_label("Type some text on the Text tab first."));
            }
        }
        if self.tts_busy {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(small_label("Making the voice WAV..."));
            });
        }
        if !self.tts_msg.is_empty() {
            ui.add_space(4.0);
            ui.label(small_label(&truncate_name(&self.tts_msg, 150)));
        }
        ui.add_space(6.0);
        ui.label(small_label("The WAV is added on an audio track at this text start. Plain WAV file, works offline."));
    }

    fn avatar_tab(&mut self, ui: &mut Ui) {
        ui.label(small_label("AI avatar shapes. Drawn with plain code shapes, not an AI model. Click one to add it as an overlay image at the playhead."));
        ui.add_space(4.0);
        let cards: [(StickerShape, Icon, &str); 4] = [
            (StickerShape::AvatarRound, Icon::Avatar, "Round"),
            (StickerShape::AvatarCat, Icon::Smile, "Cat"),
            (StickerShape::AvatarBot, Icon::Robot, "Bot"),
            (StickerShape::AvatarStar, Icon::Star, "Star"),
        ];
        let gap = 8.0f32;
        let avail = ui.available_width();
        let cw = ((avail - gap) / 2.0).floor();
        let mut add: Option<StickerShape> = None;
        for row in cards.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (shape, icon, name) in row {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(cw, 86.0), Sense::click());
                    let p = ui.painter_at(rect);
                    rr_fill(&p, rect, 8.0, if resp.hovered() { shade(36, 36, 38) } else { shade(23, 23, 25) });
                    rr_stroke(
                        &p,
                        rect,
                        8.0,
                        Stroke::new(1.0_f32, if resp.hovered() { shade(96, 96, 98) } else { border_soft() }),
                    );
                    let c = Pos2::new(rect.center().x, rect.top() + 32.0);
                    p.circle_stroke(c, 19.0, Stroke::new(1.2_f32, shade(60, 60, 62)));
                    draw_icon(&p, c, *icon, 22.0, text());
                    p.text(
                        Pos2::new(rect.center().x, rect.bottom() - 18.0),
                        Align2::CENTER_CENTER,
                        *name,
                        FontId::new(11.0, egui::FontFamily::Proportional),
                        text_2(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        add = Some(*shape);
                    }
                }
            });
            ui.add_space(gap);
        }
        if let Some(shape) = add {
            self.add_sticker_overlay(shape);
        }
        ui.add_space(4.0);
        ui.label(small_label("Drag the avatar on the preview to move it. It is saved in the project and appears in the exported MP4."));
    }

    // ------------------------------------------------------------------
    // Sticker overlay inspector
    // ------------------------------------------------------------------

    fn sticker_inspector(&mut self, ui: &mut Ui, oid: u64) {
        let Some(ov) = self.project.overlay(oid).cloned() else {
            return;
        };
        // 0.3.3: stickers animate like text clips (In | Out | Loop presets).
        if self.inspector_tab == InspectorTab::Animation {
            self.overlay_animation_tab(ui, oid);
            return;
        }
        let name = if ov.sticker != 0 {
            format!("{} sticker", dogcut_core::stickers::sticker_name(ov.sticker))
        } else {
            match ov.shape {
                StickerShape::Square => "Square sticker".to_string(),
                StickerShape::Circle => "Circle sticker".to_string(),
                StickerShape::Triangle => "Triangle sticker".to_string(),
                StickerShape::Star => "Star sticker".to_string(),
                StickerShape::AvatarRound => "Round avatar (code drawn)".to_string(),
                StickerShape::AvatarCat => "Cat avatar (code drawn)".to_string(),
                StickerShape::AvatarBot => "Robot avatar (code drawn)".to_string(),
                StickerShape::AvatarStar => "Star avatar (code drawn)".to_string(),
            }
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
            draw_icon(ui.painter(), r.center(), Icon::Stickers, 18.0, text());
            ui.label(egui::RichText::new(truncate_name(&name, 22)).size(13.0).strong().color(text()));
        });
        ui.add_space(4.0);
        section_label(ui, "Transform");
        self.slider_field(ui, "Size", ov.size * 100.0, 4.0..=80.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.size = (v / 100.0).clamp(0.04, 0.8)));
        self.slider_field(ui, "Position X", ov.x * 100.0, 0.0..=100.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.x = v / 100.0));
        self.slider_field(ui, "Position Y", ov.y * 100.0, 0.0..=100.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.y = v / 100.0));
        self.slider_field(ui, "Rotation", ov.rotation, -180.0..=180.0, "{:.0}", |s, v| s.edit_overlay(oid, false, |o| o.rotation = v));
        self.slider_field(ui, "Opacity", ov.opacity * 100.0, 0.0..=100.0, "{:.0}%", |s, v| s.edit_overlay(oid, false, |o| o.opacity = v / 100.0));
        let auto_scale = self.uniform_scale;
        let mut _unused = auto_scale;
        if ov.sticker != 0 {
            ui.add_space(4.0);
            section_label(ui, "Tint");
            let palette: [(&str, [u8; 3]); 9] = [
                ("None", [255, 255, 255]), ("White", [250, 250, 250]), ("Red", [236, 62, 74]),
                ("Orange", [255, 150, 40]), ("Yellow", [255, 214, 64]), ("Green", [70, 200, 110]),
                ("Blue", [70, 150, 255]), ("Purple", [150, 100, 240]), ("Pink", [255, 112, 150]),
            ];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (n, col) in palette {
                    let none = n == "None";
                    let active = if none { ov.tint_amount < 0.01 } else { ov.tint_amount >= 0.01 && ov.tint == col };
                    let (rect, r) = ui.allocate_exact_size(Vec2::new(24.0, 20.0), Sense::click());
                    let p = ui.painter_at(rect);
                    if none {
                        rr_fill(&p, rect, 4.0, shade(44, 44, 46));
                        p.line_segment([rect.left_top() + Vec2::new(5.0, 15.0), rect.right_bottom() - Vec2::new(5.0, 5.0)], Stroke::new(1.5_f32, Color32::from_rgb(200, 90, 90)));
                    } else {
                        rr_fill(&p, rect, 4.0, Color32::from_rgb(col[0], col[1], col[2]));
                    }
                    rr_stroke(&p, rect, 4.0, Stroke::new(if active { 2.0 } else { 1.0_f32 }, if active { bright() } else { shade(70, 70, 72) }));
                    if r.clicked() {
                        self.edit_overlay(oid, true, |o| {
                            o.tint = col;
                            o.tint_amount = if none { 0.0 } else { 0.85 };
                        });
                    }
                    r.on_hover_text(n);
                }
            });
            self.slider_field(ui, "Tint amount", ov.tint_amount * 100.0, 0.0..=100.0, "{:.0}%", |s, v| s.edit_overlay(oid, false, |o| o.tint_amount = v / 100.0));
        } else {
            self.color_picker_block(ui, oid, ov.color, ColorField::Fill);
        }
        ui.add_space(6.0);
        self.overlay_keyframes_ui(ui, oid, &ov);
        ui.add_space(6.0);
        if ghost_button(ui, "Delete overlay", false).clicked() {
            self.remove_overlay(oid);
        }
    }

    // ------------------------------------------------------------------
    // Clip inspector (video / audio)
    // ------------------------------------------------------------------

    fn clip_inspector(&mut self, ui: &mut Ui, cid: u64) {
        let Some(clip) = self.project.clip(cid).cloned() else {
            self.selected_clip = None;
            return;
        };
        let asset = self.project.asset(clip.asset_id).cloned();
        ui.label(egui::RichText::new(truncate_name(&asset.as_ref().map(|a| a.name.clone()).unwrap_or_default(), 30)).size(12.5).color(text()));
        ui.label(
            small_label(&format!(
                "Starts {}  ·  Length {}  ·  Source in {}",
                format_time(clip.start),
                format_time(clip.duration),
                format_time(clip.in_point)
            )),
        );
        ui.add_space(2.0);

        // Icon-only clip tools: Fit, Fill, Reverse, Freeze, Speed.
        if asset.as_ref().map(|a| a.kind == dogcut_core::model::TrackKind::Video).unwrap_or(false) {
            let is_img = asset.as_ref().map(|a| a.is_image).unwrap_or(false);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                if icon_button(ui, Icon::FitClip, Vec2::new(34.0, 27.0), clip.fit, "Fit: show the whole picture").clicked() {
                    self.set_clip_fit(cid, true);
                }
                if icon_button(ui, Icon::FillClip, Vec2::new(34.0, 27.0), !clip.fit, "Fill: fill the frame and crop").clicked() {
                    self.set_clip_fit(cid, false);
                }
                if !is_img {
                    if icon_button(ui, Icon::Reverse, Vec2::new(34.0, 27.0), clip.reverse, "Reverse clip").clicked() {
                        self.toggle_clip_reverse(cid);
                    }
                    if icon_button(ui, Icon::Freeze, Vec2::new(34.0, 27.0), false, "Freeze frame at playhead").clicked() {
                        self.freeze_frame();
                    }
                }
                if icon_button(ui, Icon::Speed, Vec2::new(34.0, 27.0), self.inspector_tab == InspectorTab::Speed, "Speed").clicked() {
                    self.inspector_tab = InspectorTab::Speed;
                }
                if icon_button(ui, Icon::Crop, Vec2::new(34.0, 27.0), self.crop_mode, "Crop").clicked() {
                    self.toggle_crop_mode();
                }
                if icon_button(ui, Icon::RotateLeft, Vec2::new(34.0, 27.0), false, "Rotate 90 left").clicked() {
                    self.rotate_clip90(cid, false);
                }
                if icon_button(ui, Icon::RotateRight, Vec2::new(34.0, 27.0), false, "Rotate 90 right").clicked() {
                    self.rotate_clip90(cid, true);
                }
                if icon_button(ui, Icon::FlipH, Vec2::new(34.0, 27.0), clip.flip_h, "Flip horizontal").clicked() {
                    self.flip_clip(cid, true);
                }
                if icon_button(ui, Icon::FlipV, Vec2::new(34.0, 27.0), clip.flip_v, "Flip vertical").clicked() {
                    self.flip_clip(cid, false);
                }
                if icon_button(ui, Icon::Reset, Vec2::new(34.0, 27.0), false, "Reset crop, rotate and flip").clicked() {
                    self.reset_clip_xform(cid);
                }
            });
            ui.add_space(4.0);
        }

        match self.inspector_tab {
            InspectorTab::Video => {
                let sub = self.video_sub.min(3);
                if let Some(v) = text_sub_tabs(ui, sub, &["Basic", "Remove colour", "Mask", "Retouch"]) {
                    self.video_sub = v;
                }
                ui.add_space(5.0);
                match sub {
                    0 => self.video_basic_ui(ui, cid, &clip),
                    1 => self.video_remove_bg_ui(ui, cid, &clip),
                    2 => self.video_mask_ui(ui, cid, &clip),
                    _ => self.soon_panel(
                        ui,
                        Icon::Ai,
                        "Retouch needs AI",
                        "Not available offline",
                        "DogCut uses plain math only. Remove BG and the Adjust tab cover clean edges, skin tone and softness without any model.",
                    ),
                }
            }
            InspectorTab::Audio => {
                let has_audio = asset.as_ref().map(|a| a.has_audio).unwrap_or(false);
                if !has_audio {
                    ui.label(small_label("This file has no audio stream."));
                } else {
                    self.audio_tab_ui(ui, cid, &clip);
                }
            }
            InspectorTab::Speed => {
                self.speed_tab_ui(ui, cid, &clip);
            }
            InspectorTab::Animation => {
                let mut vals = AnimVals {
                    a_in: clip.anim_in,
                    a_out: clip.anim_out,
                    a_loop: clip.anim_loop,
                    d_in: clip.anim_dur_in,
                    d_out: clip.anim_dur_out,
                    d_loop: clip.anim_dur_loop,
                    e_in: clip.anim_ease_in,
                    e_out: clip.anim_ease_out,
                    e_loop: clip.anim_ease_loop,
                };
                let sub = self.anim_sub.min(3);
                ui.label(small_label("Hover a tile to preview it. Click to apply."));
                ui.add_space(2.0);
                let (changed, clicked) = self.anim_panel(ui, true, sub, &mut vals, clip.duration as f32);
                if changed {
                    if clicked {
                        self.push_undo();
                    }
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.anim_in = vals.a_in;
                        c.anim_out = vals.a_out;
                        c.anim_loop = vals.a_loop;
                        c.anim_dur_in = vals.d_in.clamp(0.1, 3.0);
                        c.anim_dur_out = vals.d_out.clamp(0.1, 3.0);
                        c.anim_dur_loop = vals.d_loop.clamp(0.1, 3.0);
                        c.anim_ease_in = vals.e_in;
                        c.anim_ease_out = vals.e_out;
                        c.anim_ease_loop = vals.e_loop;
                    }
                    self.after_clip_live_edit();
                }
                ui.add_space(8.0);
                divider(ui);
                ui.add_space(6.0);
                self.clip_fade_ui(ui, cid, &clip);
            }
            InspectorTab::Adjust => {
                self.adjust_tab_ui(ui, cid, &clip);
            }
            InspectorTab::Keyframe => {
                self.clip_keyframe_ui(ui, cid, &clip);
            }
            InspectorTab::Ai => {
                self.soon_panel(
                    ui,
                    Icon::Ai,
                    "AI tools",
                    "Coming next",
                    "DogCut has no AI models today. Every tool uses plain local math. Smart cut and auto captions are planned for a later round.",
                );
            }
            _ => {}
        }

        ui.add_space(10.0);
        divider(ui);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Split at playhead", false).clicked() {
                self.timed("Split", |s| s.split_selected());
            }
            if ghost_button(ui, "Delete clip", false).clicked() {
                self.timed("Delete clip", |s| s.delete_selected());
            }
        });
    }

    // ------------------------------------------------------------------
    // Details (nothing selected)
    // ------------------------------------------------------------------

    fn detail_row(ui: &mut Ui, label: &str, value: &str) {
        ui.horizontal(|ui| {
            ui.label(small_label(label));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(egui::RichText::new(value).size(11.5).color(text_2()));
            });
        });
    }

    fn inspector_details(&mut self, ui: &mut Ui) {
        if self.renaming {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.name_buf)
                    .hint_text("Project name")
                    .desired_width(ui.available_width()),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.apply_rename();
            }
            ui.horizontal(|ui| {
                if primary_button(ui, "Save name").clicked() {
                    self.apply_rename();
                }
                if ghost_button(ui, "Cancel", false).clicked() {
                    self.renaming = false;
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(small_label("Name"));
                    ui.label(egui::RichText::new(truncate_name(&self.project.name, 30)).size(13.5).color(text()));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if chip_button(ui, "Rename", false).clicked() {
                        self.name_buf = self.project.name.clone();
                        self.renaming = true;
                    }
                });
            });
        }
        ui.add_space(6.0);

        let path_text = self
            .project_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "Not saved yet".into());
        ui.label(small_label("Path"));
        ui.add(egui::Label::new(egui::RichText::new(truncate_name(&path_text, 40)).size(11.0).color(text_2())).wrap());
        ui.add_space(6.0);
        divider(ui);
        ui.add_space(4.0);

        Self::detail_row(ui, "Imported media", &self.project.assets.len().to_string());
        let text_count = self.project.overlays.iter().filter(|o| o.kind != OverlayKind::Sticker).count();
        let sticker_count = self.project.overlays.iter().filter(|o| o.kind == OverlayKind::Sticker).count();
        Self::detail_row(ui, "Text and captions", &text_count.to_string());
        Self::detail_row(ui, "Stickers and avatars", &sticker_count.to_string());
        divider(ui);
        ui.add_space(4.0);
        Self::detail_row(ui, "Resolution", &format!("{} x {}", self.project.width, self.project.height));
        ui.add_space(4.0);
        ui.label(small_label("Canvas / Background (behind Fit bars)"));
        let mut new_mode: Option<u8> = None;
        let mut new_color: Option<[u8; 3]> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (m, label) in [(0u8, "Blur"), (1, "Colour"), (2, "Black")] {
                if chip_button(ui, label, self.project.bg_mode == m).clicked() {
                    new_mode = Some(m);
                }
            }
        });
        let swatches: [[u8; 3]; 10] = [
            [255, 255, 255],
            [0, 0, 0],
            [24, 24, 28],
            [239, 68, 68],
            [249, 115, 22],
            [250, 204, 21],
            [34, 197, 94],
            [59, 130, 246],
            [168, 85, 247],
            [236, 72, 153],
        ];
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for c in swatches {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                let p = ui.painter_at(rect);
                rr_fill(&p, rect, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                let active = self.project.bg_mode == 1 && self.project.bg_color == c;
                rr_stroke(
                    &p,
                    rect,
                    4.0,
                    Stroke::new(if active { 2.0_f32 } else { 1.0_f32 }, if active { bright() } else { border() }),
                );
                if resp.clicked() {
                    new_color = Some(c);
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
            }
        });
        if let Some(m) = new_mode {
            self.push_undo();
            self.project.bg_mode = m;
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
        if let Some(c) = new_color {
            self.push_undo();
            self.project.bg_mode = 1;
            self.project.bg_color = c;
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
        Self::detail_row(ui, "Frame rate", &format!("{} fps", self.project.fps));
        Self::detail_row(ui, "Duration", &format_time(self.total_duration()));
        ui.add_space(4.0);
        divider(ui);
        ui.add_space(4.0);
        Self::detail_row(ui, "Preview", "720p, source fps up to 30");
        Self::detail_row(ui, "Export quality", "H.264 CRF 16, AAC 192k");
        ui.add_space(6.0);
        ui.label(small_label("Select a clip or a text on the timeline to edit it here. Export keeps the source resolution and frame rate. No watermark is ever added."));

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Save project", false).clicked() {
                self.timed("Save project", |s| s.save_project(false));
            }
            if ghost_button(ui, "Back to home", false).clicked() {
                self.timed("Back to menu", |s| s.back_to_home());
            }
        });
    }

    fn apply_rename(&mut self) {
        let new_name = self.name_buf.trim().to_string();
        if new_name.is_empty() {
            self.renaming = false;
            return;
        }
        let old_path = self.project_path.clone();
        self.push_undo();
        self.project.name = new_name.clone();
        self.renaming = false;
        let _ = std::fs::create_dir_all(&self.projects_dir);
        let new_path = self.projects_dir.join(format!("{}.dogcut", sanitize_name(&new_name)));
        if let Some(old) = &old_path {
            if old.starts_with(&self.projects_dir) && old != &new_path {
                let _ = std::fs::remove_file(old);
            }
        }
        self.project_path = Some(new_path.clone());
        let _ = self.project.save(&new_path);
        self.dirty = false;
        self.status = format!("Renamed to {new_name}");
        self.refresh_projects();
    }
}

// ----------------------------------------------------------------------
// Small custom widgets
// ----------------------------------------------------------------------

fn segment_label(ui: &mut Ui, label: &str, active: bool, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let p = ui.painter_at(rect);
    let fill = if active {
        shade(228, 228, 228)
    } else if resp.hovered() {
        hover()
    } else {
        raised()
    };
    rr_fill(&p, rect, 5.0, fill);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(11.5, egui::FontFamily::Proportional),
        if active { on_primary() } else { text_2() },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn diamond_button(ui: &mut Ui, id_salt: impl std::hash::Hash, at_playhead: bool, any: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
    let p = ui.painter_at(rect);
    if resp.hovered() {
        rr_fill(&p, rect, 4.0, hover());
    }
    let col = if at_playhead {
        bright()
    } else if any {
        text()
    } else {
        text_2()
    };
    draw_icon(
        &p,
        rect.center(),
        if at_playhead { Icon::DiamondFilled } else { Icon::Diamond },
        15.0,
        col,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let _ = id_salt;
    resp.on_hover_text("Keyframe at playhead").clicked()
}

fn toggle_switch(ui: &mut Ui, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
    let p = ui.painter_at(rect);
    rr_fill(
        &p,
        rect,
        9.0,
        if on {
            shade(228, 228, 228)
        } else {
            shade(58, 58, 60)
        },
    );
    let cx = if on { rect.right() - 9.0 } else { rect.left() + 9.0 };
    p.circle_filled(
        Pos2::new(cx, rect.center().y),
        6.5,
        if on { on_primary() } else { shade(176, 176, 176) },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn check_row(ui: &mut Ui, label: &str, checked: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    let p = ui.painter_at(rect);
    let bx = Rect::from_center_size(Pos2::new(rect.left() + 9.0, rect.center().y), Vec2::splat(15.0));
    rr_fill(
        &p,
        bx,
        3.5,
        if checked {
            shade(230, 230, 230)
        } else if resp.hovered() {
            shade(44, 44, 46)
        } else {
            shade(30, 30, 32)
        },
    );
    rr_stroke(
        &p,
        bx,
        3.5,
        Stroke::new(1.0_f32, if checked { text() } else { shade(92, 92, 94) }),
    );
    if checked {
        draw_icon(&p, bx.center(), Icon::Check, 11.0, on_primary());
    }
    p.text(
        Pos2::new(bx.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(11.5, egui::FontFamily::Proportional),
        if resp.hovered() { bright() } else { text() },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn font_row(ui: &mut Ui, name: &str, family: Option<&str>, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter_at(rect);
    if selected {
        rr_fill(&p, rect, 4.0, shade(44, 44, 46));
    } else if resp.hovered() {
        rr_fill(&p, rect, 4.0, hover());
    }
    let preview_font = match family {
        Some(fam) => FontId::new(14.0, egui::FontFamily::Name(fam.to_string().into())),
        None => FontId::new(13.5, egui::FontFamily::Proportional),
    };
    p.text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Aa",
        preview_font,
        if selected { bright() } else { text() },
    );
    p.text(
        Pos2::new(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::new(11.5, egui::FontFamily::Proportional),
        if selected { bright() } else { text_2() },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn draw_style_tile(
    p: &egui::Painter,
    rect: Rect,
    tex: &egui::TextureHandle,
    _preset: &art::StylePreset,
    selected: bool,
    hovered: bool,
) {
    // CapCut keeps the preset tiles dark so white, neon and outlined looks
    // read clearly in every app theme.
    let bg = if selected {
        Color32::from_rgb(36, 36, 40)
    } else if hovered {
        Color32::from_rgb(32, 32, 36)
    } else {
        Color32::from_rgb(24, 24, 27)
    };
    rr_fill(p, rect, 8.0, bg);
    let img_rect = rect.shrink(2.0);
    rr_image(
        p,
        tex.id(),
        img_rect,
        6.0,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    let border = if selected {
        bright()
    } else if hovered {
        Color32::from_rgb(118, 118, 124)
    } else {
        Color32::from_rgb(52, 52, 58)
    };
    rr_stroke(
        p,
        rect,
        8.0,
        Stroke::new(if selected { 2.0 } else if hovered { 1.4 } else { 1.0_f32 }, border),
    );
}

fn draw_bubble_tile(p: &egui::Painter, rect: Rect, id: u32, selected: bool, hovered: bool) {
    rr_fill(p, rect, 6.0, shade(30, 30, 32));
    let border = if selected {
        bright()
    } else if hovered {
        shade(96, 96, 98)
    } else {
        shade(48, 48, 50)
    };
    rr_stroke(p, rect, 6.0, Stroke::new(if selected { 1.6 } else { 1.0_f32 }, border));
    let c = rect.center();
    let w = rect.width() * 0.62;
    let h = rect.height() * 0.42;
    if id == 0 {
        p.text(c, Align2::CENTER_CENTER, "Aa", FontId::new(14.0, egui::FontFamily::Proportional), text_2());
        return;
    }
    let b = art::BUBBLES[(id - 1) as usize];
    let fill = if b.bg_opacity > 0.01 {
        Some(Color32::from_rgba_unmultiplied(b.bg_color[0], b.bg_color[1], b.bg_color[2], (b.bg_opacity * 255.0) as u8))
    } else {
        None
    };
    let stroke_col = Color32::from_rgb(b.stroke_color[0], b.stroke_color[1], b.stroke_color[2]);
    let st = Stroke::new(1.5_f32, stroke_col);
    let text_col = Color32::from_rgb(b.fill[0], b.fill[1], b.fill[2]);
    let box_r = Rect::from_center_size(c, Vec2::new(w, h));
    match b.shape {
        3 => {
            // cloud
            for (dx, dy, r) in [(-w * 0.28, 0.0, h * 0.42), (0.0, -h * 0.22, h * 0.46), (w * 0.26, 0.0, h * 0.42)] {
                let cc = Pos2::new(c.x + dx, c.y + dy);
                if let Some(f) = fill {
                    p.circle_filled(cc, r, f);
                }
                p.circle_stroke(cc, r, st);
            }
        }
        4 => {
            let r = box_r.expand2(Vec2::new(w * 0.06, h * 0.10));
            if let Some(f) = fill {
                rr_fill(p, r, r.height() * 0.48, f);
            }
            rr_stroke(p, r, r.height() * 0.48, st);
            let tail = vec![
                Pos2::new(c.x - w * 0.32, r.bottom() - 1.0),
                Pos2::new(c.x - w * 0.42, r.bottom() + h * 0.32),
                Pos2::new(c.x - w * 0.10, r.bottom() - 1.0),
            ];
            if let Some(f) = fill {
                p.add(egui::Shape::convex_polygon(tail.clone(), f, Stroke::NONE));
            }
            p.add(egui::Shape::convex_polygon(tail, stroke_col, Stroke::NONE));
        }
        5 => {
            let pts: Vec<Pos2> = (0..24)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 24.0;
                    let k = if i % 2 == 0 { 1.0 } else { 0.74 };
                    Pos2::new(c.x + a.cos() * w * 0.60 * k, c.y + a.sin() * h * 0.68 * k)
                })
                .collect();
            if let Some(f) = fill {
                p.add(egui::Shape::convex_polygon(pts.clone(), f, Stroke::NONE));
            }
            for i in 0..pts.len() {
                p.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
        }
        6 => {
            if let Some(f) = fill {
                rr_fill(p, box_r, 4.0, f);
            }
            for i in 0..10 {
                let a = i as f32 * std::f32::consts::TAU / 10.0;
                p.circle_stroke(Pos2::new(c.x + a.cos() * w * 0.48, c.y + a.sin() * h * 0.36), 3.5, st);
            }
        }
        7 => {
            let pts = vec![
                Pos2::new(c.x - w * 0.62, c.y),
                Pos2::new(c.x - w * 0.46, c.y - h * 0.42),
                Pos2::new(c.x + w * 0.46, c.y - h * 0.42),
                Pos2::new(c.x + w * 0.62, c.y),
                Pos2::new(c.x + w * 0.46, c.y + h * 0.42),
                Pos2::new(c.x - w * 0.46, c.y + h * 0.42),
            ];
            if let Some(f) = fill {
                p.add(egui::Shape::convex_polygon(pts.clone(), f, Stroke::NONE));
            }
            for i in 0..pts.len() {
                p.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
        }
        8 | 14 => {
            let pts = vec![
                Pos2::new(c.x - w * 0.54, c.y - h * 0.4),
                Pos2::new(c.x + w * 0.36, c.y - h * 0.4),
                Pos2::new(c.x + w * 0.60, c.y),
                Pos2::new(c.x + w * 0.36, c.y + h * 0.4),
                Pos2::new(c.x - w * 0.54, c.y + h * 0.4),
                Pos2::new(c.x - w * 0.36, c.y),
            ];
            if let Some(f) = fill {
                p.add(egui::Shape::convex_polygon(pts.clone(), f, Stroke::NONE));
            }
            for i in 0..pts.len() {
                p.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
        }
        9 => {
            let r = Rect::from_center_size(c, Vec2::new(w * 1.20, h * 0.72));
            if let Some(f) = fill {
                rr_fill(p, r, 2.0, f);
            }
            rr_stroke(p, r, 2.0, st);
        }
        13 => {
            let r = Rect::from_center_size(c, Vec2::new(w * 1.14, h * 0.62));
            if let Some(f) = fill {
                rr_fill(p, r, 1.5, f);
            }
            rr_stroke(p, r, 1.5, st);
            for dx in [-0.42f32, 0.42] {
                p.line_segment(
                    [Pos2::new(c.x + w * dx, r.top()), Pos2::new(c.x + w * dx, r.bottom())],
                    Stroke::new(1.0_f32, Color32::from_rgb(120, 110, 90)),
                );
            }
        }
        10 => {
            let r = Rect::from_center_size(c, Vec2::new(w, h));
            rr_stroke(p, r, 3.0, Stroke::new(2.0_f32, Color32::from_rgb(110, 255, 170)));
            rr_fill(p, r.shrink(1.0), 3.0, Color32::from_rgba_unmultiplied(16, 18, 20, 200));
        }
        11 => {
            let r = Rect::from_center_size(c, Vec2::new(w, h));
            rr_stroke(p, r, 2.0, Stroke::new(1.6_f32, stroke_col));
        }
        _ => {
            if let Some(f) = fill {
                rr_fill(p, box_r, (h * 0.35).min(12.0), f);
            }
            if b.stroke {
                rr_stroke(p, box_r, (h * 0.35).min(12.0), st);
            }
        }
    }
    p.text(c, Align2::CENTER_CENTER, "Aa", FontId::new(12.0, egui::FontFamily::Proportional), text_col);
}

fn draw_effect_tile(p: &egui::Painter, rect: Rect, id: u32, selected: bool, hovered: bool) {
    rr_fill(p, rect, 6.0, shade(30, 30, 32));
    let border = if selected {
        bright()
    } else if hovered {
        shade(96, 96, 98)
    } else {
        shade(48, 48, 50)
    };
    rr_stroke(p, rect, 6.0, Stroke::new(if selected { 1.6 } else { 1.0_f32 }, border));
    let c = rect.center();
    let font = FontId::new(14.0, egui::FontFamily::Proportional);
    let t = |dx: f32, dy: f32, col: Color32| {
        p.text(c + Vec2::new(dx, dy), Align2::CENTER_CENTER, "Aa", font.clone(), col);
    };
    match id {
        0 => t(0.0, 0.0, text_2()),
        1 => {
            // Neon
            let g = Color32::from_rgba_unmultiplied(255, 90, 220, 80);
            for (dx, dy) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0), (0.0, -3.0), (0.0, 3.0)] {
                t(dx, dy, g);
            }
            t(0.0, 0.0, Color32::from_rgb(255, 190, 245));
        }
        2 => {
            t(0.0, -4.0, Color32::from_rgb(255, 255, 255));
            t(0.0, 4.0, Color32::from_rgb(110, 170, 255));
        }
        3 => {
            t(-1.5, 1.5, Color32::from_rgba_unmultiplied(255, 110, 20, 120));
            t(0.0, -3.0, Color32::from_rgb(255, 230, 90));
            t(0.0, 3.0, Color32::from_rgb(220, 50, 10));
        }
        4 => {
            t(-2.0, 0.0, Color32::from_rgb(255, 50, 70));
            t(2.0, 0.0, Color32::from_rgb(40, 230, 255));
            t(0.0, 0.0, bright());
        }
        5 => {
            // Pixel blocks
            for (dx, dy) in [(-10.0, -8.0), (0.0, -8.0), (10.0, -8.0), (-10.0, 4.0), (0.0, 4.0), (10.0, 4.0)] {
                let r = Rect::from_center_size(c + Vec2::new(dx, dy), Vec2::new(8.0, 9.0));
                rr_fill(p, r, 1.0, if dx <= 0.0 { shade(235, 235, 235) } else { shade(160, 160, 160) });
            }
        }
        6 => {
            for i in (1..=4).rev() {
                let off = i as f32 * 1.4;
                t(off, off, shade(70, 70, 74));
            }
            t(0.0, 0.0, shade(240, 240, 240));
        }
        7 => {
            t(2.5, 2.5, Color32::from_black_alpha(210));
            t(2.5, 2.5, Color32::from_rgba_unmultiplied(0, 0, 0, 150));
            t(0.0, 0.0, bright());
        }
        8 => {
            let w = shade(240, 240, 240);
            for (dx, dy) in [(-1.3, 0.0), (1.3, 0.0), (0.0, -1.3), (0.0, 1.3)] {
                t(dx, dy, w);
            }
        }
        9 => {
            t(0.0, -4.0, bright());
            p.text(c + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, "Aa", FontId::new(11.0, egui::FontFamily::Proportional), Color32::from_rgba_unmultiplied(220, 220, 220, 90));
        }
        10 => {
            t(0.0, 0.0, Color32::from_rgb(255, 96, 96));
            for (dx, dy) in [(-3.0, -3.0), (3.0, -2.0), (-1.0, 3.0), (2.0, 3.0)] {
                p.circle_filled(c + Vec2::new(dx, dy), 0.9, shade(30, 30, 32));
            }
        }
        11 => {
            t(0.0, 0.0, shade(215, 215, 215));
            for i in 0..9 {
                let x = -12.0 + i as f32 * 3.0;
                let y = if i % 2 == 0 { 4.0 } else { -5.0 };
                p.circle_filled(c + Vec2::new(x, y), 0.8, shade(40, 40, 42));
            }
        }
        12 => {
            t(0.0, -5.0, Color32::from_rgb(255, 255, 255));
            t(0.0, 0.0, Color32::from_rgb(140, 150, 170));
            t(0.0, 5.0, Color32::from_rgb(220, 228, 240));
        }
        13 => {
            t(-2.0, 2.0, Color32::from_rgb(255, 130, 50));
            t(2.0, -2.0, Color32::from_rgb(40, 210, 200));
            t(0.0, 0.0, Color32::from_rgb(250, 238, 200));
        }
        14 => {
            t(-2.0, 1.0, Color32::from_rgb(150, 210, 255));
            t(2.0, 0.0, Color32::from_rgb(120, 180, 240));
            t(0.0, -1.0, Color32::from_rgb(230, 245, 255));
        }
        15 => {
            p.text(c + Vec2::new(-5.0, 0.0), Align2::CENTER_CENTER, "A", font.clone(), Color32::from_rgb(255, 90, 90));
            p.text(c + Vec2::new(5.0, 0.0), Align2::CENTER_CENTER, "a", font.clone(), Color32::from_rgb(90, 160, 255));
        }
        16 => {
            t(0.0, 0.0, shade(180, 180, 180));
            for i in 0..4 {
                let y = -7.0 + i as f32 * 4.5;
                p.line_segment(
                    [Pos2::new(c.x - 11.0, c.y + y), Pos2::new(c.x + 11.0, c.y + y)],
                    Stroke::new(1.0_f32, shade(40, 40, 42)),
                );
            }
        }
        _ => t(0.0, 0.0, text()),
    }
}


// ---------------------------------------------------------------------------
// 0.3.1 Animation panel helpers (sub-tabs, tiles, duration, easing)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct AnimVals {
    a_in: u32,
    a_out: u32,
    a_loop: u32,
    d_in: f32,
    d_out: f32,
    d_loop: f32,
    e_in: u8,
    e_out: u8,
    e_loop: u8,
}

/// Pinned In | Out | Loop [| Mix] strip drawn above the scrolling tile grid.
fn anim_sub_tabs(ui: &mut Ui, is_clip: bool, current: u8) -> Option<u8> {
    let items: &[(u8, Icon, &str)] = if is_clip {
        &[
            (0, Icon::ArrowLeft, "In"),
            (1, Icon::ArrowRight, "Out"),
            (2, Icon::Reset, "Loop"),
            (3, Icon::Sparkle, "Combo"),
        ]
    } else {
        &[
            (0, Icon::ArrowLeft, "In"),
            (1, Icon::ArrowRight, "Out"),
            (2, Icon::Reset, "Loop"),
        ]
    };
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    let p = ui.painter_at(rect);
    rr_fill(&p, rect, 8.0, shade(24, 24, 26));
    rr_stroke(&p, rect, 8.0, Stroke::new(1.0_f32, border_soft()));
    let seg_w = rect.width() / items.len() as f32;
    let mut clicked = None;
    for (i, (id, icon, label)) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + seg_w * i as f32, rect.top()),
            Vec2::new(seg_w, rect.height()),
        )
        .shrink(2.0);
        let resp = ui.interact(r, ui.id().with(("anim_sub", id)), Sense::click());
        let active = *id == current;
        if active {
            rr_fill(&p, r, 6.0, shade(228, 228, 228));
        } else if resp.hovered() {
            rr_fill(&p, r, 6.0, hover());
        }
        let col = if active {
            on_primary()
        } else if resp.hovered() {
            text()
        } else {
            text_2()
        };
        let gal = ui.painter().layout_no_wrap(
            (*label).to_owned(),
            FontId::new(11.5, egui::FontFamily::Proportional),
            col,
        );
        let total = 14.0 + 4.0 + gal.size().x;
        let x0 = r.center().x - total / 2.0;
        draw_icon(&p, Pos2::new(x0 + 7.0, r.center().y), *icon, 13.0, col);
        p.galley(Pos2::new(x0 + 18.0, r.center().y - gal.size().y / 2.0), gal, col);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            clicked = Some(*id);
        }
    }
    clicked
}

fn draw_anim_tile(
    ui: &mut Ui,
    rect: Rect,
    hovered: bool,
    selected: bool,
    tid: Option<egui::TextureId>,
    label: &str,
    max_chars: usize,
) {
    let p = ui.painter_at(rect);
    rr_fill(
        &p,
        rect,
        8.0,
        if hovered {
            shade(40, 40, 43)
        } else {
            shade(28, 28, 30)
        },
    );
    rr_stroke(
        &p,
        rect,
        8.0,
        Stroke::new(
            if selected { 2.0 } else { 1.0_f32 },
            if selected { bright() } else { border_soft() },
        ),
    );
    let img_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.top() + 5.0),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 20.0),
    );
    if let Some(tid) = tid {
        p.image(
            tid,
            img_rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            bright(),
        );
    } else {
        // None tile: circle with a slash.
        let c = img_rect.center();
        let rr = img_rect.height().min(img_rect.width()) * 0.28;
        p.circle_stroke(c, rr, Stroke::new(1.6_f32, text_2()));
        let d = rr * 0.7;
        p.line_segment(
            [Pos2::new(c.x - d, c.y + d), Pos2::new(c.x + d, c.y - d)],
            Stroke::new(1.6_f32, text_2()),
        );
    }
    let name = truncate_name(label, max_chars);
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 10.0),
        Align2::CENTER_CENTER,
        name,
        FontId::new(9.5, egui::FontFamily::Proportional),
        if selected || hovered { text() } else { text_2() },
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}

impl DogCutApp {
    fn anim_controls(&mut self, ui: &mut Ui, sub: u8, vals: &mut AnimVals, clip_dur: f32) -> bool {
        let mut changed = false;
        let (dur, ease) = match sub {
            0 => (&mut vals.d_in, &mut vals.e_in),
            1 => (&mut vals.d_out, &mut vals.e_out),
            _ => (&mut vals.d_loop, &mut vals.e_loop),
        };
        ui.horizontal(|ui| {
            ui.label(label_text(if sub == 2 { "Loop period" } else { "Duration" }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut d = *dur;
                if ui
                    .add(
                        egui::DragValue::new(&mut d)
                            .speed(0.05)
                            .range(0.1..=3.0)
                            .fixed_decimals(2)
                            .suffix(" s"),
                    )
                    .changed()
                {
                    *dur = d;
                    changed = true;
                }
            });
        });
        ui.spacing_mut().slider_width = ui.available_width();
        let mut d = *dur;
        if ui
            .add(egui::Slider::new(&mut d, 0.1..=3.0).show_value(false).trailing_fill(true))
            .changed()
        {
            *dur = d;
            changed = true;
        }
        if sub != 2 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (i, name) in dogcut_core::anim::EASE_NAMES.iter().enumerate() {
                    if chip_button(ui, name, *ease == i as u8).clicked() {
                        *ease = i as u8;
                        changed = true;
                    }
                }
            });
        }
        if sub != 2 && clip_dur > 0.0 && *dur > clip_dur + 0.05 {
            ui.label(small_label(&format!(
                "Clip is {:.1}s long, so the animation uses the clip length.",
                clip_dur
            )));
        }
        changed
    }

    fn anim_tex_for(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        kind_clip: bool,
        fx: &dogcut_core::anim::Fx,
        w: usize,
        h: usize,
    ) -> egui::TextureId {
        let px = dogcut_core::tileart::tile_image(kind_clip, fx, w, h);
        let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &px);
        if let Some(t) = self.anim_tex.get_mut(key) {
            t.set(img, egui::TextureOptions::LINEAR);
            t.id()
        } else {
            let t = ctx.load_texture(key.to_owned(), img, egui::TextureOptions::LINEAR);
            let id = t.id();
            self.anim_tex.insert(key.to_owned(), t);
            id
        }
    }

    /// Draws the duration/easing controls and the tile grid for the active
    /// sub-tab. Returns (any change, a preset tile was clicked).
    fn anim_panel(
        &mut self,
        ui: &mut Ui,
        is_clip: bool,
        sub: u8,
        vals: &mut AnimVals,
        clip_dur: f32,
    ) -> (bool, bool) {
        let changed = self.anim_controls(ui, sub, vals, clip_dur);
        let mut clicked_tile = false;
        let now = ui.input(|i| i.time) as f32;
        let cols = 3usize;
        let gap = 8.0f32;
        let avail = ui.available_width();
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(40.0);
        let th = 86.0f32;
        let pw = ((tw - 12.0).round() as usize).max(16);
        let ph = ((th - 30.0).round() as usize).max(12);
        let mut any_hover = false;

        if is_clip && sub == 3 {
            use dogcut_core::anim::{COMBOS, video_in, video_out};
            let rows = COMBOS.len().div_ceil(cols);
            for row in 0..rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in 0..cols {
                        let idx = row * cols + c;
                        if idx >= COMBOS.len() {
                            break;
                        }
                        let (name, ii, oi) = COMBOS[idx];
                        let sel = vals.a_in == ii as u32 + 1 && vals.a_out == oi as u32 + 1;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, th), Sense::click());
                        let hovered = resp.hovered();
                        any_hover |= hovered;
                        let fx = if hovered {
                            dogcut_core::tileart::tile_combo_fx(&video_in()[ii], &video_out()[oi], now)
                        } else {
                            dogcut_core::anim::Fx::IDENTITY
                        };
                        let key = if hovered {
                            "anim_hover".to_owned()
                        } else {
                            format!("anim_combo_{idx}")
                        };
                        let tid = self.anim_tex_for(ui.ctx(), &key, true, &fx, pw, ph);
                        draw_anim_tile(ui, rect, hovered, sel, Some(tid), name, 17);
                        if resp.clicked() {
                            vals.a_in = ii as u32 + 1;
                            vals.a_out = oi as u32 + 1;
                            vals.d_in = 0.8;
                            vals.d_out = 0.8;
                            vals.e_in = 0;
                            vals.e_out = 0;
                            clicked_tile = true;
                        }
                    }
                });
            }
            if any_hover {
                ui.ctx().request_repaint();
            }
            return (changed || clicked_tile, clicked_tile);
        }

        use dogcut_core::anim::{text_in, text_loop, text_out, video_in, video_loop, video_out};
        let list: &'static [dogcut_core::anim::FxDef; 24] = match (is_clip, sub) {
            (true, 0) => video_in(),
            (true, 1) => video_out(),
            (true, _) => video_loop(),
            (false, 0) => text_in(),
            (false, 1) => text_out(),
            (false, _) => text_loop(),
        };
        let cur = match sub {
            0 => vals.a_in,
            1 => vals.a_out,
            _ => vals.a_loop,
        };
        let mut new_cur: Option<u32> = None;
        let rows = 25_usize.div_ceil(cols);
        let kind_tag = if is_clip { "v" } else { "t" };
        for row in 0..rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for c in 0..cols {
                    let id = (row * cols + c) as u32;
                    if id > 24 {
                        break;
                    }
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, th), Sense::click());
                    let hovered = resp.hovered();
                    any_hover |= hovered;
                    let sel = cur == id;
                    let (tid, name): (Option<egui::TextureId>, &str) = if id == 0 {
                        (None, "None")
                    } else {
                        let def = &list[(id - 1) as usize];
                        let fx = if hovered {
                            dogcut_core::tileart::tile_fx(def, sub, now)
                        } else {
                            dogcut_core::anim::Fx::IDENTITY
                        };
                        let key = if hovered {
                            "anim_hover".to_owned()
                        } else {
                            format!("anim_{kind_tag}_{sub}_{id}")
                        };
                        let tid = self.anim_tex_for(ui.ctx(), &key, is_clip, &fx, pw, ph);
                        (Some(tid), def.name)
                    };
                    draw_anim_tile(ui, rect, hovered, sel, tid, name, 15);
                    if resp.clicked() {
                        new_cur = Some(id);
                    }
                }
            });
        }
        if let Some(id) = new_cur {
            match sub {
                0 => vals.a_in = id,
                1 => vals.a_out = id,
                _ => vals.a_loop = id,
            }
            clicked_tile = true;
        }
        if any_hover {
            ui.ctx().request_repaint();
        }
        (changed || clicked_tile, clicked_tile)
    }

    fn clip_fade_ui(&mut self, ui: &mut Ui, cid: u64, clip: &dogcut_core::model::Clip) {
        let max_fade = ((clip.duration * 0.45) as f32).max(0.05);
        section_label(ui, "Fade");
        if let Some(v) = self.slider_row(ui, "Fade in", clip.fade_in.min(max_fade), 0.0..=max_fade, |v| format!("{v:.2}s")) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.fade_in = v;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.slider_row(ui, "Fade out", clip.fade_out.min(max_fade), 0.0..=max_fade, |v| format!("{v:.2}s")) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.fade_out = v;
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Fade in 0.5s", false).clicked() {
                let d = 0.5f32.min(max_fade);
                self.edit_clip(cid, |c| c.fade_in = d);
            }
            if chip_button(ui, "Fade out 0.5s", false).clicked() {
                let d = 0.5f32.min(max_fade);
                self.edit_clip(cid, |c| c.fade_out = d);
            }
            if chip_button(ui, "Clear fades", false).clicked() {
                self.edit_clip(cid, |c| {
                    c.fade_in = 0.0;
                    c.fade_out = 0.0;
                });
            }
        });
        ui.add_space(4.0);
        ui.label(small_label("Fade in and fade out go to black. Drag the white dots on the clip ends too. Preview and export use the same fade."));
    }
    // ------------------------------------------------------------------
    // 0.3.2 Video, Speed, Audio and Adjust panels
    // ------------------------------------------------------------------

    fn video_basic_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        section_label(ui, "Transform");
        if let Some(v) = self.num_slider_row(ui, "Scale", clip.scale * 100.0, 20.0..=400.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.scale = (v / 100.0).clamp(0.2, 4.0);
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Position X", clip.pos_x * 100.0, -50.0..=50.0, 0.5, 1, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.pos_x = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Position Y", clip.pos_y * 100.0, -50.0..=50.0, 0.5, 1, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.pos_y = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Rotation", clip.rotation, -180.0..=180.0, 1.0, 0, "°") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.rotation = v;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Opacity", clip.opacity * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.opacity = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        section_label(ui, "Stabilize and sharpen");
        if let Some(v) = self.num_slider_row(ui, "Stabilize", clip.stabilize * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.stabilize = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Sharpen", clip.sharpen * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.sharpen = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        section_label(ui, "Blend");
        ui.horizontal(|ui| {
            for (id, name) in [(0u8, "Normal"), (1, "Screen"), (2, "Multiply")] {
                if chip_button(ui, name, clip.blend == id).clicked() {
                    self.edit_clip(cid, |c| c.blend = id);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Reset, Vec2::new(28.0, 24.0), false, "Reset transform").clicked() {
                self.edit_clip(cid, |c| {
                    c.scale = 1.0;
                    c.pos_x = 0.0;
                    c.pos_y = 0.0;
                    c.rotation = 0.0;
                    c.opacity = 1.0;
                    c.blend = 0;
                });
            }
            ui.label(small_label("Reset transform"));
        });
    }

    fn video_remove_bg_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        section_label(ui, "Remove colour");
        ui.horizontal(|ui| {
            if chip_button(ui, "Off", clip.key_mode == KeyMode::None).clicked() {
                self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
            }
            if chip_button(ui, "Remove colour", clip.key_mode == KeyMode::Color || clip.key_mode == KeyMode::Chroma).clicked() {
                self.edit_clip(cid, |c| c.key_mode = KeyMode::Color);
            }
            if chip_button(ui, "Auto BG", clip.key_mode == KeyMode::Background).clicked() {
                self.edit_clip(cid, |c| c.key_mode = KeyMode::Background);
            }
        });
        ui.add_space(4.0);
        if clip.key_mode != KeyMode::None {
            ui.horizontal(|ui| {
                let mut rgb = clip.key_color;
                if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                    self.edit_clip(cid, |c| c.key_color = rgb);
                }
                if ghost_button(ui, if self.pick_color_mode { "Pick on preview" } else { "Pick colour" }, self.pick_color_mode).clicked() {
                    if self.pick_color_mode {
                        self.pick_color_mode = false;
                    } else {
                        self.begin_pick_color();
                    }
                }
            });
            if clip.key_mode != KeyMode::Background {
                if let Some(v) = self.num_slider_row(ui, "Similarity", clip.key_tolerance * 100.0, 0.0..=100.0, 1.0, 0, "%") {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.key_tolerance = (v / 100.0).clamp(0.0, 1.0);
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.num_slider_row(ui, "Smoothness", clip.key_feather * 100.0, 0.0..=100.0, 1.0, 0, "%") {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.key_feather = (v / 100.0).clamp(0.0, 1.0);
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.num_slider_row(ui, "Shrink edge", clip.key_shrink * 100.0, 0.0..=100.0, 1.0, 0, "%") {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.key_shrink = (v / 100.0).clamp(0.0, 1.0);
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.num_slider_row(ui, "Spill", clip.key_spill * 100.0, 0.0..=100.0, 1.0, 0, "%") {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.key_spill = (v / 100.0).clamp(0.0, 1.0);
                    }
                    self.after_clip_live_edit();
                }
            } else if let Some(v) = self.num_slider_row(ui, "Similarity", clip.key_tolerance * 100.0, 0.0..=100.0, 1.0, 0, "%") {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.key_tolerance = (v / 100.0).clamp(0.0, 1.0);
                }
                self.after_clip_live_edit();
            }
        }
        ui.add_space(4.0);
        self.info_note(ui, Icon::Info, "Plain colour key, no AI. Pick the colour on the preview, then raise Similarity until the background goes.");
    }

    fn video_mask_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        section_label(ui, "Shape");
        if let Some(v) = mask_shape_tiles(ui, clip.mask_shape) {
            self.edit_clip(cid, |c| c.mask_shape = v);
        }
        ui.add_space(4.0);
        if clip.mask_shape != 0 {
            if let Some(v) = self.num_slider_row(ui, "Position X", clip.mask_x * 100.0, 0.0..=100.0, 0.5, 0, "%") {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.mask_x = v / 100.0;
                }
                self.after_clip_live_edit();
            }
            if let Some(v) = self.num_slider_row(ui, "Position Y", clip.mask_y * 100.0, 0.0..=100.0, 0.5, 0, "%") {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.mask_y = v / 100.0;
                }
                self.after_clip_live_edit();
            }
            if let Some(v) = self.num_slider_row(ui, "Width", clip.mask_w * 100.0, 5.0..=150.0, 1.0, 0, "%") {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.mask_w = (v / 100.0).clamp(0.05, 1.5);
                }
                self.after_clip_live_edit();
            }
            if clip.mask_shape != 1 {
                if let Some(v) = self.num_slider_row(ui, "Height", clip.mask_h * 100.0, 5.0..=150.0, 1.0, 0, "%") {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.mask_h = (v / 100.0).clamp(0.05, 1.5);
                    }
                    self.after_clip_live_edit();
                }
            }
            if let Some(v) = self.num_slider_row(ui, "Feather", clip.mask_feather * 100.0, 0.0..=100.0, 1.0, 0, "%") {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.mask_feather = (v / 100.0).clamp(0.0, 1.0);
                }
                self.after_clip_live_edit();
            }
            if let Some(v) = self.num_slider_row(ui, "Rotation", clip.mask_rot, -180.0..=180.0, 1.0, 0, "°") {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.mask_rot = v;
                }
                self.after_clip_live_edit();
            }
            if check_row(ui, "Invert mask", clip.mask_invert) {
                self.edit_clip(cid, |c| c.mask_invert = !c.mask_invert);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Reset, Vec2::new(28.0, 24.0), false, "Reset mask").clicked() {
                    self.edit_clip(cid, |c| {
                        c.mask_shape = 0;
                        c.mask_x = 0.5;
                        c.mask_y = 0.5;
                        c.mask_w = 0.5;
                        c.mask_h = 0.5;
                        c.mask_feather = 0.0;
                        c.mask_rot = 0.0;
                        c.mask_invert = false;
                    });
                }
                ui.label(small_label("Reset mask"));
            });
        } else {
            ui.add_space(2.0);
            ui.label(small_label("Pick a shape. The mask cuts the preview and the exported MP4."));
        }
    }

    fn clip_keyframe_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        let inside = self.playhead >= clip.start - 0.001 && self.playhead <= clip.end() + 0.001;
        let local = (self.playhead - clip.start).clamp(0.0, clip.duration.max(0.0));
        let at_kf = clip.keyframe_index_at(local).is_some();
        let keyed = inside && !clip.keyframes.is_empty();
        let cur = clip.state_at(local);
        section_label(ui, "Keyframes");
        ui.horizontal(|ui| {
            let tip = if at_kf { "Remove keyframe at playhead" } else { "Add keyframe at playhead" };
            if icon_button(
                ui,
                if at_kf { Icon::DiamondFilled } else { Icon::Diamond },
                Vec2::new(32.0, 27.0),
                at_kf,
                tip,
            )
            .clicked()
            {
                self.toggle_clip_keyframe(cid, None);
            }
            if !clip.keyframes.is_empty() && ghost_button(ui, "Clear all", false).clicked() {
                self.clear_clip_keyframes(cid);
            }
            ui.label(small_label(&format!("{} keyframe{}", clip.keyframes.len(), if clip.keyframes.len() == 1 { "" } else { "s" })));
        });
        ui.label(small_label("Move the playhead over the clip. Click the diamond to add a keyframe, then change a value below. Preview and export use the same straight-line motion."));
        ui.add_space(4.0);
        // Position X / Y as percent of the frame offset.
        let sx = if keyed { cur.0 } else { clip.pos_x };
        if let Some(v) = self.num_slider_row(ui, "Position X", sx * 100.0, -50.0..=50.0, 0.5, 0, "%") {
            let nv = (v / 100.0).clamp(-0.5, 0.5);
            if keyed {
                self.update_clip_keyframe(cid, local, |k| k.x = nv);
            } else {
                self.edit_clip(cid, |c| c.pos_x = nv);
            }
        }
        let sy = if keyed { cur.1 } else { clip.pos_y };
        if let Some(v) = self.num_slider_row(ui, "Position Y", sy * 100.0, -50.0..=50.0, 0.5, 0, "%") {
            let nv = (v / 100.0).clamp(-0.5, 0.5);
            if keyed {
                self.update_clip_keyframe(cid, local, |k| k.y = nv);
            } else {
                self.edit_clip(cid, |c| c.pos_y = nv);
            }
        }
        let ss = if keyed { cur.2 } else { clip.scale };
        if let Some(v) = self.num_slider_row(ui, "Scale", ss * 100.0, 5.0..=400.0, 1.0, 0, "%") {
            let nv = (v / 100.0).clamp(0.05, 4.0);
            if keyed {
                self.update_clip_keyframe(cid, local, |k| k.scale = nv);
            } else {
                self.edit_clip(cid, |c| c.scale = nv);
            }
        }
        let sr = if keyed { cur.3 } else { clip.rotation };
        if let Some(v) = self.num_slider_row(ui, "Rotation", sr, -180.0..=180.0, 1.0, 0, "\u{00B0}") {
            if keyed {
                self.update_clip_keyframe(cid, local, |k| k.rotation = v);
            } else {
                self.edit_clip(cid, |c| c.rotation = v);
            }
        }
        let so = if keyed { cur.4 } else { clip.opacity };
        if let Some(v) = self.num_slider_row(ui, "Opacity", so * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            let nv = (v / 100.0).clamp(0.0, 1.0);
            if keyed {
                self.update_clip_keyframe(cid, local, |k| k.opacity = nv);
            } else {
                self.edit_clip(cid, |c| c.opacity = nv);
            }
        }
        ui.add_space(4.0);
        section_label(ui, &format!("Keyframes on this clip ({})", clip.keyframes.len()));
        if clip.keyframes.is_empty() {
            ui.label(small_label("No keyframes yet."));
        } else {
            let mut jump: Option<f64> = None;
            let mut del: Option<f64> = None;
            for (i, k) in clip.keyframes.iter().enumerate() {
                ui.horizontal(|ui| {
                    let here = (k.time - local).abs() < 0.035;
                    if icon_button(
                        ui,
                        if here { Icon::DiamondFilled } else { Icon::Diamond },
                        Vec2::new(24.0, 22.0),
                        here,
                        "Jump to this keyframe",
                    )
                    .clicked()
                    {
                        jump = Some(k.time);
                    }
                    ui.label(small_label(&format!(
                        "#{}  {:.2}s  X {:.0}%  Y {:.0}%  {:.0}%  {:.0}\u{00B0}  vol {:.0}%",
                        i + 1,
                        k.time,
                        k.x * 100.0,
                        k.y * 100.0,
                        k.scale * 100.0,
                        k.rotation,
                        k.volume * 100.0
                    )));
                    if icon_button(ui, Icon::Trash, Vec2::new(22.0, 22.0), false, "Delete keyframe").clicked() {
                        del = Some(k.time);
                    }
                });
            }
            if let Some(t) = jump {
                self.pause();
                self.playhead = (clip.start + t).clamp(0.0, self.total_duration().max(0.0));
                self.preview_rev = self.preview_rev.wrapping_add(1);
            }
            if let Some(t) = del {
                self.remove_clip_keyframe(cid, t);
            }
        }
        ui.add_space(4.0);
        self.info_note(ui, Icon::Info, "Keyframes: Position X and Y, Scale, Rotation, Opacity and Volume. Drag the diamonds under the clip on the timeline to move them.");
    }

    fn audio_tab_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        let inside = self.playhead >= clip.start - 0.001 && self.playhead <= clip.end() + 0.001;
        let local = (self.playhead - clip.start).clamp(0.0, clip.duration.max(0.0));
        let at_kf = clip.keyframe_index_at(local).is_some();
        let keyed = inside && !clip.keyframes.is_empty();
        let shown_vol = if keyed { clip.state_at(local).5 } else { clip.volume };
        if ghost_button(ui, "Detect beats", false)
            .on_hover_text("Find the beats with plain math and put B markers on the ruler")
            .clicked()
        {
            self.detect_beats_for(cid);
        }
        ui.add_space(4.0);
        section_label(ui, "Volume");
        if let Some(v) = self.num_slider_row(ui, "Volume", shown_vol * 100.0, 0.0..=200.0, 1.0, 0, "%") {
            if keyed {
                self.update_clip_keyframe(cid, local, |k| k.volume = (v / 100.0).clamp(0.0, 2.0));
                if let Some(c) = self.project.clip_mut(cid) {
                    c.muted = false;
                }
            } else {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.volume = (v / 100.0).clamp(0.0, 2.0);
                    if v > 0.5 {
                        c.muted = false;
                    }
                }
                self.after_clip_live_edit();
            }
        }
        ui.horizontal(|ui| {
            if chip_button(ui, "Mute", clip.muted).clicked() {
                self.edit_clip(cid, |c| c.muted = !c.muted);
            }
            if chip_button(ui, "100%", !clip.muted && (clip.volume - 1.0).abs() < 0.01).clicked() {
                self.edit_clip(cid, |c| {
                    c.volume = 1.0;
                    c.muted = false;
                });
            }
        });
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let tip = if at_kf { "Remove volume keyframe at playhead" } else { "Add volume keyframe at playhead" };
            if icon_button(
                ui,
                if at_kf { Icon::DiamondFilled } else { Icon::Diamond },
                Vec2::new(30.0, 26.0),
                at_kf,
                tip,
            )
            .clicked()
            {
                self.toggle_clip_keyframe(cid, None);
            }
            if !clip.keyframes.is_empty() && ghost_button(ui, "Clear", false).clicked() {
                self.clear_clip_keyframes(cid);
            }
            ui.label(small_label(&format!("Volume keyframes: {}", clip.keyframes.len())));
        });
        ui.label(small_label("Add a keyframe, move the playhead, then change Volume. The line on the clip shows the curve."));
        ui.add_space(4.0);
        if check_row(ui, "Ducking (drop to 25% under voice)", clip.duck) {
            self.edit_clip(cid, |c| c.duck = !c.duck);
        }
        ui.label(small_label("Ducking lowers this clip to 25 percent while a voice clip plays over it."));
        ui.add_space(4.0);
        if let Some(v) = self.num_slider_row(ui, "Fade in", clip.audio_fade_in.max(clip.fade_in), 0.0..=3.0, 0.05, 2, "s") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.audio_fade_in = v.clamp(0.0, 3.0);
                c.fade_in = c.fade_in.min(c.audio_fade_in);
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Fade out", clip.audio_fade_out.max(clip.fade_out), 0.0..=3.0, 0.05, 2, "s") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.audio_fade_out = v.clamp(0.0, 3.0);
                c.fade_out = c.fade_out.min(c.audio_fade_out);
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        section_label(ui, "Clean up");
        ui.horizontal(|ui| {
            if chip_button(ui, "Noise reduction", clip.nr_amount > 0.01).clicked() {
                self.edit_clip(cid, |c| c.nr_amount = if c.nr_amount > 0.01 { 0.0 } else { 0.5 });
            }
            if chip_button(ui, "Voice boost", clip.voice_boost > 0.01).clicked() {
                self.edit_clip(cid, |c| c.voice_boost = if c.voice_boost > 0.01 { 0.0 } else { 0.5 });
            }
        });
        if let Some(v) = self.num_slider_row(ui, "Noise amount", clip.nr_amount * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.nr_amount = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        section_label(ui, "Tone");
        if let Some(v) = self.num_slider_row(ui, "Voice boost", clip.voice_boost * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.voice_boost = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        section_label(ui, "Equalizer");
        if let Some(v) = self.num_slider_row(ui, "Bass", clip.bass * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.bass = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Mid", clip.eq_mid * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.eq_mid = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Treble", clip.treble * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.treble = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        ui.label(small_label(&format!(
            "EQ: Bass {:.0}%  ·  Mid {:.0}%  ·  Treble {:.0}%",
            clip.bass * 100.0, clip.eq_mid * 100.0, clip.treble * 100.0
        )));
        if chip_button(ui, "Normalize loudness", clip.normalize).clicked() {
            self.edit_clip(cid, |c| c.normalize = !c.normalize);
        }
        ui.label(small_label(if clip.normalize {
            "Normalize: on. The export lifts quiet sound to about -16 LUFS and preview lifts it to a steady peak."
        } else {
            "Normalize: off. Click to even out quiet and loud clips."
        }));
        if let Some(v) = self.num_slider_row(ui, "Reverb", clip.reverb * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.reverb = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Reset, Vec2::new(28.0, 24.0), false, "Reset audio").clicked() {
                self.edit_clip(cid, |c| {
                    c.volume = 1.0;
                    c.muted = false;
                    c.audio_fade_in = 0.0;
                    c.audio_fade_out = 0.0;
                    c.nr_amount = 0.0;
                    c.voice_boost = 0.0;
                    c.bass = 0.0;
                    c.eq_mid = 0.0;
                    c.treble = 0.0;
                    c.normalize = false;
                    c.reverb = 0.0;
                });
            }
            ui.label(small_label("Reset audio"));
        });
    }

    fn speed_tab_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        section_label(ui, "Playback speed");
        ui.label(small_label(&format!(
            "{:.2}x  ·  Length {:.2}s  ·  Source used {:.2}s",
            clip.speed,
            clip.duration,
            clip.source_span()
        )));
        ui.add_space(3.0);
        if let Some(v) = self.num_slider_row(ui, "Speed", clip.speed, 0.1..=10.0, 0.05, 2, "x") {
            let ns = (v * 20.0).round() / 20.0;
            if (ns - clip.speed).abs() > 0.001 {
                self.apply_speed(cid, ns);
            }
        }
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            for speed in [0.25f32, 0.5, 1.0, 1.5, 2.0, 4.0] {
                let active = (clip.speed - speed).abs() < 0.02;
                if chip_button(ui, &format!("{speed}x"), active).clicked() {
                    self.apply_speed(cid, speed);
                }
            }
        });
        ui.add_space(6.0);
        section_label(ui, "Speed curve");
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Off", clip.speed_curve == 0).clicked() {
                self.edit_clip(cid, |c| c.speed_curve = 0);
            }
            for (id, name) in [(1u8, "Montage"), (2, "Hero"), (3, "Bullet"), (4, "Jump"), (5, "Custom")] {
                if chip_button(ui, name, clip.speed_curve == id).clicked() {
                    self.edit_clip(cid, |c| {
                        c.speed_curve = id;
                        if id == 5 && !(3..=5).contains(&c.speed_points.len()) {
                            c.speed_points = tools::default_speed_points();
                        }
                        // Curves keep the pitch normal by default.
                        if id != 0 {
                            c.pitch_speed = false;
                        }
                    });
                }
            }
        });
        let pts: Vec<f32> = if (3..=5).contains(&clip.speed_points.len()) {
            clip.speed_points.clone()
        } else {
            tools::default_speed_points()
        };
        if clip.speed_curve == 5 {
            ui.horizontal(|ui| {
                ui.label(small_label("Points"));
                for n in 3usize..=5 {
                    if chip_button(ui, &format!("{n}"), pts.len() == n).clicked() && pts.len() != n {
                        let mut np = Vec::with_capacity(n);
                        for i in 0..n {
                            np.push(tools::point_speed_at(&pts, i as f32 / (n - 1) as f32));
                        }
                        self.push_undo();
                        if let Some(c) = self.project.clip_mut(cid) {
                            c.speed_points = np;
                        }
                        self.after_clip_live_edit();
                    }
                }
            });
        }
        let weights = if clip.speed_curve == 5 {
            tools::weights_from_points(&pts)
        } else {
            tools::curve_weights(clip.speed_curve, clip.speed_ramp)
        };
        let editable = if clip.speed_curve == 5 { Some(pts.as_slice()) } else { None };
        if let Some((new_pts, started)) = speed_curve_graph(ui, clip.speed_curve, &weights, editable) {
            if started {
                self.push_undo();
            }
            if let Some(c) = self.project.clip_mut(cid) {
                c.speed_points = new_pts;
            }
            self.after_clip_live_edit();
        }
        if clip.speed_curve == 5 {
            ui.label(small_label("Drag the points up or down. Higher is faster, lower is slower. Pitch stays normal."));
        } else if clip.speed_curve != 0 {
            ui.label(small_label("Hero: slow, fast, slow.  Bullet: very slow around the middle.  Jump: fast then normal.  Pitch stays normal."));
        }
        ui.add_space(4.0);
        if check_row(ui, "Pitch follows speed", clip.pitch_speed) {
            self.edit_clip(cid, |c| c.pitch_speed = !c.pitch_speed);
        }
        ui.label(small_label("Off keeps the original voice pitch. Audio stays in sync in preview and export."));
    }

    fn adjust_tab_ui(&mut self, ui: &mut Ui, cid: u64, clip: &Clip) {
        // 0.4.14 Auto enhance: plain maths sets the sliders, with one-click undo.
        ui.horizontal(|ui| {
            if primary_button(ui, "Auto enhance").on_hover_text("Analyse this clip: brightness histogram, contrast, white balance, saturation, sharpness and audio level. Sets the sliders below.").clicked() {
                self.auto_enhance_clip(cid);
            }
            if self.auto_undo.map(|a| a.clip_id == cid).unwrap_or(false)
                && ghost_button(ui, "Undo auto enhance", false).on_hover_text("Put the previous slider values back").clicked()
            {
                self.undo_auto_enhance(cid);
            }
        });
        ui.label(small_label("Plain maths, no AI. Sets brightness, contrast, saturation, temperature, sharpen and audio gain. Undo puts the old values back."));
        ui.add_space(6.0);
        section_label(ui, "Light");
        if let Some(v) = self.num_slider_row(ui, "Exposure", clip.adjust_exposure, -2.0..=2.0, 0.05, 2, " EV") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_exposure = v;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Brightness", clip.brightness * 100.0, -50.0..=50.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.brightness = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Contrast", clip.contrast * 100.0, 50.0..=150.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.contrast = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Highlights", clip.adjust_highlights * 100.0, -100.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_highlights = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Shadows", clip.adjust_shadows * 100.0, -100.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_shadows = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Saturation", clip.saturation * 100.0, 0.0..=200.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.saturation = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Temperature", clip.adjust_temp * 100.0, -100.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_temp = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Tint", clip.adjust_tint * 100.0, -100.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_tint = v / 100.0;
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        section_label(ui, "Detail");
        if let Some(v) = self.num_slider_row(ui, "Sharpen", clip.adjust_sharpen * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_sharpen = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Blur", clip.blur, 0.0..=10.0, 0.1, 1, "") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.blur = v;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.num_slider_row(ui, "Vignette", clip.adjust_vignette * 100.0, 0.0..=100.0, 1.0, 0, "%") {
            if let Some(c) = self.project.clip_mut(cid) {
                c.adjust_vignette = (v / 100.0).clamp(0.0, 1.0);
            }
            self.after_clip_live_edit();
        }
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(5.0);
        section_label(ui, "Colour curves");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            let names = ["All", "Red", "Green", "Blue"];
            for (ci, name) in names.iter().enumerate() {
                if chip_button(ui, name, self.curve_channel == ci as u8).clicked() {
                    self.curve_channel = ci as u8;
                    self.curve_drag = None;
                }
            }
        });
        ui.label(small_label("Drag the three points on the graph. Preview and export use the same curve."));
        let ch = (self.curve_channel as usize).min(3);
        let mut curves = clip.color_curves;
        let curve_col = match ch {
            1 => Color32::from_rgb(240, 92, 92),
            2 => Color32::from_rgb(90, 208, 120),
            3 => Color32::from_rgb(104, 164, 255),
            _ => Color32::from_rgb(230, 230, 234),
        };
        let (grect, gresp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 166.0), Sense::click_and_drag());
        {
            let p = ui.painter_at(grect);
            rr_fill(&p, grect, 7.0, shade(14, 14, 15));
            rr_stroke(&p, grect, 7.0, Stroke::new(1.0_f32, border_soft()));
            let gx0 = grect.left() + 10.0;
            let gy0 = grect.top() + 10.0;
            let gw = (grect.width() - 20.0).max(20.0);
            let gh = (grect.height() - 20.0).max(20.0);
            for i in 1..4 {
                let x = gx0 + gw * i as f32 / 4.0;
                p.line_segment([Pos2::new(x, gy0), Pos2::new(x, gy0 + gh)], Stroke::new(1.0_f32, shade(34, 34, 36)));
                let y = gy0 + gh * i as f32 / 4.0;
                p.line_segment([Pos2::new(gx0, y), Pos2::new(gx0 + gw, y)], Stroke::new(1.0_f32, shade(34, 34, 36)));
            }
            p.line_segment([Pos2::new(gx0, gy0 + gh), Pos2::new(gx0 + gw, gy0)], Stroke::new(1.0_f32, shade(70, 70, 74)));
            let map = |x: f32, y: f32| -> Pos2 { Pos2::new(gx0 + x.clamp(0.0, 1.0) * gw, gy0 + (1.0 - y.clamp(0.0, 1.0)) * gh) };
            let mut pts: Vec<Pos2> = Vec::with_capacity(33);
            for i in 0..=32 {
                let x = i as f32 / 32.0;
                let y = dogcut_core::tools::curve_preview_value(&curves[ch], x);
                pts.push(map(x, y));
            }
            p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, curve_col)));
            for bp in &curves[ch] {
                let c = map(bp[0], bp[1]);
                p.circle_filled(c, 5.5, Color32::from_rgb(20, 20, 22));
                p.circle_stroke(c, 5.5, Stroke::new(2.0_f32, curve_col));
            }
        }
        let mut changed_curve = false;
        if gresp.drag_started() {
            if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                let gx0 = grect.left() + 10.0;
                let gy0 = grect.top() + 10.0;
                let gw = (grect.width() - 20.0).max(20.0);
                let gh = (grect.height() - 20.0).max(20.0);
                let mut best: Option<(usize, f32)> = None;
                for (i, bp) in curves[ch].iter().enumerate() {
                    let p = Pos2::new(gx0 + bp[0] * gw, gy0 + (1.0 - bp[1]) * gh);
                    let d = p.distance(pos);
                    if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                        best = Some((i, d));
                    }
                }
                if let Some((i, d)) = best {
                    if d < 34.0 {
                        self.curve_drag = Some((ch as u8, i));
                        self.push_undo();
                    }
                }
            }
        }
        if gresp.dragged() {
            if let (Some((dch, i)), Some(pos)) = (self.curve_drag, ui.ctx().input(|i| i.pointer.interact_pos())) {
                if dch as usize == ch && i < 3 {
                    let gx0 = grect.left() + 10.0;
                    let gy0 = grect.top() + 10.0;
                    let gw = (grect.width() - 20.0).max(20.0);
                    let gh = (grect.height() - 20.0).max(20.0);
                    let lo = if i == 0 { 0.02 } else { curves[ch][i - 1][0] + 0.03 };
                    let hi = if i == 2 { 0.98 } else { curves[ch][i + 1][0] - 0.03 };
                    let nx = ((pos.x - gx0) / gw).clamp(lo.min(hi), hi.max(lo));
                    let ny = (1.0 - (pos.y - gy0) / gh).clamp(0.0, 1.0);
                    curves[ch][i] = [nx, ny];
                    changed_curve = true;
                }
            }
        }
        if !ui.ctx().input(|i| i.pointer.primary_down()) {
            self.curve_drag = None;
        }
        if changed_curve {
            if let Some(c) = self.project.clip_mut(cid) {
                c.color_curves = curves;
            }
            self.after_clip_live_edit();
        }
        ui.horizontal(|ui| {
            if ghost_button(ui, "Reset curve", false).clicked() {
                let def = dogcut_core::model::default_color_curves();
                self.edit_clip(cid, |c| c.color_curves[ch] = def[ch]);
            }
            ui.label(small_label(if dogcut_core::tools::curves_active(&curves) { "Curve active" } else { "Flat curve" }));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Reset, Vec2::new(28.0, 24.0), false, "Reset adjust").clicked() {
                self.edit_clip(cid, |c| {
                    c.brightness = 0.0;
                    c.contrast = 1.0;
                    c.saturation = 1.0;
                    c.blur = 0.0;
                    c.adjust_exposure = 0.0;
                    c.adjust_highlights = 0.0;
                    c.adjust_shadows = 0.0;
                    c.adjust_temp = 0.0;
                    c.adjust_tint = 0.0;
                    c.adjust_sharpen = 0.0;
                    c.adjust_vignette = 0.0;
                    c.color_curves = dogcut_core::model::default_color_curves();
                });
            }
            ui.label(small_label("Reset adjust"));
        });
    }

    fn info_note(&mut self, ui: &mut Ui, icon: Icon, text: &str) {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::hover());
        let p = ui.painter_at(rect);
        rr_fill(&p, rect, 7.0, shade(24, 24, 26));
        rr_stroke(&p, rect, 7.0, Stroke::new(1.0_f32, border_soft()));
        draw_icon(&p, Pos2::new(rect.left() + 18.0, rect.center().y), icon, 15.0, text_3());
        let gal = p.layout(
            text.to_owned(),
            FontId::new(10.5, egui::FontFamily::Proportional),
            text_3(),
            (rect.width() - 40.0).max(80.0),
        );
        p.galley(Pos2::new(rect.left() + 34.0, rect.center().y - gal.size().y / 2.0), gal, text_3());
    }
}

// ---------------------------------------------------------------------------
// 0.3.2 panel widgets: text sub-tabs, mask shape tiles, speed curve preview
// ---------------------------------------------------------------------------

/// Rounded text sub-tab strip (Basic | Remove BG | Mask | Retouch).
fn text_sub_tabs(ui: &mut Ui, current: u8, items: &[&str]) -> Option<u8> {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());
    let p = ui.painter_at(rect);
    rr_fill(&p, rect, 8.0, shade(24, 24, 26));
    rr_stroke(&p, rect, 8.0, Stroke::new(1.0_f32, border_soft()));
    let seg_w = rect.width() / items.len() as f32;
    let mut clicked = None;
    for (i, label) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + seg_w * i as f32, rect.top()),
            Vec2::new(seg_w, rect.height()),
        )
        .shrink(2.0);
        let resp = ui.interact(r, ui.id().with(("text_sub", label)), Sense::click());
        let active = i as u8 == current;
        if active {
            rr_fill(&p, r, 6.0, shade(228, 228, 228));
        } else if resp.hovered() {
            rr_fill(&p, r, 6.0, hover());
        }
        let col = if active {
            on_primary()
        } else if resp.hovered() {
            text()
        } else {
            text_2()
        };
        p.text(r.center(), Align2::CENTER_CENTER, *label, FontId::new(10.5, egui::FontFamily::Proportional), col);
        if resp.clicked() {
            clicked = Some(i as u8);
        }
    }
    clicked
}

/// Eight small vector shape tiles for the Mask panel.
fn mask_shape_tiles(ui: &mut Ui, current: u8) -> Option<u8> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        for shape in 0..8u8 {
            let (rect, r) = ui.allocate_exact_size(Vec2::new(33.0, 33.0), Sense::click());
            let p = ui.painter_at(rect);
            let active = shape == current;
            let fill = if active {
                shade(228, 228, 228)
            } else if r.hovered() {
                hover()
            } else {
                shade(24, 24, 26)
            };
            rr_fill(&p, rect, 7.0, fill);
            rr_stroke(&p, rect, 7.0, Stroke::new(1.0_f32, if active { fill } else { border_soft() }));
            let col = if active { on_primary() } else { text_2() };
            draw_shape_glyph(&p, rect.center(), 10.0, shape, col);
            if r.on_hover_text(MASK_LABELS[shape as usize]).clicked() {
                clicked = Some(shape);
            }
        }
    });
    clicked
}

const MASK_LABELS: [&str; 8] = ["None", "Linear", "Mirror", "Circle", "Rectangle", "Heart", "Star", "Triangle"];

fn draw_shape_glyph(p: &egui::Painter, c: Pos2, r: f32, shape: u8, col: Color32) {
    let s = Stroke::new(1.4_f32, col);
    match shape {
        0 => {
            p.circle_stroke(c, r * 0.85, s);
            p.line_segment([Pos2::new(c.x - r * 0.6, c.y + r * 0.6), Pos2::new(c.x + r * 0.6, c.y - r * 0.6)], s);
        }
        1 => {
            let rect = Rect::from_center_size(c, Vec2::splat(r * 1.7));
            p.rect_stroke(rect, Rounding::same(2.0), s);
            p.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(c.x, rect.max.y)),
                Rounding::same(2.0),
                col,
            );
        }
        2 => {
            let pts = vec![
                Pos2::new(c.x - r, c.y - r * 0.8),
                Pos2::new(c.x - r * 0.1, c.y),
                Pos2::new(c.x - r, c.y + r * 0.8),
            ];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
            let pts2 = vec![
                Pos2::new(c.x + r, c.y - r * 0.8),
                Pos2::new(c.x + r * 0.1, c.y),
                Pos2::new(c.x + r, c.y + r * 0.8),
            ];
            p.add(egui::Shape::convex_polygon(pts2, col, Stroke::NONE));
        }
        3 => {
            p.circle_stroke(c, r * 0.85, s);
        }
        4 => {
            let rect = Rect::from_center_size(c, Vec2::new(r * 1.8, r * 1.4));
            p.rect_stroke(rect, Rounding::same(3.0), s);
        }
        5 => {
            p.circle_stroke(Pos2::new(c.x - r * 0.42, c.y - r * 0.25), r * 0.45, s);
            p.circle_stroke(Pos2::new(c.x + r * 0.42, c.y - r * 0.25), r * 0.45, s);
            p.line_segment([Pos2::new(c.x - r * 0.82, c.y - r * 0.02), Pos2::new(c.x, c.y + r * 0.9)], s);
            p.line_segment([Pos2::new(c.x + r * 0.82, c.y - r * 0.02), Pos2::new(c.x, c.y + r * 0.9)], s);
        }
        6 => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let rr = if i % 2 == 0 { r } else { r * 0.42 };
                pts.push(Pos2::new(c.x + ang.cos() * rr, c.y + ang.sin() * rr));
            }
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        _ => {
            let pts = vec![
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x - r * 0.9, c.y + r * 0.8),
                Pos2::new(c.x + r * 0.9, c.y + r * 0.8),
            ];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
    }
}

/// Speed curve graph. Presets draw the real speed line; Custom adds 3 to 5
/// draggable points. Returns new points and a flag when a drag starts.
fn speed_curve_graph(
    ui: &mut Ui,
    curve: u8,
    weights: &[f32; 8],
    points: Option<&[f32]>,
) -> Option<(Vec<f32>, bool)> {
    ui.add_space(4.0);
    let w = ui.available_width().clamp(80.0, 300.0);
    let sense = if points.is_some() { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 84.0), sense);
    let p = ui.painter_at(rect);
    rr_fill(&p, rect, 8.0, shade(23, 23, 25));
    rr_stroke(&p, rect, 8.0, Stroke::new(1.0_f32, border_soft()));
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 10.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 12.0),
    );
    // 1x normal speed sits in the lower third; the top is about 5x.
    let top_speed = 5.0f32;
    let y_for = |sp: f32| plot.bottom() - (sp.clamp(0.0, top_speed) / top_speed) * plot.height();
    let base_y = y_for(1.0);
    if curve == 0 {
        p.line_segment(
            [Pos2::new(plot.left(), base_y), Pos2::new(plot.right(), base_y)],
            Stroke::new(1.9_f32, shade(236, 236, 236)),
        );
    } else {
        let speed_at = |u: f32| -> f32 {
            let k = ((u.clamp(0.0, 0.9999) * 8.0).floor() as usize).min(7);
            weights[k]
        };
        let mut pts_line: Vec<Pos2> = Vec::new();
        for i in 0..=32 {
            let u = i as f32 / 32.0;
            let x = plot.left() + u * plot.width();
            // Blend between slice centres so the line looks smooth.
            let sp = speed_at(u);
            pts_line.push(Pos2::new(x, y_for(sp)));
        }
        p.add(egui::Shape::line(pts_line, Stroke::new(1.9_f32, shade(236, 236, 236))));
    }
    p.text(
        Pos2::new(rect.left() + 8.0, rect.top() + 3.0),
        Align2::LEFT_TOP,
        tools::CURVE_NAMES[curve.min(5) as usize],
        FontId::new(9.5, egui::FontFamily::Proportional),
        text_3(),
    );
    let pts = points?;
    let n = pts.len();
    if n < 2 {
        return None;
    }
    let mut out: Vec<f32> = pts.to_vec();
    let mut changed = false;
    let mut started = false;
    if resp.drag_started() || resp.clicked() {
        started = resp.drag_started();
    }
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.dragged() {
            // Pick the point nearest in X, then set its speed from Y.
            let fx = ((pos.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
            let idx = ((fx * (n - 1) as f32).round() as usize).min(n - 1);
            let fy = ((plot.bottom() - pos.y) / plot.height().max(1.0)).clamp(0.0, 1.0);
            let sp = (fy * top_speed).clamp(0.1, 6.0);
            if (out[idx] - sp).abs() > 0.001 {
                out[idx] = sp;
                changed = true;
            }
        }
    }
    for (i, sp) in out.iter().enumerate() {
        let x = plot.left() + (i as f32 / (n - 1) as f32) * plot.width();
        let c = Pos2::new(x, y_for(*sp));
        p.circle_filled(c, 4.5, shade(250, 206, 100));
        p.circle_stroke(c, 4.5, Stroke::new(1.2_f32, shade(25, 25, 26)));
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if changed {
        Some((out, started))
    } else {
        None
    }
}
