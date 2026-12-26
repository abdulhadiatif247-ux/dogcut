use crate::audio::AudioEngine;
use crate::theme::{self, *};
use dogcut_core::audio::{AudioBank, PcmWav, TimelineAudio};
use dogcut_core::export::{export_video, ExportOptions};
use dogcut_core::media::{default_cache_dir, prepare_asset, proxy_audio_path, MediaTools};
use dogcut_core::model::{Asset, Project, TrackKind};
use dogcut_core::preview::{synthetic_frame, PreviewEngine};
use dogcut_core::selftest::process_memory_bytes;
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect,
    Rounding, ScrollArea, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const HEADER_W: f32 = 104.0;
const RULER_H: f32 = 26.0;
const TRACK_H: f32 = 58.0;
const TRACK_GAP: f32 = 6.0;
const EDGE: f32 = 7.0;
const MEM_TARGET_MB: f64 = 100.0;

struct ImportResult {
    result: Result<Asset, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragMode {
    Move,
    TrimLeft,
    TrimRight,
}

#[derive(Clone)]
struct DragState {
    clip_id: u64,
    mode: DragMode,
    press_x: f32,
    press_y: f32,
    origin_start: f64,
    origin_in: f64,
    origin_dur: f64,
    origin_track: usize,
}

struct ClipHit {
    clip_id: u64,
    track: usize,
    rect: Rect,
}

enum ExportMsg {
    Progress(f32, String),
    Done(Result<PathBuf, String>),
}

struct ExportState {
    progress: f32,
    label: String,
    path: PathBuf,
}

struct MemTest {
    frames: Vec<image::RgbaImage>,
    canvas: image::RgbaImage,
    remaining: u32,
    total: u32,
    peak: u64,
    start: u64,
}

pub struct DogCutApp {
    project: Project,
    tools: MediaTools,
    cache_dir: PathBuf,
    preview: PreviewEngine,
    bank: AudioBank,
    audio: AudioEngine,
    project_path: Option<PathBuf>,
    dirty: bool,
    selected_clip: Option<u64>,
    selected_track: Option<usize>,
    playhead: f64,
    playing: bool,
    play_from: f64,
    play_started: Instant,
    zoom: f32,
    scroll_x: f32,
    scroll_y: f32,
    snap: bool,
    undo: Vec<Project>,
    redo: Vec<Project>,
    status: String,
    import_tx: Sender<ImportResult>,
    import_rx: Receiver<ImportResult>,
    pending_imports: usize,
    preview_tex: Option<TextureHandle>,
    preview_key: (u64, u64),
    preview_rev: u64,
    drag: Option<DragState>,
    last_timeline_width: f32,
    show_export: bool,
    export_size: u8,
    export_fps: u32,
    export_rx: Option<Receiver<ExportMsg>>,
    exporting: Option<ExportState>,
    export_result: Option<Result<PathBuf, String>>,
    show_perf: bool,
    mem_now: u64,
    mem_peak: u64,
    mem_last: Instant,
    mem_test: Option<MemTest>,
    mem_report: Option<String>,
    started: Instant,
}

impl DogCutApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let tools = MediaTools::discover();
        let cache_dir = default_cache_dir();
        let (import_tx, import_rx) = mpsc::channel();
        let (mem_now, mem_peak) = process_memory_bytes();
        let mut status = "Drop video or audio files anywhere to start.".to_string();
        if !tools.available() {
            status = "ffmpeg was not found. Keep ffmpeg.exe and ffprobe.exe next to DogCut.exe.".into();
        }
        Self {
            project: Project::new(),
            preview: PreviewEngine::new(cache_dir.clone()),
            tools,
            cache_dir,
            bank: AudioBank::new(),
            audio: AudioEngine::new(),
            project_path: None,
            dirty: false,
            selected_clip: None,
            selected_track: None,
            playhead: 0.0,
            playing: false,
            play_from: 0.0,
            play_started: Instant::now(),
            zoom: 10.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            snap: true,
            undo: Vec::new(),
            redo: Vec::new(),
            status,
            import_tx,
            import_rx,
            pending_imports: 0,
            preview_tex: None,
            preview_key: (u64::MAX, u64::MAX),
            preview_rev: 0,
            drag: None,
            last_timeline_width: 800.0,
            show_export: false,
            export_size: 1,
            export_fps: 30,
            export_rx: None,
            exporting: None,
            export_result: None,
            show_perf: false,
            mem_now,
            mem_peak,
            mem_last: Instant::now(),
            mem_test: None,
            mem_report: None,
            started: Instant::now(),
        }
    }

    // ------------------------------------------------------------------
    // Project history and state helpers
    // ------------------------------------------------------------------

    fn total_duration(&self) -> f64 {
        self.project.total_duration()
    }

    fn push_undo(&mut self) {
        if self.undo.len() >= 50 {
            self.undo.remove(0);
        }
        self.undo.push(self.project.clone());
        self.redo.clear();
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
    }

    fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    fn validate_selection(&mut self) {
        if let Some(id) = self.selected_clip {
            if self.project.clip(id).is_none() {
                self.selected_clip = None;
            }
        }
    }

    fn load_audio_bank(&mut self) {
        self.bank.clear();
        for asset in &self.project.assets {
            if asset.has_audio {
                let path = proxy_audio_path(&self.cache_dir, asset);
                if let Ok(wav) = PcmWav::open(&path) {
                    self.bank.insert(asset.id, std::sync::Arc::new(wav));
                }
            }
        }
    }

    fn load_audio_for(&mut self, asset_id: u64) {
        if let Some(asset) = self.project.asset(asset_id).cloned() {
            if asset.has_audio {
                let path = proxy_audio_path(&self.cache_dir, &asset);
                if let Ok(wav) = PcmWav::open(&path) {
                    self.bank.insert(asset_id, std::sync::Arc::new(wav));
                }
            }
        }
    }

    fn undo(&mut self) {
        self.pause();
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.project, prev));
            self.after_history_change();
            self.status = "Undo".into();
        }
    }

    fn redo(&mut self) {
        self.pause();
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.project, next));
            self.after_history_change();
            self.status = "Redo".into();
        }
    }

    fn after_history_change(&mut self) {
        self.validate_selection();
        self.load_audio_bank();
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        let total = self.total_duration();
        if self.playhead > total {
            self.playhead = total;
        }
    }

    // ------------------------------------------------------------------
    // Playback
    // ------------------------------------------------------------------

    fn pause(&mut self) {
        if self.playing {
            let total = self.total_duration();
            self.playhead = (self.play_from + self.play_started.elapsed().as_secs_f64()).min(total);
            self.playing = false;
            self.audio.stop();
        }
    }

    fn start_playback(&mut self, ctx: &egui::Context) {
        let total = self.total_duration();
        if total <= 0.02 {
            self.status = "Add a clip before playing.".into();
            return;
        }
        if self.playhead >= total - 0.02 {
            self.playhead = 0.0;
        }
        self.playing = true;
        self.play_from = self.playhead;
        self.play_started = Instant::now();
        let mut mix = TimelineAudio::from_project(&self.project, &self.bank);
        mix.seek(self.playhead);
        self.audio.play(mix);
        ctx.request_repaint();
    }

    fn toggle_play(&mut self, ctx: &egui::Context) {
        if self.playing {
            self.pause();
        } else {
            self.start_playback(ctx);
        }
        self.sync_audio_if_playing();
    }

    fn sync_audio_if_playing(&mut self) {
        if self.playing {
            let mut mix = TimelineAudio::from_project(&self.project, &self.bank);
            mix.seek(self.playhead);
            self.audio.play(mix);
        }
    }

    fn update_playback(&mut self, ctx: &egui::Context) {
        if !self.playing {
            return;
        }
        let total = self.total_duration();
        let t = self.play_from + self.play_started.elapsed().as_secs_f64();
        if t >= total {
            self.playhead = total;
            self.playing = false;
            self.audio.stop();
        } else {
            self.playhead = t;
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    fn seek(&mut self, t: f64) {
        self.pause();
        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
    }

    // ------------------------------------------------------------------
    // Import, open, save
    // ------------------------------------------------------------------

    fn queue_import(&mut self, paths: Vec<PathBuf>) {
        let files: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        if files.is_empty() {
            return;
        }
        for path in files {
            let tools = self.tools.clone();
            let cache = self.cache_dir.clone();
            let tx = self.import_tx.clone();
            self.pending_imports += 1;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "file".into());
            self.status = format!("Preparing {name}...");
            std::thread::spawn(move || {
                let result = prepare_asset(&tools, &cache, &path);
                let _ = tx.send(ImportResult { result });
            });
        }
    }

    fn poll_imports(&mut self) {
        let messages: Vec<ImportResult> = self.import_rx.try_iter().collect();
        for msg in messages {
            self.pending_imports = self.pending_imports.saturating_sub(1);
            match msg.result {
                Ok(asset) => {
                    self.pause();
                    let name = asset.name.clone();
                    self.push_undo();
                    let id = self.project.add_asset(asset);
                    self.load_audio_for(id);
                    let clip = self.project.append_asset(id);
                    if let Some(cid) = clip {
                        self.selected_clip = Some(cid);
                        self.status = format!("Added {name}");
                    } else {
                        self.status = format!("Could not place {name} on the timeline.");
                    }
                    self.preview_rev = self.preview_rev.wrapping_add(1);
                }
                Err(e) => {
                    self.status = e;
                }
            }
        }
    }

    fn add_existing_asset(&mut self, asset_id: u64) {
        self.pause();
        self.push_undo();
        match self.project.append_asset(asset_id) {
            Some(cid) => {
                self.selected_clip = Some(cid);
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.status = "Added to timeline".into();
            }
            None => {
                self.undo.pop();
                self.status = "Could not add this file to the timeline.".into();
            }
        }
    }

    fn open_project_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("DogCut project", &["dogcut"])
            .pick_file()
        {
            self.open_project(path);
        }
    }

    fn open_project(&mut self, path: PathBuf) {
        self.pause();
        match Project::load(&path) {
            Ok(mut project) => {
                self.status = "Checking media...".into();
                for asset in &mut project.assets {
                    if let Ok(fresh) = prepare_asset(&self.tools, &self.cache_dir, &asset.path) {
                        asset.duration = fresh.duration;
                        asset.width = fresh.width;
                        asset.height = fresh.height;
                        asset.fps = fresh.fps;
                        asset.has_audio = fresh.has_audio;
                        asset.kind = fresh.kind;
                    }
                }
                self.project = project;
                self.project_path = Some(path.clone());
                self.dirty = false;
                self.selected_clip = None;
                self.selected_track = None;
                self.playhead = 0.0;
                self.zoom = 10.0;
                self.scroll_x = 0.0;
                self.scroll_y = 0.0;
                self.clear_history();
                self.preview.clear();
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.load_audio_bank();
                self.status = format!(
                    "Opened {}",
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                );
            }
            Err(e) => self.status = e,
        }
    }

    fn save_project(&mut self, ask_path: bool) {
        let path = if !ask_path {
            self.project_path.clone()
        } else {
            let default_name = format!("{}.dogcut", self.project.name);
            rfd::FileDialog::new()
                .add_filter("DogCut project", &["dogcut"])
                .set_file_name(&default_name)
                .save_file()
        };
        let Some(mut path) = path else { return };
        if path.extension().is_none() {
            path.set_extension("dogcut");
        }
        if let Some(stem) = path.file_stem() {
            self.project.name = stem.to_string_lossy().to_string();
        }
        match self.project.save(&path) {
            Ok(()) => {
                self.project_path = Some(path.clone());
                self.dirty = false;
                self.status = format!(
                    "Saved {}",
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                );
            }
            Err(e) => self.status = e,
        }
    }

    // ------------------------------------------------------------------
    // Editing
    // ------------------------------------------------------------------

    fn split_selected(&mut self) {
        self.pause();
        self.push_undo();
        let n = self.project.split_at(self.selected_clip, self.playhead);
        if n == 0 {
            self.undo.pop();
            self.status = "Move the playhead inside a clip to split it.".into();
        } else {
            self.status = "Split".into();
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.selected_clip else { return };
        self.pause();
        self.push_undo();
        if self.project.remove_clip(id).is_some() {
            self.selected_clip = None;
            self.drag = None;
            self.status = "Deleted clip".into();
            self.preview_rev = self.preview_rev.wrapping_add(1);
            let total = self.total_duration();
            if self.playhead > total {
                self.playhead = total;
            }
        } else {
            self.undo.pop();
        }
    }

    fn nudge_playhead(&mut self, delta: f64) {
        self.seek(self.playhead + delta);
    }

    fn fit_timeline(&mut self) {
        let total = self.total_duration();
        let width = (self.last_timeline_width - 40.0).max(100.0);
        self.zoom = ((width - 20.0) / (total.max(2.0) as f32 + 1.0)).clamp(2.0, 120.0);
        self.scroll_x = 0.0;
    }

    fn display_tracks(&self) -> Vec<usize> {
        let videos: Vec<usize> = self
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TrackKind::Video)
            .map(|(i, _)| i)
            .collect();
        let audios: Vec<usize> = self
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TrackKind::Audio)
            .map(|(i, _)| i)
            .collect();
        videos.into_iter().rev().chain(audios).collect()
    }

    fn snap_points(&self, ignore: Option<u64>) -> Vec<f64> {
        let mut pts = vec![0.0, self.playhead];
        for track in &self.project.tracks {
            for c in &track.clips {
                if Some(c.id) == ignore {
                    continue;
                }
                pts.push(c.start);
                pts.push(c.end());
            }
        }
        pts
    }

    fn snap_value(&self, value: f64, ignore: Option<u64>) -> Option<f64> {
        let threshold = 8.0 / self.zoom.max(0.1) as f64;
        let mut best: Option<(f64, f64)> = None;
        for p in self.snap_points(ignore) {
            let d = (value - p).abs();
            if d <= threshold && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((p, d));
            }
        }
        best.map(|(p, _)| p)
    }

    fn apply_drag(&mut self, drag: &DragState, pos: Pos2, display: &[usize], tracks_top: f32, content_left: f32) {
        let Some((cur_ti, _)) = self.project.locate_clip(drag.clip_id) else {
            self.drag = None;
            return;
        };
        let Some(clip_asset) = self
            .project
            .clip(drag.clip_id)
            .and_then(|c| self.project.asset(c.asset_id))
            .cloned()
        else {
            return;
        };
        let mut changed = false;

        match drag.mode {
            DragMode::Move => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let mut start = (drag.origin_start + dt).max(0.0);
                if self.snap {
                    let end = start + drag.origin_dur;
                    let s_snap = self.snap_value(start, Some(drag.clip_id));
                    let e_snap = self.snap_value(end, Some(drag.clip_id));
                    match (s_snap, e_snap) {
                        (Some(s), Some(e)) => {
                            if (s - start).abs() <= (e - end).abs() {
                                start = s;
                            } else {
                                start = e - drag.origin_dur;
                            }
                        }
                        (Some(s), None) => start = s,
                        (None, Some(e)) => start = e - drag.origin_dur,
                        _ => {}
                    }
                }
                start = start.max(0.0);

                // Pick the lane under the pointer if it can hold this clip.
                let target_lane = ((pos.y - tracks_top) / (TRACK_H + TRACK_GAP)).floor() as isize;
                let mut target_ti = cur_ti;
                if target_lane >= 0 && (target_lane as usize) < display.len() {
                    let candidate = display[target_lane as usize];
                    let tk = self.project.tracks[candidate].kind;
                    let ok = match tk {
                        TrackKind::Video => clip_asset.kind == TrackKind::Video,
                        TrackKind::Audio => clip_asset.has_audio && clip_asset.kind == TrackKind::Audio,
                    };
                    if ok {
                        target_ti = candidate;
                    }
                }
                let end = start + drag.origin_dur;
                if !self.project.overlaps(target_ti, Some(drag.clip_id), start, end) {
                    if target_ti != cur_ti {
                        if let Some(clip) = self.project.remove_clip(drag.clip_id) {
                            let mut moved = clip;
                            moved.start = start;
                            self.project.tracks[target_ti].clips.push(moved);
                            if self.selected_track.is_some() {
                                self.selected_track = Some(target_ti);
                            }
                            changed = true;
                        }
                    } else if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        if (c.start - start).abs() > 1e-9 {
                            c.start = start;
                            changed = true;
                        }
                    }
                }
            }
            DragMode::TrimLeft => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let end = drag.origin_start + drag.origin_dur;
                let mut ns = (drag.origin_start + dt).clamp(0.0, end - 0.05);
                if self.snap {
                    if let Some(s) = self.snap_value(ns, Some(drag.clip_id)) {
                        ns = s;
                    }
                }
                ns = ns.clamp(0.0, end - 0.05);
                // Never move the source in-point before the start of the file.
                if drag.origin_in + (ns - drag.origin_start) < 0.0 {
                    ns = drag.origin_start - drag.origin_in;
                }
                if !self.project.overlaps(cur_ti, Some(drag.clip_id), ns, end) {
                    if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        let new_in = (drag.origin_in + (ns - drag.origin_start)).max(0.0);
                        let new_dur = end - ns;
                        if (c.start - ns).abs() > 1e-9 || (c.duration - new_dur).abs() > 1e-9 {
                            c.start = ns;
                            c.in_point = new_in;
                            c.duration = new_dur;
                            changed = true;
                        }
                    }
                }
            }
            DragMode::TrimRight => {
                let dt = ((pos.x - drag.press_x) / self.zoom) as f64;
                let max_end = drag.origin_start + (clip_asset.duration - drag.origin_in);
                let mut ne = (drag.origin_start + drag.origin_dur + dt)
                    .clamp(drag.origin_start + 0.05, max_end);
                if self.snap {
                    if let Some(s) = self.snap_value(ne, Some(drag.clip_id)) {
                        ne = s;
                    }
                }
                ne = ne.clamp(drag.origin_start + 0.05, max_end);
                if !self.project.overlaps(cur_ti, Some(drag.clip_id), drag.origin_start, ne) {
                    if let Some(c) = self.project.clip_mut(drag.clip_id) {
                        let new_dur = ne - drag.origin_start;
                        if (c.duration - new_dur).abs() > 1e-9 {
                            c.duration = new_dur;
                            changed = true;
                        }
                    }
                }
            }
        }

        if changed {
            self.dirty = true;
            self.preview_rev = self.preview_rev.wrapping_add(1);
        }
        let _ = content_left;
    }

    // ------------------------------------------------------------------
    // Memory
    // ------------------------------------------------------------------

    fn sample_memory(&mut self) {
        if self.mem_last.elapsed() >= Duration::from_millis(500) {
            let (cur, peak) = process_memory_bytes();
            self.mem_now = cur;
            self.mem_peak = self.mem_peak.max(peak).max(cur);
            self.mem_last = Instant::now();
        }
    }

    fn start_mem_test(&mut self) {
        let frames = vec![
            synthetic_frame(1280, 720, 1),
            synthetic_frame(1280, 720, 2),
            synthetic_frame(1280, 720, 3),
        ];
        let canvas = frames[0].clone();
        let (start, _) = process_memory_bytes();
        self.mem_test = Some(MemTest {
            frames,
            canvas,
            remaining: 90,
            total: 90,
            peak: start,
            start,
        });
        self.mem_report = None;
    }

    fn run_mem_test_step(&mut self, ctx: &egui::Context) {
        let Some(test) = &mut self.mem_test else { return };
        for _ in 0..2 {
            if test.remaining == 0 {
                break;
            }
            let seed = test.remaining as i64;
            for (i, src) in test.frames.iter().enumerate() {
                let dx = ((seed * (i as i64 + 1) * 3) % 40) - 20;
                let dy = ((seed * (i as i64 + 2) * 2) % 24) - 12;
                image::imageops::replace(&mut test.canvas, src, dx, dy);
            }
            test.remaining -= 1;
        }
        let (cur, peak) = process_memory_bytes();
        test.peak = test.peak.max(peak).max(cur);
        if test.remaining == 0 {
            let peak = test.peak;
            let start = test.start;
            self.mem_report = Some(format!(
                "Stress test finished. Start {:.1} MB, peak {:.1} MB. 90 frames, three 720p layers.",
                start as f64 / 1048576.0,
                peak as f64 / 1048576.0
            ));
            self.mem_test = None;
            self.mem_peak = self.mem_peak.max(peak);
        } else {
            ctx.request_repaint();
        }
    }

    // ------------------------------------------------------------------
    // Export
    // ------------------------------------------------------------------

    fn start_export(&mut self, opts: ExportOptions, output: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.export_rx = Some(rx);
        self.exporting = Some(ExportState {
            progress: 0.0,
            label: "Starting encoder...".into(),
            path: output.clone(),
        });
        self.export_result = None;
        let tools = self.tools.clone();
        let project = self.project.clone();
        std::thread::spawn(move || {
            let result = export_video(&tools, &project, opts, &output, |p, text| {
                let _ = tx.send(ExportMsg::Progress(p, text));
            });
            let _ = tx.send(ExportMsg::Done(result));
        });
    }

    fn poll_export(&mut self) {
        let mut messages = Vec::new();
        if let Some(rx) = &self.export_rx {
            for m in rx.try_iter() {
                messages.push(m);
            }
        }
        for msg in messages {
            match msg {
                ExportMsg::Progress(p, text) => {
                    if let Some(st) = &mut self.exporting {
                        st.progress = p;
                        st.label = text;
                    }
                }
                ExportMsg::Done(result) => {
                    self.export_rx = None;
                    self.exporting = None;
                    match &result {
                        Ok(path) => {
                            self.status = format!(
                                "Export finished: {}",
                                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                            );
                        }
                        Err(e) => self.status = e.clone(),
                    }
                    self.export_result = Some(result);
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Input
    // ------------------------------------------------------------------

    fn handle_dropped(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.queue_import(dropped);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (command, shift, space, del, s, z, y, e, o, left, right) = ctx.input(|i| {
            (
                i.modifiers.command,
                i.modifiers.shift,
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::Z),
                i.key_pressed(egui::Key::Y),
                i.key_pressed(egui::Key::E),
                i.key_pressed(egui::Key::O),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if command && s {
            self.save_project(false);
        } else if command && o {
            self.open_project_dialog();
        } else if command && e {
            self.show_export = true;
        } else if command && z && !shift {
            self.undo();
        } else if (command && z && shift) || (command && y) {
            self.redo();
        } else if space {
            self.toggle_play(ctx);
        } else if del {
            self.delete_selected();
        } else if s && !command {
            self.split_selected();
        } else if left && !command {
            self.nudge_playhead(-1.0 / 30.0);
        } else if right && !command {
            self.nudge_playhead(1.0 / 30.0);
        }
    }

    // ------------------------------------------------------------------
    // UI: top bar
    // ------------------------------------------------------------------

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(50.0)
            .frame(
                Frame::none()
                    .fill(PANEL_2)
                    .inner_margin(Margin::symmetric(14.0, 0.0)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                theme::gradient_rect(
                    ui.painter(),
                    rect,
                    Color32::from_rgb(28, 28, 29),
                    Color32::from_rgb(17, 17, 18),
                    Rounding::ZERO,
                );
                ui.horizontal_centered(|ui| {
                    ui.add_space(2.0);
                    // Small simple mark: white rounded square with a black D.
                    let (mark_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter().rect_filled(mark_rect, Rounding::same(7.0), TEXT);
                    ui.painter().text(
                        mark_rect.center() + Vec2::new(0.0, -0.5),
                        Align2::CENTER_CENTER,
                        "D",
                        FontId::new(16.0, egui::FontFamily::Proportional),
                        BLACK,
                    );
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new("DogCut").size(18.0).strong().color(TEXT));
                    ui.add_space(8.0);
                    let (pill, _) = ui.allocate_exact_size(Vec2::new(36.0, 18.0), Sense::hover());
                    ui.painter().rect_filled(pill, Rounding::same(9.0), RAISED);
                    ui.painter().text(
                        pill.center(),
                        Align2::CENTER_CENTER,
                        "BETA",
                        FontId::new(9.0, egui::FontFamily::Proportional),
                        TEXT_2,
                    );
                    ui.add_space(18.0);
                    ui.label(egui::RichText::new(&self.project.name).size(13.5).color(TEXT));
                    ui.label(
                        egui::RichText::new(if self.dirty { "Unsaved" } else { "Saved" })
                            .size(11.0)
                            .color(TEXT_3),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::primary_button(ui, "Export").clicked() {
                            self.export_result = None;
                            self.show_export = true;
                        }
                        if theme::ghost_button(ui, "Save", false).clicked() {
                            self.save_project(self.project_path.is_none());
                        }
                        if theme::ghost_button(ui, "Open", false).clicked() {
                            self.open_project_dialog();
                        }
                        if theme::ghost_button(ui, "Performance", self.show_perf).clicked() {
                            self.show_perf = !self.show_perf;
                        }
                        ui.add_space(4.0);
                        if theme::ghost_button(ui, "Redo", false).clicked() {
                            self.redo();
                        }
                        if theme::ghost_button(ui, "Undo", false).clicked() {
                            self.undo();
                        }
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(format!("{:.0} MB", self.mem_now as f64 / 1048576.0))
                                .size(11.0)
                                .color(TEXT_3),
                        );
                    });
                });
            });
    }

    // ------------------------------------------------------------------
    // UI: media panel
    // ------------------------------------------------------------------

    fn media_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("media_panel")
            .exact_width(228.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(12.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Media").size(15.0).strong().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::ghost_button(ui, "Import", false).clicked() {
                            let files = rfd::FileDialog::new()
                                .add_filter("Video and audio", &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mp3", "wav", "m4a", "aac", "flac", "ogg"])
                                .pick_files();
                            if let Some(paths) = files {
                                self.queue_import(paths);
                            }
                        }
                    });
                });
                theme::divider(ui);
                ui.add_space(2.0);
                if self.pending_imports > 0 {
                    ui.label(
                        egui::RichText::new(format!("Preparing {} file(s)...", self.pending_imports))
                            .size(11.5)
                            .color(TEXT_2),
                    );
                }
                if self.project.assets.is_empty() {
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new("No media yet.")
                            .size(13.0)
                            .color(TEXT_2),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Drop video or audio files anywhere in this window.")
                            .size(12.0)
                            .color(TEXT_3),
                    );
                } else {
                    let mut add_id = None;
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            for asset in &self.project.assets {
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 54.0),
                                    Sense::click(),
                                );
                                let hovered = resp.hovered();
                                let fill = if hovered { RAISED } else { Color32::from_rgb(21, 21, 22) };
                                let p = ui.painter_at(rect);
                                p.rect_filled(rect, Rounding::same(7.0), fill);
                                p.rect_stroke(
                                    rect,
                                    Rounding::same(7.0),
                                    Stroke::new(1.0, if hovered { Color32::from_rgb(66, 66, 68) } else { BORDER_SOFT }),
                                );
                                let tag = if asset.kind == TrackKind::Video { "VIDEO" } else { "AUDIO" };
                                p.text(
                                    rect.left_top() + Vec2::new(10.0, 10.0),
                                    Align2::LEFT_TOP,
                                    tag,
                                    FontId::new(9.0, egui::FontFamily::Proportional),
                                    TEXT_3,
                                );
                                let dur = format!("{}  {}", theme::format_short(asset.duration), if asset.has_audio { "sound" } else { "silent" });
                                p.text(
                                    rect.right_top() + Vec2::new(-10.0, 10.0),
                                    Align2::RIGHT_TOP,
                                    dur,
                                    FontId::new(10.0, egui::FontFamily::Proportional),
                                    TEXT_3,
                                );
                                let name = truncate_name(&asset.name, 27);
                                p.text(
                                    rect.left_bottom() + Vec2::new(10.0, -11.0),
                                    Align2::LEFT_BOTTOM,
                                    name,
                                    FontId::new(12.5, egui::FontFamily::Proportional),
                                    TEXT,
                                );
                                if resp.clicked() {
                                    add_id = Some(asset.id);
                                }
                                resp.on_hover_text("Click to add to the timeline");
                            }
                        });
                    if let Some(id) = add_id {
                        self.add_existing_asset(id);
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        egui::RichText::new("Drag the clip edges to trim. S splits. Delete removes. Space plays.")
                            .size(11.0)
                            .color(TEXT_3),
                    );
                });
            });
    }

    // ------------------------------------------------------------------
    // UI: inspector
    // ------------------------------------------------------------------

    fn inspector(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector")
            .exact_width(250.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(12.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Inspector").size(15.0).strong().color(TEXT));
                theme::divider(ui);
                ui.add_space(4.0);

                if let Some(cid) = self.selected_clip {
                    if let Some(clip) = self.project.clip(cid).cloned() {
                        let asset = self.project.asset(clip.asset_id).cloned();
                        let track_name = self
                            .project
                            .locate_clip(cid)
                            .and_then(|(ti, _)| self.project.tracks.get(ti))
                            .map(|t| t.name.clone())
                            .unwrap_or_default();
                        theme::section_label(ui, "Clip");
                        ui.label(egui::RichText::new(truncate_name(&asset.as_ref().map(|a| a.name.clone()).unwrap_or_default(), 28)).size(13.5).color(TEXT));
                        ui.add_space(4.0);
                        egui::Grid::new("clip_info")
                            .num_columns(2)
                            .spacing([12.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Track").size(12.0).color(TEXT_3));
                                ui.label(egui::RichText::new(track_name).size(12.0).color(TEXT_2));
                                ui.end_row();
                                ui.label(egui::RichText::new("Starts").size(12.0).color(TEXT_3));
                                ui.label(egui::RichText::new(theme::format_time(clip.start)).size(12.0).color(TEXT_2));
                                ui.end_row();
                                ui.label(egui::RichText::new("Length").size(12.0).color(TEXT_3));
                                ui.label(egui::RichText::new(theme::format_time(clip.duration)).size(12.0).color(TEXT_2));
                                ui.end_row();
                                ui.label(egui::RichText::new("Source in").size(12.0).color(TEXT_3));
                                ui.label(egui::RichText::new(theme::format_time(clip.in_point)).size(12.0).color(TEXT_2));
                                ui.end_row();
                            });
                        ui.add_space(8.0);
                        theme::divider(ui);
                        ui.add_space(6.0);
                        theme::section_label(ui, "Volume");
                        let mut vol = clip.volume;
                        let resp = ui.add(
                            egui::Slider::new(&mut vol, 0.0..=2.0)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                        let started = resp.drag_started();
                        let changed = resp.changed();
                        if started {
                            self.push_undo();
                        }
                        if changed {
                            if let Some(c) = self.project.clip_mut(cid) {
                                c.volume = vol;
                            }
                            self.dirty = true;
                            self.preview_rev = self.preview_rev.wrapping_add(1);
                            self.sync_audio_if_playing();
                        }
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("{:.0}%", vol * 100.0)).size(13.0).color(TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::ghost_button(ui, "100%", false).clicked() {
                                    self.push_undo();
                                    if let Some(c) = self.project.clip_mut(cid) {
                                        c.volume = 1.0;
                                    }
                                    self.dirty = true;
                                    self.sync_audio_if_playing();
                                }
                            });
                        });
                        ui.add_space(10.0);
                        if asset.as_ref().map(|a| a.has_audio).unwrap_or(false) {
                            ui.label(
                                egui::RichText::new("0% is silent. 100% is the original level. 200% is +6 dB.")
                                    .size(11.0)
                                    .color(TEXT_3),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("This file has no audio stream.")
                                    .size(11.0)
                                    .color(TEXT_3),
                            );
                        }
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if theme::primary_button(ui, "Split at playhead").clicked() {
                                self.split_selected();
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if theme::ghost_button(ui, "Delete clip", false).clicked() {
                                self.delete_selected();
                            }
                        });
                    }
                } else {
                    theme::section_label(ui, "Project");
                    ui.label(egui::RichText::new(&self.project.name).size(15.0).color(TEXT));
                    ui.add_space(6.0);
                    egui::Grid::new("project_info")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Duration").size(12.0).color(TEXT_3));
                            ui.label(egui::RichText::new(theme::format_time(self.total_duration())).size(12.0).color(TEXT_2));
                            ui.end_row();
                            ui.label(egui::RichText::new("Video tracks").size(12.0).color(TEXT_3));
                            let n = self.project.tracks.iter().filter(|t| t.kind == TrackKind::Video).count();
                            ui.label(egui::RichText::new(n.to_string()).size(12.0).color(TEXT_2));
                            ui.end_row();
                            ui.label(egui::RichText::new("Audio tracks").size(12.0).color(TEXT_3));
                            let n = self.project.tracks.iter().filter(|t| t.kind == TrackKind::Audio).count();
                            ui.label(egui::RichText::new(n.to_string()).size(12.0).color(TEXT_2));
                            ui.end_row();
                            ui.label(egui::RichText::new("Media files").size(12.0).color(TEXT_3));
                            ui.label(egui::RichText::new(self.project.assets.len().to_string()).size(12.0).color(TEXT_2));
                            ui.end_row();
                        });
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("Select a clip to change its volume, trim it, split it, or delete it.")
                            .size(12.0)
                            .color(TEXT_3),
                    );
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Edge to edge. No login. No ads. No watermark.\nUp {:.0}s",
                            self.started.elapsed().as_secs()
                        ))
                        .size(10.5)
                        .color(TEXT_3),
                    );
                });
            });
    }

    // ------------------------------------------------------------------
    // UI: preview
    // ------------------------------------------------------------------

    fn preview_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG))
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                let painter = ui.painter().clone();
                theme::gradient_rect(
                    &painter,
                    area,
                    Color32::from_rgb(14, 14, 15),
                    Color32::from_rgb(6, 6, 7),
                    Rounding::ZERO,
                );

                let controls_h = 48.0;
                let usable_h = (area.height() - controls_h - 16.0).max(100.0);
                let usable_w = (area.width() - 48.0).max(100.0);
                let scale = (usable_w / 16.0).min(usable_h / 9.0);
                let cw = 16.0 * scale;
                let ch = 9.0 * scale;
                let canvas = Rect::from_center_size(
                    Pos2::new(area.center().x, area.top() + 8.0 + usable_h / 2.0),
                    Vec2::new(cw, ch),
                );

                // Render only when the preview frame changed.
                let frame_key = ((self.playhead * 15.0).floor().max(0.0) as u64, self.preview_rev);
                if frame_key != self.preview_key || self.preview_tex.is_none() {
                    let img = self.preview.render(&self.project, self.playhead, 640, 360);
                    let color = ColorImage::from_rgba_unmultiplied([640, 360], img.as_raw());
                    if let Some(tex) = &mut self.preview_tex {
                        tex.set(color, TextureOptions::LINEAR);
                    } else {
                        self.preview_tex = Some(ctx.load_texture("preview", color, TextureOptions::LINEAR));
                    }
                    self.preview_key = frame_key;
                }

                painter.rect_filled(canvas.expand(1.0), Rounding::same(4.0), Color32::from_rgb(1, 1, 1));
                if let Some(tex) = &self.preview_tex {
                    painter.image(
                        tex.id(),
                        canvas,
                        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                painter.rect_stroke(canvas.expand(1.0), Rounding::same(4.0), Stroke::new(1.0, Color32::from_rgb(38, 38, 39)));

                if self.project.assets.is_empty() {
                    painter.text(
                        canvas.center() + Vec2::new(0.0, -8.0),
                        Align2::CENTER_CENTER,
                        "Drop video or audio to start",
                        FontId::new(18.0, egui::FontFamily::Proportional),
                        TEXT_2,
                    );
                    painter.text(
                        canvas.center() + Vec2::new(0.0, 18.0),
                        Align2::CENTER_CENTER,
                        "Everything stays on this computer",
                        FontId::new(12.0, egui::FontFamily::Proportional),
                        TEXT_3,
                    );
                }

                // Playback controls, centered under the canvas.
                let cy = area.bottom() - 22.0;
                let time_rect = Rect::from_center_size(Pos2::new(area.center().x - 96.0, cy), Vec2::new(128.0, 30.0));
                painter.text(
                    time_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{} / {}", theme::format_time(self.playhead), theme::format_time(self.total_duration())),
                    FontId::new(12.0, egui::FontFamily::Monospace),
                    TEXT_2,
                );
                let play_rect = Rect::from_center_size(Pos2::new(area.center().x + 46.0, cy), Vec2::new(84.0, 32.0));
                let play_resp = ui.interact(play_rect, ui.id().with("play_btn"), Sense::click());
                let fill = if play_resp.is_pointer_button_down_on() {
                    Color32::from_rgb(205, 205, 205)
                } else if play_resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(230, 230, 230)
                };
                let p = ui.painter_at(play_rect);
                p.rect_filled(play_rect, Rounding::same(7.0), fill);
                if self.playing {
                    let c = play_rect.center();
                    p.rect_filled(Rect::from_min_size(Pos2::new(c.x - 7.0, c.y - 7.0), Vec2::new(4.5, 14.0)), Rounding::same(1.0), BLACK);
                    p.rect_filled(Rect::from_min_size(Pos2::new(c.x + 2.0, c.y - 7.0), Vec2::new(4.5, 14.0)), Rounding::same(1.0), BLACK);
                } else {
                    let c = play_rect.center();
                    p.add(egui::Shape::convex_polygon(
                        vec![Pos2::new(c.x - 5.0, c.y - 7.0), Pos2::new(c.x + 8.0, c.y), Pos2::new(c.x - 5.0, c.y + 7.0)],
                        BLACK,
                        Stroke::NONE,
                    ));
                }
                if play_resp.clicked() {
                    self.toggle_play(ctx);
                }

                let back_rect = Rect::from_center_size(Pos2::new(area.center().x + 112.0, cy), Vec2::new(28.0, 30.0));
                let back = ui.interact(back_rect, ui.id().with("frame_back"), Sense::click());
                ui.painter().text(back_rect.center(), Align2::CENTER_CENTER, "<", FontId::new(15.0, egui::FontFamily::Proportional), if back.hovered() { TEXT } else { TEXT_3 });
                if back.clicked() {
                    self.nudge_playhead(-1.0 / 30.0);
                }
                let fwd_rect = Rect::from_center_size(Pos2::new(area.center().x + 146.0, cy), Vec2::new(28.0, 30.0));
                let fwd = ui.interact(fwd_rect, ui.id().with("frame_fwd"), Sense::click());
                ui.painter().text(fwd_rect.center(), Align2::CENTER_CENTER, ">", FontId::new(15.0, egui::FontFamily::Proportional), if fwd.hovered() { TEXT } else { TEXT_3 });
                if fwd.clicked() {
                    self.nudge_playhead(1.0 / 30.0);
                }

                // Status line at the lower left of the preview panel.
                let status = if self.status.chars().count() > 86 { format!("{}...", self.status.chars().take(83).collect::<String>()) } else { self.status.clone() };
                painter.text(
                    Pos2::new(area.left() + 16.0, area.bottom() - 16.0),
                    Align2::LEFT_CENTER,
                    status,
                    FontId::new(11.0, egui::FontFamily::Proportional),
                    TEXT_3,
                );
            });
    }

    // ------------------------------------------------------------------
    // UI: timeline
    // ------------------------------------------------------------------

    fn timeline_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline_panel")
            .exact_height(344.0)
            .frame(
                Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(12.0, 8.0)),
            )
            .show(ctx, |ui| {
                // Toolbar
                ui.horizontal(|ui| {
                    if theme::ghost_button(ui, "Split", false).clicked() {
                        self.split_selected();
                    }
                    if theme::ghost_button(ui, "Delete", false).clicked() {
                        self.delete_selected();
                    }
                    ui.add_space(4.0);
                    if theme::ghost_button(ui, "+ Video track", false).clicked() {
                        self.pause();
                        self.push_undo();
                        self.project.add_track(TrackKind::Video);
                    }
                    if theme::ghost_button(ui, "+ Audio track", false).clicked() {
                        self.pause();
                        self.push_undo();
                        self.project.add_track(TrackKind::Audio);
                    }
                    ui.add_space(4.0);
                    if theme::ghost_button(ui, if self.snap { "Snap: On" } else { "Snap: Off" }, self.snap).clicked() {
                        self.snap = !self.snap;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::ghost_button(ui, "Fit", false).clicked() {
                            self.fit_timeline();
                        }
                        ui.add_space(2.0);
                        if theme::ghost_button(ui, "+", false).clicked() {
                            self.zoom = (self.zoom * 1.25).clamp(2.0, 120.0);
                        }
                        ui.label(egui::RichText::new(format!("{:.0} px/s", self.zoom)).size(11.0).color(TEXT_3));
                        if theme::ghost_button(ui, "-", false).clicked() {
                            self.zoom = (self.zoom / 1.25).clamp(2.0, 120.0);
                        }
                    });
                });
                ui.add_space(2.0);
                self.draw_timeline(ui);
            });
    }

    fn draw_timeline(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let height = avail.y.max(120.0);
        let (area, _response) = ui.allocate_exact_size(Vec2::new(avail.x, height), Sense::click_and_drag());
        let painter = ui.painter().clone();
        theme::gradient_rect(&painter, area, Color32::from_rgb(19, 19, 20), Color32::from_rgb(11, 11, 12), Rounding::same(8.0));

        let content_left = area.left() + HEADER_W;
        let content_right = area.right() - 2.0;
        let content = Rect::from_min_max(Pos2::new(content_left, area.top()), Pos2::new(content_right, area.bottom()));
        let content_w = content.width().max(10.0);
        self.last_timeline_width = content_w;

        let display = self.display_tracks();
        let tracks_view_h = (height - RULER_H - 10.0).max(40.0);
        let total_tracks_h = display.len() as f32 * (TRACK_H + TRACK_GAP) - TRACK_GAP;
        let max_scroll_y = (total_tracks_h - tracks_view_h + 12.0).max(0.0);
        let total = self.total_duration();
        let content_span = (total as f32 + 10.0) * self.zoom;
        let max_scroll_x = (content_span - content_w).max(0.0);

        // Mouse wheel: shift + wheel scrolls time, plain wheel scrolls tracks.
        if area.contains(ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-1.0, -1.0))) {
            let (delta, shift) = ui.input(|i| (i.raw_scroll_delta, i.modifiers.shift));
            if shift || delta.x.abs() > delta.y.abs() {
                self.scroll_x = (self.scroll_x - delta.x - if shift { delta.y } else { 0.0 }).clamp(0.0, max_scroll_x);
            } else if max_scroll_y > 0.0 {
                self.scroll_y = (self.scroll_y - delta.y).clamp(0.0, max_scroll_y);
            }
        }

        // Follow the playhead while playing or after a seek.
        let play_x = content_left + self.playhead as f32 * self.zoom - self.scroll_x;
        if (self.playing && (play_x > content_right - 24.0 || play_x < content_left + 24.0))
            || (play_x < content_left || play_x > content_right) && self.playing
        {
            self.scroll_x = (self.playhead as f32 * self.zoom - content_w * 0.3).clamp(0.0, max_scroll_x);
        }

        let tracks_top = area.top() + RULER_H + 4.0 - self.scroll_y;
        let content_painter = painter.with_clip_rect(content);
        let lane_painter = ui.painter_at(content);

        // Left header background and ruler background.
        painter.rect_filled(Rect::from_min_max(area.left_top(), Pos2::new(content_left, area.bottom())), Rounding::same(8.0), PANEL_2);
        lane_painter.rect_filled(Rect::from_min_max(Pos2::new(content_left, area.top()), Pos2::new(content_right, area.top() + RULER_H)), Rounding::ZERO, PANEL_2);
        lane_painter.line_segment([Pos2::new(content_left, area.top() + RULER_H), Pos2::new(content_right, area.top() + RULER_H)], Stroke::new(1.0, BORDER_SOFT));

        // Ruler ticks.
        let step = if self.zoom >= 48.0 {
            1.0
        } else if self.zoom >= 22.0 {
            2.0
        } else if self.zoom >= 9.0 {
            5.0
        } else if self.zoom >= 4.0 {
            10.0
        } else {
            30.0
        };
        let t0 = (self.scroll_x / self.zoom).max(0.0);
        let t1 = ((self.scroll_x + content_w) / self.zoom).max(t0 + 1.0);
        let first = (t0 / step).floor() * step;
        let mut t = first;
        while t <= t1 + step {
            let x = content_left + t as f32 * self.zoom - self.scroll_x;
            if x >= content_left - 1.0 && x <= content_right + 1.0 {
                lane_painter.line_segment([Pos2::new(x, area.top() + RULER_H - 7.0), Pos2::new(x, area.top() + RULER_H)], Stroke::new(1.0, Color32::from_rgb(82, 82, 84)));
                lane_painter.text(Pos2::new(x + 4.0, area.top() + 8.0), Align2::LEFT_TOP, theme::format_short(t as f64), FontId::new(10.0, egui::FontFamily::Proportional), TEXT_3);
            }
            t += step;
        }

        let mut hits: Vec<ClipHit> = Vec::new();
        let min_clip_width = 2.0f32;

        for (di, &ti) in display.iter().enumerate() {
            let y = tracks_top + di as f32 * (TRACK_H + TRACK_GAP);
            if y + TRACK_H < area.top() + RULER_H || y > area.bottom() + 4.0 {
                continue;
            }
            let kind = self.project.tracks[ti].kind;
            let name = self.project.tracks[ti].name.clone();

            // Track header.
            let header = Rect::from_min_size(Pos2::new(area.left() + 2.0, y), Vec2::new(HEADER_W - 8.0, TRACK_H));
            let hp = painter.with_clip_rect(Rect::from_min_max(Pos2::new(area.left(), area.top() + RULER_H), Pos2::new(content_left - 2.0, area.bottom())));
            hp.rect_filled(header, Rounding::same(6.0), if y + TRACK_H < area.top() + RULER_H { PANEL } else { Color32::from_rgb(25, 25, 26) });
            hp.rect_stroke(header, Rounding::same(6.0), Stroke::new(1.0, BORDER_SOFT));
            hp.text(Pos2::new(header.left() + 11.0, header.center().y - 7.0), Align2::LEFT_CENTER, &name, FontId::new(12.5, egui::FontFamily::Proportional), TEXT);
            hp.text(
                Pos2::new(header.left() + 11.0, header.center().y + 9.0),
                Align2::LEFT_CENTER,
                if kind == TrackKind::Video { "VIDEO" } else { "AUDIO" },
                FontId::new(9.0, egui::FontFamily::Proportional),
                TEXT_3,
            );

            // Lane.
            let lane = Rect::from_min_size(Pos2::new(content_left, y), Vec2::new(content_w, TRACK_H));
            lane_painter.rect_filled(lane, Rounding::same(6.0), Color32::from_rgb(21, 21, 22));
            lane_painter.rect_stroke(lane, Rounding::same(6.0), Stroke::new(1.0, BORDER_SOFT));

            // Clips.
            let clips = self.project.tracks[ti].clips.clone();
            for clip in &clips {
                let x0 = content_left + clip.start as f32 * self.zoom - self.scroll_x;
                let w = (clip.duration as f32 * self.zoom).max(min_clip_width);
                let x1 = x0 + w;
                if x1 < content_left || x0 > content_right - 4.0 {
                    continue;
                }
                let rect = Rect::from_min_max(Pos2::new(x0, y + 4.0), Pos2::new(x1, y + TRACK_H - 4.0));
                let selected = self.selected_clip == Some(clip.id);
                let top = if selected { Color32::from_rgb(85, 85, 87) } else { Color32::from_rgb(50, 50, 52) };
                let bottom = if selected { Color32::from_rgb(50, 50, 52) } else { Color32::from_rgb(33, 33, 35) };
                // Gradient fill.
                let mut mesh = egui::epaint::Mesh::default();
                mesh.colored_vertex(rect.left_top(), top);
                mesh.colored_vertex(rect.right_top(), top);
                mesh.colored_vertex(rect.right_bottom(), bottom);
                mesh.colored_vertex(rect.left_bottom(), bottom);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                content_painter.add(egui::Shape::mesh(mesh));
                let rounding = Rounding::same(4.0);
                content_painter.rect_stroke(rect, rounding, Stroke::new(if selected { 1.6 } else { 1.0 }, if selected { TEXT } else { Color32::from_rgb(78, 78, 80) }));

                let clip_painter = content_painter.with_clip_rect(rect.intersect(content).shrink(1.0));
                if kind == TrackKind::Audio {
                    // A simple waveform mark, drawn from the clip id so it stays calm.
                    let mid = rect.center().y + 7.0;
                    let mut bx = rect.left() + 7.0;
                    let mut k = 0u32;
                    while bx < rect.right() - 6.0 {
                        let h = 2.0 + (((clip.id as u32).wrapping_mul(31).wrapping_add(k.wrapping_mul(17))) % 9) as f32;
                        clip_painter.line_segment([Pos2::new(bx, mid - h), Pos2::new(bx, mid + h)], Stroke::new(1.0, Color32::from_rgb(96, 96, 98)));
                        bx += 4.0;
                        k += 1;
                    }
                }
                let asset_name = self.project.asset(clip.asset_id).map(|a| a.name.clone()).unwrap_or_else(|| "Clip".into());
                if w > 58.0 {
                    clip_painter.text(
                        Pos2::new(rect.left() + 8.0, rect.top() + 9.0),
                        Align2::LEFT_TOP,
                        truncate_name(&asset_name, ((w - 16.0) / 6.7).max(3.0) as usize),
                        FontId::new(11.5, egui::FontFamily::Proportional),
                        TEXT,
                    );
                    clip_painter.text(
                        Pos2::new(rect.left() + 8.0, rect.bottom() - 7.0),
                        Align2::LEFT_BOTTOM,
                        format!("{:.1}s", clip.duration),
                        FontId::new(9.5, egui::FontFamily::Proportional),
                        TEXT_3,
                    );
                }
                hits.push(ClipHit { clip_id: clip.id, track: ti, rect });
            }
        }

        // Empty state hint.
        if self.project.tracks.iter().all(|t| t.clips.is_empty()) {
            lane_painter.text(
                Pos2::new(content_left + 18.0, tracks_top + TRACK_H * 1.5),
                Align2::LEFT_CENTER,
                "Your timeline",
                FontId::new(16.0, egui::FontFamily::Proportional),
                TEXT_2,
            );
            lane_painter.text(
                Pos2::new(content_left + 18.0, tracks_top + TRACK_H * 1.5 + 22.0),
                Align2::LEFT_CENTER,
                "Imported files appear here. Drag clips to move them. Drag edges to trim.",
                FontId::new(11.5, egui::FontFamily::Proportional),
                TEXT_3,
            );
        }

        // Playhead.
        let px = content_left + self.playhead as f32 * self.zoom - self.scroll_x;
        if px >= content_left - 0.5 && px <= content_right + 0.5 {
            content_painter.line_segment(
                [Pos2::new(px, area.top() + 4.0), Pos2::new(px, area.bottom() - 2.0)],
                Stroke::new(1.5, TEXT),
            );
            content_painter.circle_filled(Pos2::new(px, area.top() + RULER_H - 5.0), 3.5, TEXT);
        }

        // --- Input handling ---
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let down = ui.input(|i| i.pointer.primary_down());

        if pressed {
            if let Some(pos) = pointer {
                if area.contains(pos) {
                    if let Some(hit) = hits.iter().rev().find(|h| h.rect.contains(pos)) {
                        self.pause();
                        self.selected_clip = Some(hit.clip_id);
                        self.selected_track = Some(hit.track);
                        if let Some(clip) = self.project.clip(hit.clip_id).cloned() {
                            let local_x = pos.x - hit.rect.left();
                            let mode = if local_x <= EDGE && hit.rect.width() > EDGE * 2.5 {
                                DragMode::TrimLeft
                            } else if hit.rect.right() - pos.x <= EDGE && hit.rect.width() > EDGE * 2.5 {
                                DragMode::TrimRight
                            } else {
                                DragMode::Move
                            };
                            self.push_undo();
                            self.drag = Some(DragState {
                                clip_id: hit.clip_id,
                                mode,
                                press_x: pos.x,
                                press_y: pos.y,
                                origin_start: clip.start,
                                origin_in: clip.in_point,
                                origin_dur: clip.duration,
                                origin_track: hit.track,
                            });
                        }
                    } else if pos.x >= content_left && pos.y <= area.top() + RULER_H + 2.0 {
                        self.pause();
                        let t = ((pos.x - content_left + self.scroll_x) / self.zoom) as f64;
                        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
                        self.drag = None;
                    } else if pos.x >= content_left && pos.y > area.top() + RULER_H {
                        self.selected_clip = None;
                        self.selected_track = None;
                    }
                }
            }
        }

        if let Some(drag) = self.drag.clone() {
            if !ui.input(|i| i.pointer.primary_down()) {
                self.drag = None;
            } else if let Some(pos) = pointer {
                self.apply_drag(&drag, pos, &display, tracks_top, content_left);
                ctx_cursor(ui, drag.mode);
            }
        }
    }

    // ------------------------------------------------------------------
    // UI: Performance and Export windows
    // ------------------------------------------------------------------

    fn performance_window(&mut self, ctx: &egui::Context) {
        if !self.show_perf {
            return;
        }
        let mut open = self.show_perf;
        egui::Window::new("Performance")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(312.0)
            .anchor(Align2::RIGHT_TOP, [-266.0, 62.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("LOCAL ONLY. NO TELEMETRY.").size(10.0).color(TEXT_3));
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("{:.1} MB", self.mem_now as f64 / 1048576.0))
                        .size(34.0)
                        .color(TEXT),
                );
                ui.label(egui::RichText::new("Current memory for this app").size(11.5).color(TEXT_2));
                ui.add_space(8.0);

                // 100 MB bar.
                let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                ui.painter().rect_filled(bar, Rounding::same(4.0), RAISED);
                let frac = ((self.mem_now as f64 / 1048576.0) / MEM_TARGET_MB).clamp(0.0, 1.0) as f32;
                if frac > 0.0 {
                    let fill = Rect::from_min_size(bar.left_top(), Vec2::new((bar.width() * frac).max(2.0), bar.height()));
                    ui.painter().rect_filled(fill, Rounding::same(4.0), TEXT);
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Peak {:.1} MB", self.mem_peak as f64 / 1048576.0)).size(11.5).color(TEXT_2));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let under = (self.mem_now as f64 / 1048576.0) < MEM_TARGET_MB;
                        ui.label(egui::RichText::new(if under { "Under 100 MB" } else { "Over 100 MB" }).size(11.5).color(if under { TEXT_2 } else { TEXT }));
                    });
                });
                ui.add_space(8.0);
                theme::divider(ui);
                ui.add_space(6.0);
                theme::section_label(ui, "Memory stress test");
                ui.label(
                    egui::RichText::new("Runs 90 composited frames of three 720p layers. It does not touch your project.")
                        .size(11.5)
                        .color(TEXT_3),
                );
                ui.add_space(4.0);
                if let Some(test) = &self.mem_test {
                    let done = test.total - test.remaining;
                    let frac = done as f32 / test.total as f32;
                    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                    ui.painter().rect_filled(bar, Rounding::same(3.0), RAISED);
                    let fill = Rect::from_min_size(bar.left_top(), Vec2::new((bar.width() * frac).max(2.0), bar.height()));
                    ui.painter().rect_filled(fill, Rounding::same(3.0), TEXT);
                    ui.label(egui::RichText::new(format!("Running... {} / {}", done, test.total)).size(11.5).color(TEXT_2));
                } else if theme::primary_button(ui, "Run memory test").clicked() {
                    self.start_mem_test();
                }
                if let Some(report) = &self.mem_report {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(report).size(11.5).color(TEXT_2));
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("The 100 MB goal is for editing and preview. Export and this stress test can go above it.")
                        .size(10.5)
                        .color(TEXT_3),
                );
            });
        self.show_perf = open;
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        if !self.show_export {
            return;
        }
        let mut open = self.show_export;
        egui::Window::new("Export")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if let Some(exp) = &self.exporting {
                    ui.label(egui::RichText::new("Exporting MP4").size(15.0).strong().color(TEXT));
                    ui.add_space(6.0);
                    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                    ui.painter().rect_filled(bar, Rounding::same(4.0), RAISED);
                    let fill = Rect::from_min_size(bar.left_top(), Vec2::new((bar.width() * exp.progress).max(2.0), bar.height()));
                    ui.painter().rect_filled(fill, Rounding::same(4.0), TEXT);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{:.0}%", exp.progress * 100.0)).size(12.0).color(TEXT));
                        ui.label(egui::RichText::new(truncate_name(&exp.path.to_string_lossy(), 38)).size(11.0).color(TEXT_3));
                    });
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("DogCut is writing the MP4. You can keep this window open.").size(11.5).color(TEXT_3));
                } else if let Some(result) = &self.export_result {
                    match result {
                        Ok(path) => {
                            ui.label(egui::RichText::new("Export finished").size(16.0).strong().color(TEXT));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("No watermark. No account. The file is ready.").size(12.0).color(TEXT_2));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(path.to_string_lossy()).size(11.5).color(TEXT_3));
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if theme::primary_button(ui, "Export another").clicked() {
                                    self.export_result = None;
                                }
                                if theme::ghost_button(ui, "Close", false).clicked() {
                                    self.export_result = None;
                                    self.show_export = false;
                                }
                            });
                        }
                        Err(e) => {
                            ui.label(egui::RichText::new("Export failed").size(16.0).strong().color(TEXT));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(e).size(12.0).color(TEXT_2));
                            ui.add_space(10.0);
                            if theme::ghost_button(ui, "Back", false).clicked() {
                                self.export_result = None;
                            }
                        }
                    }
                } else {
                    ui.label(egui::RichText::new("Export MP4").size(16.0).strong().color(TEXT));
                    ui.label(egui::RichText::new("H.264 video and AAC audio. Free at every size.").size(12.0).color(TEXT_2));
                    ui.add_space(8.0);
                    theme::section_label(ui, "Resolution");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.export_size, 0, "720p  (1280 x 720)");
                        ui.selectable_value(&mut self.export_size, 1, "1080p  (1920 x 1080)");
                    });
                    ui.add_space(4.0);
                    theme::section_label(ui, "Frame rate");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.export_fps, 30, "30 fps");
                        ui.selectable_value(&mut self.export_fps, 60, "60 fps");
                    });
                    ui.add_space(8.0);
                    theme::divider(ui);
                    ui.add_space(6.0);
                    let total = self.total_duration();
                    ui.label(egui::RichText::new(format!("Length: {}", theme::format_time(total))).size(12.0).color(TEXT_2));
                    ui.label(egui::RichText::new("No watermark is added. Export can use more than 100 MB of RAM.").size(11.0).color(TEXT_3));
                    ui.add_space(10.0);
                    let can_export = total > 0.05 && self.exporting.is_none();
                    ui.add_enabled_ui(can_export, |ui| {
                        if theme::primary_button(ui, "Choose file and export").clicked() {
                            let opts = if self.export_size == 0 {
                                ExportOptions { width: 1280, height: 720, fps: self.export_fps, crf: 20 }
                            } else {
                                ExportOptions { width: 1920, height: 1080, fps: self.export_fps, crf: 20 }
                            };
                            let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
                            let default_name = format!("{base}_{}p.mp4", if self.export_size == 0 { "720" } else { "1080" });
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
                    });
                    if !can_export {
                        ui.label(egui::RichText::new("Add a clip to the timeline first.").size(11.5).color(TEXT_3));
                    }
                }
            });
        self.show_export = open;
    }

    fn drop_overlay(&mut self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop_overlay")));
        let screen = ctx.screen_rect();
        painter.rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(170));
        let card = Rect::from_center_size(screen.center(), Vec2::new(420.0, 130.0));
        painter.rect_filled(card, Rounding::same(12.0), Color32::from_rgb(22, 22, 23));
        painter.rect_stroke(card, Rounding::same(12.0), Stroke::new(1.5, Color32::from_rgb(150, 150, 150)));
        painter.text(card.center() + Vec2::new(0.0, -12.0), Align2::CENTER_CENTER, "Drop to import", FontId::new(22.0, egui::FontFamily::Proportional), TEXT);
        painter.text(card.center() + Vec2::new(0.0, 18.0), Align2::CENTER_CENTER, "Video or audio files", FontId::new(12.5, egui::FontFamily::Proportional), TEXT_2);
    }
}

fn ctx_cursor(ui: &egui::Ui, mode: DragMode) {
    match mode {
        DragMode::Move => ui.ctx().set_cursor_icon(CursorIcon::Grabbing),
        DragMode::TrimLeft | DragMode::TrimRight => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
    }
}

fn truncate_name(name: &str, max_chars: usize) -> String {
    let count = name.chars().count();
    if count <= max_chars {
        name.to_string()
    } else {
        let keep = max_chars.saturating_sub(1);
        let mut s: String = name.chars().take(keep).collect();
        s.push('…');
        s
    }
}

impl eframe::App for DogCutApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_imports();
        self.poll_export();
        self.update_playback(ctx);
        self.sample_memory();
        self.run_mem_test_step(ctx);
        self.handle_dropped(ctx);
        self.handle_shortcuts(ctx);
        self.validate_selection();

        self.top_bar(ctx);
        self.timeline_panel(ctx);
        self.media_panel(ctx);
        self.inspector(ctx);
        self.preview_panel(ctx);
        self.performance_window(ctx);
        self.export_window(ctx);
        self.drop_overlay(ctx);

        if self.playing || self.export_rx.is_some() || self.mem_test.is_some() || self.pending_imports > 0 {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }
}

// Small helper module path for the memory test's image types.
use image;
