use crate::app::{draw_drop_overlay, truncate_name, DogCutApp, MEM_TARGET_MB};
use crate::theme::*;
use dogcut_core::export::{export_frame_png, HwEncoder};
use crate::icons::{icon_button, Icon};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Margin, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;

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
        // Check which encoders this PC supports once, in the background.
        if self.hw_supported.is_empty() && self.hw_probe_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.hw_probe_rx = Some(rx);
            let tools = self.tools.clone();
            std::thread::spawn(move || {
                let _ = tx.send(dogcut_core::export::supported_encoders(&tools));
            });
        }
        let mut open = self.show_export;
        let mut export_clicked = false;
        let mut export_png = false;
        let mut export_mp3 = false;
        let mut export_gif_clicked = false;
        let mut export_batch = false;
        let mut close_after = false;
        // 0.4.25: wider export panel with more air, closer to CapCut.
        egui::Window::new("Export")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(Margin::symmetric(22.0, 16.0)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(516.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                if let Some(exp) = &self.exporting {
                    let head = if self.gif_export { "Exporting GIF" } else if self.audio_export { "Exporting MP3" } else { "Exporting MP4" };
                    ui.label(egui::RichText::new(head).size(15.0).strong().color(text()));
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
                    ui.label(egui::RichText::new("DogCut is writing the file. You can keep this window open.").size(11.5).color(text_3()));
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
                    // 0.4.26: two columns side by side and a fixed footer, so
                    // the dialog is short at 1600x900 and the Export button is
                    // always visible. The middle settings scroll if needed.
                    let total = self.total_duration();
                    let (w, h) = (self.export_w.max(64), self.export_h.max(64));
                    let fps = self.export_fps_val.max(1);
                    let opts_preview = self.current_export_options();
                    let est = dogcut_core::export::estimate_size_mb(&opts_preview, total);
                    let col_w = 248.0f32;
                    egui::ScrollArea::vertical()
                        .id_salt("export_body")
                        .max_height(372.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                // Left column: format, codec, resolution, speed.
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    section_label(ui, "Format and codec");
                                    ui.label(egui::RichText::new("MP4 container · H.264 video · AAC 192k audio").size(11.5).color(text_2()));
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                        if chip_button(ui, "Auto", self.export_encoder == HwEncoder::Auto).clicked() {
                                            self.export_encoder = HwEncoder::Auto;
                                        }
                                        let encs = self.hw_supported.clone();
                                        for e in encs {
                                            if chip_button(ui, e.label(), self.export_encoder == e).clicked() {
                                                self.export_encoder = e;
                                            }
                                        }
                                    });
                                    let hw_found = self.hw_supported.iter().any(|e| e.is_hw());
                                    let enc_text = if self.hw_supported.is_empty() {
                                        "Checking this PC for encoders...".to_string()
                                    } else if hw_found {
                                        "Hardware encoder found on this PC.".to_string()
                                    } else {
                                        "No hardware encoder found on this PC, so software only.".to_string()
                                    };
                                    ui.label(egui::RichText::new(enc_text).size(10.5).color(text_3()));
                                    ui.add_space(8.0);
                                    section_label(ui, "Resolution and frame rate");
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(egui::RichText::new("Width").size(11.0).color(text_3()));
                                        ui.add(egui::DragValue::new(&mut self.export_w).range(64..=7680).speed(8.0));
                                        ui.label(egui::RichText::new("Height").size(11.0).color(text_3()));
                                        ui.add(egui::DragValue::new(&mut self.export_h).range(64..=4320).speed(8.0));
                                        ui.label(egui::RichText::new("FPS").size(11.0).color(text_3()));
                                        ui.add(egui::DragValue::new(&mut self.export_fps_val).range(1..=120).speed(1.0));
                                    });
                                    ui.add_space(8.0);
                                    section_label(ui, "Export speed");
                                    ui.horizontal_wrapped(|ui| {
                                        for (i, name) in [(0u8, "Fast"), (1, "Balanced"), (2, "Best")] {
                                            if chip_button(ui, name, self.export_speed == i).clicked() {
                                                self.export_speed = i;
                                            }
                                        }
                                    });
                                });
                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(12.0);
                                // Right column: presets and quality.
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    section_label(ui, "Preset");
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                        for (i, p) in dogcut_core::export::NAMED_PRESETS.iter().enumerate() {
                                            let on = self.export_preset == i as u8 && self.preset_sel.is_none();
                                            if chip_button(ui, p.name, on).clicked() {
                                                self.apply_named_export_preset(i as u8);
                                            }
                                        }
                                        if chip_button(ui, "Custom", self.export_preset == 4 && self.preset_sel.is_none()).clicked() {
                                            self.apply_named_export_preset(255);
                                            self.export_preset = 4;
                                        }
                                    });
                                    if !self.export_presets.is_empty() {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                            for i in 0..self.export_presets.len() {
                                                let name = self.export_presets[i].name.clone();
                                                if chip_button(ui, &name, self.preset_sel == Some(i)).clicked() {
                                                    self.apply_saved_export_preset(i);
                                                }
                                            }
                                        });
                                    }
                                    ui.add_space(8.0);
                                    section_label(ui, "Quality and bitrate");
                                    ui.spacing_mut().slider_width = 104.0;
                                    ui.add(egui::Slider::new(&mut self.export_bitrate, 0.0..=80.0).step_by(0.5).text("Mbps (0 = CRF)"));
                                    ui.add(egui::Slider::new(&mut self.export_crf, 10..=34).text("CRF quality"));
                                    ui.add_space(8.0);
                                    section_label(ui, "Save this preset");
                                    ui.horizontal(|ui| {
                                        let _resp = ui.add(egui::TextEdit::singleline(&mut self.preset_name_buf).hint_text("Preset name").desired_width(128.0));
                                        if ghost_button(ui, "Save", false).on_hover_text("Save these size, frame rate, bitrate, CRF and encoder values as a custom preset").clicked() {
                                            self.save_export_preset();
                                        }
                                    });
                                    if let Some(i) = self.preset_sel {
                                        if ghost_button(ui, "Delete saved preset", false).clicked() {
                                            self.delete_export_preset(i);
                                        }
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            divider(ui);
                            ui.add_space(6.0);
                            let enc_name = if self.export_encoder == HwEncoder::Auto {
                                match self.hw_encoder {
                                    Some(HwEncoder::Cpu) => "Auto (CPU x264)".to_string(),
                                    Some(e) => format!("Auto ({})", e.label()),
                                    None => "Auto (checking...)".to_string(),
                                }
                            } else {
                                self.export_encoder.label().to_string()
                            };
                            let br_text = if self.export_bitrate > 0.05 { format!("{:.1} Mbps target", self.export_bitrate) } else { format!("CRF {}", self.export_crf) };
                            ui.label(egui::RichText::new(format!("Output: {w} x {h}, {fps} fps, {br_text}, CRF {}, AAC 192k, MP4.", self.export_crf)).size(11.5).color(text_2()));
                            ui.label(egui::RichText::new(format!("Speed: {}, encoder: {enc_name}. Source keeps its own size and frame rate when they match.", dogcut_core::export::speed_name(self.export_speed))).size(10.5).color(text_3()));
                            ui.label(egui::RichText::new("No watermark is added. Export can use more than 100 MB of RAM.").size(10.5).color(text_3()));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if icon_button(ui, Icon::Cover, Vec2::splat(32.0), false, "Export the frame at the playhead as a PNG picture").clicked() {
                                    export_png = true;
                                }
                                if icon_button(ui, Icon::Audio, Vec2::splat(32.0), false, "Export the sound as an MP3 file").clicked() {
                                    export_mp3 = true;
                                }
                                if icon_button(ui, Icon::Stickers, Vec2::splat(32.0), false, "Export a short GIF: 480 px wide, 15 fps, up to 8 seconds").clicked() {
                                    export_gif_clicked = true;
                                }
                                let range_tip = "Export range only: use the In and Out points set on the timeline";
                                if icon_button(ui, Icon::Layout, Vec2::splat(32.0), self.export_range_on, range_tip).clicked() {
                                    self.export_range_on = !self.export_range_on;
                                }
                                ui.label(egui::RichText::new("PNG frame · MP3 audio · GIF · Range only").size(10.5).color(text_3()));
                            });
                            if self.export_range_on {
                                match (self.export_in, self.export_out) {
                                    (Some(a), Some(b)) if b > a + 0.05 => {
                                        ui.label(egui::RichText::new(format!("Range: {} to {} ({})", format_time(a), format_time(b), format_time(b - a))).size(11.5).color(text_2()));
                                    }
                                    _ => {
                                        ui.label(egui::RichText::new("Range is on. Set the In and Out points with the arrow buttons on the timeline.").size(11.0).color(text_3()));
                                    }
                                }
                            }
                            ui.add_space(6.0);
                            divider(ui);
                            ui.add_space(5.0);
                            section_label(ui, "Batch export ranges");
                            ui.label(egui::RichText::new("Set In and Out on the timeline, click + Add range, then export every range as name_01.mp4, name_02.mp4 ...").size(10.5).color(text_3()));
                            ui.add_space(3.0);
                            let cur_ok = matches!((self.export_in, self.export_out), (Some(a), Some(b)) if b > a + 0.05);
                            let mut clear_list = false;
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(cur_ok, |ui| {
                                    if ghost_button(ui, "+ Add range", false).clicked() {
                                        self.add_export_range();
                                    }
                                });
                                if !self.export_ranges.is_empty() && ghost_button(ui, "Clear list", false).clicked() {
                                    clear_list = true;
                                }
                            });
                            if clear_list {
                                self.export_ranges.clear();
                            }
                            let mut remove_idx: Option<usize> = None;
                            let ranges_now = self.export_ranges.clone();
                            for (i, &(a, b)) in ranges_now.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{:02}   {} - {}  ({})", i + 1, format_time(a), format_time(b), format_time(b - a))).size(11.5).color(text_2()));
                                    if ghost_button(ui, "Remove", false).clicked() {
                                        remove_idx = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = remove_idx {
                                if i < self.export_ranges.len() {
                                    self.export_ranges.remove(i);
                                }
                            }
                            if self.export_ranges.is_empty() {
                                ui.label(egui::RichText::new("No ranges yet.").size(11.0).color(text_3()));
                            } else if self.exporting.is_none() {
                                ui.add_space(2.0);
                                if primary_button(ui, &format!("Export all {} ranges to folder...", self.export_ranges.len())).clicked() {
                                    export_batch = true;
                                }
                            }
                        });
                    ui.add_space(8.0);
                    divider(ui);
                    ui.add_space(8.0);
                    let range_ok = !self.export_range_on
                        || matches!((self.export_in, self.export_out), (Some(a), Some(b)) if b > a + 0.05);
                    let can_export = total > 0.05 && self.exporting.is_none() && range_ok;
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(format!("Length {}  ·  about {est:.1} MB", format_time(total))).size(12.0).strong().color(text()));
                            if total <= 0.05 {
                                ui.label(egui::RichText::new("Add a clip to the timeline first.").size(11.0).color(text_3()));
                            } else if !range_ok {
                                ui.label(egui::RichText::new("Set In and Out points first.").size(11.0).color(text_3()));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled_ui(can_export, |ui| {
                                if primary_button(ui, "Choose file and export").clicked() {
                                    export_clicked = true;
                                }
                            });
                        });
                    });
                }
            });
        if close_after {
            self.show_export = true;
        }
        if export_clicked {
            let opts = self.current_export_options();
            let (w, h) = (opts.width, opts.height);
            let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
            let default_name = format!("{base}_{}p.mp4", h.min(w));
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
        if export_png {
            let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG picture", &["png"])
                .set_file_name(&format!("{base}_frame.png"))
                .save_file()
            {
                let mut path = path;
                if path.extension().is_none() {
                    path.set_extension("png");
                }
                match export_frame_png(&self.project, &self.cache_dir, self.playhead, &path) {
                    Ok(p) => self.status = format!("Frame saved: {}", p.display()),
                    Err(e) => self.status = e,
                }
            }
        }
        if export_mp3 {
            let opts = self.current_export_options();
            let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("MP3 audio", &["mp3"])
                .set_file_name(&format!("{base}.mp3"))
                .save_file()
            {
                let mut path = path;
                if path.extension().is_none() {
                    path.set_extension("mp3");
                }
                self.start_audio_export(opts, path);
            }
        }
        if export_gif_clicked {
            let opts = self.current_export_options();
            let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("GIF picture", &["gif"])
                .set_file_name(&format!("{base}.gif"))
                .save_file()
            {
                let mut path = path;
                if path.extension().is_none() {
                    path.set_extension("gif");
                }
                self.start_gif_export(opts, path);
            }
        }
        if export_batch {
            let opts = self.current_export_options();
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                self.start_batch_export(opts, folder);
            }
        }
        self.show_export = open;
    }

    /// 0.4.14 Missing media window. It is a normal window, not a modal, so
    /// the rest of the project still works while it is open.
    pub(crate) fn relink_window(&mut self, ctx: &egui::Context) {
        if !self.show_relink {
            return;
        }
        let mut open = self.show_relink;
        let missing = self.relink_list.clone();
        let note = self.relink_note.clone();
        let assets: Vec<dogcut_core::model::Asset> = missing
            .iter()
            .filter_map(|&id| self.project.asset(id).cloned())
            .collect();
        let mut locate: Option<u64> = None;
        let mut locate_folder: Option<u64> = None;
        let mut skip: Option<u64> = None;
        let mut relink_all = false;
        let mut skip_all = false;
        let mut close_btn = false;
        egui::Window::new("Missing media")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(500.0)
            .anchor(Align2::CENTER_TOP, [0.0, 62.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(format!("{} media file(s) moved or were deleted. Clips are still on the timeline. Locate each file to reconnect it. Trims, effects and keyframes stay.", assets.len())).size(12.0).color(text_2()));
                ui.add_space(6.0);
                ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                    for a in &assets {
                        Frame::none()
                            .fill(shade(23, 23, 24))
                            .stroke(Stroke::new(1.0_f32, border_soft()))
                            .rounding(Rounding::same(7.0))
                            .inner_margin(Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(truncate_name(&a.name, 34)).size(12.0).strong().color(text()));
                                        ui.label(egui::RichText::new(truncate_name(&a.path.to_string_lossy(), 58)).size(10.0).color(text_3()));
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if chip_button(ui, "Skip", false).clicked() {
                                            skip = Some(a.id);
                                        }
                                        if chip_button(ui, "Locate folder", false).on_hover_text("Pick a folder. DogCut searches it and its subfolders for the same file name").clicked() {
                                            locate_folder = Some(a.id);
                                        }
                                        if chip_button(ui, "Locate", false).on_hover_text("Pick the moved file").clicked() {
                                            locate = Some(a.id);
                                        }
                                    });
                                });
                            });
                        ui.add_space(5.0);
                    }
                });
                if !note.is_empty() {
                    ui.label(egui::RichText::new(note.clone()).size(11.0).color(text_2()));
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    if !assets.is_empty() && primary_button(ui, "Relink all found").on_hover_text("Search the old folder and the project folder for every missing file").clicked() {
                        relink_all = true;
                    }
                    if !assets.is_empty() && ghost_button(ui, "Skip all", false).clicked() {
                        skip_all = true;
                    }
                    if ghost_button(ui, "Close", false).clicked() {
                        close_btn = true;
                    }
                });
                ui.label(egui::RichText::new("The project stays usable while this window is open.").size(10.0).color(text_3()));
            });
        if let Some(id) = locate {
            self.relink_locate(id);
        }
        if let Some(id) = locate_folder {
            self.relink_locate_folder(id);
        }
        if let Some(id) = skip {
            self.relink_skip(id);
        }
        if relink_all {
            self.relink_all_found();
        }
        if skip_all {
            self.relink_list.clear();
            open = false;
        }
        if close_btn {
            open = false;
        }
        self.show_relink = open && !self.relink_list.is_empty();
    }

    /// 0.4.13 Version history: list of the last 10 manual saves, with time
    /// and a short note. Open loads a copy; Restore asks first.
    pub(crate) fn versions_window(&mut self, ctx: &egui::Context) {
        if !self.show_versions {
            return;
        }
        let mut open = self.show_versions;
        let mut open_path: Option<std::path::PathBuf> = None;
        let mut ask_restore: Option<std::path::PathBuf> = None;
        let mut confirm_restore = false;
        let mut cancel_confirm = false;
        let entries = self.versions.clone();
        let confirming = self.version_confirm.clone();
        egui::Window::new("Version history")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .anchor(Align2::CENTER_TOP, [0.0, 86.0])
            .show(ctx, |ui| {
                section_label(ui, "Saved versions");
                ui.label(egui::RichText::new("Each manual save keeps the previous save. The last 10 are kept.").size(11.0).color(text_3()));
                ui.add_space(4.0);
                if entries.is_empty() {
                    ui.label(egui::RichText::new("No older versions yet. Press Ctrl+S or Menu > Save. The next save keeps this one as a version.").size(11.5).color(text_2()));
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for v in &entries {
                            let is_confirm = confirming.as_deref() == Some(v.path.as_path());
                            Frame::none()
                                .fill(shade(24, 24, 25))
                                .stroke(Stroke::new(if is_confirm { 1.5_f32 } else { 1.0_f32 }, if is_confirm { bright() } else { border_soft() }))
                                .rounding(Rounding::same(7.0))
                                .inner_margin(Margin::symmetric(9.0, 7.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new(format_version_time(v.time)).size(12.0).strong().color(text()));
                                            ui.label(egui::RichText::new(&v.note).size(10.5).color(text_3()));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if chip_button(ui, "Restore", false).on_hover_text("Replace the current project with this version").clicked() {
                                                ask_restore = Some(v.path.clone());
                                            }
                                            if chip_button(ui, "Open", false).on_hover_text("Open this version as an unsaved copy").clicked() {
                                                open_path = Some(v.path.clone());
                                            }
                                        });
                                    });
                                    if is_confirm {
                                        ui.add_space(4.0);
                                        divider(ui);
                                        ui.add_space(3.0);
                                        ui.label(egui::RichText::new("Restore this version? It will replace the current project. The current save is kept as a version first.").size(11.0).color(text()));
                                        ui.horizontal(|ui| {
                                            if primary_button(ui, "Yes, restore").clicked() {
                                                confirm_restore = true;
                                            }
                                            if ghost_button(ui, "Cancel", false).clicked() {
                                                cancel_confirm = true;
                                            }
                                        });
                                    }
                                });
                            ui.add_space(5.0);
                        }
                    });
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Open loads an older version as an unsaved copy. Restore asks first, then replaces the current project file.").size(10.0).color(text_3()));
            });
        if let Some(p) = open_path {
            self.open_version(p);
            return;
        }
        if let Some(p) = ask_restore {
            self.ask_restore_version(p);
            return;
        }
        if confirm_restore {
            self.confirm_restore_version();
            return;
        }
        if cancel_confirm {
            self.version_confirm = None;
            return;
        }
        self.show_versions = open;
    }

    pub(crate) fn drop_overlay(&mut self, ctx: &egui::Context) {
        draw_drop_overlay(ctx);
    }
}

#[allow(dead_code)]
fn _keep(_: Color32, _: Pos2) {}

impl DogCutApp {
    /// 0.4.10: small audio mixer panel. One strip per audio track plus Master.
    pub(crate) fn mixer_window(&mut self, ctx: &egui::Context) {
        if !self.show_mixer {
            return;
        }
        let mut open = self.show_mixer;
        let t = self.playhead;
        egui::Window::new("Audio Mixer")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(Align2::CENTER_TOP, [0.0, 86.0])
            .show(ctx, |ui| {
                let audio_tracks: Vec<usize> = self
                    .project
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, tr)| tr.kind == dogcut_core::model::TrackKind::Audio)
                    .map(|(i, _)| i)
                    .collect();
                if audio_tracks.is_empty() {
                    ui.label(egui::RichText::new("No audio tracks yet. Add one with the Audio+ button.").size(12.0).color(text_3()));
                }
                ui.spacing_mut().item_spacing.y = 8.0;
                for ti in audio_tracks {
                    let (name, mut muted, mut solo, mut vol) = {
                        let tr = &self.project.tracks[ti];
                        (tr.name.clone(), tr.muted, tr.solo, tr.volume)
                    };
                    let level = dogcut_core::audio::track_level(&self.project, &self.bank, ti, t);
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.set_min_height(30.0);
                        ui.add_sized([92.0, 22.0], egui::Label::new(egui::RichText::new(truncate_name(&name, 13)).size(12.5).color(text())));
                        if chip_button(ui, "Mute", muted).clicked() {
                            muted = !muted;
                            changed = true;
                        }
                        if chip_button(ui, "Solo", solo).clicked() {
                            solo = !solo;
                            changed = true;
                        }
                        ui.spacing_mut().slider_width = 120.0;
                        let sv = ui.add(
                            egui::Slider::new(&mut vol, 0.0..=2.0)
                                .show_value(true)
                                .max_decimals(2)
                                .trailing_fill(true),
                        );
                        if sv.changed() {
                            changed = true;
                        }
                        let (bar, _) = ui.allocate_exact_size(Vec2::new(76.0, 10.0), Sense::hover());
                        rr_fill(ui.painter(), bar, 4.0, raised());
                        let w = (bar.width() - 2.0) * level.clamp(0.0, 1.0);
                        if w > 1.0 {
                            let fill = Rect::from_min_size(bar.left_top() + Vec2::new(1.0, 1.0), Vec2::new(w, bar.height() - 2.0));
                            let col = if level > 0.9 { Color32::from_rgb(236, 62, 74) } else { text() };
                            rr_fill(ui.painter(), fill, 3.0, col);
                        }
                    });
                    if changed {
                        let tr = &mut self.project.tracks[ti];
                        tr.muted = muted;
                        tr.solo = solo;
                        tr.volume = vol.clamp(0.0, 2.0);
                        self.project_changed("");
                    }
                }
                divider(ui);
                let mut mvol = self.project.master_volume;
                let lufs = dogcut_core::audio::master_lufs(&self.project, &self.bank, t.max(0.05));
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.add_sized([92.0, 22.0], egui::Label::new(egui::RichText::new("Master").size(12.5).color(text()).strong()));
                    ui.spacing_mut().slider_width = 180.0;
                    if ui
                        .add(egui::Slider::new(&mut mvol, 0.0..=2.0).show_value(true).max_decimals(2).trailing_fill(true))
                        .changed()
                    {
                        changed = true;
                    }
                    ui.label(egui::RichText::new(format!("{:.1} LUFS", lufs)).size(12.0).color(text_2()));
                });
                if changed {
                    self.project.master_volume = mvol.clamp(0.0, 2.0);
                    self.project_changed("");
                }
                ui.label(egui::RichText::new("Solo: when one or more tracks are solo, other tracks are silent. Values save with the project and the export follows them.").size(10.5).color(text_3()));
            });
        self.show_mixer = open;
    }

    /// 0.4.10: small project settings panel for canvas size, fps and background.
    pub(crate) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut changed = false;
        let mut status = String::new();
        egui::Window::new("Project Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .anchor(Align2::CENTER_TOP, [0.0, 86.0])
            .show(ctx, |ui| {
                section_label(ui, "Resolution");
                ui.horizontal_wrapped(|ui| {
                    let presets: [(u32, u32, u8, &str); 8] = [
                        (1080, 1920, 1, "1080x1920"),
                        (1920, 1080, 0, "1920x1080"),
                        (1080, 1080, 2, "1080x1080"),
                        (720, 1280, 1, "720x1280"),
                        (1280, 720, 0, "1280x720"),
                        (1440, 1080, 4, "1440x1080"),
                        (1080, 1440, 5, "1080x1440"),
                        (2520, 1080, 6, "2520x1080"),
                    ];
                    for (w, h, asp, label) in presets {
                        let sel = self.project.width == w && self.project.height == h;
                        if chip_button(ui, label, sel).clicked() && !sel {
                            self.project.width = w;
                            self.project.height = h;
                            self.project.aspect = asp;
                            changed = true;
                            status = format!("Canvas {w} x {h}");
                        }
                    }
                });
                ui.add_space(4.0);
                let mut cw = self.project.width;
                let mut ch = self.project.height;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Custom").size(12.0).color(text_2()));
                    let a = ui.add(egui::DragValue::new(&mut cw).range(144..=4096).speed(2.0).suffix(" px"));
                    ui.label(egui::RichText::new("x").size(12.0).color(text_3()));
                    let b = ui.add(egui::DragValue::new(&mut ch).range(144..=4096).speed(2.0).suffix(" px"));
                    if a.changed() || b.changed() {
                        self.project.width = cw.clamp(144, 4096);
                        self.project.height = ch.clamp(144, 4096);
                        let ratio = self.project.width as f32 / self.project.height.max(1) as f32;
                        self.project.aspect = if ratio < 0.7 {
                            1
                        } else if ratio < 0.86 {
                            5
                        } else if ratio < 1.02 {
                            3
                        } else if ratio <= 1.06 {
                            2
                        } else if ratio < 1.45 {
                            4
                        } else if ratio > 2.0 {
                            6
                        } else {
                            0
                        };
                        changed = true;
                        status = format!("Canvas {} x {}", self.project.width, self.project.height);
                    }
                });
                ui.add_space(8.0);
                section_label(ui, "Frame rate");
                ui.horizontal(|ui| {
                    for fps in [24u32, 25, 30, 50, 60] {
                        let sel = self.project.fps == fps;
                        if chip_button(ui, &format!("{fps} fps"), sel).clicked() && !sel {
                            self.project.fps = fps;
                            changed = true;
                            status = format!("Frame rate {fps} fps");
                        }
                    }
                });
                ui.add_space(8.0);
                section_label(ui, "Background colour");
                ui.horizontal(|ui| {
                    if chip_button(ui, "Blur", self.project.bg_mode == 0).clicked() && self.project.bg_mode != 0 {
                        self.project.bg_mode = 0;
                        changed = true;
                        status = "Background: blur".into();
                    }
                    if chip_button(ui, "Colour", self.project.bg_mode == 1).clicked() && self.project.bg_mode != 1 {
                        self.project.bg_mode = 1;
                        changed = true;
                        status = "Background: colour".into();
                    }
                    if chip_button(ui, "Black", self.project.bg_mode == 2).clicked() && self.project.bg_mode != 2 {
                        self.project.bg_mode = 2;
                        changed = true;
                        status = "Background: black".into();
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let swatches: [[u8; 3]; 7] = [
                        [0, 0, 0],
                        [255, 255, 255],
                        [24, 24, 28],
                        [236, 62, 74],
                        [34, 197, 94],
                        [59, 130, 246],
                        [250, 204, 21],
                    ];
                    for c in swatches {
                        let (r, sw_resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                        let p = ui.painter_at(r);
                        rr_fill(&p, r, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                        let sel = self.project.bg_mode == 1 && self.project.bg_color == c;
                        rr_stroke(&p, r, 4.0, egui::Stroke::new(if sel { 2.0_f32 } else { 1.0_f32 }, if sel { text() } else { border() }));
                        if sw_resp.clicked() {
                            self.project.bg_mode = 1;
                            self.project.bg_color = c;
                            changed = true;
                            status = "Background colour set".into();
                        }
                    }
                    if ui.color_edit_button_srgb(&mut self.project.bg_color).changed() {
                        self.project.bg_mode = 1;
                        changed = true;
                        status = "Background colour set".into();
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Canvas, preview and export use these values.").size(10.5).color(text_3()));
            });
        if changed {
            self.project_changed(&status);
        }
        self.show_settings = open;
    }
}

/// 0.4.13 format a version time as YYYY-MM-DD HH:MM:SS (UTC).
fn format_version_time(t: std::time::SystemTime) -> String {
    let secs = t
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}
