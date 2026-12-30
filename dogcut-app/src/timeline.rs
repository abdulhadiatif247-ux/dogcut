use crate::app::{
    truncate_name, ClipHit, DogCutApp, DragMode, DragState, OverlayDrag, ToolTab, EDGE, HEADER_W,
    RULER_H, TRACK_GAP, TRACK_H,
};
use crate::theme::*;
use crate::icons::{draw_icon, icon_button, icon_menu_row, Icon};
use dogcut_core::model::{Clip, Overlay, OverlayKind, StickerShape, TrackKind};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    Sense, Stroke, Ui, Vec2,
};

impl DogCutApp {
    pub(crate) fn timeline_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline_panel")
            .exact_height(342.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(shade(17, 17, 18))
                    .inner_margin(Margin::symmetric(10.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if icon_button(ui, Icon::Scissors, Vec2::splat(28.0), false, "Split at playhead (S)").clicked() {
                        self.timed("Split", |s| s.split_selected());
                    }
                    if icon_button(ui, Icon::Trash, Vec2::splat(28.0), false, "Delete selected clip (Del)").clicked() {
                        self.timed("Delete clip", |s| s.delete_selection());
                    }
                    if icon_button(ui, Icon::SplitAll, Vec2::splat(28.0), false, "Split all unlocked tracks at playhead").clicked() {
                        self.timed("Split all", |s| s.split_all_at_playhead());
                    }
                    if icon_button(ui, Icon::Duplicate, Vec2::splat(28.0), false, "Duplicate selected clip (Ctrl+D)").clicked() {
                        self.duplicate_selected();
                    }
                    ui.add_space(2.0);
                    if icon_button(ui, Icon::Undo, Vec2::splat(28.0), false, "Undo (Ctrl+Z)").clicked() {
                        self.undo();
                    }
                    if icon_button(ui, Icon::Redo, Vec2::splat(28.0), false, "Redo (Ctrl+Y)").clicked() {
                        self.redo();
                    }
                    ui.add_space(2.0);
                    if icon_button(ui, Icon::VideoPlus, Vec2::splat(28.0), false, "Add video track").clicked() {
                        self.pause();
                        self.push_undo();
                        let idx = self.project.add_track(TrackKind::Video);
                        self.status = format!("Added video track {}", self.project.tracks[idx].name);
                        self.auto_save();
                    }
                    if icon_button(ui, Icon::AudioPlus, Vec2::splat(28.0), false, "Add audio track").clicked() {
                        self.pause();
                        self.push_undo();
                        let idx = self.project.add_track(TrackKind::Audio);
                        self.status = format!("Added audio track {}", self.project.tracks[idx].name);
                        self.auto_save();
                    }
                    ui.add_space(2.0);
                    let snap_tip = if self.snap { "Snap on: clips snap to playhead, clip edges and timeline ends" } else { "Snap off" };
                    if icon_button(ui, Icon::Snap, Vec2::splat(28.0), self.snap, snap_tip).clicked() {
                        self.snap = !self.snap;
                        self.status = if self.snap { "Snap on".into() } else { "Snap off".into() };
                    }
                    let beat_resp = ui
                        .selectable_label(self.snap_beats, egui::RichText::new("B").size(12.0).strong())
                        .on_hover_text("Snap to beats: clips and playhead snap to the blue B markers from Detect beats");
                    if beat_resp.clicked() {
                        self.snap_beats = !self.snap_beats;
                        self.status = if self.snap_beats { "Snap to beats on".into() } else { "Snap to beats off".into() };
                    }
                    ui.add_space(2.0);
                    // 0.4.9: voiceover microphone button with live level and stop.
                    let rec = self.voice_rec.is_some();
                    if icon_button(ui, Icon::Mic, Vec2::splat(28.0), rec, "Record voiceover from the default microphone").clicked() {
                        self.toggle_voiceover();
                    }
                    if rec {
                        let (mrect, _) = ui.allocate_exact_size(Vec2::new(46.0, 12.0), Sense::hover());
                        let mp = ui.painter_at(mrect);
                        rr_fill(&mp, mrect, 3.0, shade(44, 30, 32));
                        let w = (mrect.width() - 2.0) * self.voice_level.clamp(0.0, 1.0);
                        if w > 1.0 {
                            let fill = Rect::from_min_size(mrect.left_top() + Vec2::new(1.0, 1.0), Vec2::new(w, mrect.height() - 2.0));
                            rr_fill(&mp, fill, 2.0, Color32::from_rgb(236, 62, 74));
                        }
                        if icon_button(ui, Icon::Close, Vec2::new(28.0, 28.0), true, "Stop recording and add the voiceover clip").clicked() {
                            self.stop_voiceover();
                        }
                    }
                    ui.add_space(2.0);
                    // 0.4.9: export In and Out points.
                    if icon_button(ui, Icon::ArrowLeft, Vec2::splat(28.0), self.export_in.is_some(), "Set In point at playhead").clicked() {
                        self.export_in = Some(self.playhead);
                        self.status = format!("In point set at {}", crate::theme::format_time(self.playhead));
                    }
                    if icon_button(ui, Icon::ArrowRight, Vec2::splat(28.0), self.export_out.is_some(), "Set Out point at playhead").clicked() {
                        self.export_out = Some(self.playhead);
                        self.status = format!("Out point set at {}", crate::theme::format_time(self.playhead));
                    }
                    if self.export_in.is_some() || self.export_out.is_some() {
                        let txt = format!(
                            "{} - {}",
                            self.export_in.map(crate::theme::format_time).unwrap_or_else(|| "0:00".into()),
                            self.export_out.map(crate::theme::format_time).unwrap_or_else(|| "end".into())
                        );
                        ui.label(egui::RichText::new(txt).size(10.5).color(text_3()));
                        if ui.small_button("x").on_hover_text("Clear In and Out points").clicked() {
                            self.export_in = None;
                            self.export_out = None;
                        }
                    }
                    let range_btn = if self.export_ranges.is_empty() { "+ Add range".to_string() } else { format!("+ Add range ({})", self.export_ranges.len()) };
                    if ui.small_button(range_btn).on_hover_text("Add the current In and Out range to the batch export list in the Export window").clicked() {
                        self.add_export_range();
                    }
                    ui.add_space(2.0);
                    if icon_button(ui, Icon::Mixer, Vec2::splat(28.0), self.show_mixer, "Audio mixer: track Mute, Solo, Volume, level and Master LUFS").clicked() {
                        self.show_mixer = !self.show_mixer;
                    }
                    if icon_button(ui, Icon::Settings, Vec2::splat(28.0), self.show_settings, "Project settings: resolution, frame rate, background").clicked() {
                        self.show_settings = !self.show_settings;
                    }
                    if icon_button(ui, Icon::Ripple, Vec2::splat(28.0), false, "Ripple delete: delete selected clip and close the gap").clicked() {
                        self.ripple_delete_selected();
                    }
                    if icon_button(ui, Icon::Marker, Vec2::splat(28.0), false, "Add marker at playhead (M)").clicked() {
                        self.add_marker_at_playhead();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Fit, Vec2::splat(28.0), false, "Zoom to fit project").clicked() {
                            self.fit_timeline();
                        }
                        ui.add_space(2.0);
                        if icon_button(ui, Icon::Plus, Vec2::splat(28.0), false, "Zoom in timeline").clicked() {
                            let z = self.zoom * 1.25;
                            self.set_timeline_zoom(z);
                        }
                        let mut z = self.zoom;
                        ui.spacing_mut().slider_width = 108.0;
                        ui.add(
                            egui::Slider::new(&mut z, 4.0..=120.0)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                        if (z - self.zoom).abs() > 1e-4 {
                            self.set_timeline_zoom(z);
                        }
                        if icon_button(ui, Icon::Minus, Vec2::splat(28.0), false, "Zoom out timeline").clicked() {
                            let z = self.zoom * 0.8;
                            self.set_timeline_zoom(z);
                        }
                    });
                });
                ui.add_space(3.0);
                self.draw_timeline(ui);
            });
    }

    /// Quick menu for a clip (right-click on the timeline).
    pub(crate) fn clip_menu(&mut self, ctx: &egui::Context) {
        let Some((clip_id, pos)) = self.clip_menu else {
            return;
        };
        let Some(clip) = self.project.clip(clip_id).cloned() else {
            self.clip_menu = None;
            return;
        };
        let asset_kind_video = self.project.asset(clip.asset_id).map(|a| a.kind);
        let has_audio = self
            .project
            .asset(clip.asset_id)
            .map(|a| a.has_audio && a.kind == TrackKind::Video)
            .unwrap_or(false);
        let screen = ctx.screen_rect();
        let menu_pos = Pos2::new(
            pos.x.min(screen.right() - 200.0).max(6.0),
            pos.y.min(screen.bottom() - 240.0).max(6.0),
        );
        let mut act: Option<&str> = None;
        let mut color_act: Option<u8> = None;
        let area = egui::Area::new(egui::Id::new("dogcut_clip_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(5.0))
                    .show(ui, |ui| {
                        ui.set_width(190.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if icon_menu_row(ui, Icon::Scissors, "Split at playhead", "S") {
                            act = Some("split");
                        }
                        // 0.4.17 trim to playhead, like CapCut's trim shortcuts.
                        if icon_menu_row(ui, Icon::ArrowLeft, "Trim start to playhead", "Q") {
                            act = Some("trim_start");
                        }
                        if icon_menu_row(ui, Icon::ArrowRight, "Trim end to playhead", "W") {
                            act = Some("trim_end");
                        }
                        if icon_menu_row(ui, Icon::Copy, "Copy", "Ctrl+C") {
                            act = Some("copy");
                        }
                        if self.clip_clipboard.is_some()
                            && icon_menu_row(ui, Icon::Plus, "Paste at playhead", "Ctrl+V")
                        {
                            act = Some("paste");
                        }
                        if icon_menu_row(ui, Icon::Duplicate, "Duplicate", "") {
                            act = Some("duplicate");
                        }
                        if icon_menu_row(ui, Icon::Ripple, "Ripple delete", "") {
                            act = Some("ripple");
                        }
                        if has_audio {
                            let label = if clip.muted { "Unmute clip audio" } else { "Mute clip audio" };
                            if icon_menu_row(ui, Icon::Audio, label, "") {
                                act = Some("mute");
                            }
                        }
                        if has_audio && !clip.muted && self.settings_clipboard.is_some() {
                            if icon_menu_row(ui, Icon::Copy, "Paste settings", "") {
                                act = Some("paste_settings");
                            }
                        } else if self.settings_clipboard.is_some()
                            && icon_menu_row(ui, Icon::Copy, "Paste settings", "")
                        {
                            act = Some("paste_settings");
                        }
                        if icon_menu_row(ui, Icon::Copy, "Copy settings", "") {
                            act = Some("copy_settings");
                        }
                        if has_audio && !clip.muted && asset_kind_video == Some(TrackKind::Video) {
                            if icon_menu_row(ui, Icon::Audio, "Detach audio", "") {
                                act = Some("detach_audio");
                            }
                            if icon_menu_row(ui, Icon::Audio, "Extract audio", "") {
                                act = Some("detach_audio");
                            }
                        }
                        if icon_menu_row(ui, Icon::Text, "Rename clip...", "") {
                            act = Some("rename");
                        }
                        if icon_menu_row(ui, Icon::Media, "Replace clip...", "") {
                            act = Some("replace");
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("Label colour").size(10.0).color(text_3()).strong());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let cols: [(u8, Color32); 9] = [
                                (8, Color32::from_rgb(126, 126, 132)),
                                (1, Color32::from_rgb(239, 68, 68)),
                                (2, Color32::from_rgb(249, 115, 22)),
                                (3, Color32::from_rgb(234, 179, 8)),
                                (4, Color32::from_rgb(34, 197, 94)),
                                (5, Color32::from_rgb(59, 130, 246)),
                                (6, Color32::from_rgb(168, 85, 247)),
                                (7, Color32::from_rgb(236, 72, 153)),
                                (0, shade(44, 44, 46)),
                            ];
                            for (c, col) in cols {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                let p = ui.painter_at(r);
                                rr_fill(&p, r, 4.0, col);
                                if clip.color == c {
                                    rr_stroke(&p, r, 4.0, Stroke::new(2.0_f32, text()));
                                } else if c == 0 {
                                    p.line_segment([r.left_center() + Vec2::new(3.0, 3.0), r.right_center() + Vec2::new(-3.0, 3.0)], Stroke::new(1.4_f32, text_3()));
                                }
                                if resp.clicked() {
                                    color_act = Some(c);
                                }
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                            }
                        });
                        if icon_menu_row(ui, Icon::Trash, "Delete", "Del") {
                            act = Some("delete");
                        }
                    });
            });
        if let Some(c) = color_act {
            self.set_clip_color(clip_id, c);
            self.clip_menu = None;
            self.status = match c {
                0 => "Clip label cleared".into(),
                1 => "Clip label: red".into(),
                2 => "Clip label: orange".into(),
                3 => "Clip label: yellow".into(),
                4 => "Clip label: green".into(),
                5 => "Clip label: blue".into(),
                6 => "Clip label: purple".into(),
                7 => "Clip label: pink".into(),
                _ => "Clip label: grey".into(),
            };
        } else if let Some(a) = act {
            self.clip_menu = None;
            match a {
                "split" => {
                    self.selected_clip = Some(clip_id);
                    self.timed("Split", |s| s.split_selected());
                }
                "trim_start" => {
                    self.selected_clip = Some(clip_id);
                    self.trim_clip_to_playhead(clip_id, false);
                }
                "trim_end" => {
                    self.selected_clip = Some(clip_id);
                    self.trim_clip_to_playhead(clip_id, true);
                }
                "copy" => {
                    if self.selected_clips.len() > 1 && self.selected_clips.contains(&clip_id) {
                        self.copy_selected_many();
                    } else {
                        self.copy_clip(clip_id);
                    }
                }
                "paste" => self.paste_clip(),
                "duplicate" => self.duplicate_clip(clip_id),
                "ripple" => {
                    self.selected_clip = Some(clip_id);
                    self.ripple_delete_selected();
                }
                "mute" => self.toggle_clip_mute(clip_id),
                "copy_settings" => self.copy_clip_settings(clip_id),
                "paste_settings" => self.paste_clip_settings(clip_id),
                "detach_audio" => self.extract_audio_from_clip(clip_id),
                "rename" => {
                    self.selected_clip = Some(clip_id);
                    self.clip_name_buf = clip.name.clone();
                    self.renaming_clip = Some(clip_id);
                }
                "replace" => {
                    self.selected_clip = Some(clip_id);
                    self.replace_clip_dialog(clip_id);
                }
                "delete" => {
                    self.selected_clip = Some(clip_id);
                    self.timed("Delete clip", |s| s.delete_selection());
                }
                _ => {}
            }
        } else {
            let pointer = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO);
            let clicked_out = ctx.input(|i| i.pointer.primary_pressed()) && !area.response.rect.contains(pointer);
            if clicked_out || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.clip_menu = None;
            }
        }
    }

    /// 0.4.18 quick menu for empty timeline space.
    pub(crate) fn tl_empty_menu_ui(&mut self, ctx: &egui::Context) {
        let Some(pos) = self.tl_empty_menu else { return };
        let screen = ctx.screen_rect();
        let menu_pos = Pos2::new(
            pos.x.min(screen.right() - 190.0).max(6.0),
            pos.y.min(screen.bottom() - 190.0).max(6.0),
        );
        let has_clip = self.clip_clipboard.is_some();
        let has_range = self.export_in.is_some() || self.export_out.is_some();
        let mut act: Option<&str> = None;
        let area = egui::Area::new(egui::Id::new("dogcut_empty_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(5.0))
                    .show(ui, |ui| {
                        ui.set_width(180.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if has_clip && icon_menu_row(ui, Icon::Plus, "Paste at playhead", "Ctrl+V") {
                            act = Some("paste");
                        }
                        if icon_menu_row(ui, Icon::Copy, "Select all clips", "Ctrl+A") {
                            act = Some("select_all");
                        }
                        if icon_menu_row(ui, Icon::Marker, "Add marker at playhead", "M") {
                            act = Some("marker");
                        }
                        if has_range && icon_menu_row(ui, Icon::Close, "Clear In and Out points", "") {
                            act = Some("clear_range");
                        }
                        if icon_menu_row(ui, Icon::Fit, "Zoom to fit project", "") {
                            act = Some("fit");
                        }
                    });
            });
        if let Some(a) = act {
            self.tl_empty_menu = None;
            match a {
                "paste" => self.paste_clip(),
                "select_all" => self.select_all_clips(),
                "marker" => self.add_marker_at_playhead(),
                "clear_range" => {
                    self.export_in = None;
                    self.export_out = None;
                    self.status = "Cleared In and Out points".into();
                }
                "fit" => self.fit_timeline(),
                _ => {}
            }
        } else {
            let pointer = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO);
            let clicked_out = ctx.input(|i| i.pointer.primary_pressed()) && !area.response.rect.contains(pointer);
            if clicked_out || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.tl_empty_menu = None;
            }
        }
    }

    /// Quick menu for a text, caption or sticker overlay (right-click on the
    /// overlay lane).
    pub(crate) fn overlay_menu(&mut self, ctx: &egui::Context) {
        let Some((ov_id, pos)) = self.overlay_menu else {
            return;
        };
        let Some(ov) = self.project.overlay(ov_id).cloned() else {
            self.overlay_menu = None;
            return;
        };
        let screen = ctx.screen_rect();
        let menu_pos = Pos2::new(
            pos.x.min(screen.right() - 200.0).max(6.0),
            pos.y.min(screen.bottom() - 210.0).max(6.0),
        );
        let mut act: Option<&str> = None;
        let area = egui::Area::new(egui::Id::new("dogcut_overlay_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(5.0))
                    .show(ui, |ui| {
                        ui.set_width(190.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let edit_icon = if ov.kind == OverlayKind::Sticker { Icon::Stickers } else { Icon::Text };
                        if icon_menu_row(ui, edit_icon, "Edit", "") {
                            act = Some("edit");
                        }
                        if icon_menu_row(ui, Icon::Copy, "Copy", "") {
                            act = Some("copy");
                        }
                        if self.overlay_clipboard.is_some()
                            && icon_menu_row(ui, Icon::Plus, "Paste at playhead", "")
                        {
                            act = Some("paste");
                        }
                        if icon_menu_row(ui, Icon::Duplicate, "Duplicate", "") {
                            act = Some("duplicate");
                        }
                        if ov.kind == OverlayKind::Text
                            && icon_menu_row(ui, Icon::Star, "Save as my preset", "")
                        {
                            act = Some("save_preset");
                        }
                        if icon_menu_row(ui, Icon::Trash, "Delete", "Del") {
                            act = Some("delete");
                        }
                    });
            });
        if let Some(a) = act {
            self.overlay_menu = None;
            match a {
                "edit" => self.open_overlay_editor(ov_id),
                "copy" => self.copy_overlay(ov_id),
                "paste" => self.paste_overlay(),
                "duplicate" => self.duplicate_overlay(ov_id),
                "save_preset" => self.save_text_preset(ov_id),
                "delete" => {
                    self.selected_overlay = Some(ov_id);
                    self.selected_clip = None;
                    self.timed("Delete overlay", |s| s.remove_overlay(ov_id));
                }
                _ => {}
            }
        } else {
            let pointer = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO);
            let clicked_out = ctx.input(|i| i.pointer.primary_pressed()) && !area.response.rect.contains(pointer);
            if clicked_out || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.overlay_menu = None;
            }
        }
    }

    /// 0.4.11: right-click easing menu for a clip keyframe diamond.
    pub(crate) fn kf_menu_ui(&mut self, ctx: &egui::Context) {
        let Some((cid, ki, pos)) = self.kf_menu else {
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else {
            self.kf_menu = None;
            return;
        };
        if ki >= clip.keyframes.len() {
            self.kf_menu = None;
            return;
        }
        let cur = clip.keyframes[ki].easing;
        let screen = ctx.screen_rect();
        let menu_pos = Pos2::new(
            pos.x.min(screen.right() - 200.0).max(6.0),
            pos.y.min(screen.bottom() - 230.0).max(6.0),
        );
        let mut act: Option<i32> = None;
        let area = egui::Area::new(egui::Id::new("dogcut_kf_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(5.0))
                    .show(ui, |ui| {
                        ui.set_width(180.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(egui::RichText::new("Keyframe easing").size(10.0).color(text_3()).strong());
                        for e in 0..=4u8 {
                            let icon = if cur == e { Icon::Check } else { Icon::Diamond };
                            if icon_menu_row(ui, icon, dogcut_core::model::easing_name(e), "") {
                                act = Some(e as i32);
                            }
                        }
                        ui.separator();
                        if icon_menu_row(ui, Icon::Trash, "Delete keyframe", "") {
                            act = Some(-1);
                        }
                    });
            });
        if let Some(a) = act {
            self.kf_menu = None;
            if self.project.clip_locked(cid) {
                self.status = "Track is locked".into();
                return;
            }
            if a < 0 {
                self.push_undo();
                let removed = self
                    .project
                    .clip_mut(cid)
                    .map(|c| ki < c.keyframes.len() && {
                        c.keyframes.remove(ki);
                        true
                    })
                    .unwrap_or(false);
                if removed {
                    self.after_clip_live_edit();
                    self.status = "Keyframe removed".into();
                } else {
                    self.undo.pop();
                }
            } else {
                self.push_undo();
                let mut ok = false;
                if let Some(c) = self.project.clip_mut(cid) {
                    if let Some(k) = c.keyframes.get_mut(ki) {
                        k.easing = a as u8;
                        ok = true;
                    }
                }
                if ok {
                    self.after_clip_live_edit();
                    self.status = format!("Keyframe easing: {}", dogcut_core::model::easing_name(a as u8));
                } else {
                    self.undo.pop();
                }
            }
        } else {
            let pointer = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO);
            let clicked_out = ctx.input(|i| i.pointer.primary_pressed()) && !area.response.rect.contains(pointer);
            if clicked_out || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.kf_menu = None;
            }
        }
    }

    /// 0.4.14 small rename window for one clip. The new name shows on the
    /// timeline and at the top of the inspector.
    pub(crate) fn clip_rename_window(&mut self, ctx: &egui::Context) {
        let Some(cid) = self.renaming_clip else { return };
        if self.project.clip(cid).is_none() {
            self.renaming_clip = None;
            return;
        }
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        egui::Window::new("Rename clip")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("New clip name. Leave it empty to use the media file name.").size(11.0).color(text_3()));
                let resp = ui.add(egui::TextEdit::singleline(&mut self.clip_name_buf).hint_text("Clip name").desired_width(300.0));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Save name").clicked() {
                        save = true;
                    }
                    if ghost_button(ui, "Cancel", false).clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            self.apply_clip_rename(cid);
        } else if cancel || !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.renaming_clip = None;
        }
    }

    fn draw_timeline(&mut self, ui: &mut Ui) {
        let project = self.project.clone();
        let avail = ui.available_size();
        let height = avail.y.max(120.0);
        let (area, _response) = ui.allocate_exact_size(Vec2::new(avail.x, height), Sense::click_and_drag());
        let painter = ui.painter().clone();
        // Rounded timeline card: the gradient is clipped to the rounded corners.
        rr_gradient(
            &painter,
            area,
            6.0,
            shade(20, 20, 21),
            shade(11, 11, 12),
        );

        let content_left = area.left() + HEADER_W;
        let content_right = area.right() - 2.0;
        let content = Rect::from_min_max(
            Pos2::new(content_left, area.top()),
            Pos2::new(content_right, area.bottom()),
        );
        let content_w = content.width().max(10.0);
        self.last_timeline_width = content_w;
        if self.fit_pending {
            self.fit_pending = false;
            self.fit_timeline();
        }

        let display = self.display_tracks();
        // 0.4.14 each track can be taller or shorter; 0 means the normal height.
        let heights: Vec<f32> = display
            .iter()
            .map(|&ti| {
                self.project
                    .tracks
                    .get(ti)
                    .map(|t| if t.height > 0.0 { t.height.clamp(40.0, 170.0) } else { TRACK_H })
                    .unwrap_or(TRACK_H)
            })
            .collect();
        let total_rows = display.len() + 1;
        let tracks_view_h = (height - RULER_H - 10.0).max(40.0);
        let total_tracks_h = TRACK_H + heights.iter().map(|h| h + TRACK_GAP).sum::<f32>();
        let max_scroll_y = (total_tracks_h - tracks_view_h + 12.0).max(0.0);
        let total = self.total_duration();
        let content_span = (total as f32 + 10.0) * self.zoom;
        let max_scroll_x = (content_span - content_w).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_scroll_y);
        self.scroll_x = self.scroll_x.clamp(0.0, max_scroll_x);

        // Mouse wheel: shift + wheel scrolls time, plain wheel scrolls tracks,
        // Ctrl + wheel (0.4.15) zooms around the pointer like CapCut.
        let hover_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-1.0, -1.0));
        if area.contains(hover_pos) {
            let (delta, shift, ctrl) = ui.input(|i| (i.raw_scroll_delta, i.modifiers.shift, i.modifiers.command));
            if ctrl && delta.y.abs() > 0.01 {
                let ptr_t = ((hover_pos.x - content_left + self.scroll_x) / self.zoom.max(0.1)).max(0.0);
                let nz = (self.zoom * if delta.y > 0.0 { 1.15 } else { 1.0 / 1.15 }).clamp(4.0, 120.0);
                let span = (total as f32 + 10.0) * nz;
                let max_x = (span - content_w).max(0.0);
                self.zoom = nz;
                self.scroll_x = (ptr_t * nz - (hover_pos.x - content_left)).clamp(0.0, max_x);
            } else if shift || delta.x.abs() > delta.y.abs() {
                self.scroll_x = (self.scroll_x - delta.x - if shift { delta.y } else { 0.0 }).clamp(0.0, max_scroll_x);
            } else if max_scroll_y > 0.0 {
                self.scroll_y = (self.scroll_y - delta.y).clamp(0.0, max_scroll_y);
            }
        }

        // Follow the playhead while playing.
        let play_x = content_left + self.playhead as f32 * self.zoom - self.scroll_x;
        if self.playing && (play_x > content_right - 24.0 || play_x < content_left + 24.0) {
            self.scroll_x = (self.playhead as f32 * self.zoom - content_w * 0.3).clamp(0.0, max_scroll_x);
        }

        let tracks_top = area.top() + RULER_H + 4.0 - self.scroll_y;
        // Top of every displayed track row, after the fixed overlay row.
        let mut row_ys: Vec<f32> = Vec::with_capacity(heights.len());
        let mut cy = tracks_top + TRACK_H + TRACK_GAP;
        for h in &heights {
            row_ys.push(cy);
            cy += *h + TRACK_GAP;
        }
        let _ = total_rows;
        let content_painter = painter.with_clip_rect(content);
        let lane_painter = ui.painter_at(content);

        // Geometry for media drag and drop from the left panel.
        self.tl_content = content;
        self.tl_tracks_top = area.top() + RULER_H + 4.0 - self.scroll_y;
        self.tl_display = display.clone();

        // Left header background and ruler background.
        let header_bg = Rect::from_min_max(area.left_top(), Pos2::new(content_left, area.bottom()));
        rr_fill(&painter, header_bg, 6.0, shade(22, 22, 23));
        // Keep the right side of the header square so it meets the lanes.
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(area.left() + 8.0, area.top()), Pos2::new(content_left, area.bottom())),
            Rounding::ZERO,
            shade(22, 22, 23),
        );
        lane_painter.rect_filled(
            Rect::from_min_max(Pos2::new(content_left, area.top()), Pos2::new(content_right, area.top() + RULER_H)),
            Rounding::ZERO,
            shade(22, 22, 23),
        );
        lane_painter.line_segment(
            [Pos2::new(content_left, area.top() + RULER_H), Pos2::new(content_right, area.top() + RULER_H)],
            Stroke::new(1.0_f32, border_soft()),
        );

        // Ruler ticks.
        let step = if self.zoom >= 48.0 {
            1.0
        } else if self.zoom >= 22.0 {
            2.0
        } else if self.zoom >= 9.0 {
            5.0
        } else if self.zoom >= 4.5 {
            10.0
        } else {
            30.0
        };
        let t0 = (self.scroll_x / self.zoom).max(0.0);
        let t1 = ((self.scroll_x + content_w) / self.zoom).max(t0 + 1.0);
        let first = (t0 / step).floor() * step;
        let mut t = first;
        while t <= t1 + step {
            let x = content_left + t * self.zoom - self.scroll_x;
            if x >= content_left - 1.0 && x <= content_right + 1.0 {
                lane_painter.line_segment(
                    [Pos2::new(x, area.top() + RULER_H - 6.0), Pos2::new(x, area.top() + RULER_H)],
                    Stroke::new(1.0_f32, shade(84, 84, 86)),
                );
                lane_painter.text(
                    Pos2::new(x + 4.0, area.top() + 7.0),
                    Align2::LEFT_TOP,
                    format_short(t as f64),
                    FontId::new(9.5, egui::FontFamily::Proportional),
                    text_3(),
                );
            }
            t += step;
        }

        // 0.4.10 markers: small flags on the ruler.
        let mut marker_hits: Vec<(usize, Rect)> = Vec::new();
        for (mi, &mt) in project.markers.iter().enumerate() {
            let mx = content_left + mt as f32 * self.zoom - self.scroll_x;
            if mx < content_left - 8.0 || mx > content_right + 8.0 {
                continue;
            }
            let top = area.top() + 3.0;
            let flag = Color32::from_rgb(250, 204, 21);
            content_painter.line_segment(
                [Pos2::new(mx, top), Pos2::new(mx, top + RULER_H - 6.0)],
                Stroke::new(1.5_f32, flag),
            );
            let tri = vec![
                Pos2::new(mx, top),
                Pos2::new(mx + 9.0, top + 3.5),
                Pos2::new(mx, top + 7.0),
            ];
            content_painter.add(egui::Shape::convex_polygon(tri, flag, Stroke::NONE));
            marker_hits.push((mi, Rect::from_min_max(Pos2::new(mx - 7.0, top - 2.0), Pos2::new(mx + 12.0, top + RULER_H - 4.0))));
        }
        // 0.4.12 beat markers: blue line and small "B" flag on the ruler.
        for &bt in &project.beats {
            let mx = content_left + bt as f32 * self.zoom - self.scroll_x;
            if mx < content_left - 14.0 || mx > content_right + 8.0 {
                continue;
            }
            let top = area.top() + 3.0;
            let col = Color32::from_rgb(56, 189, 248);
            content_painter.line_segment(
                [Pos2::new(mx, top + 2.0), Pos2::new(mx, top + RULER_H - 6.0)],
                Stroke::new(1.2_f32, col),
            );
            let fr = Rect::from_min_size(Pos2::new(mx + 0.5, top), Vec2::new(11.0, 11.0));
            content_painter.rect_filled(fr, Rounding::same(2.0), col);
            content_painter.text(
                fr.center() + Vec2::new(0.0, 0.5),
                Align2::CENTER_CENTER,
                "B",
                FontId::new(8.5, egui::FontFamily::Proportional),
                Color32::from_rgb(8, 20, 30),
            );
        }
        if let Some((a, b)) = self.marquee {
            let r = Rect::from_two_pos(a, b);
            painter.rect_filled(r, Rounding::same(2.0), Color32::from_rgba_unmultiplied(96, 140, 255, 40));
            painter.rect_stroke(r, Rounding::same(2.0), Stroke::new(1.0_f32, Color32::from_rgb(120, 160, 255)));
        }

        let mut hits: Vec<ClipHit> = Vec::new();
        let mut overlay_hits: Vec<(u64, Rect)> = Vec::new();
        let mut track_btn_hits: Vec<(usize, u8, Rect)> = Vec::new();
        let mut track_edge_hits: Vec<(usize, Rect)> = Vec::new();
        let min_clip_width = 2.0f32;
        let header_clip = Rect::from_min_max(
            Pos2::new(area.left(), area.top() + RULER_H),
            Pos2::new(content_left - 2.0, area.bottom()),
        );
        let hp = painter.with_clip_rect(header_clip);

        // --- Overlay lane (text, captions, stickers) ---
        {
            let y = tracks_top;
            if y + TRACK_H >= area.top() + RULER_H && y <= area.bottom() + 4.0 {
                let header = Rect::from_min_size(Pos2::new(area.left() + 2.0, y), Vec2::new(HEADER_W - 8.0, TRACK_H));
                rr_fill(&hp, header, 5.0, shade(28, 28, 30));
                rr_stroke(&hp, header, 5.0, Stroke::new(1.0_f32, border_soft()));
                hp.text(
                    Pos2::new(header.left() + 10.0, header.center().y - 7.0),
                    Align2::LEFT_CENTER,
                    "Overlay",
                    FontId::new(12.0, egui::FontFamily::Proportional),
                    text(),
                );
                hp.text(
                    Pos2::new(header.left() + 10.0, header.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    "TEXT\u{00B7}PIC",
                    FontId::new(8.5, egui::FontFamily::Proportional),
                    text_3(),
                );
                rr_fill(&hp, Rect::from_min_size(Pos2::new(header.left(), header.top() + 10.0), Vec2::new(2.5, header.height() - 20.0)), 1.0, shade(86, 86, 88));

                let lane = Rect::from_min_size(Pos2::new(content_left, y), Vec2::new(content_w, TRACK_H));
                lane_painter.rect_filled(lane, Rounding::ZERO, shade(23, 23, 24));
                lane_painter.line_segment(
                    [Pos2::new(lane.left(), lane.bottom()), Pos2::new(lane.right(), lane.bottom())],
                    Stroke::new(1.0_f32, border_soft()),
                );

                for ov in &project.overlays {
                    let x0 = content_left + ov.start as f32 * self.zoom - self.scroll_x;
                    let w = (ov.duration as f32 * self.zoom).max(min_clip_width);
                    let x1 = x0 + w;
                    if x1 < content_left || x0 > content_right - 4.0 {
                        continue;
                    }
                    let rect = Rect::from_min_max(Pos2::new(x0, y + 4.0), Pos2::new(x1, y + TRACK_H - 4.0));
                    let selected = self.selected_overlay == Some(ov.id);
                    let top = if selected { shade(94, 94, 96) } else { shade(64, 64, 66) };
                    let bottom = if selected { shade(56, 56, 58) } else { shade(40, 40, 42) };
                    rr_gradient(&content_painter, rect, 4.0, top, bottom);
                    rr_stroke(
                        &content_painter,
                        rect,
                        4.0,
                        Stroke::new(if selected { 1.6 } else { 1.0_f32 }, if selected { text() } else { shade(88, 88, 90) }),
                    );
                    let label = match ov.kind {
                        OverlayKind::Sticker => {
                            if ov.sticker != 0 {
                                dogcut_core::stickers::sticker_name(ov.sticker).to_string()
                            } else {
                                match ov.shape {
                                    StickerShape::Square => "Square".to_string(),
                                    StickerShape::Circle => "Circle".to_string(),
                                    StickerShape::Triangle => "Triangle".to_string(),
                                    StickerShape::Star => "Star".to_string(),
                                    StickerShape::AvatarRound => "Avatar".to_string(),
                                    StickerShape::AvatarCat => "Cat".to_string(),
                                    StickerShape::AvatarBot => "Bot".to_string(),
                                    StickerShape::AvatarStar => "Star".to_string(),
                                }
                            }
                        }
                        OverlayKind::Text | OverlayKind::Caption => {
                            if ov.text.trim().is_empty() {
                                "Text".to_string()
                            } else {
                                truncate_name(&ov.text, ((w - 14.0) / 6.2).max(3.0) as usize)
                            }
                        }
                    };
                    if w > 26.0 {
                        let cpx = content_painter.with_clip_rect(rect.intersect(content).shrink(1.0));
                        cpx.text(
                            Pos2::new(rect.left() + 7.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::new(10.5, egui::FontFamily::Proportional),
                            text(),
                        );
                    }
                    overlay_hits.push((ov.id, rect));
                }
                if project.overlays.is_empty() {
                    lane_painter.text(
                        Pos2::new(content_left + 22.0, y + TRACK_H * 0.5),
                        Align2::LEFT_CENTER,
                        "Add text or a sticker, then drag it here or on the preview",
                        FontId::new(11.0, egui::FontFamily::Proportional),
                        shade(90, 90, 92),
                    );
                }
            }
        }

        // 0.3.3 joins: where one clip ends and the next starts on a track.
        let join_points = dogcut_core::transitions::join_points(&project);
        let join_defs = dogcut_core::transitions::joins(&project);
        let mut join_btn_hits: Vec<(u64, Rect)> = Vec::new();
        // Fade handles: (clip id, 0 = fade in / 1 = fade out, hit rect).
        let mut fade_hits: Vec<(u64, u8, Rect)> = Vec::new();
        let mut kf_hits: Vec<(u64, usize, Rect)> = Vec::new();
        let mouse = ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-1000.0, -1000.0));

        // --- Video and audio tracks ---
        for (di, &ti) in display.iter().enumerate() {
            let th = heights.get(di).copied().unwrap_or(TRACK_H);
            let y = row_ys.get(di).copied().unwrap_or(tracks_top + TRACK_H + TRACK_GAP);
            if y + th < area.top() + RULER_H || y > area.bottom() + 4.0 {
                continue;
            }
            let Some(track) = project.tracks.get(ti) else { continue };
            let kind = track.kind;
            let name = track.name.clone();
            let role = match (kind, ti) {
                (TrackKind::Video, 0) => "VIDEO \u{00B7} MAIN",
                (TrackKind::Video, _) => "VIDEO \u{00B7} OVERLAY",
                (TrackKind::Audio, _) => "AUDIO \u{00B7} MUSIC",
            };

            // Track header.
            let header = Rect::from_min_size(Pos2::new(area.left() + 2.0, y), Vec2::new(HEADER_W - 8.0, th));
            rr_fill(&hp, header, 5.0, shade(28, 28, 30));
            rr_stroke(&hp, header, 5.0, Stroke::new(1.0_f32, border_soft()));
            hp.text(
                Pos2::new(header.left() + 10.0, header.center().y - 7.0),
                Align2::LEFT_CENTER,
                &name,
                FontId::new(12.0, egui::FontFamily::Proportional),
                text(),
            );
            hp.text(
                Pos2::new(header.left() + 10.0, header.center().y + 9.0),
                Align2::LEFT_CENTER,
                role,
                FontId::new(7.5, egui::FontFamily::Proportional),
                text_3(),
            );
            rr_fill(&hp, Rect::from_min_size(Pos2::new(header.left(), header.top() + 9.0), Vec2::new(2.5, header.height() - 18.0)), 1.0, shade(86, 86, 88));

            // Track controls: hide (video) or mute (audio), and lock.
            let btn_y = header.center().y - 12.0;
            let lock_rect = Rect::from_min_size(Pos2::new(header.right() - 4.0 - 24.0, btn_y), Vec2::new(24.0, 24.0));
            let toggle_rect = Rect::from_min_size(Pos2::new(lock_rect.left() - 3.0 - 24.0, btn_y), Vec2::new(24.0, 24.0));
            let toggle_on = if kind == TrackKind::Video { track.hidden } else { track.muted };
            let toggle_icon = match (kind, toggle_on) {
                (TrackKind::Video, false) => Icon::Eye,
                (TrackKind::Video, true) => Icon::EyeOff,
                (_, false) => Icon::Volume,
                (_, true) => Icon::Mute,
            };
            let mouse_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-999.0, -999.0));
            for (rect, icon, on, what) in [
                (toggle_rect, toggle_icon, toggle_on, 0u8),
                (lock_rect, if track.locked { Icon::Lock } else { Icon::LockOpen }, track.locked, 1u8),
            ] {
                let hovered = rect.contains(mouse_pos);
                if on {
                    rr_fill(&hp, rect, 6.0, active());
                    rr_stroke(&hp, rect, 6.0, Stroke::new(1.0_f32, shade(110, 110, 112)));
                } else if hovered {
                    rr_fill(&hp, rect, 6.0, hover());
                }
                draw_icon(&hp, rect.center(), icon, 14.0, if on || hovered { text() } else { text_3() });
                track_btn_hits.push((ti, what, rect));
            }

            // Lane background (flat lane, no square corners over the card).
            let lane = Rect::from_min_size(Pos2::new(content_left, y), Vec2::new(content_w, th));
            lane_painter.rect_filled(lane, Rounding::ZERO, shade(23, 23, 24));
            lane_painter.line_segment(
                [Pos2::new(lane.left(), lane.bottom()), Pos2::new(lane.right(), lane.bottom())],
                Stroke::new(1.0_f32, border_soft()),
            );
            // 0.4.14 bottom edge grip: drag to change this track's height.
            let edge = Rect::from_min_size(Pos2::new(area.left() + 2.0, y + th - 4.0), Vec2::new(area.right() - area.left() - 6.0, 8.0));
            track_edge_hits.push((ti, edge));
            if edge.contains(mouse) && self.track_resize.is_none() && self.drag.is_none() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                let hx = area.left() + HEADER_W - 18.0;
                painter.line_segment([Pos2::new(hx, y + th - 0.5), Pos2::new(hx + 18.0, y + th - 0.5)], Stroke::new(2.0_f32, text_3()));
            }

            // Clips.
            for clip in &track.clips {
                let x0 = content_left + clip.start as f32 * self.zoom - self.scroll_x;
                let w = (clip.duration as f32 * self.zoom).max(min_clip_width);
                let x1 = x0 + w;
                if x1 < content_left || x0 > content_right - 4.0 {
                    continue;
                }
                let rect = Rect::from_min_max(Pos2::new(x0, y + 3.0), Pos2::new(x1, y + th - 3.0));
                let selected = self.selected_clip == Some(clip.id);
                let top = if selected { shade(78, 78, 80) } else { shade(52, 52, 54) };
                let bottom = if selected { shade(46, 46, 48) } else { shade(32, 32, 34) };
                let label_rgb: Option<[u8; 3]> = match clip.color {
                    1 => Some([239, 68, 68]),
                    2 => Some([249, 115, 22]),
                    3 => Some([234, 179, 8]),
                    4 => Some([34, 197, 94]),
                    5 => Some([59, 130, 246]),
                    6 => Some([168, 85, 247]),
                    7 => Some([236, 72, 153]),
                    8 => Some([126, 126, 132]),
                    _ => None,
                };
                // Rounded clip card: gradient and thumbnails stay inside the
                // rounded corners.
                rr_gradient(&content_painter, rect, 4.0, top, bottom);

                let clip_rect = rect.intersect(content).shrink(1.0);
                let clip_painter = content_painter.with_clip_rect(clip_rect);
                if kind == TrackKind::Video {
                    if let Some(frames) = self.thumbs.get(&clip.asset_id).filter(|f| !f.is_empty()) {
                        let tile_h = rect.height();
                        let tile_w = (tile_h * 16.0 / 9.0).max(24.0);
                        let mut tx = rect.left();
                        let mut k = 0usize;
                        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                        while tx < rect.right() {
                            let tile_rect = Rect::from_min_size(Pos2::new(tx, rect.top()), Vec2::new(tile_w, rect.height()));
                            let tex = &frames[k % frames.len()];
                            let first = k == 0;
                            let last = tx + tile_w >= rect.right() - 0.5;
                            let radii = [if first { 4.0 } else { 0.0 }, if last { 4.0 } else { 0.0 }, if last { 4.0 } else { 0.0 }, if first { 4.0 } else { 0.0 }];
                            rr_image_corners(&content_painter, tex.id(), tile_rect, radii, uv, Color32::WHITE);
                            tx += tile_w;
                            k += 1;
                        }
                        // Dark strip behind the clip name, kept inside the rounded ends.
                        if rect.width() > 16.0 {
                            let strip = Rect::from_min_max(Pos2::new(rect.left() + 5.0, rect.top() + 1.0), Pos2::new(rect.right() - 5.0, rect.top() + 17.0));
                            rr_fill(&content_painter, strip, 2.0, Color32::from_black_alpha(120));
                        }
                    }
                    // 0.4.16 thin real waveform strip at the bottom of tall video
                    // clips that have sound, so the cut point matches the sound.
                    if rect.height() >= 56.0 && rect.width() > 24.0 {
                        let has_sound_v = project.asset(clip.asset_id).map(|a| a.has_audio).unwrap_or(false);
                        if has_sound_v {
                            if let Some(peaks) = self.waveforms.get(&clip.asset_id).filter(|p| !p.is_empty()) {
                                let asset_dur = project.asset(clip.asset_id).map(|a| a.duration.max(0.01)).unwrap_or(1.0);
                                let band = Rect::from_min_max(
                                    Pos2::new(rect.left() + 4.0, rect.bottom() - 18.0),
                                    Pos2::new(rect.right() - 4.0, rect.bottom() - 4.0),
                                );
                                if band.width() > 8.0 {
                                    rr_fill(&content_painter, band, 2.0, Color32::from_black_alpha(120));
                                    let wp = content_painter.with_clip_rect(rect.intersect(content));
                                    let mid = band.center().y;
                                    let amp = (band.height() * 0.5 - 1.0).max(2.0);
                                    let n = peaks.len() as f64;
                                    let mut bx = band.left() + 1.0;
                                    while bx < band.right() - 1.0 {
                                        let tl = ((bx - rect.left()) / self.zoom.max(0.1)) as f64;
                                        let src = if clip.reverse {
                                            clip.in_point + (clip.duration - tl).clamp(0.0, clip.duration) * clip.speed.max(0.01) as f64
                                        } else {
                                            clip.in_point + tl * clip.speed.max(0.01) as f64
                                        };
                                        let idx = (((src / asset_dur) * n).floor() as isize).clamp(0, n as isize - 1) as usize;
                                        let p = (peaks[idx] * 1.7).clamp(0.0, 1.0);
                                        let h = 0.8 + p * amp;
                                        wp.line_segment(
                                            [Pos2::new(bx, mid - h), Pos2::new(bx, mid + h)],
                                            Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(245, 245, 245, 205)),
                                        );
                                        bx += 3.0;
                                    }
                                }
                            }
                        }
                    }
                } else {
                    // 0.4.15 real waveform from the audio copy. The peaks are
                    // mapped through trim, speed and reverse so the bars match
                    // the sound that plays at that point of the clip.
                    let mid = rect.center().y + 5.0;
                    let amp = (rect.height() * 0.5 - 13.0).max(2.0);
                    let wave_col = if selected { shade(245, 245, 245) } else { shade(158, 158, 160) };
                    let peaks = self.waveforms.get(&clip.asset_id).filter(|p| !p.is_empty());
                    if let Some(peaks) = peaks {
                        let asset_dur = project.asset(clip.asset_id).map(|a| a.duration.max(0.01)).unwrap_or(1.0);
                        let n = peaks.len() as f64;
                        let mut bx = rect.left() + 4.0;
                        while bx < rect.right() - 3.0 {
                            let tl = ((bx - rect.left()) / self.zoom.max(0.1)) as f64;
                            let src = if clip.reverse {
                                clip.in_point + (clip.duration - tl).clamp(0.0, clip.duration) * clip.speed.max(0.01) as f64
                            } else {
                                clip.in_point + tl * clip.speed.max(0.01) as f64
                            };
                            let idx = (((src / asset_dur) * n).floor() as isize).clamp(0, n as isize - 1) as usize;
                            let p = (peaks[idx] * 1.7).clamp(0.0, 1.0);
                            let h = 1.0 + p * amp;
                            clip_painter.line_segment(
                                [Pos2::new(bx, mid - h), Pos2::new(bx, mid + h)],
                                Stroke::new(1.6_f32, wave_col),
                            );
                            bx += 3.0;
                        }
                    } else {
                        clip_painter.line_segment(
                            [Pos2::new(rect.left() + 6.0, mid), Pos2::new(rect.right() - 6.0, mid)],
                            Stroke::new(1.4_f32, wave_col),
                        );
                    }
                }
                // 0.4.14 colour label drawn on the clip body and trim handles.
                if let Some(c) = label_rgb {
                    let col = Color32::from_rgb(c[0], c[1], c[2]);
                    rr_fill(&content_painter, rect, 4.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 58));
                    if rect.width() > 8.0 {
                        let lh = Rect::from_min_size(Pos2::new(rect.left() + 2.0, rect.top() + 2.0), Vec2::new((rect.width() - 4.0).max(2.0), 3.5));
                        rr_fill(&content_painter, lh, 1.5, col);
                        let ll = Rect::from_center_size(Pos2::new(rect.left() + 3.0, rect.center().y), Vec2::new(3.5, (rect.height() - 8.0).max(6.0)));
                        let lr = Rect::from_center_size(Pos2::new(rect.right() - 3.0, rect.center().y), Vec2::new(3.5, (rect.height() - 8.0).max(6.0)));
                        rr_fill(&content_painter, ll, 1.5, col);
                        rr_fill(&content_painter, lr, 1.5, col);
                    }
                }
                rr_stroke(
                    &content_painter,
                    rect,
                    4.0,
                    Stroke::new(
                        if selected { 1.6 } else { 1.0_f32 },
                        if selected { text() } else { match label_rgb { Some(c) => Color32::from_rgb(c[0], c[1], c[2]), None => shade(74, 74, 76) } },
                    ),
                );
                // Visible trim grips on the selected clip.
                if selected && rect.width() > EDGE * 2.0 + 6.0 {
                    let grip_col = match label_rgb { Some(c) => Color32::from_rgb(c[0].saturating_add(40), c[1].saturating_add(40), c[2].saturating_add(40)), None => shade(235, 235, 235) };
                    let gl = Rect::from_center_size(Pos2::new(rect.left() + 3.0, rect.center().y), Vec2::new(2.5, rect.height() - 14.0));
                    let gr = Rect::from_center_size(Pos2::new(rect.right() - 3.0, rect.center().y), Vec2::new(2.5, rect.height() - 14.0));
                    rr_fill(&content_painter, gl, 1.2, grip_col);
                    rr_fill(&content_painter, gr, 1.2, grip_col);
                }

                let asset_name = project
                    .asset(clip.asset_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| "Clip".into());
                // 0.4.14 custom clip name shows on the clip, else media name.
                let shown_name = if clip.name.trim().is_empty() { asset_name } else { clip.name.clone() };
                if w > 54.0 {
                    let cpx = content_painter.with_clip_rect(rect.intersect(content).shrink(1.0));
                    cpx.text(
                        Pos2::new(rect.left() + 7.0, rect.top() + 8.0),
                        Align2::LEFT_CENTER,
                        truncate_name(&shown_name, ((w - 14.0) / 6.2).max(3.0) as usize),
                        FontId::new(10.5, egui::FontFamily::Proportional),
                        text(),
                    );
                    cpx.text(
                        Pos2::new(rect.left() + 7.0, rect.bottom() - 8.0),
                        Align2::LEFT_CENTER,
                        format!("{:.1}s", clip.duration),
                        FontId::new(9.0, egui::FontFamily::Proportional),
                        shade(225, 225, 225),
                    );
                    if w > 96.0 && (clip.speed - 1.0).abs() > 0.01 {
                        cpx.text(
                            Pos2::new(rect.right() - 6.0, rect.bottom() - 8.0),
                            Align2::RIGHT_CENTER,
                            format!("{:.2}x", clip.speed),
                            FontId::new(9.0, egui::FontFamily::Proportional),
                            shade(225, 225, 225),
                        );
                    }
                    if clip.muted && w > 70.0 {
                        cpx.text(
                            Pos2::new(rect.right() - 6.0, rect.top() + 8.0),
                            Align2::RIGHT_CENTER,
                            "Muted",
                            FontId::new(9.0, egui::FontFamily::Proportional),
                            shade(236, 192, 120),
                        );
                    }
                }
                // Fade handles: small white circles at the top ends of every
                // audio and video clip. Drag them to set the fade length.
                let max_fade = (clip.duration * 0.45) as f32;
                let fi = clip.fade_in.clamp(0.0, max_fade);
                let fo = clip.fade_out.clamp(0.0, max_fade);
                let fade_painter = content_painter.with_clip_rect(content.intersect(lane).shrink(0.0));
                let hy = rect.top() + 4.0;
                if rect.width() > 20.0 {
                    let in_x = (rect.left() + fi * self.zoom).clamp(rect.left() + 5.0, rect.right() - 5.0);
                    let out_x = (rect.right() - fo * self.zoom).clamp(rect.left() + 5.0, rect.right() - 5.0);
                    if fi > 0.001 {
                        fade_painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(rect.left(), rect.top()),
                                Pos2::new(in_x, rect.top()),
                                Pos2::new(rect.left(), rect.bottom()),
                            ],
                            Color32::from_black_alpha(120),
                            Stroke::NONE,
                        ));
                    }
                    if fo > 0.001 {
                        fade_painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(rect.right(), rect.top()),
                                Pos2::new(out_x, rect.top()),
                                Pos2::new(rect.right(), rect.bottom()),
                            ],
                            Color32::from_black_alpha(120),
                            Stroke::NONE,
                        ));
                    }
                    for (side, hx) in [(0u8, in_x), (1u8, out_x)] {
                        let c = Pos2::new(hx, hy);
                        fade_painter.circle_filled(c, 4.4, shade(252, 252, 252));
                        fade_painter.circle_stroke(c, 4.4, Stroke::new(1.1_f32, shade(22, 22, 24)));
                        fade_hits.push((clip.id, side, Rect::from_center_size(c, Vec2::splat(18.0))));
                    }
                    if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                        if fade_hits.iter().any(|(cid, _, r)| *cid == clip.id && r.contains(pos)) && self.drag.is_none() {
                            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                        }
                    }
                }
                // 0.4.7 volume line on audio clips (gain 0..200 percent) and a
                // small diamond row under the clip for the keyframes.
                let has_sound = kind == TrackKind::Audio
                    || project.asset(clip.asset_id).map(|a| a.has_audio).unwrap_or(false);
                if has_sound && rect.width() > 8.0 {
                    let vp = content_painter.with_clip_rect(rect.intersect(content));
                    let y_for = |g: f32| rect.bottom() - 6.0 - (g.clamp(0.0, 2.0) / 2.0) * (rect.height() - 24.0);
                    let mut pts: Vec<Pos2> = Vec::new();
                    pts.push(Pos2::new(rect.left(), y_for(clip.state_at(0.0).5)));
                    for k in &clip.keyframes {
                        let kx = content_left + (clip.start + k.time.clamp(0.0, clip.duration)) as f32 * self.zoom - self.scroll_x;
                        pts.push(Pos2::new(kx.clamp(rect.left(), rect.right()), y_for(k.volume)));
                    }
                    pts.push(Pos2::new(rect.right(), y_for(clip.state_at(clip.duration).5)));
                    pts.sort_by(|a, b| a.x.total_cmp(&b.x));
                    if !clip.keyframes.is_empty() {
                        vp.add(egui::Shape::line(
                            pts,
                            Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(252, 214, 128, 235)),
                        ));
                    }
                }
                // 0.4.8 speed curve: a thin line on the clip shows fast (high)
                // and slow (low) moments across the clip.
                if clip.speed_curve != 0 && rect.width() > 12.0 {
                    let w = dogcut_core::tools::clip_curve_weights(clip);
                    let sp = content_painter.with_clip_rect(rect.intersect(content));
                    let mut pts: Vec<Pos2> = Vec::new();
                    for i in 0..=24 {
                        let u = i as f32 / 24.0;
                        let k = ((u.clamp(0.0, 0.9999) * 8.0).floor() as usize).min(7);
                        let rate = w[k].clamp(0.0, 4.0) / 4.0;
                        let x = rect.left() + u * rect.width();
                        let y = rect.bottom() - 10.0 - rate * (rect.height() - 30.0).max(4.0);
                        pts.push(Pos2::new(x, y));
                    }
                    sp.add(egui::Shape::line(
                        pts,
                        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(120, 220, 255, 225)),
                    ));
                }
                if !clip.keyframes.is_empty() {
                    let dy = rect.bottom() - 6.0;
                    for (ki, k) in clip.keyframes.iter().enumerate() {
                        let kx = content_left + (clip.start + k.time.clamp(0.0, clip.duration)) as f32 * self.zoom - self.scroll_x;
                        if kx < rect.left() - 3.0 || kx > rect.right() + 3.0 {
                            continue;
                        }
                        let c = Pos2::new(kx.clamp(rect.left() + 3.0, rect.right() - 3.0), dy);
                        let here = (self.playhead - (clip.start + k.time)).abs() < 0.035;
                        let r = 4.4;
                        let pts = vec![
                            Pos2::new(c.x, c.y - r),
                            Pos2::new(c.x + r, c.y),
                            Pos2::new(c.x, c.y + r),
                            Pos2::new(c.x - r, c.y),
                        ];
                        content_painter.add(egui::Shape::convex_polygon(
                            pts,
                            if here { shade(255, 255, 255) } else { shade(250, 206, 100) },
                            Stroke::new(1.0_f32, shade(22, 22, 24)),
                        ));
                        if k.easing != 0 {
                            // 0.4.11 curve icon: this keyframe has easing.
                            let arc = vec![
                                Pos2::new(c.x - 4.0, c.y - 5.0),
                                Pos2::new(c.x - 1.5, c.y - 9.0),
                                Pos2::new(c.x + 1.5, c.y - 9.5),
                                Pos2::new(c.x + 4.0, c.y - 5.0),
                            ];
                            content_painter.add(egui::Shape::line(arc, Stroke::new(1.3_f32, shade(120, 220, 255))));
                        }
                        kf_hits.push((clip.id, ki, Rect::from_center_size(c, Vec2::splat(16.0))));
                    }
                }
                // 0.3.3 join marker, transition band and the hover + button.
                if kind == TrackKind::Video {
                    if let Some(&(_, jt)) = join_points.iter().find(|(cid, _)| *cid == clip.id) {
                        let jx = content_left + jt as f32 * self.zoom - self.scroll_x;
                        if jx >= content_left - 2.0 && jx <= content_right + 2.0 {
                            let jdef = join_defs.iter().find(|j| j.clip_id == clip.id).copied();
                            // Shaded band showing the transition length across the cut.
                            if let Some(j) = jdef {
                                let half = (j.dur * 0.5) * self.zoom;
                                let band = Rect::from_min_max(
                                    Pos2::new((jx - half).max(content_left), y + 4.0),
                                    Pos2::new((jx + half).min(content_right), y + th - 4.0),
                                );
                                if band.width() > 2.0 {
                                    rr_fill(&content_painter, band, 3.0, Color32::from_white_alpha(34));
                                }
                            }
                            let near = (mouse.x - jx).abs() < 11.0 && mouse.y >= y && mouse.y <= y + th;
                            if let Some(j) = jdef {
                                // Marker: a light diamond at the cut with the duration.
                                let c = Pos2::new(jx, y + 11.0);
                                let r = 7.5;
                                content_painter.add(egui::Shape::convex_polygon(
                                    vec![c + Vec2::new(0.0, -r), c + Vec2::new(r, 0.0), c + Vec2::new(0.0, r), c + Vec2::new(-r, 0.0)],
                                    shade(236, 236, 236),
                                    Stroke::new(1.0_f32, shade(20, 20, 20)),
                                ));
                                content_painter.add(egui::Shape::convex_polygon(
                                    vec![c + Vec2::new(0.0, -3.6), c + Vec2::new(3.6, 0.0), c + Vec2::new(0.0, 3.6), c + Vec2::new(-3.6, 0.0)],
                                    shade(24, 24, 26),
                                    Stroke::NONE,
                                ));
                                let _ = j;
                                let mrect = Rect::from_center_size(c, Vec2::splat(20.0));
                                join_btn_hits.push((clip.id, mrect));
                            }
                            if near {
                                // Small + / edit button at the join.
                                let c = Pos2::new(jx, rect.bottom() - 2.0);
                                let br = 8.5;
                                let above = !content_painter.clip_rect().contains(c);
                                let c = if above { Pos2::new(jx, y + th * 0.5) } else { c };
                                content_painter.circle_filled(c, br, shade(246, 246, 246));
                                content_painter.circle_stroke(c, br, Stroke::new(1.0_f32, shade(24, 24, 24)));
                                let plus = if jdef.is_some() { 0.0 } else { 1.0 };
                                let _ = plus;
                                content_painter.line_segment([c + Vec2::new(-3.6, 0.0), c + Vec2::new(3.6, 0.0)], Stroke::new(1.6_f32, shade(22, 22, 24)));
                                content_painter.line_segment([c + Vec2::new(0.0, -3.6), c + Vec2::new(0.0, 3.6)], Stroke::new(1.6_f32, shade(22, 22, 24)));
                                join_btn_hits.push((clip.id, Rect::from_center_size(c, Vec2::splat(22.0))));
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                content_painter.text(
                                    Pos2::new(jx + 13.0, y + th * 0.5),
                                    Align2::LEFT_CENTER,
                                    match jdef {
                                        Some(j) => format!("{} {:.1}s", dogcut_core::transitions::trans_name(j.kind), j.dur),
                                        None => "Add transition".to_string(),
                                    },
                                    FontId::new(9.5, egui::FontFamily::Proportional),
                                    shade(240, 240, 240),
                                );
                            }
                        }
                    }
                }
                hits.push(ClipHit { clip_id: clip.id, track: ti, rect });
            }

            // Visible state: dim a hidden lane and tag hidden or muted tracks.
            if track.hidden {
                lane_painter.rect_filled(lane, Rounding::ZERO, Color32::from_black_alpha(150));
            }
            if track.hidden || track.muted {
                let tag = if track.hidden { "Hidden" } else { "Muted" };
                lane_painter.text(
                    Pos2::new(lane.left() + 8.0, lane.top() + 11.0),
                    Align2::LEFT_CENTER,
                    tag,
                    FontId::new(9.5, egui::FontFamily::Proportional),
                    shade(236, 192, 120),
                );
            }
        }

        // Empty state hint.
        if project.tracks.iter().all(|t| t.clips.is_empty()) && project.overlays.is_empty() {
            let hint_y = tracks_top + TRACK_H * 0.5 + (TRACK_H + TRACK_GAP);
            if hint_y > area.top() + RULER_H && hint_y < area.bottom() - 10.0 {
                lane_painter.text(
                    Pos2::new(content_left + 22.0, hint_y),
                    Align2::LEFT_CENTER,
                    "Drag media from the left panel here, or drop files in the window",
                    FontId::new(12.0, egui::FontFamily::Proportional),
                    text_2(),
                );
            }
        }

        // Playhead.
        let px = content_left + self.playhead as f32 * self.zoom - self.scroll_x;
        if px >= content_left - 0.5 && px <= content_right + 0.5 {
            // Dark underlay keeps the playhead line visible over light clips.
            content_painter.line_segment(
                [Pos2::new(px, area.top() + 3.0), Pos2::new(px, area.bottom() - 2.0)],
                Stroke::new(3.2_f32, shade(10, 10, 12)),
            );
            content_painter.line_segment(
                [Pos2::new(px, area.top() + 3.0), Pos2::new(px, area.bottom() - 2.0)],
                Stroke::new(1.5_f32, text()),
            );
            content_painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(px - 5.0, area.top() + RULER_H - 10.0),
                    Pos2::new(px + 5.0, area.top() + RULER_H - 10.0),
                    Pos2::new(px, area.top() + RULER_H - 3.0),
                ],
                text(),
                Stroke::NONE,
            ));
        }

        // --- Input handling ---
        let pointer = ui.input(|i| i.pointer.interact_pos());
        self.join_drop_rects = join_btn_hits.iter().map(|(cid, r)| (*cid, r.expand(18.0))).collect();
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let down = ui.input(|i| i.pointer.primary_down());
        let double_click = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        // 0.4.14 drag a track bottom edge to resize it. Release commits the new height.
        if let Some((ti, start_y, start_h)) = self.track_resize {
            if down {
                if let Some(p) = pointer {
                    if let Some(t) = self.project.tracks.get_mut(ti) {
                        t.height = (start_h + (p.y - start_y)).clamp(40.0, 170.0);
                    }
                }
            } else {
                self.track_resize = None;
                self.after_clip_live_edit();
                let h = self.project.tracks.get(ti).map(|t| t.height).unwrap_or(TRACK_H);
                self.status = format!("Track height: {:.0} px. Double-click the edge to reset.", h);
            }
        }
        // 0.4.14 double-click a track edge to reset its height.
        if double_click {
            if let Some(p) = pointer {
                if let Some(&(ti, _)) = track_edge_hits.iter().find(|(_, r)| r.contains(p)) {
                    if self.project.tracks.get(ti).map(|t| t.height > 0.0).unwrap_or(false) {
                        self.push_undo();
                        if let Some(t) = self.project.tracks.get_mut(ti) {
                            t.height = 0.0;
                        }
                        self.after_clip_live_edit();
                        self.status = "Track height reset".into();
                    }
                    self.track_resize = None;
                }
            }
        }

        // Right-click a clip to open its quick menu (split, copy, paste,
        // duplicate, mute, delete).
        if ui.input(|i| i.pointer.secondary_clicked()) {
            if let Some(pos) = pointer {
                if area.contains(pos) {
                    if let Some(&(mi, _)) = marker_hits.iter().find(|(_, r)| r.contains(pos)) {
                        self.pause();
                        let mt = self.project.markers.get(mi).copied().unwrap_or(0.0);
                        if self.remove_marker_near(mt) {
                            self.clip_menu = None;
                            self.overlay_menu = None;
                        }
                    } else if let Some(&(ov_id, _)) = overlay_hits.iter().rev().find(|(_, r)| r.contains(pos)) {
                        self.pause();
                        self.selected_overlay = Some(ov_id);
                        self.selected_clip = None;
                        self.selected_track = None;
                        self.drag = None;
                        self.overlay_drag = None;
                        self.clip_menu = None;
                        self.overlay_menu = Some((ov_id, pos));
                    } else if let Some(&(kc, ki, _)) = kf_hits.iter().find(|(_, _, r)| r.contains(pos)) {
                        self.pause();
                        self.selected_clip = Some(kc);
                        self.selected_clips = vec![kc];
                        self.selected_overlay = None;
                        self.clip_menu = None;
                        self.overlay_menu = None;
                        self.kf_menu = Some((kc, ki, pos));
                    } else if let Some(hit) = hits.iter().rev().find(|h| h.rect.contains(pos)) {
                        self.pause();
                        self.selected_clip = Some(hit.clip_id);
                        self.selected_track = Some(hit.track);
                        self.selected_overlay = None;
                        self.drag = None;
                        self.overlay_drag = None;
                        self.overlay_menu = None;
                        self.clip_menu = Some((hit.clip_id, pos));
                    } else {
                        // 0.4.18 right-click on empty timeline space opens a small menu.
                        self.clip_menu = None;
                        self.overlay_menu = None;
                        self.tl_empty_menu = Some(pos);
                    }
                } else {
                    self.clip_menu = None;
                    self.overlay_menu = None;
                }
            }
        } else if pressed {
            self.clip_menu = None;
            self.overlay_menu = None;
            self.kf_menu = None;
            self.tl_empty_menu = None;
        }

        if pressed {
            if let Some(pos) = pointer {
                if area.contains(pos) {
                    if double_click {
                        // Handled above: a double-click resets track height.
                    } else if let Some(&(ti, _)) = track_edge_hits.iter().find(|(_, r)| r.contains(pos)) {
                        self.pause();
                        self.push_undo();
                        let cur_h = self.project.tracks.get(ti).map(|t| if t.height > 0.0 { t.height } else { TRACK_H }).unwrap_or(TRACK_H);
                        self.track_resize = Some((ti, pos.y, cur_h));
                        self.drag = None;
                        self.overlay_drag = None;
                        self.scrub = false;
                        self.marquee = None;
                        self.clip_menu = None;
                        self.overlay_menu = None;
                    } else if let Some(&(mi, _)) = marker_hits.iter().find(|(_, r)| r.contains(pos)) {
                        self.pause();
                        if let Some(&mt) = self.project.markers.get(mi) {
                            self.playhead = mt.clamp(0.0, self.total_duration().max(mt));
                            self.drag = None;
                            self.overlay_drag = None;
                            self.scrub = false;
                            self.marquee = None;
                            self.status = format!("Marker {}", crate::theme::format_time(mt));
                        }
                    } else if let Some(&(ti, what, _)) = track_btn_hits.iter().find(|(_, _, r)| r.contains(pos)) {
                        self.toggle_track(ti, what);
                        self.scrub = false;
                        self.overlay_drag = None;
                    } else if let Some(&(kc, ki, _)) = kf_hits.iter().find(|(_, _, r)| r.contains(pos)) {
                        self.pause();
                        self.selected_clip = Some(kc);
                        self.selected_overlay = None;
                        self.overlay_drag = None;
                        self.scrub = false;
                        self.clip_menu = None;
                        if self.project.clip_locked(kc) {
                            self.drag = None;
                            self.status = "Track is locked".into();
                        } else if let Some(clip) = self.project.clip(kc).cloned() {
                            if let Some(k) = clip.keyframes.get(ki) {
                                self.playhead = (clip.start + k.time).clamp(0.0, self.total_duration().max(0.0));
                                self.drag = Some(DragState {
                                    clip_id: kc,
                                    mode: DragMode::Keyframe,
                                    press_x: pos.x,
                                    origin_start: clip.start,
                                    origin_in: clip.in_point,
                                    origin_dur: clip.duration,
                                    speed: clip.speed.max(0.1) as f64,
                                    fade_origin: 0.0,
                                    kf_index: ki,
                                    kf_origin: k.time,
                                    before: self.project.clone(),
                                });
                                self.drag_changed = false;
                            }
                        }
                    } else if let Some(&(fc, side, _)) = fade_hits.iter().find(|(_, _, r)| r.contains(pos)) {
                        self.pause();
                        self.selected_clip = Some(fc);
                        self.selected_overlay = None;
                        self.overlay_drag = None;
                        self.scrub = false;
                        if self.project.clip_locked(fc) {
                            self.drag = None;
                            self.status = "Track is locked".into();
                        } else if let Some(clip) = self.project.clip(fc).cloned() {
                            let mode = if side == 0 { DragMode::FadeIn } else { DragMode::FadeOut };
                            self.drag = Some(DragState {
                                clip_id: fc,
                                mode,
                                press_x: pos.x,
                                origin_start: clip.start,
                                origin_in: clip.in_point,
                                origin_dur: clip.duration,
                                speed: clip.speed.max(0.1) as f64,
                                fade_origin: if side == 0 { clip.fade_in } else { clip.fade_out },
                                kf_index: 0,
                                kf_origin: 0.0,
                                before: self.project.clone(),
                            });
                            self.drag_changed = false;
                        }
                    } else if let Some(&(jc, _)) = join_btn_hits.iter().find(|(_, r)| r.contains(pos)) {
                        // 0.3.3: clicking a join button selects the join and
                        // opens the Transitions panel.
                        self.pause();
                        self.selected_join = Some(jc);
                        self.selected_clip = Some(jc);
                        self.selected_overlay = None;
                        self.active_tab = ToolTab::Transitions;
                        self.overlay_drag = None;
                        self.drag = None;
                        self.scrub = false;
                    } else if let Some(&(ov_id, ov_rect)) = overlay_hits.iter().rev().find(|(_, r)| r.contains(pos)) {
                        self.pause();
                        self.selected_overlay = Some(ov_id);
                        self.selected_clip = None;
                        self.selected_track = None;
                        self.drag = None;
                        self.scrub = false;
                        if let Some(ov) = self.project.overlay(ov_id).cloned() {
                            let local_x = pos.x - ov_rect.left();
                            let mode = if local_x <= EDGE && ov_rect.width() > EDGE * 2.5 {
                                DragMode::TrimLeft
                            } else if ov_rect.right() - pos.x <= EDGE && ov_rect.width() > EDGE * 2.5 {
                                DragMode::TrimRight
                            } else {
                                DragMode::Move
                            };
                            self.overlay_drag = Some(OverlayDrag {
                                id: ov_id,
                                mode,
                                press_x: pos.x,
                                origin_start: ov.start,
                                origin_dur: ov.duration,
                                before: self.project.clone(),
                            });
                        }
                    } else if let Some(hit) = hits.iter().rev().find(|h| h.rect.contains(pos)) {
                        self.pause();
                        let mods = ui.input(|i| i.modifiers);
                        if mods.command || mods.shift {
                            if let Some(p) = self.selected_clips.iter().position(|&x| x == hit.clip_id) {
                                self.selected_clips.remove(p);
                                self.selected_clip = self.selected_clips.last().copied();
                            } else {
                                self.selected_clips.push(hit.clip_id);
                                self.selected_clip = Some(hit.clip_id);
                            }
                            self.selected_track = Some(hit.track);
                        } else {
                            self.selected_clip = Some(hit.clip_id);
                            self.selected_clips = vec![hit.clip_id];
                            self.selected_track = Some(hit.track);
                        }
                        self.selected_overlay = None;
                        self.overlay_drag = None;
                        self.marquee = None;
                        if self.project.clip_locked(hit.clip_id) {
                            self.drag = None;
                            self.scrub = false;
                            self.status = "Track is locked".into();
                        } else if let Some(clip) = self.project.clip(hit.clip_id).cloned() {
                            let local_x = pos.x - hit.rect.left();
                            let mode = if local_x <= EDGE && hit.rect.width() > EDGE * 2.5 {
                                DragMode::TrimLeft
                            } else if hit.rect.right() - pos.x <= EDGE && hit.rect.width() > EDGE * 2.5 {
                                DragMode::TrimRight
                            } else {
                                DragMode::Move
                            };
                            self.drag = Some(DragState {
                                clip_id: hit.clip_id,
                                mode,
                                press_x: pos.x,
                                origin_start: clip.start,
                                origin_in: clip.in_point,
                                origin_dur: clip.duration,
                                speed: clip.speed.max(0.1) as f64,
                                fade_origin: 0.0,
                                kf_index: 0,
                                kf_origin: 0.0,
                                before: self.project.clone(),
                            });
                            self.drag_changed = false;
                            self.scrub = false;
                        }
                    } else if pos.x >= content_left && pos.y <= area.top() + RULER_H + 2.0 {
                        self.pause();
                        self.drag = None;
                        self.overlay_drag = None;
                        self.scrub = true;
                        let t = ((pos.x - content_left + self.scroll_x) / self.zoom) as f64;
                        let th = (10.0 / self.zoom.max(0.1) as f64).max(0.04);
                        let t = self.snap_beat(t, th);
                        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
                    } else if pos.x >= content_left && pos.y > area.top() + RULER_H {
                        let mods = ui.input(|i| i.modifiers);
                        if !mods.command && !mods.shift {
                            self.selected_clip = None;
                            self.selected_clips.clear();
                            self.selected_track = None;
                        }
                        self.selected_overlay = None;
                        self.drag = None;
                        self.scrub = false;
                        self.marquee = Some((pos, pos));
                    }
                }
            }
        }

        if let Some((start, _)) = self.marquee {
            if down {
                if let Some(pos) = pointer {
                    self.marquee = Some((start, pos));
                }
            } else {
                let end = pointer.unwrap_or(start);
                let r = Rect::from_two_pos(start, end);
                if r.width() > 3.0 || r.height() > 3.0 {
                    let ids: Vec<u64> = hits
                        .iter()
                        .filter(|h| h.rect.intersects(r))
                        .map(|h| h.clip_id)
                        .collect();
                    if !ids.is_empty() {
                        self.selected_clip = ids.last().copied();
                        self.selected_clips = ids;
                        self.selected_track = hits
                            .iter()
                            .find(|h| self.selected_clip == Some(h.clip_id))
                            .map(|h| h.track);
                        self.status = format!("{} clips selected", self.selected_clips.len());
                    }
                }
                self.marquee = None;
            }
        }

        if self.scrub {
            if down {
                if let Some(pos) = pointer {
                    if pos.x >= content_left {
                        let t = ((pos.x - content_left + self.scroll_x) / self.zoom) as f64;
                        let th = (10.0 / self.zoom.max(0.1) as f64).max(0.04);
                        let t = self.snap_beat(t, th);
                        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
                    }
                }
            } else {
                self.scrub = false;
            }
        }

        // Overlay block drag: move, trim left or trim right.
        if let Some(ov_drag) = self.overlay_drag.clone() {
            if !down {
                if self.drag_changed {
                    if self.undo.len() >= 50 {
                        self.undo.remove(0);
                    }
                    self.undo.push(ov_drag.before.clone());
                    self.redo.clear();
                    self.dirty = true;
                    self.auto_save();
                }
                self.overlay_drag = None;
                self.drag_changed = false;
                self.status = "Overlay updated".into();
            } else if let Some(pos) = pointer {
                self.apply_overlay_drag(&ov_drag, pos);
            }
        }

        if let Some(drag) = self.drag.clone() {
            if !down {
                if self.drag_changed {
                    if self.undo.len() >= 50 {
                        self.undo.remove(0);
                    }
                    self.undo.push(drag.before.clone());
                    self.redo.clear();
                    self.dirty = true;
                    self.auto_save();
                }
                if drag.mode == DragMode::Keyframe {
                    if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        c.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
                    }
                }
                self.drag = None;
                self.drag_changed = false;
            } else if let Some(pos) = pointer {
                // 0.4.17 auto-scroll while a clip is dragged near the timeline edge.
                if content_w > 1.0 {
                    if pos.x < content_left + 22.0 && self.scroll_x > 0.0 {
                        self.scroll_x = (self.scroll_x - 14.0).clamp(0.0, max_scroll_x);
                    } else if pos.x > content_right - 22.0 && self.scroll_x < max_scroll_x {
                        self.scroll_x = (self.scroll_x + 14.0).clamp(0.0, max_scroll_x);
                    }
                }
                let first_track_top = row_ys.first().copied().unwrap_or(tracks_top + TRACK_H + TRACK_GAP);
                self.apply_drag(&drag, pos, &display, first_track_top, content_left);
                match drag.mode {
                    DragMode::Move => ui.ctx().set_cursor_icon(CursorIcon::Grabbing),
                    DragMode::TrimLeft | DragMode::TrimRight | DragMode::FadeIn | DragMode::FadeOut | DragMode::Keyframe => {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal)
                    }
                }
            }
        }
        if self.overlay_drag.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    }

    fn apply_overlay_drag(&mut self, drag: &OverlayDrag, pos: Pos2) {
        let Some(ov) = self.project.overlay(drag.id).cloned() else {
            self.overlay_drag = None;
            return;
        };
        let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
        let mut changed = false;
        match drag.mode {
            DragMode::Move => {
                let mut start = (drag.origin_start + dt).max(0.0);
                if self.snap || self.snap_beats {
                    if let Some(s) = self.snap_value(start, None) {
                        start = s.max(0.0);
                    }
                }
                if (ov.start - start).abs() > 1e-9 {
                    if let Some(o) = self.project.overlay_mut(drag.id) {
                        o.start = start;
                    }
                    changed = true;
                }
            }
            DragMode::TrimLeft => {
                let end = drag.origin_start + drag.origin_dur;
                let mut ns = (drag.origin_start + dt).clamp(0.0, end - 0.1);
                if self.snap || self.snap_beats {
                    if let Some(s) = self.snap_value(ns, None) {
                        ns = s.clamp(0.0, end - 0.1);
                    }
                }
                if let Some(o) = self.project.overlay_mut(drag.id) {
                    if (o.start - ns).abs() > 1e-9 || (o.duration - (end - ns)).abs() > 1e-9 {
                        o.start = ns;
                        o.duration = end - ns;
                        changed = true;
                    }
                }
            }
            DragMode::TrimRight => {
                let mut ne = (drag.origin_start + drag.origin_dur + dt).max(drag.origin_start + 0.1);
                if self.snap || self.snap_beats {
                    if let Some(s) = self.snap_value(ne, None) {
                        ne = s.max(drag.origin_start + 0.1);
                    }
                }
                let dur = ne - drag.origin_start;
                if let Some(o) = self.project.overlay_mut(drag.id) {
                    if (o.duration - dur).abs() > 1e-9 {
                        o.duration = dur;
                        changed = true;
                    }
                }
            }
            DragMode::FadeIn | DragMode::FadeOut | DragMode::Keyframe => {}
        }
        if changed {
            self.dirty = true;
            self.drag_changed = true;
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
    }

    fn apply_drag(&mut self, drag: &DragState, pos: Pos2, display: &[usize], tracks_top: f32, content_left: f32) {
        let Some((cur_ti, _)) = self.project.locate_clip(drag.clip_id) else {
            self.drag = None;
            return;
        };
        let Some(clip_asset) = self
            .project
            .clip(drag.clip_id)
            .and_then(|c| self.project.asset(c.asset_id))
            .cloned()
        else {
            return;
        };
        let mut changed = false;

        // Fade handles drag horizontally: right lengthens the fade in, left
        // lengthens the fade out. The value stops at 45 percent of the clip.
        if matches!(drag.mode, DragMode::FadeIn | DragMode::FadeOut) {
            let dt = (pos.x - drag.press_x) / self.zoom.max(0.1);
            let val = Self::fade_drag_value(
                drag.fade_origin,
                dt,
                drag.origin_dur,
                matches!(drag.mode, DragMode::FadeIn),
            );
            if let Some(c) = self.project.clip_mut(drag.clip_id) {
                if matches!(drag.mode, DragMode::FadeIn) {
                    if (c.fade_in - val).abs() > 1e-6 {
                        c.fade_in = val;
                        changed = true;
                    }
                } else if (c.fade_out - val).abs() > 1e-6 {
                    c.fade_out = val;
                    changed = true;
                }
            }
            if changed {
                self.dirty = true;
                self.drag_changed = true;
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.sync_audio_if_playing();
                self.status = format!(
                    "{} {:.2}s",
                    if matches!(drag.mode, DragMode::FadeIn) { "Fade in" } else { "Fade out" },
                    val
                );
            }
            return;
        }

        // Keyframe diamonds drag along the clip.
        if drag.mode == DragMode::Keyframe {
            let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
            let mut nt = (drag.kf_origin + dt).clamp(0.0, drag.origin_dur);
            if self.snap || self.snap_beats {
                if let Some(s) = self.snap_value(drag.origin_start + nt, None) {
                    nt = (s - drag.origin_start).clamp(0.0, drag.origin_dur);
                }
            }
            if let Some(c) = self.project.clip_mut(drag.clip_id) {
                if let Some(k) = c.keyframes.get_mut(drag.kf_index) {
                    if (k.time - nt).abs() > 1e-6 {
                        k.time = nt;
                        changed = true;
                    }
                }
            }
            if changed {
                self.playhead = (drag.origin_start + nt).clamp(0.0, self.total_duration().max(0.0));
                self.dirty = true;
                self.drag_changed = true;
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.status = format!("Keyframe moved to {:.2}s", nt);
            }
            return;
        }

        match drag.mode {
            DragMode::Move => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let mut start = (drag.origin_start + dt).max(0.0);
                if self.snap {
                    let end = start + drag.origin_dur;
                    let s_snap = self.snap_value(start, Some(drag.clip_id));
                    let e_snap = self.snap_value(end, Some(drag.clip_id));
                    match (s_snap, e_snap) {
                        (Some(s), Some(e)) => {
                            if (s - start).abs() <= (e - end).abs() {
                                start = s;
                            } else {
                                start = e - drag.origin_dur;
                            }
                        }
                        (Some(s), None) => start = s,
                        (None, Some(e)) => start = e - drag.origin_dur,
                        _ => {}
                    }
                }
                start = start.max(0.0);

                // Pick the lane under the pointer if it can hold this clip.
                // `tracks_top` is the top of the first displayed track row.
                // Map the pointer to a row with the current per-track heights.
                let rel_y = pos.y - tracks_top;
                let mut target_lane: isize = -1;
                let mut lane_y = 0.0f32;
                for (di, &ti) in display.iter().enumerate() {
                    let h = self.project.tracks.get(ti).map(|t| if t.height > 0.0 { t.height.clamp(40.0, 170.0) } else { TRACK_H }).unwrap_or(TRACK_H);
                    if rel_y >= lane_y && rel_y < lane_y + h + TRACK_GAP * 0.5 {
                        target_lane = di as isize;
                        break;
                    }
                    lane_y += h + TRACK_GAP;
                }
                let mut target_ti = cur_ti;
                if target_lane >= 0 && (target_lane as usize) < display.len() {
                    let candidate = display[target_lane as usize];
                    let tk = self.project.tracks[candidate].kind;
                    let ok = match tk {
                        TrackKind::Video => clip_asset.kind == TrackKind::Video,
                        TrackKind::Audio => clip_asset.has_audio && clip_asset.kind == TrackKind::Audio,
                    };
                    if ok {
                        target_ti = candidate;
                    }
                }
                // Find the nearest free slot. This lets a clip move past
                // another clip on the same track (reorder by dragging).
                if let Some(new_start) = Self::resolve_drop_start(
                    &self.project,
                    target_ti,
                    Some(drag.clip_id),
                    start,
                    drag.origin_dur,
                ) {
                    if target_ti != cur_ti {
                        if let Some(clip) = self.project.remove_clip(drag.clip_id) {
                            let mut moved = clip;
                            moved.start = new_start;
                            self.project.tracks[target_ti].clips.push(moved);
                            if self.selected_track.is_some() {
                                self.selected_track = Some(target_ti);
                            }
                            changed = true;
                        }
                    } else if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        if (c.start - new_start).abs() > 1e-9 {
                            c.start = new_start;
                            changed = true;
                        }
                    }
                    // 0.4.10: move every other selected clip by the same delta.
                    let delta = new_start - drag.origin_start;
                    if delta.abs() > 1e-9 && self.selected_clips.len() > 1 {
                        let others: Vec<u64> = self
                            .selected_clips
                            .iter()
                            .copied()
                            .filter(|&cid| cid != drag.clip_id)
                            .filter(|cid| !self.project.clip_locked(*cid))
                            .collect();
                        for cid in others {
                            if self.project.clip(cid).is_none() {
                                continue;
                            }
                            // Original start in the pre-drag snapshot.
                            let orig = drag
                                .before
                                .tracks
                                .iter()
                                .flat_map(|t| t.clips.iter())
                                .find(|c| c.id == cid)
                                .map(|c| c.start);
                            if let Some(orig) = orig {
                                let ns = (orig + delta).max(0.0);
                                if let Some(c) = self.project.clip_mut(cid) {
                                    if (c.start - ns).abs() > 1e-9 {
                                        c.start = ns;
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            DragMode::TrimLeft => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let end = drag.origin_start + drag.origin_dur;
                let min_start = drag.origin_start - drag.origin_in / drag.speed;
                let mut ns = (drag.origin_start + dt).clamp(min_start.max(0.0), end - 0.05);
                if self.snap || self.snap_beats {
                    if let Some(s) = self.snap_value(ns, Some(drag.clip_id)) {
                        ns = s;
                    }
                }
                ns = ns.clamp(min_start.max(0.0), end - 0.05);
                if !self.project.overlaps(cur_ti, Some(drag.clip_id), ns, end) {
                    if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        let new_in = (drag.origin_in + (ns - drag.origin_start) * drag.speed).max(0.0);
                        let new_dur = end - ns;
                        if (c.start - ns).abs() > 1e-9 || (c.duration - new_dur).abs() > 1e-9 || (c.in_point - new_in).abs() > 1e-9 {
                            c.start = ns;
                            c.in_point = new_in;
                            c.duration = new_dur;
                            changed = true;
                        }
                    }
                }
            }
            DragMode::TrimRight => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let max_end = drag.origin_start + (clip_asset.duration - drag.origin_in) / drag.speed;
                let mut ne = (drag.origin_start + drag.origin_dur + dt)
                    .clamp(drag.origin_start + 0.05, max_end);
                if self.snap || self.snap_beats {
                    if let Some(s) = self.snap_value(ne, Some(drag.clip_id)) {
                        ne = s;
                    }
                }
                ne = ne.clamp(drag.origin_start + 0.05, max_end);
                if !self.project.overlaps(cur_ti, Some(drag.clip_id), drag.origin_start, ne) {
                    if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        let new_dur = ne - drag.origin_start;
                        if (c.duration - new_dur).abs() > 1e-9 {
                            c.duration = new_dur;
                            changed = true;
                        }
                    }
                }
            }
            DragMode::FadeIn | DragMode::FadeOut | DragMode::Keyframe => {}
        }

        if changed {
            self.dirty = true;
            self.drag_changed = true;
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
        let _ = content_left;
    }
}

#[allow(dead_code)]
fn _keep(_: &Clip, _: &Overlay) {}
