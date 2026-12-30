use crate::app::{preview_quality_name, truncate_name, CanvasOverlayDrag, ClipDragState, DogCutApp};
use crate::theme::*;
use crate::icons::{draw_icon, Icon};
use dogcut_core::model::WatermarkMode;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Frame, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2,
};

impl DogCutApp {
    pub(crate) fn preview_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(bg()))
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                let painter = ui.painter().clone();
                rr_gradient(
                    &painter,
                    area,
                    0.0,
                    shade(17, 17, 18),
                    shade(8, 8, 9),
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
                    text(),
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
                            text_3(),
                        );
                    }
                }

                // Preview zoom controls (top right).
                let btn_w = 28.0;
                let fit_w = 28.0;
                let plus = Rect::from_min_size(Pos2::new(top.right() - 12.0 - btn_w, top.top() + 4.0), Vec2::new(btn_w, 26.0));
                let fit = Rect::from_min_size(Pos2::new(plus.left() - 2.0 - fit_w, top.top() + 4.0), Vec2::new(fit_w, 26.0));
                let minus = Rect::from_min_size(Pos2::new(fit.left() - 2.0 - btn_w, top.top() + 4.0), Vec2::new(btn_w, 26.0));
                let zoom_out = preview_icon_button(ui, minus, "pv_zoom_out", Icon::Minus, false, "Zoom out");
                let zoom_fit = preview_icon_button(ui, fit, "pv_zoom_fit", Icon::Fit, (self.preview_zoom - 1.0).abs() < 0.01, "Fit to window");
                let zoom_in = preview_icon_button(ui, plus, "pv_zoom_in", Icon::Plus, false, "Zoom in");
                if zoom_out {
                    self.preview_zoom = (self.preview_zoom * 0.85).clamp(0.5, 2.0);
                }
                if zoom_in {
                    self.preview_zoom = (self.preview_zoom * 1.18).clamp(0.5, 2.0);
                }
                if zoom_fit {
                    self.preview_zoom = 1.0;
                }

                // Canvas ratio button, left of the zoom controls.
                let ratio_rect = Rect::from_min_size(
                    Pos2::new(minus.left() - 8.0 - 52.0, top.top() + 4.0),
                    Vec2::new(52.0, 26.0),
                );
                let ratio_resp = ui.interact(ratio_rect, ui.id().with("pv_ratio"), Sense::click());
                let ratio_open = self.aspect_menu_pos.is_some();
                let rp = ui.painter_at(ratio_rect);
                rr_fill(
                    &rp,
                    ratio_rect,
                    8.0,
                    if ratio_open {
                        shade(52, 52, 54)
                    } else if ratio_resp.hovered() {
                        hover()
                    } else {
                        shade(27, 27, 28)
                    },
                );
                rr_stroke(&rp, ratio_rect, 8.0, Stroke::new(1.0_f32, border_soft()));
                rp.text(
                    ratio_rect.center(),
                    Align2::CENTER_CENTER,
                    dogcut_core::model::Project::aspect_name(self.project.aspect),
                    FontId::new(11.5, egui::FontFamily::Proportional),
                    if ratio_resp.hovered() || ratio_open { text() } else { text_2() },
                );
                if ratio_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if ratio_resp.on_hover_text("Canvas aspect ratio").clicked() {
                    self.aspect_menu_pos = if self.aspect_menu_pos.is_some() {
                        None
                    } else {
                        self.aspect_menu_fresh = true;
                        Some(Pos2::new(ratio_rect.left(), ratio_rect.bottom() + 4.0))
                    };
                }
                // Crop editor confirm and cancel icons, left of the ratio button.
                if self.crop_mode {
                    let ok_rect = Rect::from_min_size(
                        Pos2::new(ratio_rect.left() - 8.0 - 28.0, top.top() + 4.0),
                        Vec2::new(28.0, 26.0),
                    );
                    let no_rect = Rect::from_min_size(
                        Pos2::new(ok_rect.left() - 2.0 - 28.0, top.top() + 4.0),
                        Vec2::new(28.0, 26.0),
                    );
                    if preview_icon_button(ui, ok_rect, "pv_crop_ok", Icon::Check, true, "Apply crop") {
                        self.confirm_crop();
                    }
                    if preview_icon_button(ui, no_rect, "pv_crop_cancel", Icon::Close, false, "Cancel crop") {
                        self.cancel_crop();
                    }
                }

                // 0.4.13 preview quality dropdown: Full, Half or Quarter.
                let q_right = if self.crop_mode {
                    ratio_rect.left() - 8.0 - 28.0 - 2.0 - 28.0 - 6.0
                } else {
                    ratio_rect.left() - 8.0
                };
                let q_rect = Rect::from_min_size(Pos2::new(q_right - 62.0, top.top() + 4.0), Vec2::new(62.0, 26.0));
                let q_open = self.quality_menu_pos.is_some();
                let q_resp = ui.interact(q_rect, ui.id().with("pv_quality"), Sense::click());
                let qp = ui.painter_at(q_rect);
                rr_fill(
                    &qp,
                    q_rect,
                    8.0,
                    if q_open {
                        shade(52, 52, 54)
                    } else if q_resp.hovered() {
                        hover()
                    } else {
                        shade(27, 27, 28)
                    },
                );
                rr_stroke(&qp, q_rect, 8.0, Stroke::new(1.0_f32, border_soft()));
                qp.text(
                    Pos2::new(q_rect.left() + 9.0, q_rect.center().y),
                    Align2::LEFT_CENTER,
                    preview_quality_name(self.preview_quality),
                    FontId::new(11.5, egui::FontFamily::Proportional),
                    if q_resp.hovered() || q_open { text() } else { text_2() },
                );
                // Small down chevron.
                let cp = Pos2::new(q_rect.right() - 11.0, q_rect.center().y);
                qp.add(egui::Shape::convex_polygon(
                    vec![Pos2::new(cp.x - 3.5, cp.y - 2.0), Pos2::new(cp.x + 3.5, cp.y - 2.0), Pos2::new(cp.x, cp.y + 2.5)],
                    if q_resp.hovered() || q_open { text() } else { text_2() },
                    Stroke::NONE,
                ));
                if q_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if q_resp
                    .on_hover_text("Preview quality: Full, Half or Quarter. Export always stays at full quality.")
                    .clicked()
                {
                    self.quality_menu_pos = if self.quality_menu_pos.is_some() {
                        None
                    } else {
                        self.quality_menu_fresh = true;
                        Some(Pos2::new(q_rect.left(), q_rect.bottom() + 4.0))
                    };
                }

                // 0.4.15 full screen preview button, left of the quality box.
                let fs_rect = Rect::from_min_size(Pos2::new(q_rect.left() - 8.0 - 28.0, top.top() + 4.0), Vec2::new(28.0, 26.0));
                if preview_icon_button(ui, fs_rect, "pv_fullscreen", Icon::Fullscreen, self.theater_mode, "Full screen preview (F)") {
                    self.theater_mode = !self.theater_mode;
                    self.status = if self.theater_mode { "Full screen preview. Esc exits.".into() } else { "Full screen preview off".into() };
                }

                let usable = Rect::from_min_max(
                    Pos2::new(area.left() + 12.0, area.top() + top_h),
                    Pos2::new(area.right() - 12.0, area.bottom() - controls_h),
                );
                let (aw, ah) = dogcut_core::model::Project::aspect_ratio(self.project.aspect);
                let fit_scale = (usable.width() / aw as f32).min(usable.height() / ah as f32).max(10.0);
                let scale = fit_scale * self.preview_zoom;
                let canvas = Rect::from_center_size(usable.center(), Vec2::new(aw as f32 * scale, ah as f32 * scale));

                // The frame texture is composed on a worker thread (poll_preview
                // in the app loop). Nothing here waits for image decoding.
                let clip_rect = canvas.intersect(usable);
                let cp = ui.painter().with_clip_rect(usable);
                rr_fill(&cp, canvas.expand(1.5), 3.5, shade(1, 1, 1));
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
                rr_stroke(&cp, canvas.expand(1.5), 3.5, Stroke::new(1.0_f32, shade(42, 42, 43)));

                // Overlays (text, captions, stickers, avatars) are drawn into
                // the preview frame by the shared art renderer, so the preview
                // matches the export. Here we only compute their screen
                // rectangles for click and drag hit testing.
                let mut hits: Vec<(u64, Rect)> = Vec::new();
                let (pw, ph) = self.project.preview_size();
                for ov in &self.project.overlays {
                    if self.playhead >= ov.start && self.playhead < ov.end() {
                        let tl = (self.playhead - ov.start).max(0.0);
                        let (x0, y0, x1, y1) = dogcut_core::art::overlay_hit_rect(ov, tl, pw, ph);
                        let r = Rect::from_min_max(
                            Pos2::new(canvas.left() + x0 / pw as f32 * canvas.width(), canvas.top() + y0 / ph as f32 * canvas.height()),
                            Pos2::new(canvas.left() + x1 / pw as f32 * canvas.width(), canvas.top() + y1 / ph as f32 * canvas.height()),
                        );
                        hits.push((ov.id, r.expand(3.0)));
                    }
                }
                if let Some(sel) = self.selected_overlay {
                    if let Some((_, r)) = hits.iter().find(|(id, _)| *id == sel) {
                        let op = ui.painter().with_clip_rect(clip_rect);
                        let outline = r.expand(3.0).intersect(clip_rect);
                        rr_stroke(&op, outline, 3.0, Stroke::new(1.4_f32, shade(235, 235, 235)));
                        for corner in [outline.left_top(), outline.right_top(), outline.left_bottom(), outline.right_bottom()] {
                            rr_fill(&op, Rect::from_center_size(corner, Vec2::splat(6.0)), 3.0, Color32::WHITE);
                        }
                    }
                }
                self.overlay_hits = hits;

                if self.project.assets.is_empty() && self.project.overlays.is_empty() {
                    painter.text(
                        canvas.center() + Vec2::new(0.0, -10.0),
                        Align2::CENTER_CENTER,
                        "Add media to get started",
                        FontId::new(17.0, egui::FontFamily::Proportional),
                        text_2(),
                    );
                    painter.text(
                        canvas.center() + Vec2::new(0.0, 16.0),
                        Align2::CENTER_CENTER,
                        "Use Import on the left, or drop photos, videos and music in this window",
                        FontId::new(11.5, egui::FontFamily::Proportional),
                        text_3(),
                    );
                } else if !self.playing && self.total_duration() <= 0.01 && self.project.overlays.is_empty() {
                    painter.text(
                        canvas.center(),
                        Align2::CENTER_CENTER,
                        "Drag a clip from Media to the timeline",
                        FontId::new(14.0, egui::FontFamily::Proportional),
                        text_2(),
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
                    rr_stroke(&op, wr, 0.0, Stroke::new(1.5_f32, Color32::WHITE));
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
                // Crop box on the preview: dim outside, white frame, thirds grid
                // and four square corner handles.
                if self.crop_mode {
                    if let Some(cid) = self.selected_clip {
                        if let Some(c) = self.project.clip(cid) {
                            let cr = Rect::from_min_size(
                                Pos2::new(
                                    canvas.left() + c.crop_x.clamp(0.0, 1.0) * canvas.width(),
                                    canvas.top() + c.crop_y.clamp(0.0, 1.0) * canvas.height(),
                                ),
                                Vec2::new(
                                    c.crop_w.clamp(0.05, 1.0) * canvas.width(),
                                    c.crop_h.clamp(0.05, 1.0) * canvas.height(),
                                ),
                            );
                            let op = ui.painter().with_clip_rect(canvas);
                            let dim = Color32::from_black_alpha(125);
                            op.rect_filled(Rect::from_min_max(canvas.min, Pos2::new(canvas.right(), cr.top())), 0.0, dim);
                            op.rect_filled(Rect::from_min_max(Pos2::new(canvas.left(), cr.bottom()), canvas.max), 0.0, dim);
                            op.rect_filled(Rect::from_min_max(Pos2::new(canvas.left(), cr.top()), Pos2::new(cr.left(), cr.bottom())), 0.0, dim);
                            op.rect_filled(Rect::from_min_max(Pos2::new(cr.right(), cr.top()), Pos2::new(canvas.right(), cr.bottom())), 0.0, dim);
                            op.rect_stroke(cr, Rounding::ZERO, Stroke::new(1.5_f32, Color32::WHITE));
                            for i in 1..3 {
                                let fx = cr.left() + cr.width() * i as f32 / 3.0;
                                let fy = cr.top() + cr.height() * i as f32 / 3.0;
                                op.line_segment([Pos2::new(fx, cr.top()), Pos2::new(fx, cr.bottom())], Stroke::new(0.8_f32, Color32::from_white_alpha(150)));
                                op.line_segment([Pos2::new(cr.left(), fy), Pos2::new(cr.right(), fy)], Stroke::new(0.8_f32, Color32::from_white_alpha(150)));
                            }
                            for corner in [cr.left_top(), cr.right_top(), cr.left_bottom(), cr.right_bottom()] {
                                let hr = Rect::from_center_size(corner, Vec2::splat(11.0));
                                rr_fill(&op, hr, 2.0, Color32::WHITE);
                                rr_stroke(&op, hr, 2.0, Stroke::new(1.0_f32, shade(20, 20, 22)));
                            }
                            op.text(
                                cr.center() + Vec2::new(0.0, 0.0),
                                Align2::CENTER_CENTER,
                                "Drag the corners to crop",
                                FontId::new(11.0, egui::FontFamily::Proportional),
                                Color32::from_white_alpha(200),
                            );
                        }
                    }
                }
                // 0.4.7 mask outline on the preview: drag inside to move,
                // drag a corner handle to resize.
                let mask_active = !self.crop_mode
                    && !self.box_draw_mode
                    && !self.pick_color_mode
                    && self
                        .selected_clip
                        .and_then(|cid| self.project.clip(cid))
                        .map(|c| c.mask_shape != 0)
                        .unwrap_or(false);
                if mask_active {
                    if let Some(c) = self.selected_clip.and_then(|cid| self.project.clip(cid)) {
                        let center = Pos2::new(
                            canvas.left() + c.mask_x * canvas.width(),
                            canvas.top() + c.mask_y * canvas.height(),
                        );
                        let hw = c.mask_w.clamp(0.02, 2.0) * 0.5 * canvas.width();
                        let hh = c.mask_h.clamp(0.02, 2.0) * 0.5 * canvas.height();
                        let ang = c.mask_rot.to_radians();
                        let (sn, cs) = ang.sin_cos();
                        let corner = |sx: f32, sy: f32| {
                            Pos2::new(center.x + sx * hw * cs - sy * hh * sn, center.y + sx * hw * sn + sy * hh * cs)
                        };
                        let cs4 = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                        let op = ui.painter().with_clip_rect(canvas);
                        for i in 0..4 {
                            op.line_segment([cs4[i], cs4[(i + 1) % 4]], Stroke::new(1.5_f32, Color32::from_white_alpha(235)));
                        }
                        for corner in cs4 {
                            let hr = Rect::from_center_size(corner, Vec2::splat(9.0));
                            rr_fill(&op, hr, 2.0, Color32::WHITE);
                            rr_stroke(&op, hr, 2.0, Stroke::new(1.0_f32, shade(20, 20, 22)));
                        }
                        op.text(
                            Pos2::new(center.x, center.y),
                            Align2::CENTER_CENTER,
                            "Drag to move. Corners resize.",
                            FontId::new(11.0, egui::FontFamily::Proportional),
                            Color32::from_white_alpha(210),
                        );
                    }
                }
                // 0.4.11 selected clip outline, corner handles and rotate handle.
                let gizmo_on = !self.crop_mode
                    && !self.box_draw_mode
                    && !self.pick_color_mode
                    && self.selected_overlay.is_none();
                let gizmo = if gizmo_on {
                    self.selected_clip.and_then(|cid| clip_gizmo(canvas, &self.project, cid, self.playhead))
                } else {
                    None
                };
                if let Some(g) = &gizmo {
                    let op = ui.painter().with_clip_rect(canvas);
                    for i in 0..4 {
                        op.line_segment([g.corners[i], g.corners[(i + 1) % 4]], Stroke::new(1.3_f32, Color32::from_white_alpha(225)));
                    }
                    op.line_segment([g.top_mid, g.rot_handle], Stroke::new(1.2_f32, Color32::from_white_alpha(220)));
                    op.circle_filled(g.rot_handle, 5.5, Color32::WHITE);
                    op.circle_stroke(g.rot_handle, 5.5, Stroke::new(1.0_f32, shade(20, 20, 22)));
                    for corner in g.corners {
                        let hr = Rect::from_center_size(corner, Vec2::splat(9.0));
                        rr_fill(&op, hr, 2.0, Color32::WHITE);
                        rr_stroke(&op, hr, 2.0, Stroke::new(1.0_f32, shade(20, 20, 22)));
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
                } else if self.crop_mode {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                    let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
                    let down = ui.ctx().input(|i| i.pointer.primary_down());
                    if canvas_resp.drag_started() {
                        if let (Some(pos), Some(cid)) = (pointer, self.selected_clip) {
                            if let Some(c) = self.project.clip(cid) {
                                let nx = (pos.x - canvas.left()) / canvas.width().max(1.0);
                                let ny = (pos.y - canvas.top()) / canvas.height().max(1.0);
                                let corners = [
                                    (c.crop_x, c.crop_y),
                                    (c.crop_x + c.crop_w, c.crop_y),
                                    (c.crop_x, c.crop_y + c.crop_h),
                                    (c.crop_x + c.crop_w, c.crop_y + c.crop_h),
                                ];
                                let mut best = 0u8;
                                let mut bd = f32::MAX;
                                for (i, (cx, cy)) in corners.iter().enumerate() {
                                    let d = (nx - cx).abs() + (ny - cy).abs();
                                    if d < bd {
                                        bd = d;
                                        best = i as u8;
                                    }
                                }
                                self.crop_corner = Some(best);
                            }
                        }
                    }
                    if !down {
                        self.crop_corner = None;
                    } else if let (Some(corner), Some(pos), Some(cid)) = (self.crop_corner, pointer, self.selected_clip) {
                        let nx = ((pos.x - canvas.left()) / canvas.width().max(1.0)).clamp(0.0, 1.0);
                        let ny = ((pos.y - canvas.top()) / canvas.height().max(1.0)).clamp(0.0, 1.0);
                        let mut changed = false;
                        if let Some(c) = self.project.clip_mut(cid) {
                            let (mut l, mut t) = (c.crop_x.clamp(0.0, 0.94), c.crop_y.clamp(0.0, 0.94));
                            let (mut r, mut b) = ((c.crop_x + c.crop_w).clamp(0.06, 1.0), (c.crop_y + c.crop_h).clamp(0.06, 1.0));
                            match corner {
                                0 => {
                                    l = nx.min(r - 0.1);
                                    t = ny.min(b - 0.1);
                                }
                                1 => {
                                    r = nx.max(l + 0.1);
                                    t = ny.min(b - 0.1);
                                }
                                2 => {
                                    l = nx.min(r - 0.1);
                                    b = ny.max(t + 0.1);
                                }
                                _ => {
                                    r = nx.max(l + 0.1);
                                    b = ny.max(t + 0.1);
                                }
                            }
                            let (nl, nt, nr, nb) = (l.clamp(0.0, 0.9), t.clamp(0.0, 0.9), r.clamp(0.1, 1.0), b.clamp(0.1, 1.0));
                            if (c.crop_x - nl).abs() > 1e-4
                                || (c.crop_y - nt).abs() > 1e-4
                                || (c.crop_x + c.crop_w - nr).abs() > 1e-4
                                || (c.crop_y + c.crop_h - nb).abs() > 1e-4
                            {
                                c.crop_x = nl;
                                c.crop_y = nt;
                                c.crop_w = (nr - nl).max(0.1);
                                c.crop_h = (nb - nt).max(0.1);
                                changed = true;
                            }
                        }
                        if changed {
                            self.preview_rev = self.preview_rev.wrapping_add(1);
                        }
                    }
                } else if mask_active {
                    let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
                    let down = ui.ctx().input(|i| i.pointer.primary_down());
                    let some_clip = self.selected_clip.and_then(|cid| self.project.clip(cid).cloned());
                    if let Some(c) = some_clip {
                        let center = Pos2::new(
                            canvas.left() + c.mask_x * canvas.width(),
                            canvas.top() + c.mask_y * canvas.height(),
                        );
                        let hw = c.mask_w.clamp(0.02, 2.0) * 0.5 * canvas.width();
                        let hh = c.mask_h.clamp(0.02, 2.0) * 0.5 * canvas.height();
                        let ang = c.mask_rot.to_radians();
                        let (sn, cs) = ang.sin_cos();
                        let corner = |sx: f32, sy: f32| {
                            Pos2::new(center.x + sx * hw * cs - sy * hh * sn, center.y + sx * hw * sn + sy * hh * cs)
                        };
                        let cs4 = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                        if canvas_resp.drag_started() {
                            if let Some(pos) = pointer {
                                let near = cs4.iter().position(|p| p.distance(pos) < 16.0);
                                if let Some(ci) = near {
                                    self.mask_drag = Some(ci as u8 + 1);
                                    self.mask_grab = (0.0, 0.0);
                                } else if pos.x >= center.x - hw && pos.x <= center.x + hw && pos.y >= center.y - hh && pos.y <= center.y + hh {
                                    self.mask_drag = Some(0);
                                    let nx = (pos.x - canvas.left()) / canvas.width().max(1.0);
                                    let ny = (pos.y - canvas.top()) / canvas.height().max(1.0);
                                    self.mask_grab = (c.mask_x - nx, c.mask_y - ny);
                                } else {
                                    self.mask_drag = None;
                                }
                            }
                        }
                        if !down {
                            self.mask_drag = None;
                        } else if let (Some(mode), Some(pos)) = (self.mask_drag, pointer) {
                            let nx = (pos.x - canvas.left()) / canvas.width().max(1.0);
                            let ny = (pos.y - canvas.top()) / canvas.height().max(1.0);
                            let mut changed = false;
                            if let Some(c) = self.selected_clip.and_then(|cid| self.project.clip_mut(cid)) {
                                if mode == 0 {
                                    let nxp = (nx + self.mask_grab.0).clamp(0.0, 1.0);
                                    let nyp = (ny + self.mask_grab.1).clamp(0.0, 1.0);
                                    if (c.mask_x - nxp).abs() > 1e-4 || (c.mask_y - nyp).abs() > 1e-4 {
                                        c.mask_x = nxp;
                                        c.mask_y = nyp;
                                        changed = true;
                                    }
                                } else {
                                    let nw = ((nx - c.mask_x).abs() * 2.0).clamp(0.05, 1.5);
                                    let nh = ((ny - c.mask_y).abs() * 2.0).clamp(0.05, 1.5);
                                    if (c.mask_w - nw).abs() > 1e-4 || (c.mask_h - nh).abs() > 1e-4 {
                                        c.mask_w = nw;
                                        c.mask_h = nh;
                                        changed = true;
                                    }
                                }
                            }
                            if changed {
                                self.preview_rev = self.preview_rev.wrapping_add(1);
                            }
                        }
                    }
                    if self.mask_drag.is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    } else if canvas_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grab);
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
                } else if let Some(g) = gizmo {
                    // 0.4.11 drag inside to move, corner to scale, top handle to rotate.
                    let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
                    let down = ui.ctx().input(|i| i.pointer.primary_down());
                    let inside = |pos: Pos2| -> bool {
                        let dx = pos.x - g.center.x;
                        let dy = pos.y - g.center.y;
                        let (sn, cs) = g.rot.to_radians().sin_cos();
                        let lx = dx * cs + dy * sn;
                        let ly = -dx * sn + dy * cs;
                        lx.abs() <= g.hw && ly.abs() <= g.hh
                    };
                    if canvas_resp.drag_started() {
                        if let Some(pos) = pointer {
                            let near_rot = pos.distance(g.rot_handle) < 16.0;
                            let near_corner = g.corners.iter().any(|p| p.distance(pos) < 16.0);
                            let mode = if near_rot {
                                3u8
                            } else if near_corner {
                                2
                            } else if inside(pos) {
                                1
                            } else {
                                0
                            };
                            if mode != 0 {
                                self.pause();
                                if let Some(c) = self.project.clip(g.cid).cloned() {
                                    let local = (self.playhead - c.start).clamp(0.0, c.duration.max(0.0));
                                    let st = c.state_at(local);
                                    self.clip_drag = Some(ClipDragState {
                                        clip_id: g.cid,
                                        mode,
                                        press: pos,
                                        canvas,
                                        center: g.center,
                                        origin_x: st.0,
                                        origin_y: st.1,
                                        origin_scale: st.2,
                                        origin_rot: st.3,
                                        before: self.project.clone(),
                                        moved: false,
                                    });
                                    self.selected_clip = Some(g.cid);
                                    self.selected_clips = vec![g.cid];
                                }
                            }
                        }
                    }
                    if let Some(cd) = self.clip_drag.clone() {
                        if let (true, Some(pos)) = (down, pointer) {
                            let mut changed = false;
                            let playhead = self.playhead;
                            if let Some(c) = self.project.clip_mut(cd.clip_id) {
                                let local = (playhead - c.start).clamp(0.0, c.duration.max(0.0));
                                let has_keys = !c.keyframes.is_empty();
                                match cd.mode {
                                    1 => {
                                        let nx = (cd.origin_x + (pos.x - cd.press.x) / cd.canvas.width().max(1.0)).clamp(-1.0, 1.0);
                                        let ny = (cd.origin_y + (pos.y - cd.press.y) / cd.canvas.height().max(1.0)).clamp(-1.0, 1.0);
                                        if has_keys {
                                            let i = c.set_keyframe_at(local);
                                            let k = &mut c.keyframes[i];
                                            if (k.x - nx).abs() > 1e-5 || (k.y - ny).abs() > 1e-5 {
                                                k.x = nx;
                                                k.y = ny;
                                                changed = true;
                                            }
                                        } else if (c.pos_x - nx).abs() > 1e-5 || (c.pos_y - ny).abs() > 1e-5 {
                                            c.pos_x = nx;
                                            c.pos_y = ny;
                                            changed = true;
                                        }
                                    }
                                    2 => {
                                        let d0 = cd.press.distance(cd.center).max(4.0);
                                        let d1 = pos.distance(cd.center).max(4.0);
                                        let ns = (cd.origin_scale * (d1 / d0)).clamp(0.05, 4.0);
                                        if has_keys {
                                            let i = c.set_keyframe_at(local);
                                            let k = &mut c.keyframes[i];
                                            if (k.scale - ns).abs() > 1e-5 {
                                                k.scale = ns;
                                                changed = true;
                                            }
                                        } else if (c.scale - ns).abs() > 1e-5 {
                                            c.scale = ns;
                                            changed = true;
                                        }
                                    }
                                    _ => {
                                        let a0 = (cd.press.y - cd.center.y).atan2(cd.press.x - cd.center.x);
                                        let a1 = (pos.y - cd.center.y).atan2(pos.x - cd.center.x);
                                        let nr = cd.origin_rot + (a1 - a0).to_degrees();
                                        let nr = ((nr + 180.0) % 360.0 + 360.0) % 360.0 - 180.0;
                                        if has_keys {
                                            let i = c.set_keyframe_at(local);
                                            let k = &mut c.keyframes[i];
                                            if (k.rotation - nr).abs() > 1e-4 {
                                                k.rotation = nr;
                                                changed = true;
                                            }
                                        } else if (c.rotation - nr).abs() > 1e-4 {
                                            c.rotation = nr;
                                            changed = true;
                                        }
                                    }
                                }
                            }
                            if changed {
                                if let Some(state) = self.clip_drag.as_mut() {
                                    state.moved = true;
                                }
                                self.dirty = true;
                                self.preview_rev = self.preview_rev.wrapping_add(1);
                            }
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        } else {
                            let cd = self.clip_drag.take().unwrap_or(cd);
                            if cd.moved {
                                if self.undo.len() >= 50 {
                                    self.undo.remove(0);
                                }
                                self.undo.push(cd.before.clone());
                                self.redo.clear();
                                self.dirty = true;
                                self.auto_save();
                                self.status = match cd.mode {
                                    1 => "Moved clip on preview",
                                    2 => "Scaled clip on preview",
                                    _ => "Rotated clip on preview",
                                }
                                .into();
                            }
                        }
                    } else if canvas_resp.hovered() {
                        if let Some(pos) = pointer {
                            let near_rot = pos.distance(g.rot_handle) < 16.0;
                            let near_corner = g.corners.iter().any(|p| p.distance(pos) < 16.0);
                            if near_rot || near_corner || inside(pos) {
                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                            } else {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if canvas_resp.clicked() && !inside(pos) && !near_rot && !near_corner {
                                self.timed("Play", |s| s.toggle_play(ctx));
                            }
                        }
                    } else if canvas_resp.clicked() {
                        self.timed("Play", |s| s.toggle_play(ctx));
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
                                    let tl = (self.playhead - ov.start).max(0.0);
                                    let state = ov.state_at(tl);
                                    self.canvas_overlay_drag = Some(CanvasOverlayDrag {
                                        id: ov_id,
                                        start_pos: pos,
                                        canvas,
                                        origin_x: state.x,
                                        origin_y: state.y,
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
                                let playhead = self.playhead;
                                let mut changed = false;
                                if let Some(o) = self.project.overlay_mut(cd.id) {
                                    if o.keyframes.is_empty() {
                                        if (o.x - nx).abs() > 1e-6 || (o.y - ny).abs() > 1e-6 {
                                            o.x = nx;
                                            o.y = ny;
                                            changed = true;
                                        }
                                    } else {
                                        let tl = (playhead - o.start).clamp(0.0, o.duration.max(0.0));
                                        let i = o.add_keyframe(tl);
                                        if (o.keyframes[i].x - nx).abs() > 1e-6 || (o.keyframes[i].y - ny).abs() > 1e-6 {
                                            o.keyframes[i].x = nx;
                                            o.keyframes[i].y = ny;
                                            changed = true;
                                        }
                                    }
                                }
                                if changed {
                                    self.dirty = true;
                                    self.preview_rev = self.preview_rev.wrapping_add(1);
                                }
                            }
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        } else {
                            let playhead = self.playhead;
                            let moved = self
                                .project
                                .overlay(cd.id)
                                .map(|o| {
                                    let tl = (playhead - o.start).max(0.0);
                                    let s = o.state_at(tl);
                                    (s.x - cd.origin_x).abs() > 1e-4 || (s.y - cd.origin_y).abs() > 1e-4
                                })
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
                    text_2(),
                );

                let prev_rect = Rect::from_center_size(Pos2::new(area.center().x - 52.0, bar_cy), Vec2::new(32.0, 30.0));
                let play_rect = Rect::from_center_size(Pos2::new(area.center().x, bar_cy), Vec2::new(42.0, 32.0));
                let next_rect = Rect::from_center_size(Pos2::new(area.center().x + 52.0, bar_cy), Vec2::new(32.0, 30.0));
                let prev_resp = ui.interact(prev_rect, ui.id().with("pv_prev"), Sense::click());
                let play_resp = ui.interact(play_rect, ui.id().with("pv_play"), Sense::click());
                let next_resp = ui.interact(next_rect, ui.id().with("pv_next"), Sense::click());

                let tp = ui.painter_at(prev_rect);
                let prev_col = if prev_resp.hovered() { text() } else { text_2() };
                tp.line_segment([Pos2::new(prev_rect.center().x - 4.0, prev_rect.center().y - 5.0), Pos2::new(prev_rect.center().x - 4.0, prev_rect.center().y + 5.0)], Stroke::new(1.8_f32, prev_col));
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
                    shade(205, 205, 205)
                } else if play_resp.hovered() {
                    Color32::WHITE
                } else {
                    shade(232, 232, 232)
                };
                rr_fill(&pp, play_rect, 6.0, fill);
                let c = play_rect.center();
                if self.playing {
                    rr_fill(&pp, Rect::from_min_size(Pos2::new(c.x - 6.5, c.y - 6.5), Vec2::new(4.5, 13.0)), 1.0, on_primary());
                    rr_fill(&pp, Rect::from_min_size(Pos2::new(c.x + 2.0, c.y - 6.5), Vec2::new(4.5, 13.0)), 1.0, on_primary());
                } else {
                    pp.add(egui::Shape::convex_polygon(
                        vec![Pos2::new(c.x - 4.5, c.y - 6.5), Pos2::new(c.x + 7.0, c.y), Pos2::new(c.x - 4.5, c.y + 6.5)],
                        on_primary(),
                        Stroke::NONE,
                    ));
                }

                let np = ui.painter_at(next_rect);
                let next_col = if next_resp.hovered() { text() } else { text_2() };
                np.line_segment([Pos2::new(next_rect.center().x + 4.0, next_rect.center().y - 5.0), Pos2::new(next_rect.center().x + 4.0, next_rect.center().y + 5.0)], Stroke::new(1.8_f32, next_col));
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
                    text_3(),
                );
            });
    }
}

impl DogCutApp {
    /// 0.4.15 Full screen preview: a black cover over the whole window with
    /// the preview frame fitted in the middle. Click plays or pauses, the X
    /// button or Esc exits.
    pub(crate) fn theater_preview(&mut self, ctx: &egui::Context) {
        if !self.theater_mode || self.screen != crate::app::Screen::Editor {
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("dogcut_theater"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                let p = ui.painter();
                p.rect_filled(rect, Rounding::ZERO, Color32::from_rgb(4, 4, 5));
                let (aw, ah) = dogcut_core::model::Project::aspect_ratio(self.project.aspect);
                let pad = 18.0f32;
                let scale = ((rect.width() - pad * 2.0) / aw as f32)
                    .min((rect.height() - pad * 2.0) / ah as f32)
                    .max(10.0);
                let canvas = Rect::from_center_size(rect.center(), Vec2::new(aw as f32 * scale, ah as f32 * scale));
                rr_fill(p, canvas.expand(1.5), 3.5, shade(1, 1, 1));
                if let Some(tex) = &self.preview_tex {
                    rr_image(
                        p,
                        tex.id(),
                        canvas,
                        2.0,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                rr_stroke(p, canvas.expand(1.5), 3.5, Stroke::new(1.0_f32, shade(42, 42, 43)));

                // Exit button at the top right.
                let ex = Rect::from_min_size(Pos2::new(rect.right() - 48.0, rect.top() + 14.0), Vec2::new(32.0, 32.0));
                let over_ex = ctx.input(|i| i.pointer.hover_pos()).map(|q| ex.contains(q)).unwrap_or(false);
                let ep = ui.painter_at(ex);
                rr_fill(&ep, ex, 8.0, if over_ex { shade(64, 64, 66) } else { Color32::from_rgba_unmultiplied(28, 28, 30, 225) });
                rr_stroke(&ep, ex, 8.0, Stroke::new(1.0_f32, border_soft()));
                draw_icon(&ep, ex.center(), Icon::Close, 15.0, Color32::WHITE);

                // Timecode and play state at the bottom.
                let fps = self.project.fps.max(1);
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 22.0),
                    Align2::CENTER_CENTER,
                    format!(
                        "{} / {}   \u{00B7}   Click: play or pause   \u{00B7}   Esc: exit",
                        format_timecode(self.playhead, fps),
                        format_timecode(self.total_duration(), fps)
                    ),
                    FontId::new(12.0, egui::FontFamily::Proportional),
                    Color32::from_rgba_unmultiplied(222, 222, 222, 225),
                );
                if resp.hovered() || over_ex {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    if over_ex {
                        self.theater_mode = false;
                    } else {
                        let c = ctx.clone();
                        self.timed("Play", |s| s.toggle_play(&c));
                    }
                }
            });
    }
}

/// 0.4.11 geometry of the selected clip on the preview canvas.
struct ClipGizmo {
    cid: u64,
    center: Pos2,
    hw: f32,
    hh: f32,
    rot: f32,
    corners: [Pos2; 4],
    top_mid: Pos2,
    rot_handle: Pos2,
}

fn clip_gizmo(canvas: Rect, project: &dogcut_core::model::Project, cid: u64, playhead: f64) -> Option<ClipGizmo> {
    let clip = project.clip(cid)?;
    if playhead < clip.start || playhead >= clip.end() {
        return None;
    }
    if clip.layout_cell[2] > 0.001 || clip.layout_cell[3] > 0.001 {
        return None;
    }
    let asset = project.asset(clip.asset_id)?;
    if asset.kind != dogcut_core::model::TrackKind::Video {
        return None;
    }
    let mut aw = asset.width.max(1) as f32;
    let mut ah = asset.height.max(1) as f32;
    if clip.rotate90 % 2 == 1 {
        std::mem::swap(&mut aw, &mut ah);
    }
    let local = (playhead - clip.start).clamp(0.0, clip.duration.max(0.0));
    let xf = clip.state_at(local);
    let fx = dogcut_core::anim::clip_fx(clip, local);
    let fit = if clip.fit {
        (canvas.width() / aw).min(canvas.height() / ah)
    } else {
        (canvas.width() / aw).max(canvas.height() / ah)
    };
    let mult = xf.2.clamp(0.05, 4.0) * fx.zoom;
    let hw = (aw * fit * mult * fx.sx.max(0.004) * 0.5).max(1.0);
    let hh = (ah * fit * mult * fx.sy.max(0.004) * 0.5).max(1.0);
    let center = Pos2::new(
        canvas.center().x + (xf.0 + fx.dx) * canvas.width(),
        canvas.center().y + (xf.1 + fx.dy) * canvas.height(),
    );
    let rot = xf.3 + fx.rot;
    let (sn, cs) = rot.to_radians().sin_cos();
    let at = |lx: f32, ly: f32| Pos2::new(center.x + lx * cs - ly * sn, center.y + lx * sn + ly * cs);
    let corners = [at(-hw, -hh), at(hw, -hh), at(hw, hh), at(-hw, hh)];
    let top_mid = at(0.0, -hh);
    let rot_handle = at(0.0, -hh - 24.0);
    Some(ClipGizmo { cid, center, hw, hh, rot, corners, top_mid, rot_handle })
}

fn preview_icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    key: &str,
    icon: Icon,
    active: bool,
    tip: &str,
) -> bool {
    let resp = ui.interact(rect, ui.id().with(key), Sense::click());
    let p = ui.painter_at(rect);
    let fill = if active {
        shade(52, 52, 54)
    } else if resp.hovered() {
        hover()
    } else {
        shade(27, 27, 28)
    };
    rr_fill(&p, rect, 8.0, fill);
    rr_stroke(&p, rect, 8.0, Stroke::new(1.0_f32, border_soft()));
    draw_icon(&p, rect.center(), icon, 14.0, if resp.hovered() || active { text() } else { text_2() });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(tip);
    resp.clicked()
}

#[allow(dead_code)]
fn _keep(_: &Ui, _: Rounding) {}
