use crate::app::{
    truncate_name, AssetDrag, DogCutApp, ToolTab,
};
use crate::theme::*;
use crate::icons::draw_icon;
use dogcut_core::model::{Asset, Clip, KeyMode, OverlayKind, TrackKind, WatermarkMode};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
use std::ops::RangeInclusive;

impl DogCutApp {
    pub(crate) fn tool_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tool_panel")
            .exact_width(286.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(shade(19, 19, 20))
                    .inner_margin(Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let icon = crate::editor::tool_icon(self.active_tab);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
                    draw_icon(ui.painter(), r.center(), icon, 17.0, text());
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(self.active_tab.title()).size(15.0).strong().color(text()));
                });
                ui.add_space(2.0);
                divider(ui);
                ui.add_space(4.0);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        match self.active_tab {
                            ToolTab::Media => self.media_tab(ui),
                            ToolTab::Audio => self.audio_tab(ui),
                            ToolTab::Text => self.overlay_text_tab(ui, OverlayKind::Text),
                            ToolTab::Stickers => self.stickers_panel(ui),
                            ToolTab::Layout => self.layouts_panel(ui),
                            ToolTab::Effects => self.effects_panel(ui),
                            ToolTab::GreenScreen => self.green_screen_tab(ui),
                            ToolTab::ColorKey => self.color_key_tab(ui),
                            ToolTab::BgRemove => self.bg_remove_tab(ui),
                            ToolTab::Watermark => self.watermark_tab(ui),
                            ToolTab::Silence => self.silence_tab(ui),
                            ToolTab::Transitions => self.transitions_panel(ui),
                            ToolTab::Captions => self.captions_panel(ui),
                            ToolTab::Filters => self.filters_panel(ui),
                        }
                    });
            });
    }

    // ------------------------------------------------------------------
    // Left tool tabs
    // ------------------------------------------------------------------

    fn import_box(&mut self, ui: &mut Ui, title: &str, subtitle: &str, compact: bool) -> bool {
        let h = if compact { 62.0 } else { 124.0 };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
        let p = ui.painter_at(rect);
        let hovered = resp.hovered();
        rr_fill(
            &p,
            rect,
            8.0,
            if hovered { shade(32, 32, 34) } else { shade(24, 24, 25) },
        );
        rr_stroke(
            &p,
            rect,
            8.0,
            Stroke::new(1.0_f32, if hovered { shade(104, 104, 106) } else { shade(60, 60, 62) }),
        );
        let c = if compact {
            Pos2::new(rect.left() + 28.0, rect.center().y)
        } else {
            Pos2::new(rect.center().x, rect.top() + 40.0)
        };
        p.circle_stroke(c, 11.0, Stroke::new(1.6_f32, if hovered { text() } else { text_2() }));
        p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], Stroke::new(1.6_f32, if hovered { text() } else { text_2() }));
        p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], Stroke::new(1.6_f32, if hovered { text() } else { text_2() }));
        if compact {
            p.text(Pos2::new(rect.left() + 50.0, rect.center().y - 8.0), Align2::LEFT_CENTER, title, FontId::new(13.0, egui::FontFamily::Proportional), text());
            p.text(Pos2::new(rect.left() + 50.0, rect.center().y + 9.0), Align2::LEFT_CENTER, subtitle, FontId::new(10.5, egui::FontFamily::Proportional), text_3());
        } else {
            p.text(Pos2::new(rect.center().x, rect.top() + 68.0), Align2::CENTER_CENTER, title, FontId::new(13.5, egui::FontFamily::Proportional), text());
            p.text(Pos2::new(rect.center().x, rect.top() + 90.0), Align2::CENTER_CENTER, subtitle, FontId::new(10.5, egui::FontFamily::Proportional), text_3());
        }
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn asset_list(&mut self, ui: &mut Ui, assets: Vec<Asset>, empty_text: &str) {
        // 0.4.12 media controls: search, Favorites filter, sort.
        let search = egui::TextEdit::singleline(&mut self.media_search)
            .hint_text("Search media...")
            .desired_width(f32::INFINITY)
            .font(egui::FontId::new(11.5, egui::FontFamily::Proportional));
        ui.add(search);
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            if chip_button(ui, "All", !self.media_fav_only).clicked() {
                self.media_fav_only = false;
            }
            if chip_button(ui, "Favorites", self.media_fav_only).clicked() {
                self.media_fav_only = !self.media_fav_only;
            }
            ui.add_space(4.0);
            for (i, label) in ["Name", "Date", "Length"].iter().enumerate() {
                if chip_button(ui, label, self.media_sort == i as u8).clicked() {
                    self.media_sort = i as u8;
                }
            }
        });
        ui.add_space(4.0);
        if assets.is_empty() {
            ui.add_space(2.0);
            ui.label(egui::RichText::new(empty_text).size(11.5).color(text_3()));
            return;
        }
        let q = self.media_search.trim().to_ascii_lowercase();
        let mut list: Vec<Asset> = assets
            .into_iter()
            .filter(|a| q.is_empty() || a.name.to_ascii_lowercase().contains(&q))
            .filter(|a| !self.media_fav_only || self.project.is_favorite(a.id))
            .collect();
        match self.media_sort {
            1 => list.sort_by(|a, b| {
                let ta = std::fs::metadata(&a.path).and_then(|m| m.modified()).ok();
                let tb = std::fs::metadata(&b.path).and_then(|m| m.modified()).ok();
                tb.cmp(&ta).then_with(|| a.name.cmp(&b.name))
            }),
            2 => list.sort_by(|a, b| b.duration.total_cmp(&a.duration).then_with(|| a.name.cmp(&b.name))),
            _ => list.sort_by_key(|a| a.name.to_ascii_lowercase()),
        }
        if list.is_empty() {
            ui.add_space(2.0);
            ui.label(egui::RichText::new("No media matches the search or favorites filter.").size(11.5).color(text_3()));
            return;
        }
        let mut add_id = None;
        let mut start_drag: Option<(u64, Pos2)> = None;
        let mut toggle_fav: Option<u64> = None;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for asset in &list {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click_and_drag());
                    let hovered = resp.hovered();
                    let p = ui.painter_at(rect);
                    rr_fill(&p, rect, 7.0, if hovered { shade(32, 32, 34) } else { shade(23, 23, 24) });
                    rr_stroke(&p, rect, 7.0, Stroke::new(1.0_f32, if hovered { shade(84, 84, 86) } else { border_soft() }));
                    let thumb_rect = Rect::from_min_size(rect.left_top() + Vec2::new(8.0, 8.0), Vec2::new(72.0, 42.0));
                    rr_fill(&p, thumb_rect, 4.0, shade(12, 12, 13));
                    if asset.kind == TrackKind::Video {
                        if let Some(frames) = self.thumbs.get(&asset.id).cloned() {
                            if frames.len() >= 2 {
                                // 0.4.12 filmstrip: up to three frames side by side.
                                let count = frames.len().min(3);
                                let fw = (72.0 - 2.0 * (count as f32 - 1.0)) / count as f32;
                                for (i, tex) in frames.iter().take(count).enumerate() {
                                    let r = Rect::from_min_size(
                                        thumb_rect.left_top() + Vec2::new(i as f32 * (fw + 2.0), 0.0),
                                        Vec2::new(fw, 42.0),
                                    );
                                    rr_image(&p, tex.id(), r, 2.0, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                }
                            } else if let Some(tex) = frames.first() {
                                rr_image(&p, tex.id(), thumb_rect, 4.0, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                            }
                        } else {
                            let c = thumb_rect.center();
                            p.add(egui::Shape::convex_polygon(
                                vec![Pos2::new(c.x - 5.0, c.y - 7.0), Pos2::new(c.x + 8.0, c.y), Pos2::new(c.x - 5.0, c.y + 7.0)],
                                shade(160, 160, 160),
                                Stroke::NONE,
                            ));
                        }
                    } else {
                        let c = thumb_rect.center();
                        p.circle_filled(c + Vec2::new(-5.0, 7.0), 3.5, shade(150, 150, 150));
                        p.line_segment([c + Vec2::new(-1.5, 7.0), c + Vec2::new(-1.5, -9.0)], Stroke::new(1.5_f32, shade(150, 150, 150)));
                        p.line_segment([c + Vec2::new(-1.5, -9.0), c + Vec2::new(8.0, -6.0)], Stroke::new(1.5_f32, shade(150, 150, 150)));
                    }
                    let kind = if asset.kind == TrackKind::Video { "Video" } else { "Audio" };
                    let info = if asset.kind == TrackKind::Video {
                        format!("{}  ·  {}x{}  ·  {}", kind, asset.width, asset.height, format_short(asset.duration))
                    } else {
                        format!("{}  ·  {}", kind, format_short(asset.duration))
                    };
                    p.text(rect.left_top() + Vec2::new(88.0, 19.0), Align2::LEFT_CENTER, truncate_name(&asset.name, 24), FontId::new(12.0, egui::FontFamily::Proportional), text());
                    p.text(rect.left_top() + Vec2::new(88.0, 38.0), Align2::LEFT_CENTER, info, FontId::new(10.0, egui::FontFamily::Proportional), text_3());
                    // 0.4.12 favorite star.
                    let fav = self.project.is_favorite(asset.id);
                    let star_r = Rect::from_center_size(Pos2::new(rect.right() - 15.0, rect.top() + 16.0), Vec2::splat(20.0));
                    let star_resp = ui.interact(star_r, ui.id().with(("fav_star", asset.id)), Sense::click());
                    let star_col = if fav {
                        Color32::from_rgb(250, 204, 21)
                    } else if star_resp.hovered() {
                        text_2()
                    } else {
                        shade(96, 96, 98)
                    };
                    draw_star(&p, star_r.center(), 6.2, star_col, fav);
                    if star_resp.clicked() {
                        toggle_fav = Some(asset.id);
                    }
                    if hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let resp = resp.on_hover_text(if fav { "Favourite. Click to remove the star" } else { "Click to add, drag to a track, or click the star to make it a favourite" });
                    if toggle_fav.is_none() {
                        if resp.drag_started() {
                            start_drag = Some((asset.id, ui.ctx().input(|i| i.pointer.interact_pos()).unwrap_or(rect.center())));
                        }
                        if resp.clicked() {
                            add_id = Some(asset.id);
                        }
                    }
                }
            });
        if let Some(id) = toggle_fav {
            let on = self.project.toggle_favorite(id);
            self.dirty = true;
            self.auto_save();
            self.status = if on { "Added to Favorites".into() } else { "Removed from Favorites".into() };
        }
        if let Some((id, pos)) = start_drag {
            self.asset_drag = Some(AssetDrag { asset_id: id, pos });
        }
        if let Some(id) = add_id {
            self.add_existing_asset(id);
        }
    }

    fn media_tab(&mut self, ui: &mut Ui) {
        let compact = !self.project.assets.is_empty();
        let subtitle = if compact { "Add photos, video, music. Drag to timeline." } else { "Import or drop photos, video and audio here" };
        if self.import_box(ui, "Import", subtitle, compact) {
            self.timed("Import", |s| s.import_dialog(false));
        }
        ui.add_space(4.0);
        if ghost_button(ui, "Import folder", false).on_hover_text("Add every video, photo and audio file in a folder to the media library").clicked() {
            self.timed("Import folder", |s| s.import_folder_dialog());
        }
        if self.pending_imports > 0 {
            ui.label(egui::RichText::new(format!("Preparing {} file(s)...", self.pending_imports)).size(11.0).color(text_2()));
        }
        ui.add_space(6.0);
        section_label(ui, "Media");
        let assets = self.project.assets.clone();
        self.asset_list(ui, assets, "No media yet. Click Import, drop files in this window, or drag a file to a track on the timeline.");
    }

    fn audio_tab(&mut self, ui: &mut Ui) {
        if self.import_box(ui, "Import audio", "MP3, WAV, M4A, AAC, FLAC, OGG", false) {
            self.timed("Import", |s| s.import_dialog(true));
        }
        if self.pending_imports > 0 {
            ui.label(egui::RichText::new(format!("Preparing {} file(s)...", self.pending_imports)).size(11.0).color(text_2()));
        }
        ui.add_space(6.0);
        self.sound_fx_row(ui);
        ui.add_space(6.0);
        section_label(ui, "Audio files");
        let assets: Vec<Asset> = self
            .project
            .assets
            .iter()
            .filter(|a| a.kind == TrackKind::Audio && a.has_audio)
            .cloned()
            .collect();
        self.asset_list(ui, assets, "No audio files yet. Import a song or voice file. It is added to an audio track.");
    }

    /// 0.4.11 sound effects row: code-made effects with preview play and add.
    fn sound_fx_row(&mut self, ui: &mut Ui) {
        section_label(ui, "Sound effects");
        ui.label(
            egui::RichText::new("Code-made sounds. Play to hear, click the card to add at the playhead.")
                .size(10.5)
                .color(text_3()),
        );
        ui.add_space(2.0);
        let mut play_id: Option<usize> = None;
        let mut add_id: Option<usize> = None;
        ScrollArea::horizontal().id_salt("sound_fx_row").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for (i, def) in dogcut_core::sfx::SOUND_FX.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(86.0, 56.0), Sense::click());
                    let p = ui.painter_at(rect);
                    let hot = resp.hovered();
                    rr_fill(&p, rect, 7.0, if hot { shade(38, 38, 41) } else { shade(26, 26, 28) });
                    rr_stroke(&p, rect, 7.0, Stroke::new(1.0_f32, if hot { border() } else { border_soft() }));
                    p.text(
                        Pos2::new(rect.left() + 8.0, rect.top() + 10.0),
                        Align2::LEFT_TOP,
                        truncate_name(def.name, 11),
                        FontId::new(11.0, egui::FontFamily::Proportional),
                        text(),
                    );
                    p.text(
                        Pos2::new(rect.left() + 8.0, rect.bottom() - 10.0),
                        Align2::LEFT_BOTTOM,
                        format!("{:.2}s", def.seconds),
                        FontId::new(9.5, egui::FontFamily::Proportional),
                        text_3(),
                    );
                    let pr = Rect::from_center_size(Pos2::new(rect.right() - 17.0, rect.top() + 17.0), Vec2::splat(20.0));
                    let presp = ui.interact(pr, ui.id().with(("sfx_play", i)), Sense::click());
                    rr_fill(&p, pr, 10.0, if presp.hovered() { shade(64, 64, 68) } else { shade(42, 42, 46) });
                    let tri = vec![
                        Pos2::new(pr.center().x - 3.0, pr.center().y - 4.5),
                        Pos2::new(pr.center().x + 4.5, pr.center().y),
                        Pos2::new(pr.center().x - 3.0, pr.center().y + 4.5),
                    ];
                    p.add(egui::Shape::convex_polygon(tri, text(), Stroke::NONE));
                    if presp.clicked() {
                        play_id = Some(i);
                    } else if resp.clicked() {
                        add_id = Some(i);
                    }
                    if resp.hovered() || presp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    resp.on_hover_text(format!("Add {} at the playhead", def.name));
                    presp.on_hover_text(format!("Play {}", def.name));
                }
            });
        });
        if let Some(i) = play_id {
            self.preview_sfx(i);
        }
        if let Some(i) = add_id {
            self.add_sfx(i);
        }
    }

    fn overlay_text_tab(&mut self, ui: &mut Ui, kind: OverlayKind) {
        let (add_label, hint, placeholder) = match kind {
            OverlayKind::Caption => (
                "Add caption",
                "Manual captions. Type your own words. Each caption starts at the playhead and lasts 3 seconds.",
                "Caption text",
            ),
            _ => (
                "Add text",
                "Adds a text title over the video at the playhead. Type the words below, then drag it on the preview.",
                "Your text",
            ),
        };
        if primary_button(ui, add_label).clicked() {
            self.add_text_overlay(kind);
        }
        ui.add_space(2.0);
        ui.label(egui::RichText::new(hint).size(10.5).color(text_3()));
        ui.add_space(6.0);
        section_label(ui, if kind == OverlayKind::Caption { "Captions" } else { "Text on video" });
        let overlays: Vec<dogcut_core::model::Overlay> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == kind)
            .cloned()
            .collect();
        if overlays.is_empty() {
            ui.label(egui::RichText::new("None yet.").size(11.5).color(text_3()));
            return;
        }
        for ov in overlays {
            Frame::none()
                .fill(shade(24, 24, 25))
                .stroke(Stroke::new(1.0_f32, border_soft()))
                .rounding(Rounding::same(7.0))
                .inner_margin(Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut text = ov.text.clone();
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .hint_text(placeholder)
                            .desired_width(ui.available_width()),
                    );
                    if resp.gained_focus() {
                        self.push_undo();
                    }
                    if resp.changed() {
                        if let Some(o) = self.project.overlay_mut(ov.id) {
                            o.text = text;
                        }
                        self.dirty = true;
                        self.auto_save();
                    }
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}  ·  {:.1}s", format_time(ov.start), ov.duration))
                                .size(10.5)
                                .color(text_3()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if chip_button(ui, "Delete", false).clicked() {
                                self.remove_overlay(ov.id);
                            }
                            if chip_button(ui, "Larger", false).clicked() {
                                self.push_undo();
                                if let Some(o) = self.project.overlay_mut(ov.id) {
                                    o.size = (o.size + 0.015).min(0.35);
                                }
                                self.dirty = true;
                                self.auto_save();
                            }
                            if chip_button(ui, "Smaller", false).clicked() {
                                self.push_undo();
                                if let Some(o) = self.project.overlay_mut(ov.id) {
                                    o.size = (o.size - 0.015).max(0.025);
                                }
                                self.dirty = true;
                                self.auto_save();
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn green_screen_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove a green screen from the selected clip. Pick the key colour on the preview, then adjust tolerance, edge softness and spill suppression to clean green edges on hair and clothes.",
            )
            .size(10.5)
            .color(text_3()),
        );
        ui.add_space(8.0);
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline first.").size(11.5).color(text_3()));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let active = clip.key_mode == KeyMode::Chroma;
        section_label(ui, "Chroma key");
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Green screen on", active).clicked() {
                if active {
                    self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
                } else {
                    self.edit_clip(cid, |c| c.key_mode = KeyMode::Chroma);
                }
            }
            if ghost_button(ui, "Green preset", false).clicked() {
                self.edit_clip(cid, |c| {
                    c.key_mode = KeyMode::Chroma;
                    c.key_color = [0, 177, 64];
                    c.key_tolerance = 0.35;
                    c.key_feather = 0.15;
                    c.key_spill = 0.6;
                });
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            Self::key_swatch_static(ui, clip.key_color);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Key colour").size(10.5).color(text_3()));
                ui.label(egui::RichText::new(format!("R {}  G {}  B {}", clip.key_color[0], clip.key_color[1], clip.key_color[2])).size(11.5).color(text_2()));
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Pick colour from preview", self.pick_color_mode).clicked() {
                if self.pick_color_mode {
                    self.pick_color_mode = false;
                } else {
                    self.begin_pick_color();
                }
            }
        });
        if self.pick_color_mode {
            ui.label(egui::RichText::new("Click a pixel in the preview (the green background or a shade of it).").size(10.5).color(text_2()));
        }
        ui.add_space(8.0);
        section_label(ui, "Adjust");
        if let Some(v) = self.slider_row(ui, "Tolerance", clip.key_tolerance, 0.02..=0.95, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_tolerance = v;
                c.key_mode = KeyMode::Chroma;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.slider_row(ui, "Edge feather", clip.key_feather, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_feather = v;
                c.key_mode = KeyMode::Chroma;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.slider_row(ui, "Spill suppression", clip.key_spill, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_spill = v;
                c.key_mode = KeyMode::Chroma;
            }
            self.after_clip_live_edit();
        }
        ui.add_space(6.0);
        if ghost_button(ui, "Turn off key", false).clicked() {
            self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Plain Rust colour math on the preview and in the exported MP4. No AI model.").size(10.5).color(text_3()));
    }

    fn key_swatch_static(ui: &mut Ui, color: [u8; 3]) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), Sense::hover());
        let p = ui.painter_at(rect);
        rr_fill(&p, rect, 4.0, Color32::from_rgb(color[0], color[1], color[2]));
        rr_stroke(&p, rect, 4.0, Stroke::new(1.0_f32, shade(90, 90, 92)));
    }

    fn color_key_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove any solid colour from the selected video clip or photo. Use Pick colour to click the colour on the preview, or set R, G and B by hand.",
            )
            .size(10.5)
            .color(text_3()),
        );
        ui.add_space(8.0);
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline first.").size(11.5).color(text_3()));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let active = clip.key_mode == KeyMode::Color;
        let is_photo = self.project.asset(clip.asset_id).map(|a| a.is_image).unwrap_or(false);
        section_label(ui, if is_photo { "Colour key (photo)" } else { "Colour key" });
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Remove this colour", active).clicked() {
                if active {
                    self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
                } else {
                    self.edit_clip(cid, |c| c.key_mode = KeyMode::Color);
                }
            }
            if ghost_button(ui, "Pick colour from preview", self.pick_color_mode).clicked() {
                if self.pick_color_mode {
                    self.pick_color_mode = false;
                } else {
                    self.begin_pick_color();
                }
            }
        });
        if self.pick_color_mode {
            ui.label(egui::RichText::new("Click the colour to remove. Any solid colour works.").size(10.5).color(text_2()));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            Self::key_swatch_static(ui, clip.key_color);
            ui.label(egui::RichText::new(format!("R {}  G {}  B {}", clip.key_color[0], clip.key_color[1], clip.key_color[2])).size(11.5).color(text_2()));
        });
        ui.add_space(4.0);
        section_label(ui, "Key colour by hand");
        let channels = ["Red", "Green", "Blue"];
        for (ch, name) in channels.iter().enumerate() {
            let val = clip.key_color[ch] as f32;
            if let Some(v) = self.slider_row(ui, name, val, 0.0..=255.0, |v| format!("{v:.0}")) {
                if let Some(c) = self.project.clip_mut(cid) {
                    c.key_color[ch] = v.round().clamp(0.0, 255.0) as u8;
                    c.key_mode = KeyMode::Color;
                }
                self.after_clip_live_edit();
            }
        }
        ui.add_space(6.0);
        section_label(ui, "Adjust");
        if let Some(v) = self.slider_row(ui, "Tolerance", clip.key_tolerance, 0.02..=0.95, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_tolerance = v;
                c.key_mode = KeyMode::Color;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.slider_row(ui, "Edge feather", clip.key_feather, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_feather = v;
                c.key_mode = KeyMode::Color;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.slider_row(ui, "Spill suppression", clip.key_spill, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_spill = v;
                c.key_mode = KeyMode::Color;
            }
            self.after_clip_live_edit();
        }
        ui.add_space(6.0);
        if ghost_button(ui, "Turn off key", false).clicked() {
            self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Spill acts on screens with one dominant colour (green, blue or red). The keyer is the same plain Rust code for video and photos. Exported MP4 gets the effect. No AI model.").size(10.5).color(text_3()));
    }

    fn bg_remove_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove a plain background with an edge-colour cutout. DogCut samples the colours of the frame edge pixels, builds a colour range and cuts pixels near it, with a soft feather.",
            )
            .size(10.5)
            .color(text_3()),
        );
        ui.add_space(6.0);
        let note = Frame::none()
            .fill(Color32::from_rgb(34, 31, 22))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(8.0, 7.0));
        note.show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Works well on plain or simple backgrounds: a wall, a studio backdrop, the sky. It can fail on busy backgrounds, on strong shadows, or when the subject touches the frame edge. This is plain colour math, not an AI model.",
                )
                .size(10.5)
                .color(Color32::from_rgb(214, 190, 140)),
            );
        });
        ui.add_space(8.0);
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline first.").size(11.5).color(text_3()));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let active = clip.key_mode == KeyMode::Background;
        section_label(ui, "Edge-colour cutout");
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Background remover on", active).clicked() {
                if active {
                    self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
                } else {
                    self.edit_clip(cid, |c| c.key_mode = KeyMode::Background);
                }
            }
            if ghost_button(ui, "Turn off", false).clicked() {
                self.edit_clip(cid, |c| c.key_mode = KeyMode::None);
            }
        });
        ui.add_space(8.0);
        if let Some(v) = self.slider_row(ui, "Colour range (tolerance)", clip.key_tolerance, 0.0..=0.8, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_tolerance = v;
                c.key_mode = KeyMode::Background;
            }
            self.after_clip_live_edit();
        }
        if let Some(v) = self.slider_row(ui, "Feather", clip.key_feather, 0.0..=1.0, |v| format!("{:.0}%", v * 100.0)) {
            if let Some(c) = self.project.clip_mut(cid) {
                c.key_feather = v;
                c.key_mode = KeyMode::Background;
            }
            self.after_clip_live_edit();
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("The edge range is rebuilt from each frame, so a clean plain background gives the best result. Raise tolerance to cut more shades, lower it to keep more of the subject.").size(10.5).color(text_3()));
    }

    fn watermark_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove a watermark from a fixed area. Draw a box on the preview once, or pick a corner. DogCut places that box once and reuses the same area on every frame.",
            )
            .size(10.5)
            .color(text_3()),
        );
        ui.add_space(8.0);
        section_label(ui, "Fill mode");
        let enabled = self.project.watermark_enabled;
        let mode = self.project.watermark_mode;
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Off", !enabled || mode == WatermarkMode::Off).clicked() {
                self.edit_watermark(|p| {
                    p.watermark_enabled = false;
                    p.watermark_mode = WatermarkMode::Off;
                });
                self.status = "Watermark remover off".into();
            }
            if chip_button(ui, "Delogo", enabled && mode == WatermarkMode::Delogo).clicked() {
                self.edit_watermark(|p| {
                    p.watermark_enabled = true;
                    p.watermark_mode = WatermarkMode::Delogo;
                });
                self.status = "Watermark mode: FFmpeg delogo".into();
            }
            if chip_button(ui, "Blur fill", enabled && mode == WatermarkMode::Blur).clicked() {
                self.edit_watermark(|p| {
                    p.watermark_enabled = true;
                    p.watermark_mode = WatermarkMode::Blur;
                });
                self.status = "Watermark mode: blur fill".into();
            }
            if chip_button(ui, "Clone fill", enabled && mode == WatermarkMode::Clone).clicked() {
                self.edit_watermark(|p| {
                    p.watermark_enabled = true;
                    p.watermark_mode = WatermarkMode::Clone;
                });
                self.status = "Watermark mode: clone fill".into();
            }
        });
        ui.add_space(8.0);
        section_label(ui, "Box on the preview");
        ui.horizontal_wrapped(|ui| {
            if ghost_button(ui, "Draw box on preview", self.box_draw_mode).clicked() {
                if self.box_draw_mode {
                    self.box_draw_mode = false;
                    self.box_drag_start = None;
                    self.box_before = None;
                    self.status = "Box drawing cancelled".into();
                } else {
                    self.begin_draw_box();
                }
            }
            if ghost_button(ui, "Clear box", false).clicked() {
                self.box_draw_mode = false;
                self.box_drag_start = None;
                self.box_before = None;
                self.edit_watermark(|p| {
                    p.watermark_enabled = false;
                    p.watermark_mode = WatermarkMode::Off;
                });
                self.status = "Watermark box cleared".into();
            }
        });
        if self.box_draw_mode {
            ui.label(egui::RichText::new("Drag a rectangle over the watermark in the preview. Release to set it.").size(10.5).color(text_2()));
        }
        ui.add_space(4.0);
        let presets: [(&str, [f32; 4]); 4] = [
            ("Top right", [0.78, 0.04, 0.18, 0.12]),
            ("Top left", [0.04, 0.04, 0.18, 0.12]),
            ("Bottom right", [0.78, 0.84, 0.18, 0.12]),
            ("Bottom left", [0.04, 0.84, 0.18, 0.12]),
        ];
        ui.horizontal_wrapped(|ui| {
            for (label, bx) in presets {
                if chip_button(ui, label, false).clicked() {
                    self.edit_watermark(|p| {
                        p.watermark_enabled = true;
                        if p.watermark_mode == WatermarkMode::Off {
                            p.watermark_mode = WatermarkMode::Delogo;
                        }
                        p.watermark_box = bx;
                    });
                    self.box_draw_mode = false;
                    self.status = format!("Watermark box placed: {label}");
                }
            }
        });
        ui.add_space(8.0);
        let bx = self.project.watermark_box;
        ui.label(
            egui::RichText::new(format!(
                "Box: {}% from left, {}% from top, {}% wide, {}% high. Same box on every frame.",
                (bx[0] * 100.0).round(),
                (bx[1] * 100.0).round(),
                (bx[2] * 100.0).round(),
                (bx[3] * 100.0).round()
            ))
            .size(10.5)
            .color(text_3()),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Delogo uses the FFmpeg delogo filter: it fills the box from its border. Blur fill blurs nearby pixels over the box. Clone fill copies the neighbouring patch over the box. The box is applied to the video in the exported MP4, before your text and stickers.").size(10.5).color(text_3()));
    }

    fn silence_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove dead air. Quiet parts below the loudness threshold are cut from the selected clip, and later clips on the same track move left to close the gap.",
            )
            .size(10.5)
            .color(text_3()),
        );
        ui.add_space(8.0);
        section_label(ui, "Loudness threshold");
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Keep sound above").size(11.5).color(text_2()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(egui::RichText::new(format!("{:.0} dB", self.silence_threshold_db)).size(11.0).color(text_3()));
            });
        });
        let mut db = self.silence_threshold_db;
        let resp = ui.add(egui::Slider::new(&mut db, -60.0..=-10.0).show_value(false).trailing_fill(true));
        if resp.changed() {
            self.silence_threshold_db = db;
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("(-40 dB is a normal quiet room. Use -30 dB for noisy clips, -50 dB for clean recordings.)").size(10.0).color(text_3()));
        ui.add_space(10.0);
        section_label(ui, "Selected clip");
        match self.selected_clip.and_then(|cid| self.project.clip(cid).cloned()) {
            Some(clip) => {
                let asset = self.project.asset(clip.asset_id).cloned();
                let name = asset.as_ref().map(|a| a.name.clone()).unwrap_or_default();
                let has_audio = asset.as_ref().map(|a| a.has_audio).unwrap_or(false);
                ui.label(egui::RichText::new(truncate_name(&name, 32)).size(12.0).color(text()));
                ui.label(
                    egui::RichText::new(format!(
                        "Length {:.2}s  ·  {}",
                        clip.duration,
                        if has_audio { "has audio" } else { "no audio" }
                    ))
                    .size(10.5)
                    .color(text_3()),
                );
                ui.add_space(8.0);
                if !has_audio {
                    ui.label(egui::RichText::new("This clip has no audio. Select an audio clip or a video clip with sound.").size(11.0).color(text_3()));
                } else if primary_button(ui, "Remove silent parts").clicked() {
                    self.timed("Remove silent parts", |s| s.remove_silent_parts());
                }
            }
            None => {
                ui.label(egui::RichText::new("Select an audio or video clip on the timeline.").size(11.5).color(text_3()));
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Uses 50 ms RMS loudness windows and plain math. No AI model. Undo (Ctrl+Z) brings the clip back.").size(10.5).color(text_3()));
    }

    // ------------------------------------------------------------------
    // Clip edit helper
    // ------------------------------------------------------------------

    pub(crate) fn edit_clip(&mut self, clip_id: u64, f: impl FnOnce(&mut Clip)) {
        if self.project.clip_locked(clip_id) {
            self.status = "Track is locked".into();
            return;
        }
        self.push_undo();
        if let Some(c) = self.project.clip_mut(clip_id) {
            f(c);
        }
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.sync_audio_if_playing();
        self.auto_save();
    }

    pub(crate) fn after_clip_live_edit(&mut self) {
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.sync_audio_if_playing();
        self.auto_save();
    }

    /// Slider with label and value. Pushes one undo step when a drag starts
    /// (or when the track is clicked), and returns the new value when changed.
    pub(crate) fn slider_row<F: Fn(f32) -> String>(
        &mut self,
        ui: &mut Ui,
        label: &str,
        value: f32,
        range: RangeInclusive<f32>,
        fmt: F,
    ) -> Option<f32> {
        let mut v = value.clamp(*range.start(), *range.end());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(11.5).color(text_2()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(egui::RichText::new(fmt(v)).size(11.0).color(text_3()));
            });
        });
        let resp = ui.add(
            egui::Slider::new(&mut v, range)
                .show_value(false)
                .trailing_fill(true),
        );
        if resp.drag_started() || (resp.changed() && !resp.dragged()) {
            self.push_undo();
        }
        if resp.changed() {
            Some(v)
        } else {
            None
        }
    }

    /// Slider with a type-in number box (0.3.2). The box sits on the label
    /// row on the right; drag or type to change. Returns the new value.
    pub(crate) fn num_slider_row(
        &mut self,
        ui: &mut Ui,
        label: &str,
        value: f32,
        range: RangeInclusive<f32>,
        step: f32,
        decimals: usize,
        suffix: &str,
    ) -> Option<f32> {
        let lo = *range.start();
        let hi = *range.end();
        let mut v = value.clamp(lo, hi);
        let mut num = v;
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(11.5).color(text_2()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let dv = ui.add(
                    egui::DragValue::new(&mut num)
                        .range(lo..=hi)
                        .speed(step)
                        .max_decimals(decimals)
                        .suffix(suffix),
                );
                if dv.changed() && (num - v).abs() > 1e-6 {
                    v = num.clamp(lo, hi);
                    changed = true;
                }
            });
        });
        let resp = ui.add(
            egui::Slider::new(&mut v, range)
                .show_value(false)
                .trailing_fill(true),
        );
        if resp.drag_started() || (resp.changed() && !resp.dragged()) {
            self.push_undo();
        }
        if resp.changed() {
            changed = true;
        }
        if changed {
            Some(v)
        } else {
            None
        }
    }
}


#[allow(dead_code)]
fn _keep(_: (Pos2, Rect, Frame, Sense)) {}

/// Filled or outline five-point star for the media Favorites button.
fn draw_star(p: &egui::Painter, c: Pos2, r: f32, col: Color32, filled: bool) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rr = if i % 2 == 0 { r } else { r * 0.45 };
        pts.push(Pos2::new(c.x + a.cos() * rr, c.y + a.sin() * rr));
    }
    if filled {
        p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    } else {
        let mut closed = pts.clone();
        closed.push(pts[0]);
        p.add(egui::Shape::line(closed, Stroke::new(1.2_f32, col)));
    }
}
