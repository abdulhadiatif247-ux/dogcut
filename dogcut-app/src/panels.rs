use crate::app::{
    sanitize_name, truncate_name, AssetDrag, DogCutApp, ToolTab,
};
use crate::theme::*;
use dogcut_core::model::{Asset, Clip, KeyMode, OverlayKind, StickerShape, TrackKind, WatermarkMode};
use crate::icons::{draw_icon, Icon};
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
                    .fill(Color32::from_rgb(19, 19, 20))
                    .inner_margin(Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let icon = crate::editor::tool_icon(self.active_tab);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
                    draw_icon(ui.painter(), r.center(), icon, 17.0, TEXT);
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(self.active_tab.title()).size(15.0).strong().color(TEXT));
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
                            ToolTab::Stickers => self.stickers_tab(ui),
                            ToolTab::Effects => self.effects_tab(ui),
                            ToolTab::GreenScreen => self.green_screen_tab(ui),
                            ToolTab::ColorKey => self.color_key_tab(ui),
                            ToolTab::BgRemove => self.bg_remove_tab(ui),
                            ToolTab::Watermark => self.watermark_tab(ui),
                            ToolTab::Silence => self.silence_tab(ui),
                            ToolTab::Transitions => self.transitions_tab(ui),
                            ToolTab::Captions => self.overlay_text_tab(ui, OverlayKind::Caption),
                            ToolTab::Filters => self.filters_tab(ui),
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
            if hovered { Color32::from_rgb(32, 32, 34) } else { Color32::from_rgb(24, 24, 25) },
        );
        rr_stroke(
            &p,
            rect,
            8.0,
            Stroke::new(1.0, if hovered { Color32::from_rgb(104, 104, 106) } else { Color32::from_rgb(60, 60, 62) }),
        );
        let c = if compact {
            Pos2::new(rect.left() + 28.0, rect.center().y)
        } else {
            Pos2::new(rect.center().x, rect.top() + 40.0)
        };
        p.circle_stroke(c, 11.0, Stroke::new(1.6, if hovered { TEXT } else { TEXT_2 }));
        p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], Stroke::new(1.6, if hovered { TEXT } else { TEXT_2 }));
        p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], Stroke::new(1.6, if hovered { TEXT } else { TEXT_2 }));
        if compact {
            p.text(Pos2::new(rect.left() + 50.0, rect.center().y - 8.0), Align2::LEFT_CENTER, title, FontId::new(13.0, egui::FontFamily::Proportional), TEXT);
            p.text(Pos2::new(rect.left() + 50.0, rect.center().y + 9.0), Align2::LEFT_CENTER, subtitle, FontId::new(10.5, egui::FontFamily::Proportional), TEXT_3);
        } else {
            p.text(Pos2::new(rect.center().x, rect.top() + 68.0), Align2::CENTER_CENTER, title, FontId::new(13.5, egui::FontFamily::Proportional), TEXT);
            p.text(Pos2::new(rect.center().x, rect.top() + 90.0), Align2::CENTER_CENTER, subtitle, FontId::new(10.5, egui::FontFamily::Proportional), TEXT_3);
        }
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn asset_list(&mut self, ui: &mut Ui, assets: Vec<Asset>, empty_text: &str) {
        if assets.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(empty_text).size(11.5).color(TEXT_3));
            return;
        }
        let mut add_id = None;
        let mut start_drag: Option<(u64, Pos2)> = None;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for asset in &assets {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click_and_drag());
                    let hovered = resp.hovered();
                    let p = ui.painter_at(rect);
                    rr_fill(&p, rect, 7.0, if hovered { Color32::from_rgb(32, 32, 34) } else { Color32::from_rgb(23, 23, 24) });
                    rr_stroke(&p, rect, 7.0, Stroke::new(1.0, if hovered { Color32::from_rgb(84, 84, 86) } else { BORDER_SOFT }));
                    let thumb_rect = Rect::from_min_size(rect.left_top() + Vec2::new(8.0, 8.0), Vec2::new(72.0, 42.0));
                    rr_fill(&p, thumb_rect, 4.0, Color32::from_rgb(12, 12, 13));
                    if asset.kind == TrackKind::Video {
                        if let Some(tex) = self.thumbs.get(&asset.id).and_then(|v| v.first()).cloned() {
                            rr_image(&p, tex.id(), thumb_rect, 4.0, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else {
                            let c = thumb_rect.center();
                            p.add(egui::Shape::convex_polygon(
                                vec![Pos2::new(c.x - 5.0, c.y - 7.0), Pos2::new(c.x + 8.0, c.y), Pos2::new(c.x - 5.0, c.y + 7.0)],
                                Color32::from_rgb(160, 160, 160),
                                Stroke::NONE,
                            ));
                        }
                    } else {
                        let c = thumb_rect.center();
                        p.circle_filled(c + Vec2::new(-5.0, 7.0), 3.5, Color32::from_rgb(150, 150, 150));
                        p.line_segment([c + Vec2::new(-1.5, 7.0), c + Vec2::new(-1.5, -9.0)], Stroke::new(1.5, Color32::from_rgb(150, 150, 150)));
                        p.line_segment([c + Vec2::new(-1.5, -9.0), c + Vec2::new(8.0, -6.0)], Stroke::new(1.5, Color32::from_rgb(150, 150, 150)));
                    }
                    let kind = if asset.kind == TrackKind::Video { "Video" } else { "Audio" };
                    let info = if asset.kind == TrackKind::Video {
                        format!("{}  ·  {}x{}", kind, asset.width, asset.height)
                    } else {
                        format!("{}  ·  {}", kind, format_short(asset.duration))
                    };
                    p.text(rect.left_top() + Vec2::new(88.0, 19.0), Align2::LEFT_CENTER, truncate_name(&asset.name, 27), FontId::new(12.0, egui::FontFamily::Proportional), TEXT);
                    p.text(rect.left_top() + Vec2::new(88.0, 38.0), Align2::LEFT_CENTER, info, FontId::new(10.0, egui::FontFamily::Proportional), TEXT_3);
                    if hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let resp = resp.on_hover_text("Click to add, or drag it to a track on the timeline");
                    if resp.drag_started() {
                        start_drag = Some((asset.id, ui.ctx().input(|i| i.pointer.interact_pos()).unwrap_or(rect.center())));
                    }
                    if resp.clicked() {
                        add_id = Some(asset.id);
                    }
                }
            });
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
        if self.pending_imports > 0 {
            ui.label(egui::RichText::new(format!("Preparing {} file(s)...", self.pending_imports)).size(11.0).color(TEXT_2));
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
            ui.label(egui::RichText::new(format!("Preparing {} file(s)...", self.pending_imports)).size(11.0).color(TEXT_2));
        }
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
        ui.label(egui::RichText::new(hint).size(10.5).color(TEXT_3));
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
            ui.label(egui::RichText::new("None yet.").size(11.5).color(TEXT_3));
            return;
        }
        for ov in overlays {
            Frame::none()
                .fill(Color32::from_rgb(24, 24, 25))
                .stroke(Stroke::new(1.0, BORDER_SOFT))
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
                                .color(TEXT_3),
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

    fn stickers_tab(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new("Click a shape to add it at the playhead. It stays for 3 seconds. Drag it on the preview to move it.").size(10.5).color(TEXT_3));
        coming_next(ui, Icon::Stickers, "Sticker packs and search are coming next.");
        ui.add_space(6.0);
        let shapes = [
            (StickerShape::Square, "Square"),
            (StickerShape::Circle, "Circle"),
            (StickerShape::Triangle, "Triangle"),
            (StickerShape::Star, "Star"),
        ];
        let mut add = None;
        ui.horizontal_wrapped(|ui| {
            for (shape, label) in shapes {
                if chip_button(ui, label, false).clicked() {
                    add = Some(shape);
                }
            }
        });
        if let Some(shape) = add {
            self.add_sticker_overlay(shape);
        }
        ui.add_space(8.0);
        section_label(ui, "Stickers on video");
        let overlays: Vec<dogcut_core::model::Overlay> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Sticker)
            .cloned()
            .collect();
        if overlays.is_empty() {
            ui.label(egui::RichText::new("No stickers yet.").size(11.5).color(TEXT_3));
            return;
        }
        for ov in overlays {
            let name = match ov.shape {
                StickerShape::Square => "Square",
                StickerShape::Circle => "Circle",
                StickerShape::Triangle => "Triangle",
                StickerShape::Star => "Star",
                StickerShape::AvatarRound => "Avatar: round",
                StickerShape::AvatarCat => "Avatar: cat",
                StickerShape::AvatarBot => "Avatar: robot",
                StickerShape::AvatarStar => "Avatar: star",
            };
            Frame::none()
                .fill(Color32::from_rgb(24, 24, 25))
                .stroke(Stroke::new(1.0, BORDER_SOFT))
                .rounding(Rounding::same(7.0))
                .inner_margin(Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{name}  ·  {:.1}s", ov.duration)).size(12.0).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if chip_button(ui, "Delete", false).clicked() {
                                self.remove_overlay(ov.id);
                            }
                            if chip_button(ui, "Larger", false).clicked() {
                                self.push_undo();
                                if let Some(o) = self.project.overlay_mut(ov.id) {
                                    o.size = (o.size + 0.04).min(0.8);
                                }
                                self.dirty = true;
                                self.auto_save();
                            }
                            if chip_button(ui, "Smaller", false).clicked() {
                                self.push_undo();
                                if let Some(o) = self.project.overlay_mut(ov.id) {
                                    o.size = (o.size - 0.04).max(0.06);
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

    fn effects_tab(&mut self, ui: &mut Ui) {
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline to add an effect.").size(11.5).color(TEXT_3));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let name = self.project.asset(clip.asset_id).map(|a| a.name.clone()).unwrap_or_default();
        ui.label(egui::RichText::new(truncate_name(&name, 30)).size(12.5).color(TEXT));
        ui.label(egui::RichText::new(format!("Blur: {:.1}", clip.blur)).size(11.0).color(TEXT_3));
        ui.add_space(6.0);
        section_label(ui, "Blur");
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Soft blur", (clip.blur - 3.0).abs() < 0.2).clicked() {
                self.edit_clip(cid, |c| c.blur = 3.0);
            }
            if chip_button(ui, "Strong blur", (clip.blur - 8.0).abs() < 0.2).clicked() {
                self.edit_clip(cid, |c| c.blur = 8.0);
            }
            if chip_button(ui, "Clear", clip.blur < 0.05).clicked() {
                self.edit_clip(cid, |c| c.blur = 0.0);
            }
        });
        ui.add_space(8.0);
        section_label(ui, "Contrast");
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "High contrast", (clip.contrast - 1.3).abs() < 0.05).clicked() {
                self.edit_clip(cid, |c| c.contrast = 1.3);
            }
            if chip_button(ui, "Soft contrast", (clip.contrast - 0.85).abs() < 0.05).clicked() {
                self.edit_clip(cid, |c| c.contrast = 0.85);
            }
        });
        ui.add_space(8.0);
        if ghost_button(ui, "Clear effects", false).clicked() {
            self.edit_clip(cid, |c| {
                c.blur = 0.0;
                c.contrast = 1.0;
            });
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Effects are applied in the preview and in the exported MP4.").size(10.5).color(TEXT_3));
        coming_next(ui, Icon::Effects, "More one-click effect presets are coming next.");
    }

    fn green_screen_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove a green screen from the selected clip. Pick the key colour on the preview, then adjust tolerance, edge softness and spill suppression to clean green edges on hair and clothes.",
            )
            .size(10.5)
            .color(TEXT_3),
        );
        ui.add_space(8.0);
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline first.").size(11.5).color(TEXT_3));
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
                ui.label(egui::RichText::new("Key colour").size(10.5).color(TEXT_3));
                ui.label(egui::RichText::new(format!("R {}  G {}  B {}", clip.key_color[0], clip.key_color[1], clip.key_color[2])).size(11.5).color(TEXT_2));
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
            ui.label(egui::RichText::new("Click a pixel in the preview (the green background or a shade of it).").size(10.5).color(TEXT_2));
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
        ui.label(egui::RichText::new("Plain Rust colour math on the preview and in the exported MP4. No AI model.").size(10.5).color(TEXT_3));
    }

    fn key_swatch_static(ui: &mut Ui, color: [u8; 3]) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), Sense::hover());
        let p = ui.painter_at(rect);
        rr_fill(&p, rect, 4.0, Color32::from_rgb(color[0], color[1], color[2]));
        rr_stroke(&p, rect, 4.0, Stroke::new(1.0, Color32::from_rgb(90, 90, 92)));
    }

    fn color_key_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove any solid colour from the selected video clip or photo. Use Pick colour to click the colour on the preview, or set R, G and B by hand.",
            )
            .size(10.5)
            .color(TEXT_3),
        );
        ui.add_space(8.0);
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline first.").size(11.5).color(TEXT_3));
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
            ui.label(egui::RichText::new("Click the colour to remove. Any solid colour works.").size(10.5).color(TEXT_2));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            Self::key_swatch_static(ui, clip.key_color);
            ui.label(egui::RichText::new(format!("R {}  G {}  B {}", clip.key_color[0], clip.key_color[1], clip.key_color[2])).size(11.5).color(TEXT_2));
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
        ui.label(egui::RichText::new("Spill acts on screens with one dominant colour (green, blue or red). The keyer is the same plain Rust code for video and photos. Exported MP4 gets the effect. No AI model.").size(10.5).color(TEXT_3));
    }

    fn bg_remove_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove a plain background with an edge-colour cutout. DogCut samples the colours of the frame edge pixels, builds a colour range and cuts pixels near it, with a soft feather.",
            )
            .size(10.5)
            .color(TEXT_3),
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
            ui.label(egui::RichText::new("Select a clip on the timeline first.").size(11.5).color(TEXT_3));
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
        ui.label(egui::RichText::new("The edge range is rebuilt from each frame, so a clean plain background gives the best result. Raise tolerance to cut more shades, lower it to keep more of the subject.").size(10.5).color(TEXT_3));
    }

    fn watermark_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove a watermark from a fixed area. Draw a box on the preview once, or pick a corner. DogCut places that box once and reuses the same area on every frame.",
            )
            .size(10.5)
            .color(TEXT_3),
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
            ui.label(egui::RichText::new("Drag a rectangle over the watermark in the preview. Release to set it.").size(10.5).color(TEXT_2));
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
            .color(TEXT_3),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Delogo uses the FFmpeg delogo filter: it fills the box from its border. Blur fill blurs nearby pixels over the box. Clone fill copies the neighbouring patch over the box. The box is applied to the video in the exported MP4, before your text and stickers.").size(10.5).color(TEXT_3));
    }

    fn silence_tab(&mut self, ui: &mut Ui) {
        ui.label(
            egui::RichText::new(
                "Remove dead air. Quiet parts below the loudness threshold are cut from the selected clip, and later clips on the same track move left to close the gap.",
            )
            .size(10.5)
            .color(TEXT_3),
        );
        ui.add_space(8.0);
        section_label(ui, "Loudness threshold");
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Keep sound above").size(11.5).color(TEXT_2));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(egui::RichText::new(format!("{:.0} dB", self.silence_threshold_db)).size(11.0).color(TEXT_3));
            });
        });
        let mut db = self.silence_threshold_db;
        let resp = ui.add(egui::Slider::new(&mut db, -60.0..=-10.0).show_value(false).trailing_fill(true));
        if resp.changed() {
            self.silence_threshold_db = db;
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("(-40 dB is a normal quiet room. Use -30 dB for noisy clips, -50 dB for clean recordings.)").size(10.0).color(TEXT_3));
        ui.add_space(10.0);
        section_label(ui, "Selected clip");
        match self.selected_clip.and_then(|cid| self.project.clip(cid).cloned()) {
            Some(clip) => {
                let asset = self.project.asset(clip.asset_id).cloned();
                let name = asset.as_ref().map(|a| a.name.clone()).unwrap_or_default();
                let has_audio = asset.as_ref().map(|a| a.has_audio).unwrap_or(false);
                ui.label(egui::RichText::new(truncate_name(&name, 32)).size(12.0).color(TEXT));
                ui.label(
                    egui::RichText::new(format!(
                        "Length {:.2}s  ·  {}",
                        clip.duration,
                        if has_audio { "has audio" } else { "no audio" }
                    ))
                    .size(10.5)
                    .color(TEXT_3),
                );
                ui.add_space(8.0);
                if !has_audio {
                    ui.label(egui::RichText::new("This clip has no audio. Select an audio clip or a video clip with sound.").size(11.0).color(TEXT_3));
                } else if primary_button(ui, "Remove silent parts").clicked() {
                    self.timed("Remove silent parts", |s| s.remove_silent_parts());
                }
            }
            None => {
                ui.label(egui::RichText::new("Select an audio or video clip on the timeline.").size(11.5).color(TEXT_3));
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Uses 50 ms RMS loudness windows and plain math. No AI model. Undo (Ctrl+Z) brings the clip back.").size(10.5).color(TEXT_3));
    }

    fn transitions_tab(&mut self, ui: &mut Ui) {
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline to add a fade.").size(11.5).color(TEXT_3));
            coming_next(ui, Icon::Transitions, "A full transitions list with preview tiles is coming next. Fade in and fade out work today.");
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let max_fade = ((clip.duration * 0.45) as f32).clamp(0.05, 2.0);
        ui.label(egui::RichText::new(format!("Fade in {:.1}s  ·  Fade out {:.1}s", clip.fade_in, clip.fade_out)).size(11.5).color(TEXT_2));
        ui.add_space(6.0);
        section_label(ui, "Fade in from black");
        ui.horizontal_wrapped(|ui| {
            for secs in [0.5f32, 1.0, 1.5] {
                let active = (clip.fade_in - secs).abs() < 0.05;
                if chip_button(ui, &format!("{secs:.1}s"), active).clicked() {
                    let s = secs.min(max_fade);
                    self.edit_clip(cid, |c| c.fade_in = s);
                }
            }
            if chip_button(ui, "Off", clip.fade_in < 0.01).clicked() {
                self.edit_clip(cid, |c| c.fade_in = 0.0);
            }
        });
        ui.add_space(8.0);
        section_label(ui, "Fade out to black");
        ui.horizontal_wrapped(|ui| {
            for secs in [0.5f32, 1.0, 1.5] {
                let active = (clip.fade_out - secs).abs() < 0.05;
                if chip_button(ui, &format!("{secs:.1}s"), active).clicked() {
                    let s = secs.min(max_fade);
                    self.edit_clip(cid, |c| c.fade_out = s);
                }
            }
            if chip_button(ui, "Off", clip.fade_out < 0.01).clicked() {
                self.edit_clip(cid, |c| c.fade_out = 0.0);
            }
        });
        ui.add_space(8.0);
        if ghost_button(ui, "Clear fades", false).clicked() {
            self.edit_clip(cid, |c| {
                c.fade_in = 0.0;
                c.fade_out = 0.0;
            });
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("A fade works at the start or end of the selected clip. Split first to fade between clips.").size(10.5).color(TEXT_3));
        coming_next(ui, Icon::Transitions, "A full transitions list with preview tiles is coming next.");
    }

    fn filters_tab(&mut self, ui: &mut Ui) {
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline to apply a filter.").size(11.5).color(TEXT_3));
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let name = self.project.asset(clip.asset_id).map(|a| a.name.clone()).unwrap_or_default();
        ui.label(egui::RichText::new(truncate_name(&name, 30)).size(12.5).color(TEXT));
        ui.label(
            egui::RichText::new(format!(
                "Brightness {:+.0}%  ·  Contrast {:.0}%  ·  Saturation {:.0}%",
                clip.brightness * 100.0,
                clip.contrast * 100.0,
                clip.saturation * 100.0
            ))
            .size(10.5)
            .color(TEXT_3),
        );
        ui.add_space(6.0);
        section_label(ui, "Filter presets");
        let presets: [(&str, f32, f32, f32); 6] = [
            ("None", 0.0, 1.0, 1.0),
            ("Black & White", 0.0, 1.0, 0.0),
            ("Noir", 0.0, 1.35, 0.0),
            ("Bright", 0.12, 1.0, 1.0),
            ("Soft", 0.06, 0.85, 1.0),
            ("Vivid", 0.0, 1.1, 1.25),
        ];
        let mut apply = None;
        ui.horizontal_wrapped(|ui| {
            for (label, b, c, s) in presets {
                let active = (clip.brightness - b).abs() < 0.02 && (clip.contrast - c).abs() < 0.02 && (clip.saturation - s).abs() < 0.02;
                if chip_button(ui, label, active).clicked() {
                    apply = Some((b, c, s));
                }
            }
        });
        if let Some((b, c, s)) = apply {
            self.edit_clip(cid, |clip| {
                clip.brightness = b;
                clip.contrast = c;
                clip.saturation = s;
            });
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Fine tune with the Adjust tab on the right. Filters are baked into the exported MP4.").size(10.5).color(TEXT_3));
        coming_next(ui, Icon::Filters, "A bigger filter gallery with preview thumbnails is coming next.");
    }

    // ------------------------------------------------------------------
    // Clip edit helper
    // ------------------------------------------------------------------

    pub(crate) fn edit_clip(&mut self, clip_id: u64, f: impl FnOnce(&mut Clip)) {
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
            ui.label(egui::RichText::new(label).size(11.5).color(TEXT_2));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(egui::RichText::new(fmt(v)).size(11.0).color(TEXT_3));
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
            ui.label(egui::RichText::new(label).size(11.5).color(TEXT_2));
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

/// A calm note with a vector icon for tools that are planned for a later
/// round. No dead buttons: only the note and the icon.
fn coming_next(ui: &mut Ui, icon: Icon, text: &str) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
    let p = ui.painter_at(rect);
    rr_fill(&p, rect, 7.0, Color32::from_rgb(24, 24, 26));
    rr_stroke(&p, rect, 7.0, Stroke::new(1.0, BORDER_SOFT));
    draw_icon(&p, Pos2::new(rect.left() + 22.0, rect.center().y), icon, 17.0, TEXT_3);
    let gal = p.layout(
        text.to_owned(),
        FontId::new(10.5, egui::FontFamily::Proportional),
        TEXT_3,
        (rect.width() - 48.0).max(60.0),
    );
    p.galley(Pos2::new(rect.left() + 40.0, rect.center().y - gal.size().y / 2.0), gal, TEXT_3);
}

#[allow(dead_code)]
fn _keep(_: (Pos2, Rect, Frame, Sense)) {}
