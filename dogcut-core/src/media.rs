use crate::model::{Asset, TrackKind};
use crate::process::hidden_command;
use serde_json::Value;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Preview copies are written at 720p and at the source frame rate, capped
/// at 30 fps. Full-quality export reads the original file and is not limited
/// by these numbers.
pub const PROXY_MAX_FPS: f64 = 30.0;
pub const PROXY_HEIGHT: u32 = 720;
/// Bump this when the preview format changes so old caches are rebuilt.
const CACHE_VERSION: &str = "v2-720p-q2";

/// Preview frame rate for a source with `source_fps` frames per second.
pub fn preview_fps(source_fps: f64) -> f64 {
    if source_fps <= 0.0 {
        30.0
    } else {
        source_fps.min(PROXY_MAX_FPS).max(1.0)
    }
}

/// Folder that holds saved DogCut projects shown on the home screen.
pub fn default_projects_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("DOGCUT_PROJECTS_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("DogCut").join("projects");
        }
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(data).join("dogcut").join("projects");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local").join("share").join("dogcut").join("projects");
    }
    std::env::temp_dir().join("dogcut-projects")
}

#[derive(Clone, Debug)]
pub struct MediaTools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

impl MediaTools {
    /// Look for bundled tools first, then the system PATH.
    pub fn discover() -> Self {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some(dir) = std::env::var_os("DOGCUT_FFMPEG_DIR") {
            dirs.push(PathBuf::from(dir));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                dirs.push(dir.to_path_buf());
                dirs.push(dir.join("ffmpeg"));
                if let Some(parent) = dir.parent() {
                    dirs.push(parent.join("vendor").join("ffmpeg").join("bin"));
                }
            }
        }
        for dir in dirs {
            let ffmpeg = dir.join(exe_name("ffmpeg"));
            let ffprobe = dir.join(exe_name("ffprobe"));
            if ffmpeg.is_file() && ffprobe.is_file() {
                return Self { ffmpeg, ffprobe };
            }
        }
        Self {
            ffmpeg: PathBuf::from(exe_name("ffmpeg")),
            ffprobe: PathBuf::from(exe_name("ffprobe")),
        }
    }

    pub fn available(&self) -> bool {
        hidden_command(&self.ffmpeg)
            .arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

pub fn default_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("DOGCUT_CACHE_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("DogCut").join("cache");
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(xdg).join("dogcut");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".cache").join("dogcut");
    }
    std::env::temp_dir().join("dogcut-cache")
}

pub fn asset_cache_dir(cache_dir: &Path, key: &str) -> PathBuf {
    cache_dir.join("assets").join(key)
}

pub fn proxy_video_path(cache_dir: &Path, asset: &Asset) -> PathBuf {
    asset_cache_dir(cache_dir, &asset.cache_key).join("proxy.mjpeg")
}

pub fn proxy_audio_path(cache_dir: &Path, asset: &Asset) -> PathBuf {
    asset_cache_dir(cache_dir, &asset.cache_key).join("audio.wav")
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn cache_key_for(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut seed = CACHE_VERSION.as_bytes().to_vec();
    seed.extend_from_slice(canonical.to_string_lossy().as_bytes());
    if let Ok(meta) = std::fs::metadata(path) {
        seed.extend_from_slice(&meta.len().to_le_bytes());
        if let Ok(t) = meta.modified() {
            if let Ok(d) = t.duration_since(UNIX_EPOCH) {
                seed.extend_from_slice(&d.as_secs().to_le_bytes());
                seed.extend_from_slice(&d.subsec_nanos().to_le_bytes());
            }
        }
    }
    format!("{:016x}", fnv1a(&seed))
}

fn parse_rate(s: &str) -> Option<f64> {
    if let Some((a, b)) = s.split_once('/') {
        let a: f64 = a.parse().ok()?;
        let b: f64 = b.parse().ok()?;
        if b > 0.0 && a > 0.0 {
            return Some(a / b);
        }
        None
    } else {
        s.parse::<f64>().ok().filter(|v| *v > 0.0)
    }
}

pub fn probe(tools: &MediaTools, path: &Path) -> Result<Value, String> {
    let output = hidden_command(&tools.ffprobe)
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .output()
        .map_err(|e| {
            format!(
                "Could not start ffprobe ({}). Keep ffmpeg and ffprobe next to DogCut.exe. ({e})",
                tools.ffprobe.display()
            )
        })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Could not read this file: {}", err.trim()));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("Could not read file details: {e}"))
}

fn run_ffmpeg(tools: &MediaTools, args: &[&OsStr], what: &str) -> Result<(), String> {
    let output = hidden_command(&tools.ffmpeg)
        .args(args)
        .stdout(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("Could not start ffmpeg for {what}: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail: String = err.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
        Err(format!("Could not prepare {what}: {tail}"))
    }
}

/// True for still image files that DogCut imports as photo clips.
pub fn is_image_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("jpg" | "jpeg" | "png" | "bmp" | "webp")
    )
}

/// Read a media file, make a small preview copy and an audio copy if needed.
/// Existing cache entries are reused, so opening a project again is fast.
pub fn prepare_asset(tools: &MediaTools, cache_dir: &Path, path: &Path) -> Result<Asset, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let key = cache_key_for(&canonical);
    let dir = asset_cache_dir(cache_dir, &key);
    let meta_path = dir.join("meta.json");

    if meta_path.is_file() {
        if let Ok(text) = std::fs::read_to_string(&meta_path) {
            if let Ok(mut asset) = serde_json::from_str::<Asset>(&text) {
                let proxy_ok = if asset.kind == TrackKind::Video {
                    dir.join("proxy.mjpeg").is_file()
                } else {
                    true
                };
                let audio_ok = !asset.has_audio || dir.join("audio.wav").is_file();
                if proxy_ok && audio_ok {
                    asset.path = canonical.clone();
                    return Ok(asset);
                }
            }
        }
    }

    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create cache folder: {e}"))?;
    let info = probe(tools, &canonical)?;
    let streams = info.get("streams").and_then(Value::as_array).cloned().unwrap_or_default();
    let format = info.get("format").cloned().unwrap_or(Value::Null);

    let video = streams.iter().find(|s| s.get("codec_type").and_then(Value::as_str) == Some("video"));
    let audio = streams.iter().find(|s| s.get("codec_type").and_then(Value::as_str) == Some("audio"));

    let fmt_dur: f64 = format
        .get("duration")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);

    let is_image = is_image_path(&canonical);
    let (kind, duration, width, height, fps, is_image) = if is_image {
        let v = video.ok_or_else(|| format!("{} is not a supported image.", path.display()))?;
        let width = v.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
        let height = v.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
        // A photo becomes a 5 second still clip on the timeline.
        (TrackKind::Video, 5.0, width, height, 30.0, true)
    } else if let Some(v) = video {
        let width = v.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
        let height = v.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
        let vdur: f64 = v
            .get("duration")
            .and_then(Value::as_str)
            .and_then(|s| s.parse().ok())
            .unwrap_or(fmt_dur);
        let fps = v
            .get("avg_frame_rate")
            .and_then(Value::as_str)
            .and_then(parse_rate)
            .or_else(|| v.get("r_frame_rate").and_then(Value::as_str).and_then(parse_rate))
            .unwrap_or(30.0);
        (TrackKind::Video, vdur, width, height, fps, false)
    } else if audio.is_some() {
        (TrackKind::Audio, fmt_dur, 0, 0, 0.0, false)
    } else {
        return Err(format!("{} has no video or audio stream.", path.display()));
    };

    if duration <= 0.01 {
        return Err(format!("{} has no usable length.", path.display()));
    }
    if width > 16384 || height > 16384 {
        return Err(format!("{} has an unsupported frame size.", path.display()));
    }

    let has_audio = if is_image { false } else { audio.is_some() };

    if kind == TrackKind::Video {
        let proxy = dir.join("proxy.mjpeg");
        let args: Vec<std::ffi::OsString> = if is_image {
            vec![
                "-y".into(),
                "-v".into(),
                "error".into(),
                "-i".into(),
                canonical.as_os_str().to_os_string(),
                "-frames:v".into(),
                "1".into(),
                "-vf".into(),
                format!("scale=-2:{PROXY_HEIGHT}:flags=lanczos").into(),
                "-c:v".into(),
                "mjpeg".into(),
                "-q:v".into(),
                "2".into(),
                proxy.as_os_str().to_os_string(),
            ]
        } else {
            let fps = preview_fps(fps);
            // Keep the source frame rate (up to 30 fps), scale with Lanczos and
            // encode at high JPEG quality so the preview stays sharp.
            let filter = format!("fps={fps:.6},scale=-2:{PROXY_HEIGHT}:flags=lanczos");
            vec![
                "-y".into(),
                "-v".into(),
                "error".into(),
                "-i".into(),
                canonical.as_os_str().to_os_string(),
                "-an".into(),
                "-vf".into(),
                filter.into(),
                "-c:v".into(),
                "mjpeg".into(),
                "-q:v".into(),
                "2".into(),
                proxy.as_os_str().to_os_string(),
            ]
        };
        let arg_refs: Vec<&OsStr> = args.iter().map(|s| s.as_os_str()).collect();
        run_ffmpeg(tools, &arg_refs, "video preview")?;
    }

    if has_audio {
        let wav = dir.join("audio.wav");
        let arg_refs: Vec<&OsStr> = vec![
            OsStr::new("-y"),
            OsStr::new("-v"),
            OsStr::new("error"),
            OsStr::new("-i"),
            canonical.as_os_str(),
            OsStr::new("-vn"),
            OsStr::new("-ac"),
            OsStr::new("2"),
            OsStr::new("-ar"),
            OsStr::new("48000"),
            OsStr::new("-c:a"),
            OsStr::new("pcm_s16le"),
            OsStr::new("-threads"),
            OsStr::new("1"),
            wav.as_os_str(),
        ];
        run_ffmpeg(tools, &arg_refs, "audio")?;
    }

    let asset = Asset {
        id: 0,
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Media".into()),
        path: canonical,
        kind,
        duration,
        width,
        height,
        fps,
        has_audio,
        cache_key: key,
        is_image,
    };
    let text = serde_json::to_string_pretty(&asset).map_err(|e| e.to_string())?;
    std::fs::write(&meta_path, text).map_err(|e| format!("Could not save media cache: {e}"))?;
    Ok(asset)
}
