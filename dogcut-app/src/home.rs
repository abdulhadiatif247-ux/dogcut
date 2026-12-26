use crate::app::{format_modified, truncate_name, DogCutApp, Screen, VideoFile};
use crate::theme::*;
use std::path::PathBuf;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;

impl DogCutApp {
    pub(crate) fn home_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter().clone();
                gradient_rect(
                    &painter,
                    rect,
                    Color32::from_rgb(18, 18, 19),
                    Color32::from_rgb(7, 7, 8),
                    Rounding::ZERO,
                );

                let col_w = 880.0f32.min((rect.width() - 64.0).max(320.0));
                let pad = ((rect.width() - col_w) / 2.0).max(24.0);
                let mut open_path = None;
                let mut go_new = false;
                let mut go_open = false;
                let mut go_empty = false;

                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.add_space(46.0);

                        // Brand row.
                        ui.horizontal(|ui| {
                            if let Some(logo) = self.logo_tex.clone() {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                                ui.painter().image(
                                    logo.id(),
                                    r,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new("DogCut").size(25.0).strong().color(TEXT));
                                ui.label(
                                    egui::RichText::new("Free video editor. Fast, local and private.")
                                        .size(12.0)
                                        .color(TEXT_3),
                                );
                            });
                        });

                        ui.add_space(28.0);

                        // Main actions.
                        ui.horizontal(|ui| {
                            if big_primary_button(ui, "New video", 172.0).clicked() {
                                go_new = true;
                            }
                            ui.add_space(6.0);
                            if ghost_button(ui, "Start empty project", false).clicked() {
                                go_empty = true;
                            }
                            ui.add_space(2.0);
                            if ghost_button(ui, "Open project file...", false).clicked() {
                                go_open = true;
                            }
                        });

                        ui.add_space(34.0);
                        section_label(ui, "Your projects");
                        ui.add_space(6.0);

                        let entries = self.projects.clone();
                        if entries.is_empty() {
                            let (card, _) = ui.allocate_exact_size(Vec2::new(col_w, 118.0), Sense::hover());
                            let p = ui.painter_at(card);
                            rr_fill(&p, card, 9.0, Color32::from_rgb(19, 19, 20));
                            rr_stroke(&p, card, 9.0, Stroke::new(1.0, BORDER_SOFT));
                            p.text(
                                card.center() + Vec2::new(0.0, -10.0),
                                Align2::CENTER_CENTER,
                                "No projects yet",
                                FontId::new(15.0, egui::FontFamily::Proportional),
                                TEXT_2,
                            );
                            p.text(
                                card.center() + Vec2::new(0.0, 13.0),
                                Align2::CENTER_CENTER,
                                "Click New video above to start your first project.",
                                FontId::new(12.0, egui::FontFamily::Proportional),
                                TEXT_3,
                            );
                        } else {
                            let list_h = (rect.height() - 330.0).max(160.0);
                            ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    for entry in &entries {
                                        let (row, resp) = ui.allocate_exact_size(
                                            Vec2::new(col_w, 70.0),
                                            Sense::click(),
                                        );
                                        let hovered = resp.hovered();
                                        let p = ui.painter_at(row);
                                        let fill = if hovered { Color32::from_rgb(30, 30, 31) } else { Color32::from_rgb(20, 20, 21) };
                                        rr_fill(&p, row, 9.0, fill);
                                        rr_stroke(
                                            &p,
                                            row,
                                            9.0,
                                            Stroke::new(1.0, if hovered { Color32::from_rgb(82, 82, 84) } else { BORDER_SOFT }),
                                        );
                                        // Film mark.
                                        let mark = Rect::from_min_size(row.left_top() + Vec2::new(14.0, 16.0), Vec2::new(58.0, 38.0));
                                        rr_fill(&p, mark, 5.0, Color32::from_rgb(36, 36, 38));
                                        let c = mark.center();
                                        p.add(egui::Shape::convex_polygon(
                                            vec![
                                                Pos2::new(c.x - 5.0, c.y - 7.0),
                                                Pos2::new(c.x + 8.0, c.y),
                                                Pos2::new(c.x - 5.0, c.y + 7.0),
                                            ],
                                            Color32::from_rgb(200, 200, 200),
                                            Stroke::NONE,
                                        ));
                                        p.text(
                                            row.left_top() + Vec2::new(88.0, 16.0),
                                            Align2::LEFT_CENTER,
                                            truncate_name(&entry.name, 46),
                                            FontId::new(14.5, egui::FontFamily::Proportional),
                                            TEXT,
                                        );
                                        let meta = format!(
                                            "{} x {}  ·  {} fps  ·  {}",
                                            entry.width,
                                            entry.height,
                                            entry.fps,
                                            format_time(entry.duration)
                                        );
                                        p.text(
                                            row.left_top() + Vec2::new(88.0, 38.0),
                                            Align2::LEFT_CENTER,
                                            meta,
                                            FontId::new(11.5, egui::FontFamily::Proportional),
                                            TEXT_3,
                                        );
                                        p.text(
                                            row.right_top() + Vec2::new(-18.0, 22.0),
                                            Align2::RIGHT_CENTER,
                                            format_modified(entry.modified),
                                            FontId::new(11.5, egui::FontFamily::Proportional),
                                            TEXT_3,
                                        );
                                        p.text(
                                            row.right_top() + Vec2::new(-18.0, 44.0),
                                            Align2::RIGHT_CENTER,
                                            "Open",
                                            FontId::new(12.0, egui::FontFamily::Proportional),
                                            if hovered { TEXT } else { TEXT_2 },
                                        );
                                        if hovered {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            open_path = Some(entry.path.clone());
                                        }
                                    }
                                });
                        }

                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("No account. No ads. No watermark. Everything stays on this computer.")
                                    .size(11.0)
                                    .color(TEXT_3),
                            );
                        });
                    });
                });

                if go_new {
                    self.timed("New project", |s| {
                        s.refresh_video_files();
                        s.screen = Screen::NewVideo;
                        s.menu_open = false;
                    });
                }
                if go_empty {
                    self.timed("New project", |s| s.new_empty_project());
                }
                if go_open {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("DogCut project", &["dogcut"])
                        .pick_file()
                    {
                        self.timed("Open project", |s| s.open_project(path));
                    }
                }
                if let Some(path) = open_path {
                    self.timed("Open project", |s| s.open_project(path));
                }
            });
    }

    pub(crate) fn new_video_ui(&mut self, ctx: &egui::Context) {
        // Same window, same top strip.
        egui::TopBottomPanel::top("home_top")
            .exact_height(48.0)
            .frame(Frame::none().fill(Color32::from_rgb(20, 20, 21)).inner_margin(Margin::symmetric(14.0, 0.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if ghost_button(ui, "<  Back", false).clicked() {
                        self.screen = Screen::Home;
                    }
                    ui.add_space(4.0);
                    if let Some(logo) = self.logo_tex.clone() {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                        ui.painter().image(logo.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.label(egui::RichText::new("DogCut").size(15.0).strong().color(TEXT));
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                gradient_rect(ui.painter(), rect, Color32::from_rgb(17, 17, 18), Color32::from_rgb(8, 8, 9), Rounding::ZERO);
                let col_w = 880.0f32.min((rect.width() - 64.0).max(320.0));
                let pad = ((rect.width() - col_w) / 2.0).max(24.0);
                let mut create: Option<PathBuf> = None;
                let mut browse = false;
                let mut back = false;
                let mut empty = false;

                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.add_space(20.0);
                        ui.label(egui::RichText::new("New video").size(22.0).strong().color(TEXT));
                        ui.label(
                            egui::RichText::new("Pick a video or photo from your computer and click New, or start an empty project and add media later.")
                                .size(12.5)
                                .color(TEXT_3),
                        );
                        ui.add_space(14.0);

                        let files = self.video_files.clone();
                        let selected = self.selected_video;
                        let list_h = (rect.height() - 170.0).max(140.0);
                        if files.is_empty() {
                            let (card, _) = ui.allocate_exact_size(Vec2::new(col_w, 140.0), Sense::hover());
                            let p = ui.painter_at(card);
                            rr_fill(&p, card, 9.0, Color32::from_rgb(19, 19, 20));
                            rr_stroke(&p, card, 9.0, Stroke::new(1.0, BORDER_SOFT));
                            p.text(card.center() + Vec2::new(0.0, -12.0), Align2::CENTER_CENTER, "No videos found", FontId::new(15.0, egui::FontFamily::Proportional), TEXT_2);
                            p.text(card.center() + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "Use Browse files below to pick a video from anywhere on your computer.", FontId::new(12.0, egui::FontFamily::Proportional), TEXT_3);
                        } else {
                            ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    for (i, f) in files.iter().enumerate() {
                                        let is_sel = selected == Some(i);
                                        let (row, resp) = ui.allocate_exact_size(Vec2::new(col_w, 62.0), Sense::click());
                                        let hovered = resp.hovered();
                                        let p = ui.painter_at(row);
                                        let fill = if is_sel {
                                            Color32::from_rgb(38, 38, 40)
                                        } else if hovered {
                                            Color32::from_rgb(28, 28, 29)
                                        } else {
                                            Color32::from_rgb(20, 20, 21)
                                        };
                                        rr_fill(&p, row, 8.0, fill);
                                        rr_stroke(
                                            &p,
                                            row,
                                            8.0,
                                            Stroke::new(if is_sel { 1.6 } else { 1.0 }, if is_sel { TEXT } else if hovered { Color32::from_rgb(80, 80, 82) } else { BORDER_SOFT }),
                                        );
                                        // Play mark.
                                        let mark = Rect::from_min_size(row.left_top() + Vec2::new(14.0, 13.0), Vec2::new(58.0, 36.0));
                                        rr_fill(&p, mark, 5.0, Color32::from_rgb(36, 36, 38));
                                        let c = mark.center();
                                        p.add(egui::Shape::convex_polygon(
                                            vec![Pos2::new(c.x - 5.0, c.y - 7.0), Pos2::new(c.x + 8.0, c.y), Pos2::new(c.x - 5.0, c.y + 7.0)],
                                            if is_sel { Color32::WHITE } else { Color32::from_rgb(190, 190, 190) },
                                            Stroke::NONE,
                                        ));
                                        p.text(row.left_top() + Vec2::new(86.0, 22.0), Align2::LEFT_CENTER, truncate_name(&f.name, 52), FontId::new(14.0, egui::FontFamily::Proportional), TEXT);
                                        let folder = f.path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                                        let meta = format!("{}  ·  {:.1} MB", truncate_name(&folder, 58), f.size as f64 / 1048576.0);
                                        p.text(row.left_top() + Vec2::new(86.0, 42.0), Align2::LEFT_CENTER, meta, FontId::new(11.0, egui::FontFamily::Proportional), TEXT_3);
                                        if hovered {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            self.selected_video = Some(i);
                                        }
                                        if resp.double_clicked() {
                                            create = Some(f.path.clone());
                                        }
                                    }
                                });
                        }

                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            let can_new = self.selected_video.and_then(|i| self.video_files.get(i)).is_some();
                            ui.add_enabled_ui(can_new, |ui| {
                                if big_primary_button(ui, "New", 120.0).clicked() {
                                    if let Some(i) = self.selected_video {
                                        if let Some(f) = self.video_files.get(i) {
                                            create = Some(f.path.clone());
                                        }
                                    }
                                }
                            });
                            ui.add_space(4.0);
                            if big_primary_button(ui, "Start empty project", 196.0).clicked() {
                                empty = true;
                            }
                            ui.add_space(4.0);
                            if ghost_button(ui, "Browse files...", false).clicked() {
                                browse = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, "Back", false).clicked() {
                                    back = true;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Start empty project opens the editor with no media. You can import or drop photos, videos and music at any time.")
                                .size(11.0)
                                .color(TEXT_3),
                        );
                    });
                });

                if back {
                    self.screen = Screen::Home;
                }
                if browse {
                    let picked = rfd::FileDialog::new()
                        .add_filter("Video and photo", &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mts", "3gp", "jpg", "jpeg", "png", "bmp", "webp"])
                        .pick_file();
                    if let Some(path) = picked {
                        create = Some(path);
                    }
                }
                if empty {
                    self.timed("New project", |s| s.new_empty_project());
                }
                if let Some(path) = create {
                    self.timed("New project", |s| s.create_new_video(Some(path)));
                }
            });
    }
}

#[allow(dead_code)]
fn _unused(_: &Ui, _: &VideoFile) {}
