use crate::app::{draw_drop_overlay, truncate_name, DogCutApp, MEM_TARGET_MB};
use crate::theme::*;
use dogcut_core::export::{detect_hw_encoder, ExportOptions, HwEncoder};
use eframe::egui::{
    self, Align, Align2, Color32, Layout, Pos2, Rect, Sense, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;

/// H.264 quality for the three export choices: 0 High, 1 Standard, 2 Small file.
fn export_crf(quality: u8) -> u8 {
    match quality {
        1 => 20,
        2 => 24,
        _ => 16,
    }
}

impl DogCutApp {
    pub(crate) fn performance_window(&mut self, ctx: &egui::Context) {
        if !self.show_perf {
            return;
        }
        let mut open = self.show_perf;
        let times = self.action_times.clone();
        egui::Window::new("Performance")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(316.0)
            .anchor(Align2::RIGHT_TOP, [-308.0, 56.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("LOCAL ONLY. NO TELEMETRY.").size(10.0).color(text_3()));
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("{:.1} MB", self.mem_now as f64 / 1048576.0))
                        .size(34.0)
                        .color(text()),
                );
                ui.label(egui::RichText::new("Current memory for this app").size(11.5).color(text_2()));
                ui.add_space(8.0);

                let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                rr_fill(ui.painter(), bar, 4.0, raised());
                let frac = ((self.mem_now as f64 / 1048576.0) / MEM_TARGET_MB).clamp(0.0, 1.0) as f32;
                if frac > 0.0 {
                    let fill = Rect::from_min_size(bar.left_top(), Vec2::new((bar.width() * frac).max(2.0), bar.height()));
                    rr_fill(ui.painter(), fill, 4.0, text());
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Peak {:.1} MB", self.mem_peak as f64 / 1048576.0)).size(11.5).color(text_2()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let under = (self.mem_now as f64 / 1048576.0) < MEM_TARGET_MB;
                        ui.label(egui::RichText::new(if under { "Under 100 MB" } else { "Over 100 MB" }).size(11.5).color(if under { text_2() } else { text() }));
                    });
                });
                ui.add_space(8.0);
                divider(ui);
                ui.add_space(6.0);
                section_label(ui, "Memory stress test");
                ui.label(
                    egui::RichText::new("Runs 90 composited frames of three 720p layers. It does not touch your project.")
                        .size(11.5)
                        .color(text_3()),
                );
                ui.add_space(4.0);
                if let Some(test) = &self.mem_test {
                    let done = test.total - test.remaining;
                    let frac = done as f32 / test.total as f32;
                    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                    rr_fill(ui.painter(), bar, 3.0, raised());
                    let fill = Rect::from_min_size(bar.left_top(), Vec2::new((bar.width() * frac).max(2.0), bar.height()));
                    rr_fill(ui.painter(), fill, 3.0, text());
                    ui.label(egui::RichText::new(format!("Running... {} / {}", done, test.total)).size(11.5).color(text_2()));
                } else if primary_button(ui, "Run memory test").clicked() {
                    self.start_mem_test();
                }
                if let Some(report) = &self.mem_report {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(report).size(11.5).color(text_2()));
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("The 100 MB goal is for editing and preview. Export and this stress test can go above it.")
                        .size(10.5)
                        .color(text_3()),
                );
                if !times.is_empty() {
                    ui.add_space(8.0);
                    divider(ui);
                    ui.add_space(4.0);
                    section_label(ui, "Last action times");
                    for (name, ms) in times.iter().rev().take(8) {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(name).size(11.0).color(text_2()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(egui::RichText::new(format!("{ms:.2} ms")).size(11.0).color(if *ms < 500.0 { text_2() } else { text() }));
                            });
                        });
                    }
                    ui.label(egui::RichText::new("Click handling time, before the screen is drawn.").size(10.0).color(text_3()));
                }
            });
        self.show_perf = open;
    }

    pub(crate) fn export_window(&mut self, ctx: &egui::Context) {
        if !self.show_export {
            return;
        }
        // Check for a real hardware encoder once, in the background.
        if self.hw_encoder.is_none() && self.hw_probe_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.hw_probe_rx = Some(rx);
            let tools = self.tools.clone();
            std::thread::spawn(move || {
                let _ = tx.send(detect_hw_encoder(&tools));
            });
        }
        let mut open = self.show_export;
        let mut export_clicked = false;
        let mut close_after = false;
        egui::Window::new("Export")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(408.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if let Some(exp) = &self.exporting {
                    ui.label(egui::RichText::new("Exporting MP4").size(15.0).strong().color(text()));
                    ui.add_space(6.0);
                    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                    rr_fill(ui.painter(), bar, 4.0, raised());
                    let fill = Rect::from_min_size(bar.left_top(), Vec2::new((bar.width() * exp.progress).max(2.0), bar.height()));
                    rr_fill(ui.painter(), fill, 4.0, text());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{:.0}%", exp.progress * 100.0)).size(12.0).color(text()));
                        ui.label(egui::RichText::new(truncate_name(&exp.path.to_string_lossy(), 38)).size(11.0).color(text_3()));
                    });
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("DogCut is writing the MP4. You can keep this window open.").size(11.5).color(text_3()));
                } else if let Some(result) = &self.export_result {
                    match result {
                        Ok(path) => {
                            ui.label(egui::RichText::new("Export finished").size(16.0).strong().color(text()));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("No watermark. No account. The file is ready.").size(12.0).color(text_2()));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(truncate_name(&path.to_string_lossy(), 60)).size(11.5).color(text_3()));
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, "Export another").clicked() {
                                    close_after = true;
                                    self.export_result = None;
                                }
                                if ghost_button(ui, "Close", false).clicked() {
                                    self.export_result = None;
                                    self.show_export = false;
                                }
                            });
                        }
                        Err(e) => {
                            ui.label(egui::RichText::new("Export failed").size(16.0).strong().color(text()));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(e).size(12.0).color(text_2()));
                            ui.add_space(10.0);
                            if ghost_button(ui, "Back", false).clicked() {
                                self.export_result = None;
                            }
                        }
                    }
                } else {
                    ui.label(egui::RichText::new("Export MP4").size(16.0).strong().color(text()));
                    ui.label(
                        egui::RichText::new("H.264 video and AAC 192k audio. No watermark.")
                            .size(11.5)
                            .color(text_2()),
                    );
                    ui.add_space(8.0);
                    section_label(ui, "Resolution");
                    ui.horizontal_wrapped(|ui| {
                        if chip_button(ui, &format!("Source  {} x {}", self.project.width, self.project.height), self.export_size == 0).clicked() {
                            self.export_size = 0;
                        }
                        let (aw, ah) = DogCutApp::export_size_for(&self.project, 1);
                        if chip_button(ui, &format!("1080p  {aw} x {ah}"), self.export_size == 1).clicked() {
                            self.export_size = 1;
                        }
                        let (bw, bh) = DogCutApp::export_size_for(&self.project, 2);
                        if chip_button(ui, &format!("720p  {bw} x {bh}"), self.export_size == 2).clicked() {
                            self.export_size = 2;
                        }
                    });
                    ui.add_space(6.0);
                    section_label(ui, "Frame rate");
                    ui.horizontal_wrapped(|ui| {
                        if chip_button(ui, &format!("Source  {} fps", self.project.fps), self.export_fps == 0).clicked() {
                            self.export_fps = 0;
                        }
                        if chip_button(ui, "30 fps", self.export_fps == 1).clicked() {
                            self.export_fps = 1;
                        }
                        if chip_button(ui, "60 fps", self.export_fps == 2).clicked() {
                            self.export_fps = 2;
                        }
                    });
                    ui.add_space(6.0);
                    section_label(ui, "Quality");
                    ui.horizontal_wrapped(|ui| {
                        if chip_button(ui, "High  CRF 16", self.export_quality == 0).clicked() {
                            self.export_quality = 0;
                        }
                        if chip_button(ui, "Standard  CRF 20", self.export_quality == 1).clicked() {
                            self.export_quality = 1;
                        }
                        if chip_button(ui, "Small file  CRF 24", self.export_quality == 2).clicked() {
                            self.export_quality = 2;
                        }
                    });
                    ui.add_space(6.0);
                    section_label(ui, "Export speed");
                    ui.horizontal_wrapped(|ui| {
                        for (i, name) in [(0u8, "Fast"), (1, "Balanced"), (2, "Best")] {
                            if chip_button(ui, name, self.export_speed == i).clicked() {
                                self.export_speed = i;
                            }
                        }
                    });
                    let enc_text = match self.hw_encoder {
                        Some(HwEncoder::Cpu) => "CPU (x264) - no hardware encoder found".to_string(),
                        Some(e) => format!("{} hardware (auto-picked)", e.label()),
                        None => "checking hardware...".to_string(),
                    };
                    ui.label(egui::RichText::new(format!("Encoder: {enc_text}")).size(11.0).color(text_2()));
                    ui.add_space(8.0);
                    divider(ui);
                    ui.add_space(6.0);
                    let total = self.total_duration();
                    let crf = export_crf(self.export_quality);
                    let (w, h) = DogCutApp::export_size_for(&self.project, self.export_size);
                    let fps = match self.export_fps {
                        0 => self.project.fps,
                        1 => 30,
                        _ => 60,
                    };
                    ui.label(egui::RichText::new(format!("Length: {}", format_time(total))).size(12.0).color(text_2()));
                    ui.label(egui::RichText::new(format!("Output: {w} x {h}, {fps} fps, H.264 CRF {crf}, AAC 192k, MP4.")).size(11.5).color(text_3()));
                    ui.label(egui::RichText::new(format!("Speed: {}, encoder: {enc_text}.", dogcut_core::export::speed_name(self.export_speed))).size(11.5).color(text_3()));
                    ui.label(egui::RichText::new("Source is the original file size and frame rate. No scaling when it matches.").size(10.5).color(text_3()));
                    ui.label(egui::RichText::new("No watermark is added. Export can use more than 100 MB of RAM.").size(10.5).color(text_3()));
                    ui.add_space(10.0);
                    let can_export = total > 0.05 && self.exporting.is_none();
                    ui.add_enabled_ui(can_export, |ui| {
                        if primary_button(ui, "Choose file and export").clicked() {
                            export_clicked = true;
                        }
                    });
                    if !can_export {
                        ui.label(egui::RichText::new("Add a clip to the timeline first.").size(11.5).color(text_3()));
                    }
                }
            });
        if close_after {
            self.show_export = true;
        }
        if export_clicked {
            let (w, h) = DogCutApp::export_size_for(&self.project, self.export_size);
            let fps = match self.export_fps {
                0 => self.project.fps,
                1 => 30,
                _ => 60,
            };
            let mut opts = ExportOptions::source(w, h, fps);
            opts.crf = export_crf(self.export_quality);
            opts.speed = self.export_speed;
            opts.encoder = self.hw_encoder.unwrap_or(HwEncoder::Auto);
            let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
            let default_name = if self.export_size == 0 {
                format!("{base}.mp4")
            } else {
                format!("{base}_{}p.mp4", h.min(w))
            };
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("MP4 video", &["mp4"])
                .set_file_name(&default_name)
                .save_file()
            {
                let mut path = path;
                if path.extension().is_none() {
                    path.set_extension("mp4");
                }
                self.start_export(opts, path);
            }
        }
        self.show_export = open;
    }

    pub(crate) fn drop_overlay(&mut self, ctx: &egui::Context) {
        draw_drop_overlay(ctx);
    }
}

#[allow(dead_code)]
fn _keep(_: Color32, _: Pos2) {}
