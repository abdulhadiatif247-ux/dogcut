use crate::app::{
    truncate_name, ClipHit, DogCutApp, DragMode, DragState, EDGE, HEADER_W, RULER_H, TRACK_GAP,
    TRACK_H,
};
use crate::theme::*;
use dogcut_core::model::{Clip, TrackKind};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    Sense, Stroke, Ui, Vec2,
};

impl DogCutApp {
    pub(crate) fn timeline_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline_panel")
            .exact_height(292.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(Color32::from_rgb(17, 17, 18))
                    .inner_margin(Margin::symmetric(10.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ghost_button(ui, "Split", false).clicked() {
                        self.timed("Split", |s| s.split_selected());
                    }
                    if ghost_button(ui, "Delete", false).clicked() {
                        self.timed("Delete clip", |s| s.delete_selected());
                    }
                    ui.add_space(2.0);
                    if ghost_button(ui, "Undo", false).clicked() {
                        self.undo();
                    }
                    if ghost_button(ui, "Redo", false).clicked() {
                        self.redo();
                    }
                    ui.add_space(2.0);
                    if ghost_button(ui, "+ Video", false).clicked() {
                        self.pause();
                        self.push_undo();
                        self.project.add_track(TrackKind::Video);
                        self.auto_save();
                    }
                    if ghost_button(ui, "+ Audio", false).clicked() {
                        self.pause();
                        self.push_undo();
                        self.project.add_track(TrackKind::Audio);
                        self.auto_save();
                    }
                    if ghost_button(ui, if self.snap { "Snap: On" } else { "Snap: Off" }, self.snap).clicked() {
                        self.snap = !self.snap;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, "Fit", false).clicked() {
                            self.fit_timeline();
                        }
                        ui.add_space(4.0);
                        let zoom_before = self.zoom;
                        ui.spacing_mut().slider_width = 108.0;
                        ui.add(
                            egui::Slider::new(&mut self.zoom, 4.0..=120.0)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                        if (self.zoom - zoom_before).abs() > 1e-4 {
                            self.fit_pending = false;
                        }
                        ui.label(egui::RichText::new("Zoom").size(10.5).color(TEXT_3));
                    });
                });
                ui.add_space(3.0);
                self.draw_timeline(ui);
            });
    }

    fn draw_timeline(&mut self, ui: &mut Ui) {
        let project = self.project.clone();
        let avail = ui.available_size();
        let height = avail.y.max(120.0);
        let (area, _response) = ui.allocate_exact_size(Vec2::new(avail.x, height), Sense::click_and_drag());
        let painter = ui.painter().clone();
        gradient_rect(
            &painter,
            area,
            Color32::from_rgb(20, 20, 21),
            Color32::from_rgb(11, 11, 12),
            Rounding::same(6.0),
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
        let tracks_view_h = (height - RULER_H - 10.0).max(40.0);
        let total_tracks_h = display.len() as f32 * (TRACK_H + TRACK_GAP) - TRACK_GAP;
        let max_scroll_y = (total_tracks_h - tracks_view_h + 12.0).max(0.0);
        let total = self.total_duration();
        let content_span = (total as f32 + 10.0) * self.zoom;
        let max_scroll_x = (content_span - content_w).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_scroll_y);
        self.scroll_x = self.scroll_x.clamp(0.0, max_scroll_x);

        // Mouse wheel: shift + wheel scrolls time, plain wheel scrolls tracks.
        let hover_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-1.0, -1.0));
        if area.contains(hover_pos) {
            let (delta, shift) = ui.input(|i| (i.raw_scroll_delta, i.modifiers.shift));
            if shift || delta.x.abs() > delta.y.abs() {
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
        let content_painter = painter.with_clip_rect(content);
        let lane_painter = ui.painter_at(content);

        // Left header background and ruler background.
        painter.rect_filled(
            Rect::from_min_max(area.left_top(), Pos2::new(content_left, area.bottom())),
            Rounding::same(6.0),
            Color32::from_rgb(22, 22, 23),
        );
        lane_painter.rect_filled(
            Rect::from_min_max(Pos2::new(content_left, area.top()), Pos2::new(content_right, area.top() + RULER_H)),
            Rounding::ZERO,
            Color32::from_rgb(22, 22, 23),
        );
        lane_painter.line_segment(
            [Pos2::new(content_left, area.top() + RULER_H), Pos2::new(content_right, area.top() + RULER_H)],
            Stroke::new(1.0, BORDER_SOFT),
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
            let x = content_left + t as f32 * self.zoom - self.scroll_x;
            if x >= content_left - 1.0 && x <= content_right + 1.0 {
                lane_painter.line_segment(
                    [Pos2::new(x, area.top() + RULER_H - 6.0), Pos2::new(x, area.top() + RULER_H)],
                    Stroke::new(1.0, Color32::from_rgb(84, 84, 86)),
                );
                lane_painter.text(
                    Pos2::new(x + 4.0, area.top() + 8.0),
                    Align2::LEFT_TOP,
                    format_short(t as f64),
                    FontId::new(9.5, egui::FontFamily::Proportional),
                    TEXT_3,
                );
            }
            t += step;
        }

        let mut hits: Vec<ClipHit> = Vec::new();
        let min_clip_width = 2.0f32;

        for (di, &ti) in display.iter().enumerate() {
            let y = tracks_top + di as f32 * (TRACK_H + TRACK_GAP);
            if y + TRACK_H < area.top() + RULER_H || y > area.bottom() + 4.0 {
                continue;
            }
            let Some(track) = project.tracks.get(ti) else { continue };
            let kind = track.kind;
            let name = track.name.clone();

            // Track header.
            let header = Rect::from_min_size(Pos2::new(area.left() + 2.0, y), Vec2::new(HEADER_W - 8.0, TRACK_H));
            let hp = painter.with_clip_rect(Rect::from_min_max(
                Pos2::new(area.left(), area.top() + RULER_H),
                Pos2::new(content_left - 2.0, area.bottom()),
            ));
            hp.rect_filled(header, Rounding::same(5.0), Color32::from_rgb(28, 28, 30));
            hp.rect_stroke(header, Rounding::same(5.0), Stroke::new(1.0, BORDER_SOFT));
            hp.text(
                Pos2::new(header.left() + 10.0, header.center().y - 7.0),
                Align2::LEFT_CENTER,
                &name,
                FontId::new(12.0, egui::FontFamily::Proportional),
                TEXT,
            );
            hp.text(
                Pos2::new(header.left() + 10.0, header.center().y + 9.0),
                Align2::LEFT_CENTER,
                if kind == TrackKind::Video { "VIDEO" } else { "AUDIO" },
                FontId::new(8.5, egui::FontFamily::Proportional),
                TEXT_3,
            );
            let kind_bar = Rect::from_min_size(Pos2::new(header.left(), header.top() + 10.0), Vec2::new(2.5, header.height() - 20.0));
            hp.rect_filled(kind_bar, Rounding::same(1.0), Color32::from_rgb(86, 86, 88));

            // Lane.
            let lane = Rect::from_min_size(Pos2::new(content_left, y), Vec2::new(content_w, TRACK_H));
            lane_painter.rect_filled(lane, Rounding::same(5.0), Color32::from_rgb(23, 23, 24));
            lane_painter.rect_stroke(lane, Rounding::same(5.0), Stroke::new(1.0, BORDER_SOFT));

            // Clips.
            for clip in &track.clips {
                let x0 = content_left + clip.start as f32 * self.zoom - self.scroll_x;
                let w = (clip.duration as f32 * self.zoom).max(min_clip_width);
                let x1 = x0 + w;
                if x1 < content_left || x0 > content_right - 4.0 {
                    continue;
                }
                let rect = Rect::from_min_max(Pos2::new(x0, y + 3.0), Pos2::new(x1, y + TRACK_H - 3.0));
                let selected = self.selected_clip == Some(clip.id);
                let top = if selected { Color32::from_rgb(78, 78, 80) } else { Color32::from_rgb(52, 52, 54) };
                let bottom = if selected { Color32::from_rgb(46, 46, 48) } else { Color32::from_rgb(32, 32, 34) };
                let mut mesh = egui::epaint::Mesh::default();
                mesh.colored_vertex(rect.left_top(), top);
                mesh.colored_vertex(rect.right_top(), top);
                mesh.colored_vertex(rect.right_bottom(), bottom);
                mesh.colored_vertex(rect.left_bottom(), bottom);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                content_painter.add(egui::Shape::mesh(mesh));

                let clip_painter = content_painter.with_clip_rect(rect.intersect(content).shrink(1.0));
                if kind == TrackKind::Video {
                    if let Some(frames) = self.thumbs.get(&clip.asset_id).filter(|f| !f.is_empty()) {
                        let tile_h = rect.height();
                        let tile_w = (tile_h * 16.0 / 9.0).max(24.0);
                        let mut tx = rect.left();
                        let mut k = 0usize;
                        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                        while tx < rect.right() {
                            let tr = Rect::from_min_size(Pos2::new(tx, rect.top()), Vec2::new(tile_w, tile_h));
                            let tex = &frames[k % frames.len()];
                            clip_painter.image(tex.id(), tr, uv, Color32::WHITE);
                            tx += tile_w;
                            k += 1;
                        }
                        // Dark strip behind the clip name.
                        clip_painter.rect_filled(
                            Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), 17.0)),
                            Rounding::ZERO,
                            Color32::from_black_alpha(120),
                        );
                    }
                } else {
                    let mid = rect.center().y + 6.0;
                    let mut bx = rect.left() + 6.0;
                    let mut k = 0u32;
                    while bx < rect.right() - 5.0 {
                        let h = 2.0 + (((clip.id as u32).wrapping_mul(31).wrapping_add(k.wrapping_mul(17))) % 9) as f32;
                        clip_painter.line_segment(
                            [Pos2::new(bx, mid - h), Pos2::new(bx, mid + h)],
                            Stroke::new(1.0, Color32::from_rgb(112, 112, 114)),
                        );
                        bx += 4.0;
                        k += 1;
                    }
                }
                content_painter.rect_stroke(
                    rect,
                    Rounding::same(4.0),
                    Stroke::new(if selected { 1.6 } else { 1.0 }, if selected { TEXT } else { Color32::from_rgb(74, 74, 76) }),
                );

                let asset_name = project
                    .asset(clip.asset_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| "Clip".into());
                if w > 54.0 {
                    clip_painter.text(
                        Pos2::new(rect.left() + 7.0, rect.top() + 8.0),
                        Align2::LEFT_CENTER,
                        truncate_name(&asset_name, ((w - 14.0) / 6.2).max(3.0) as usize),
                        FontId::new(10.5, egui::FontFamily::Proportional),
                        TEXT,
                    );
                    clip_painter.text(
                        Pos2::new(rect.left() + 7.0, rect.bottom() - 8.0),
                        Align2::LEFT_CENTER,
                        format!("{:.1}s", clip.duration),
                        FontId::new(9.0, egui::FontFamily::Proportional),
                        Color32::from_rgb(225, 225, 225),
                    );
                }
                // Source badge for clips with speed change or effects.
                if w > 96.0 && (clip.speed - 1.0).abs() > 0.01 {
                    clip_painter.text(
                        Pos2::new(rect.right() - 6.0, rect.bottom() - 8.0),
                        Align2::RIGHT_CENTER,
                        format!("{:.2}x", clip.speed),
                        FontId::new(9.0, egui::FontFamily::Proportional),
                        Color32::from_rgb(225, 225, 225),
                    );
                }
                hits.push(ClipHit { clip_id: clip.id, track: ti, rect });
            }
        }

        // Empty state hint.
        if project.tracks.iter().all(|t| t.clips.is_empty()) {
            let hint_y = tracks_top + TRACK_H * 0.5;
            if hint_y > area.top() + RULER_H && hint_y < area.bottom() - 10.0 {
                lane_painter.text(
                    Pos2::new(content_left + 22.0, hint_y),
                    Align2::LEFT_CENTER,
                    "Drag material here and start to create",
                    FontId::new(13.0, egui::FontFamily::Proportional),
                    TEXT_2,
                );
            }
        }

        // Playhead.
        let px = content_left + self.playhead as f32 * self.zoom - self.scroll_x;
        if px >= content_left - 0.5 && px <= content_right + 0.5 {
            content_painter.line_segment(
                [Pos2::new(px, area.top() + 3.0), Pos2::new(px, area.bottom() - 2.0)],
                Stroke::new(1.5, TEXT),
            );
            content_painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(px - 5.0, area.top() + RULER_H - 10.0),
                    Pos2::new(px + 5.0, area.top() + RULER_H - 10.0),
                    Pos2::new(px, area.top() + RULER_H - 3.0),
                ],
                TEXT,
                Stroke::NONE,
            ));
        }

        // --- Input handling ---
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let down = ui.input(|i| i.pointer.primary_down());

        if pressed {
            if let Some(pos) = pointer {
                if area.contains(pos) {
                    if let Some(hit) = hits.iter().rev().find(|h| h.rect.contains(pos)) {
                        self.pause();
                        self.selected_clip = Some(hit.clip_id);
                        self.selected_track = Some(hit.track);
                        if let Some(clip) = self.project.clip(hit.clip_id).cloned() {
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
                                press_y: pos.y,
                                origin_start: clip.start,
                                origin_in: clip.in_point,
                                origin_dur: clip.duration,
                                origin_track: hit.track,
                                speed: clip.speed.max(0.1) as f64,
                                before: self.project.clone(),
                            });
                            self.drag_changed = false;
                            self.scrub = false;
                        }
                    } else if pos.x >= content_left && pos.y <= area.top() + RULER_H + 2.0 {
                        self.pause();
                        self.drag = None;
                        self.scrub = true;
                        let t = ((pos.x - content_left + self.scroll_x) / self.zoom) as f64;
                        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
                    } else if pos.x >= content_left && pos.y > area.top() + RULER_H {
                        self.selected_clip = None;
                        self.selected_track = None;
                    }
                }
            }
        }

        if self.scrub {
            if down {
                if let Some(pos) = pointer {
                    if pos.x >= content_left {
                        let t = ((pos.x - content_left + self.scroll_x) / self.zoom) as f64;
                        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
                    }
                }
            } else {
                self.scrub = false;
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
                self.drag = None;
                self.drag_changed = false;
            } else if let Some(pos) = pointer {
                self.apply_drag(&drag, pos, &display, tracks_top, content_left);
                match drag.mode {
                    DragMode::Move => ui.ctx().set_cursor_icon(CursorIcon::Grabbing),
                    DragMode::TrimLeft | DragMode::TrimRight => {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal)
                    }
                }
            }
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
                let target_lane = ((pos.y - tracks_top) / (TRACK_H + TRACK_GAP)).floor() as isize;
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
                let end = start + drag.origin_dur;
                if !self.project.overlaps(target_ti, Some(drag.clip_id), start, end) {
                    if target_ti != cur_ti {
                        if let Some(clip) = self.project.remove_clip(drag.clip_id) {
                            let mut moved = clip;
                            moved.start = start;
                            self.project.tracks[target_ti].clips.push(moved);
                            if self.selected_track.is_some() {
                                self.selected_track = Some(target_ti);
                            }
                            changed = true;
                        }
                    } else if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        if (c.start - start).abs() > 1e-9 {
                            c.start = start;
                            changed = true;
                        }
                    }
                }
            }
            DragMode::TrimLeft => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let end = drag.origin_start + drag.origin_dur;
                let min_start = drag.origin_start - drag.origin_in / drag.speed;
                let mut ns = (drag.origin_start + dt).clamp(min_start.max(0.0), end - 0.05);
                if self.snap {
                    if let Some(s) = self.snap_value(ns, Some(drag.clip_id)) {
                        ns = s;
                    }
                }
                ns = ns.clamp(min_start.max(0.0), end - 0.05);
                if !self.project.overlaps(cur_ti, Some(drag.clip_id), ns, end) {
                    if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        let new_in = (drag.origin_in + (ns - drag.origin_start) * drag.speed).max(0.0);
                        let new_dur = end - ns;
                        if (c.start - ns).abs() > 1e-9 || (c.duration - new_dur).abs() > 1e-9 {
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
                if self.snap {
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
fn _keep(_: &Clip) {}
