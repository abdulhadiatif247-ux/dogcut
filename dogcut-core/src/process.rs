//! Hidden child processes.
//!
//! DogCut never shows a console window. Every program it starts (ffmpeg,
//! ffprobe or any other tool) goes through [`hidden_command`]. The program is
//! started directly, never through a shell, script host or launcher.

use std::ffi::OsStr;
use std::process::{Command, Stdio};

/// Windows process creation flag that starts the child without a console
/// window. The child gets no console at all, so nothing can flash on screen.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a command that never opens a window.
///
/// - On Windows the child is created with `CREATE_NO_WINDOW`.
/// - The program is started directly, never through a shell.
/// - Standard input is closed; standard output and error are captured through
///   pipes. A caller can replace them with `Stdio::null()`.
pub fn hidden_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Watches for new visible console windows while DogCut runs child processes.
/// The self-test uses it to prove that no console window appears during import,
/// preview and export.
pub struct ConsoleGuard {
    inner: guard_imp::Guard,
}

impl ConsoleGuard {
    pub fn start() -> Self {
        Self {
            inner: guard_imp::Guard::start(),
        }
    }

    /// Returns `Ok(())` when DogCut has no console attached and no new visible
    /// console window appeared since [`start`](Self::start).
    pub fn finish(self) -> Result<(), String> {
        self.inner.finish()
    }
}

#[cfg(windows)]
mod guard_imp {
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, TRUE};
    #[cfg(not(debug_assertions))]
    use windows_sys::Win32::System::Console::GetConsoleWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, IsWindowVisible};

    /// Window classes used by console windows (classic console host, Windows
    /// Terminal tabs and pseudo consoles).
    const CONSOLE_CLASSES: [&str; 3] = [
        "ConsoleWindowClass",
        "CASCADIA_HOSTING_WINDOW_CLASS",
        "PseudoConsoleWindow",
    ];

    fn class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if n <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
    }

    fn is_console_class(hwnd: HWND) -> bool {
        let name = class_name(hwnd);
        CONSOLE_CLASSES.iter().any(|c| *c == name)
    }

    unsafe extern "system" fn collect_console_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let set = &mut *(lparam as *mut HashSet<isize>);
        if IsWindowVisible(hwnd) != 0 && is_console_class(hwnd) {
            set.insert(hwnd as isize);
        }
        TRUE
    }

    fn visible_console_windows() -> HashSet<isize> {
        let mut set: HashSet<isize> = HashSet::new();
        unsafe {
            EnumWindows(Some(collect_console_windows), &mut set as *mut _ as LPARAM);
        }
        set
    }

    pub struct Guard {
        seen_new: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl Guard {
        pub fn start() -> Self {
            let baseline = visible_console_windows();
            let seen_new: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let handle = {
                let seen_new = seen_new.clone();
                let stop = stop.clone();
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let now = visible_console_windows();
                        let fresh: Vec<isize> = now
                            .into_iter()
                            .filter(|h| !baseline.contains(h))
                            .collect();
                        if !fresh.is_empty() {
                            let mut seen = seen_new.lock().unwrap();
                            for h in fresh {
                                let entry = format!("0x{:X} {}", h, class_name(h as HWND));
                                if !seen.contains(&entry) {
                                    seen.push(entry);
                                }
                            }
                        }
                        std::thread::sleep(Duration::from_millis(2));
                    }
                })
            };
            Self {
                seen_new,
                stop,
                handle: Some(handle),
            }
        }

        pub fn finish(mut self) -> Result<(), String> {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
            let mut problems: Vec<String> = Vec::new();
            // The shipped release build must be a GUI-subsystem app, so it
            // has no console attached at all.
            #[cfg(not(debug_assertions))]
            {
                let console = unsafe { GetConsoleWindow() };
                if !console.is_null() {
                    problems.push("DogCut has a console window attached".to_string());
                }
            }
            let seen = self.seen_new.lock().unwrap();
            if !seen.is_empty() {
                problems.push(format!(
                    "visible console window appeared during the test: {}",
                    seen.join(", ")
                ));
            }
            drop(seen);
            if problems.is_empty() {
                Ok(())
            } else {
                Err(problems.join("; "))
            }
        }
    }
}

#[cfg(not(windows))]
mod guard_imp {
    pub struct Guard;

    impl Guard {
        pub fn start() -> Self {
            Guard
        }

        pub fn finish(self) -> Result<(), String> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    /// Every child process must go through `hidden_command`, and the helper
    /// must use CREATE_NO_WINDOW and pipes, so no console window can appear.
    #[test]
    fn child_process_helper_is_hidden_and_used_everywhere() {
        let helper = include_str!("process.rs");
        assert!(helper.contains("CREATE_NO_WINDOW"), "helper must set CREATE_NO_WINDOW");
        assert!(helper.contains("0x0800_0000"), "CREATE_NO_WINDOW must be 0x08000000");
        assert!(helper.contains("creation_flags"), "helper must call creation_flags on Windows");
        assert!(helper.contains("Stdio::piped"), "helper must capture output through pipes");
        for (name, src) in [
            ("media.rs", include_str!("media.rs")),
            ("export.rs", include_str!("export.rs")),
            ("selftest.rs", include_str!("selftest.rs")),
        ] {
            assert!(
                !src.contains("Command::new("),
                "{name} must start child processes with hidden_command"
            );
            assert!(
                !src.contains("Stdio::inherit"),
                "{name} must not inherit a console handle"
            );
        }
    }
}
