#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::needless_range_loop
)]

mod app;
mod audio;
mod content_panels;
mod dialogs;
mod editor;
mod home;
mod icons;
mod inspector;
mod panels;
mod preview_ui;
mod theme;
mod timeline;
mod tts;
mod voice;

// The shipped app is for Windows. On other systems the file picker is a no-op
// so the engine and UI can still be compiled and tested without a desktop portal.
#[cfg(not(windows))]
mod rfd {
    use std::path::PathBuf;
    pub struct FileDialog;
    impl FileDialog {
        pub fn new() -> Self {
            Self
        }
        pub fn add_filter(self, _name: &str, _exts: &[&str]) -> Self {
            self
        }
        pub fn set_file_name(self, _name: &str) -> Self {
            self
        }
        pub fn pick_file(self) -> Option<PathBuf> {
            None
        }
        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            None
        }
        pub fn pick_folder(self) -> Option<PathBuf> {
            None
        }
        pub fn save_file(self) -> Option<PathBuf> {
            None
        }
    }
}

/// Window and taskbar icon from the DogCut dog logo (assets/logo.png).
fn load_icon() -> eframe::egui::IconData {
    let bytes = include_bytes!("../../assets/logo.png");
    if let Ok(img) = image::load_from_memory(bytes) {
        let mut rgba = img.to_rgba8();
        if rgba.width() != 256 || rgba.height() != 256 {
            rgba = image::imageops::resize(&rgba, 256, 256, image::imageops::FilterType::Lanczos3);
        }
        return eframe::egui::IconData {
            rgba: rgba.into_raw(),
            width: 256,
            height: 256,
        };
    }
    eframe::egui::IconData::default()
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--self-test") {
        let work = std::env::var_os("DOGCUT_SELFTEST_WORK")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("dogcut-selftest"));
        let mut report = match dogcut_core::selftest::run_with_defaults(Some(work.clone())) {
            Ok(text) => text,
            Err(e) => format!("DogCut self-test\nRESULT: FAIL\n{e}"),
        };
        let mut passed = report.contains("RESULT: PASS");
        if passed {
            let ctx = eframe::egui::Context::default();
            theme::setup(&ctx);
            let mut block = String::new();
            match theme::rounded_corner_check() {
                Ok(()) => block.push_str("rounded corners (no square leak, soft anti-aliased edge): ok\n"),
                Err(e) => {
                    block.push_str(&format!("rounded corners: FAILED ({e})\n"));
                    passed = false;
                }
            }
            let bench_guard = dogcut_core::process::ConsoleGuard::start();
            let times = app::run_ui_bench(&ctx);
            let bench_console = bench_guard.finish();
            if !times.is_empty() {
                block.push_str("UI actions (state + one repaint frame, headless, ms):\n");
                for (name, ms) in &times {
                    block.push_str(&format!("  {name}: {ms:.2} ms\n"));
                    if *ms >= 500.0 {
                        passed = false;
                    }
                }
            }
            if let Err(e) = bench_console {
                block.push_str(&format!("no console window during UI actions: FAILED ({e})\n"));
                passed = false;
            }
            if !block.is_empty() {
                if let Some(pos) = report.find("RESULT:") {
                    report.insert_str(pos, &block);
                } else {
                    report.push_str(&block);
                }
                if !passed {
                    report = report.replace("RESULT: PASS", "RESULT: FAIL");
                }
            }
        }
        let _ = std::fs::create_dir_all(&work);
        let _ = std::fs::write(work.join("report.txt"), &report);
        if std::env::var_os("DOGCUT_SELFTEST_CONSOLE").is_some() {
            println!("{report}");
        }
        std::process::exit(if passed { 0 } else { 1 });
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 720.0])
            .with_title("DogCut")
            .with_app_id("DogCut")
            .with_icon(std::sync::Arc::new(load_icon())),
        ..Default::default()
    };

    eframe::run_native(
        "DogCut",
        options,
        Box::new(|cc| Ok(Box::new(app::DogCutApp::new(cc)))),
    )
}
