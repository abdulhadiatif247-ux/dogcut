use crate::app::{truncate_name, DogCutApp, ToolTab, TOOL_TABS};
use crate::icons::{draw_icon, icon_button, icon_menu_row, Icon};
use crate::theme::*;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;

pub(crate) fn tool_icon(tab: ToolTab) -> Icon {
    match tab {
        ToolTab::Media => Icon::Media,
        ToolTab::Audio => Icon::Audio,
        ToolTab::Text => Icon::Text,
        ToolTab::Stickers => Icon::Stickers,
        ToolTab::Layout => Icon::Layout,
        ToolTab::Effects => Icon::Effects,
        ToolTab::Transitions => Icon::Transitions,
        ToolTab::Captions => Icon::Captions,
        ToolTab::Filters => Icon::Filters,
        ToolTab::GreenScreen => Icon::Green,
        ToolTab::ColorKey => Icon::Colour,
        ToolTab::BgRemove => Icon::Background,
        ToolTab::Watermark => Icon::Watermark,
        ToolTab::Silence => Icon::Silence,
    }
}

impl DogCutApp {
    pub(crate) fn editor_ui(&mut self, ctx: &egui::Context) {
        self.top_bar(ctx);
        self.timeline_panel(ctx);
        self.clip_menu(ctx);
        self.tl_empty_menu_ui(ctx);
        self.clip_rename_window(ctx);
        self.overlay_menu(ctx);
        self.kf_menu_ui(ctx);
        self.tool_column(ctx);
        if self.tool_panel_visible {
            self.tool_panel(ctx);
        }
        self.inspector_panel(ctx);
        self.preview_panel(ctx);
        self.main_menu(ctx);
        self.help_panel(ctx);
        self.performance_window(ctx);
        self.export_window(ctx);
        self.mixer_window(ctx);
        self.settings_window(ctx);
        self.versions_window(ctx);
        self.relink_window(ctx);
        self.theater_preview(ctx);
        self.transition_drag_overlay(ctx);
    }

    /// 0.4.8: paint the transition tile while dragged and apply it when it is
    /// dropped on a join between two clips on the timeline.
    fn transition_drag_overlay(&mut self, ctx: &egui::Context) {
        let Some((tid, _)) = self.trans_drag else { return };
        let pointer = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO);
        self.trans_drag = Some((tid, pointer));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("trans_drag_ghost")));
        let name = dogcut_core::transitions::trans_name(tid);
        let rect = egui::Rect::from_center_size(pointer, egui::vec2(104.0, 34.0));
        painter.rect_filled(rect, egui::Rounding::same(7.0), Color32::from_rgba_unmultiplied(24, 24, 26, 235));
        painter.rect_stroke(rect, egui::Rounding::same(7.0), egui::Stroke::new(1.4_f32, Color32::from_rgb(250, 206, 100)));
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, name, egui::FontId::new(11.0, egui::FontFamily::Proportional), Color32::from_rgb(240, 240, 240));
        if ctx.input(|i| i.pointer.any_released()) {
            self.trans_drag = None;
            if let Some((cid, _)) = self.join_drop_rects.iter().find(|(_, r)| r.contains(pointer)).copied() {
                self.selected_join = Some(cid);
                self.selected_clip = Some(cid);
                self.selected_overlay = None;
                self.edit_clip(cid, |c| {
                    c.transition_in = tid;
                    if c.transition_dur < 0.1 {
                        c.transition_dur = 0.5;
                    }
                });
                self.status = format!("Transition: {} ({:.1}s)", name, self.project.clip(cid).map(|c| c.transition_dur).unwrap_or(0.5));
            }
        }
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(46.0)
            .frame(Frame::none().fill(panel_2()).inner_margin(Margin::symmetric(12.0, 0.0)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                gradient_rect(
                    ui.painter(),
                    rect,
                    shade(30, 30, 31),
                    shade(18, 18, 19),
                    Rounding::ZERO,
                );
                ui.horizontal_centered(|ui| {
                    let resp = icon_button(ui, Icon::Home, Vec2::splat(30.0), false, "Back to projects");
                    if resp.clicked() {
                        self.timed("Back to menu", |s| s.back_to_home());
                    }
                    if ghost_button(ui, "Menu", self.menu_open).clicked() {
                        self.menu_open = !self.menu_open;
                    }
                    ui.add_space(2.0);
                    if ghost_button(ui, "Save template", false)
                        .on_hover_text("Save tracks, text styles, transitions and settings as a template")
                        .clicked()
                    {
                        self.save_as_template();
                    }
                    ui.add_space(2.0);
                    if icon_button(ui, Icon::Undo, Vec2::splat(28.0), false, "Undo (Ctrl+Z)").clicked() {
                        self.undo();
                    }
                    if icon_button(ui, Icon::Redo, Vec2::splat(28.0), false, "Redo (Ctrl+Y)").clicked() {
                        self.redo();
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
                    ui.label(egui::RichText::new("DogCut").size(15.5).strong().color(text()));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Export").clicked() {
                            self.export_result = None;
                            self.show_export = true;
                            self.menu_open = false;
                        }
                        ui.add_space(4.0);
                        self.theme_button(ui);
                        ui.add_space(2.0);
                        if icon_button(ui, Icon::Help, Vec2::splat(28.0), self.help_open, "Keyboard shortcuts").clicked() {
                            self.help_open = !self.help_open;
                            self.menu_open = false;
                        }
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(format!("{:.0} MB", self.mem_now as f64 / 1048576.0))
                                .size(10.5)
                                .color(text_3()),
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
                    text(),
                );
                if self.dirty {
                    ui.painter().circle_filled(
                        Pos2::new(rect.center().x + 0.0, rect.center().y + 13.0),
                        2.0,
                        shade(150, 150, 150),
                    );
                }
            });
    }

    fn help_panel(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let screen = ctx.screen_rect();
        let pos = Pos2::new((screen.right() - 372.0).max(12.0), 58.0);
        egui::Area::new(egui::Id::new("dogcut_help_panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_width(324.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Keyboard shortcuts").size(14.0).strong().color(text()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Close, Vec2::splat(22.0), false, "Close").clicked() {
                                    self.help_open = false;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        divider(ui);
                        ui.add_space(6.0);
                        let rows: [(&str, &str); 21] = [
                            ("Space", "Play or pause"),
                            ("F", "Full screen preview"),
                            ("Delete", "Delete selected clip"),
                            ("Ctrl+Z", "Undo"),
                            ("Ctrl+Y", "Redo"),
                            ("Ctrl+S", "Save project"),
                            ("Ctrl+D", "Duplicate selected clip"),
                            ("Ctrl+A", "Select all clips"),
                            ("S", "Split selected clip"),
                            ("Q / W", "Trim clip start / end to playhead"),
                            ("M", "Add marker at playhead"),
                            ("I / O", "Set In or Out point for range"),
                            ("Ctrl+C / Ctrl+V", "Copy or paste clip"),
                            ("Ctrl+E", "Export"),
                            ("Ctrl+Wheel", "Zoom the timeline"),
                            ("= / -", "Zoom timeline in / out"),
                            ("Z / Shift+Z", "Zoom to selected clip / fit project"),
                            ("Shift+Wheel", "Scroll the timeline"),
                            ("Left / Right", "Step one frame"),
                            ("Home / End", "Jump to start or end"),
                            ("Esc", "Close panel, crop or full screen"),
                        ];
                        for (key, what) in rows {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [118.0, 20.0],
                                    egui::Label::new(egui::RichText::new(key).size(11.5).strong().color(text())),
                                );
                                ui.label(egui::RichText::new(what).size(11.5).color(text_2()));
                            });
                            ui.add_space(3.0);
                        }
                    });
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
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.set_width(224.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let items: [(Icon, &str, &str); 10] = [
                            (Icon::Check, "Save", "Ctrl+S"),
                            (Icon::Copy, "Save as...", ""),
                            (Icon::Undo, "Version history", ""),
                            (Icon::Open, "Open project...", "Ctrl+O"),
                            (Icon::Plus, "Import media...", ""),
                            (Icon::Home, "Back to home", ""),
                            (Icon::Menu, "", ""),
                            (Icon::Speed, "Performance", ""),
                            (Icon::Export, "Export MP4...", "Ctrl+E"),
                            (Icon::Info, "About DogCut", ""),
                        ];
                        for (icon, label, hint) in items {
                            if label.is_empty() {
                                divider(ui);
                                continue;
                            }
                            let clicked = icon_menu_row(ui, icon, label, hint);
                            if clicked {
                                close = true;
                                match label {
                                    "Save" => self.save_project(false),
                                    "Save as..." => self.save_project(true),
                                    "Version history" => self.open_versions(),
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
                                        self.status = format!(
                                            "DogCut {}. Free, GPLv3, local only. No AI models, no account, no ads, no telemetry. No console window, ever.",
                                            env!("CARGO_PKG_VERSION")
                                        );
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
            .frame(Frame::none().fill(shade(21, 21, 22)).inner_margin(Margin::symmetric(4.0, 4.0)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for tab in TOOL_TABS {
                            let selected = self.active_tab == tab && self.tool_panel_visible;
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                            let hovered = resp.hovered();
                            let p = ui.painter_at(rect);
                            if selected {
                                rr_fill(&p, rect, 5.0, shade(40, 40, 42));
                                let bar = Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 10.0), Vec2::new(2.5, rect.height() - 20.0));
                                rr_fill(&p, bar, 1.0, text());
                            } else if hovered {
                                rr_fill(&p, rect, 5.0, shade(31, 31, 33));
                            }
                            let color = if selected { text() } else if hovered { shade(205, 205, 205) } else { text_2() };
                            let icon_center = Pos2::new(rect.center().x, rect.top() + 16.0);
                            draw_icon(&p, icon_center, tool_icon(tab), 19.0, color);
                            p.text(
                                Pos2::new(rect.center().x, rect.bottom() - 8.5),
                                Align2::CENTER_CENTER,
                                tab.label(),
                                FontId::new(8.5, egui::FontFamily::Proportional),
                                color,
                            );
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let resp = resp.on_hover_text(format!("{} (click again to close)", tab.title()));
                            if resp.clicked() {
                                self.timed("Tab switch", |s| s.set_tool_tab(tab));
                            }
                        }
                    });
            });
    }
}

#[allow(dead_code)]
fn _keep(_: &Ui) {}
