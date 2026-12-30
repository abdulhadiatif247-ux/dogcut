use crate::app::{format_modified, truncate_name, CoverPicker, DogCutApp, Screen, VideoFile};
use crate::icons::{draw_icon, icon_button, Icon};
use crate::theme::*;
use dogcut_core::library;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
use std::path::PathBuf;
#[cfg(not(windows))]
use crate::rfd;

#[derive(Clone)]
enum HomeAction {
    Open(PathBuf),
    Rename(PathBuf),
    Duplicate(PathBuf),
    Export(PathBuf),
    Cover(PathBuf),
    Reveal(PathBuf),
    Delete(PathBuf),
    Template(PathBuf),
}

impl DogCutApp {
    pub(crate) fn home_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(bg()))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter().clone();
                gradient_rect(
                    &painter,
                    rect,
                    shade(18, 18, 19),
                    shade(7, 7, 8),
                    Rounding::ZERO,
                );

                let col_w = 1180.0f32.min((rect.width() - 64.0).max(320.0));
                let pad = ((rect.width() - col_w) / 2.0).max(24.0);
                let mut actions: Vec<HomeAction> = Vec::new();
                let mut go_new = false;
                let mut go_empty = false;
                let mut go_open = false;
                let mut go_recover = false;
                let mut go_discard = false;

                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.add_space(26.0);

                        // Brand row with the big New project button.
                        ui.horizontal(|ui| {
                            if let Some(logo) = self.logo_tex.clone() {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                                ui.painter().image(
                                    logo.id(),
                                    r,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new("DogCut").size(23.0).strong().color(text()));
                                ui.label(
                                    egui::RichText::new("Free video editor. Fast, local and private.")
                                        .size(11.5)
                                        .color(text_3()),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if big_primary_button(ui, "New project", 170.0).clicked() {
                                    go_new = true;
                                }
                                ui.add_space(6.0);
                                self.theme_button(ui);
                                ui.add_space(8.0);
                                if ghost_button(ui, "Open file...", false).clicked() {
                                    go_open = true;
                                }
                                if ghost_button(ui, "Empty project", false).clicked() {
                                    go_empty = true;
                                }
                            });
                        });

                        // Offer to reopen the last unsaved project after a crash
                        // or a close without saving.
                        if let Some(rec) = &self.recovery {
                            ui.add_space(18.0);
                            Frame::none()
                                .fill(shade(32, 32, 34))
                                .stroke(Stroke::new(1.0_f32, border()))
                                .rounding(Rounding::same(9.0))
                                .inner_margin(Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Unsaved project found")
                                                .size(13.0)
                                                .strong()
                                                .color(text()),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{}  -  saved automatically every 30 seconds",
                                                truncate_name(&rec.name, 28)
                                            ))
                                            .size(11.5)
                                            .color(text_3()),
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ghost_button(ui, "Discard", false).clicked() {
                                                go_discard = true;
                                            }
                                            ui.add_space(4.0);
                                            if chip_button(ui, "Reopen", true).clicked() {
                                                go_recover = true;
                                            }
                                        });
                                    });
                                });
                        }
                        ui.add_space(24.0);
                        let count = self.projects.len();
                        let label = if count == 1 {
                            "Projects  ·  1 saved".to_string()
                        } else {
                            format!("Projects  ·  {count} saved")
                        };
                        // 0.4.16 search and sort above the project cards.
                        ui.horizontal(|ui| {
                            section_label(ui, &label);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let sort_names = ["Newest", "Name A-Z", "Longest"];
                                let sort_ix = (self.home_sort as usize) % sort_names.len();
                                if ghost_button(ui, &format!("Sort: {}", sort_names[sort_ix]), false)
                                    .on_hover_text("Change the project card order: newest first, name A-Z or longest first")
                                    .clicked()
                                {
                                    self.home_sort = ((sort_ix + 1) % sort_names.len()) as u8;
                                }
                                ui.add_space(6.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.home_search)
                                        .hint_text("Search projects")
                                        .desired_width(170.0),
                                );
                            });
                        });
                        ui.add_space(6.0);

                        let query = self.home_search.trim().to_ascii_lowercase();
                        let mut entries: Vec<_> = self
                            .projects
                            .iter()
                            .filter(|c| {
                                query.is_empty()
                                    || c.name.to_ascii_lowercase().contains(&query)
                                    || c.path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_ascii_lowercase().contains(&query))
                                        .unwrap_or(false)
                            })
                            .cloned()
                            .collect();
                        match self.home_sort % 3 {
                            1 => entries.sort_by_cached_key(|a| a.name.to_ascii_lowercase()),
                            2 => entries.sort_by_key(|a| std::cmp::Reverse(a.duration.max(0.0).to_bits())),
                            _ => entries.sort_by_key(|a| std::cmp::Reverse(a.modified)),
                        }
                        let none_match = !self.projects.is_empty();
                        if entries.is_empty() {
                            let (card, _) = ui.allocate_exact_size(Vec2::new(col_w, 150.0), Sense::hover());
                            let p = ui.painter_at(card);
                            rr_fill(&p, card, 10.0, shade(19, 19, 20));
                            rr_stroke(&p, card, 10.0, Stroke::new(1.0_f32, border_soft()));
                            draw_icon(&p, Pos2::new(card.center().x, card.center().y - 26.0), Icon::Media, 34.0, text_3());
                            p.text(
                                card.center() + Vec2::new(0.0, 12.0),
                                Align2::CENTER_CENTER,
                                if none_match { "No projects match your search" } else { "No projects yet" },
                                FontId::new(15.0, egui::FontFamily::Proportional),
                                text_2(),
                            );
                            p.text(
                                card.center() + Vec2::new(0.0, 34.0),
                                Align2::CENTER_CENTER,
                                if none_match { "Clear the search box to see all saved projects." } else { "Click New project to start your first project." },
                                FontId::new(11.5, egui::FontFamily::Proportional),
                                text_3(),
                            );
                        } else {
                            let gap = 16.0f32;
                            let min_card = 214.0f32;
                            let cols = (((col_w + gap) / (min_card + gap)).floor() as usize).max(1);
                            let card_w = ((col_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
                            let thumb_h = ((card_w - 12.0) * 9.0 / 16.0).round();
                            let card_h = thumb_h + 54.0;
                            let rows = entries.len().div_ceil(cols);
                            let list_h = (rect.height() - 220.0).max(220.0);

                            ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    for row in 0..rows {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            for col in 0..cols {
                                                let idx = row * cols + col;
                                                let Some(entry) = entries.get(idx) else { continue };
                                                let selected = self.home_selected.as_deref() == Some(entry.path.as_path());
                                                let (card, resp) =
                                                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                                let hovered = resp.hovered();
                                                let p = ui.painter_at(card);
                                                let border = if selected {
                                                    Color32::WHITE
                                                } else if hovered {
                                                    shade(92, 92, 94)
                                                } else {
                                                    border_soft()
                                                };
                                                rr_fill(
                                                    &p,
                                                    card,
                                                    10.0,
                                                    if selected {
                                                        shade(34, 34, 36)
                                                    } else if hovered {
                                                        shade(28, 28, 30)
                                                    } else {
                                                        shade(20, 20, 21)
                                                    },
                                                );
                                                let inner = card.shrink(6.0);
                                                let thumb_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), thumb_h));

                                                // Real thumbnail: saved cover frame or the first frame.
                                                let key = format!(
                                                    "{}|{:?}|{:?}|{}x{}",
                                                    entry.path.to_string_lossy(),
                                                    entry.modified,
                                                    entry.cover_frame,
                                                    card_w as u32,
                                                    thumb_h as u32
                                                );
                                                if !self.card_tex.contains_key(&key) {
                                                    if let Some(img) = library::cover_image_from_file(
                                                        &entry.path,
                                                        &self.cache_dir,
                                                        None,
                                                    ) {
                                                        let (tw, th) = img.dimensions();
                                                        let color = egui::ColorImage::from_rgba_unmultiplied(
                                                            [tw as usize, th as usize],
                                                            img.as_raw(),
                                                        );
                                                        let tex = ctx.load_texture(
                                                            format!("card-{}", entry.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
                                                            color,
                                                            egui::TextureOptions::LINEAR,
                                                        );
                                                        self.card_tex.insert(key.clone(), tex);
                                                    }
                                                }
                                                if let Some(tex) = self.card_tex.get(&key) {
                                                    rr_image(
                                                        &p,
                                                        tex.id(),
                                                        thumb_rect,
                                                        6.0,
                                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                        Color32::WHITE,
                                                    );
                                                } else {
                                                    rr_fill(&p, thumb_rect, 6.0, shade(13, 13, 14));
                                                    draw_icon(
                                                        &p,
                                                        Pos2::new(thumb_rect.center().x, thumb_rect.center().y - 6.0),
                                                        Icon::Media,
                                                        30.0,
                                                        shade(96, 96, 98),
                                                    );
                                                    p.text(
                                                        Pos2::new(thumb_rect.center().x, thumb_rect.center().y + 22.0),
                                                        Align2::CENTER_CENTER,
                                                        "No thumbnail yet",
                                                        FontId::new(10.0, egui::FontFamily::Proportional),
                                                        text_3(),
                                                    );
                                                }
                                                // Duration badge.
                                                let dur = format_short(entry.duration);
                                                let badge_w = 44.0;
                                                let badge = Rect::from_min_size(
                                                    Pos2::new(thumb_rect.right() - badge_w - 6.0, thumb_rect.bottom() - 22.0),
                                                    Vec2::new(badge_w, 17.0),
                                                );
                                                rr_fill(&p, badge, 4.0, Color32::from_black_alpha(170));
                                                p.text(
                                                    badge.center(),
                                                    Align2::CENTER_CENTER,
                                                    dur,
                                                    FontId::new(10.0, egui::FontFamily::Monospace),
                                                    Color32::WHITE,
                                                );
                                                // Cover mark.
                                                if entry.cover_frame.is_some() {
                                                    let cm = Rect::from_min_size(thumb_rect.left_top() + Vec2::new(6.0, 6.0), Vec2::splat(20.0));
                                                    rr_fill(&p, cm, 4.0, Color32::from_black_alpha(150));
                                                    draw_icon(&p, cm.center(), Icon::Cover, 12.0, Color32::WHITE);
                                                }

                                                // Name and date under the thumbnail.
                                                p.text(
                                                    Pos2::new(inner.left() + 2.0, thumb_rect.bottom() + 16.0),
                                                    Align2::LEFT_CENTER,
                                                    truncate_name(&entry.name, 26),
                                                    FontId::new(13.0, egui::FontFamily::Proportional),
                                                    text(),
                                                );
                                                let meta = format!(
                                                    "{} · {}x{} · {}",
                                                    format_modified(entry.modified),
                                                    entry.width,
                                                    entry.height,
                                                    format_short(entry.duration)
                                                );
                                                p.text(
                                                    Pos2::new(inner.left() + 2.0, thumb_rect.bottom() + 34.0),
                                                    Align2::LEFT_CENTER,
                                                    truncate_name(&meta, 38),
                                                    FontId::new(10.0, egui::FontFamily::Proportional),
                                                    text_3(),
                                                );

                                                // Selected card: quick Cover and Export buttons
                                                // over the thumbnail, like CapCut.
                                                if selected || hovered {
                                                    let bw = 62.0;
                                                    let bh = 24.0;
                                                    let export_r = Rect::from_min_size(
                                                        Pos2::new(thumb_rect.left() + 6.0, thumb_rect.top() + 6.0),
                                                        Vec2::new(bw, bh),
                                                    );
                                                    let cover_r = Rect::from_min_size(
                                                        Pos2::new(export_r.right() + 4.0, thumb_rect.top() + 6.0),
                                                        Vec2::new(bw, bh),
                                                    );
                                                    let exp_resp = ui.interact(
                                                        export_r,
                                                        ui.id().with(("card_export", &entry.path)),
                                                        Sense::click(),
                                                    );
                                                    let cov_resp = ui.interact(
                                                        cover_r,
                                                        ui.id().with(("card_cover", &entry.path)),
                                                        Sense::click(),
                                                    );
                                                    let cp = ui.painter_at(thumb_rect);
                                                    for (r, resp, icon, label) in [
                                                        (export_r, &exp_resp, Icon::Export, "Export"),
                                                        (cover_r, &cov_resp, Icon::Cover, "Cover"),
                                                    ] {
                                                        rr_fill(
                                                            &cp,
                                                            r,
                                                            5.0,
                                                            if resp.hovered() {
                                                                shade(48, 48, 50)
                                                            } else {
                                                                Color32::from_black_alpha(185)
                                                            },
                                                        );
                                                        rr_stroke(&cp, r, 5.0, Stroke::new(1.0_f32, shade(90, 90, 92)));
                                                        draw_icon(&cp, Pos2::new(r.left() + 14.0, r.center().y), icon, 12.0, Color32::WHITE);
                                                        cp.text(
                                                            Pos2::new(r.left() + 23.0, r.center().y),
                                                            Align2::LEFT_CENTER,
                                                            label,
                                                            FontId::new(10.0, egui::FontFamily::Proportional),
                                                            Color32::WHITE,
                                                        );
                                                        if resp.hovered() {
                                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                        }
                                                    }
                                                    if cov_resp.clicked() {
                                                        actions.push(HomeAction::Cover(entry.path.clone()));
                                                    }
                                                    if exp_resp.clicked() {
                                                        actions.push(HomeAction::Export(entry.path.clone()));
                                                    }
                                                }
                                                if selected {
                                                    rr_stroke(&p, card, 10.0, Stroke::new(1.6_f32, border));
                                                }

                                                if hovered {
                                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                }
                                                if resp.clicked() {
                                                    self.home_selected = Some(entry.path.clone());
                                                }
                                                if resp.double_clicked() {
                                                    actions.push(HomeAction::Open(entry.path.clone()));
                                                }
                                                if resp.secondary_clicked() {
                                                    let pos = ui
                                                        .ctx()
                                                        .input(|i| i.pointer.interact_pos())
                                                        .unwrap_or_else(|| card.center());
                                                    self.home_selected = Some(entry.path.clone());
                                                    self.home_menu = Some((entry.path.clone(), pos));
                                                }
                                                let _ = resp.on_hover_text("Double-click to open. Right-click for more.");
                                            }
                                        });
                                        ui.add_space(gap);
                                    }
                                });
                        }

                        // 0.4.12 templates: cards next to Recent projects.
                        ui.add_space(22.0);
                        let tpl_count = self.templates.len();
                        let tpl_label = if tpl_count == 1 {
                            "Templates  ·  1 saved".to_string()
                        } else {
                            format!("Templates  ·  {tpl_count} saved")
                        };
                        section_label(ui, &tpl_label);
                        ui.add_space(6.0);
                        let tpls = self.templates.clone();
                        if tpls.is_empty() {
                            let (card, _) = ui.allocate_exact_size(Vec2::new(col_w, 72.0), Sense::hover());
                            let p = ui.painter_at(card);
                            rr_fill(&p, card, 10.0, shade(19, 19, 20));
                            rr_stroke(&p, card, 10.0, Stroke::new(1.0_f32, border_soft()));
                            p.text(
                                Pos2::new(card.left() + 18.0, card.center().y - 9.0),
                                Align2::LEFT_CENTER,
                                "No templates yet",
                                FontId::new(13.5, egui::FontFamily::Proportional),
                                text_2(),
                            );
                            p.text(
                                Pos2::new(card.left() + 18.0, card.center().y + 11.0),
                                Align2::LEFT_CENTER,
                                "In a project click Save template to keep tracks, text styles, transitions and settings. Then start new videos from it here.",
                                FontId::new(11.0, egui::FontFamily::Proportional),
                                text_3(),
                            );
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);
                                for entry in &tpls {
                                    let (card, resp) = ui.allocate_exact_size(Vec2::new(172.0, 92.0), Sense::click());
                                    let hovered = resp.hovered();
                                    let p = ui.painter_at(card);
                                    rr_fill(&p, card, 9.0, if hovered { shade(30, 30, 32) } else { shade(20, 20, 21) });
                                    rr_stroke(&p, card, 9.0, Stroke::new(1.0_f32, if hovered { shade(92, 92, 94) } else { border_soft() }));
                                    // Small layout icon.
                                    let ir = Rect::from_min_size(card.left_top() + Vec2::new(10.0, 10.0), Vec2::new(46.0, 30.0));
                                    rr_fill(&p, ir, 4.0, shade(13, 13, 14));
                                    rr_fill(&p, Rect::from_min_size(ir.left_top() + Vec2::new(3.0, 3.0), Vec2::new(26.0, 11.0)), 2.0, shade(58, 128, 214));
                                    rr_fill(&p, Rect::from_min_size(ir.left_top() + Vec2::new(3.0, 17.0), Vec2::new(15.0, 9.0)), 2.0, shade(96, 168, 108));
                                    rr_fill(&p, Rect::from_min_size(ir.left_top() + Vec2::new(21.0, 17.0), Vec2::new(22.0, 9.0)), 2.0, shade(150, 108, 196));
                                    p.text(card.left_top() + Vec2::new(64.0, 19.0), Align2::LEFT_CENTER, truncate_name(&entry.name, 13), FontId::new(11.5, egui::FontFamily::Proportional), text());
                                    p.text(card.left_top() + Vec2::new(64.0, 33.0), Align2::LEFT_CENTER, format_short(entry.duration), FontId::new(10.0, egui::FontFamily::Proportional), text_3());
                                    p.text(card.left_top() + Vec2::new(10.0, 58.0), Align2::LEFT_CENTER, truncate_name(&entry.name, 22), FontId::new(12.0, egui::FontFamily::Proportional), text());
                                    p.text(card.left_top() + Vec2::new(10.0, 76.0), Align2::LEFT_CENTER, "New from template  ·  asks for media", FontId::new(9.8, egui::FontFamily::Proportional), text_3());
                                    if hovered {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.on_hover_text("Click to start a new project from this template").clicked() {
                                        actions.push(HomeAction::Template(entry.path.clone()));
                                    }
                                }
                            });
                        }

                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new("No account. No ads. No watermark. Everything stays on this computer.")
                                .size(11.0)
                                .color(text_3()),
                        );
                    });
                });

                if go_recover {
                    self.reopen_recovery();
                }
                if go_discard {
                    self.discard_recovery();
                }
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
                for action in actions {
                    self.run_home_action(action, ctx);
                }
            });

        self.home_context_menu(ctx);
        self.home_dialogs(ctx);
    }

    fn run_home_action(&mut self, action: HomeAction, ctx: &egui::Context) {
        match action {
            HomeAction::Open(path) => {
                self.timed("Open project", |s| s.open_project(path));
                self.home_selected = None;
            }
            HomeAction::Rename(path) => {
                let name = self
                    .projects
                    .iter()
                    .find(|p| p.path == path)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Untitled".into());
                self.home_rename = Some((path, name));
            }
            HomeAction::Duplicate(path) => {
                match library::duplicate_project(&path, &self.projects_dir) {
                    Ok(new_path) => {
                        self.home_selected = Some(new_path);
                        self.status = "Project duplicated".into();
                    }
                    Err(e) => self.status = e,
                }
                self.refresh_projects();
            }
            HomeAction::Export(path) => {
                // Opens the normal export window for that project.
                self.open_project(path);
                if self.screen == Screen::Editor {
                    self.export_result = None;
                    self.show_export = true;
                }
                self.home_selected = None;
            }
            HomeAction::Cover(path) => {
                if let Ok(project) = dogcut_core::model::Project::load(&path) {
                    if project.total_duration() <= 0.05 && project.assets.is_empty() {
                        self.status = "Add media to this project before choosing a cover.".into();
                        return;
                    }
                    let duration = project.total_duration().max(0.0);
                    let time = project.cover_frame.unwrap_or(0.0).clamp(0.0, duration);
                    self.cover_picker = Some(CoverPicker {
                        path,
                        project,
                        duration,
                        time,
                        tex: None,
                        tex_time: None,
                    });
                    let _ = ctx;
                }
            }
            HomeAction::Template(path) => {
                self.timed("New from template", |s| s.new_from_template(path));
                self.home_selected = None;
            }
            HomeAction::Reveal(path) => self.reveal_in_folder(&path),
            HomeAction::Delete(path) => {
                self.home_delete = Some(path);
            }
        }
    }

    fn home_context_menu(&mut self, ctx: &egui::Context) {
        let Some((path, pos)) = self.home_menu.clone() else {
            return;
        };
        let mut close = false;
        let mut chosen: Option<HomeAction> = None;
        let area = egui::Area::new(egui::Id::new("home_card_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(shade(25, 25, 26))
                    .stroke(Stroke::new(1.0_f32, border()))
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::same(5.0))
                    .show(ui, |ui| {
                        ui.set_width(196.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let items: [(Icon, &str, Option<HomeAction>); 6] = [
                            (Icon::Open, "Open", Some(HomeAction::Open(path.clone()))),
                            (Icon::Rename, "Rename", Some(HomeAction::Rename(path.clone()))),
                            (Icon::Duplicate, "Duplicate", Some(HomeAction::Duplicate(path.clone()))),
                            (Icon::Export, "Export MP4", Some(HomeAction::Export(path.clone()))),
                            (Icon::Cover, "Set cover", Some(HomeAction::Cover(path.clone()))),
                            (Icon::Folder, "Show in folder", Some(HomeAction::Reveal(path.clone()))),
                        ];
                        for (icon, label, act) in items {
                            if crate::icons::icon_menu_row(ui, icon, label, "") {
                                chosen = act;
                                close = true;
                            }
                        }
                        divider(ui);
                        if crate::icons::icon_menu_row(ui, Icon::Trash, "Delete", "") {
                            chosen = Some(HomeAction::Delete(path.clone()));
                            close = true;
                        }
                    });
            });
        if let Some(action) = chosen {
            self.run_home_action(action, ctx);
        }
        if close {
            self.home_menu = None;
        } else if ctx.input(|i| i.pointer.any_pressed()) {
            let p = ctx.input(|i| i.pointer.interact_pos());
            if let Some(p) = p {
                if !area.response.rect.contains(p) {
                    self.home_menu = None;
                }
            }
        }
    }

    fn home_dialogs(&mut self, ctx: &egui::Context) {
        // --- Rename dialog ---
        if let Some((path, mut name)) = self.home_rename.clone() {
            let mut open = true;
            let mut apply = false;
            let mut cancel = false;
            egui::Window::new("Rename project")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(340.0)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("Project name").size(11.0).color(text_3()));
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(ui.available_width())
                            .hint_text("Project name"),
                    );
                    resp.request_focus();
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        apply = true;
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Rename").clicked() {
                            apply = true;
                        }
                        if ghost_button(ui, "Cancel", false).clicked() {
                            cancel = true;
                        }
                    });
                });
            if apply {
                match library::rename_project(&path, &self.projects_dir, &name) {
                    Ok(new_path) => {
                        self.status = format!("Renamed to {}", truncate_name(name.trim(), 34));
                        self.home_selected = Some(new_path);
                    }
                    Err(e) => self.status = e,
                }
                self.refresh_projects();
                self.home_rename = None;
            } else if cancel || !open {
                self.home_rename = None;
            } else {
                self.home_rename = Some((path, name));
            }
        }

        // --- Delete confirmation ---
        if let Some(path) = self.home_delete.clone() {
            let mut open = true;
            let mut confirm = false;
            let mut cancel = false;
            let name = self
                .projects
                .iter()
                .find(|p| p.path == path)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "this project".into());
            egui::Window::new("Delete project")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        draw_icon(ui.painter(), Pos2::new(ui.cursor().left() + 12.0, ui.cursor().top() + 12.0), Icon::Trash, 18.0, text());
                        ui.add_space(26.0);
                        ui.label(
                            egui::RichText::new(format!("Delete \"{}\"?", truncate_name(&name, 30)))
                                .size(14.0)
                                .strong()
                                .color(text()),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("This removes the project file. Imported videos and photos on disk are not touched.")
                            .size(11.0)
                            .color(text_2()),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Delete").clicked() {
                            confirm = true;
                        }
                        if ghost_button(ui, "Cancel", false).clicked() {
                            cancel = true;
                        }
                    });
                });
            if confirm {
                match library::delete_project(&path) {
                    Ok(()) => {
                        self.status = "Project deleted".into();
                        if self.home_selected.as_deref() == Some(path.as_path()) {
                            self.home_selected = None;
                        }
                    }
                    Err(e) => self.status = e,
                }
                self.refresh_projects();
                self.home_delete = None;
            } else if cancel || !open {
                self.home_delete = None;
            }
        }

        // --- Cover frame picker ---
        let Some(picker) = self.cover_picker.as_mut() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        // Refresh the preview image when the slider moved.
        if picker.tex_time != Some(picker.time) {
            if let Some(img) = library::cover_preview_image(&picker.project, &self.cache_dir, picker.time) {
                let (tw, th) = img.dimensions();
                let color = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], img.as_raw());
                picker.tex = Some(ctx.load_texture("cover-picker-preview", color, egui::TextureOptions::LINEAR));
            }
            picker.tex_time = Some(picker.time);
        }
        egui::Window::new("Set cover")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Pick the frame that shows on the project card.")
                        .size(11.5)
                        .color(text_2()),
                );
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(480.0, 270.0), Sense::hover());
                if let Some(tex) = &picker.tex {
                    rr_image(ui.painter(), tex.id(), r, 8.0, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                } else {
                    rr_fill(ui.painter(), r, 8.0, shade(14, 14, 15));
                    draw_icon(ui.painter(), r.center(), Icon::Cover, 40.0, text_3());
                }
                ui.add_space(8.0);
                let max_t = picker.duration.max(0.1);
                let mut t = picker.time;
                let resp = ui.add(egui::Slider::new(&mut t, 0.0..=max_t).show_value(false).trailing_fill(true));
                if resp.changed() {
                    picker.time = t;
                }
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Frame at {} / {}", format_time(picker.time), format_time(max_t)))
                            .size(11.5)
                            .color(text_2()),
                    );
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Set cover").clicked() {
                        apply = true;
                    }
                    if ghost_button(ui, "Cancel", false).clicked() {
                        cancel = true;
                    }
                });
            });
        if apply {
            let path = picker.path.clone();
            let time = picker.time;
            match library::set_cover_frame(&path, Some(time)) {
                Ok(()) => self.status = format!("Cover set at {}", format_time(time)),
                Err(e) => self.status = e,
            }
            self.cover_picker = None;
            self.refresh_projects();
        } else if cancel || !open {
            self.cover_picker = None;
        }
    }

    pub(crate) fn new_video_ui(&mut self, ctx: &egui::Context) {
        // Same window, same top strip.
        egui::TopBottomPanel::top("home_top")
            .exact_height(48.0)
            .frame(Frame::none().fill(shade(20, 20, 21)).inner_margin(Margin::symmetric(14.0, 0.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if icon_button(ui, Icon::ArrowLeft, Vec2::splat(30.0), false, "Back to projects").clicked() {
                        self.screen = Screen::Home;
                    }
                    ui.add_space(4.0);
                    if let Some(logo) = self.logo_tex.clone() {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                        ui.painter().image(logo.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.label(egui::RichText::new("DogCut").size(15.0).strong().color(text()));
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(bg()))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                gradient_rect(ui.painter(), rect, shade(17, 17, 18), shade(8, 8, 9), Rounding::ZERO);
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
                        ui.label(egui::RichText::new("New project").size(22.0).strong().color(text()));
                        ui.label(
                            egui::RichText::new("Pick a video or photo from your computer and click New, or start an empty project and add media later.")
                                .size(12.5)
                                .color(text_3()),
                        );
                        ui.add_space(14.0);

                        let files = self.video_files.clone();
                        let selected = self.selected_video;
                        let list_h = (rect.height() - 170.0).max(140.0);
                        if files.is_empty() {
                            let (card, _) = ui.allocate_exact_size(Vec2::new(col_w, 140.0), Sense::hover());
                            let p = ui.painter_at(card);
                            rr_fill(&p, card, 9.0, shade(19, 19, 20));
                            rr_stroke(&p, card, 9.0, Stroke::new(1.0_f32, border_soft()));
                            p.text(card.center() + Vec2::new(0.0, -12.0), Align2::CENTER_CENTER, "No videos found", FontId::new(15.0, egui::FontFamily::Proportional), text_2());
                            p.text(card.center() + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "Use Browse files below to pick a video from anywhere on your computer.", FontId::new(12.0, egui::FontFamily::Proportional), text_3());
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
                                            shade(38, 38, 40)
                                        } else if hovered {
                                            shade(28, 28, 29)
                                        } else {
                                            shade(20, 20, 21)
                                        };
                                        rr_fill(&p, row, 8.0, fill);
                                        rr_stroke(
                                            &p,
                                            row,
                                            8.0,
                                            Stroke::new(if is_sel { 1.6 } else { 1.0_f32 }, if is_sel { text() } else if hovered { shade(80, 80, 82) } else { border_soft() }),
                                        );
                                        let mark = Rect::from_min_size(row.left_top() + Vec2::new(14.0, 13.0), Vec2::new(58.0, 36.0));
                                        rr_fill(&p, mark, 5.0, shade(36, 36, 38));
                                        draw_icon(&p, mark.center(), Icon::Media, 20.0, if is_sel { Color32::WHITE } else { shade(190, 190, 190) });
                                        p.text(row.left_top() + Vec2::new(86.0, 22.0), Align2::LEFT_CENTER, truncate_name(&f.name, 52), FontId::new(14.0, egui::FontFamily::Proportional), text());
                                        let folder = f.path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                                        let meta = format!("{}  ·  {:.1} MB", truncate_name(&folder, 58), f.size as f64 / 1048576.0);
                                        p.text(row.left_top() + Vec2::new(86.0, 42.0), Align2::LEFT_CENTER, meta, FontId::new(11.0, egui::FontFamily::Proportional), text_3());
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
                                .color(text_3()),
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
