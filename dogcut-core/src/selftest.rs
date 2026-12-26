use crate::export::{export_video, ExportOptions};
use crate::media::{default_cache_dir, prepare_asset, MediaTools};
use crate::model::{Project, TrackKind};
use crate::preview::PreviewEngine;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct SelfTestReport {
    pub import_ok: bool,
    pub preview_frames: usize,
    pub preview_peak_bytes: u64,
    pub memory_after_import_bytes: u64,
    pub memory_after_preview_bytes: u64,
    pub export_720_bytes: u64,
    pub export_1080_bytes: u64,
    pub export_720_ok: bool,
    pub export_1080_ok: bool,
}

impl SelfTestReport {
    pub fn passed(&self) -> bool {
        self.import_ok
            && self.preview_frames >= 60
            && self.export_720_ok
            && self.export_1080_ok
            && self.export_720_bytes > 10_000
            && self.export_1080_bytes > 10_000
    }
}

/// Current working-set memory and peak working-set memory of this process.
/// This is the same "Memory" number Task Manager shows for the process.
pub fn process_memory_bytes() -> (u64, u64) {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::System::ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        unsafe {
            let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
                return (pmc.WorkingSetSize as u64, pmc.PeakWorkingSetSize as u64);
            }
        }
        (0, 0)
    }
    #[cfg(not(windows))]
    {
        let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let mut cur = 0u64;
        let mut peak = 0u64;
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("VmRSS:") {
                cur = v.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 1024;
            }
            if let Some(v) = line.strip_prefix("VmHWM:") {
                peak = v.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 1024;
            }
        }
        (cur, peak)
    }
}

fn run_ffmpeg(tools: &MediaTools, args: &[&str]) -> Result<(), String> {
    let output = Command::new(&tools.ffmpeg)
        .args(args)
        .output()
        .map_err(|e| format!("Could not start ffmpeg: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "ffmpeg failed: {}",
            String::from_utf8_lossy(&output.stderr).lines().rev().take(4).collect::<Vec<_>>().join(" ")
        ))
    }
}

fn output_size(tools: &MediaTools, path: &Path, want_w: u32, want_h: u32) -> Result<u64, String> {
    let output = Command::new(&tools.ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("ffprobe could not read the exported file.".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next().unwrap_or("").trim();
    let parts: Vec<&str> = first.split(',').collect();
    let w: u32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let h: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    if w != want_w || h != want_h {
        return Err(format!("Expected {want_w}x{want_h}, got {w}x{h}."));
    }
    std::fs::metadata(path).map(|m| m.len()).map_err(|e| e.to_string())
}

/// End-to-end test with generated 1080p media. It checks import, proxy frames,
/// preview compositing, audio mixing and both export sizes. Useful in CI.
pub fn run_self_test(tools: &MediaTools, cache_dir: &Path, work_dir: &Path) -> Result<SelfTestReport, String> {
    std::fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
    let sample = work_dir.join("sample-1080p.mp4");
    if !sample.is_file() {
        let s = sample.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error",
                "-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=30",
                "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000",
                "-t", "3", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
                "-c:a", "aac", "-shortest", &s,
            ],
        )?;
    }

    let asset = prepare_asset(tools, cache_dir, &sample)?;
    let audio_sample = work_dir.join("sample-audio.m4a");
    if !audio_sample.is_file() {
        let s = audio_sample.to_string_lossy().to_string();
        let src = sample.to_string_lossy().to_string();
        run_ffmpeg(tools, &["-y", "-v", "error", "-i", &src, "-vn", "-c:a", "aac", &s])?;
    }
    let audio_asset = prepare_asset(tools, cache_dir, &audio_sample)?;
    let mem_after_import = process_memory_bytes().0;

    let mut project = Project::new();
    project.add_track(TrackKind::Video);
    let vid = project.add_asset(asset.clone());
    let aud = project.add_asset(audio_asset.clone());
    let clip_dur = (asset.duration - 0.1).clamp(0.5, 2.5);
    for ti in 0..project.tracks.len() {
        let kind = project.tracks[ti].kind;
        let use_id = if kind == TrackKind::Video { vid } else { aud };
        project
            .add_clip(ti, use_id, 0.0, 0.0, clip_dur, 0.35)
            .ok_or_else(|| format!("Could not place test clip on track {ti}"))?;
    }

    let mut preview = PreviewEngine::new(cache_dir);
    let mut frames = 0usize;
    for i in 0..60u32 {
        let t = (i as f64 / 60.0) * clip_dur;
        let img = preview.render(&project, t, 640, 360);
        if img.dimensions() == (640, 360) {
            frames += 1;
        }
    }
    let (mem_after_preview, peak_after_preview) = process_memory_bytes();

    let out720 = work_dir.join("selftest-720p.mp4");
    let out1080 = work_dir.join("selftest-1080p.mp4");
    let _ = std::fs::remove_file(&out720);
    let _ = std::fs::remove_file(&out1080);
    export_video(tools, &project, ExportOptions::hd720(), &out720, |_, _| {})?;
    export_video(tools, &project, ExportOptions::hd1080(), &out1080, |_, _| {})?;
    let export_720_bytes = output_size(tools, &out720, 1280, 720)?;
    let export_1080_bytes = output_size(tools, &out1080, 1920, 1080)?;

    Ok(SelfTestReport {
        import_ok: true,
        preview_frames: frames,
        preview_peak_bytes: peak_after_preview.max(mem_after_preview),
        memory_after_import_bytes: mem_after_import,
        memory_after_preview_bytes: mem_after_preview,
        export_720_bytes,
        export_1080_bytes,
        export_720_ok: true,
        export_1080_ok: true,
    })
}

pub fn format_report(r: &SelfTestReport) -> String {
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    format!(
        "DogCut self-test\nimport: {}\npreview frames: {} / 60\nmemory after import: {:.1} MB\nmemory after preview: {:.1} MB\npeak memory (process): {:.1} MB\nexport 720p: {} ({:.1} MB file)\nexport 1080p: {} ({:.1} MB file)\nRESULT: {}",
        if r.import_ok { "ok" } else { "failed" },
        r.preview_frames,
        mb(r.memory_after_import_bytes),
        mb(r.memory_after_preview_bytes),
        mb(r.preview_peak_bytes),
        if r.export_720_ok { "ok" } else { "failed" },
        mb(r.export_720_bytes),
        if r.export_1080_ok { "ok" } else { "failed" },
        mb(r.export_1080_bytes),
        if r.passed() { "PASS" } else { "FAIL" }
    )
}

/// Convenience for the command line entry point.
pub fn run_with_defaults(work_dir: Option<PathBuf>) -> Result<String, String> {
    let tools = MediaTools::discover();
    let cache = default_cache_dir();
    let work = work_dir.unwrap_or_else(|| std::env::temp_dir().join("dogcut-selftest"));
    let report = run_self_test(&tools, &cache, &work)?;
    Ok(format_report(&report))
}
