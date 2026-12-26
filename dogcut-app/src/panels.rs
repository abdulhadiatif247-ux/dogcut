use crate::app::{
    sanitize_name, truncate_name, DogCutApp, InspectorTab, ToolTab,
};
use crate::theme::*;
use dogcut_core::model::{Asset, Clip, OverlayKind, StickerShape, TrackKind};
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
                ui.label(egui::RichText::new(self.active_tab.label()).size(15.0).strong().color(TEXT));
                ui.add_space(2.0);
                divider(ui);
                ui.add_space(4.0);
                match self.active_tab {
                    ToolTab::Media => self.media_tab(ui),
                    ToolTab::Audio => self.audio_tab(ui),
                    ToolTab::Text => self.overlay_text_tab(ui, OverlayKind::Text),
                    ToolTab::Stickers => self.stickers_tab(ui),
                    ToolTab::Effects => self.effects_tab(ui),
                    ToolTab::Transitions => self.transitions_tab(ui),
                    ToolTab::Captions => self.overlay_text_tab(ui, OverlayKind::Caption),
                    ToolTab::Filters => self.filters_tab(ui),
                }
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
        p.rect_filled(
            rect,
            Rounding::same(8.0),
            if hovered { Color32::from_rgb(32, 32, 34) } else { Color32::from_rgb(24, 24, 25) },
        );
        p.rect_stroke(
            rect,
            Rounding::same(8.0),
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
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for asset in &assets {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
                    let hovered = resp.hovered();
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, Rounding::same(7.0), if hovered { Color32::from_rgb(32, 32, 34) } else { Color32::from_rgb(23, 23, 24) });
                    p.rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0, if hovered { Color32::from_rgb(84, 84, 86) } else { BORDER_SOFT }));
                    let thumb_rect = Rect::from_min_size(rect.left_top() + Vec2::new(8.0, 8.0), Vec2::new(72.0, 42.0));
                    p.rect_filled(thumb_rect, Rounding::same(4.0), Color32::from_rgb(12, 12, 13));
                    if asset.kind == TrackKind::Video {
                        if let Some(tex) = self.thumbs.get(&asset.id).and_then(|v| v.first()).cloned() {
                            p.image(tex.id(), thumb_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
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
                    let resp = resp.on_hover_text("Click to add to the timeline");
                    if resp.clicked() {
                        add_id = Some(asset.id);
                    }
                }
            });
        if let Some(id) = add_id {
            self.add_existing_asset(id);
        }
    }

    fn media_tab(&mut self, ui: &mut Ui) {
        let compact = !self.project.assets.is_empty();
        let subtitle = if compact { "Add video or audio files" } else { "Drag and drop video or audio files here" };
        if self.import_box(ui, "Import", subtitle, compact) {
            self.timed("Import", |s| s.import_dialog(false));
        }
        if self.pending_imports > 0 {
            ui.label(egui::RichText::new(format!("Preparing {} file(s)...", self.pending_imports)).size(11.0).color(TEXT_2));
        }
        ui.add_space(6.0);
        section_label(ui, "Media");
        let assets = self.project.assets.clone();
        self.asset_list(ui, assets, "No media yet. Click Import or drop files in this window, then click a file to add it to the timeline.");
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
                "Adds a text title over the video at the playhead. Type the words below.",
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
        ui.label(egui::RichText::new("Click a shape to add it at the playhead. It stays for 3 seconds.").size(10.5).color(TEXT_3));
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
    }

    fn transitions_tab(&mut self, ui: &mut Ui) {
        let Some(cid) = self.selected_clip else {
            ui.label(egui::RichText::new("Select a clip on the timeline to add a fade.").size(11.5).color(TEXT_3));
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

    // ------------------------------------------------------------------
    // Right inspector
    // ------------------------------------------------------------------

    pub(crate) fn inspector_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector")
            .exact_width(296.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(Color32::from_rgb(19, 19, 20))
                    .inner_margin(Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                match self.selected_clip {
                    None => self.inspector_details(ui),
                    Some(cid) => self.inspector_clip(ui, cid),
                }
            });
    }

    fn detail_row(ui: &mut Ui, label: &str, value: &str) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(11.5).color(TEXT_3));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(egui::RichText::new(value).size(11.5).color(TEXT_2));
            });
        });
        ui.add_space(2.0);
    }

    fn inspector_details(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new("Details").size(15.0).strong().color(TEXT));
        ui.add_space(2.0);
        divider(ui);
        ui.add_space(6.0);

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
                    ui.label(egui::RichText::new("Name").size(10.5).color(TEXT_3));
                    ui.label(egui::RichText::new(truncate_name(&self.project.name, 30)).size(13.5).color(TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if chip_button(ui, "Modify", false).clicked() {
                        self.name_buf = self.project.name.clone();
                        self.renaming = true;
                    }
                });
            });
        }
        ui.add_space(8.0);

        let path_text = self
            .project_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "Not saved yet".into());
        ui.label(egui::RichText::new("Path").size(10.5).color(TEXT_3));
        ui.add(egui::Label::new(egui::RichText::new(truncate_name(&path_text, 40)).size(11.0).color(TEXT_2)).wrap());
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(6.0);

        Self::detail_row(ui, "Imported media", &self.project.assets.len().to_string());
        let text_count = self.project.overlays.iter().filter(|o| o.kind != OverlayKind::Sticker).count();
        let sticker_count = self.project.overlays.iter().filter(|o| o.kind == OverlayKind::Sticker).count();
        Self::detail_row(ui, "Text and captions", &text_count.to_string());
        Self::detail_row(ui, "Stickers", &sticker_count.to_string());
        divider(ui);
        ui.add_space(4.0);
        Self::detail_row(ui, "Resolution", &format!("{} x {}", self.project.width, self.project.height));
        Self::detail_row(ui, "Frame rate", &format!("{} fps", self.project.fps));
        Self::detail_row(ui, "Aspect ratio", "Original (source)");
        Self::detail_row(ui, "Duration", &format_time(self.total_duration()));
        ui.add_space(4.0);
        divider(ui);
        ui.add_space(4.0);
        Self::detail_row(ui, "Preview", "720p, source fps up to 30");
        Self::detail_row(ui, "Export quality", "H.264 CRF 16, AAC 192k");
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Export keeps the source resolution and frame rate. No watermark is ever added.")
                .size(10.5)
                .color(TEXT_3),
        );

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Save project", false).clicked() {
                self.timed("Save project", |s| s.save_project(false));
            }
            if ghost_button(ui, "Back to home", false).clicked() {
                self.timed("Back to menu", |s| s.back_to_home());
            }
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Select a clip on the timeline to edit its video, audio, speed, animation and adjust settings.").size(10.5).color(TEXT_3));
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

    fn inspector_clip(&mut self, ui: &mut Ui, cid: u64) {
        let Some(clip) = self.project.clip(cid).cloned() else {
            self.selected_clip = None;
            return;
        };
        let asset = self.project.asset(clip.asset_id).cloned();

        // Tabs: Video | Audio | Speed | Animation | Adjust
        ui.horizontal(|ui| {
            for (tab, label) in [
                (InspectorTab::Video, "Video"),
                (InspectorTab::Audio, "Audio"),
                (InspectorTab::Speed, "Speed"),
                (InspectorTab::Animation, "Animation"),
                (InspectorTab::Adjust, "Adjust"),
            ] {
                if chip_button(ui, label, self.inspector_tab == tab).clicked() {
                    self.timed("Inspector tab", |s| {
                        s.inspector_tab = tab;
                    });
                }
            }
        });
        ui.add_space(4.0);
        divider(ui);
        ui.add_space(6.0);

        ui.label(egui::RichText::new(truncate_name(&asset.as_ref().map(|a| a.name.clone()).unwrap_or_default(), 32)).size(12.5).color(TEXT));
        ui.label(
            egui::RichText::new(format!(
                "Starts {}  ·  Length {}  ·  Source in {}",
                format_time(clip.start),
                format_time(clip.duration),
                format_time(clip.in_point)
            ))
            .size(10.5)
            .color(TEXT_3),
        );
        ui.add_space(8.0);

        match self.inspector_tab {
            InspectorTab::Video => {
                section_label(ui, "Transform");
                if let Some(v) = self.slider_row(ui, "Scale", clip.scale, 0.2..=2.0, |v| format!("{:.0}%", v * 100.0)) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.scale = v;
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.slider_row(ui, "Position X", clip.pos_x, -0.5..=0.5, |v| format!("{:+.0}%", v * 100.0)) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.pos_x = v;
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.slider_row(ui, "Position Y", clip.pos_y, -0.5..=0.5, |v| format!("{:+.0}%", v * 100.0)) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.pos_y = v;
                    }
                    self.after_clip_live_edit();
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ghost_button(ui, "Reset transform", false).clicked() {
                        self.edit_clip(cid, |c| {
                            c.scale = 1.0;
                            c.pos_x = 0.0;
                            c.pos_y = 0.0;
                        });
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new("100% scale fills the frame. Use the timeline to trim the clip edges.").size(10.5).color(TEXT_3));
            }
            InspectorTab::Audio => {
                let has_audio = asset.as_ref().map(|a| a.has_audio).unwrap_or(false);
                if !has_audio {
                    ui.label(egui::RichText::new("This file has no audio stream.").size(11.5).color(TEXT_3));
                } else {
                    section_label(ui, "Clip volume");
                    if let Some(v) = self.slider_row(ui, "Volume", clip.volume, 0.0..=2.0, |v| format!("{:.0}%", v * 100.0)) {
                        if let Some(c) = self.project.clip_mut(cid) {
                            c.volume = v;
                        }
                        self.after_clip_live_edit();
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if chip_button(ui, "Mute", clip.volume < 0.01).clicked() {
                            self.edit_clip(cid, |c| c.volume = 0.0);
                        }
                        if chip_button(ui, "100%", (clip.volume - 1.0).abs() < 0.01).clicked() {
                            self.edit_clip(cid, |c| c.volume = 1.0);
                        }
                        if chip_button(ui, "200%", (clip.volume - 2.0).abs() < 0.01).clicked() {
                            self.edit_clip(cid, |c| c.volume = 2.0);
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("0% is silent. 100% is the original level. 200% is +6 dB.").size(10.5).color(TEXT_3));
                }
            }
            InspectorTab::Speed => {
                section_label(ui, "Playback speed");
                ui.label(
                    egui::RichText::new(format!(
                        "{:.2}x  ·  Length {:.2}s  ·  Source used {:.2}s",
                        clip.speed,
                        clip.duration,
                        clip.source_span()
                    ))
                    .size(11.5)
                    .color(TEXT_2),
                );
                ui.add_space(4.0);
                let mut v = clip.speed;
                let resp = ui.add(
                    egui::Slider::new(&mut v, 0.25..=4.0)
                        .show_value(false)
                        .trailing_fill(true),
                );
                if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                    let new_speed = (v * 20.0).round() / 20.0;
                    if (new_speed - clip.speed).abs() > 0.001 {
                        self.apply_speed(cid, new_speed);
                    }
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for speed in [0.5f32, 1.0, 1.5, 2.0] {
                        let active = (clip.speed - speed).abs() < 0.02;
                        if chip_button(ui, &format!("{speed:.1}x"), active).clicked() {
                            self.apply_speed(cid, speed);
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new("The clip becomes shorter or longer, but keeps the same source frames. Audio follows the speed.").size(10.5).color(TEXT_3));
            }
            InspectorTab::Animation => {
                let max_fade = ((clip.duration * 0.45) as f32).clamp(0.05, 2.0);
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
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Fade in and fade out go to black. It shows in the preview and in the export.").size(10.5).color(TEXT_3));
            }
            InspectorTab::Adjust => {
                section_label(ui, "Picture");
                if let Some(v) = self.slider_row(ui, "Brightness", clip.brightness, -0.5..=0.5, |v| format!("{:+.0}%", v * 100.0)) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.brightness = v;
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.slider_row(ui, "Contrast", clip.contrast, 0.5..=1.5, |v| format!("{:.0}%", v * 100.0)) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.contrast = v;
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.slider_row(ui, "Saturation", clip.saturation, 0.0..=2.0, |v| format!("{:.0}%", v * 100.0)) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.saturation = v;
                    }
                    self.after_clip_live_edit();
                }
                if let Some(v) = self.slider_row(ui, "Blur", clip.blur, 0.0..=10.0, |v| format!("{v:.1}")) {
                    if let Some(c) = self.project.clip_mut(cid) {
                        c.blur = v;
                    }
                    self.after_clip_live_edit();
                }
                ui.add_space(6.0);
                if ghost_button(ui, "Reset adjust", false).clicked() {
                    self.edit_clip(cid, |c| {
                        c.brightness = 0.0;
                        c.contrast = 1.0;
                        c.saturation = 1.0;
                        c.blur = 0.0;
                    });
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Use the Filters tab on the left for one-click presets.").size(10.5).color(TEXT_3));
            }
        }

        ui.add_space(12.0);
        divider(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Split at playhead", false).clicked() {
                self.timed("Split", |s| s.split_selected());
            }
            if ghost_button(ui, "Delete clip", false).clicked() {
                self.timed("Delete clip", |s| s.delete_selected());
            }
        });
    }

    fn after_clip_live_edit(&mut self) {
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.sync_audio_if_playing();
        self.auto_save();
    }

    /// Slider with label and value. Pushes one undo step when a drag starts
    /// (or when the track is clicked), and returns the new value when changed.
    fn slider_row<F: Fn(f32) -> String>(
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
}

#[allow(dead_code)]
fn _keep(_: (Pos2, Rect, Frame, Sense)) {}
