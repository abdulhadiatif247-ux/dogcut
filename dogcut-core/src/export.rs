use crate::media::MediaTools;
use crate::model::{Project, TrackKind};
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub crf: u8,
}

impl ExportOptions {
    pub fn hd720() -> Self {
        Self { width: 1280, height: 720, fps: 30, crf: 20 }
    }
    pub fn hd1080() -> Self {
        Self { width: 1920, height: 1080, fps: 30, crf: 20 }
    }
}

struct InputClip<'a> {
    clip: &'a crate::model::Clip,
    asset: &'a crate::model::Asset,
    input: usize,
    is_video: bool,
}

fn fmt(v: f64) -> String {
    format!("{v:.6}")
}

/// Build the ffmpeg command for the current timeline. Video tracks are layered
/// from bottom to top; all audio tracks are mixed together. No logo, no
/// watermark and no metadata are added.
pub fn build_export_command(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
) -> Result<Command, String> {
    let total = project.total_duration();
    if total <= 0.05 {
        return Err("The timeline is empty.".into());
    }
    let w = opts.width;
    let h = opts.height;
    let fps = opts.fps.max(1);
    let mut args: Vec<String> = Vec::new();
    args.push("-y".into());
    args.push("-hide_banner".into());
    args.push("-v".into());
    args.push("error".into());
    // Input 0: black canvas for the whole timeline.
    args.push("-f".into());
    args.push("lavfi".into());
    args.push("-t".into());
    args.push(fmt(total));
    args.push("-i".into());
    args.push(format!("color=c=black:s={w}x{h}:r={fps}"));

    let mut clips: Vec<InputClip> = Vec::new();
    let mut next_input = 1usize;

    // Video clips, ordered by track (bottom first), then start time.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video) {
        let mut ordered: Vec<&crate::model::Clip> = track.clips.iter().collect();
        ordered.sort_by(|a, b| a.start.total_cmp(&b.start));
        for clip in ordered {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if asset.kind != TrackKind::Video {
                continue;
            }
            args.push("-ss".into());
            args.push(fmt(clip.in_point));
            args.push("-t".into());
            args.push(fmt(clip.duration));
            args.push("-i".into());
            args.push(asset.path.to_string_lossy().to_string());
            clips.push(InputClip { clip, asset, input: next_input, is_video: true });
            next_input += 1;
        }
    }
    // Audio-only clips.
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Audio) {
        let mut ordered: Vec<&crate::model::Clip> = track.clips.iter().collect();
        ordered.sort_by(|a, b| a.start.total_cmp(&b.start));
        for clip in ordered {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if !asset.has_audio {
                continue;
            }
            args.push("-ss".into());
            args.push(fmt(clip.in_point));
            args.push("-t".into());
            args.push(fmt(clip.duration));
            args.push("-i".into());
            args.push(asset.path.to_string_lossy().to_string());
            clips.push(InputClip { clip, asset, input: next_input, is_video: false });
            next_input += 1;
        }
    }

    let mut filters: Vec<String> = Vec::new();
    // Video composite.
    let video_count = clips.iter().filter(|c| c.is_video).count();
    let mut bg = "bg0".to_string();
    if video_count == 0 {
        filters.push(format!("[0:v]format=yuv420p[vout]"));
    } else {
        filters.push(format!("[0:v]format=rgba[bg0]"));
        let mut vn = 0usize;
        for c in clips.iter().filter(|c| c.is_video) {
            let start = c.clip.start;
            filters.push(format!(
                "[{}:v]trim=duration={},setpts=PTS-STARTPTS,scale={}:{}:force_original_aspect_ratio=decrease,format=rgba,pad={}:{}:(ow-iw)/2:(oh-ih)/2:color=0x00000000,fps={},setpts=PTS+{}/TB[v{}]",
                c.input, fmt(c.clip.duration), w, h, w, h, fps, fmt(start), vn
            ));
            let next_bg = format!("bg{}", vn + 1);
            filters.push(format!("[{bg}][v{vn}]overlay=eof_action=pass:shortest=0[{next_bg}]"));
            bg = next_bg;
            vn += 1;
        }
        filters.push(format!("[{bg}]format=yuv420p[vout]"));
    }

    // Audio mix.
    let mut an = 0usize;
    for c in clips.iter().filter(|c| c.asset.has_audio && c.clip.volume > 0.0001) {
        let ms = (c.clip.start * 1000.0).round().max(0.0) as u64;
        filters.push(format!(
            "[{}:a]atrim=duration={},asetpts=PTS-STARTPTS,volume={:.4},aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,adelay={}:all=1[a{}]",
            c.input,
            fmt(c.clip.duration),
            c.clip.volume,
            ms,
            an
        ));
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

    args.push("-filter_complex".into());
    args.push(filters.join(";"));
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
    args.push("-c:v".into());
    args.push("libx264".into());
    args.push("-preset".into());
    args.push("veryfast".into());
    args.push("-crf".into());
    args.push(opts.crf.clamp(0, 51).to_string());
    args.push("-pix_fmt".into());
    args.push("yuv420p".into());
    args.push("-c:a".into());
    args.push("aac".into());
    args.push("-b:a".into());
    args.push("192k".into());
    args.push("-movflags".into());
    args.push("+faststart".into());
    args.push("-map_metadata".into());
    args.push("-1".into());
    args.push(output.to_string_lossy().to_string());

    let mut cmd = Command::new(&tools.ffmpeg);
    cmd.args(&args);
    Ok(cmd)
}

/// Run an export and report progress from 0 to 1.
pub fn export_video(
    tools: &MediaTools,
    project: &Project,
    opts: ExportOptions,
    output: &Path,
    mut on_progress: impl FnMut(f32, String),
) -> Result<PathBuf, String> {
    let total = project.total_duration();
    let mut cmd = build_export_command(tools, project, opts, output)?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags_no_window();
    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "Could not start ffmpeg ({}). Keep ffmpeg next to DogCut.exe. ({e})",
            tools.ffmpeg.display()
        )
    })?;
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

trait NoWindow {
    fn creation_flags_no_window(&mut self) -> &mut Self;
}

impl NoWindow for Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(0x08000000);
        }
        self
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
        });
        p.add_clip(0, aid, 0.0, 1.0, 2.0, 0.5).unwrap();
        p.add_clip(1, aid, 1.0, 0.0, 2.0, 1.0).unwrap();
        p.add_clip(2, music, 0.5, 0.0, 1.0, 0.8).unwrap();
        p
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
        assert!(all.contains("out.mp4"));
        assert!(!all.contains("drawtext"));
    }

    #[test]
    fn parses_ffmpeg_clock() {
        assert!((parse_time("frame=1 time=00:01:02.50 bitrate=1").unwrap() - 62.5).abs() < 1e-6);
        assert!(parse_time("no clock").is_none());
    }
}
