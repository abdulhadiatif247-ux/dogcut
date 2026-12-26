use crate::app::{truncate_name, DogCutApp, ToolTab, TOOL_TABS};
use crate::theme::*;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;

impl DogCutApp {
    pub(crate) fn editor_ui(&mut self, ctx: &egui::Context) {
        self.top_bar(ctx);
        self.timeline_panel(ctx);
        self.tool_column(ctx);
        self.tool_panel(ctx);
        self.inspector_panel(ctx);
        self.preview_panel(ctx);
        self.main_menu(ctx);
        self.performance_window(ctx);
        self.export_window(ctx);
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(46.0)
            .frame(Frame::none().fill(PANEL_2).inner_margin(Margin::symmetric(12.0, 0.0)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                gradient_rect(
                    ui.painter(),
                    rect,
                    Color32::from_rgb(30, 30, 31),
                    Color32::from_rgb(18, 18, 19),
                    Rounding::ZERO,
                );
                ui.horizontal_centered(|ui| {
                    if ghost_button(ui, "Menu", self.menu_open).clicked() {
                        self.menu_open = !self.menu_open;
                    }
                    ui.add_space(2.0);
                    if let Some(logo) = self.logo_tex.clone() {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                        ui.painter().image(
                            logo.id(),
                            r,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(1.0);
                    ui.label(egui::RichText::new("DogCut").size(15.5).strong().color(TEXT));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Export").clicked() {
                            self.export_result = None;
                            self.show_export = true;
                            self.menu_open = false;
                        }
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!("{:.0} MB", self.mem_now as f64 / 1048576.0))
                                .size(10.5)
                                .color(TEXT_3),
                        );
                    });
                });

                // Project name centered in the top bar.
                let name = truncate_name(&self.project.name, 46);
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.center().y),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::new(13.5, egui::FontFamily::Proportional),
                    TEXT,
                );
                if self.dirty {
                    ui.painter().circle_filled(
                        Pos2::new(rect.center().x + 0.0, rect.center().y + 13.0),
                        2.0,
                        Color32::from_rgb(150, 150, 150),
                    );
                }
            });
    }

    fn main_menu(&mut self, ctx: &egui::Context) {
        if !self.menu_open {
            return;
        }
        let mut close = false;
        let area = egui::Area::new(egui::Id::new("dogcut_main_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(10.0, 44.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(Color32::from_rgb(25, 25, 26))
                    .stroke(Stroke::new(1.0, BORDER))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.set_width(214.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let items: [(&str, &str); 9] = [
                            ("Save", "Ctrl+S"),
                            ("Save as...", ""),
                            ("Open project...", "Ctrl+O"),
                            ("Import media...", ""),
                            ("Back to home", ""),
                            ("", ""),
                            ("Performance", ""),
                            ("Export MP4...", "Ctrl+E"),
                            ("About DogCut", ""),
                        ];
                        for (label, hint) in items {
                            if label.is_empty() {
                                divider(ui);
                                continue;
                            }
                            let clicked = menu_row(ui, label, hint);
                            if clicked {
                                close = true;
                                match label {
                                    "Save" => self.save_project(false),
                                    "Save as..." => self.save_project(true),
                                    "Open project..." => {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .add_filter("DogCut project", &["dogcut"])
                                            .pick_file()
                                        {
                                            self.timed("Open project", |s| s.open_project(path));
                                        }
                                    }
                                    "Import media..." => self.import_dialog(false),
                                    "Back to home" => self.timed("Back to menu", |s| s.back_to_home()),
                                    "Performance" => self.show_perf = !self.show_perf,
                                    "Export MP4..." => {
                                        self.export_result = None;
                                        self.show_export = true;
                                    }
                                    "About DogCut" => {
                                        self.status = "DogCut 0.2.1. Free, GPLv3, local only. No AI, no models, no account, no ads, no telemetry.".into();
                                    }
                                    _ => {}
                                }
                            }
                        }
                    });
            });
        if close {
            self.menu_open = false;
        } else if ctx.input(|i| i.pointer.any_pressed()) {
            let pos = ctx.input(|i| i.pointer.interact_pos());
            if let Some(pos) = pos {
                if !area.response.rect.contains(pos) {
                    self.menu_open = false;
                }
            }
        }
    }

    fn tool_column(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tool_column")
            .exact_width(66.0)
            .resizable(false)
            .frame(Frame::none().fill(Color32::from_rgb(21, 21, 22)).inner_margin(Margin::symmetric(4.0, 4.0)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for tab in TOOL_TABS {
                            let selected = self.active_tab == tab;
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                            let hovered = resp.hovered();
                            let p = ui.painter_at(rect);
                            if selected {
                                p.rect_filled(rect, Rounding::same(5.0), Color32::from_rgb(40, 40, 42));
                                let bar = Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 9.0), Vec2::new(2.5, rect.height() - 18.0));
                                p.rect_filled(bar, Rounding::same(1.0), TEXT);
                            } else if hovered {
                                p.rect_filled(rect, Rounding::same(5.0), Color32::from_rgb(31, 31, 33));
                            }
                            let color = if selected { TEXT } else if hovered { Color32::from_rgb(205, 205, 205) } else { TEXT_2 };
                            let icon_center = Pos2::new(rect.center().x, rect.top() + 13.5);
                            draw_tool_icon(&p, icon_center, tab, color);
                            p.text(
                                Pos2::new(rect.center().x, rect.bottom() - 8.0),
                                Align2::CENTER_CENTER,
                                tab.label(),
                                FontId::new(8.5, egui::FontFamily::Proportional),
                                color,
                            );
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let resp = resp.on_hover_text(tab.title());
                            if resp.clicked() {
                                self.timed("Tab switch", |s| s.set_tool_tab(tab));
                            }
                        }
                    });
            });
    }
}

fn menu_row(ui: &mut Ui, label: &str, hint: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter_at(rect);
    if resp.hovered() {
        p.rect_filled(rect, Rounding::same(5.0), HOVER);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    p.text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(12.5, egui::FontFamily::Proportional),
        if resp.hovered() { Color32::WHITE } else { TEXT },
    );
    if !hint.is_empty() {
        p.text(
            rect.right_center() + Vec2::new(-10.0, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::new(10.5, egui::FontFamily::Proportional),
            TEXT_3,
        );
    }
    resp.clicked()
}

pub(crate) fn draw_tool_icon(p: &egui::Painter, c: Pos2, tab: ToolTab, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    match tab {
        ToolTab::Media => {
            let r = Rect::from_center_size(c + Vec2::new(0.0, 0.0), Vec2::new(18.0, 13.0));
            p.rect_stroke(r, Rounding::same(2.0), stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(-2.5, -3.5),
                    c + Vec2::new(4.0, 0.0),
                    c + Vec2::new(-2.5, 3.5),
                ],
                color,
                Stroke::NONE,
            ));
        }
        ToolTab::Audio => {
            p.circle_filled(c + Vec2::new(-3.5, 5.0), 2.8, color);
            p.line_segment([c + Vec2::new(-0.9, 5.0), c + Vec2::new(-0.9, -7.5)], stroke);
            p.line_segment([c + Vec2::new(-0.9, -7.5), c + Vec2::new(6.0, -5.0)], stroke);
            p.line_segment([c + Vec2::new(6.0, -5.0), c + Vec2::new(6.0, 2.5)], stroke);
            p.circle_filled(c + Vec2::new(3.3, 3.0), 2.4, color);
        }
        ToolTab::Text => {
            p.text(c, Align2::CENTER_CENTER, "T", FontId::new(17.0, egui::FontFamily::Proportional), color);
        }
        ToolTab::Stickers => {
            p.circle_stroke(c, 7.5, stroke);
            p.circle_filled(c + Vec2::new(-3.0, -1.5), 1.4, color);
            p.circle_filled(c + Vec2::new(3.0, -1.5), 1.4, color);
            p.line_segment([c + Vec2::new(-3.0, 3.0), c + Vec2::new(3.0, 3.0)], stroke);
        }
        ToolTab::Effects => {
            let spark = |p: &egui::Painter, x: Pos2, r: f32| {
                p.line_segment([Pos2::new(x.x - r, x.y), Pos2::new(x.x + r, x.y)], Stroke::new(1.4, color));
                p.line_segment([Pos2::new(x.x, x.y - r), Pos2::new(x.x, x.y + r)], Stroke::new(1.4, color));
            };
            spark(p, c + Vec2::new(-2.0, -1.0), 6.0);
            spark(p, c + Vec2::new(6.0, 5.0), 3.5);
        }
        ToolTab::Transitions => {
            p.add(egui::Shape::convex_polygon(
                vec![c + Vec2::new(-7.5, -5.5), c + Vec2::new(-0.5, 0.0), c + Vec2::new(-7.5, 5.5)],
                color,
                Stroke::NONE,
            ));
            p.rect_stroke(
                Rect::from_center_size(c + Vec2::new(4.0, 0.0), Vec2::new(7.5, 11.0)),
                Rounding::same(1.0),
                stroke,
            );
        }
        ToolTab::Captions => {
            let r = Rect::from_center_size(c, Vec2::new(20.0, 13.0));
            p.rect_stroke(r, Rounding::same(3.0), stroke);
            p.text(c, Align2::CENTER_CENTER, "CC", FontId::new(8.5, egui::FontFamily::Proportional), color);
        }
        ToolTab::Filters => {
            p.circle_stroke(c + Vec2::new(-3.5, 0.0), 5.5, stroke);
            p.circle_stroke(c + Vec2::new(3.5, 0.0), 5.5, stroke);
            p.circle_stroke(c + Vec2::new(0.0, 4.0), 5.0, stroke);
        }
        ToolTab::GreenScreen => {
            let r = Rect::from_center_size(c, Vec2::new(18.0, 14.0));
            p.rect_stroke(r, Rounding::same(2.0), stroke);
            p.line_segment([c + Vec2::new(-5.5, 4.5), c + Vec2::new(5.5, -4.5)], Stroke::new(1.6, color));
            p.circle_filled(c + Vec2::new(-4.5, 3.5), 1.4, color);
        }
        ToolTab::ColorKey => {
            p.circle_stroke(c, 6.5, stroke);
            p.circle_filled(c + Vec2::new(-2.2, -1.5), 1.6, color);
            p.circle_filled(c + Vec2::new(2.2, 1.0), 1.6, color);
            p.line_segment([c + Vec2::new(1.0, -5.5), c + Vec2::new(5.0, -7.0)], stroke);
        }
        ToolTab::BgRemove => {
            p.circle_stroke(c + Vec2::new(0.0, -3.5), 3.0, stroke);
            p.line_segment([c + Vec2::new(-6.0, 6.0), c + Vec2::new(-3.0, 1.0)], stroke);
            p.line_segment([c + Vec2::new(6.0, 6.0), c + Vec2::new(3.0, 1.0)], stroke);
            p.line_segment([c + Vec2::new(-7.0, -6.0), c + Vec2::new(7.0, 6.0)], Stroke::new(1.3, color));
        }
        ToolTab::Watermark => {
            let r = Rect::from_center_size(c + Vec2::new(0.0, 0.5), Vec2::new(19.0, 13.0));
            p.rect_stroke(r, Rounding::same(2.0), stroke);
            p.text(c + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, "W", FontId::new(8.5, egui::FontFamily::Proportional), color);
            p.line_segment([c + Vec2::new(5.5, -7.0), c + Vec2::new(9.5, -3.0)], Stroke::new(1.4, color));
            p.line_segment([c + Vec2::new(9.5, -7.0), c + Vec2::new(5.5, -3.0)], Stroke::new(1.4, color));
        }
        ToolTab::Silence => {
            for (i, hh) in [4.0f32, 9.0, 5.0, 11.0, 4.0].iter().enumerate() {
                let x = c.x - 7.0 + i as f32 * 3.5;
                p.line_segment([Pos2::new(x, c.y - hh / 2.0), Pos2::new(x, c.y + hh / 2.0)], Stroke::new(1.6, color));
            }
            p.line_segment([c + Vec2::new(8.0, -5.0), c + Vec2::new(12.0, 5.0)], Stroke::new(1.4, color));
        }
    }
}

#[allow(dead_code)]
fn _keep(_: &Ui) {}
