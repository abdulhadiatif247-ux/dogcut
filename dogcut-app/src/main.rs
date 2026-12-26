#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
mod theme;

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
        pub fn save_file(self) -> Option<PathBuf> {
            None
        }
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--self-test") {
        let work = std::env::var_os("DOGCUT_SELFTEST_WORK")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("dogcut-selftest"));
        let report = match dogcut_core::selftest::run_with_defaults(Some(work.clone())) {
            Ok(text) => text,
            Err(e) => format!("DogCut self-test\nRESULT: FAIL\n{e}"),
        };
        let _ = std::fs::create_dir_all(&work);
        let _ = std::fs::write(work.join("report.txt"), &report);
        if std::env::var_os("DOGCUT_SELFTEST_CONSOLE").is_some() {
            println!("{report}");
        }
        let passed = report.contains("RESULT: PASS");
        std::process::exit(if passed { 0 } else { 1 });
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([1024.0, 700.0])
            .with_title("DogCut")
            .with_app_id("DogCut"),
        ..Default::default()
    };

    eframe::run_native(
        "DogCut",
        options,
        Box::new(|cc| Ok(Box::new(app::DogCutApp::new(cc)))),
    )
}
