use crate::keyer::{apply_keyer_full, clone_source_rect, watermark_rect};
use crate::media::MediaTools;
use crate::model::{KeyMode, OverlayKind, Project, TrackKind, WatermarkMode};
use crate::process::hidden_command;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Video encoder for the export. Auto picks the best hardware encoder the
/// machine supports (NVENC, then QSV, then AMF) and falls back to the CPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HwEncoder {
    Auto,
    Nvenc,
    Qsv,
    Amf,
    Cpu,
    X265,
}

impl HwEncoder {
    pub fn id(self) -> &'static str {
        match self {
            HwEncoder::Auto => "auto",
            HwEncoder::Nvenc => "nvenc",
            HwEncoder::Qsv => "qsv",
            HwEncoder::Amf => "amf",
            HwEncoder::Cpu => "cpu",
            HwEncoder::X265 => "x265",
        }
    }

    /// Name shown in the export panel.
    pub fn label(self) -> &'static str {
        match self {
            HwEncoder::Auto => "Auto (detect)",
            HwEncoder::Nvenc => "NVIDIA NVENC",
            HwEncoder::Qsv => "Intel Quick Sync",
            HwEncoder::Amf => "AMD AMF",
            HwEncoder::Cpu => "CPU (x264)",
            HwEncoder::X265 => "CPU (x265)",
        }
    }

    pub fn is_hw(self) -> bool {
        matches!(self, HwEncoder::Nvenc | HwEncoder::Qsv | HwEncoder::Amf)
    }
}

/// Export speed: 0 Fast, 1 Balanced, 2 Best.
pub fn speed_name(speed: u8) -> &'static str {
    match speed {
        0 => "Fast",
        1 => "Balanced",
        _ => "Best",
    }
}

/// Encoder flags for one export. Quality stays at the chosen CRF/CQ level for
/// every speed; the speed setting changes the encoder preset and look-ahead.
/// Fast, Balanced and Best all use the same quality target, so no speed makes
/// the picture worse than the 0.4.3 CRF 16 / preset medium output.
pub fn encoder_args(enc: HwEncoder, speed: u8, crf: u8) -> Vec<String> {
    encoder_args_b(enc, speed, crf, 0.0)
}

/// Encoder flags with an optional target bitrate in Mbps. Bitrate 0 uses the
/// quality target only (CRF/CQ). A bitrate above 0 sets a video bitrate cap.
pub fn encoder_args_b(enc: HwEncoder, speed: u8, crf: u8, bitrate_mbps: f32) -> Vec<String> {
    let q = crf.clamp(0, 51);
    let sp = speed.min(2) as usize;
    let br = (bitrate_mbps.max(0.0) * 1000.0).round() as u32;
    let mut a: Vec<String> = Vec::new();
    let mut add = |parts: &[&str]| {
        for p in parts {
            a.push((*p).to_string());
        }
    };
    if br > 0 && matches!(enc, HwEncoder::Cpu | HwEncoder::X265) {
        let preset = ["veryfast", "medium", "slow"][sp];
        let codec = if enc == HwEncoder::X265 { "libx265" } else { "libx264" };
        let rate = format!("{br}k");
        let buf = format!("{}k", br * 2);
        add(&["-c:v", codec, "-preset", preset, "-b:v", &rate, "-maxrate", &rate, "-bufsize", &buf]);
        if enc == HwEncoder::X265 {
            add(&["-tag:v", "hvc1", "-pix_fmt", "yuv420p"]);
        } else {
            add(&["-profile:v", "high", "-pix_fmt", "yuv420p"]);
        }
        return a;
    }
    match enc {
        HwEncoder::Nvenc => {
            let preset = ["p3", "p5", "p7"][sp];
            let look = ["16", "32", "32"][sp];
            let qs = q.to_string();
            let b = if br > 0 { format!("{br}k") } else { "0".to_string() };
            add(&[
                "-c:v", "h264_nvenc", "-preset", preset, "-tune", "hq", "-rc", "vbr", "-cq", &qs,
                "-b:v", &b, "-spatial-aq", "1", "-temporal-aq", "1", "-rc-lookahead", look,
                "-profile:v", "high", "-pix_fmt", "yuv420p",
            ]);
            if br > 0 {
                let rate = format!("{br}k");
                let buf = format!("{}k", br * 2);
                add(&["-maxrate", &rate, "-bufsize", &buf]);
            }
        }
        HwEncoder::Qsv => {
            let preset = ["veryfast", "medium", "slow"][sp];
            let look = ["0", "1", "1"][sp];
            let qs = q.to_string();
            let rate = format!("{br}k");
            add(&["-c:v", "h264_qsv", "-preset", preset]);
            if br > 0 {
                let buf = format!("{}k", br * 2);
                add(&["-b:v", &rate, "-maxrate", &rate, "-bufsize", &buf]);
            } else {
                add(&["-global_quality", &qs]);
            }
            add(&["-look_ahead", look, "-profile:v", "high", "-pix_fmt", "nv12"]);
        }
        HwEncoder::Amf => {
            let quality = ["speed", "balanced", "quality"][sp];
            let qp_p = (q + 2).min(51).to_string();
            let qp_b = (q + 4).min(51).to_string();
            let qs = q.to_string();
            add(&["-c:v", "h264_amf", "-quality", quality]);
            if br > 0 {
                let rate = format!("{br}k");
                add(&["-rc", "vbr_peak", "-b:v", &rate]);
            } else {
                add(&["-rc", "cqp", "-qp_i", &qs, "-qp_p", &qp_p, "-qp_b", &qp_b]);
            }
            add(&["-profile:v", "high", "-pix_fmt", "yuv420p"]);
        }
        HwEncoder::X265 => {
            let preset = ["veryfast", "medium", "slow"][sp];
            let qs = q.to_string();
            add(&["-c:v", "libx265", "-preset", preset, "-crf", &qs, "-tag:v", "hvc1", "-pix_fmt", "yuv420p"]);
        }
        _ => {
            let preset = ["veryfast", "medium", "slow"][sp];
            let qs = q.to_string();
            add(&["-c:v", "libx264", "-preset", preset, "-crf", &qs, "-profile:v", "high", "-pix_fmt", "yuv420p"]);
        }
    }
    a
}

/// Probe one hardware encoder with a tiny two-frame encode. Real hardware is
/// tested, because a build can list an encoder that the machine cannot run.
fn probe_hw_encoder(ffmpeg: &Path, enc: HwEncoder) -> bool {
    let mut cmd = hidden_command(ffmpeg);
    cmd.args(["-hide_banner", "-v", "error", "-f", "lavfi", "-i", "color=c=black:s=256x144:r=30", "-frames:v", "2", "-an"]);
    cmd.args(encoder_args(enc, 1, 20));
    cmd.args(["-f", "null", "-"]);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    match cmd.spawn() {
        Ok(mut child) => child.wait().map(|s| s.success()).unwrap_or(false),
        Err(_) => false,
    }
}

/// Pick the best hardware encoder on this machine, or CPU when none works.
pub fn detect_hw_encoder(tools: &MediaTools) -> HwEncoder {
    for enc in [HwEncoder::Nvenc, HwEncoder::Qsv, HwEncoder::Amf] {
        if probe_hw_encoder(&tools.ffmpeg, enc) {
            return enc;
        }
    }
    HwEncoder::Cpu
}

/// 0.4.14 encoders this PC can really run: software x264, software x265
/// when the build has it, and each hardware encoder that passes a test encode.
pub fn supported_encoders(tools: &MediaTools) -> Vec<HwEncoder> {
    let mut out = vec![HwEncoder::Cpu];
    let mut cmd = hidden_command(&tools.ffmpeg);
    cmd.args(["-hide_banner", "-v", "error", "-f", "lavfi", "-i", "color=c=black:s=128x72:r=30", "-frames:v", "2", "-an"]);
    cmd.args(encoder_args(HwEncoder::X265, 0, 28));
    cmd.args(["-f", "null", "-"]);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if cmd.spawn().ok().and_then(|mut c| c.wait().ok()).map(|s| s.success()).unwrap_or(false) {
        out.push(HwEncoder::X265);
    }
    for enc in [HwEncoder::Nvenc, HwEncoder::Qsv, HwEncoder::Amf] {
        if probe_hw_encoder(&tools.ffmpeg, enc) {
            out.push(enc);
        }
    }
    out
}

/// 0.4.14 saved export preset: size, frame rate, quality and encoder choice.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportPreset {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_mbps: f32,
    pub crf: u8,
    pub encoder: String,
}

/// 0.4.14 named presets shown as a row in the export window.
#[derive(Clone, Copy, Debug)]
pub struct NamedPreset {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_mbps: f32,
    pub crf: u8,
}

pub const NAMED_PRESETS: [NamedPreset; 4] = [
    NamedPreset { name: "YouTube 1080p", width: 1920, height: 1080, fps: 30, bitrate_mbps: 12.0, crf: 20 },
    NamedPreset { name: "YouTube 4K", width: 3840, height: 2160, fps: 30, bitrate_mbps: 40.0, crf: 20 },
    NamedPreset { name: "Shorts / Reels", width: 1080, height: 1920, fps: 30, bitrate_mbps: 10.0, crf: 20 },
    NamedPreset { name: "WhatsApp small", width: 854, height: 480, fps: 30, bitrate_mbps: 2.0, crf: 26 },
];

/// Rough output size in megabytes before export. Uses the target bitrate when
/// set, else a plain bits-per-pixel estimate for the CRF value.
pub fn estimate_size_mb(opts: &ExportOptions, seconds: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let kbps = if opts.bitrate_mbps > 0.05 {
        opts.bitrate_mbps as f64 * 1000.0
    } else {
        let pixels = opts.width as f64 * opts.height as f64 * opts.fps.max(1) as f64;
        let crf = opts.crf.clamp(0, 51) as f64;
        let bpp = 0.085 * 0.62f64.powf((crf - 18.0) / 6.0);
        pixels * bpp / 1000.0
    };
    (kbps + 192.0) * seconds / 8.0 / 1024.0
}

pub fn encoder_by_id(id: &str) -> HwEncoder {
    match id {
        "nvenc" => HwEncoder::Nvenc,
        "qsv" => HwEncoder::Qsv,
        "amf" => HwEncoder::Amf,
        "cpu" => HwEncoder::Cpu,
        "x265" => HwEncoder::X265,
        _ => HwEncoder::Auto,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// H.264 quality. Lower is better quality. 16 is the high-quality default.
    pub crf: u8,
    /// 0 Fast, 1 Balanced, 2 Best.
    pub speed: u8,
    /// Encoder choice. Auto picks the best hardware encoder or the CPU.
    pub encoder: HwEncoder,
    /// 0.4.14 target video bitrate in Mbps. 0 uses CRF/CQ only.
    pub bitrate_mbps: f32,
}

impl ExportOptions {
    /// Keep the project's source resolution and frame rate.
    pub fn source(width: u32, height: u32, fps: u32) -> Self {
        Self { width, height, fps: fps.max(1), crf: 16, speed: 1, encoder: HwEncoder::Auto, bitrate_mbps: 0.0 }
    }
    pub fn hd720() -> Self {
        Self { width: 1280, height: 720, fps: 30, crf: 16, speed: 1, encoder: HwEncoder::Auto, bitrate_mbps: 0.0 }
    }
    pub fn hd1080() -> Self {
        Self { width: 1920, height: 1080, fps: 30, crf: 16, speed: 1, encoder: HwEncoder::Auto, bitrate_mbps: 0.0 }
    }
}

struct InputClip<'a> {
    clip: &'a crate::model::Clip,
    asset: &'a crate::model::Asset,
    video_input: usize,
    audio_input: Option<usize>,
    is_video: bool,
    mask_input: Option<usize>,
}

struct OverlayInput<'a> {
    overlay: &'a crate::model::Overlay,
    input: usize,
}

fn fmt(v: f64) -> String {
    format!("{v:.6}")
}

/// Render one overlay at one time to a full-frame transparent PNG. Preview and
/// export use the same `art` renderer, so styles, bubbles, effects and
/// keyframe animation match exactly.
fn save_overlay_png(
    path: &Path,
    overlay: &crate::model::Overlay,
    t_local: f64,
    w: u32,
    h: u32,
) -> Result<(), String> {
    let img = crate::art::render_overlay_frame(overlay, t_local, w, h);
    image::save_buffer_with_format(
        path,
        img.as_raw(),
        w,
        h,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("Could not write overlay image: {e}"))
}

/// Temp folder used for sticker images and text files during an export.
fn export_temp_dir(output: &Path) -> PathBuf {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in output.to_string_lossy().as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    std::env::temp_dir().join(format!("dogcut-export-{h:016x}"))
}


fn atempo_filters(speed: f32) -> Vec<String> {
    let mut s = speed.clamp(0.1, 8.0) as f64;
    let mut out = Vec::new();
    while s < 0.5 - 1e-6 {
        out.push("atempo=0.5".to_string());
        s /= 0.5;
    }
    while s > 2.0 + 1e-6 {
        out.push("atempo=2.0".to_string());
        s /= 2.0;
    }
    if (s - 1.0).abs() > 1e-4 {
        out.push(format!("atempo={s:.6}"));
    }
    out
}

fn fade_at(clip: &crate::model::Clip, timeline_time: f64) -> f32 {
    let local = timeline_time - clip.start;
    let remaining = clip.end() - timeline_time;
    // Same 45 percent cap as the ffmpeg fade filters and the preview.
    let cap = clip.duration as f32 * 0.45;
    let fi = clip.fade_in.min(cap);
    let fo = clip.fade_out.min(cap);
    let mut f = 1.0f32;
    if fi > 0.001 && local < fi as f64 {
        f = f.min((local / fi as f64).clamp(0.0, 1.0) as f32);
    }
    if fo > 0.001 && remaining < fo as f64 {
        f = f.min((remaining / fo as f64).clamp(0.0, 1.0) as f32);
    }
    f
}

/// Apply the pure-Rust keyer to every frame of one clip and write a temporary
/// QuickTime Animation (qtrle) file with alpha. Streaming keeps memory low:
/// only one frame is held in RAM at a time.
fn render_keyed_clip(
    tools: &MediaTools,
    clip: &crate::model::Clip,
    asset: &crate::model::Asset,
    fps: u32,
    tmp_dir: &Path,
    index: usize,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
    let out_path = tmp_dir.join(format!("keyed-{index}.mov"));
    let src_len = clip.source_span().max(0.02);
    let src_w = asset.width.max(2);
    let src_h = asset.height.max(2);
    let dw = (src_w & !1).max(2);
    let dh = (src_h & !1).max(2);
    let mut vf = format!("fps={fps}");
    if dw != src_w || dh != src_h {
        vf.push_str(&format!(",scale={dw}:{dh}:flags=bicubic"));
    }
    let mut dcmd = hidden_command(&tools.ffmpeg);
    dcmd.args(["-y", "-v", "error"]);
    if asset.is_image {
        dcmd.args(["-loop", "1", "-framerate", &fps.to_string(), "-t", &fmt(src_len)]);
    } else {
        dcmd.args(["-ss", &fmt(clip.in_point), "-t", &fmt(src_len)]);
    }
    dcmd.arg("-i")
        .arg(&asset.path)
        .args(["-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut decoder = dcmd
        .spawn()
        .map_err(|e| format!("Could not start ffmpeg for the removal tool: {e}"))?;

    let mut ecmd = hidden_command(&tools.ffmpeg);
    ecmd.args([
        "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s",
        &format!("{dw}x{dh}"), "-r", &fps.to_string(), "-i", "pipe:0", "-an", "-c:v", "qtrle",
        "-pix_fmt", "argb",
    ])
    .arg(&out_path)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    let mut encoder = match ecmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = decoder.kill();
            let _ = decoder.wait();
            return Err(format!("Could not start the export writer: {e}"));
        }
    };
    let mut d_out = decoder.stdout.take().ok_or("No decoder output.")?;
    let mut e_in = encoder.stdin.take().ok_or("No encoder input.")?;
    let frame_bytes = (dw as usize) * (dh as usize) * 4;
    let mut buf = vec![0u8; frame_bytes];
    let mut frame_idx = 0u64;
    let mut io_error: Option<String> = None;
    loop {
        let mut filled = 0usize;
        while filled < frame_bytes {
            match d_out.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) => {
                    io_error = Some(format!("Could not read frame for the removal tool: {e}"));
                    break;
                }
            }
        }
        if io_error.is_some() || filled < frame_bytes {
            break;
        }
        apply_keyer_full(
            &mut buf,
            dw,
            dh,
            clip.key_mode,
            clip.key_color,
            clip.key_tolerance,
            clip.key_feather,
            clip.key_spill,
            clip.key_shrink,
        );
        crate::tools::apply_adjust_rgba(&mut buf, dw, dh, clip);
        let t_line = clip.start + crate::tools::local_for_source_offset(clip, frame_idx as f64 / fps as f64);
        let ff = fade_at(clip, t_line);
        if ff < 0.999 {
            for px in buf.as_chunks_mut::<4>().0 {
                px[3] = (px[3] as f32 * ff).round().clamp(0.0, 255.0) as u8;
            }
        }
        if let Err(e) = e_in.write_all(&buf) {
            io_error = Some(format!("Could not write frame for the removal tool: {e}"));
            break;
        }
        frame_idx += 1;
    }
    drop(e_in);
    drop(d_out);
    let d_out_res = decoder.wait_with_output();
    let e_res = encoder.wait_with_output();
    if let Some(e) = io_error {
        return Err(e);
    }
    match d_out_res {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return Err(format!("Removal tool could not read the clip: {tail}"));
        }
        Err(e) => return Err(format!("Removal tool decoder failed: {e}")),
    }
    match e_res {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return Err(format!("Removal tool could not write the clip: {tail}"));
        }
        Err(e) => return Err(format!("Removal tool writer failed: {e}")),
    }
    Ok(out_path)
}

/// 0.3.3: apply colour filters and video effects to every frame of one clip
/// with the same Rust code the preview uses, and write a temporary QuickTime
/// Animation (qtrle) file with alpha. Streaming keeps memory low: one frame
/// in RAM at a time. Speed and speed curves are remapped in the decode step.
fn render_fx_clip(
    tools: &MediaTools,
    clip: &crate::model::Clip,
    asset: &crate::model::Asset,
    fps: u32,
    tmp_dir: &Path,
    index: usize,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
    let out_path = tmp_dir.join(format!("fx-{index}.mov"));
    let src_len = clip.source_span().max(0.02);
    let src_w = asset.width.max(2);
    let src_h = asset.height.max(2);
    let dw = (src_w & !1).max(2);
    let dh = (src_h & !1).max(2);
    let speed = clip.speed.clamp(0.05, 10.0);
    let mut vf = String::new();
    if clip.speed_curve != 0 {
        vf.push_str("setpts=PTS-STARTPTS");
        if let Some(expr) = crate::tools::video_remap_expr(clip, src_len) {
            vf.push_str(&format!(",setpts='({expr})/TB'"));
        }
        vf.push_str(&format!(",fps={fps}"));
    } else {
        if (speed - 1.0).abs() > 1e-3 {
            vf.push_str(&format!("setpts=(PTS-STARTPTS)/{speed:.6}"));
        } else {
            vf.push_str("setpts=PTS-STARTPTS");
        }
        vf.push_str(&format!(",fps={fps}"));
    }
    if dw != src_w || dh != src_h {
        vf.push_str(&format!(",scale={dw}:{dh}:flags=bicubic"));
    }
    let mut dcmd = hidden_command(&tools.ffmpeg);
    dcmd.args(["-y", "-v", "error"]);
    if asset.is_image {
        dcmd.args(["-loop", "1", "-framerate", &fps.to_string(), "-t", &fmt(src_len)]);
    } else {
        dcmd.args(["-ss", &fmt(clip.in_point), "-t", &fmt(src_len)]);
    }
    dcmd.arg("-i")
        .arg(&asset.path)
        .args(["-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut decoder = dcmd
        .spawn()
        .map_err(|e| format!("Could not start ffmpeg for the effect pass: {e}"))?;

    let mut ecmd = hidden_command(&tools.ffmpeg);
    ecmd.args([
        "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s",
        &format!("{dw}x{dh}"), "-r", &fps.to_string(), "-i", "pipe:0", "-an", "-c:v", "qtrle",
        "-pix_fmt", "argb",
    ])
    .arg(&out_path)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    let mut encoder = match ecmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = decoder.kill();
            let _ = decoder.wait();
            return Err(format!("Could not start the export writer: {e}"));
        }
    };
    let mut d_out = decoder.stdout.take().ok_or("No decoder output.")?;
    let mut e_in = encoder.stdin.take().ok_or("No encoder input.")?;
    let frame_bytes = (dw as usize) * (dh as usize) * 4;
    let mut buf = vec![0u8; frame_bytes];
    let mut frame_idx = 0u64;
    let mut io_error: Option<String> = None;
    loop {
        let mut filled = 0usize;
        while filled < frame_bytes {
            match d_out.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) => {
                    io_error = Some(format!("Could not read frame for the effect pass: {e}"));
                    break;
                }
            }
        }
        if io_error.is_some() || filled < frame_bytes {
            break;
        }
        if clip.key_mode != KeyMode::None {
            apply_keyer_full(
                &mut buf,
                dw,
                dh,
                clip.key_mode,
                clip.key_color,
                clip.key_tolerance,
                clip.key_feather,
                clip.key_spill,
                clip.key_shrink,
            );
        }
        crate::tools::apply_adjust_rgba(&mut buf, dw, dh, clip);
        if clip.stabilize > 0.01 {
            if let Some(mut img) = image::RgbaImage::from_raw(dw, dh, buf.clone()) {
                crate::tools::apply_stabilize_rgba(&mut img, clip.stabilize);
                buf = img.into_raw();
            }
        }
        if clip.filter_id != 0 && clip.filter_strength > 0.001 {
            crate::filters::apply_filter_rgba(&mut buf, clip.filter_id, clip.filter_strength);
        }
        if clip.effect_id != 0 && clip.effect_intensity > 0.001 {
            let mut img = image::RgbaImage::from_raw(dw, dh, buf).ok_or("Bad effect frame.")?;
            let t_local = (crate::tools::local_for_source_offset(clip, 0.0) + frame_idx as f64 / fps as f64) as f32;
            crate::effects::apply_effect(&mut img, clip.effect_id, t_local, clip.effect_intensity, clip.effect_speed);
            buf = img.into_raw();
        }
        if let Err(e) = e_in.write_all(&buf) {
            io_error = Some(format!("Could not write frame for the effect pass: {e}"));
            break;
        }
        frame_idx += 1;
    }
    drop(e_in);
    drop(d_out);
    let d_out_res = decoder.wait_with_output();
    let e_res = encoder.wait_with_output();
    if let Some(e) = io_error {
        return Err(e);
    }
    match d_out_res {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return Err(format!("Effect pass could not read the clip: {tail}"));
        }
        Err(e) => return Err(format!("Effect pass decoder failed: {e}")),
    }
    match e_res {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return Err(format!("Effect pass could not write the clip: {tail}"));
        }
        Err(e) => return Err(format!("Effect pass writer failed: {e}")),
    }
    Ok(out_path)
}

/// Build the ffmpeg command for the current timeline. Video tracks are layered
/// from bottom to top; all audio tracks are mixed together. The original files
/// are read at full quality and the output keeps the source resolution and
/// frame rate (unless a different size was chosen). No logo, no watermark and
/// no metadata are added.
/// Which option the installed FFmpeg uses to read a filter graph from a file.
/// FFmpeg 7 and newer accept `-/filter_complex`. FFmpeg 9 removed the old
/// `-filter_complex_script` name, while FFmpeg 5 and 6 only know the old name.
/// Test the binary with a tiny graph once and remember the answer.
fn filter_script_flag(ffmpeg: &Path) -> &'static str {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, &'static str>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock() {
        if let Some(flag) = map.get(ffmpeg) {
            return flag;
        }
    }
    let script = std::env::temp_dir().join(format!("dogcut-flag-check-{}.txt", std::process::id()));
    let _ = std::fs::write(&script, "[0:a]anull[a]");
    let works = |flag: &str| -> bool {
        match hidden_command(ffmpeg)
            .args(["-hide_banner", "-v", "error", "-f", "lavfi", "-i", "anullsrc=d=0.05"])
            .arg(flag)
            .arg(&script)
            .args(["-map", "[a]", "-f", "null", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            Ok(st) => st.success(),
            Err(_) => false,
        }
    };
    let flag = if works("-/filter_complex") {
        "-/filter_complex"
    } else if works("-filter_complex_script") {
        "-filter_complex_script"
    } else {
        "-/filter_complex"
    };
    let _ = std::fs::remove_file(&script);
    if let Ok(mut map) = cache.lock() {
        map.insert(ffmpeg.to_path_buf(), flag);
    }
    flag
}

pub fn build_export_command(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
) -> Result<Command, String> {
    build_export_command_inner(tools, project, opts, output, false)
}

fn build_export_command_inner(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
    intermediate: bool,
) -> Result<Command, String> {
    let total = project.total_duration();
    if total <= 0.05 {
        return Err("The timeline is empty.".into());
    }
    let w = opts.width.max(16);
    let h = opts.height.max(16);
    let fps = opts.fps.max(1);
    // Use an absolute output path, because FFmpeg may run from the temp folder
    // to keep overlay file paths short and free of drive letters.
    let output_abs = if output.is_absolute() {
        output.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(output)
    };
    let tmp_dir = export_temp_dir(&output_abs);
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let mut need_temp_cwd = false;
    let mut keyed_index = 0usize;

    let mut args: Vec<String> = vec!["-y".into(), "-hide_banner".into(), "-v".into(), "error".into()];
    // Input 0: black canvas for the whole timeline.
    args.push("-f".into());
    args.push("lavfi".into());
    args.push("-t".into());
    args.push(fmt(total));
    args.push("-i".into());
    let canvas_color = if project.bg_mode == 1 {
        format!("0x{:02x}{:02x}{:02x}", project.bg_color[0], project.bg_color[1], project.bg_color[2])
    } else {
        "black".into()
    };
    args.push(format!("color=c={canvas_color}:s={w}x{h}:r={fps}"));

    let mut clips: Vec<InputClip> = Vec::new();
    let mut next_input = 1usize;

    // 0.4.10 mixer: any solo track silences the other tracks. Master and
    // track volumes are applied to every clip's audio below.
    let any_solo = project.tracks.iter().any(|t| t.solo && !t.hidden && !t.muted);
    let master_vol = project.master_volume.clamp(0.0, 2.0);
    // Video clips, ordered by track (bottom first), then start time.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden) {
        let audio_on = !track.muted && (!any_solo || track.solo);
        let mut ordered: Vec<&crate::model::Clip> = track.clips.iter().collect();
        ordered.sort_by(|a, b| a.start.total_cmp(&b.start));
        for clip in ordered {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if asset.kind != TrackKind::Video {
                continue;
            }
            let src_len = clip.source_span().max(0.02);
            if clip.has_panel_fx() {
                // 0.3.3 filters and effects: a Rust picture pass (with the
                // keyer and adjust tools when on) makes a temporary clip with
                // alpha, then FFmpeg composites it. Audio stays original.
                let mov = render_fx_clip(tools, clip, asset, fps, &tmp_dir, keyed_index)?;
                keyed_index += 1;
                args.push("-i".into());
                args.push(mov.to_string_lossy().to_string());
                let vi = next_input;
                next_input += 1;
                let mut ai = None;
                if asset.has_audio && audio_on {
                    args.push("-ss".into());
                    args.push(fmt(clip.in_point));
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                    ai = Some(next_input);
                    next_input += 1;
                }
                clips.push(InputClip { clip, asset, video_input: vi, audio_input: ai, is_video: true, mask_input: None });
            } else if clip.key_mode != KeyMode::None {
                // Pure-Rust keyer: make a temporary clip with alpha, then let
                // FFmpeg composite it. Audio stays in the original file.
                let mov = render_keyed_clip(tools, clip, asset, fps, &tmp_dir, keyed_index)?;
                keyed_index += 1;
                args.push("-i".into());
                args.push(mov.to_string_lossy().to_string());
                let vi = next_input;
                next_input += 1;
                let mut ai = None;
                if asset.has_audio && audio_on {
                    args.push("-ss".into());
                    args.push(fmt(clip.in_point));
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                    ai = Some(next_input);
                    next_input += 1;
                }
                clips.push(InputClip { clip, asset, video_input: vi, audio_input: ai, is_video: true, mask_input: None });
            } else {
                if asset.is_image {
                    args.push("-loop".into());
                    args.push("1".into());
                    args.push("-framerate".into());
                    args.push(fps.to_string());
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                } else {
                    args.push("-ss".into());
                    args.push(fmt(clip.in_point));
                    args.push("-t".into());
                    args.push(fmt(src_len));
                    args.push("-i".into());
                    args.push(asset.path.to_string_lossy().to_string());
                }
                let vi = next_input;
                next_input += 1;
                clips.push(InputClip {
                    clip,
                    asset,
                    video_input: vi,
                    audio_input: if asset.has_audio && audio_on { Some(vi) } else { None },
                    is_video: true,
                    mask_input: None,
                });
            }
        }
    }
    // Audio-only clips.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Audio && !t.muted && !t.hidden && (!any_solo || t.solo)) {
        let mut ordered: Vec<&crate::model::Clip> = track.clips.iter().collect();
        ordered.sort_by(|a, b| a.start.total_cmp(&b.start));
        for clip in ordered {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if !asset.has_audio {
                continue;
            }
            let src_len = clip.source_span().max(0.02);
            args.push("-ss".into());
            args.push(fmt(clip.in_point));
            args.push("-t".into());
            args.push(fmt(src_len));
            args.push("-i".into());
            args.push(asset.path.to_string_lossy().to_string());
            clips.push(InputClip {
                clip,
                asset,
                video_input: next_input,
                audio_input: Some(next_input),
                is_video: false,
                mask_input: None,
            });
            next_input += 1;
        }
    }

    // 0.3.2 mask mattes: one cached gray PNG per masked clip, built once.
    for c in clips.iter_mut() {
        if !c.is_video || c.clip.mask_shape == 0 {
            continue;
        }
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
        let name = format!("mask-{}.png", c.clip.id);
        let ok = crate::tools::write_mask_png(c.clip, w, h, &tmp_dir.join(&name))?;
        if ok {
            args.push("-loop".into());
            args.push("1".into());
            args.push("-framerate".into());
            args.push(fps.to_string());
            args.push("-t".into());
            args.push(fmt(c.clip.duration.max(0.04)));
            args.push("-i".into());
            args.push(name);
            c.mask_input = Some(next_input);
            next_input += 1;
            need_temp_cwd = true;
        }
    }

    // Overlays (stickers, text, captions) are rendered by the shared `art`
    // renderer into full-frame transparent PNGs. Animated overlays (with
    // keyframes) become a PNG sequence so the motion matches the preview.
    let mut overlay_inputs: Vec<OverlayInput> = Vec::new();
    let active_overlays: Vec<&crate::model::Overlay> = project
        .overlays
        .iter()
        .filter(|o| o.duration > 0.05 && (o.kind == OverlayKind::Sticker || !o.text.trim().is_empty()))
        .collect();
    if !active_overlays.is_empty() {
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
        for (i, overlay) in active_overlays.iter().enumerate() {
            if crate::art::has_animation(overlay) || crate::anim::overlay_has_anim(overlay) {
                let frames = ((overlay.duration * fps as f64).ceil() as usize).max(1);
                for fi in 0..frames {
                    let t_local = fi as f64 / fps as f64;
                    let name = format!("overlay-{i}-{fi:05}.png");
                    save_overlay_png(&tmp_dir.join(&name), overlay, t_local, w, h)?;
                }
                args.push("-framerate".into());
                args.push(fps.to_string());
                args.push("-start_number".into());
                args.push("0".into());
                args.push("-i".into());
                args.push(format!("overlay-{i}-%05d.png"));
            } else {
                let file = format!("overlay-{i}.png");
                save_overlay_png(&tmp_dir.join(&file), overlay, 0.0, w, h)?;
                args.push("-loop".into());
                args.push("1".into());
                args.push("-framerate".into());
                args.push(fps.to_string());
                args.push("-t".into());
                args.push(fmt(overlay.duration));
                args.push("-i".into());
                args.push(file);
            }
            overlay_inputs.push(OverlayInput { overlay, input: next_input });
            next_input += 1;
            need_temp_cwd = true;
        }
    }

    let mut filters: Vec<String> = Vec::new();

    // --- Video composite ---
    let video_count = clips.iter().filter(|c| c.is_video).count();
    let mut bg = "bg0".to_string();
    filters.push("[0:v]format=yuva444p[bg0]".to_string());
    let mut vn = 0usize;
    for c in clips.iter().filter(|c| c.is_video) {
        let clip = c.clip;
        let asset = c.asset;
        let speed = clip.speed.clamp(0.05, 10.0);
        let src_len = clip.source_span().max(0.02);
        let cell_box = if clip.layout_cell[2] > 0.001 && clip.layout_cell[3] > 0.001 {
            Some(crate::layouts::cell_pixels(clip.layout_cell, w, h))
        } else {
            None
        };
        let mut chain: Vec<String> = Vec::new();
        chain.push(format!("trim=duration={}", fmt(src_len)));
        if clip.reverse && !asset.is_image {
            // Simple reverse: play the trimmed source span backwards.
            chain.push("reverse".into());
        }
        // Crop box, flips and quarter turns on the source frame. Same order
        // as the preview: crop, flip, then rotate.
        if clip.crop_on {
            let cw = clip.crop_w.clamp(0.05, 1.0);
            let ch = clip.crop_h.clamp(0.05, 1.0);
            let cx = clip.crop_x.clamp(0.0, 1.0);
            let cy = clip.crop_y.clamp(0.0, 1.0);
            chain.push(format!("crop=iw*{cw:.6}:ih*{ch:.6}:iw*{cx:.6}:ih*{cy:.6}"));
        }
        if clip.flip_h {
            chain.push("hflip".into());
        }
        if clip.flip_v {
            chain.push("vflip".into());
        }
        match clip.rotate90 % 4 {
            1 => chain.push("transpose=1".into()),
            2 => chain.push("transpose=1,transpose=1".into()),
            3 => chain.push("transpose=2".into()),
            _ => {}
        }
        let curve_on = clip.speed_curve != 0;
        if curve_on {
            chain.push("setpts=PTS-STARTPTS".into());
            if let Some(expr) = crate::tools::video_remap_expr(clip, src_len) {
                chain.push(format!("setpts='({expr})/TB'"));
            }
            // A curve needs frame resampling to the timeline rate.
            chain.push(format!("fps={fps}"));
        } else {
            if (speed - 1.0).abs() > 1e-3 {
                chain.push(format!("setpts=(PTS-STARTPTS)/{speed:.6}"));
            } else {
                chain.push("setpts=PTS-STARTPTS".into());
            }
            // Only resample when the source rate does not match the target rate.
            if asset.fps > 0.0 && (asset.fps - fps as f64).abs() > 0.05 {
                chain.push(format!("fps={fps}"));
            }
        }
        // Only scale when the source size does not match the target size.
        // A crop, flip or quarter turn always goes through the scale step.
        let dims_match = !clip.has_source_xform() && asset.width == w && asset.height == h;
        if let Some((_, _, bw, bh)) = cell_box {
            // 0.4.9 split screen box: Fit letterboxes inside the box, Fill
            // covers the box and crops the extra.
            if clip.fit {
                chain.push(format!(
                    "scale={bw}:{bh}:flags=lanczos:force_original_aspect_ratio=decrease:force_divisible_by=2"
                ));
                chain.push(format!("pad={bw}:{bh}:(ow-iw)/2:(oh-ih)/2:black"));
            } else {
                chain.push(format!(
                    "scale={bw}:{bh}:flags=lanczos:force_original_aspect_ratio=increase:force_divisible_by=2"
                ));
                chain.push(format!("crop={bw}:{bh}"));
            }
        } else if !dims_match {
            if clip.fit {
                // Fit: keep the whole picture inside the canvas with bars.
                chain.push(format!(
                    "scale={w}:{h}:flags=lanczos:force_original_aspect_ratio=decrease:force_divisible_by=2"
                ));
            } else {
                // Fill: cover the canvas, then crop from the centre.
                chain.push(format!(
                    "scale={w}:{h}:flags=lanczos:force_original_aspect_ratio=increase:force_divisible_by=2"
                ));
                chain.push(format!("crop={w}:{h}"));
            }
        }
        // Fit with the default blurred canvas: split the clip stream so a
        // blurred cover-size copy can serve as its backdrop.
        let used_prefix = format!("[{}:v]", c.video_input);
        let fit_bg = if clip.fit && project.bg_mode == 0 {
            let raw = format!("fitraw{vn}");
            let fg = format!("fitfg{vn}");
            filters.push(format!("{used_prefix}split=2[{fg}][{raw}]"));
            Some(raw)
        } else {
            None
        };
        let input_prefix = if fit_bg.is_some() { format!("[fitfg{vn}]") } else { used_prefix };
        let mut cur_label = String::new();
        if let Some(mi) = c.mask_input {
            filters.push(format!("{input_prefix}{}[mbase{vn}]", chain.join(",")));
            chain.clear();
            let mat = format!("mask{vn}");
            filters.push(format!(
                "[{mi}:v]format=gray,trim=duration={},setpts=PTS-STARTPTS[{mat}]",
                fmt(clip.duration.max(0.04))
            ));
            filters.push(format!("[mbase{vn}][{mat}]alphamerge[msk{vn}]"));
            cur_label = format!("msk{vn}");
        }
        let scale = clip.scale.clamp(0.05, 4.0);
        if cell_box.is_none() && clip.keyframes.is_empty() && (scale - 1.0).abs() > 0.001 {
            chain.push(format!("scale=iw*{scale:.6}:ih*{scale:.6}:flags=lanczos"));
        }
        let keyed = clip.key_mode != KeyMode::None || clip.has_panel_fx();
        if !keyed {
            chain.extend(crate::tools::adjust_filters(clip));
            if !clip.has_panel_fx() {
                chain.extend(crate::tools::video_tool_filters(clip));
            }
        }
        // --- 0.3.1 clip animations (same engine as the preview) ---
        let anim_on = crate::anim::clip_has_anim(clip);
        let t_in = "t".to_string();
        let t_ov = format!("(t-{:.6})", clip.start);
        let mut at = AnimTerms::default();
        let mut at_ov = AnimTerms::default();
        if anim_on {
            collect_clip_terms(clip, &t_in, &mut at);
            collect_clip_terms(clip, &t_ov, &mut at_ov);
            if let Some(b) = at.sum(&at.bright) {
                chain.push(format!("eq=brightness='clip({b},-1,1)':eval=frame"));
            }
            if let Some(h) = at.sum(&at.hue) {
                chain.push(format!("hue=h='{h}'"));
            }
        }
        let has_wipe = !at.wipes.is_empty();
        let static_rot = if cell_box.is_some() { 0.0 } else { clip.rotation };
        let rot_deg = if cell_box.is_some() { None } else { at.sum(&at.rot) };
        if has_wipe || rot_deg.is_some() || static_rot.abs() > 0.01 || (!clip.keyframes.is_empty() && cell_box.is_none()) {
            chain.push("format=rgba".into());
        }
        // Split the chain around the wipe masks (each wipe needs its own
        // black/white mask stream at the canvas size).
        let mut pending_chain: Vec<String> = std::mem::take(&mut chain);
        let mut stage = 0usize;
        if has_wipe {
            if cur_label.is_empty() {
                filters.push(format!(
                    "{input_prefix}{}[an{vn}a]",
                    pending_chain.join(",")
                ));
            } else {
                filters.push(format!(
                    "[{cur_label}]{}[an{vn}a]",
                    pending_chain.join(",")
                ));
            }
            pending_chain.clear();
            cur_label = format!("an{vn}a");
            for (k, (dir, s_expr)) in at.wipes.iter().enumerate() {
                let wm = format!("wm{vn}_{k}");
                let mb = format!("mb{vn}_{k}");
                let mw = format!("mw{vn}_{k}");
                let (sw, sh, ox, oy) = match *dir {
                    1 => (
                        format!("max(2,trunc({w}*{s_expr}/2)*2)"),
                        format!("{h}"),
                        "0".to_string(),
                        "0".to_string(),
                    ),
                    2 => (
                        format!("max(2,trunc({w}*{s_expr}/2)*2)"),
                        format!("{h}"),
                        format!("{w}-max(2,trunc({w}*{s_expr}/2)*2)"),
                        "0".to_string(),
                    ),
                    3 => (
                        format!("{w}"),
                        format!("max(2,trunc({h}*{s_expr}/2)*2)"),
                        "0".to_string(),
                        "0".to_string(),
                    ),
                    _ => (
                        format!("{w}"),
                        format!("max(2,trunc({h}*{s_expr}/2)*2)"),
                        "0".to_string(),
                        format!("{h}-max(2,trunc({h}*{s_expr}/2)*2)"),
                    ),
                };
                let dur = clip.duration;
                filters.push(format!(
                    "color=c=black:s={w}x{h}:r={fps}:d={dur:.4},format=gray[{mb}]"
                ));
                filters.push(format!(
                    "color=c=white:s={w}x{h}:r={fps}:d={dur:.4},format=gray,scale=w='{sw}':h='{sh}':eval=frame:flags=bilinear[{mw}]"
                ));
                filters.push(format!(
                    "[{mb}][{mw}]overlay=x='{ox}':y='{oy}':eof_action=repeat:shortest=1,format=gray[{wm}]"
                ));
                let next = format!("an{vn}b{stage}");
                filters.push(format!("[{cur_label}][{wm}]alphamerge[{next}]"));
                cur_label = next;
                stage += 1;
            }
            let tail = tail_build(
                clip,
                keyed,
                &at,
                static_rot,
                h,
                fps,
                &tmp_dir,
                vn,
                &mut need_temp_cwd,
            )?;
            filters.push(format!("[{cur_label}]{}[v{vn}]", tail.join(",")));
        } else {
            pending_chain.extend(tail_build(
                clip,
                keyed,
                &at,
                static_rot,
                h,
                fps,
                &tmp_dir,
                vn,
                &mut need_temp_cwd,
            )?);
            if cur_label.is_empty() {
                filters.push(format!(
                    "{input_prefix}{}[v{vn}]",
                    pending_chain.join(",")
                ));
            } else {
                filters.push(format!(
                    "[{cur_label}]{}[v{vn}]",
                    pending_chain.join(",")
                ));
            }
        }
        // Blurred backdrop behind a Fit clip, aligned to the clip start and
        // active only while the clip shows.
        if let Some(raw) = fit_bg {
            let bl = format!("fitbg{vn}");
            let sigma = (h as f32 / 36.0).clamp(8.0, 40.0);
            filters.push(format!(
                "[{raw}]trim=duration={},setpts=PTS+{}/TB,scale={w}:{h}:flags=lanczos:force_original_aspect_ratio=increase:force_divisible_by=2,crop={w}:{h},gblur=sigma={sigma:.2},eq=brightness=-0.12[{bl}]",
                fmt(src_len),
                fmt(clip.start)
            ));
            let covered = format!("bgf{vn}");
            filters.push(format!(
                "[{bg}][{bl}]overlay=x=0:y=0:eof_action=pass:shortest=0:format=yuv444[{covered}]"
            ));
            bg = covered;
        }
        let next_bg = format!("bg{}", vn + 1);
        let kf_var = format!("(t-{:.6})", clip.start);
        let kx = kf_expr(clip, &kf_var, |k| k.x).unwrap_or_else(|| format!("{:.6}", clip.pos_x));
        let ky = kf_expr(clip, &kf_var, |k| k.y).unwrap_or_else(|| format!("{:.6}", clip.pos_y));
        let (pos_x, pos_y) = if let Some((bx, by, _, _)) = cell_box {
            (format!("{bx}"), format!("{by}"))
        } else {
            let px = match at_ov.sum(&at_ov.dx) {
                Some(dx) => format!("(main_w-overlay_w)/2+({kx})*main_w+({dx})*main_w"),
                None => format!("(main_w-overlay_w)/2+({kx})*main_w"),
            };
            let py = match at_ov.sum(&at_ov.dy) {
                Some(dy) => format!("(main_h-overlay_h)/2+({ky})*main_h+({dy})*main_h"),
                None => format!("(main_h-overlay_h)/2+({ky})*main_h"),
            };
            (px, py)
        };
        if clip.blend == 1 || clip.blend == 2 {
            // Blend modes: put the placed clip on a neutral full canvas, then
            // blend that canvas with the layer below. Outside the clip the
            // canvas is neutral (black for screen, white for multiply).
            let base_col = if clip.blend == 2 { "white" } else { "black" };
            let mode = if clip.blend == 2 { "multiply" } else { "screen" };
            let bb = format!("bb{vn}");
            let bt = format!("bt{vn}");
            let cn0 = format!("bcn0{vn}");
            let cn = format!("bcn{vn}");
            filters.push(format!("[{bg}]format=yuva444p,split[{bb}][{bt}]"));
            filters.push(format!("[{bt}]nullsink"));
            filters.push(format!(
                "color=c={base_col}:s={w}x{h}:r={fps}:d={:.4},format=rgba,setpts=PTS-STARTPTS[{cn0}]",
                total.max(clip.duration)
            ));
            filters.push(format!(
                "[{cn0}][v{vn}]overlay=x='{pos_x}':y='{pos_y}':eof_action=pass:shortest=0:format=yuv444[{cn}]"
            ));
            filters.push(format!(
                "[{bb}][{cn}]blend=all_mode={mode}:all_opacity=1:shortest=0[{next_bg}]"
            ));
        } else {
            filters.push(format!(
                "[{bg}][v{vn}]overlay=x='{pos_x}':y='{pos_y}':eof_action=pass:shortest=0:format=yuv444[{next_bg}]"
            ));
        }
        bg = next_bg;
        vn += 1;
    }
    let _ = video_count;
    // Make sure the base has the working pixel format even with no video clips.
    let mut base_label = bg.clone();
    if vn == 0 {
        filters.push("[bg0]format=yuv444[bgbase]".into());
        base_label = "bgbase".into();
    }

    // Watermark remover on the fixed box, after the video layers and before
    // text and sticker overlays so our own overlays stay visible.
    let wm_mode = if project.watermark_enabled { project.watermark_mode } else { WatermarkMode::Off };
    if wm_mode != WatermarkMode::Off {
        let (mx, my, mw, mh) = watermark_rect(project.watermark_box, w, h);
        let old = base_label.clone();
        match wm_mode {
            WatermarkMode::Off => {}
            WatermarkMode::Delogo => {
                let dx = mx.clamp(1, w.saturating_sub(4).max(1));
                let dy = my.clamp(1, h.saturating_sub(4).max(1));
                let dw = mw.min(w.saturating_sub(dx + 1)).max(2);
                let dh = mh.min(h.saturating_sub(dy + 1)).max(2);
                filters.push(format!(
                    "[{old}]format=yuv420p,delogo=x={dx}:y={dy}:w={dw}:h={dh}:show=0[bgwm]"
                ));
                base_label = "bgwm".into();
            }
            WatermarkMode::Blur | WatermarkMode::Clone => {
                let clone_rect = if wm_mode == WatermarkMode::Clone {
                    clone_source_rect(mx, my, mw, mh, w, h)
                } else {
                    None
                };
                filters.push(format!("[{old}]format=yuv420p,split[wma][wmb]"));
                match clone_rect {
                    Some((sx, sy)) => {
                        filters.push(format!("[wmb]crop={mw}:{mh}:{sx}:{sy}[wmp]"));
                    }
                    None => {
                        // Blur the whole frame, then take the box from the
                        // blurred copy. Nearby colours outside the box mix into
                        // the fill, so a solid watermark does not stay white.
                        // Keep the radius valid for half-size yuv420p chroma.
                        let r = mw.max(mh)
                            .clamp(8, 48)
                            .min((w.min(h) / 4).max(1));
                        filters.push(format!(
                            "[wmb]boxblur={r}:2,crop={mw}:{mh}:{mx}:{my}[wmp]"
                        ));
                    }
                }
                filters.push(format!("[wma][wmp]overlay={mx}:{my}[bgwm]"));
                base_label = "bgwm".into();
            }
        }
    }

    // Sticker, text and caption overlays (full-frame PNGs at 0,0).
    for (sn, st) in overlay_inputs.iter().enumerate() {
        let overlay = st.overlay;
        filters.push(format!(
            "[{}:v]format=rgba,setpts=PTS-STARTPTS+{}/TB[st{sn}]",
            st.input,
            fmt(overlay.start)
        ));
        let next_bg = format!("bg_s{}", sn + 1);
        filters.push(format!(
            "[{base_label}][st{sn}]overlay=x=0:y=0:eof_action=pass:shortest=0:format=yuv444[{next_bg}]"
        ));
        base_label = next_bg;
    }
    filters.push(format!("[{base_label}]format=yuv420p[vout]"));

    // --- Audio mix ---
    // Voice clips duck music that has Ducking on.
    let mut voice_spans: Vec<(u64, f64, f64)> = Vec::new();
    for track in project.tracks.iter().filter(|t| !t.hidden && !t.muted && (!any_solo || t.solo)) {
        for clip in &track.clips {
            if clip.muted || (clip.volume <= 0.0001 && clip.keyframes.is_empty()) {
                continue;
            }
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if asset.kind != TrackKind::Video && asset.kind != TrackKind::Audio {
                continue;
            }
            if crate::model::is_voice_clip(&asset.name, clip.voice_boost) {
                voice_spans.push((clip.id, clip.start, clip.start + clip.duration));
            }
        }
    }
    let mut an = 0usize;
    let clip_gain = |cid: u64| -> f32 {
        let tv = project
            .tracks
            .iter()
            .find(|t| t.clips.iter().any(|c| c.id == cid))
            .map(|t| t.volume.clamp(0.0, 2.0))
            .unwrap_or(1.0);
        tv * master_vol
    };
    let clip_audible = |cid: u64| -> bool {
        project
            .tracks
            .iter()
            .find(|t| t.clips.iter().any(|c| c.id == cid))
            .map(|t| !t.hidden && !t.muted && (!any_solo || t.solo))
            .unwrap_or(true)
    };
    for c in clips.iter().filter(|c| {
        c.asset.has_audio
            && !c.clip.muted
            && clip_audible(c.clip.id)
            && (!c.clip.keyframes.is_empty() || c.clip.volume > 0.0001)
    }) {
        let clip = c.clip;
        let src_len = clip.source_span().max(0.02);
        let aidx = c.audio_input.unwrap_or(c.video_input);
        let curve_on = clip.speed_curve != 0;
        let gain = clip_gain(clip.id);
        let mut post: Vec<String> = Vec::new();
        post.extend(crate::tools::audio_fx_filters(clip));
        if !clip.keyframes.is_empty() || clip.duck {
            let mut e = kf_expr(clip, "t", |k| k.volume.clamp(0.0, 2.0))
                .unwrap_or_else(|| format!("{:.4}", clip.volume.clamp(0.0, 2.0)));
            if (gain - 1.0).abs() > 1e-4 {
                e = format!("({e})*{gain:.4}");
            }
            if clip.duck {
                for (vid, vs, ve) in &voice_spans {
                    if *vid == clip.id || *ve <= clip.start || *vs >= clip.start + clip.duration {
                        continue;
                    }
                    e = format!(
                        "({e})*if(between(t+{:.6},{:.6},{:.6}),0.25,1)",
                        clip.start, vs, ve
                    );
                }
            }
            post.push(format!("volume='{e}':eval=frame"));
        } else {
            post.push(format!("volume={:.4}", (clip.volume.clamp(0.0, 2.0) * gain).clamp(0.0, 4.0)));
        }
        let fi = clip.audio_fade_in.max(clip.fade_in);
        let fo = clip.audio_fade_out.max(clip.fade_out);
        if fi > 0.001 {
            let d = fi.min(clip.duration as f32 * 0.45).max(0.01);
            post.push(format!("afade=t=in:st=0:d={d:.4}"));
        }
        if fo > 0.001 {
            let d = fo.min(clip.duration as f32 * 0.45).max(0.01);
            let st = (clip.duration - d as f64).max(0.0);
            post.push(format!("afade=t=out:st={st:.4}:d={d:.4}"));
        }
        post.push("aresample=48000".into());
        post.push("aformat=sample_fmts=fltp:channel_layouts=stereo".into());
        let ms = (clip.start * 1000.0).round().max(0.0) as u64;
        post.push(format!("adelay={ms}:all=1"));
        if curve_on {
            // Speed ramp: split the source into eight slices, change each
            // slice speed, then join them. Audio stays in sync with the
            // matching video remap.
            let segs = crate::tools::audio_curve_segments(clip);
            let mut labels = String::new();
            // One explicit split: each slice needs its own copy of the stream.
            let split_labels: String = (0..segs.len()).map(|k| format!("[as{an}_{k}]")).collect();
            filters.push(format!("[{aidx}:a]asplit={}{}", segs.len(), split_labels));
            for (k, (so, sl, sp)) in segs.iter().enumerate() {
                let lbl = format!("ac{an}_{k}");
                let mut sc: Vec<String> = vec![format!(
                    "atrim=start={}:end={},asetpts=PTS-STARTPTS",
                    fmt(*so),
                    fmt(so + sl)
                )];
                // Each slice is resampled at its own speed: the slice length
                // always matches its timeline slice, so audio stays in sync.
                if (sp - 1.0).abs() > 1e-3 {
                    if clip.pitch_speed {
                        sc.push("aresample=48000".into());
                        sc.push(format!("asetrate={:.2}", 48000.0 * *sp));
                        sc.push("aresample=48000".into());
                    } else {
                        // Keep the pitch normal: time-stretch each slice.
                        // A small silence pad gives atempo enough input to
                        // work on very short slices; it is trimmed below.
                        sc.push("apad=pad_dur=0.08".into());
                        sc.extend(atempo_filters(*sp));
                    }
                    // atempo output can be a few samples short on very small
                    // slices. Pad and trim so every slice lasts exactly its
                    // share of the clip and the audio stays in sync.
                    let target = clip.duration / segs.len() as f64;
                    sc.push(format!("apad=whole_dur={target:.6}"));
                    sc.push(format!("atrim=duration={target:.6}"));
                    sc.push("asetpts=PTS-STARTPTS".into());
                }
                filters.push(format!("[as{an}_{k}]{}[{}]", sc.join(","), lbl));
                labels.push_str(&format!("[{lbl}]"));
            }
            filters.push(format!(
                "{}concat=n={}:v=0:a=1[acat{an}]",
                labels,
                segs.len()
            ));
            filters.push(format!("[acat{an}]{}[a{an}]", post.join(",")));
        } else {
            let speed = clip.speed.clamp(0.05, 10.0);
            let mut chain: Vec<String> = Vec::new();
            chain.push(format!("atrim=duration={},asetpts=PTS-STARTPTS", fmt(src_len)));
            if clip.reverse {
                chain.push("areverse".into());
            }
            if (speed - 1.0).abs() > 1e-3 {
                if clip.pitch_speed {
                    chain.push("aresample=48000".into());
                    chain.push(format!("asetrate={:.2}", 48000.0 * speed));
                    chain.push("aresample=48000".into());
                } else {
                    chain.extend(atempo_filters(speed));
                }
            }
            chain.extend(post);
            filters.push(format!("[{aidx}:a]{}[a{an}]", chain.join(",")));
        }
        an += 1;
    }
    let has_audio_clips = an > 0;
    if an == 1 {
        filters.push("[a0]anull[aout]".into());
    } else if an > 1 {
        let inputs: String = (0..an).map(|i| format!("[a{i}]")).collect();
        filters.push(format!(
            "{inputs}amix=inputs={an}:duration=longest:dropout_transition=0:normalize=0[aout]"
        ));
    }
    if !has_audio_clips {
        args.push("-f".into());
        args.push("lavfi".into());
        args.push("-t".into());
        args.push(fmt(total));
        args.push("-i".into());
        args.push("anullsrc=r=48000:cl=stereo".into());
    }

    // Windows limits one command line to about 32k characters. Big projects
    // (many clips, effects or stickers) need a long filter graph, so write it
    // to a script file next to the temporary export files and pass the file.
    let graph = filters.join(";");
    if graph.len() > 1800 {
        let _ = std::fs::create_dir_all(&tmp_dir);
        let script = tmp_dir.join("dogcut-filters.txt");
        std::fs::write(&script, &graph)
            .map_err(|e| format!("Could not write the filter script: {e}"))?;
        args.push(filter_script_flag(&tools.ffmpeg).to_string());
        args.push(script.to_string_lossy().to_string());
    } else {
        args.push("-filter_complex".into());
        args.push(graph);
    }
    args.push("-map".into());
    args.push("[vout]".into());
    args.push("-map".into());
    if has_audio_clips {
        args.push("[aout]".into());
    } else {
        args.push(format!("{next_input}:a"));
    }
    args.push("-t".into());
    args.push(fmt(total));
    args.push("-r".into());
    args.push(fps.to_string());
    if intermediate {
        // Lossless intermediate for the transition pass.
        args.push("-c:v".into());
        args.push("ffv1".into());
        args.push("-level".into());
        args.push("3".into());
        args.push("-pix_fmt".into());
        args.push("yuv420p".into());
        args.push("-c:a".into());
        args.push("pcm_s16le".into());
    } else {
        let enc = match opts.encoder {
            HwEncoder::Auto => HwEncoder::Cpu,
            e => e,
        };
        args.extend(encoder_args_b(enc, opts.speed, opts.crf, opts.bitrate_mbps));
        args.push("-c:a".into());
        args.push("aac".into());
        args.push("-b:a".into());
        args.push("192k".into());
        args.push("-movflags".into());
        args.push("+faststart".into());
    }
    args.push("-map_metadata".into());
    args.push("-1".into());
    args.push(output_abs.to_string_lossy().to_string());

    let mut cmd = hidden_command(&tools.ffmpeg);
    cmd.args(&args);
    if need_temp_cwd {
        cmd.current_dir(&tmp_dir);
    }
    Ok(cmd)
}

/// Run one ffmpeg command to the end, reporting timeline progress.
fn run_export_cmd(
    mut cmd: Command,
    total: f64,
    on_progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return Err(format!("Could not start ffmpeg ({e})")),
    };
    let mut stderr = child.stderr.take().ok_or("No ffmpeg output.")?;
    let mut buf = [0u8; 1024];
    let mut line = Vec::<u8>::new();
    let mut tail: VecDeque<String> = VecDeque::new();
    loop {
        let n = stderr.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                if !line.is_empty() {
                    let text = String::from_utf8_lossy(&line).trim().to_string();
                    line.clear();
                    if let Some(t) = parse_time(&text) {
                        let p = (t / total.max(0.01)).clamp(0.0, 1.0) as f32;
                        on_progress(p, text.clone());
                    } else if !text.is_empty() {
                        tail.push_back(text);
                        if tail.len() > 25 {
                            tail.pop_front();
                        }
                    }
                }
            } else {
                line.push(b);
            }
        }
    }
    if !line.is_empty() {
        let text = String::from_utf8_lossy(&line).trim().to_string();
        if !text.is_empty() {
            tail.push_back(text);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let msg = tail.into_iter().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
        return Err(format!("Export failed: {msg}"));
    }
    Ok(())
}

/// Decode the lossless timeline intermediate, mix every transition join in
/// Rust with the same `transitions::mix` the preview uses, and encode the
/// final MP4 with the original audio from the intermediate.
#[allow(clippy::too_many_arguments)]
fn run_transition_pass(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    inter: &Path,
    out: &Path,
    total: f64,
    on_progress: &mut dyn FnMut(f32, String),
) -> Result<(), String> {
    let w = opts.width.max(16);
    let h = opts.height.max(16);
    let fps = opts.fps.max(1);
    let dt = 1.0 / fps as f64;
    let joins = crate::transitions::joins(project);
    let h_max = joins
        .iter()
        .map(|j| (((j.dur as f64 / 2.0) / dt).round() as usize).max(1))
        .max()
        .unwrap_or(1);
    let frame_bytes = (w as usize) * (h as usize) * 3;

    let mut dcmd = hidden_command(&tools.ffmpeg);
    dcmd.args(["-v", "error", "-i"])
        .arg(inter)
        .args(["-an", "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut decoder = dcmd
        .spawn()
        .map_err(|e| format!("Could not start the transition reader: {e}"))?;
    let mut d_out = decoder.stdout.take().ok_or("No transition reader output.")?;

    let output_abs = if out.is_absolute() {
        out.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(out)
    };
    let mut ecmd = hidden_command(&tools.ffmpeg);
    ecmd.args([
        "-y", "-hide_banner", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s",
        &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "pipe:0", "-i",
    ])
    .arg(inter)
    .args(["-map", "0:v", "-map", "1:a?", "-t", &fmt(total), "-r", &fps.to_string()])
    .args(encoder_args_b(
        match opts.encoder {
            HwEncoder::Auto => HwEncoder::Cpu,
            e => e,
        },
        opts.speed,
        opts.crf,
        opts.bitrate_mbps,
    ))
    .args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-map_metadata", "-1"])
    .arg(&output_abs)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    let mut encoder = match ecmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = decoder.kill();
            let _ = decoder.wait();
            return Err(format!("Could not start the export writer: {e}"));
        }
    };
    let mut e_in = encoder.stdin.take().ok_or("No export writer input.")?;

    // Ring of recent input frames with their absolute indexes. The ring holds
    // at most 2 * h_max + 1 frames, so memory stays small.
    let mut ring: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    let mut next_idx: usize = 0;
    let mut mix_out: Vec<u8> = vec![0u8; frame_bytes];

    let emit = |c: usize,
                ring: &VecDeque<(usize, Vec<u8>)>,
                out_buf: &mut Vec<u8>,
                e_in: &mut dyn Write|
     -> Result<(), String> {
        let front = ring.front().map(|f| f.0).unwrap_or(0);
        let back = ring.back().map(|f| f.0).unwrap_or(0);
        let getf = |i: usize| -> &[u8] {
            let i = i.clamp(front, back);
            &ring[i - front].1
        };
        let t = c as f64 * dt;
        let mut done = false;
        for j in &joins {
            let half = j.dur as f64 / 2.0;
            if t >= j.time - half && t < j.time + half {
                let hd = (((half) / dt).round() as usize).max(1);
                let ai = (c as i64 - hd as i64).max(0) as usize;
                let bi = c + hd;
                let a = getf(ai);
                let b = getf(bi);
                let a_img = image::RgbaImage::from_fn(w, h, |x, y| {
                    let i = ((y * w + x) * 3) as usize;
                    image::Rgba([a[i], a[i + 1], a[i + 2], 255])
                });
                let b_img = image::RgbaImage::from_fn(w, h, |x, y| {
                    let i = ((y * w + x) * 3) as usize;
                    image::Rgba([b[i], b[i + 1], b[i + 2], 255])
                });
                let p = ((t - (j.time - half)) / (2.0 * half)).clamp(0.0, 1.0) as f32;
                let mixed = crate::transitions::mix(j.kind, &a_img, &b_img, p);
                let raw = mixed.as_raw();
                for o in 0..out_buf.len() / 3 {
                    out_buf[o * 3] = raw[o * 4];
                    out_buf[o * 3 + 1] = raw[o * 4 + 1];
                    out_buf[o * 3 + 2] = raw[o * 4 + 2];
                }
                done = true;
                break;
            }
        }
        if !done {
            out_buf.copy_from_slice(getf(c));
        }
        e_in
            .write_all(out_buf)
            .map_err(|e| format!("Could not write transition frame: {e}"))?;
        Ok(())
    };

    let mut eof = false;
    loop {
        // Fill the ring up to the window the oldest centre needs.
        while !eof && ring.len() <= h_max * 2 {
            let mut frame = vec![0u8; frame_bytes];
            let mut filled = 0usize;
            while filled < frame_bytes {
                match d_out.read(&mut frame[filled..]) {
                    Ok(0) => break,
                    Ok(n) => filled += n,
                    Err(e) => return Err(format!("Could not read timeline frame: {e}")),
                }
            }
            if filled == frame_bytes {
                ring.push_back((next_idx, frame));
                next_idx += 1;
            } else {
                eof = true;
                break;
            }
        }
        // Emit the oldest centre once the ring is long enough for it, or when
        // the input has ended (then the window clamps to the last frame).
        if eof {
            if ring.is_empty() {
                break;
            }
        } else if ring.len() <= h_max * 2 {
            continue;
        }
        let c = ring.front().map(|f| f.0).unwrap_or(0);
        emit(c, &ring, &mut mix_out, &mut e_in)?;
        ring.pop_front();
        if c.is_multiple_of(fps as usize) {
            on_progress((c as f64 * dt / total.max(0.01)).clamp(0.0, 1.0) as f32, String::new());
        }
    }
    drop(e_in);
    drop(d_out);
    let _ = decoder.wait();
    let e_out = encoder
        .wait_with_output()
        .map_err(|e| format!("Export writer failed: {e}"))?;
    if !e_out.status.success() {
        let err = String::from_utf8_lossy(&e_out.stderr);
        let tail: String = err
            .lines()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(format!("Export failed: {tail}"));
    }
    Ok(())
}

/// Run an export and report progress from 0 to 1.
pub fn export_video(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
    mut on_progress: impl FnMut(f32, String),
) -> Result<PathBuf, String> {
    // Auto: pick the best hardware encoder this machine can really run.
    let mut opts = opts;
    if opts.encoder == HwEncoder::Auto {
        opts.encoder = detect_hw_encoder(tools);
    }
    let total = project.total_duration();
    let tmp_dir = export_temp_dir(output);
    let need_trans = crate::transitions::has_transitions(project);
    // White-box helper values for the transition pass use the requested size.
    let final_out = Path::new(output);
    if need_trans {
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
        let inter = tmp_dir.join("intermediate.mkv");
        let _out_abs = if final_out.is_absolute() { final_out.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(final_out) };
        let _ = std::fs::remove_file(&inter);
        let cmd1 = match build_export_command_inner(tools, project, opts, &inter, true) {
            Ok(c) => c,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(e);
            }
        };
        let r1 = run_export_cmd(cmd1, total, &mut |p, s| on_progress(p * 0.6, s));
        if let Err(e) = r1 {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(e);
        }
        let r2 = run_transition_pass(tools, project, opts, &inter, final_out, total, &mut |p, s| on_progress(0.6 + p * 0.4, s));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        r2?;
        if !final_out.is_file() || std::fs::metadata(final_out).map(|m| m.len() < 100).unwrap_or(true) {
            return Err("Export finished but no file was written.".into());
        }
        on_progress(1.0, "Done".into());
        return Ok(final_out.to_path_buf());
    }
    let mut cmd = match build_export_command(tools, project, opts, output) {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(e);
        }
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "Could not start ffmpeg ({}). Keep ffmpeg next to DogCut.exe. ({e})",
                tools.ffmpeg.display()
            ));
        }
    };
    let mut stderr = child.stderr.take().ok_or("No ffmpeg output.")?;
    let mut buf = [0u8; 1024];
    let mut line = Vec::<u8>::new();
    let mut tail: VecDeque<String> = VecDeque::new();
    loop {
        let n = stderr.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                if !line.is_empty() {
                    let text = String::from_utf8_lossy(&line).trim().to_string();
                    line.clear();
                    if let Some(t) = parse_time(&text) {
                        let p = (t / total.max(0.01)).clamp(0.0, 1.0) as f32;
                        on_progress(p, text.clone());
                    } else if !text.is_empty() {
                        tail.push_back(text);
                        if tail.len() > 25 {
                            tail.pop_front();
                        }
                    }
                }
            } else {
                line.push(b);
            }
        }
    }
    if !line.is_empty() {
        let text = String::from_utf8_lossy(&line).trim().to_string();
        if !text.is_empty() {
            tail.push_back(text);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    if !status.success() {
        let msg = tail.into_iter().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
        return Err(format!("Export failed: {msg}"));
    }
    if !output.is_file() || std::fs::metadata(output).map(|m| m.len() < 100).unwrap_or(true) {
        return Err("Export finished but no file was written.".into());
    }
    on_progress(1.0, "Done".into());
    Ok(output.to_path_buf())
}

fn parse_time(line: &str) -> Option<f64> {
    let idx = line.find("time=")?;
    let rest = &line[idx + 5..];
    let token = rest.split_whitespace().next()?;
    let mut parts = token.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

// ---------------------------------------------------------------------------
// 0.3.1 clip animation expressions (mirror `anim::clip_fx` and the preview)
// ---------------------------------------------------------------------------

/// FFmpeg expression for one keyframed clip value, linear between keys.
/// `var` is the time variable in seconds (clip-local for tail filters).
fn kf_expr(clip: &crate::model::Clip, var: &str, get: impl Fn(&crate::model::ClipKeyframe) -> f32) -> Option<String> {
    if clip.keyframes.is_empty() {
        return None;
    }
    let mut ks: Vec<&crate::model::ClipKeyframe> = clip.keyframes.iter().collect();
    ks.sort_by(|a, b| a.time.total_cmp(&b.time));
    if ks.len() == 1 {
        return Some(format!("{:.6}", get(ks[0])));
    }
    let mut expr = format!("{:.6}", get(ks[ks.len() - 1]));
    for i in (0..ks.len() - 1).rev() {
        let (a, b) = (ks[i], ks[i + 1]);
        let span = (b.time - a.time).max(1e-6);
        let (va, vb) = (get(a), get(b));
        let u = format!("(({var})-{:.6})/{span:.6}", a.time);
        let prog = match a.easing {
            1 => format!("({u})*({u})"),
            2 => format!("(1-(1-({u}))*(1-({u})))"),
            3 => format!("(3*({u})*({u})-2*({u})*({u})*({u}))"),
            4 => "0".to_string(),
            _ => u,
        };
        let seg = format!("({va:.6}+({vb:.6}-{va:.6})*{prog})");
        expr = format!("if(lt({var},{:.6}),{seg},{expr})", b.time);
    }
    let first = ks[0];
    expr = format!("if(lt({var},{:.6}),{:.6},{expr})", first.time, get(first));
    Some(expr)
}

#[derive(Default)]
struct AnimTerms {
    zx: Vec<String>,
    zy: Vec<String>,
    dx: Vec<String>,
    dy: Vec<String>,
    rot: Vec<String>,
    bright: Vec<String>,
    hue: Vec<String>,
    blur: Vec<String>,
    /// (direction, visible-fraction expression) per wipe slot.
    wipes: Vec<(u8, String)>,
}

impl AnimTerms {
    fn mul(&self, v: &[String]) -> Option<String> {
        if v.is_empty() {
            None
        } else {
            Some(format!("({})", v.join("*")))
        }
    }
    fn sum(&self, v: &[String]) -> Option<String> {
        if v.is_empty() {
            None
        } else {
            Some(format!("({})", v.join("+")))
        }
    }
}

fn ff_ease(mode: u8, p: &str) -> String {
    match mode {
        1 => format!("({p}*{p})"),
        2 => format!("(1-(1-{p})*(1-{p}))"),
        3 => format!("({p}*{p}*(3-2*{p}))"),
        _ => p.to_string(),
    }
}

fn collect_clip_terms(clip: &crate::model::Clip, tvar: &str, out: &mut AnimTerms) {
    let dur = clip.duration.max(0.05) as f32;
    if let Some(def) = crate::anim::text_def(crate::anim::video_in(), clip.anim_in) {
        let d = clip.anim_dur_in.max(0.05).min(dur);
        let p = format!("clip(({tvar})/{d:.6},0,1)");
        let e = ff_ease(clip.anim_ease_in, &p);
        push_clip_terms(def, &p, &e, tvar, 1.0, false, false, out);
    }
    if let Some(def) = crate::anim::text_def(crate::anim::video_out(), clip.anim_out) {
        let d = clip.anim_dur_out.max(0.05).min(dur);
        let st = (dur - d).max(0.0);
        let p = format!("clip((({tvar})-{st:.6})/{d:.6},0,1)");
        let e = ff_ease(clip.anim_ease_out, &p);
        push_clip_terms(def, &p, &e, tvar, 1.0, true, false, out);
    }
    if let Some(def) = crate::anim::text_def(crate::anim::video_loop(), clip.anim_loop) {
        let period = clip.anim_dur_loop.max(0.05);
        push_clip_terms(def, "0", "0", tvar, period, false, true, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn push_clip_terms(
    def: &crate::anim::FxDef,
    p: &str,
    e: &str,
    tvar: &str,
    period: f32,
    is_out: bool,
    is_loop: bool,
    out: &mut AnimTerms,
) {
    use crate::anim::Curve::{One, Zero};
    let add = |c: &crate::anim::Curve, zero_means_off: bool, dst: &mut Vec<String>| {
        let active = if zero_means_off {
            !matches!(c, Zero)
        } else {
            !matches!(c, One)
        };
        if active {
            dst.push(c.expr(p, e, tvar, period));
        }
    };
    add(&def.zoom, false, &mut out.zx);
    add(&def.zoom, false, &mut out.zy);
    add(&def.sx, false, &mut out.zx);
    add(&def.sy, false, &mut out.zy);
    add(&def.dx, true, &mut out.dx);
    add(&def.dy, true, &mut out.dy);
    add(&def.rot, true, &mut out.rot);
    add(&def.bright, true, &mut out.bright);
    add(&def.hue, true, &mut out.hue);
    add(&def.blur, true, &mut out.blur);
    if def.wipe != 0 && !is_loop {
        let s = if is_out {
            format!("(1-({e}))")
        } else {
            format!("({e})")
        };
        out.wipes.push((def.wipe, s));
    }
}

/// Tail of a clip filter chain: rotation, blur, dynamic resize, fades and the
/// timeline shift. Mirrored by `preview.rs`.
#[allow(clippy::too_many_arguments)]
fn tail_build(
    clip: &crate::model::Clip,
    keyed: bool,
    at: &AnimTerms,
    static_rot: f32,
    h: u32,
    fps: u32,
    tmp_dir: &std::path::Path,
    vn: usize,
    need_temp_cwd: &mut bool,
) -> Result<Vec<String>, String> {
    let mut tail: Vec<String> = Vec::new();
    let kf_rot = kf_expr(clip, "t", |k| k.rotation);
    let rot_base = kf_rot.clone().unwrap_or_else(|| format!("{static_rot:.4}"));
    let has_base_rot = kf_rot.is_some() || static_rot.abs() > 0.01;
    let rot_expr = match at.sum(&at.rot) {
        Some(expr) => {
            if has_base_rot {
                format!("({expr}+({rot_base}))")
            } else {
                expr
            }
        }
        None => {
            if has_base_rot {
                rot_base
            } else {
                String::new()
            }
        }
    };
    if !rot_expr.is_empty() {
        tail.push(format!("rotate=angle='({rot_expr})*PI/180':fillcolor=black@0"));
    }
    tail.push("format=yuva444p".into());
    let opacity = clip.opacity.clamp(0.0, 1.0);
    let kf_op_on = !clip.keyframes.is_empty()
        && (clip.keyframes.iter().any(|k| (k.opacity.clamp(0.0, 1.0) - opacity).abs() > 0.001)
            || {
                let v0 = clip.keyframes[0].opacity;
                clip.keyframes.iter().any(|k| (k.opacity - v0).abs() > 0.001)
            });
    if kf_op_on {
        std::fs::create_dir_all(tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
        let name = format!("kfop{vn}.sched");
        let mut txt = String::new();
        let frames = ((clip.duration * fps as f64).ceil() as usize).max(1) + 1;
        for fi in 0..frames {
            let t = (fi as f64 / fps as f64).min(clip.duration.max(0.0));
            let a = clip.state_at(t).4.clamp(0.0, 1.0);
            txt.push_str(&format!("{t:.4} colorchannelmixer@kfa{vn} aa {a:.4};\n"));
        }
        std::fs::write(tmp_dir.join(&name), txt)
            .map_err(|e| format!("Could not write keyframe opacity schedule: {e}"))?;
        *need_temp_cwd = true;
        tail.push(format!("sendcmd=f={name}"));
        tail.push(format!("colorchannelmixer@kfa{vn}=aa=1"));
    } else if opacity < 0.999 {
        tail.push(format!("colorchannelmixer=aa={opacity:.4}"));
    }
    if at.sum(&at.blur).is_some() {
        std::fs::create_dir_all(tmp_dir).map_err(|e| format!("Could not create export temp folder: {e}"))?;
        let name = format!("anim{vn}.sched");
        let mut txt = String::new();
        let frames = ((clip.duration * fps as f64).ceil() as usize).max(1) + 1;
        for fi in 0..frames {
            let t = fi as f64 / fps as f64;
            let b = crate::anim::clip_fx(clip, t).blur;
            let sigma = (b * h as f32 / 1080.0).max(0.0);
            txt.push_str(&format!("{t:.4} gblur@an{vn} sigma {sigma:.3};\n"));
        }
        std::fs::write(tmp_dir.join(&name), txt)
            .map_err(|e| format!("Could not write animation blur schedule: {e}"))?;
        *need_temp_cwd = true;
        tail.push(format!("sendcmd=f={name}"));
        tail.push(format!("gblur@an{vn}=sigma=0:steps=2"));
    }
    if !keyed {
        if clip.fade_in > 0.001 {
            let d = clip.fade_in.min(clip.duration as f32 * 0.45).max(0.01);
            tail.push(format!("fade=t=in:st=0:d={d:.4}:alpha=1"));
        }
        if clip.fade_out > 0.001 {
            let d = clip.fade_out.min(clip.duration as f32 * 0.45).max(0.01);
            let st = (clip.duration - d as f64).max(0.0);
            tail.push(format!("fade=t=out:st={st:.4}:d={d:.4}:alpha=1"));
        }
    }
    if let Some(d) = crate::anim::quick_fade_in_secs(clip) {
        tail.push(format!("fade=t=in:st=0:d={d:.4}:alpha=1"));
    }
    if let Some(d) = crate::anim::quick_fade_out_secs(clip) {
        let st = (clip.duration - d as f64).max(0.0);
        tail.push(format!("fade=t=out:st={st:.4}:d={d:.4}:alpha=1"));
    }
    // Dynamic resize goes LAST: the frame size changes every frame, so no
    // size-dependent filter may follow it. Only overlay consumes [vN] and it
    // accepts variable overlay sizes (newer FFmpeg refuses size changes after
    // filters such as fade that do not reinitialize).
    let mx = at.mul(&at.zx);
    let my = at.mul(&at.zy);
    let kf_scale = kf_expr(clip, "t", |k| k.scale).map(|e| format!("clip(({e}),0.05,4)"));
    if mx.is_some() || my.is_some() || kf_scale.is_some() {
        let zx = match (&mx, &kf_scale) {
            (Some(m), Some(k)) => format!("({m})*({k})"),
            (Some(m), None) => m.clone(),
            (None, Some(k)) => k.clone(),
            _ => "1".to_string(),
        };
        let zy = match (&my, &kf_scale) {
            (Some(m), Some(k)) => format!("({m})*({k})"),
            (Some(m), None) => m.clone(),
            (None, Some(k)) => k.clone(),
            _ => "1".to_string(),
        };
        tail.push(format!(
            "scale=w='max(2,trunc(iw*{zx}/2)*2)':h='max(2,trunc(ih*{zy}/2)*2)':eval=frame:flags=lanczos"
        ));
    }
    tail.push(format!("setpts=PTS+{}/TB", fmt(clip.start)));
    Ok(tail)
}

/// 0.4.9: save the picture at the playhead as a PNG file. Uses the same
/// preview compositor as the screen, so masks, keys, layouts and stickers
/// look the same.
pub fn export_frame_png(
    project: &crate::model::Project,
    cache_dir: &Path,
    time: f64,
    output: &Path,
) -> Result<PathBuf, String> {
    let (w, h) = project.preview_size();
    let mut engine = crate::preview::PreviewEngine::new(cache_dir);
    let mut img = engine.render(project, time, w, h);
    if project.watermark_enabled && project.watermark_mode != crate::model::WatermarkMode::Off {
        crate::keyer::apply_watermark_preview(&mut img, project.watermark_mode, project.watermark_box);
    }
    let out = if output.extension().is_none() {
        output.with_extension("png")
    } else {
        output.to_path_buf()
    };
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    img.save_with_format(&out, image::ImageFormat::Png)
        .map_err(|e| format!("Could not write the PNG picture: {e}"))?;
    Ok(out)
}

/// 0.4.9: export the project sound as an MP3 file. The MP4 pipeline makes the
/// mixed audio, then FFmpeg encodes the MP3 with LAME. No video is kept.
pub fn export_audio_mp3(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
    on_progress: impl FnMut(f32, String),
) -> Result<PathBuf, String> {
    let out = if output.extension().is_none() {
        output.with_extension("mp3")
    } else {
        output.to_path_buf()
    };
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let tmp = export_temp_dir(&out).join("audio-mix.mp4");
    if let Some(parent) = tmp.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create export temp folder: {e}"))?;
    }
    let _ = std::fs::remove_file(&tmp);
    let mut done = on_progress;
    export_video(tools, project, opts, &tmp, |p, s| done(p * 0.8, s))?;
    let mut cmd = hidden_command(&tools.ffmpeg);
    cmd.args(["-y", "-v", "error", "-i"])
        .arg(&tmp)
        .args(["-vn", "-c:a", "libmp3lame", "-b:a", "192k"])
        .arg(&out)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let result = cmd.output();
    let _ = std::fs::remove_file(&tmp);
    match result {
        Ok(o) if o.status.success() && out.is_file() => {
            done(1.0, "MP3 written".into());
            Ok(out)
        }
        Ok(o) => Err(format!("MP3 export failed: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("Could not start FFmpeg for MP3: {e}")),
    }
}

/// 0.4.16 Export a GIF: the MP4 pipeline makes a short 480 px wide clip (at
/// most 8 seconds from the start), then FFmpeg writes a palette GIF at 15
/// fps. Uses the same project, overlays, effects and audio-free picture as
/// MP4 export. Range only slices the project before this call.
pub fn export_gif(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
    on_progress: impl FnMut(f32, String),
) -> Result<PathBuf, String> {
    let out = if output.extension().is_none() {
        output.with_extension("gif")
    } else {
        output.to_path_buf()
    };
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let tmp = export_temp_dir(&out).join("gif-source.mp4");
    if let Some(parent) = tmp.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create export temp folder: {e}"))?;
    }
    let _ = std::fs::remove_file(&tmp);
    let src = if project.total_duration() > 8.0 {
        project.slice_range(0.0, 8.0)
    } else {
        project.clone()
    };
    let (aw, ah) = Project::aspect_ratio(project.aspect);
    let gw = 480u32;
    let gh = (((gw as f32) * ah as f32 / aw.max(1) as f32).round() as u32).max(2) & !1;
    let mut gopts = opts;
    gopts.width = gw;
    gopts.height = gh;
    gopts.fps = 15;
    gopts.crf = 20;
    gopts.speed = 0;
    gopts.encoder = HwEncoder::Cpu;
    gopts.bitrate_mbps = 0.0;
    let mut done = on_progress;
    export_video(tools, &src, gopts, &tmp, |p, s| done(p * 0.75, s))?;
    let mut cmd = hidden_command(&tools.ffmpeg);
    cmd.args(["-y", "-v", "error", "-i"])
        .arg(&tmp)
        .args([
            "-vf",
            "fps=15,split[s0][s1];[s0]palettegen=max_colors=256[p];[s1][p]paletteuse=dither=bayer:bayer_scale=4",
            "-loop",
            "0",
        ])
        .arg(&out)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let result = cmd.output();
    let _ = std::fs::remove_file(&tmp);
    match result {
        Ok(o) if o.status.success() && out.is_file() => {
            done(1.0, "GIF written".into());
            Ok(out)
        }
        Ok(o) => Err(format!("GIF export failed: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("Could not start FFmpeg for GIF: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Asset, TrackKind};
    use std::path::PathBuf;

    fn sample_project() -> Project {
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "a.mp4".into(),
            path: PathBuf::from("/tmp/a.mp4"),
            kind: TrackKind::Video,
            duration: 4.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            cache_key: "k".into(),
            is_image: false,
        });
        let music = p.add_asset(Asset {
            id: 0,
            name: "music.wav".into(),
            path: PathBuf::from("/tmp/music.wav"),
            kind: TrackKind::Audio,
            duration: 4.0,
            width: 0,
            height: 0,
            fps: 0.0,
            has_audio: true,
            cache_key: "m".into(),
            is_image: false,
        });
        p.add_clip(0, aid, 0.0, 1.0, 2.0, 0.5).unwrap();
        p.add_clip(1, aid, 1.0, 0.0, 2.0, 1.0).unwrap();
        p.add_clip(2, music, 0.5, 0.0, 1.0, 0.8).unwrap();
        p
    }

    #[test]
    fn fit_fill_and_reverse_follow_the_clip() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let make = |fit: bool, reverse: bool| {
            let mut p = Project::new();
            // A 4:3 source on a 16:9 canvas must scale, so the fit rule shows.
            let aid = p.add_asset(Asset {
                id: 0, name: "a.mp4".into(), path: PathBuf::from("/tmp/a.mp4"), kind: TrackKind::Video,
                duration: 8.0, width: 1440, height: 1080, fps: 30.0, has_audio: true, cache_key: "k".into(), is_image: false,
            });
            let cid = p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
            p.clip_mut(cid).unwrap().fit = fit;
            p.clip_mut(cid).unwrap().reverse = reverse;
            p
        };
        let graph = |p: &Project| {
            let cmd = build_export_command(&tools, p, ExportOptions::hd1080(), Path::new("out.mp4")).unwrap();
            let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
            args.join(" ")
        };
        let fill = graph(&make(false, false));
        assert!(fill.contains("force_original_aspect_ratio=increase") && fill.contains("crop=1920:1080"), "{fill}");
        assert!(!fill.contains("pad=1920:1080"));
        assert!(!fill.contains("reverse"));
        let fit = graph(&make(true, false));
        // Fit keeps the whole picture and lets a blurred backdrop fill the bars.
        assert!(fit.contains("force_original_aspect_ratio=decrease") && !fit.contains("pad=1920:1080"), "{fit}");
        assert!(fit.contains("split=2[fitfg0][fitraw0]") && fit.contains("gblur=sigma="), "{fit}");
        let mut colour = make(true, false);
        colour.bg_mode = 1;
        colour.bg_color = [239, 68, 68];
        let cg = graph(&colour);
        assert!(cg.contains("color=c=0xef4444:s=1920x1080"), "{cg}");
        assert!(!cg.contains("gblur=sigma="), "{cg}");
        let mut black = make(true, false);
        black.bg_mode = 2;
        let bg = graph(&black);
        assert!(bg.contains("color=c=black:s=1920x1080"), "{bg}");
        let rev = graph(&make(false, true));
        // Picture is reversed and the clip audio is reversed too.
        assert!(rev.contains("trim=duration=2.000000,reverse"), "{rev}");
        assert!(rev.contains("[1:a]atrim=duration=2.000000,asetpts=PTS-STARTPTS,areverse"), "{rev}");
    }

    #[test]
    fn keyframes_and_ducking_reach_the_export_graph() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let v = p.add_asset(Asset {
            id: 0, name: "a.mp4".into(), path: PathBuf::from("/tmp/a.mp4"), kind: TrackKind::Video,
            duration: 8.0, width: 1920, height: 1080, fps: 30.0, has_audio: true, cache_key: "k".into(), is_image: false,
        });
        let music = p.add_asset(Asset {
            id: 0, name: "music.wav".into(), path: PathBuf::from("/tmp/music.wav"), kind: TrackKind::Audio,
            duration: 8.0, width: 0, height: 0, fps: 0.0, has_audio: true, cache_key: "m".into(), is_image: false,
        });
        let voice = p.add_asset(Asset {
            id: 0, name: "voice-01.wav".into(), path: PathBuf::from("/tmp/voice-01.wav"), kind: TrackKind::Audio,
            duration: 8.0, width: 0, height: 0, fps: 0.0, has_audio: true, cache_key: "v".into(), is_image: false,
        });
        let cid = p.add_clip(0, v, 0.0, 0.0, 2.0, 1.0).unwrap();
        {
            let c = p.clip_mut(cid).unwrap();
            let i0 = c.set_keyframe_at(0.0);
            c.keyframes[i0].x = -0.2;
            c.keyframes[i0].opacity = 1.0;
            c.keyframes[i0].volume = 0.2;
            let i1 = c.set_keyframe_at(2.0);
            c.keyframes[i1].x = 0.2;
            c.keyframes[i1].scale = 1.5;
            c.keyframes[i1].rotation = 30.0;
            c.keyframes[i1].opacity = 0.2;
            c.keyframes[i1].volume = 1.0;
        }
        let vt = p.add_track(TrackKind::Audio);
        let m = p.add_clip(2, music, 0.0, 0.0, 4.0, 1.0).unwrap();
        p.clip_mut(m).unwrap().duck = true;
        p.add_clip(vt, voice, 1.0, 0.0, 1.0, 1.0).unwrap();
        let cmd = build_export_command(&tools, &p, ExportOptions::hd1080(), Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let mut g = args.join(" ");
        if let Some(i) = args.iter().position(|a| a == "-/filter_complex" || a == "-filter_complex_script") {
            if let Some(path) = args.get(i + 1) {
                if let Ok(txt) = std::fs::read_to_string(path) {
                    g.push(' ');
                    g.push_str(&txt);
                }
            }
        }
        // Motion keys: overlay position, dynamic scale, rotate and opacity schedule.
        assert!(g.contains("main_w-overlay_w)/2+(") && g.contains("main_h-overlay_h)/2+("), "{g}");
        assert!(g.contains("clip((") && g.contains("eval=frame:flags=lanczos"), "{g}");
        assert!(g.contains("rotate=angle=") && g.contains("*PI/180"), "{g}");
        assert!(g.contains("sendcmd=f=kfop") && g.contains("colorchannelmixer@kfa"), "{g}");
        // Volume keys and ducking to 25 percent under the voice clip.
        assert!(g.contains("volume='") && g.contains(":eval=frame"), "{g}");
        assert!(g.contains("*if(between(t+0.000000,1.000000,2.000000),0.25,1)"), "{g}");
    }

    #[test]
    fn crop_rotate_and_flip_follow_the_clip() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0, name: "a.mp4".into(), path: PathBuf::from("/tmp/a.mp4"), kind: TrackKind::Video,
            duration: 8.0, width: 1920, height: 1080, fps: 30.0, has_audio: false, cache_key: "k".into(), is_image: false,
        });
        let cid = p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        {
            let c = p.clip_mut(cid).unwrap();
            c.crop_on = true;
            c.crop_x = 0.1;
            c.crop_y = 0.2;
            c.crop_w = 0.5;
            c.crop_h = 0.6;
            c.flip_h = true;
            c.rotate90 = 1;
        }
        let cmd = build_export_command(&tools, &p, ExportOptions::hd1080(), Path::new("out.mp4")).unwrap();
        let graph: String = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect::<Vec<_>>().join(" ");
        // Crop -> hflip -> transpose=1, in that order.
        let i_crop = graph.find("crop=iw*0.500000:ih*0.600000:iw*0.100000:ih*0.200000").expect("crop filter");
        let i_flip = graph.find("hflip").expect("hflip filter");
        let i_rot = graph.find("transpose=1").expect("transpose filter");
        assert!(i_crop < i_flip && i_flip < i_rot, "{graph}");
        // Left turn and vertical flip.
        {
            let c = p.clip_mut(cid).unwrap();
            c.flip_h = false;
            c.flip_v = true;
            c.rotate90 = 3;
        }
        let cmd = build_export_command(&tools, &p, ExportOptions::hd1080(), Path::new("out.mp4")).unwrap();
        let graph: String = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect::<Vec<_>>().join(" ");
        assert!(graph.contains("vflip") && graph.contains("transpose=2"), "{graph}");
    }

    #[test]
    fn speed_presets_and_hardware_encoder_flags() {
        // CPU presets keep the same CRF and only change the speed preset.
        assert_eq!(encoder_args(HwEncoder::Cpu, 0, 16).join(" "), "-c:v libx264 -preset veryfast -crf 16 -profile:v high -pix_fmt yuv420p");
        assert!(encoder_args(HwEncoder::Cpu, 1, 16).join(" ").contains("-preset medium"));
        assert!(encoder_args(HwEncoder::Cpu, 2, 16).join(" ").contains("-preset slow"));
        // Hardware encoders keep the CRF/CQ quality target and switch presets.
        let nv_fast = encoder_args(HwEncoder::Nvenc, 0, 16).join(" ");
        let nv_bal = encoder_args(HwEncoder::Nvenc, 1, 16).join(" ");
        let nv_best = encoder_args(HwEncoder::Nvenc, 2, 16).join(" ");
        assert!(nv_fast.contains("h264_nvenc") && nv_fast.contains("-preset p3") && nv_fast.contains("-cq 16") && nv_fast.contains("-b:v 0"));
        assert!(nv_bal.contains("-preset p5") && nv_bal.contains("-rc-lookahead 32") && nv_bal.contains("-spatial-aq 1"));
        assert!(nv_best.contains("-preset p7") && nv_best.contains("-cq 16"));
        assert!(nv_bal.contains("-tune hq") && nv_bal.contains("-profile:v high"));
        let qsv = encoder_args(HwEncoder::Qsv, 1, 16).join(" ");
        assert!(qsv.contains("h264_qsv") && qsv.contains("-preset medium") && qsv.contains("-global_quality 16") && qsv.contains("-pix_fmt nv12"));
        let amf = encoder_args(HwEncoder::Amf, 2, 16).join(" ");
        assert!(amf.contains("h264_amf") && amf.contains("-quality quality") && amf.contains("-qp_i 16") && amf.contains("-qp_p 18"));
        // A chosen encoder replaces libx264 in the real export command.
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0, name: "a.mp4".into(), path: PathBuf::from("/tmp/a.mp4"), kind: TrackKind::Video,
            duration: 4.0, width: 1920, height: 1080, fps: 30.0, has_audio: true, cache_key: "k".into(), is_image: false,
        });
        p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let mut opts = ExportOptions::hd1080();
        opts.encoder = HwEncoder::Nvenc;
        opts.speed = 0;
        let cmd = build_export_command(&tools, &p, opts, Path::new("out.mp4")).unwrap();
        let all: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let all = all.join(" ");
        assert!(all.contains("h264_nvenc") && !all.contains("libx264"), "{all}");
        assert!(all.contains("-preset p3") && all.contains("-cq 16"));
        // Every hardware choice is distinct and CPU is the only fallback.
        assert!(HwEncoder::Nvenc.is_hw() && HwEncoder::Qsv.is_hw() && HwEncoder::Amf.is_hw());
        assert!(!HwEncoder::Cpu.is_hw() && !HwEncoder::Auto.is_hw());
        assert_ne!(HwEncoder::Auto.id(), HwEncoder::Cpu.id());
    }

    #[test]
    fn command_has_two_layers_audio_and_no_watermark() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let p = sample_project();
        let cmd = build_export_command(&tools, &p, ExportOptions::hd1080(), Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let all = args.join(" ");
        assert!(all.contains("overlay"));
        assert!(all.contains("amix=inputs=3"));
        assert!(all.contains("1920x1080"));
        assert!(all.contains("libx264"));
        assert!(all.contains("-crf 16"));
        assert!(all.contains("-preset medium"));
        assert!(all.contains("out.mp4"));
        assert!(!all.contains("drawtext"));
    }

    #[test]
    fn source_export_keeps_resolution_and_frame_rate_without_scaling() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "a.mp4".into(),
            path: PathBuf::from("/tmp/a.mp4"),
            kind: TrackKind::Video,
            duration: 4.0,
            width: 1920,
            height: 1080,
            fps: 29.97,
            has_audio: true,
            cache_key: "k".into(),
            is_image: false,
        });
        p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let opts = ExportOptions::source(1920, 1080, 30);
        let cmd = build_export_command(&tools, &p, opts, Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let all = args.join(" ");
        let filters = args.iter().position(|a| a == "-filter_complex").map(|i| args[i + 1].clone()).unwrap_or_default();
        // Same size: no scale filter for the clip (the canvas is 1920x1080).
        assert!(!filters.contains("scale=1920:1080"), "{filters}");
        assert!(all.contains("-crf 16"));
        assert!(all.contains("-preset medium"));
    }

    #[test]
    fn speed_and_fades_are_in_the_filter_graph() {
        let tools = MediaTools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "a.mp4".into(),
            path: PathBuf::from("/tmp/a.mp4"),
            kind: TrackKind::Video,
            duration: 8.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            cache_key: "k".into(),
            is_image: false,
        });
        let cid = p.add_clip(0, aid, 0.0, 0.0, 4.0, 1.0).unwrap();
        {
            let c = p.clip_mut(cid).unwrap();
            c.speed = 2.0;
            c.fade_in = 0.5;
            c.fade_out = 0.5;
            c.blur = 4.0;
            c.saturation = 0.0;
        }
        let cmd = build_export_command(&tools, &p, ExportOptions::source(1920, 1080, 30), Path::new("out.mp4")).unwrap();
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        let filters = args.iter().position(|a| a == "-filter_complex").map(|i| args[i + 1].clone()).unwrap_or_default();
        assert!(filters.contains("setpts=(PTS-STARTPTS)/2.000000"), "{filters}");
        assert!(filters.contains("atempo=2.000000"), "{filters}");
        assert!(filters.contains("fade=t=in"), "{filters}");
        assert!(filters.contains("afade=t=out"), "{filters}");
        assert!(filters.contains("boxblur=4.000:1"), "{filters}");
        assert!(filters.contains("saturation=0.0000"), "{filters}");
    }

    #[test]
    fn parses_ffmpeg_clock() {
        assert!((parse_time("frame=1 time=00:01:02.50 bitrate=1").unwrap() - 62.5).abs() < 1e-6);
        assert!(parse_time("no clock").is_none());
    }
}
