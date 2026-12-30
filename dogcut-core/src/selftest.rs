use crate::audio::{find_sound_segments, AudioBank, PcmWav, TimelineAudio};
use crate::export::{export_video, ExportOptions};
use crate::media::{default_cache_dir, prepare_asset, preview_fps, proxy_audio_path, MediaTools};
use crate::model::{KeyMode, OverlayKind, Project, StickerShape, TrackKind, WatermarkMode};
use crate::preview::PreviewEngine;
use crate::process::{hidden_command, ConsoleGuard};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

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
    pub export_width: u32,
    pub export_height: u32,
    pub export_fps: f64,
    pub export_bitrate_mbps: f64,
    pub export_psnr_db: f64,
    pub export_ssim: f64,
    pub font_found: bool,
    pub proxy_height: u32,
    pub proxy_fps: f64,
    pub preview_psnr_db: f64,
    pub overlay_ok: bool,
    pub green_key_ok: bool,
    pub color_key_ok: bool,
    pub bg_remove_ok: bool,
    pub photo_ok: bool,
    pub watermark_ok: bool,
    pub silence_ok: bool,
    pub silence_before: f64,
    pub silence_after: f64,
    pub logo_ok: bool,
    pub empty_flow_ok: bool,
    pub text_styles_ok: bool,
    pub text_keyframes_ok: bool,
    pub anim_video_ok: bool,
    pub anim_text_ok: bool,
    pub anim_controls_ok: bool,
    pub video_tools_ok: bool,
    pub speed_tools_ok: bool,
    pub audio_tools_ok: bool,
    pub adjust_tools_ok: bool,
    pub library_ok: bool,
    pub content_stickers_ok: bool,
    pub content_effects_ok: bool,
    pub content_transitions_ok: bool,
    pub content_filters_ok: bool,
    pub content_captions_ok: bool,
    pub no_console_ok: bool,
    pub no_console_error: Option<String>,
    pub timings: Vec<(String, f64)>,
}

impl SelfTestReport {
    pub fn passed(&self) -> bool {
        self.import_ok
            && self.preview_frames == 60
            && self.export_720_ok
            && self.export_1080_ok
            && self.export_720_bytes > 10_000
            && self.export_1080_bytes > 10_000
            && self.export_width == 1920
            && self.export_height == 1080
            && (self.export_fps - 30.0).abs() < 0.2
            // The test source is a synthetic, very detailed pattern. A direct
            // FFmpeg H.264 CRF 16 encode of the same source measures about
            // 31.8 dB / 0.987 SSIM, so these limits check that our export is
            // as good as a normal high-quality encode of the source.
            && self.export_psnr_db >= 31.0
            && self.export_ssim >= 0.98
            && self.preview_psnr_db >= 28.0
            && self.proxy_height >= 720
            && self.overlay_ok
            && self.green_key_ok
            && self.color_key_ok
            && self.bg_remove_ok
            && self.photo_ok
            && self.watermark_ok
            && self.silence_ok
            && self.logo_ok
            && self.empty_flow_ok
            && self.text_styles_ok
            && self.text_keyframes_ok
            && self.anim_video_ok
            && self.anim_text_ok
            && self.anim_controls_ok
            && self.video_tools_ok
            && self.speed_tools_ok
            && self.audio_tools_ok
            && self.adjust_tools_ok
            && self.library_ok
            && self.content_stickers_ok
            && self.content_effects_ok
            && self.content_transitions_ok
            && self.content_filters_ok
            && self.content_captions_ok
            && self.no_console_ok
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
    let output = hidden_command(&tools.ffmpeg)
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

fn probe_video(tools: &MediaTools, path: &Path) -> Result<(u32, u32, f64), String> {
    let output = hidden_command(&tools.ffprobe)
        .args([
            "-v", "error", "-select_streams", "v:0",
            "-show_entries", "stream=width,height,avg_frame_rate",
            "-of", "csv=p=0",
        ])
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
    let rate = parts.get(2).copied().unwrap_or("0/1");
    let fps = if let Some((a, b)) = rate.split_once('/') {
        let a: f64 = a.parse().unwrap_or(0.0);
        let b: f64 = b.parse().unwrap_or(1.0);
        if b > 0.0 { a / b } else { 0.0 }
    } else {
        rate.parse().unwrap_or(0.0)
    };
    Ok((w, h, fps))
}

fn output_size(tools: &MediaTools, path: &Path, want_w: u32, want_h: u32) -> Result<u64, String> {
    let (w, h, _fps) = probe_video(tools, path)?;
    if w != want_w || h != want_h {
        return Err(format!("Expected {want_w}x{want_h}, got {w}x{h}."));
    }
    std::fs::metadata(path).map(|m| m.len()).map_err(|e| e.to_string())
}

/// PSNR and SSIM of `exported` compared with `reference` (the source clip).
fn quality_metrics(tools: &MediaTools, exported: &Path, reference: &Path) -> Result<(f64, f64), String> {
    let run = |filter: &str| -> Result<String, String> {
        let output = hidden_command(&tools.ffmpeg)
            .args(["-hide_banner", "-i"])
            .arg(exported)
            .arg("-i")
            .arg(reference)
            .args(["-lavfi", filter, "-f", "null", "-"])
            .output()
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&output.stderr).to_string())
    };
    let psnr_text = run("[0:v][1:v]psnr")?;
    let psnr = parse_psnr(&psnr_text).ok_or_else(|| format!("Could not read PSNR. {}", psnr_text.lines().rev().take(3).collect::<Vec<_>>().join(" ")))?;
    let ssim_text = run("[0:v][1:v]ssim")?;
    let ssim = parse_ssim(&ssim_text).ok_or_else(|| format!("Could not read SSIM. {}", ssim_text.lines().rev().take(3).collect::<Vec<_>>().join(" ")))?;
    Ok((psnr, ssim))
}

fn parse_psnr(text: &str) -> Option<f64> {
    let idx = text.rfind("average:")?;
    let rest = &text[idx + 8..];
    let token = rest.split_whitespace().next()?.trim_end_matches(',');
    if token.eq_ignore_ascii_case("inf") {
        return Some(100.0);
    }
    token.parse().ok()
}

fn parse_ssim(text: &str) -> Option<f64> {
    let idx = text.rfind("All:")?;
    let rest = &text[idx + 4..];
    let token = rest.split_whitespace().next()?;
    token.parse().ok()
}

fn mean_squared_error(a: &image::RgbaImage, b: &image::RgbaImage) -> f64 {
    let (w, h) = a.dimensions();
    let ar = a.as_raw();
    let br = b.as_raw();
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for i in 0..(w * h) as usize {
        let o = i * 4;
        for c in 0..3 {
            let d = ar[o + c] as f64 - br[o + c] as f64;
            sum += d * d;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

fn psnr_from_mse(mse: f64) -> f64 {
    if mse <= 1e-9 {
        100.0
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

/// Make (or reuse) a 1080p 30 fps test clip and its audio copy. Shared by the
/// self-test and the UI timing benchmark.
pub fn ensure_sample(tools: &MediaTools, cache_dir: &Path, work_dir: &Path) -> Result<(crate::model::Asset, crate::model::Asset), String> {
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
                "-t", "3", "-c:v", "libx264", "-preset", "veryfast", "-crf", "14", "-pix_fmt", "yuv420p",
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
    Ok((asset, audio_asset))
}

/// Make a short 640x360 clip with a solid background and a solid square
/// subject. Used to test the removal tools without any outside files.
fn make_sprite_clip(
    tools: &MediaTools,
    work_dir: &Path,
    name: &str,
    bg: &str,
    fg: &str,
) -> Result<PathBuf, String> {
    let out = work_dir.join(name);
    if !out.is_file() {
        let bg_src = format!("color=c={bg}:s=640x360:r=30:d=0.8");
        let fg_src = format!("color=c={fg}:s=160x160:r=30:d=0.8");
        let out_s = out.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error", "-f", "lavfi", "-i", &bg_src,
                "-f", "lavfi", "-i", &fg_src, "-filter_complex",
                "[0:v][1:v]overlay=240:100[v]", "-map", "[v]", "-c:v", "libx264", "-preset", "veryfast",
                "-crf", "14", "-pix_fmt", "yuv420p", "-an", &out_s,
            ],
        )?;
    }
    Ok(out)
}

fn make_watermark_clip(tools: &MediaTools, work_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let out = work_dir.join(name);
    if !out.is_file() {
        let out_s = out.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error", "-f", "lavfi", "-i",
                "color=c=0x606060:s=640x360:r=30:d=0.8", "-f", "lavfi", "-i",
                "color=c=white:s=80x40:r=30:d=0.8", "-filter_complex",
                "[0:v][1:v]overlay=530:20[v]", "-map", "[v]", "-c:v", "libx264", "-preset", "veryfast",
                "-crf", "14", "-pix_fmt", "yuv420p", "-an", &out_s,
            ],
        )?;
    }
    Ok(out)
}

fn export_sample_pixel(
    tools: &MediaTools,
    video: &Path,
    work_dir: &Path,
    tag: &str,
    x: u32,
    y: u32,
) -> Result<[u8; 3], String> {
    export_sample_pixel_at(tools, video, work_dir, tag, 0.2, x, y)
}

fn export_sample_pixel_at(
    tools: &MediaTools,
    video: &Path,
    work_dir: &Path,
    tag: &str,
    at: f64,
    x: u32,
    y: u32,
) -> Result<[u8; 3], String> {
    let png = work_dir.join(format!("sample-{tag}.png"));
    let _ = std::fs::remove_file(&png);
    let at_s = format!("{at:.2}");
    run_ffmpeg(
        tools,
        &[
            "-y", "-v", "error", "-ss", &at_s, "-i", &video.to_string_lossy(),
            "-frames:v", "1", &png.to_string_lossy(),
        ],
    )?;
    let img = image::open(&png).map_err(|e| format!("Could not read sample frame: {e}"))?.to_rgba8();
    let _ = std::fs::remove_file(&png);
    let p = img.get_pixel(x.min(img.width() - 1), y.min(img.height() - 1));
    Ok([p[0], p[1], p[2]])
}

fn removal_project(asset: &crate::model::Asset, dur: f64) -> (Project, u64) {
    let mut p = Project::new();
    p.width = asset.width.max(2);
    p.height = asset.height.max(2);
    p.fps = 30;
    let aid = p.add_asset(asset.clone());
    let cid = p.add_clip(0, aid, 0.0, 0.0, dur.min(asset.duration), 0.0).expect("place removal clip");
    (p, cid)
}

fn test_removal_tools(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<(bool, bool, bool, bool), String> {
    let opts = ExportOptions::source(640, 360, 30);
    // 1. Green screen (chroma key).
    let green = make_sprite_clip(tools, work_dir, "sample-green.mp4", "0x00B140", "0xE6C8B0")?;
    let g_asset = prepare_asset(tools, cache_dir, &green)?;
    let (mut gp, gcid) = removal_project(&g_asset, 0.8);
    if let Some(c) = gp.clip_mut(gcid) {
        c.key_mode = KeyMode::Chroma;
        c.key_color = [0, 177, 64];
        c.key_tolerance = 0.35;
        c.key_feather = 0.15;
        c.key_spill = 0.6;
    }
    let out_green = work_dir.join("selftest-green.mp4");
    let _ = std::fs::remove_file(&out_green);
    export_video(tools, &gp, opts, &out_green, |_, _| {})
        .map_err(|e| format!("Green screen export failed: {e}"))?;
    let (gw, gh, _) = probe_video(tools, &out_green)?;
    if gw != 640 || gh != 360 {
        return Err(format!("Green screen export size is {gw}x{gh}."));
    }
    let corner = export_sample_pixel(tools, &out_green, work_dir, "green-corner", 10, 10)?;
    let center = export_sample_pixel(tools, &out_green, work_dir, "green-center", 320, 180)?;
    let green_key_ok = corner[0] < 70 && corner[1] < 70 && corner[2] < 70 && center[0] > 150;
    if !green_key_ok {
        return Err(format!("Green screen pixels wrong: corner {corner:?}, center {center:?}"));
    }

    // 2. Solid colour key (works on photos too, same keyer).
    let solid = make_sprite_clip(tools, work_dir, "sample-solid.mp4", "0x2D4EB4", "0xE0C0A0")?;
    let s_asset = prepare_asset(tools, cache_dir, &solid)?;
    let (mut sp, scid) = removal_project(&s_asset, 0.8);
    if let Some(c) = sp.clip_mut(scid) {
        c.key_mode = KeyMode::Color;
        c.key_color = [45, 78, 180];
        c.key_tolerance = 0.35;
        c.key_feather = 0.1;
        c.key_spill = 0.0;
    }
    let out_solid = work_dir.join("selftest-solid.mp4");
    let _ = std::fs::remove_file(&out_solid);
    export_video(tools, &sp, opts, &out_solid, |_, _| {})
        .map_err(|e| format!("Solid colour export failed: {e}"))?;
    let corner = export_sample_pixel(tools, &out_solid, work_dir, "solid-corner", 10, 10)?;
    let center = export_sample_pixel(tools, &out_solid, work_dir, "solid-center", 320, 180)?;
    let color_key_ok = corner[0] < 70 && corner[1] < 70 && corner[2] < 70 && center[0] > 140;
    if !color_key_ok {
        return Err(format!("Solid colour pixels wrong: corner {corner:?}, center {center:?}"));
    }

    // 3. Background remover (edge-colour cutout).
    let plain = make_sprite_clip(tools, work_dir, "sample-plain.mp4", "0x3A3A3A", "0xD8A8A8")?;
    let p_asset = prepare_asset(tools, cache_dir, &plain)?;
    let (mut pp, pcid) = removal_project(&p_asset, 0.8);
    if let Some(c) = pp.clip_mut(pcid) {
        c.key_mode = KeyMode::Background;
        c.key_tolerance = 0.1;
        c.key_feather = 0.2;
    }
    let out_bg = work_dir.join("selftest-bgremove.mp4");
    let _ = std::fs::remove_file(&out_bg);
    export_video(tools, &pp, opts, &out_bg, |_, _| {})
        .map_err(|e| format!("Background remover export failed: {e}"))?;
    let corner = export_sample_pixel(tools, &out_bg, work_dir, "bg-corner", 10, 10)?;
    let center = export_sample_pixel(tools, &out_bg, work_dir, "bg-center", 320, 180)?;
    let bg_remove_ok = corner[0] < 70 && corner[1] < 70 && corner[2] < 70 && center[0] > 140;
    if !bg_remove_ok {
        return Err(format!("Background remover pixels wrong: corner {corner:?}, center {center:?}"));
    }
    // 4. Photo import: a PNG photo becomes a still clip and the same colour
    // keyer removes its solid background in the exported MP4.
    let photo = work_dir.join("sample-photo.png");
    if !photo.is_file() {
        let out_s = photo.to_string_lossy().to_string();
        let bg_src = "color=c=0x2D4EB4:s=640x360:d=0.1";
        let fg_src = "color=c=0xE0C0A0:s=160x160:d=0.1";
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error", "-f", "lavfi", "-i", bg_src, "-f", "lavfi", "-i", fg_src,
                "-filter_complex", "[0:v][1:v]overlay=240:100[v]", "-map", "[v]", "-frames:v", "1",
                &out_s,
            ],
        )?;
    }
    let ph_asset = prepare_asset(tools, cache_dir, &photo)?;
    if !ph_asset.is_image || ph_asset.kind != TrackKind::Video {
        return Err("Photo import did not make a still image clip.".into());
    }
    let (mut php, phcid) = removal_project(&ph_asset, 0.8);
    if let Some(c) = php.clip_mut(phcid) {
        c.key_mode = KeyMode::Color;
        c.key_color = [45, 78, 180];
        c.key_tolerance = 0.35;
        c.key_feather = 0.1;
        c.key_spill = 0.0;
    }
    let out_photo = work_dir.join("selftest-photo.mp4");
    let _ = std::fs::remove_file(&out_photo);
    export_video(tools, &php, opts, &out_photo, |_, _| {})
        .map_err(|e| format!("Photo colour removal export failed: {e}"))?;
    let corner = export_sample_pixel(tools, &out_photo, work_dir, "photo-corner", 10, 10)?;
    let center = export_sample_pixel(tools, &out_photo, work_dir, "photo-center", 320, 180)?;
    let photo_ok = corner[0] < 70 && corner[1] < 70 && corner[2] < 70 && center[0] > 140;
    if !photo_ok {
        return Err(format!("Photo colour removal pixels wrong: corner {corner:?}, center {center:?}"));
    }
    Ok((green_key_ok, color_key_ok, bg_remove_ok, photo_ok))
}

fn test_watermark_exports(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<bool, String> {
    let wm = make_watermark_clip(tools, work_dir, "sample-watermark.mp4")?;
    let asset = prepare_asset(tools, cache_dir, &wm)?;
    let opts = ExportOptions::source(640, 360, 30);
    // Box around the white 80x40 patch at 530,20.
    let bx = [0.80, 0.03, 0.18, 0.16];
    for (label, mode, tag) in [
        ("delogo", WatermarkMode::Delogo, "wm-delogo"),
        ("blur fill", WatermarkMode::Blur, "wm-blur"),
        ("clone fill", WatermarkMode::Clone, "wm-clone"),
    ] {
        let (mut p, _) = removal_project(&asset, 0.8);
        p.watermark_enabled = true;
        p.watermark_mode = mode;
        p.watermark_box = bx;
        let out = work_dir.join(format!("selftest-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, &p, opts, &out, |_, _| {})
            .map_err(|e| format!("Watermark {label} export failed: {e}"))?;
        let (w, h, _) = probe_video(tools, &out)?;
        if w != 640 || h != 360 {
            return Err(format!("Watermark {label} export size is {w}x{h}."));
        }
        let px = export_sample_pixel(tools, &out, work_dir, tag, 570, 40)?;
        if px[0] > 215 || px[1] > 215 || px[2] > 215 {
            return Err(format!("Watermark {label} did not cover the white patch: pixel {px:?}"));
        }
    }
    Ok(true)
}

fn test_silence_tool(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<(bool, f64, f64), String> {
    let clip_path = work_dir.join("sample-silence.mp4");
    if !clip_path.is_file() {
        let s = clip_path.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error", "-f", "lavfi", "-i",
                "color=c=0x404040:s=640x360:r=30:d=2", "-f", "lavfi", "-i",
                "sine=frequency=440:sample_rate=48000:duration=0.6", "-f", "lavfi", "-i",
                "anullsrc=r=48000:cl=mono:d=0.8", "-f", "lavfi", "-i",
                "sine=frequency=440:sample_rate=48000:duration=0.6", "-filter_complex",
                "[1:a][2:a][3:a]concat=n=3:v=0:a=1[a]", "-map", "0:v", "-map", "[a]",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p",
                "-c:a", "aac", "-shortest", &s,
            ],
        )?;
    }
    let asset = prepare_asset(tools, cache_dir, &clip_path)?;
    let (mut p, cid) = removal_project(&asset, 2.0);
    let before = p.total_duration();
    let wav = PcmWav::open(&proxy_audio_path(cache_dir, &asset))
        .map_err(|e| format!("Silence test could not read audio: {e}"))?;
    let clip = p.clip(cid).cloned().ok_or("Silence test clip missing")?;
    let segs = find_sound_segments(&wav, clip.in_point, clip.in_point + clip.source_span(), -40.0);
    if segs.len() < 2 {
        return Err(format!("Silence test found only {} loud part(s)", segs.len()));
    }
    let (removed_src, _removed_tl, first) = p
        .replace_with_sound_segments(cid, &segs)
        .ok_or("Silence test could not trim the clip")?;
    let _ = first;
    let _ = removed_src;
    let after = p.total_duration();
    if before - after < 0.4 || after > 1.8 {
        return Err(format!("Silence removal changed {before:.2}s to {after:.2}s"));
    }
    let out = work_dir.join("selftest-silence.mp4");
    let _ = std::fs::remove_file(&out);
    export_video(tools, &p, ExportOptions::source(640, 360, 30), &out, |_, _| {})
        .map_err(|e| format!("Silence-trimmed export failed: {e}"))?;
    let (w, h, _) = probe_video(tools, &out)?;
    if w != 640 || h != 360 {
        return Err(format!("Silence export size is {w}x{h}."));
    }
    Ok((true, before, after))
}

/// The dog logo must be a clean RGBA cutout: transparent rounded corners, a
/// soft alpha edge, and no near-white fringe next to transparent pixels, so
/// it sits cleanly on any background and at any size.
fn test_logo_cutout() -> Result<bool, String> {
    let img = image::load_from_memory(include_bytes!("../../assets/logo.png"))
        .map_err(|e| format!("Could not read the logo: {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w < 64 || h < 64 {
        return Err(format!("Logo is too small: {w}x{h}"));
    }
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        if img.get_pixel(x, y)[3] > 8 {
            return Err(format!("Logo corner ({x},{y}) is not transparent: alpha {}", img.get_pixel(x, y)[3]));
        }
    }
    if img.get_pixel(w / 2, h / 2)[3] < 250 {
        return Err("Logo centre is not opaque.".into());
    }
    let mut partial = 0usize;
    let mut fringe = 0usize;
    for y in 0..h {
        for x in 0..w {
            let p = *img.get_pixel(x, y);
            if p[3] > 0 && p[3] < 255 {
                partial += 1;
            }
            if p[3] > 40 && p[0] > 225 && p[1] > 225 && p[2] > 225 {
                // Near-white pixel close to a transparent area would show as a
                // white halo on a dark background.
                let mut near_clear = false;
                for dy in -4i32..=4 {
                    for dx in -4i32..=4 {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32
                            && img.get_pixel(nx as u32, ny as u32)[3] < 30
                        {
                            near_clear = true;
                        }
                    }
                }
                if near_clear {
                    fringe += 1;
                }
            }
        }
    }
    if partial < 200 {
        return Err(format!("Logo edge is not soft (only {partial} partial alpha pixels)."));
    }
    if fringe > 0 {
        return Err(format!("Logo has {fringe} white fringe pixels next to transparent pixels."));
    }
    Ok(true)
}

/// New empty project, then add a photo (on the overlay track) and music
/// (on the audio track) afterwards. Exports and checks a sample pixel.
fn test_empty_flow(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
    audio_asset: &crate::model::Asset,
) -> Result<bool, String> {
    let photo = work_dir.join("sample-photo.png");
    if !photo.is_file() {
        return Err("Photo sample for the empty project test is missing.".into());
    }
    let photo_asset = prepare_asset(tools, cache_dir, &photo)?;
    let mut p = Project::new();
    if !p.assets.is_empty() || p.total_duration() > 0.0 || p.tracks.iter().any(|t| !t.clips.is_empty()) {
        return Err("A new project is not empty.".into());
    }
    let photo_id = p.add_asset(photo_asset);
    let overlay_track = p
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == TrackKind::Video)
        .map(|(i, _)| i)
        .nth(1)
        .ok_or("No overlay video track in a new project.")?;
    p.add_clip(overlay_track, photo_id, 0.5, 0.0, 1.0, 1.0)
        .ok_or("Could not place the photo on the overlay track of an empty project.")?;
    let audio_id = p.add_asset(audio_asset.clone());
    let audio_track = p
        .tracks
        .iter()
        .position(|t| t.kind == TrackKind::Audio)
        .ok_or("No audio track in a new project.")?;
    p.add_clip(audio_track, audio_id, 0.0, 0.0, 1.0, 0.8)
        .ok_or("Could not place music on the audio track of an empty project.")?;
    if (p.total_duration() - 1.5).abs() > 0.01 {
        return Err(format!("Empty project timeline length is {:.2}s, expected 1.50s.", p.total_duration()));
    }
    let out = work_dir.join("selftest-empty-flow.mp4");
    let _ = std::fs::remove_file(&out);
    export_video(tools, &p, ExportOptions::source(640, 360, 30), &out, |_, _| {})
        .map_err(|e| format!("Empty project export failed: {e}"))?;
    let (w, h, _) = probe_video(tools, &out)?;
    if w != 640 || h != 360 {
        return Err(format!("Empty project export size is {w}x{h}."));
    }
    // Before the photo starts (0.2s) the frame is black; at 0.8s the photo
    // (light square subject on a blue background) is visible on the overlay.
    let corner_early = export_sample_pixel(tools, &out, work_dir, "empty-early", 10, 10)?;
    let center_late = export_sample_pixel_at(tools, &out, work_dir, "empty-late", 0.8, 320, 180)?;
    if corner_early[0] > 40 || corner_early[1] > 40 || corner_early[2] > 40 {
        return Err(format!("Empty project frame before the photo should be black, got {corner_early:?}"));
    }
    if center_late[0] < 140 {
        return Err(format!("Photo added after starting empty is not visible in the export: {center_late:?}"));
    }
    Ok(true)
}

fn frame_diff(a: &image::RgbaImage, b: &image::RgbaImage) -> f64 {
    if a.dimensions() != b.dimensions() {
        return 255.0;
    }
    let ar = a.as_raw();
    let br = b.as_raw();
    let pixels = (a.width() * a.height()) as f64;
    if pixels <= 0.0 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    for i in 0..(a.width() * a.height()) as usize {
        let o = i * 4;
        for c in 0..3 {
            sum += (ar[o + c] as f64 - br[o + c] as f64).abs();
        }
    }
    sum / (pixels * 3.0)
}

fn export_frame_image(
    tools: &MediaTools,
    video: &Path,
    work_dir: &Path,
    tag: &str,
    at: f64,
) -> Result<image::RgbaImage, String> {
    let png = work_dir.join(format!("frame-{tag}.png"));
    let _ = std::fs::remove_file(&png);
    let at_s = format!("{at:.2}");
    run_ffmpeg(
        tools,
        &[
            "-y", "-v", "error", "-ss", &at_s, "-i", &video.to_string_lossy(),
            "-frames:v", "1", &png.to_string_lossy(),
        ],
    )?;
    let img = image::open(&png).map_err(|e| format!("Could not read {tag} frame: {e}"))?.to_rgba8();
    let _ = std::fs::remove_file(&png);
    Ok(img)
}

// ---------------------------------------------------------------------------
// 0.3.3 content panel checks: every sticker, effect, transition, filter and
// caption style must change the real preview and the real exported frames.
// ---------------------------------------------------------------------------

/// A project with `n` back-to-back clips of the same asset on video track 0.
fn chain_project(
    asset: &crate::model::Asset,
    n: usize,
    clip_dur: f64,
    w: u32,
    h: u32,
    fps: u32,
) -> Result<Project, String> {
    let mut p = Project::new();
    p.width = w;
    p.height = h;
    p.fps = fps;
    let aid = p.add_asset(asset.clone());
    for i in 0..n {
        p.add_clip(0, aid, i as f64 * clip_dur, 0.0, clip_dur, 0.0)
            .ok_or_else(|| format!("Could not place content-panel clip {i}"))?;
    }
    Ok(p)
}

/// Mean pixel difference between two preview frames rendered at the same time.
fn preview_diff(preview: &mut PreviewEngine, with: &Project, without: &Project, at: f64, w: u32, h: u32) -> f64 {
    let a = preview.render(with, at, w, h);
    let b = preview.render(without, at, w, h);
    frame_diff(&a, &b)
}

fn test_content_panels_checks(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<(bool, bool, bool, bool, bool), String> {
    use crate::model::OverlayKind as OK;
    const W: u32 = 320;
    const H: u32 = 180;
    const FPS: u32 = 20;
    let opts = ExportOptions { width: W, height: H, fps: FPS, crf: 20, speed: 1, encoder: crate::export::HwEncoder::Auto, bitrate_mbps: 0.0 };

    // Two tiny synthetic clips: a moving colour pattern and a solid blue one.
    let a_clip = work_dir.join("sample-content-a.mp4");
    if !a_clip.is_file() {
        let s = a_clip.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=20", "-t", "1.4",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "14", "-pix_fmt", "yuv420p", "-an", &s,
            ],
        )?;
    }
    let b_clip = work_dir.join("sample-content-b.mp4");
    if !b_clip.is_file() {
        let s = b_clip.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error", "-f", "lavfi", "-i", "color=c=0x2060e0:s=320x180:r=20", "-t", "1.4",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "14", "-pix_fmt", "yuv420p", "-an", &s,
            ],
        )?;
    }
    let a_asset = prepare_asset(tools, cache_dir, &a_clip)?;
    let b_asset = prepare_asset(tools, cache_dir, &b_clip)?;
    let mut preview = PreviewEngine::new(cache_dir);

    let export = |tag: &str, p: &Project| -> Result<PathBuf, String> {
        let out = work_dir.join(format!("selftest-content-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, p, opts, &out, |_, _| {})
            .map_err(|e| format!("Content panel export '{tag}' failed: {e}"))?;
        Ok(out)
    };

    // ================= EFFECTS (72) AND FILTERS (30) =================
    let n_fx = crate::effects::EFFECTS.len().max(crate::filters::LOOKS.len());
    let clip_dur = 0.5;
    let base = chain_project(&a_asset, n_fx, clip_dur, W, H, FPS)?;
    let base_out = export("fx-base", &base)?;
    let idx: Vec<usize> = (0..n_fx).map(|i| ((i as f64 * clip_dur + 0.30) * FPS as f64).round() as usize).collect();
    let base_frames = decode_sample_frames(tools, &base_out, W, H, &idx)?;

    let mut fx_proj = base.clone();
    for (i, e) in crate::effects::EFFECTS.iter().enumerate() {
        let cid = fx_proj.tracks[0].clips[i].id;
        if let Some(c) = fx_proj.clip_mut(cid) {
            c.effect_id = e.id;
            c.effect_intensity = 1.0;
            c.effect_speed = 1.0;
        }
    }
    let fx_out = export("fx", &fx_proj)?;
    let fx_frames = decode_sample_frames(tools, &fx_out, W, H, &idx)?;
    for (i, e) in crate::effects::EFFECTS.iter().enumerate() {
        let d = raw_frame_diff(&fx_frames[i], &base_frames[i]);
        if d < 0.25 {
            return Err(format!("Effect '{}' did not change the exported frame (diff {d:.3}).", e.name));
        }
        let at = i as f64 * clip_dur + 0.30;
        let pd = preview_diff(&mut preview, &fx_proj, &base, at, W, H);
        if pd < 0.15 {
            return Err(format!("Effect '{}' did not change the preview frame (diff {pd:.3}).", e.name));
        }
    }
    let effects_ok = true;

    let mut fl_proj = base.clone();
    for (i, l) in crate::filters::LOOKS.iter().enumerate() {
        let cid = fl_proj.tracks[0].clips[i].id;
        if let Some(c) = fl_proj.clip_mut(cid) {
            c.filter_id = l.id;
            c.filter_strength = 1.0;
        }
    }
    let fl_out = export("filters", &fl_proj)?;
    let fl_frames = decode_sample_frames(tools, &fl_out, W, H, &idx[..crate::filters::LOOKS.len()])?;
    for (i, l) in crate::filters::LOOKS.iter().enumerate() {
        let d = raw_frame_diff(&fl_frames[i], &base_frames[i]);
        if d < 0.25 {
            return Err(format!("Filter '{}' did not change the exported frame (diff {d:.3}).", l.name));
        }
        let at = i as f64 * clip_dur + 0.30;
        let pd = preview_diff(&mut preview, &fl_proj, &base, at, W, H);
        if pd < 0.15 {
            return Err(format!("Filter '{}' did not change the preview frame (diff {pd:.3}).", l.name));
        }
    }
    let filters_ok = true;

    // ================= TRANSITIONS (58) ON JOINS =================
    let t_dur = 0.5;
    let tr_len = 0.4;
    let n_tr = crate::transitions::TRANSITIONS.len();
    let mut tr_base = Project::new();
    tr_base.width = W;
    tr_base.height = H;
    tr_base.fps = FPS;
    let aid_a = tr_base.add_asset(a_asset.clone());
    let aid_b = tr_base.add_asset(b_asset.clone());
    for k in 0..=n_tr {
        tr_base
            .add_clip(0, if k % 2 == 0 { aid_a } else { aid_b }, k as f64 * t_dur, 0.0, t_dur, 0.0)
            .ok_or_else(|| format!("Could not place transition clip {k}"))?;
    }
    let mut tr_proj = tr_base.clone();
    for (i, t) in crate::transitions::TRANSITIONS.iter().enumerate() {
        let k = i + 1;
        let cid = tr_proj.tracks[0].clips[k].id;
        if let Some(c) = tr_proj.clip_mut(cid) {
            c.transition_in = t.id;
            c.transition_dur = tr_len;
        }
    }
    let tr_base_out = export("trans-base", &tr_base)?;
    let tr_out = export("trans", &tr_proj)?;
    let join_idx: Vec<usize> = (1..=n_tr).map(|k| ((k as f64 * t_dur) * FPS as f64).round() as usize).collect();
    let tr_base_frames = decode_sample_frames(tools, &tr_base_out, W, H, &join_idx)?;
    let tr_frames = decode_sample_frames(tools, &tr_out, W, H, &join_idx)?;
    for (i, t) in crate::transitions::TRANSITIONS.iter().enumerate() {
        let d = raw_frame_diff(&tr_frames[i], &tr_base_frames[i]);
        if d < 0.5 {
            return Err(format!("Transition '{}' did not render on the join in the exported MP4 (diff {d:.3}).", t.name));
        }
        let at = (i + 1) as f64 * t_dur;
        let pd = preview_diff(&mut preview, &tr_proj, &tr_base, at, W, H);
        if pd < 0.3 {
            return Err(format!("Transition '{}' did not render on the join in the preview (diff {pd:.3}).", t.name));
        }
    }
    let transitions_ok = true;

    // ================= STICKERS (128) =================
    let s_dur = 0.4;
    let n_s = crate::stickers::STICKERS.len();
    let st_base = chain_project(&a_asset, n_s, s_dur, W, H, FPS)?;
    let mut st_proj = st_base.clone();
    for (k, s) in crate::stickers::STICKERS.iter().enumerate() {
        let oid = st_proj.add_overlay(OK::Sticker, "", StickerShape::Circle, k as f64 * s_dur, s_dur, 0.5, 0.5, 0.5);
        if let Some(o) = st_proj.overlay_mut(oid) {
            o.sticker = s.id;
            o.tint = [255, 255, 255];
            o.tint_amount = 0.0;
        }
    }
    let st_base_out = export("st-base", &st_base)?;
    let st_out = export("st", &st_proj)?;
    let st_idx: Vec<usize> = (0..n_s).map(|k| ((k as f64 * s_dur + 0.2) * FPS as f64).round() as usize).collect();
    let st_base_frames = decode_sample_frames(tools, &st_base_out, W, H, &st_idx)?;
    let st_frames = decode_sample_frames(tools, &st_out, W, H, &st_idx)?;
    for (k, s) in crate::stickers::STICKERS.iter().enumerate() {
        let d = raw_frame_diff(&st_frames[k], &st_base_frames[k]);
        if d < 0.25 {
            return Err(format!("Sticker '{}' did not change the exported frame (diff {d:.3}).", s.name));
        }
        let at = k as f64 * s_dur + 0.2;
        let pd = preview_diff(&mut preview, &st_proj, &st_base, at, W, H);
        if pd < 0.15 {
            return Err(format!("Sticker '{}' did not change the preview frame (diff {pd:.3}).", s.name));
        }
    }
    let stickers_ok = true;

    // ================= CAPTIONS (8 TEMPLATES) =================
    let c_dur = 0.8;
    let n_c = crate::captions::TEMPLATES.len();
    let cap_base = chain_project(&a_asset, n_c, c_dur, W, H, FPS)?;
    let mut cap_proj = cap_base.clone();
    for (k, t) in crate::captions::TEMPLATES.iter().enumerate() {
        let oid = cap_proj.add_overlay(OK::Caption, "Hello DogCut", StickerShape::Circle, k as f64 * c_dur, c_dur, 0.5, 0.85, 0.055);
        if let Some(o) = cap_proj.overlay_mut(oid) {
            crate::captions::apply_template(o, t.id);
        }
    }
    let cap_base_out = export("cap-base", &cap_base)?;
    let cap_out = export("cap", &cap_proj)?;
    let cap_idx: Vec<usize> = (0..n_c).map(|k| ((k as f64 * c_dur + 0.4) * FPS as f64).round() as usize).collect();
    let cap_base_frames = decode_sample_frames(tools, &cap_base_out, W, H, &cap_idx)?;
    let cap_frames = decode_sample_frames(tools, &cap_out, W, H, &cap_idx)?;
    for (k, t) in crate::captions::TEMPLATES.iter().enumerate() {
        let d = raw_frame_diff(&cap_frames[k], &cap_base_frames[k]);
        if d < 0.2 {
            return Err(format!("Caption template '{}' did not appear in the exported MP4 (diff {d:.3}).", t.name));
        }
        let at = k as f64 * c_dur + 0.4;
        let pd = preview_diff(&mut preview, &cap_proj, &cap_base, at, W, H);
        if pd < 0.12 {
            return Err(format!("Caption template '{}' did not appear in the preview (diff {pd:.3}).", t.name));
        }
    }
    // One or two lines changes the rendered caption.
    let mut one = cap_base.clone();
    let oid = one.add_overlay(OK::Caption, "Hello DogCut friends", StickerShape::Circle, 0.0, 0.8, 0.5, 0.5, 0.09);
    let mut two = one.clone();
    if let Some(o) = one.overlay_mut(oid) {
        o.caption_two_lines = false;
    }
    if let Some(o) = two.overlay_mut(oid) {
        o.caption_two_lines = true;
    }
    let pd = preview_diff(&mut preview, &two, &one, 0.4, W, H);
    if pd < 0.1 {
        return Err(format!("Two-line caption did not change the frame (diff {pd:.3})."));
    }
    let captions_ok = true;

    Ok((stickers_ok, effects_ok, transitions_ok, filters_ok, captions_ok))
}

/// 0.3.0: text style presets, bubble presets and text effects must change the
/// exported pixels, and keyframe animation must change the output over time.
fn test_text_export_checks(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<(bool, bool), String> {
    let plain_clip = work_dir.join("sample-plain.mp4");
    if !plain_clip.is_file() {
        return Err("Plain sample clip is missing for the text export test.".into());
    }
    let asset = prepare_asset(tools, cache_dir, &plain_clip)?;
    let make = || {
        let (mut p, _) = removal_project(&asset, 0.8);
        p.width = 640;
        p.height = 360;
        p.fps = 30;
        let oid = p.add_overlay(OverlayKind::Text, "DogCut", StickerShape::Circle, 0.0, 0.8, 0.5, 0.5, 0.14);
        (p, oid)
    };
    let render = |tag: &str, p: &Project, at: f64| -> Result<image::RgbaImage, String> {
        let out = work_dir.join(format!("selftest-text-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, p, ExportOptions::source(640, 360, 30), &out, |_, _| {})
            .map_err(|e| format!("Text export '{tag}' failed: {e}"))?;
        export_frame_image(tools, &out, work_dir, tag, at)
    };

    let (plain, oid) = make();
    let base = render("plain", &plain, 0.35)?;

    let mut style_p = plain.clone();
    crate::art::apply_style_preset(style_p.overlay_mut(oid).unwrap(), 4);
    let mut bubble_p = plain.clone();
    crate::art::apply_bubble_preset(bubble_p.overlay_mut(oid).unwrap(), 4);
    let mut neon_p = plain.clone();
    crate::art::apply_effect_preset(neon_p.overlay_mut(oid).unwrap(), 1);
    let mut rainbow_p = plain.clone();
    crate::art::apply_effect_preset(rainbow_p.overlay_mut(oid).unwrap(), 15);
    for (tag, p) in [("style", &style_p), ("bubble", &bubble_p), ("neon", &neon_p), ("rainbow", &rainbow_p)] {
        let img = render(tag, p, 0.35)?;
        let d = frame_diff(&base, &img);
        if d < 0.1 {
            return Err(format!("Text {tag} did not change the exported pixels (diff {d:.3})."));
        }
    }

    // Keyframes: move the text from the left to the right between 0.0s and 0.7s.
    let mut kp = plain.clone();
    {
        let ov = kp.overlay_mut(oid).unwrap();
        ov.keyframes.push(crate::model::TextKeyframe {
            id: 1,
            time: 0.0,
            scale: 1.0,
            x: 0.18,
            y: 0.5,
            rotation: 0.0,
            opacity: 1.0,
        });
        ov.keyframes.push(crate::model::TextKeyframe {
            id: 2,
            time: 0.7,
            scale: 1.0,
            x: 0.82,
            y: 0.5,
            rotation: 0.0,
            opacity: 1.0,
        });
    }
    let early = render("kf-early", &kp, 0.08)?;
    let late = render("kf-late", &kp, 0.60)?;
    let d = frame_diff(&early, &late);
    if d < 1.0 {
        return Err(format!("Keyframe animation did not change the exported frames (diff {d:.3})."));
    }
    Ok((true, true))
}


// ---------------------------------------------------------------------------
// 0.3.1 animation checks: every preset must change the exported frames.
// ---------------------------------------------------------------------------

/// Decode selected frame indices from an MP4 as raw RGB24 (one ffmpeg pipe).
fn decode_sample_frames(
    tools: &MediaTools,
    video: &Path,
    w: u32,
    h: u32,
    frames: &[usize],
) -> Result<Vec<Vec<u8>>, String> {
    let mut child = hidden_command(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-i",
            &video.to_string_lossy(),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start frame decoder: {e}"))?;
    let mut out = child.stdout.take().ok_or("No decoder pipe")?;
    let fs = (w * h * 3) as usize;
    let mut buf = vec![0u8; fs];
    let maxf = frames.iter().copied().max().unwrap_or(0);
    let mut got: Vec<Vec<u8>> = Vec::new();
    for fi in 0..=maxf {
        if out.read_exact(&mut buf).is_err() {
            break;
        }
        if frames.contains(&fi) {
            got.push(buf.clone());
        }
    }
    drop(out);
    let _ = child.wait();
    if got.len() != frames.len() {
        return Err(format!(
            "Could only decode {} of {} sample frames from {}.",
            got.len(),
            frames.len(),
            video.display()
        ));
    }
    Ok(got)
}

fn raw_frame_diff(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 255.0;
    }
    let sum: f64 = a
        .iter()
        .zip(b.iter())
        .map(|(x, y)| (*x as i32 - *y as i32).abs() as f64)
        .sum();
    sum / a.len() as f64
}

/// Centroid X and bright pixel count of one RGB24 frame (white text on black).
fn frame_centroid(frame: &[u8], w: u32) -> (f64, usize) {
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for (i, px) in frame.as_chunks::<3>().0.iter().enumerate() {
        if px[0].max(px[1]).max(px[2]) > 50 {
            sum += (i as u32 % w) as f64;
            count += 1;
        }
    }
    if count == 0 {
        (0.0, 0)
    } else {
        (sum / count as f64, count)
    }
}

fn test_animation_export_checks(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<(bool, bool, bool), String> {
    use crate::anim;
    const W: u32 = 640;
    const H: u32 = 360;
    const FPS: u32 = 30;
    const SLOT: f64 = 0.5;
    const SLOT_FRAMES: usize = 15;
    const N: usize = 24;
    let plain_clip = work_dir.join("sample-plain.mp4");
    if !plain_clip.is_file() {
        return Err("Plain sample clip is missing for the animation test.".into());
    }
    let asset = prepare_asset(tools, cache_dir, &plain_clip)?;
    let opts = ExportOptions::source(W, H, FPS);
    // Three sample frames per 0.5 s slot: start, middle, end.
    let mut sample_frames: Vec<usize> = Vec::new();
    for i in 0..N {
        for off in [3usize, 7, 12] {
            sample_frames.push(i * SLOT_FRAMES + off);
        }
    }

    let export_raw = |tag: &str, p: &Project| -> Result<Vec<Vec<u8>>, String> {
        let out = work_dir.join(format!("selftest-anim-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, p, opts, &out, |_, _| {})
            .map_err(|e| format!("Animation export '{tag}' failed: {e}"))?;
        let res = decode_sample_frames(tools, &out, W, H, &sample_frames)
            .map_err(|e| format!("Animation export '{tag}': {e}"))?;
        let _ = std::fs::remove_file(&out);
        Ok(res)
    };

    // ---- Video clip presets: 24 sequential 0.5 s clips per sub-tab. ----
    let video_project = |kind: Option<(u8, u32)>| -> Project {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        p.add_track(TrackKind::Video);
        let aid = p.add_asset(asset.clone());
        for i in 0..N {
            if let Some(cid) = p.add_clip(0, aid, i as f64 * SLOT, 0.0, SLOT, 1.0) {
                if let Some(c) = p.clip_mut(cid) {
                    c.fade_in = 0.0;
                    c.fade_out = 0.0;
                    if let Some((sub, _id)) = kind {
                        let id = i as u32 + 1;
                        let _ = id;
                        match sub {
                            0 => {
                                c.anim_in = i as u32 + 1;
                                c.anim_dur_in = 0.6;
                                c.anim_ease_in = 0;
                            }
                            1 => {
                                c.anim_out = i as u32 + 1;
                                c.anim_dur_out = 0.6;
                                c.anim_ease_out = 0;
                            }
                            _ => {
                                c.anim_loop = i as u32 + 1;
                                c.anim_dur_loop = 2.0;
                            }
                        }
                    }
                }
            }
        }
        p
    };
    let video_base = export_raw("video-base", &video_project(None))?;
    for sub in 0..3u8 {
        let frames = export_raw(&format!("video-{sub}"), &video_project(Some((sub, 0))))?;
        let list = match sub {
            0 => anim::video_in(),
            1 => anim::video_out(),
            _ => anim::video_loop(),
        };
        for i in 0..N {
            let mut best = 0.0f64;
            for k in 0..3 {
                let idx = i * 3 + k;
                best = best.max(raw_frame_diff(&video_base[idx], &frames[idx]));
            }
            if best < 0.2 {
                return Err(format!(
                    "Video animation '{}' ({}) did not change the exported frames (diff {best:.3}).",
                    list[i].name,
                    ["In", "Out", "Loop"][sub as usize]
                ));
            }
        }
    }

    // ---- Text presets: 24 overlays, one per 0.5 s slot, per sub-tab. ----
    let text_project = |kind: Option<(u8, u32)>| -> Project {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        p.add_track(TrackKind::Video);
        let aid = p.add_asset(asset.clone());
        let _ = p.add_clip(0, aid, 0.0, 0.0, N as f64 * SLOT, 1.0);
        for i in 0..N {
            let oid = p.add_overlay(
                OverlayKind::Text,
                "DogCut",
                StickerShape::Circle,
                i as f64 * SLOT,
                SLOT,
                0.5,
                0.5,
                0.14,
            );
            if let Some(ov) = p.overlay_mut(oid) {
                if let Some((sub, id)) = kind {
                    let _ = id;
                    match sub {
                        0 => {
                            ov.anim_in = i as u32 + 1;
                            ov.anim_dur_in = 0.6;
                            ov.anim_ease_in = 0;
                        }
                        1 => {
                            ov.anim_out = i as u32 + 1;
                            ov.anim_dur_out = 0.6;
                            ov.anim_ease_out = 0;
                        }
                        _ => {
                            ov.anim_loop = i as u32 + 1;
                            ov.anim_dur_loop = 2.0;
                        }
                    }
                }
            }
        }
        p
    };
    let text_base = export_raw("text-base", &text_project(None))?;
    for sub in 0..3u8 {
        let frames = export_raw(&format!("text-{sub}"), &text_project(Some((sub, 0))))?;
        let list = match sub {
            0 => anim::text_in(),
            1 => anim::text_out(),
            _ => anim::text_loop(),
        };
        for i in 0..N {
            let mut best = 0.0f64;
            for k in 0..3 {
                let idx = i * 3 + k;
                best = best.max(raw_frame_diff(&text_base[idx], &frames[idx]));
            }
            if best < 0.02 {
                return Err(format!(
                    "Text animation '{}' ({}) did not change the exported frames (diff {best:.4}).",
                    list[i].name,
                    ["In", "Out", "Loop"][sub as usize]
                ));
            }
        }
    }

    // ---- Easing and duration must change the exported frames. ----
    let small_opts = ExportOptions::source(W, H, FPS);
    let decode_one = |tag: &str, p: &Project, frame: usize| -> Result<Vec<u8>, String> {
        let out = work_dir.join(format!("selftest-anim-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, p, small_opts, &out, |_, _| {})
            .map_err(|e| format!("Animation control export '{tag}' failed: {e}"))?;
        let mut f = decode_sample_frames(tools, &out, W, H, &[frame])?;
        let _ = std::fs::remove_file(&out);
        Ok(f.remove(0))
    };
    let video_ctrl = |anim_in: u32, dur: f32, ease: u8| -> Project {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        p.add_track(TrackKind::Video);
        let aid = p.add_asset(asset.clone());
        if let Some(cid) = p.add_clip(0, aid, 0.0, 0.0, 1.0, 1.0) {
            if let Some(c) = p.clip_mut(cid) {
                c.fade_in = 0.0;
                c.fade_out = 0.0;
                c.anim_in = anim_in;
                c.anim_dur_in = dur;
                c.anim_ease_in = ease;
            }
        }
        p
    };
    let v_lin = decode_one("v-lin", &video_ctrl(2, 0.8, 0), 4)?;
    let v_ein = decode_one("v-ein", &video_ctrl(2, 0.8, 1), 4)?;
    let v_eout = decode_one("v-eout", &video_ctrl(2, 0.8, 2), 4)?;
    let v_short = decode_one("v-short", &video_ctrl(2, 0.25, 0), 4)?;
    if raw_frame_diff(&v_lin, &v_ein) < 0.2 || raw_frame_diff(&v_lin, &v_eout) < 0.2 {
        return Err(format!(
            "Easing did not change the video export (linear vs ease in {:.3}, vs ease out {:.3}).",
            raw_frame_diff(&v_lin, &v_ein),
            raw_frame_diff(&v_lin, &v_eout)
        ));
    }
    if raw_frame_diff(&v_lin, &v_short) < 0.2 {
        return Err(format!(
            "Duration did not change the video export (0.8 s vs 0.25 s: {:.3}).",
            raw_frame_diff(&v_lin, &v_short)
        ));
    }

    let text_ctrl = |anim_in: u32, dur: f32, ease: u8, kf: bool| -> Project {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        p.add_track(TrackKind::Video);
        let aid = p.add_asset(asset.clone());
        let _ = p.add_clip(0, aid, 0.0, 0.0, 1.0, 1.0);
        let oid = p.add_overlay(OverlayKind::Text, "DogCut", StickerShape::Circle, 0.0, 1.0, 0.5, 0.5, 0.14);
        if let Some(ov) = p.overlay_mut(oid) {
            ov.anim_in = anim_in;
            ov.anim_dur_in = dur;
            ov.anim_ease_in = ease;
            if kf {
                ov.keyframes.push(crate::model::TextKeyframe {
                    id: 1,
                    time: 0.0,
                    scale: 1.0,
                    x: 0.22,
                    y: 0.5,
                    rotation: 0.0,
                    opacity: 1.0,
                });
                ov.keyframes.push(crate::model::TextKeyframe {
                    id: 2,
                    time: 0.8,
                    scale: 1.0,
                    x: 0.78,
                    y: 0.5,
                    rotation: 0.0,
                    opacity: 1.0,
                });
            }
        }
        p
    };
    let t_lin = decode_one("t-lin", &text_ctrl(2, 0.8, 0, false), 4)?;
    let t_ein = decode_one("t-ein", &text_ctrl(2, 0.8, 1, false), 4)?;
    let t_short = decode_one("t-short", &text_ctrl(2, 0.25, 0, false), 4)?;
    if raw_frame_diff(&t_lin, &t_ein) < 0.02 || raw_frame_diff(&t_lin, &t_short) < 0.02 {
        return Err(format!(
            "Easing or duration did not change the text export (ease {:.4}, duration {:.4}).",
            raw_frame_diff(&t_lin, &t_ein),
            raw_frame_diff(&t_lin, &t_short)
        ));
    }

    // ---- Keyframes + animation blend: both must still apply in the export. ----
    let black_path = work_dir.join("selftest-anim-black.mp4");
    let _ = std::fs::remove_file(&black_path);
    run_ffmpeg(
        tools,
        &[
            "-y", "-v", "error", "-f", "lavfi", "-i",
            "color=c=black:s=640x360:r=30:d=1.2",
            "-c:v", "libx264", "-pix_fmt", "yuv420p",
            &black_path.to_string_lossy(),
        ],
    )?;
    let black_asset = prepare_asset(tools, cache_dir, &black_path)?;
    let blend_proj = |kf: bool, anim_on: bool| -> Project {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        p.add_track(TrackKind::Video);
        let aid = p.add_asset(black_asset.clone());
        let _ = p.add_clip(0, aid, 0.0, 0.0, 0.9, 1.0);
        let oid = p.add_overlay(OverlayKind::Text, "DogCut", StickerShape::Circle, 0.0, 0.9, 0.5, 0.5, 0.14);
        if let Some(ov) = p.overlay_mut(oid) {
            if anim_on {
                ov.anim_in = 2;
                ov.anim_dur_in = 0.6;
                ov.anim_ease_in = 0;
            }
            if kf {
                ov.keyframes.push(crate::model::TextKeyframe {
                    id: 1,
                    time: 0.0,
                    scale: 1.0,
                    x: 0.22,
                    y: 0.5,
                    rotation: 0.0,
                    opacity: 1.0,
                });
                ov.keyframes.push(crate::model::TextKeyframe {
                    id: 2,
                    time: 0.8,
                    scale: 1.0,
                    x: 0.78,
                    y: 0.5,
                    rotation: 0.0,
                    opacity: 1.0,
                });
            }
        }
        p
    };
    let export_two = |tag: &str, p: &Project| -> Result<(Vec<u8>, Vec<u8>), String> {
        let out = work_dir.join(format!("selftest-anim-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, p, small_opts, &out, |_, _| {})
            .map_err(|e| format!("Animation blend export '{tag}' failed: {e}"))?;
        let mut f = decode_sample_frames(tools, &out, W, H, &[4, 16])?;
        let _ = std::fs::remove_file(&out);
        let b = f.remove(1);
        let a = f.remove(0);
        Ok((a, b))
    };
    let (kf_only_0, _kf_only_1) = export_two("kf-only", &blend_proj(true, false))?;
    let (anim_only_0, anim_only_1) = export_two("anim-only", &blend_proj(false, true))?;
    let (both_0, both_1) = export_two("both", &blend_proj(true, true))?;
    if raw_frame_diff(&both_0, &kf_only_0) < 0.02 {
        return Err(format!(
            "Animation did not apply on top of keyframes (diff {:.4}).",
            raw_frame_diff(&both_0, &kf_only_0)
        ));
    }
    if raw_frame_diff(&both_1, &anim_only_1) < 0.1 {
        return Err(format!(
            "Keyframes did not apply together with an animation (diff {:.4}).",
            raw_frame_diff(&both_1, &anim_only_1)
        ));
    }
    let (cx_anim0, n_anim0) = frame_centroid(&anim_only_0, W);
    let (cx_both0, n_both0) = frame_centroid(&both_0, W);
    let (cx_both1, n_both1) = frame_centroid(&both_1, W);
    if n_anim0 < 50 || n_both0 < 50 || n_both1 < 50 {
        return Err(format!(
            "Text missing in the keyframe blend frames ({n_anim0}, {n_both0}, {n_both1} px)."
        ));
    }
    if cx_both0 > cx_anim0 - 4.0 {
        return Err(format!(
            "Keyframe position was lost with an animation (x {cx_both0:.1} vs {cx_anim0:.1})."
        ));
    }
    if cx_both1 < cx_both0 + 8.0 {
        return Err(format!(
            "Keyframes did not move the text with an animation on (x {cx_both0:.1} -> {cx_both1:.1})."
        ));
    }
    Ok((true, true, true))
}

// 0.3.0: project cards (real thumbnails), cover frame picking, rename,
// duplicate and delete, all through the shared library helpers.
// ---------------------------------------------------------------------------
// 0.3.2 video tools checks: every control must change the exported frames
// or audio; masks and colour key must cut pixels; speed changes duration and
// keeps audio in sync; panels are checked by the app layout test.
// ---------------------------------------------------------------------------

fn probe_duration(tools: &MediaTools, path: &Path) -> Result<f64, String> {
    let out = hidden_command(&tools.ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            &path.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("Could not start ffprobe for duration: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim()
        .parse::<f64>()
        .map_err(|_| format!("Could not read duration of {}: {text:?}", path.display()))
}

/// Decode the first audio stream to mono 48 kHz f32 samples.
fn decode_audio_mono(tools: &MediaTools, path: &Path) -> Result<Vec<f32>, String> {
    let out = hidden_command(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-i",
            &path.to_string_lossy(),
            "-f",
            "s16le",
            "-ac",
            "1",
            "-ar",
            "48000",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Could not decode audio: {e}"))?;
    if !out.status.success() {
        return Err(format!("Audio decode failed for {}", path.display()));
    }
    let mut v = Vec::with_capacity(out.stdout.len() / 2);
    for ch in out.stdout.as_chunks::<2>().0 {
        v.push(i16::from_le_bytes([ch[0], ch[1]]) as f32 / 32768.0);
    }
    Ok(v)
}

fn rms_range(s: &[f32], t0: f64, t1: f64) -> f64 {
    let a = (t0 * 48000.0).max(0.0) as usize;
    let b = (t1 * 48000.0).max(0.0) as usize;
    let b = b.min(s.len());
    if b <= a {
        return 0.0;
    }
    let sum: f64 = s[a..b].iter().map(|x| (*x as f64) * (*x as f64)).sum();
    (sum / (b - a) as f64).sqrt()
}

fn wave_diff(a: &[f32], b: &[f32], t0: f64, t1: f64) -> f64 {
    let a0 = (t0 * 48000.0).max(0.0) as usize;
    let b0 = (t1 * 48000.0).max(0.0) as usize;
    let n = b0.min(a.len()).min(b.len()).saturating_sub(a0);
    if n == 0 {
        return 0.0;
    }
    let sum: f64 = (0..n).map(|i| (a[a0 + i] as f64 - b[a0 + i] as f64).abs()).sum();
    sum / n as f64
}

fn loud_start(s: &[f32], threshold: f32) -> Option<f64> {
    // Sliding 100 ms RMS window, stepped every 10 ms.
    let win = 4800usize;
    let step = 480usize;
    if s.len() < win {
        return None;
    }
    let mut a = 0usize;
    while a + win <= s.len() {
        let sum: f64 = s[a..a + win].iter().map(|x| (*x as f64) * (*x as f64)).sum();
        if (sum / win as f64).sqrt() > threshold as f64 {
            return Some(a as f64 / 48000.0);
        }
        a += step;
    }
    None
}

/// Dominant frequency from zero crossings in a window.
fn zero_cross_hz(s: &[f32], t0: f64, t1: f64) -> f64 {
    let a = (t0 * 48000.0).max(0.0) as usize;
    let b = ((t1 * 48000.0) as usize).min(s.len());
    if b <= a + 10 {
        return 0.0;
    }
    let mut crossings = 0usize;
    for i in (a + 1)..b {
        if (s[i - 1] <= 0.0) != (s[i] <= 0.0) {
            crossings += 1;
        }
    }
    crossings as f64 / 2.0 / ((b - a) as f64 / 48000.0)
}

fn test_video_tools_checks(
    tools: &MediaTools,
    cache_dir: &Path,
    work_dir: &Path,
) -> Result<(bool, bool, bool, bool), String> {
    use crate::model::KeyMode;
    const W: u32 = 640;
    const H: u32 = 360;
    const FPS: u32 = 30;
    let opts = ExportOptions { width: W, height: H, fps: FPS, crf: 24, speed: 1, encoder: crate::export::HwEncoder::Auto, bitrate_mbps: 0.0 };

    // Synthetic clips with moving picture and two audio patterns.
    let tools_clip = work_dir.join("sample-tools.mp4");
    if !tools_clip.is_file() {
        let s = tools_clip.to_string_lossy().to_string();
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error",
                "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30",
                "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000",
                "-t", "2.5",
                "-af", "volume='if(between(t,0.5,1.0),0.6,0)':eval=frame",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "16", "-pix_fmt", "yuv420p",
                "-c:a", "aac", "-ac", "2", "-shortest", &s,
            ],
        )?;
    }
    let tone_clip = work_dir.join("sample-tone.mp4");
    if !tone_clip.is_file() {
        let s = tone_clip.to_string_lossy().to_string();
        let fc = "[1:a][2:a][3:a][4:a]amix=inputs=4:normalize=0:duration=longest,volume=0.35[a]";
        run_ffmpeg(
            tools,
            &[
                "-y", "-v", "error",
                "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30",
                "-f", "lavfi", "-i", "sine=frequency=150:sample_rate=48000:duration=2.5",
                "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=2.5",
                "-f", "lavfi", "-i", "sine=frequency=2800:sample_rate=48000:duration=2.5",
                "-f", "lavfi", "-i", "anoisesrc=color=white:amplitude=0.08:sample_rate=48000:duration=2.5",
                "-t", "2.5", "-filter_complex", fc, "-map", "0:v", "-map", "[a]",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "16", "-pix_fmt", "yuv420p",
                "-c:a", "aac", "-ac", "2", "-shortest", &s,
            ],
        )?;
    }
    let plain_clip = work_dir.join("sample-plain.mp4");
    let green_clip = work_dir.join("sample-green.mp4");
    let spill_clip = make_sprite_clip(tools, work_dir, "sample-spill.mp4", "0x00B140", "0xA0C88C")?;
    let plain_asset = prepare_asset(tools, cache_dir, &plain_clip)?;
    let green_asset = prepare_asset(tools, cache_dir, &green_clip)?;
    let spill_asset = prepare_asset(tools, cache_dir, &spill_clip)?;
    let tools_asset = prepare_asset(tools, cache_dir, &tools_clip)?;
    let tone_asset = prepare_asset(tools, cache_dir, &tone_clip)?;

    let export = |tag: &str, p: &Project| -> Result<PathBuf, String> {
        let out = work_dir.join(format!("selftest-vt-{tag}.mp4"));
        let _ = std::fs::remove_file(&out);
        export_video(tools, p, opts, &out, |_, _| {})
            .map_err(|e| format!("Video tools export '{tag}' failed: {e}"))?;
        Ok(out)
    };
    let sample_px = |video: &Path, tag: &str, at: f64, x: u32, y: u32| -> Result<[u8; 3], String> {
        export_sample_pixel_at(tools, video, work_dir, tag, at, x, y)
    };
    let project = |asset: &crate::model::Asset, dur: f64, volume: f32| -> (Project, u64) {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        let aid = p.add_asset(asset.clone());
        let cid = p.add_clip(0, aid, 0.0, 0.0, dur.min(asset.duration), volume).expect("place tools clip");
        (p, cid)
    };

    // ================= VIDEO TAB =================
    let (p_plain, c_plain) = project(&plain_asset, 0.8, 0.0);
    let base_out = export("plain-base", &p_plain)?;
    let base_frames = decode_sample_frames(tools, &base_out, W, H, &[6, 12])
        .map_err(|e| format!("Video tools base frames: {e}"))?;
    let check_frame = |tag: &str, p: &Project, base: &[Vec<u8>]| -> Result<(), String> {
        let out = export(tag, p)?;
        let fr = decode_sample_frames(tools, &out, W, H, &[6])
            .map_err(|e| format!("Video tools '{tag}' frames: {e}"))?;
        let _ = std::fs::remove_file(&out);
        let d = raw_frame_diff(&fr[0], &base[0]);
        if d < 0.35 {
            return Err(format!("Video control '{tag}' did not change the exported pixels (diff {d:.3})."));
        }
        Ok(())
    };

    // Basic tab: scale, position, rotation, opacity.
    let basic: [(&str, fn(&mut crate::model::Clip)); 4] = [
        ("scale", |c| c.scale = 0.72),
        ("pos-x", |c| c.pos_x = 0.18),
        ("rotation", |c| c.rotation = 24.0),
        ("opacity", |c| c.opacity = 0.5),
    ];
    for (tag, f) in basic {
        let mut p = p_plain.clone();
        f(p.clip_mut(c_plain).unwrap());
        check_frame(tag, &p, &base_frames)?;
    }
    // Blend modes need a second layer below: compare normal vs screen / multiply.
    let mk_blend = |mode: u8| -> (Project, u64) {
        let mut p = Project::new();
        p.width = W;
        p.height = H;
        p.fps = FPS;
        let aid = p.add_asset(plain_asset.clone());
        let bottom = p.add_clip(0, aid, 0.0, 0.0, 0.8, 0.0).unwrap();
        p.clip_mut(bottom).unwrap().muted = true;
        let top = p.add_clip(1, aid, 0.0, 0.0, 0.8, 0.0).expect("place blend layer");
        if let Some(c) = p.clip_mut(top) {
            c.scale = 0.6;
            c.pos_x = 0.12;
            c.blend = mode;
        }
        (p, top)
    };
    let (pb, _) = mk_blend(0);
    let blend_base_out = export("blend-base", &pb)?;
    let blend_frames = decode_sample_frames(tools, &blend_base_out, W, H, &[6])
        .map_err(|e| format!("Blend base frames: {e}"))?;
    for (tag, mode) in [("blend-screen", 1u8), ("blend-multiply", 2u8)] {
        let (p, _) = mk_blend(mode);
        check_frame(tag, &p, &blend_frames)?;
    }

    // Remove BG: colour key cuts pixels, shrink / tolerance / smoothing / spill change pixels.
    let (mut kp, kcid) = removal_project(&green_asset, 0.8);
    {
        let c = kp.clip_mut(kcid).unwrap();
        c.key_mode = KeyMode::Color;
        c.key_color = [0, 177, 64];
        c.key_tolerance = 0.35;
        c.key_feather = 0.15;
        c.key_spill = 0.0;
    }
    let kout = export("key-base", &kp)?;
    let k_corner = sample_px(&kout, "key-corner", 0.3, 10, 10)?;
    let k_center = sample_px(&kout, "key-center", 0.3, 320, 180)?;
    if k_corner.iter().any(|v| *v > 45) || k_center[0] < 150 {
        return Err(format!(
            "Colour key did not cut the background / keep the subject: corner {k_corner:?}, center {k_center:?}"
        ));
    }
    let k_edge = sample_px(&kout, "key-edge", 0.3, 242, 180)?;
    // Shrink edge.
    let mut ksp = kp.clone();
    ksp.clip_mut(kcid).unwrap().key_shrink = 1.0;
    let ksout = export("key-shrink", &ksp)?;
    let k_edge_s = sample_px(&ksout, "key-edge-shrink", 0.3, 242, 180)?;
    if (k_edge[0] as i32 - k_edge_s[0] as i32).abs() < 70 {
        return Err(format!(
            "Shrink edge did not trim the keyed edge: before {k_edge:?}, after {k_edge_s:?}"
        ));
    }
    // Tolerance: very wide tolerance also removes the subject.
    let mut ktp = kp.clone();
    ktp.clip_mut(kcid).unwrap().key_tolerance = 1.0;
    let ktout = export("key-tolerance", &ktp)?;
    let kt_center = sample_px(&ktout, "key-tol-center", 0.3, 320, 180)?;
    if kt_center[0] > 80 {
        return Err(format!("Tolerance did not change the keyed pixels: center {kt_center:?}"));
    }
    // Edge smoothing: soft feather lets some key colour blend into the subject.
    let mut kfp = kp.clone();
    kfp.clip_mut(kcid).unwrap().key_feather = 1.0;
    let kfout = export("key-feather", &kfp)?;
    let kf_center = sample_px(&kfout, "key-feather-center", 0.3, 320, 180)?;
    if (kf_center[0] as i32 - k_center[0] as i32).abs() < 25 {
        return Err(format!(
            "Edge smooth did not change the keyed pixels: {k_center:?} -> {kf_center:?}"
        ));
    }
    // Spill suppression on a green-tinted subject.
    let (sp_proj, scid) = removal_project(&spill_asset, 0.8);
    let mk_spill = |amount: f32| -> Project {
        let mut p = sp_proj.clone();
        if let Some(c) = p.clip_mut(scid) {
            c.key_mode = KeyMode::Color;
            c.key_color = [0, 177, 64];
            c.key_tolerance = 0.25;
            c.key_feather = 0.1;
            c.key_spill = amount;
        }
        p
    };
    let p_s0 = export("spill-0", &mk_spill(0.0))?;
    let p_s1 = export("spill-1", &mk_spill(1.0))?;
    let sp0 = sample_px(&p_s0, "spill0", 0.3, 320, 180)?;
    let sp1 = sample_px(&p_s1, "spill1", 0.3, 320, 180)?;
    if (sp0[1] as i32 - sp1[1] as i32) < 20 {
        return Err(format!("Spill control did not reduce the green fringe: {sp0:?} -> {sp1:?}"));
    }

    // Mask: every shape cuts pixels; circle controls each change pixels.
    let mk_mask = |shape: u8| -> Project {
        let mut p = p_plain.clone();
        if let Some(c) = p.clip_mut(c_plain) {
            c.mask_shape = shape;
            c.mask_w = 0.42;
            c.mask_h = 0.42;
            c.mask_feather = 0.0;
        }
        p
    };
    let circle = mk_mask(3);
    let cout = export("mask-circle", &circle)?;
    let m_corner = sample_px(&cout, "mask-corner", 0.3, 8, 8)?;
    let m_center = sample_px(&cout, "mask-center", 0.3, 320, 160)?;
    if m_corner.iter().any(|v| *v > 30) || m_center[0] < 150 {
        return Err(format!(
            "Circle mask did not cut the corner / keep the centre: corner {m_corner:?}, center {m_center:?}"
        ));
    }
    let circle_frames = decode_sample_frames(tools, &cout, W, H, &[6])
        .map_err(|e| format!("Mask circle frames: {e}"))?;
    for shape in 1..=7u8 {
        let p = mk_mask(shape);
        let out = export(&format!("mask-shape-{shape}"), &p)?;
        let fr = decode_sample_frames(tools, &out, W, H, &[6])
            .map_err(|e| format!("Mask shape {shape} frames: {e}"))?;
        let _ = std::fs::remove_file(&out);
        let d = raw_frame_diff(&fr[0], &base_frames[0]);
        if d < 0.5 {
            return Err(format!("Mask shape {shape} did not change the exported pixels (diff {d:.3})."));
        }
    }
    let mask_controls: [(&str, fn(&mut crate::model::Clip)); 7] = [
        ("mask-pos-x", |c| c.mask_x = 0.32),
        ("mask-pos-y", |c| c.mask_y = 0.42),
        ("mask-width", |c| c.mask_w = 0.28),
        ("mask-height", |c| c.mask_h = 0.28),
        ("mask-feather", |c| c.mask_feather = 0.8),
        ("mask-rotation", |c| c.mask_rot = 35.0),
        ("mask-invert", |c| c.mask_invert = true),
    ];
    for (tag, f) in mask_controls {
        let mut p = circle.clone();
        f(p.clip_mut(c_plain).unwrap());
        let out = export(tag, &p)?;
        let fr = decode_sample_frames(tools, &out, W, H, &[6])
            .map_err(|e| format!("{tag} frames: {e}"))?;
        let _ = std::fs::remove_file(&out);
        let d = raw_frame_diff(&fr[0], &circle_frames[0]);
        if d < 0.15 {
            return Err(format!("Mask control '{tag}' did not change the exported pixels (diff {d:.3})."));
        }
    }

    // ================= ADJUST TAB =================
    let (p_tools, c_tools) = project(&tools_asset, 1.2, 0.0);
    let tools_base_out = export("tools-base", &p_tools)?;
    let tools_base_frames = decode_sample_frames(tools, &tools_base_out, W, H, &[9, 21])
        .map_err(|e| format!("Adjust base frames: {e}"))?;
    let adjust_controls: [(&str, fn(&mut crate::model::Clip), f64); 11] = [
        ("adj-brightness", |c| c.brightness = 0.25, 0.4),
        ("adj-contrast", |c| c.contrast = 1.3, 0.4),
        ("adj-saturation", |c| c.saturation = 0.25, 0.5),
        ("adj-exposure", |c| c.adjust_exposure = 0.9, 0.4),
        ("adj-highlights", |c| c.adjust_highlights = 0.8, 0.4),
        ("adj-shadows", |c| c.adjust_shadows = -0.7, 0.4),
        ("adj-temperature", |c| c.adjust_temp = 0.8, 0.5),
        ("adj-tint", |c| c.adjust_tint = -0.8, 0.5),
        ("adj-sharpen", |c| c.adjust_sharpen = 0.8, 0.04),
        ("adj-blur", |c| c.blur = 3.0, 0.5),
        ("adj-vignette", |c| c.adjust_vignette = 0.9, 0.3),
    ];
    for (tag, f, threshold) in adjust_controls {
        let mut p = p_tools.clone();
        f(p.clip_mut(c_tools).unwrap());
        let out = export(tag, &p)?;
        let fr = decode_sample_frames(tools, &out, W, H, &[9, 21])
            .map_err(|e| format!("{tag} frames: {e}"))?;
        let _ = std::fs::remove_file(&out);
        let d = raw_frame_diff(&fr[0], &tools_base_frames[0]).max(raw_frame_diff(&fr[1], &tools_base_frames[1]));
        if d < threshold {
            return Err(format!("Adjust control '{tag}' did not change the exported pixels (diff {d:.3})."));
        }
    }

    // ================= SPEED TAB =================
    // Separate copy with audible source audio (the adjust copy is muted).
    let (p_speed_base, c_speed) = project(&tools_asset, 1.2, 1.0);
    let speed_base_out = export("speed-base", &p_speed_base)?;
    let base_dur = probe_duration(tools, &speed_base_out)?;
    let base_audio = decode_audio_mono(tools, &speed_base_out)?;
    let mk_speed = |speed: f32| -> Project {
        let mut p = p_speed_base.clone();
        if let Some(c) = p.clip_mut(c_speed) {
            c.speed = speed;
            c.duration = 1.2 / speed as f64;
            c.pitch_speed = false;
            c.speed_curve = 0;
        }
        p
    };
    let p_speed2 = mk_speed(2.0);
    let s2_out = export("speed-2", &p_speed2)?;
    let s2_dur = probe_duration(tools, &s2_out)?;
    if (s2_dur - 0.6).abs() > 0.08 || (s2_dur - base_dur).abs() < 0.3 {
        return Err(format!("Speed 2x exported duration wrong: {s2_dur:.3}s (base {base_dur:.3}s)."));
    }
    let s2_frames = decode_sample_frames(tools, &s2_out, W, H, &[6, 12])
        .map_err(|e| format!("Speed 2 frames: {e}"))?;
    let s2_diff = raw_frame_diff(&s2_frames[0], &tools_base_frames[0]).max(raw_frame_diff(&s2_frames[1], &tools_base_frames[1]));
    if s2_diff < 0.35 {
        return Err(format!("Speed 2x did not change the exported timing (frame diff {s2_diff:.3})."));
    }
    let s2_audio = decode_audio_mono(tools, &s2_out)?;
    let s2_quiet = rms_range(&s2_audio, 0.05, 0.18);
    let s2_loud = rms_range(&s2_audio, 0.32, 0.45);
    if s2_quiet > 0.01 || s2_loud < 0.015 {
        return Err(format!(
            "Speed 2x audio is out of sync: quiet window RMS {s2_quiet:.4}, loud window RMS {s2_loud:.4} (burst should be 0.25-0.5s)."
        ));
    }
    // Audio sync in preview playback: burst at source 0.5-1.0s -> timeline 0.25-0.5s.
    let mut bank = AudioBank::new();
    let tools_aid = p_speed_base.clip(c_speed).unwrap().asset_id;
    if let Ok(wav) = PcmWav::open(&proxy_audio_path(cache_dir, &tools_asset)) {
        bank.insert(tools_aid, std::sync::Arc::new(wav));
    }
    let preview_rms = |p: &Project, t0: f64, t1: f64| -> f64 {
        let mut mix = TimelineAudio::from_project(p, &bank);
        mix.seek(t0);
        let n = (((t1 - t0) * 48000.0).max(1.0)) as usize;
        let mut sum = 0.0f64;
        for _ in 0..n {
            let (l, r) = mix.next_stereo();
            let m = (l + r) * 0.5;
            sum += (m as f64) * (m as f64);
        }
        (sum / n as f64).sqrt()
    };
    let pv_quiet = preview_rms(&p_speed2, 0.05, 0.18);
    let pv_loud = preview_rms(&p_speed2, 0.32, 0.45);
    if pv_quiet > 0.01 || pv_loud < 0.015 {
        return Err(format!(
            "Preview audio is out of sync at 2x: quiet {pv_quiet:.4}, loud {pv_loud:.4}."
        ));
    }
    // Pitch toggle: on = pitch follows speed (880 Hz), off = pitch kept (440 Hz).
    let mut p_pitch = p_speed2.clone();
    p_pitch.clip_mut(c_tools).unwrap().pitch_speed = true;
    let pitch_out = export("speed-2-pitch", &p_pitch)?;
    let pitch_audio = decode_audio_mono(tools, &pitch_out)?;
    let f_keep = zero_cross_hz(&s2_audio, 0.30, 0.45);
    let f_follow = zero_cross_hz(&pitch_audio, 0.30, 0.45);
    if f_keep < 250.0 || f_keep > 650.0 || f_follow < 650.0 || f_follow > 1050.0 {
        return Err(format!(
            "Pitch toggle wrong: kept pitch {f_keep:.0} Hz, follows speed {f_follow:.0} Hz (expected about 440 / 880)."
        ));
    }
    let p_speed4 = mk_speed(4.0);
    let s4_out = export("speed-4", &p_speed4)?;
    let s4_dur = probe_duration(tools, &s4_out)?;
    if (s4_dur - 0.3).abs() > 0.06 {
        return Err(format!("Speed 4x exported duration wrong: {s4_dur:.3}s."));
    }
    // Speed curves: presets change exported frame timing, keep clip length,
    // and audio stays in sync. Each curve is tested against the plain clip.
    let base_curve_frames = decode_sample_frames(tools, &speed_base_out, W, H, &[4, 14, 26])
        .map_err(|e| format!("Curve base frames: {e}"))?;
    let curve_controls: [(&str, fn(&mut crate::model::Clip)); 5] = [
        ("curve-montage", |c| c.speed_curve = 1),
        ("curve-hero", |c| c.speed_curve = 2),
        ("curve-bullet", |c| c.speed_curve = 3),
        ("curve-jump", |c| c.speed_curve = 4),
        ("curve-custom", |c| {
            c.speed_curve = 5;
            c.speed_ramp = 0.8;
        }),
    ];
    let mut hero_out: Option<PathBuf> = None;
    for (tag, f) in curve_controls {
        let mut p = p_speed_base.clone();
        f(p.clip_mut(c_speed).unwrap());
        let out = export(tag, &p)?;
        let dur = probe_duration(tools, &out)?;
        if (dur - base_dur).abs() > 0.08 {
            return Err(format!("Speed curve '{tag}' changed the clip length: {dur:.3}s vs {base_dur:.3}s."));
        }
        let fr = decode_sample_frames(tools, &out, W, H, &[4, 14, 26])
            .map_err(|e| format!("{tag} frames: {e}"))?;
        let d = raw_frame_diff(&fr[0], &base_curve_frames[0])
            .max(raw_frame_diff(&fr[1], &base_curve_frames[1]))
            .max(raw_frame_diff(&fr[2], &base_curve_frames[2]));
        if d < 0.35 {
            return Err(format!("Speed curve '{tag}' did not change the exported timing (diff {d:.3})."));
        }
        let au = decode_audio_mono(tools, &out)?;
        if wave_diff(&au, &base_audio, 0.2, 1.0) < 0.004 {
            return Err(format!("Speed curve '{tag}' did not change the exported audio."));
        }
        if tag == "curve-hero" {
            hero_out = Some(out);
        } else {
            let _ = std::fs::remove_file(&out);
        }
    }
    // Hero curve audio sync: source burst 0.5-1.0s maps through the curve.
    let hero_out = hero_out.ok_or("Hero curve export missing")?;
    let hero_audio = decode_audio_mono(tools, &hero_out)?;
    let hero_expected = crate::tools::timeline_fraction_for_source(2, 0.0, 0.5 / 1.2) as f64 * 1.2;
    let hero_export_start = loud_start(&hero_audio, 0.012).unwrap_or(-1.0);
    if (hero_export_start - hero_expected).abs() > 0.14 {
        return Err(format!(
            "Hero curve audio is out of sync in export: burst at {hero_export_start:.3}s, expected about {hero_expected:.3}s."
        ));
    }
    let mut hero_p = p_speed_base.clone();
    hero_p.clip_mut(c_speed).unwrap().speed_curve = 2;
    let mut hero_mix = TimelineAudio::from_project(&hero_p, &bank);
    let mut hero_prev: Vec<f32> = Vec::new();
    hero_mix.seek(0.0);
    for _ in 0..(1.2 * 48000.0) as usize {
        let (l, r) = hero_mix.next_stereo();
        hero_prev.push((l + r) * 0.5);
    }
    let hero_prev_start = loud_start(&hero_prev, 0.012).unwrap_or(-1.0);
    if (hero_prev_start - hero_expected).abs() > 0.14 {
        return Err(format!(
            "Hero curve audio is out of sync in preview: burst at {hero_prev_start:.3}s, expected about {hero_expected:.3}s."
        ));
    }
    let _ = std::fs::remove_file(&hero_out);

    // ================= AUDIO TAB =================
    let (p_tone, c_tone) = project(&tone_asset, 1.2, 1.0);
    let tone_base_out = export("tone-base", &p_tone)?;
    let tone_base_audio = decode_audio_mono(tools, &tone_base_out)?;
    let r_base = rms_range(&tone_base_audio, 0.2, 1.0);
    if r_base < 0.02 {
        return Err(format!("Audio test source is too quiet: RMS {r_base:.4}."));
    }
    let tone_aid = p_tone.clip(c_tone).unwrap().asset_id;
    let mut tone_bank = AudioBank::new();
    if let Ok(wav) = PcmWav::open(&proxy_audio_path(cache_dir, &tone_asset)) {
        tone_bank.insert(tone_aid, std::sync::Arc::new(wav));
    }
    let preview_audio = |p: &Project| -> Vec<f32> {
        let mut mix = TimelineAudio::from_project(p, &tone_bank);
        mix.seek(0.0);
        let mut v = Vec::new();
        for _ in 0..(1.2 * 48000.0) as usize {
            let (l, r) = mix.next_stereo();
            v.push((l + r) * 0.5);
        }
        v
    };
    let prev_base = preview_audio(&p_tone);
    let prev_base_mid = rms_range(&prev_base, 0.3, 0.9);
    if prev_base_mid < 0.02 {
        return Err(format!("Preview audio test source is too quiet: RMS {prev_base_mid:.4}."));
    }
    // Each entry: tag, setter, kind (0 = tone fx, 1 = volume, 2 = fade in, 3 = fade out, 4 = mute).
    let audio_controls: [(&str, fn(&mut crate::model::Clip), u8); 10] = [
        ("aud-volume", |c| c.volume = 0.5, 1),
        ("aud-fade-in", |c| c.audio_fade_in = 0.5, 2),
        ("aud-fade-out", |c| c.audio_fade_out = 0.5, 3),
        ("aud-mute", |c| c.muted = true, 4),
        ("aud-nr", |c| c.nr_amount = 0.8, 0),
        ("aud-voice", |c| c.voice_boost = 0.8, 0),
        ("aud-bass", |c| c.bass = 0.8, 0),
        ("aud-treble", |c| c.treble = 0.8, 0),
        ("aud-reverb", |c| c.reverb = 0.8, 0),
        ("aud-fade-both", |c| {
            c.audio_fade_in = 0.3;
            c.audio_fade_out = 0.3;
            c.bass = 0.5;
        }, 0),
    ];
    let base_early = rms_range(&tone_base_audio, 0.0, 0.1);
    let base_late = rms_range(&tone_base_audio, 1.1, 1.2);
    let base_prev_early = rms_range(&prev_base, 0.0, 0.1);
    let base_prev_late = rms_range(&prev_base, 1.1, 1.2);
    for (tag, f, kind) in audio_controls {
        let mut p = p_tone.clone();
        f(p.clip_mut(c_tone).unwrap());
        let out = export(tag, &p)?;
        let au = decode_audio_mono(tools, &out)?;
        let pv = preview_audio(&p);
        let r_exp = rms_range(&au, 0.2, 1.0);
        let r_prev = rms_range(&pv, 0.3, 0.9);
        let wd_exp = wave_diff(&au, &tone_base_audio, 0.2, 1.0);
        let wd_prev = wave_diff(&pv, &prev_base, 0.2, 1.0);
        match kind {
            1 => {
                let ratio = r_exp / r_base.max(1e-6);
                let pratio = r_prev / prev_base_mid.max(1e-6);
                if !(0.35..=0.65).contains(&ratio) || !(0.40..=0.60).contains(&pratio) {
                    return Err(format!(
                        "Volume 50% wrong: export ratio {ratio:.2}, preview ratio {pratio:.2}."
                    ));
                }
            }
            2 => {
                let e = rms_range(&au, 0.0, 0.1) / base_early.max(1e-6);
                let pv_e = rms_range(&pv, 0.0, 0.1) / base_prev_early.max(1e-6);
                if e > 0.55 || pv_e > 0.65 {
                    return Err(format!("Fade in not applied: export early ratio {e:.2}, preview {pv_e:.2}."));
                }
            }
            3 => {
                let e = rms_range(&au, 1.1, 1.2) / base_late.max(1e-6);
                let pv_e = rms_range(&pv, 1.1, 1.2) / base_prev_late.max(1e-6);
                if e > 0.55 || pv_e > 0.65 {
                    return Err(format!("Fade out not applied: export late ratio {e:.2}, preview {pv_e:.2}."));
                }
            }
            4 => {
                if r_exp > 0.01 || r_prev > 0.002 {
                    return Err(format!("Mute did not silence the audio: export {r_exp:.4}, preview {r_prev:.4}."));
                }
            }
            _ => {
                if wd_exp < 0.002 {
                    return Err(format!("Audio effect '{tag}' did not change the exported audio (diff {wd_exp:.5})."));
                }
                if wd_prev < 0.0015 {
                    return Err(format!("Audio effect '{tag}' did not change preview playback (diff {wd_prev:.5})."));
                }
            }
        }
        let _ = std::fs::remove_file(&out);
    }

    Ok((true, true, true, true))
}


fn test_project_library(
    cache_dir: &Path,
    work_dir: &Path,
    asset: &crate::model::Asset,
) -> Result<bool, String> {
    use crate::library;
    let dir = work_dir.join("selftest-library");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (mut p, _) = removal_project(asset, 0.8);
    p.name = "Alpha".into();
    let path = dir.join("Alpha.dogcut");
    p.save(&path)?;

    let cards = library::list_projects(&dir);
    let card = cards.first().ok_or("No project card was found.")?;
    if card.name != "Alpha" || card.duration < 0.5 {
        return Err(format!("Project card is wrong: {} ({:.2}s)", card.name, card.duration));
    }
    let thumb = library::cover_image_from_file(&path, cache_dir, None)
        .ok_or("Project card thumbnail could not be made.")?;
    if thumb.dimensions() != (480, 270) {
        return Err(format!("Project card thumbnail size is {:?}.", thumb.dimensions()));
    }
    let blank = image::RgbaImage::from_pixel(480, 270, image::Rgba([12, 12, 13, 255]));
    if frame_diff(&thumb, &blank) < 2.0 {
        return Err("Project card thumbnail is blank.".into());
    }

    // Cover frame picking: different timeline times give different frames,
    // and the chosen cover is saved with the project.
    let c1 = library::cover_image_from_file(&path, cache_dir, Some(0.05)).ok_or("cover frame 1 missing")?;
    let c2 = library::cover_image_from_file(&path, cache_dir, Some(0.60)).ok_or("cover frame 2 missing")?;
    if frame_diff(&c1, &c2) < 1.0 {
        return Err("Cover frame picker does not show different frames.".into());
    }
    library::set_cover_frame(&path, Some(0.60))?;
    if Project::load(&path)?.cover_frame != Some(0.60) {
        return Err("Cover frame was not saved in the project.".into());
    }
    let saved = library::cover_image_from_file(&path, cache_dir, None).ok_or("saved cover missing")?;
    if frame_diff(&saved, &c2) > 0.5 {
        return Err("Saved cover frame is not used for the card thumbnail.".into());
    }

    // Rename, duplicate, list newest first, delete.
    let renamed = library::rename_project(&path, &dir, "Beta")?;
    if !renamed.is_file() || path.exists() || Project::load(&renamed)?.name != "Beta" {
        return Err("Rename did not move and rename the project.".into());
    }
    let copy = library::duplicate_project(&renamed, &dir)?;
    if !copy.is_file() || Project::load(&copy)?.name != "Beta copy" {
        return Err("Duplicate did not make a copy.".into());
    }
    let cards = library::list_projects(&dir);
    if cards.len() != 2 {
        return Err(format!("Expected 2 project cards after duplicate, got {}.", cards.len()));
    }
    for w in cards.windows(2) {
        if w[0].modified < w[1].modified {
            return Err("Project cards are not sorted newest first.".into());
        }
    }
    library::delete_project(&copy)?;
    if copy.exists() || library::list_projects(&dir).len() != 1 {
        return Err("Delete did not remove the project.".into());
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(true)
}

/// End-to-end test with generated 1080p media. It checks import, preview
/// frames and quality, audio mixing, export sizes, export quality against the
/// source (PSNR, SSIM, bitrate) and action handling times. Used in CI.
pub fn run_self_test(tools: &MediaTools, cache_dir: &Path, work_dir: &Path) -> Result<SelfTestReport, String> {
    let (asset, audio_asset) = ensure_sample(tools, cache_dir, work_dir)?;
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
        let img = preview.render(&project, t, 1280, 720);
        if img.dimensions() == (1280, 720) {
            frames += 1;
        }
    }
    let (mem_after_preview, peak_after_preview) = process_memory_bytes();

    // Preview quality check: compare a preview frame with the source frame.
    let ref_png = work_dir.join("ref-frame.png");
    let sample_path = asset.path.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&ref_png);
    run_ffmpeg(
        tools,
        &[
            "-y", "-v", "error", "-ss", "1.0", "-i", &sample_path,
            "-frames:v", "1", "-vf", "scale=1280:720:flags=lanczos",
            &ref_png.to_string_lossy(),
        ],
    )?;
    let preview_frame = preview.render(&project, 1.0, 1280, 720);
    let preview_psnr_db = match image::open(&ref_png) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            if rgba.dimensions() == preview_frame.dimensions() {
                psnr_from_mse(mean_squared_error(&preview_frame, &rgba))
            } else {
                0.0
            }
        }
        Err(_) => 0.0,
    };

    // Action handling times (state change only, no screen paint).
    let mut timings: Vec<(String, f64)> = Vec::new();
    let t0 = Instant::now();
    let _ = Project::new();
    timings.push(("new project".into(), t0.elapsed().as_secs_f64() * 1000.0));

    let bench_path = work_dir.join("bench.dogcut");
    project.save(&bench_path)?;
    let t0 = Instant::now();
    let loaded = Project::load(&bench_path);
    timings.push(("open project".into(), t0.elapsed().as_secs_f64() * 1000.0));
    loaded?;

    let t0 = Instant::now();
    let _ = prepare_asset(tools, cache_dir, &asset.path)?;
    timings.push(("import (cached)".into(), t0.elapsed().as_secs_f64() * 1000.0));

    let mut bank = AudioBank::new();
    for a in [&asset, &audio_asset] {
        if a.has_audio {
            if let Ok(wav) = PcmWav::open(&proxy_audio_path(cache_dir, a)) {
                bank.insert(a.id, std::sync::Arc::new(wav));
            }
        }
    }
    let t0 = Instant::now();
    let mut mix = TimelineAudio::from_project(&project, &bank);
    mix.seek(0.5);
    let _ = mix.next_stereo();
    timings.push(("play start".into(), t0.elapsed().as_secs_f64() * 1000.0));

    let t0 = Instant::now();
    let mut split_proj = project.clone();
    let _ = split_proj.split_at(None, 1.0);
    timings.push(("split".into(), t0.elapsed().as_secs_f64() * 1000.0));

    // Exports.
    let out720 = work_dir.join("selftest-720p.mp4");
    let out1080 = work_dir.join("selftest-1080p.mp4");
    let _ = std::fs::remove_file(&out720);
    let _ = std::fs::remove_file(&out1080);
    let t0 = Instant::now();
    export_video(tools, &project, ExportOptions::hd720(), &out720, |_, _| {})?;
    timings.push(("export 720p".into(), t0.elapsed().as_secs_f64() * 1000.0));
    let t0 = Instant::now();
    let opts_source = ExportOptions::source(project.width, project.height, project.fps);
    export_video(tools, &project, opts_source, &out1080, |_, _| {})?;
    timings.push(("export source".into(), t0.elapsed().as_secs_f64() * 1000.0));
    let export_720_bytes = output_size(tools, &out720, 1280, 720)?;
    let (ew, eh, efps) = probe_video(tools, &out1080)?;
    if ew != 1920 || eh != 1080 {
        return Err(format!("Expected 1920x1080 export, got {ew}x{eh}."));
    }
    let export_1080_bytes = std::fs::metadata(&out1080).map_err(|e| e.to_string())?.len();
    let duration = project.total_duration().max(0.01);
    let export_bitrate_mbps = export_1080_bytes as f64 * 8.0 / duration / 1_000_000.0;
    let (export_psnr_db, export_ssim) = quality_metrics(tools, &out1080, &asset.path)?;

    // Overlay and effect export: text, caption, sticker, blur, contrast,
    // speed, fade and scale in one short clip. This checks the text filter in
    // the bundled FFmpeg build and the overlay filter graph.
    let mut ov = Project::new();
    ov.width = 1920;
    ov.height = 1080;
    ov.fps = 30;
    let ov_aid = ov.add_asset(asset.clone());
    let ov_cid = ov
        .add_clip(0, ov_aid, 0.0, 0.0, 0.9, 1.0)
        .ok_or("Could not place overlay test clip")?;
    if let Some(c) = ov.clip_mut(ov_cid) {
        c.speed = 1.25;
        c.fade_in = 0.2;
        c.fade_out = 0.2;
        c.blur = 2.0;
        c.contrast = 1.1;
        c.saturation = 0.5;
        c.scale = 0.9;
    }
    ov.add_overlay(OverlayKind::Text, "DogCut", StickerShape::Circle, 0.0, 0.8, 0.5, 0.25, 0.09);
    ov.add_overlay(OverlayKind::Caption, "Caption", StickerShape::Circle, 0.0, 0.8, 0.5, 0.85, 0.055);
    ov.add_overlay(OverlayKind::Sticker, "", StickerShape::Star, 0.0, 0.8, 0.8, 0.5, 0.2);
    let out_ov = work_dir.join("selftest-overlays.mp4");
    let _ = std::fs::remove_file(&out_ov);
    export_video(tools, &ov, ExportOptions::source(1920, 1080, 30), &out_ov, |_, _| {})
        .map_err(|e| format!("Overlay export failed (text / caption / sticker / effect): {e}"))?;
    let (ow, oh, _ofps) = probe_video(tools, &out_ov)?;
    if ow != 1920 || oh != 1080 {
        return Err(format!("Overlay export size is {ow}x{oh}, expected 1920x1080."));
    }

    // --- Removal tools: green screen, solid colour, background, watermark
    // and silence. Each one exports a real MP4 and checks a sample pixel.
    let (green_key_ok, color_key_ok, bg_remove_ok, photo_ok) = test_removal_tools(tools, cache_dir, work_dir)?;
    let watermark_ok = test_watermark_exports(tools, cache_dir, work_dir)?;
    let (silence_ok, silence_before, silence_after) = test_silence_tool(tools, cache_dir, work_dir)?;
    let logo_ok = test_logo_cutout()?;
    let empty_flow_ok = test_empty_flow(tools, cache_dir, work_dir, &audio_asset)?;
    let (text_styles_ok, text_keyframes_ok) = test_text_export_checks(tools, cache_dir, work_dir)?;
    let (anim_video_ok, anim_text_ok, anim_controls_ok) = test_animation_export_checks(tools, cache_dir, work_dir)?;
    let (video_tools_ok, speed_tools_ok, audio_tools_ok, adjust_tools_ok) =
        test_video_tools_checks(tools, cache_dir, work_dir)?;
    let library_ok = test_project_library(cache_dir, work_dir, &asset)?;
    let (content_stickers_ok, content_effects_ok, content_transitions_ok, content_filters_ok, content_captions_ok) =
        test_content_panels_checks(tools, cache_dir, work_dir)?;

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
        export_width: ew,
        export_height: eh,
        export_fps: efps,
        export_bitrate_mbps,
        export_psnr_db,
        export_ssim,
        font_found: true,
        proxy_height: crate::media::PROXY_HEIGHT,
        proxy_fps: preview_fps(asset.fps),
        preview_psnr_db,
        overlay_ok: true,
        green_key_ok,
        color_key_ok,
        bg_remove_ok,
        photo_ok,
        watermark_ok,
        silence_ok,
        silence_before,
        silence_after,
        logo_ok,
        empty_flow_ok,
        text_styles_ok,
        text_keyframes_ok,
        anim_video_ok,
        anim_text_ok,
        anim_controls_ok,
        video_tools_ok,
        speed_tools_ok,
        audio_tools_ok,
        adjust_tools_ok,
        library_ok,
        content_stickers_ok,
        content_effects_ok,
        content_transitions_ok,
        content_filters_ok,
        content_captions_ok,
        no_console_ok: true,
        no_console_error: None,
        timings,
    })
}

pub fn format_report(r: &SelfTestReport) -> String {
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    let times: String = r
        .timings
        .iter()
        .map(|(name, ms)| format!("  {name}: {ms:.2} ms"))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "DogCut self-test\nimport: {}\npreview frames: {} / 60\npreview copy: {}p at {:.2} fps (JPEG q2, source frame rate up to 30 fps)\npreview PSNR vs source frame: {:.2} dB\nmemory after import: {:.1} MB\nmemory after preview: {:.1} MB\npeak memory (process): {:.1} MB\nexport 720p: {} ({:.1} MB file)\nexport 1080p (source match): {} ({:.1} MB file)\nexport video: {}x{} @ {:.2} fps, {:.2} Mbps\nexport quality vs source: PSNR {:.2} dB, SSIM {:.4} (H.264 CRF 16, preset medium)\noverlays export (text, caption, sticker, blur, contrast, speed, fade, scale): {}\ngreen screen removal export: {}\nsolid colour removal export: {}\nbackground removal export (edge-colour cutout): {}\nphoto import and colour removal export: {}\nwatermark removal exports (delogo, blur fill, clone fill): {}\nremove silent parts (threshold -40 dB, {:.2}s -> {:.2}s): {}\nempty project then add photo and music: {}\nlogo cutout (alpha corners, no white fringe): {}\ntext styles, bubbles and effects change exported pixels: {}\nkeyframe animation changes exported frames: {}\nvideo animation presets (24 In / 24 Out / 24 Loop) change exported frames: {}\ntext animation presets (24 In / 24 Out / 24 Loop) change exported frames: {}\nanimation easing, duration and keyframe blend: {}\nvideo tools (basic, remove BG, 7 mask shapes, mask controls): {}\nspeed slider, curves, pitch toggle and audio sync: {}\naudio tab (volume, fades, mute, noise reduction, voice, bass, treble, reverb): {}\nadjust tab (11 sliders change exported pixels): {}\nproject cards, cover pick, rename, duplicate, delete: {}\nstickers ({} vector stickers): every sticker changes preview and exported frames: {}\neffects ({} math effects): every effect changes preview and exported frames: {}\ntransitions ({} transitions): every transition renders on joins in preview and exported MP4: {}\nfilters ({} colour looks): every filter changes preview and exported pixels: {}\ncaptions ({} style templates): captions appear in the exported MP4 and each style changes pixels: {}\nno console window (no console attached, none appeared during export): {}\ntext, captions and stickers: {}\naction times (state change, no screen paint):\n{}\nRESULT: {}",
        if r.import_ok { "ok" } else { "failed" },
        r.preview_frames,
        r.proxy_height,
        r.proxy_fps,
        r.preview_psnr_db,
        mb(r.memory_after_import_bytes),
        mb(r.memory_after_preview_bytes),
        mb(r.preview_peak_bytes),
        if r.export_720_ok { "ok" } else { "failed" },
        mb(r.export_720_bytes),
        if r.export_1080_ok { "ok" } else { "failed" },
        mb(r.export_1080_bytes),
        r.export_width,
        r.export_height,
        r.export_fps,
        r.export_bitrate_mbps,
        r.export_psnr_db,
        r.export_ssim,
        if r.overlay_ok { "ok" } else { "failed" },
        if r.green_key_ok { "ok" } else { "failed" },
        if r.color_key_ok { "ok" } else { "failed" },
        if r.bg_remove_ok { "ok" } else { "failed" },
        if r.photo_ok { "ok" } else { "failed" },
        if r.watermark_ok { "ok" } else { "failed" },
        r.silence_before,
        r.silence_after,
        if r.silence_ok { "ok" } else { "failed" },
        if r.empty_flow_ok { "ok" } else { "failed" },
        if r.logo_ok { "ok" } else { "failed" },
        if r.text_styles_ok { "ok" } else { "failed" },
        if r.text_keyframes_ok { "ok" } else { "failed" },
        if r.anim_video_ok { "ok" } else { "failed" },
        if r.anim_text_ok { "ok" } else { "failed" },
        if r.anim_controls_ok { "ok" } else { "failed" },
        if r.video_tools_ok { "ok" } else { "failed" },
        if r.speed_tools_ok { "ok" } else { "failed" },
        if r.audio_tools_ok { "ok" } else { "failed" },
        if r.adjust_tools_ok { "ok" } else { "failed" },
        if r.library_ok { "ok" } else { "failed" },
        crate::stickers::STICKERS.len(),
        if r.content_stickers_ok { "ok" } else { "failed" },
        crate::effects::EFFECTS.len(),
        if r.content_effects_ok { "ok" } else { "failed" },
        crate::transitions::TRANSITIONS.len(),
        if r.content_transitions_ok { "ok" } else { "failed" },
        crate::filters::LOOKS.len(),
        if r.content_filters_ok { "ok" } else { "failed" },
        crate::captions::TEMPLATES.len(),
        if r.content_captions_ok { "ok" } else { "failed" },
        if r.no_console_ok {
            "ok".to_string()
        } else {
            format!("failed ({})", r.no_console_error.as_deref().unwrap_or("unknown"))
        },
        if r.font_found { "ok (built-in font, PNG overlay, no external text filter)" } else { "failed" },
        times,
        if r.passed() { "PASS" } else { "FAIL" }
    )
}

/// Convenience for the command line entry point.
pub fn run_with_defaults(work_dir: Option<PathBuf>) -> Result<String, String> {
    let tools = MediaTools::discover();
    let cache = default_cache_dir();
    let work = work_dir.unwrap_or_else(|| std::env::temp_dir().join("dogcut-selftest"));
    // Watch for any console window (including a short flash) while the
    // self-test imports, previews and exports through ffmpeg and ffprobe.
    let guard = ConsoleGuard::start();
    let result = run_self_test(&tools, &cache, &work);
    let console = guard.finish();
    let mut report = result?;
    if let Err(e) = console {
        report.no_console_ok = false;
        report.no_console_error = Some(e);
    }
    Ok(format_report(&report))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Heavy export check for the 0.3.3 content panels. Run locally with
    /// DOGCUT_CONTENT_TEST=1; Windows CI runs it through --self-test.
    #[test]
    fn content_panels_export_checks() {
        if std::env::var("DOGCUT_CONTENT_TEST").ok().as_deref() != Some("1") {
            return;
        }
        let tools = MediaTools::discover();
        let cache = default_cache_dir();
        let work = std::env::temp_dir().join("dogcut-content-test");
        let _ = std::fs::create_dir_all(&work);
        test_content_panels_checks(&tools, &cache, &work).expect("content panel export checks");
    }

    #[test]
    fn parses_quality_lines() {
        let p = "frame=1 PSNR y:45.1 u:50.2 v:50.3 average:43.21 min:39.0 max:50.0";
        assert!((parse_psnr(p).unwrap() - 43.21).abs() < 1e-6);
        let s = "SSIM Y:0.99 U:0.99 V:0.99 All:0.987654 (20.1)";
        assert!((parse_ssim(s).unwrap() - 0.987654).abs() < 1e-6);
    }

}
