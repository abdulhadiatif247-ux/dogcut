//! DogCut 0.3.3 content panels: Stickers, Effects, Transitions, Filters and
//! Captions. Every tile is a real texture drawn in code, every control edits
//! the project and changes both the preview and the exported MP4.

use crate::app::{truncate_name, DogCutApp};
use crate::theme::*;
use dogcut_core::model::{Clip, Overlay, OverlayKind};
use dogcut_core::{captions, effects, filters, stickers, transitions};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};

fn tex_from_rgba(ctx: &egui::Context, name: &str, img: &image::RgbaImage) -> egui::TextureHandle {
    let ci = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
}

fn tile_texture(
    app: &mut DogCutApp,
    ctx: &egui::Context,
    key: &str,
    w: u32,
    h: u32,
    make: impl FnOnce() -> image::RgbaImage,
) -> egui::TextureHandle {
    if let Some(t) = app.content_tex.get(key) {
        return t.clone();
    }
    let _ = (w, h);
    let img = make();
    let t = tex_from_rgba(ctx, key, &img);
    app.content_tex.insert(key.to_string(), t.clone());
    t
}

/// A small code-drawn sample scene used behind effect, transition and
/// filter tiles. Each seed picks a different palette and horizon so the
/// tiles look like different clips, not recoloured clones.
fn thumb_base(w: u32, h: u32, seed: u32) -> image::RgbaImage {
    const PALETTES: [([f32; 3], [f32; 3], [f32; 3], [f32; 3]); 8] = [
        ([28.0, 46.0, 108.0], [255.0, 150.0, 96.0], [22.0, 38.0, 54.0], [250.0, 214.0, 120.0]),
        ([16.0, 88.0, 120.0], [120.0, 220.0, 196.0], [12.0, 46.0, 52.0], [240.0, 246.0, 168.0]),
        ([72.0, 32.0, 108.0], [244.0, 120.0, 190.0], [30.0, 18.0, 52.0], [255.0, 236.0, 160.0]),
        ([20.0, 30.0, 64.0], [86.0, 152.0, 230.0], [14.0, 20.0, 40.0], [220.0, 236.0, 255.0]),
        ([54.0, 96.0, 42.0], [188.0, 226.0, 96.0], [20.0, 48.0, 26.0], [255.0, 244.0, 170.0]),
        ([110.0, 34.0, 42.0], [255.0, 126.0, 64.0], [42.0, 14.0, 22.0], [255.0, 220.0, 130.0]),
        ([22.0, 68.0, 92.0], [150.0, 214.0, 240.0], [12.0, 34.0, 50.0], [250.0, 250.0, 230.0]),
        ([38.0, 30.0, 72.0], [126.0, 106.0, 232.0], [18.0, 14.0, 38.0], [236.0, 220.0, 255.0]),
    ];
    let (sky_top, sky_bot, land, sun) = PALETTES[(seed as usize) % PALETTES.len()];
    let mut img = image::RgbaImage::new(w, h);
    let horizon = 0.62 + ((seed % 3) as f32) * 0.04;
    let sun_x = 0.24 + ((seed * 7) % 5) as f32 * 0.12;
    let sun_y = 0.26 + ((seed * 3) % 4) as f32 * 0.05;
    let hill_phase = seed as f32 * 1.7;
    for (x, y, pix) in img.enumerate_pixels_mut() {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let t = (v / horizon).clamp(0.0, 1.0);
        let mut c = [
            sky_top[0] + (sky_bot[0] - sky_top[0]) * t,
            sky_top[1] + (sky_bot[1] - sky_top[1]) * t,
            sky_top[2] + (sky_bot[2] - sky_top[2]) * t,
        ];
        // Soft sun and glow.
        let dx = (u - sun_x) * (w as f32 / h as f32);
        let dy = v - sun_y;
        let d = (dx * dx + dy * dy).sqrt();
        let sun_r = 0.115;
        let glow = (1.0 - (d / 0.42).clamp(0.0, 1.0)).powf(2.0) * 0.45;
        for k in 0..3 {
            c[k] = c[k] + (sun[k] - c[k]) * glow;
        }
        if d < sun_r {
            let edge = ((sun_r - d) / 0.012).clamp(0.0, 1.0);
            for k in 0..3 {
                c[k] = c[k] + (sun[k] - c[k]) * edge;
            }
        }
        // Rolling hills with two layers.
        let hill1 = horizon - 0.04 + (u * 7.0 + hill_phase).sin() * 0.035;
        let hill2 = horizon + 0.06 + (u * 5.0 + hill_phase * 1.4).sin() * 0.03;
        if v > hill2 {
            let shade_k = 0.72;
            c = [land[0] * shade_k, land[1] * shade_k, land[2] * shade_k];
        } else if v > hill1 {
            c = land;
        }
        // A darker foreground figure or tree for contrast in filters/effects.
        let px = (u - 0.18) * (w as f32 / h as f32);
        let py = v - horizon;
        if px.abs() < 0.035 && py > -0.02 && py < 0.28 {
            c = [land[0] * 0.45, land[1] * 0.45, land[2] * 0.45];
        }
        *pix = image::Rgba([c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8, 255]);
    }
    img
}

impl DogCutApp {
    fn content_tile(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        tex: &egui::TextureHandle,
        label: Option<&str>,
        selected: bool,
        note: &str,
    ) -> bool {
        self.content_tile_resp(ui, size, tex, label, selected, note).clicked()
    }

    fn content_tile_resp(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        tex: &egui::TextureHandle,
        label: Option<&str>,
        selected: bool,
        note: &str,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let hovered = resp.hovered();
        let p = ui.painter_at(rect);
        rr_fill(&p, rect, 6.0, shade(24, 24, 26));
        let img_rect = Rect::from_min_max(rect.min + Vec2::new(3.0, 3.0), Pos2::new(rect.max.x - 3.0, rect.max.y - 3.0));
        rr_image(&p, tex.id(), img_rect, 4.0, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), bright());
        if let Some(text) = label {
            let strip = Rect::from_min_max(Pos2::new(rect.left() + 3.0, rect.bottom() - 18.0), Pos2::new(rect.right() - 3.0, rect.bottom() - 3.0));
            rr_fill(&p, strip, 3.0, Color32::from_black_alpha(165));
            let cpx = p.with_clip_rect(strip);
            cpx.text(strip.center(), Align2::CENTER_CENTER, truncate_name(text, 16), FontId::new(9.5, egui::FontFamily::Proportional), shade(236, 236, 236));
        }
        rr_stroke(
            &p,
            rect,
            6.0,
            Stroke::new(
                if selected { 2.0 } else if hovered { 1.4 } else { 1.0_f32 },
                if selected { bright() } else if hovered { shade(150, 150, 152) } else { border_soft() },
            ),
        );
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if note.is_empty() { resp } else { resp.on_hover_text(note) }
    }

    // ------------------------------------------------------------------
    // Stickers
    // ------------------------------------------------------------------

    pub(crate) fn stickers_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut query = self.sticker_search.clone();
        let resp = ui.add(
            egui::TextEdit::singleline(&mut query)
                .hint_text("Search stickers")
                .desired_width(ui.available_width()),
        );
        if resp.changed() {
            self.sticker_search = query;
        }
        ui.add_space(4.0);
        // Category chips.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (i, cat) in stickers::CATEGORIES.iter().enumerate() {
                if chip_button(ui, cat, self.sticker_cat == i && self.sticker_search.trim().is_empty()).clicked() {
                    self.sticker_cat = i;
                    self.sticker_search.clear();
                }
            }
        });
        ui.add_space(6.0);
        // Tint control.
        section_label(ui, "Tint");
        let tints: [(&str, [u8; 3]); 9] = [
            ("None", [255, 255, 255]),
            ("White", [250, 250, 250]),
            ("Red", [236, 62, 74]),
            ("Orange", [255, 150, 40]),
            ("Yellow", [255, 214, 64]),
            ("Green", [70, 200, 110]),
            ("Blue", [70, 150, 255]),
            ("Purple", [150, 100, 240]),
            ("Pink", [255, 112, 150]),
        ];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (name, col) in tints {
                let none = name == "None";
                let active = if none { self.sticker_tint_amt < 0.01 } else { self.sticker_tint_amt >= 0.01 && self.sticker_tint == col };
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
                    if none {
                        self.sticker_tint_amt = 0.0;
                    } else {
                        self.sticker_tint = col;
                        self.sticker_tint_amt = 0.85;
                    }
                    // Apply to a selected sticker right away.
                    if let Some(oid) = self.selected_overlay {
                        let is_sticker = self.project.overlay(oid).map(|o| o.kind == OverlayKind::Sticker && o.sticker != 0).unwrap_or(false);
                        if is_sticker {
                            let (tint, amt) = (self.sticker_tint, self.sticker_tint_amt);
                            self.edit_overlay(oid, true, |o| {
                                o.tint = tint;
                                o.tint_amount = amt;
                            });
                        }
                    }
                }
                r.on_hover_text(name);
            }
        });
        let mut amt = self.sticker_tint_amt;
        if ui.add(egui::Slider::new(&mut amt, 0.0..=1.0).show_value(false).trailing_fill(true)).changed() {
            self.sticker_tint_amt = amt;
        }
        ui.add_space(4.0);
        // Sticker grid.
        let q = self.sticker_search.trim().to_lowercase();
        let cat = stickers::CATEGORIES.get(self.sticker_cat).copied().unwrap_or("Yours");
        let list: Vec<&stickers::StickerDef> = stickers::STICKERS
            .iter()
            .filter(|s| if q.is_empty() { s.cat == cat } else { s.name.to_lowercase().contains(&q) })
            .collect();
        let count = list.len();
        if count == 0 {
            ui.label(egui::RichText::new("No sticker matches this name.").size(11.0).color(text_3()));
            return;
        }
        let avail = ui.available_width();
        let cols = 3usize;
        let gap = 4.0;
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(40.0);
        let mut clicked: Option<u16> = None;
        egui::Grid::new("sticker_grid")
            .spacing(Vec2::new(gap, gap))
            .show(ui, |ui| {
                for (idx, s) in list.iter().enumerate() {
                    let key = format!("sticker_{}", s.id);
                    let sid = s.id;
                    let tex = tile_texture(self, &ctx, &key, 84, 84, || stickers::render_sticker(sid, 84, [255, 255, 255], 0.0));
                    let selected = self
                        .selected_overlay
                        .and_then(|id| self.project.overlay(id))
                        .map(|o| o.sticker == s.id && o.kind == OverlayKind::Sticker)
                        .unwrap_or(false);
                    if self.content_tile(ui, Vec2::new(tw, tw), &tex, None, selected, s.name) {
                        clicked = Some(s.id);
                    }
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        ui.add_space(2.0);
        ui.label(egui::RichText::new(format!("{count} stickers  ·  click to add at the playhead")).size(10.0).color(text_3()));
        if let Some(id) = clicked {
            self.add_sticker_id(id);
        }
        ui.add_space(6.0);
        section_label(ui, "Stickers on video");
        let overlays: Vec<Overlay> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Sticker)
            .cloned()
            .collect();
        if overlays.is_empty() {
            ui.label(egui::RichText::new("No stickers yet.").size(11.0).color(text_3()));
            return;
        }
        for ov in overlays {
            let name = if ov.sticker != 0 {
                stickers::sticker_name(ov.sticker).to_string()
            } else {
                "Shape".to_string()
            };
            Frame::none()
                .fill(shade(24, 24, 25))
                .stroke(Stroke::new(1.0_f32, border_soft()))
                .rounding(Rounding::same(7.0))
                .inner_margin(Margin::same(7.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if chip_button(ui, &truncate_name(&name, 14), self.selected_overlay == Some(ov.id)).clicked() {
                            self.playhead = ov.start + 0.05;
                            self.select_overlay(Some(ov.id));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if chip_button(ui, "Delete", false).clicked() {
                                self.remove_overlay(ov.id);
                            }
                            if chip_button(ui, "Larger", false).clicked() {
                                self.push_undo();
                                if let Some(o) = self.project.overlay_mut(ov.id) {
                                    o.size = (o.size + 0.04).min(0.8);
                                }
                                self.after_clip_live_edit();
                            }
                            if chip_button(ui, "Smaller", false).clicked() {
                                self.push_undo();
                                if let Some(o) = self.project.overlay_mut(ov.id) {
                                    o.size = (o.size - 0.04).max(0.06);
                                }
                                self.after_clip_live_edit();
                            }
                        });
                    });
                });
            ui.add_space(5.0);
        }
    }

    // ------------------------------------------------------------------
    // Video effects
    // ------------------------------------------------------------------

    pub(crate) fn effects_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline, then click an effect tile. Effects render in the preview and in the exported MP4.").size(11.0).color(text_3()));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let name = self.project.asset(clip.asset_id).map(|a| a.name.clone()).unwrap_or_default();
        ui.label(egui::RichText::new(truncate_name(&name, 30)).size(12.0).color(text()));
        let cur_name = if clip.effect_id == 0 { "No effect".to_string() } else { effects::effect_name(clip.effect_id).to_string() };
        ui.label(egui::RichText::new(format!("Effect: {cur_name}")).size(10.5).color(text_3()));
        ui.add_space(4.0);
        // 0.4.18 effect name search box.
        ui.add(
            egui::TextEdit::singleline(&mut self.effect_search)
                .hint_text("Search effects")
                .desired_width(ui.available_width()),
        );
        ui.add_space(4.0);
        // Categories: All + the effect categories.
        let mut cats: Vec<String> = vec!["All".to_string()];
        cats.extend(effects::CATEGORIES.iter().map(|s| s.to_string()));
        ScrollArea::horizontal().id_salt("fx_cats").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, cat) in cats.iter().enumerate() {
                    if chip_button(ui, cat, self.effect_cat == i).clicked() {
                        self.effect_cat = i;
                    }
                }
            });
        });
        ui.add_space(5.0);
        let cat_filter = if self.effect_cat == 0 { None } else { effects::CATEGORIES.get(self.effect_cat - 1).copied() };
        let q = self.effect_search.trim().to_ascii_lowercase();
        let list: Vec<u16> = effects::EFFECTS
            .iter()
            .filter(|e| cat_filter.map(|c| e.cat == c).unwrap_or(true))
            .filter(|e| q.is_empty() || e.name.to_ascii_lowercase().contains(&q))
            .map(|e| e.id)
            .collect();
        let avail = ui.available_width();
        let cols = 2usize;
        let gap = 5.0;
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(60.0);
        let th = (tw * 0.56).floor().max(40.0);
        if list.is_empty() {
            // 0.4.22: say so when the name search has no match.
            ui.label(egui::RichText::new("No effect matches this name.").size(11.0).color(text_3()));
        }
        let mut clicked: Option<u16> = None;
        egui::Grid::new("effect_grid")
            .spacing(Vec2::new(gap, gap))
            .show(ui, |ui| {
                for (idx, id) in list.iter().enumerate() {
                    let eid = *id;
                    let key = format!("effect_{eid}");
                    let tex = tile_texture(self, &ctx, &key, 128, 72, || {
                        let mut img = thumb_base(128, 72, 2);
                        effects::apply_effect(&mut img, eid, 0.8, 1.0, 1.0);
                        img
                    });
                    let ename = effects::effect_name(eid);
                    if self.content_tile(ui, Vec2::new(tw, th), &tex, Some(ename), clip.effect_id == eid, ename) {
                        clicked = Some(eid);
                    }
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(eid) = clicked {
            let toggle_off = clip.effect_id == eid;
            self.edit_clip(cid, |c| {
                if toggle_off {
                    c.effect_id = 0;
                } else {
                    c.effect_id = eid;
                    if c.effect_intensity < 0.05 {
                        c.effect_intensity = 1.0;
                    }
                    if c.effect_speed < 0.05 {
                        c.effect_speed = 1.0;
                    }
                }
            });
        }
        ui.add_space(6.0);
        section_label(ui, "Adjust effect");
        if clip.effect_id != 0 {
            if let Some(v) = self.slider_row(ui, "Intensity", clip.effect_intensity, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.effect_intensity = v;
                }
                self.after_clip_live_edit();
            }
            let label = effects::effect(clip.effect_id).map(|e| e.param).unwrap_or("Speed");
            if let Some(v) = self.slider_row(ui, label, clip.effect_speed, 0.2..=3.0, |v| format!("{:.2}x", v)) {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.effect_speed = v;
                }
                self.after_clip_live_edit();
            }
            if ghost_button(ui, "Remove effect", false).clicked() {
                self.edit_clip(cid, |c| c.effect_id = 0);
            }
        } else {
            ui.label(egui::RichText::new("Click a tile to add an effect. Click it again to remove it.").size(10.5).color(text_3()));
        }
    }

    // ------------------------------------------------------------------
    // Transitions
    // ------------------------------------------------------------------

    pub(crate) fn transitions_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Find the join to edit: the chosen join, or the selected clip's join.
        let join = self
            .selected_join
            .and_then(|cid| transitions::join_for_clip(&self.project, cid))
            .or_else(|| self.selected_clip.and_then(|cid| transitions::join_for_clip(&self.project, cid)));
        let Some(join) = join else {
            ui.label(egui::RichText::new("Click a clip join in the timeline (or select a clip), then click a transition. You can also drag a transition tile onto a join between two clips.").size(11.0).color(text_3()));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("A join is where one clip ends and the next clip starts on the same video track.").size(10.5).color(text_3()));
            return;
        };
        let Some(clip) = self.project.clip(join.clip_id).cloned() else { return };
        self.selected_join = Some(join.clip_id);
        let cur = if clip.transition_in == 0 { "None".to_string() } else { transitions::trans_name(clip.transition_in).to_string() };
        ui.label(egui::RichText::new(format!("Join at {}  ·  {cur}", format_time(join.time))).size(11.5).color(text()));
        if let Some(v) = self.slider_row(ui, "Duration", clip.transition_dur, 0.1..=1.5, |v| format!("{v:.2}s")) {
            if let Some(c) = self.project.clip_mut(clip.id) {
                c.transition_dur = v;
            }
            self.after_clip_live_edit();
        }
        ui.add_space(4.0);
        // 0.4.21 name search above the category chips, like the Effects panel.
        let mut q = self.transition_search.clone();
        let resp = ui.add(
            egui::TextEdit::singleline(&mut q)
                .hint_text("Search transitions")
                .desired_width(ui.available_width()),
        );
        if resp.changed() {
            self.transition_search = q;
        }
        ui.add_space(4.0);
        // Categories.
        let mut cats: Vec<String> = vec!["All".to_string()];
        cats.extend(transitions::CATEGORIES.iter().map(|s| s.to_string()));
        ScrollArea::horizontal().id_salt("tr_cats").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, cat) in cats.iter().enumerate() {
                    if chip_button(ui, cat, self.transition_cat == i).clicked() {
                        self.transition_cat = i;
                    }
                }
            });
        });
        ui.add_space(5.0);
        let cat_filter = if self.transition_cat == 0 { None } else { transitions::CATEGORIES.get(self.transition_cat - 1).copied() };
        let query = self.transition_search.trim().to_ascii_lowercase();
        let list: Vec<u16> = transitions::TRANSITIONS
            .iter()
            .filter(|t| cat_filter.map(|c| t.cat == c).unwrap_or(true))
            .filter(|t| query.is_empty() || transitions::trans_name(t.id).to_ascii_lowercase().contains(&query))
            .map(|t| t.id)
            .collect();
        if list.is_empty() {
            ui.label(egui::RichText::new("No transition matches this name.").size(11.0).color(text_3()));
            return;
        }
        let avail = ui.available_width();
        let cols = 2usize;
        let gap = 5.0;
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(60.0);
        let th = (tw * 0.56).floor().max(40.0);
        let mut clicked: Option<u16> = None;
        egui::Grid::new("trans_grid")
            .spacing(Vec2::new(gap, gap))
            .show(ui, |ui| {
                for (idx, id) in list.iter().enumerate() {
                    let tid = *id;
                    let key = format!("trans_{tid}");
                    let tex = tile_texture(self, &ctx, &key, 128, 72, || {
                        let a = thumb_base(128, 72, 1);
                        let b = thumb_base(128, 72, 5);
                        transitions::mix(tid, &a, &b, 0.5)
                    });
                    let tname = transitions::trans_name(tid);
                    let resp = self.content_tile_resp(ui, Vec2::new(tw, th), &tex, Some(tname), clip.transition_in == tid, tname);
                    if resp.drag_started() || resp.dragged() {
                        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                            self.trans_drag = Some((tid, p));
                        }
                    }
                    if resp.clicked() {
                        clicked = Some(tid);
                    }
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(tid) = clicked {
            let toggle_off = clip.transition_in == tid;
            let cid = clip.id;
            self.edit_clip(cid, |c| {
                if toggle_off {
                    c.transition_in = 0;
                } else {
                    c.transition_in = tid;
                    if c.transition_dur < 0.1 {
                        c.transition_dur = 0.5;
                    }
                }
            });
            if let Some(c) = self.project.clip(cid) {
                self.status = if toggle_off {
                    "Removed transition".into()
                } else {
                    format!("Transition: {} ({:.1}s)", transitions::trans_name(c.transition_in), c.transition_dur)
                };
            }
        }
        ui.add_space(6.0);
        if clip.transition_in != 0 && ghost_button(ui, "Remove transition", false).clicked() {
            self.edit_clip(clip.id, |c| c.transition_in = 0);
        }
        // 0.4.18 apply the chosen transition and duration to every join on the
        // main video track, like CapCut's Apply to all.
        if clip.transition_in != 0
            && ghost_button(ui, "Apply to all joins", false)
                .on_hover_text("Give every join on the main video track this transition and duration")
                .clicked()
        {
            self.apply_transition_to_all_joins();
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("The transition plays centred on the cut and renders in the preview and the exported MP4.").size(10.5).color(text_3()));
    }

    // ------------------------------------------------------------------
    // Filters
    // ------------------------------------------------------------------

    pub(crate) fn filters_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline to apply a colour filter. Filters render in the preview and in the exported MP4.").size(11.0).color(text_3()));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let name = self.project.asset(clip.asset_id).map(|a| a.name.clone()).unwrap_or_default();
        ui.label(egui::RichText::new(truncate_name(&name, 30)).size(12.0).color(text()));
        let cur_name = if clip.filter_id == 0 { "No filter".to_string() } else { filters::look(clip.filter_id).map(|l| l.name).unwrap_or("None").to_string() };
        ui.label(egui::RichText::new(format!("Filter: {cur_name}")).size(10.5).color(text_3()));
        ui.add_space(4.0);
        // 0.4.22 look name search above the category chips, like Effects.
        let mut q = self.filter_search.clone();
        let resp = ui.add(
            egui::TextEdit::singleline(&mut q)
                .hint_text("Search looks")
                .desired_width(ui.available_width()),
        );
        if resp.changed() {
            self.filter_search = q;
        }
        ui.add_space(4.0);
        // 0.4.24 filters::CATEGORIES already starts with "All". Do not add a
        // second "All" chip.
        let cats: Vec<String> = filters::CATEGORIES.iter().map(|s| s.to_string()).collect();
        ScrollArea::horizontal().id_salt("fl_cats").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, cat) in cats.iter().enumerate() {
                    if chip_button(ui, cat, self.filter_cat == i).clicked() {
                        self.filter_cat = i;
                    }
                }
            });
        });
        ui.add_space(5.0);
        let cat_filter = if self.filter_cat == 0 { None } else { filters::CATEGORIES.get(self.filter_cat).copied() };
        let query = self.filter_search.trim().to_ascii_lowercase();
        let list: Vec<u16> = filters::LOOKS
            .iter()
            .filter(|l| cat_filter.map(|c| l.cat == c).unwrap_or(true))
            .filter(|l| query.is_empty() || l.name.to_ascii_lowercase().contains(&query))
            .map(|l| l.id)
            .collect();
        if list.is_empty() {
            ui.label(egui::RichText::new("No look matches this name.").size(11.0).color(text_3()));
        }
        let avail = ui.available_width();
        let cols = 3usize;
        let gap = 4.0;
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(50.0);
        let th = (tw * 0.72).floor().max(40.0);
        let mut clicked: Option<u16> = None;
        egui::Grid::new("filter_grid")
            .spacing(Vec2::new(gap, gap))
            .show(ui, |ui| {
                for (idx, id) in list.iter().enumerate() {
                    let fid = *id;
                    let key = format!("filter_{fid}");
                    let tex = tile_texture(self, &ctx, &key, 96, 72, || {
                        let mut img = thumb_base(96, 72, 3);
                        filters::apply_filter_rgba(img.as_mut(), fid, 1.0);
                        img
                    });
                    let lname = filters::look(fid).map(|l| l.name).unwrap_or("");
                    if self.content_tile(ui, Vec2::new(tw, th), &tex, Some(lname), clip.filter_id == fid, lname) {
                        clicked = Some(fid);
                    }
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(fid) = clicked {
            let toggle_off = clip.filter_id == fid;
            self.edit_clip(cid, |c| {
                if toggle_off {
                    c.filter_id = 0;
                } else {
                    c.filter_id = fid;
                    if c.filter_strength < 0.05 {
                        c.filter_strength = 0.85;
                    }
                }
            });
        }
        ui.add_space(6.0);
        section_label(ui, "Strength");
        if clip.filter_id != 0 {
            if let Some(v) = self.slider_row(ui, "Strength", clip.filter_strength, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.filter_strength = v;
                }
                self.after_clip_live_edit();
            }
            if ghost_button(ui, "Remove filter", false).clicked() {
                self.edit_clip(cid, |c| c.filter_id = 0);
            }
        } else {
            ui.label(egui::RichText::new("Click a look to apply it. Fine tune with the Adjust tab on the right.").size(10.5).color(text_3()));
        }
    }

    // ------------------------------------------------------------------
    // Captions
    // ------------------------------------------------------------------

    fn caption_target(&self) -> Option<u64> {
        if let Some(oid) = self.selected_overlay {
            if self.project.overlay(oid).map(|o| o.kind == OverlayKind::Caption).unwrap_or(false) {
                return Some(oid);
            }
        }
        self.project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Caption)
            .min_by(|a, b| (a.start - self.playhead).abs().total_cmp(&(b.start - self.playhead).abs()))
            .map(|o| o.id)
    }

    pub(crate) fn captions_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut text = self.caption_input.clone();
        let r = ui.add(
            egui::TextEdit::singleline(&mut text)
                .hint_text("Type caption text")
                .desired_width(ui.available_width()),
        );
        if r.changed() {
            self.caption_input = text;
        }
        if primary_button(ui, "Add caption").clicked() {
            let t = self.caption_input.trim().to_string();
            self.add_caption_overlay(if t.is_empty() { "Caption".into() } else { t });
            self.caption_input.clear();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Import .srt", false)
                .on_hover_text("Read a subtitle file and add its lines as captions with the project caption style")
                .clicked()
            {
                self.import_srt_dialog();
            }
            if ghost_button(ui, "Export .srt", false)
                .on_hover_text("Write all captions to a subtitle file")
                .clicked()
            {
                self.export_srt_dialog();
            }
        });
        ui.add_space(6.0);
        section_label(ui, "8 caption styles");
        let target = self.caption_target();
        let target_style = target.and_then(|id| self.project.overlay(id)).map(|o| o.caption_style).unwrap_or(0);
        let avail = ui.available_width();
        let cols = 3usize;
        let gap = 4.0;
        let tw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(48.0);
        let mut picked: Option<u8> = None;
        egui::Grid::new("caption_tpl")
            .spacing(Vec2::new(gap, gap))
            .show(ui, |ui| {
                for (idx, t) in captions::TEMPLATES.iter().enumerate() {
                    let key = format!("caption_style_{}", t.id);
                    let tex = tile_texture(self, &ctx, &key, 96, 52, || captions::preview_image(t.id, 96, 52));
                    let selected = target_style == t.id;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, 46.0), Sense::click());
                    let p = ui.painter_at(rect);
                    rr_fill(&p, rect, 8.0, Color32::from_rgb(22, 22, 26));
                    rr_image(
                        &p,
                        tex.id(),
                        rect.shrink(2.0),
                        6.0,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    let strip = Rect::from_min_max(
                        Pos2::new(rect.left() + 2.0, rect.bottom() - 15.0),
                        Pos2::new(rect.right() - 2.0, rect.bottom() - 2.0),
                    );
                    rr_fill(&p, strip, 3.0, Color32::from_black_alpha(150));
                    p.with_clip_rect(strip).text(
                        strip.center(),
                        Align2::CENTER_CENTER,
                        truncate_name(t.name, 14),
                        FontId::new(8.5, egui::FontFamily::Proportional),
                        Color32::from_rgb(238, 238, 242),
                    );
                    let bc = if selected {
                        bright()
                    } else if resp.hovered() {
                        Color32::from_rgb(124, 124, 130)
                    } else {
                        Color32::from_rgb(52, 52, 58)
                    };
                    rr_stroke(
                        &p,
                        rect,
                        8.0,
                        Stroke::new(if selected { 2.0 } else if resp.hovered() { 1.4 } else { 1.0_f32 }, bc),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        picked = Some(t.id);
                    }
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(tid) = picked {
            // Apply to the target caption. With no caption, add one first.
            let oid = match target {
                Some(id) => id,
                None => {
                    let t = self.caption_input.trim().to_string();
                    self.add_caption_overlay(if t.is_empty() { "Caption".into() } else { t });
                    self.caption_input.clear();
                    self.selected_overlay.unwrap_or(0)
                }
            };
            if oid != 0 {
                self.project.caption_style = tid;
                self.edit_overlay(oid, true, |o| captions::apply_template(o, tid));
                self.status = format!("Caption style: {}", captions::template(tid).map(|t| t.name).unwrap_or(""));
            }
        }
        ui.add_space(6.0);
        // Style picker for the selected (or nearest) caption.
        if let Some(oid) = self.caption_target() {
            let Some(ov) = self.project.overlay(oid).cloned() else { return };
            section_label(ui, "Style");
            // Font picker.
            if self.font_list.is_none() {
                self.font_list = Some(dogcut_core::art::system_fonts());
            }
            let fonts: Vec<(String, String)> = self.font_list.clone().unwrap_or_default();
            let cur_font = if ov.font_name.is_empty() { "Default font".to_string() } else { ov.font_name.clone() };
            egui::ComboBox::from_id_salt("caption_font")
                .selected_text(truncate_name(&cur_font, 18))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    if ui.selectable_label(ov.font_name.is_empty(), "Default font").clicked() {
                        self.edit_overlay(oid, true, |o| {
                            o.font_path.clear();
                            o.font_name.clear();
                        });
                    }
                    for (fname, fpath) in fonts.iter().take(60) {
                        if ui.selectable_label(&ov.font_name == fname, fname).clicked() {
                            let fpath = fpath.clone();
                            let fname = fname.clone();
                            self.edit_overlay(oid, true, |o| {
                                o.font_path = fpath;
                                o.font_name = fname;
                            });
                        }
                    }
                });
            if let Some(v) = self.slider_row(ui, "Size", ov.size * 100.0, 2.5..=12.0, |v| format!("{v:.1}")) {
                self.edit_overlay(oid, false, |o| o.size = (v / 100.0).clamp(0.025, 0.12));
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let palette: [(&str, [u8; 3]); 8] = [
                    ("White", [250, 250, 250]), ("Black", [16, 16, 16]), ("Yellow", [255, 224, 60]), ("Red", [255, 72, 72]),
                    ("Orange", [255, 150, 40]), ("Green", [80, 220, 120]), ("Blue", [96, 176, 255]), ("Pink", [255, 130, 180]),
                ];
                for (n, col) in palette {
                    let active = ov.color == col;
                    let (rect, r) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
                    let p = ui.painter_at(rect);
                    rr_fill(&p, rect, 4.0, Color32::from_rgb(col[0], col[1], col[2]));
                    rr_stroke(&p, rect, 4.0, Stroke::new(if active { 2.0 } else { 1.0_f32 }, if active { bright() } else { shade(70, 70, 72) }));
                    if r.clicked() {
                        self.edit_overlay(oid, true, |o| o.color = col);
                    }
                    r.on_hover_text(n);
                }
            });
            ui.horizontal(|ui| {
                if chip_button(ui, "Outline", ov.stroke_enabled).clicked() {
                    self.edit_overlay(oid, true, |o| o.stroke_enabled = !o.stroke_enabled);
                }
                if chip_button(ui, "Background", ov.bg_enabled).clicked() {
                    self.edit_overlay(oid, true, |o| o.bg_enabled = !o.bg_enabled);
                }
            });
            if ov.stroke_enabled {
                if let Some(v) = self.slider_row(ui, "Outline width", ov.stroke_width, 1.0..=14.0, |v| format!("{v:.0}")) {
                    self.edit_overlay(oid, false, |o| o.stroke_width = v);
                }
            }
            if ov.bg_enabled {
                if let Some(v) = self.slider_row(ui, "Box opacity", ov.bg_opacity * 100.0, 0.0..=100.0, |v| format!("{v:.0}%")) {
                    self.edit_overlay(oid, false, |o| o.bg_opacity = v / 100.0);
                }
            }
            // Position: top, middle or bottom, plus a fine Y slider.
            ui.horizontal(|ui| {
                for (name, y) in [("Top", 0.12f32), ("Middle", 0.5), ("Bottom", 0.88)] {
                    if chip_button(ui, name, (ov.y - y).abs() < 0.035).clicked() {
                        self.edit_overlay(oid, true, |o| o.y = y);
                    }
                }
            });
            if let Some(v) = self.slider_row(ui, "Position Y", ov.y * 100.0, 5.0..=95.0, |v| format!("{v:.0}%")) {
                self.edit_overlay(oid, false, |o| o.y = v / 100.0);
            }
            // One or two lines.
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Lines").size(11.0).color(text_2()));
                if chip_button(ui, "1 line", !ov.caption_two_lines).clicked() {
                    self.edit_overlay(oid, true, |o| o.caption_two_lines = false);
                }
                if chip_button(ui, "2 lines", ov.caption_two_lines).clicked() {
                    self.edit_overlay(oid, true, |o| o.caption_two_lines = true);
                }
            });
            ui.add_space(4.0);
            let mut t = ov.text.clone();
            let tr = ui.add(
                egui::TextEdit::singleline(&mut t)
                    .hint_text("Caption text")
                    .desired_width(ui.available_width()),
            );
            if tr.gained_focus() {
                self.push_undo();
            }
            if tr.changed() {
                if let Some(o) = self.project.overlay_mut(oid) {
                    o.text = t;
                }
                self.after_clip_live_edit();
            }
        } else {
            ui.label(egui::RichText::new("No captions yet. Type text and click Add caption, or pick a style tile.").size(10.5).color(text_3()));
        }
        ui.add_space(6.0);
        section_label(ui, "Subtitle list");
        let mut list: Vec<Overlay> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Caption)
            .cloned()
            .collect();
        list.sort_by(|a, b| a.start.total_cmp(&b.start));
        if list.is_empty() {
            ui.label(egui::RichText::new("No subtitles yet. Type text and click Add caption, pick a style tile, or import an .srt file.").size(10.5).color(text_3()));
        }
        let mut jump: Option<u64> = None;
        let mut del: Option<u64> = None;
        let mut text_edit: Option<(u64, String)> = None;
        for ov in &list {
            Frame::none()
                .fill(shade(24, 24, 25))
                .stroke(Stroke::new(1.0_f32, border_soft()))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(7.0, 5.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{} - {}", format_time(ov.start), format_time(ov.end()))).size(10.0).color(text_2()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if chip_button(ui, "Delete", false).clicked() {
                                del = Some(ov.id);
                            }
                            if chip_button(ui, "Go to", self.selected_overlay == Some(ov.id)).clicked() {
                                jump = Some(ov.id);
                            }
                        });
                    });
                    let mut t = ov.text.replace('\n', " ");
                    let tr = ui.add(
                        egui::TextEdit::singleline(&mut t)
                            .hint_text("Words")
                            .desired_width(ui.available_width())
                            .font(egui::FontId::new(11.0, egui::FontFamily::Proportional)),
                    );
                    if tr.gained_focus() {
                        jump = Some(ov.id);
                    }
                    if tr.changed() {
                        text_edit = Some((ov.id, t));
                    }
                });
            ui.add_space(4.0);
        }
        if let Some((id, text)) = text_edit {
            if let Some(o) = self.project.overlay_mut(id) {
                o.text = text;
            }
            self.after_clip_live_edit();
        }
        if let Some(id) = jump {
            if let Some(o) = self.project.overlay(id) {
                self.playhead = o.start + 0.02;
            }
            self.pause();
            self.select_overlay(Some(id));
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
        if let Some(id) = del {
            self.remove_overlay(id);
        }
        if !list.is_empty() && ghost_button(ui, "Delete current captions", false).clicked() {
            self.delete_all_captions();
        }
        ui.add_space(8.0);
        section_label(ui, "Auto captions");
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::hover());
            let p = ui.painter_at(rect);
            rr_fill(&p, rect, 9.0, shade(40, 40, 42));
            rr_stroke(&p, rect, 9.0, Stroke::new(1.0_f32, border_soft()));
            p.circle_filled(Pos2::new(rect.left() + 9.0, rect.center().y), 5.5, shade(110, 110, 112));
            ui.label(egui::RichText::new("Off").size(11.0).color(text_3()));
        });
        ui.label(egui::RichText::new("Auto captions are off: Windows offline speech recognition is not reliable enough yet.").size(10.0).color(text_3()));
    }
}

#[allow(dead_code)]
fn _keep(_: (&Clip, &egui::Context, &mut Ui)) {}

impl DogCutApp {
    /// 0.4.9 split screen layouts: seven code-drawn tiles.
    pub(crate) fn layouts_panel(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new(
            "Pick a layout. It takes video clips from the selected clip (or the playhead) forward and puts them in equal boxes with thin separators. Each box keeps its own Fit or Fill in the Video tab.",
        ).size(11.0).color(text_3()));
        ui.add_space(6.0);
        let avail = ui.available_width();
        let tw = ((avail - 8.0) / 2.0).max(80.0);
        let mut clicked: Option<u8> = None;
        let defs = dogcut_core::layouts::LAYOUTS;
        let mut i = 0usize;
        while i < defs.len() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for _ in 0..2 {
                    if i >= defs.len() {
                        break;
                    }
                    let def = &defs[i];
                    i += 1;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, 96.0), Sense::click());
                    let p = ui.painter_at(rect);
                    let bg = if resp.hovered() { hover() } else { raised() };
                    rr_fill(&p, rect, 8.0, bg);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let prev_w = (rect.width() - 20.0).max(20.0);
                    let prev_h = prev_w * 9.0 / 16.0;
                    let prev = Rect::from_min_size(
                        Pos2::new(rect.left() + 10.0, rect.top() + 9.0),
                        Vec2::new(prev_w, prev_h),
                    );
                    rr_fill(&p, prev, 3.0, Color32::from_rgb(16, 16, 18));
                    for &c in def.cells {
                        let inset = 1.5;
                        let b = Rect::from_min_max(
                            Pos2::new(prev.left() + c.0 * prev.width() + inset, prev.top() + c.1 * prev.height() + inset),
                            Pos2::new(
                                prev.left() + (c.0 + c.2) * prev.width() - inset,
                                prev.top() + (c.1 + c.3) * prev.height() - inset,
                            ),
                        );
                        rr_fill(&p, b, 2.0, Color32::from_rgb(74, 150, 245));
                    }
                    p.text(
                        Pos2::new(rect.center().x, rect.bottom() - 15.0),
                        Align2::CENTER_CENTER,
                        def.name,
                        FontId::new(12.0, egui::FontFamily::Proportional),
                        text(),
                    );
                    if resp.clicked() {
                        clicked = Some(def.id);
                    }
                }
            });
            ui.add_space(8.0);
        }
        if let Some(id) = clicked {
            self.apply_layout(id);
        }
    }
}
