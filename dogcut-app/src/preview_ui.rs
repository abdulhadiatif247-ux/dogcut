use crate::app::{truncate_name, CanvasOverlayDrag, DogCutApp};
use crate::theme::*;
use dogcut_core::model::{Overlay, OverlayKind, StickerShape, WatermarkMode};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Frame, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2,
};

impl DogCutApp {
    pub(crate) fn preview_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG))
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                let painter = ui.painter().clone();
                rr_gradient(
                    &painter,
                    area,
                    0.0,
                    Color32::from_rgb(17, 17, 18),
                    Color32::from_rgb(8, 8, 9),
                );

                // Player title strip.
                let top_h = 34.0;
                let controls_h = 48.0;
                let top = Rect::from_min_size(area.min, Vec2::new(area.width(), top_h));
                painter.text(
                    top.left_center() + Vec2::new(14.0, 0.0),
                    Align2::LEFT_CENTER,
                    "Player-Timeline 01",
                    FontId::new(12.5, egui::FontFamily::Proportional),
                    TEXT,
                );
                if !self.status.is_empty() {
                    let status = truncate_name(&self.status, 64);
                    let sw = top.width() - 250.0;
                    if sw > 80.0 {
                        let sp = painter.with_clip_rect(Rect::from_min_max(
                            Pos2::new(top.left() + 150.0, top.top()),
                            Pos2::new(top.right() - 170.0, top.bottom()),
                        ));
                        sp.text(
                            top.left_center() + Vec2::new(150.0, 0.0),
                            Align2::LEFT_CENTER,
                            status,
                            FontId::new(11.0, egui::FontFamily::Proportional),
                            TEXT_3,
                        );
                    }
                }

                // Preview zoom controls (top right).
                let mut zoom_out = false;
                let mut zoom_in = false;
                let mut zoom_fit = false;
                let zoom_label = if (self.preview_zoom - 1.0).abs() < 0.01 {
                    "Fit".to_string()
                } else {
                    format!("{:.0}%", self.preview_zoom * 100.0)
                };
                let btn_w = 28.0;
                let fit_w = 46.0;
                let plus = Rect::from_min_size(Pos2::new(top.right() - 12.0 - btn_w, top.top() + 4.0), Vec2::new(btn_w, 26.0));
                let fit = Rect::from_min_size(Pos2::new(plus.left() - 2.0 - fit_w, top.top() + 4.0), Vec2::new(fit_w, 26.0));
                let minus = Rect::from_min_size(Pos2::new(fit.left() - 2.0 - btn_w, top.top() + 4.0), Vec2::new(btn_w, 26.0));
                zoom_out = preview_button(ui, minus, "pv_zoom_out", "-", false);
                zoom_fit = preview_button(ui, fit, "pv_zoom_fit", &zoom_label, (self.preview_zoom - 1.0).abs() < 0.01);
                zoom_in = preview_button(ui, plus, "pv_zoom_in", "+", false);
                if zoom_out {
                    self.preview_zoom = (self.preview_zoom * 0.85).clamp(0.5, 2.0);
                }
                if zoom_in {
                    self.preview_zoom = (self.preview_zoom * 1.18).clamp(0.5, 2.0);
                }
                if zoom_fit {
                    self.preview_zoom = 1.0;
                }

                let usable = Rect::from_min_max(
                    Pos2::new(area.left() + 12.0, area.top() + top_h),
                    Pos2::new(area.right() - 12.0, area.bottom() - controls_h),
                );
                let fit_scale = (usable.width() / 16.0).min(usable.height() / 9.0).max(10.0);
                let scale = fit_scale * self.preview_zoom;
                let canvas = Rect::from_center_size(usable.center(), Vec2::new(16.0 * scale, 9.0 * scale));

                // The frame texture is composed on a worker thread (poll_preview
                // in the app loop). Nothing here waits for image decoding.
                let clip_rect = canvas.intersect(usable);
                let cp = ui.painter().with_clip_rect(usable);
                rr_fill(&cp, canvas.expand(1.5), 3.5, Color32::from_rgb(1, 1, 1));
                if let Some(tex) = &self.preview_tex {
                    rr_image(
                        &cp,
                        tex.id(),
                        canvas,
                        2.0,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                rr_stroke(&cp, canvas.expand(1.5), 3.5, Stroke::new(1.0, Color32::from_rgb(42, 42, 43)));

                // Overlays: text, captions and stickers. Remember their screen
                // rectangles so they can be dragged on the canvas.
                let active: Vec<Overlay> = self
                    .project
                    .overlays
                    .iter()
                    .filter(|o| self.playhead >= o.start && self.playhead < o.end())
                    .cloned()
                    .collect();
                let mut hits: Vec<(u64, Rect)> = Vec::new();
                if !active.is_empty() {
                    let op = ui.painter().with_clip_rect(clip_rect);
                    for ov in &active {
                        if let Some(r) = draw_overlay(&op, canvas, ov) {
                            hits.push((ov.id, r));
                        }
                    }
                    if let Some(sel) = self.selected_overlay {
                        if let Some((_, r)) = hits.iter().find(|(id, _)| *id == sel) {
                            let outline = r.expand(3.0).intersect(clip_rect);
                            rr_stroke(&op, outline, 3.0, Stroke::new(1.4, Color32::from_rgb(235, 235, 235)));
                        }
                    }
                }
                self.overlay_hits = hits;

                if self.project.assets.is_empty() {
                    painter.text(
                        canvas.center() + Vec2::new(0.0, -10.0),
                        Align2::CENTER_CENTER,
                        "Add media to get started",
                        FontId::new(17.0, egui::FontFamily::Proportional),
                        TEXT_2,
                    );
                    painter.text(
                        canvas.center() + Vec2::new(0.0, 16.0),
                        Align2::CENTER_CENTER,
                        "Use Import on the left, or drop photos, videos and music in this window",
                        FontId::new(11.5, egui::FontFamily::Proportional),
                        TEXT_3,
                    );
                } else if !self.playing && self.total_duration() <= 0.01 && self.project.overlays.is_empty() {
                    painter.text(
                        canvas.center(),
                        Align2::CENTER_CENTER,
                        "Drag a clip from Media to the timeline",
                        FontId::new(14.0, egui::FontFamily::Proportional),
                        TEXT_2,
                    );
                }

                // Watermark box outline on the preview.
                if self.project.watermark_enabled && self.project.watermark_mode != WatermarkMode::Off {
                    let bx = self.project.watermark_box;
                    let wr = Rect::from_min_size(
                        Pos2::new(canvas.left() + bx[0] * canvas.width(), canvas.top() + bx[1] * canvas.height()),
                        Vec2::new((bx[2] * canvas.width()).max(4.0), (bx[3] * canvas.height()).max(4.0)),
                    );
                    let op = ui.painter().with_clip_rect(clip_rect);
                    rr_stroke(&op, wr, 0.0, Stroke::new(1.5, Color32::WHITE));
                    for corner in [wr.left_top(), wr.right_top(), wr.left_bottom(), wr.right_bottom()] {
                        rr_fill(&op, Rect::from_center_size(corner, Vec2::splat(5.0)), 1.0, Color32::WHITE);
                    }
                    if wr.top() > canvas.top() + 14.0 {
                        op.text(
                            wr.left_top() + Vec2::new(0.0, -10.0),
                            Align2::LEFT_CENTER,
                            "Watermark box",
                            FontId::new(10.5, egui::FontFamily::Proportional),
                            Color32::WHITE,
                        );
                    }
                }
                if self.box_draw_mode {
                    let op = ui.painter().with_clip_rect(clip_rect);
                    op.text(
                        canvas.center() + Vec2::new(0.0, -canvas.height() * 0.32),
                        Align2::CENTER_CENTER,
                        "Drag to draw the watermark box",
                        FontId::new(13.0, egui::FontFamily::Proportional),
                        Color32::from_rgb(245, 230, 180),
                    );
                }

                // Canvas mouse actions: draw box, pick colour, drag overlays or
                // play / pause.
                let canvas_resp = ui.interact(clip_rect, ui.id().with("preview_canvas"), Sense::click_and_drag());
                let to_norm = |pos: Pos2| -> (f32, f32) {
                    (
                        ((pos.x - canvas.left()) / canvas.width().max(1.0)).clamp(0.0, 1.0),
                        ((pos.y - canvas.top()) / canvas.height().max(1.0)).clamp(0.0, 1.0),
                    )
                };
                if self.box_draw_mode {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                    if canvas_resp.drag_started() {
                        if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                            if clip_rect.contains(pos) {
                                self.begin_box_drag(to_norm(pos));
                            }
                        }
                    }
                    if self.box_drag_start.is_some() {
                        if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                            self.apply_box_drag(to_norm(pos));
                        }
                        let down = ui.ctx().input(|i| i.pointer.primary_down());
                        if canvas_resp.drag_stopped() || !down {
                            self.finish_box_drag();
                        }
                    }
                } else if self.pick_color_mode {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                    if canvas_resp.clicked() {
                        let mut picked: Option<[u8; 3]> = None;
                        if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                            if clip_rect.contains(pos) {
                                let (nx, ny) = to_norm(pos);
                                if let Some(img) = self.preview_frame.as_ref() {
                                    let px = ((nx * img.width() as f32) as u32).min(img.width().saturating_sub(1));
                                    let py = ((ny * img.height() as f32) as u32).min(img.height().saturating_sub(1));
                                    let p = img.get_pixel(px, py);
                                    picked = Some([p[0], p[1], p[2]]);
                                }
                            }
                        }
                        if let Some(rgb) = picked {
                            self.timed("Pick key colour", |s| s.finish_pick_color(rgb));
                        }
                    }
                } else {
                    let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
                    let down = ui.ctx().input(|i| i.pointer.primary_down());

                    // Start dragging a text or sticker that sits under the pointer.
                    if canvas_resp.drag_started() {
                        if let Some(pos) = pointer {
                            if let Some(&(ov_id, _)) = self.overlay_hits.iter().rev().find(|(_, r)| r.contains(pos)) {
                                self.pause();
                                if let Some(ov) = self.project.overlay(ov_id).cloned() {
                                    self.canvas_overlay_drag = Some(CanvasOverlayDrag {
                                        id: ov_id,
                                        start_pos: pos,
                                        canvas,
                                        origin_x: ov.x,
                                        origin_y: ov.y,
                                        before: self.project.clone(),
                                    });
                                    self.select_overlay(Some(ov_id));
                                    self.status = "Drag to move. Release to place.".into();
                                }
                            }
                        }
                    }
                    if let Some(cd) = self.canvas_overlay_drag.clone() {
                        if down {
                            if let Some(pos) = pointer {
                                let dx = (pos.x - cd.start_pos.x) / cd.canvas.width().max(1.0);
                                let dy = (pos.y - cd.start_pos.y) / cd.canvas.height().max(1.0);
                                let nx = (cd.origin_x + dx).clamp(0.02, 0.98);
                                let ny = (cd.origin_y + dy).clamp(0.02, 0.98);
                                if let Some(o) = self.project.overlay_mut(cd.id) {
                                    if (o.x - nx).abs() > 1e-6 || (o.y - ny).abs() > 1e-6 {
                                        o.x = nx;
                                        o.y = ny;
                                        self.dirty = true;
                                        self.preview_rev = self.preview_rev.wrapping_add(1);
                                    }
                                }
                            }
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        } else {
                            let moved = self
                                .project
                                .overlay(cd.id)
                                .map(|o| (o.x - cd.origin_x).abs() > 1e-4 || (o.y - cd.origin_y).abs() > 1e-4)
                                .unwrap_or(false);
                            if moved {
                                if self.undo.len() >= 50 {
                                    self.undo.remove(0);
                                }
                                self.undo.push(cd.before.clone());
                                self.redo.clear();
                                self.dirty = true;
                                self.auto_save();
                                self.status = "Moved overlay".into();
                            }
                            self.canvas_overlay_drag = None;
                        }
                    } else {
                        if canvas_resp.hovered() {
                            let over_ov = pointer
                                .map(|p| self.overlay_hits.iter().any(|(_, r)| r.contains(p)))
                                .unwrap_or(false);
                            ui.ctx().set_cursor_icon(if over_ov { CursorIcon::Grab } else { CursorIcon::PointingHand });
                        }
                        if canvas_resp.clicked() {
                            let clicked_ov = pointer
                                .and_then(|p| self.overlay_hits.iter().rev().find(|(_, r)| r.contains(p)).map(|(id, _)| *id));
                            if let Some(id) = clicked_ov {
                                self.select_overlay(Some(id));
                                self.status = "Overlay selected".into();
                            } else {
                                self.timed("Play", |s| s.toggle_play(ctx));
                            }
                        }
                    }
                }

                // Bottom transport bar.
                let bar_cy = area.bottom() - controls_h / 2.0;
                let fps = self.project.fps.max(1);
                painter.text(
                    Pos2::new(area.left() + 14.0, bar_cy),
                    Align2::LEFT_CENTER,
                    format!(
                        "{} / {}",
                        format_timecode(self.playhead, fps),
                        format_timecode(self.total_duration(), fps)
                    ),
                    FontId::new(11.5, egui::FontFamily::Monospace),
                    TEXT_2,
                );

                let prev_rect = Rect::from_center_size(Pos2::new(area.center().x - 52.0, bar_cy), Vec2::new(32.0, 30.0));
                let play_rect = Rect::from_center_size(Pos2::new(area.center().x, bar_cy), Vec2::new(42.0, 32.0));
                let next_rect = Rect::from_center_size(Pos2::new(area.center().x + 52.0, bar_cy), Vec2::new(32.0, 30.0));
                let prev_resp = ui.interact(prev_rect, ui.id().with("pv_prev"), Sense::click());
                let play_resp = ui.interact(play_rect, ui.id().with("pv_play"), Sense::click());
                let next_resp = ui.interact(next_rect, ui.id().with("pv_next"), Sense::click());

                let tp = ui.painter_at(prev_rect);
                let prev_col = if prev_resp.hovered() { TEXT } else { TEXT_2 };
                tp.line_segment([Pos2::new(prev_rect.center().x - 4.0, prev_rect.center().y - 5.0), Pos2::new(prev_rect.center().x - 4.0, prev_rect.center().y + 5.0)], Stroke::new(1.8, prev_col));
                tp.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(prev_rect.center().x + 4.0, prev_rect.center().y - 5.0),
                        Pos2::new(prev_rect.center().x - 2.0, prev_rect.center().y),
                        Pos2::new(prev_rect.center().x + 4.0, prev_rect.center().y + 5.0),
                    ],
                    prev_col,
                    Stroke::NONE,
                ));

                let pp = ui.painter_at(play_rect);
                let fill = if play_resp.is_pointer_button_down_on() {
                    Color32::from_rgb(205, 205, 205)
                } else if play_resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(232, 232, 232)
                };
                rr_fill(&pp, play_rect, 6.0, fill);
                let c = play_rect.center();
                if self.playing {
                    rr_fill(&pp, Rect::from_min_size(Pos2::new(c.x - 6.5, c.y - 6.5), Vec2::new(4.5, 13.0)), 1.0, BLACK);
                    rr_fill(&pp, Rect::from_min_size(Pos2::new(c.x + 2.0, c.y - 6.5), Vec2::new(4.5, 13.0)), 1.0, BLACK);
                } else {
                    pp.add(egui::Shape::convex_polygon(
                        vec![Pos2::new(c.x - 4.5, c.y - 6.5), Pos2::new(c.x + 7.0, c.y), Pos2::new(c.x - 4.5, c.y + 6.5)],
                        BLACK,
                        Stroke::NONE,
                    ));
                }

                let np = ui.painter_at(next_rect);
                let next_col = if next_resp.hovered() { TEXT } else { TEXT_2 };
                np.line_segment([Pos2::new(next_rect.center().x + 4.0, next_rect.center().y - 5.0), Pos2::new(next_rect.center().x + 4.0, next_rect.center().y + 5.0)], Stroke::new(1.8, next_col));
                np.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(next_rect.center().x - 4.0, next_rect.center().y - 5.0),
                        Pos2::new(next_rect.center().x + 2.0, next_rect.center().y),
                        Pos2::new(next_rect.center().x - 4.0, next_rect.center().y + 5.0),
                    ],
                    next_col,
                    Stroke::NONE,
                ));

                for resp in [&prev_resp, &play_resp, &next_resp] {
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                }
                if prev_resp.clicked() {
                    self.nudge_playhead(-1.0 / fps as f64);
                }
                if next_resp.clicked() {
                    self.nudge_playhead(1.0 / fps as f64);
                }
                if play_resp.clicked() {
                    self.timed("Play", |s| s.toggle_play(ctx));
                }

                // Small hint on the right of the transport bar.
                painter.text(
                    Pos2::new(area.right() - 14.0, bar_cy),
                    Align2::RIGHT_CENTER,
                    "Space: play  \u{00B7}  S: split  \u{00B7}  Del: delete",
                    FontId::new(10.5, egui::FontFamily::Proportional),
                    TEXT_3,
                );
            });
    }
}

fn preview_button(ui: &mut egui::Ui, rect: Rect, key: &str, label: &str, active: bool) -> bool {
    let resp = ui.interact(rect, ui.id().with(key), Sense::click());
    let p = ui.painter_at(rect);
    let fill = if active {
        Color32::from_rgb(52, 52, 54)
    } else if resp.hovered() {
        HOVER
    } else {
        Color32::from_rgb(27, 27, 28)
    };
    rr_fill(&p, rect, 5.0, fill);
    rr_stroke(&p, rect, 5.0, Stroke::new(1.0, BORDER_SOFT));
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(11.5, egui::FontFamily::Proportional),
        if resp.hovered() || active { TEXT } else { TEXT_2 },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Draw one text, caption or sticker overlay on the preview canvas. Returns
/// the screen rectangle used for click and drag hit testing.
fn draw_overlay(p: &egui::Painter, canvas: Rect, ov: &Overlay) -> Option<Rect> {
    let center = Pos2::new(canvas.left() + ov.x * canvas.width(), canvas.top() + ov.y * canvas.height());
    let color = Color32::from_gray(ov.gray);
    match ov.kind {
        OverlayKind::Text | OverlayKind::Caption => {
            if ov.text.trim().is_empty() {
                return None;
            }
            let fs = (canvas.height() * ov.size).clamp(8.0, 200.0);
            let galley = p.layout(ov.text.clone(), FontId::new(fs, egui::FontFamily::Proportional), color, f32::INFINITY);
            let pos = center - galley.size() / 2.0;
            let text_rect = Rect::from_min_size(pos, galley.size());
            if ov.kind == OverlayKind::Caption {
                let pad = (fs * 0.25).max(3.0);
                let bg = text_rect.expand(pad);
                rr_fill(p, bg, 3.0, Color32::from_black_alpha(150));
            }
            p.galley(pos, galley, color);
            Some(text_rect.expand(8.0))
        }
        OverlayKind::Sticker => {
            let r = (canvas.height() * ov.size * 0.5).max(3.0);
            let stroke = Stroke::NONE;
            match ov.shape {
                StickerShape::Square => {
                    rr_fill(p, Rect::from_center_size(center, Vec2::splat(r * 1.7)), 2.0, color);
                }
                StickerShape::Circle => {
                    p.circle_filled(center, r, color);
                }
                StickerShape::Triangle => {
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            center + Vec2::new(0.0, -r),
                            center + Vec2::new(r * 0.95, r * 0.8),
                            center + Vec2::new(-r * 0.95, r * 0.8),
                        ],
                        color,
                        stroke,
                    ));
                }
                StickerShape::Star => {
                    let mut mesh = egui::epaint::Mesh::default();
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(center, color);
                    for i in 0..10 {
                        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                        let rr = if i % 2 == 0 { r } else { r * 0.42 };
                        mesh.colored_vertex(center + Vec2::new(angle.cos() * rr, angle.sin() * rr), color);
                    }
                    for i in 0..10 {
                        let a = base + 1 + i;
                        let b = base + 1 + (i + 1) % 10;
                        mesh.add_triangle(base, a, b);
                    }
                    p.add(egui::Shape::mesh(mesh));
                }
            }
            Some(Rect::from_center_size(center, Vec2::splat(r * 2.2 + 8.0)))
        }
    }
}

#[allow(dead_code)]
fn _keep(_: &Ui, _: Rounding) {}
