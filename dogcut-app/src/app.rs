use crate::audio::AudioEngine;
use crate::icons::{draw_icon, Icon};
use crate::theme::{self, *};
use dogcut_core::audio::{detect_beats, find_sound_segments, AudioBank, PcmWav, TimelineAudio};
use dogcut_core::export::{export_audio_mp3, export_gif, export_video, ExportOptions, HwEncoder};
use dogcut_core::library::{self, ProjectCard};
use dogcut_core::media::{
    default_cache_dir, default_projects_dir, is_image_path, prepare_asset, proxy_audio_path, proxy_video_path, MediaTools,
};
use dogcut_core::model::{Asset, Clip, KeyMode, Overlay, OverlayKind, Project, StickerShape, TrackKind, WatermarkMode};
use dogcut_core::preview::{synthetic_frame, Mjpeg, PreviewEngine};
use dogcut_core::selftest::process_memory_bytes;
use eframe::egui::{
    self, Color32, ColorImage, FontId, Frame, Margin, Pos2, Rect, Rounding, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
#[cfg(not(windows))]
use crate::rfd;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(crate) const HEADER_W: f32 = 112.0;
pub(crate) const RULER_H: f32 = 24.0;
pub(crate) const TRACK_H: f32 = 48.0;
pub(crate) const TRACK_GAP: f32 = 6.0;
pub(crate) const EDGE: f32 = 8.0;
pub(crate) const MEM_TARGET_MB: f64 = 100.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Home,
    NewVideo,
    Editor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolTab {
    Media,
    Audio,
    Text,
    Stickers,
    Effects,
    GreenScreen,
    ColorKey,
    BgRemove,
    Watermark,
    Silence,
    Transitions,
    Captions,
    Filters,
    Layout,
}

pub(crate) const TOOL_TABS: [ToolTab; 14] = [
    ToolTab::Media,
    ToolTab::Audio,
    ToolTab::Text,
    ToolTab::Stickers,
    ToolTab::Layout,
    ToolTab::Effects,
    ToolTab::Transitions,
    ToolTab::Captions,
    ToolTab::Filters,
    ToolTab::GreenScreen,
    ToolTab::ColorKey,
    ToolTab::BgRemove,
    ToolTab::Watermark,
    ToolTab::Silence,
];

impl ToolTab {
    pub fn label(self) -> &'static str {
        match self {
            ToolTab::Media => "Media",
            ToolTab::Audio => "Audio",
            ToolTab::Text => "Text",
            ToolTab::Stickers => "Stickers",
            ToolTab::Effects => "Effects",
            ToolTab::GreenScreen => "Green",
            ToolTab::ColorKey => "Colour",
            ToolTab::BgRemove => "BG",
            ToolTab::Watermark => "Watermark",
            ToolTab::Silence => "Silence",
            ToolTab::Transitions => "Transitions",
            ToolTab::Captions => "Captions",
            ToolTab::Filters => "Filters",
            ToolTab::Layout => "Layout",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ToolTab::GreenScreen => "Green Screen Remover",
            ToolTab::ColorKey => "Colour Remover",
            ToolTab::BgRemove => "Background Remover",
            ToolTab::Watermark => "Watermark Remover",
            ToolTab::Silence => "Remove Silent Parts",
            ToolTab::Layout => "Split Screen Layouts",
            _ => self.label(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectorTab {
    Video,
    Audio,
    Speed,
    Animation,
    Adjust,
    Keyframe,
    Ai,
    Text,
    Tracking,
    Tts,
    Avatar,
}

impl InspectorTab {
    pub(crate) fn label(self) -> &'static str {
        match self {
            InspectorTab::Video => "Video",
            InspectorTab::Audio => "Audio",
            InspectorTab::Speed => "Speed",
            InspectorTab::Animation => "Animation",
            InspectorTab::Adjust => "Adjust",
            InspectorTab::Keyframe => "Keyframe",
            InspectorTab::Ai => "AI",
            InspectorTab::Text => "Text",
            InspectorTab::Tracking => "Tracking",
            InspectorTab::Tts => "Text to speech",
            InspectorTab::Avatar => "AI avatar",
        }
    }
}

pub(crate) struct ImportResult {
    pub result: Result<Asset, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DragMode {
    Move,
    TrimLeft,
    TrimRight,
    FadeIn,
    FadeOut,
    Keyframe,
}

#[derive(Clone)]
pub(crate) struct DragState {
    pub clip_id: u64,
    pub mode: DragMode,
    pub press_x: f32,
    pub origin_start: f64,
    pub origin_in: f64,
    pub origin_dur: f64,
    pub speed: f64,
    /// Fade value when a fade handle drag started.
    pub fade_origin: f32,
    /// Keyframe being dragged on the timeline.
    pub kf_index: usize,
    pub kf_origin: f64,
    pub before: Project,
}

pub(crate) struct ClipHit {
    pub clip_id: u64,
    pub track: usize,
    pub rect: Rect,
}

/// Media asset being dragged from the left panel to the timeline.
#[derive(Clone)]
pub(crate) struct AssetDrag {
    pub asset_id: u64,
    pub pos: Pos2,
}

/// Overlay (text, caption or sticker) block drag on the timeline.
#[derive(Clone)]
pub(crate) struct OverlayDrag {
    pub id: u64,
    pub mode: DragMode,
    pub press_x: f32,
    pub origin_start: f64,
    pub origin_dur: f64,
    pub before: Project,
}

/// Text or sticker being dragged on the preview canvas.
#[derive(Clone)]
pub(crate) struct CanvasOverlayDrag {
    pub id: u64,
    pub start_pos: Pos2,
    pub canvas: Rect,
    pub origin_x: f32,
    pub origin_y: f32,
    pub before: Project,
}

/// 0.4.11 drag on the preview for the selected clip: move, scale or rotate.
#[derive(Clone)]
pub(crate) struct ClipDragState {
    pub clip_id: u64,
    /// 1 move, 2 scale (corner), 3 rotate (top handle).
    pub mode: u8,
    pub press: Pos2,
    pub canvas: Rect,
    pub center: Pos2,
    pub origin_x: f32,
    pub origin_y: f32,
    pub origin_scale: f32,
    pub origin_rot: f32,
    pub before: Project,
    pub moved: bool,
}

pub(crate) struct PreviewJob {
    pub seq: u64,
    pub key: (u64, u64),
    pub project: Project,
    pub time: f64,
    pub pick: bool,
    /// 0.4.13 preview size and quality: 0 Full, 1 Half, 2 Quarter.
    pub width: u32,
    pub height: u32,
    pub quality: u8,
}

pub(crate) struct PreviewDone {
    pub seq: u64,
    pub key: (u64, u64),
    pub image: image::RgbaImage,
    pub pick_frame: Option<image::RgbaImage>,
}

/// Preview frames are composed on a worker thread so the UI never waits for a
/// decode, a keyer pass or a resize.
pub(crate) struct PreviewWorker {
    pub tx: Sender<PreviewJob>,
    pub rx: Receiver<PreviewDone>,
    pub next_seq: u64,
    pub pending_key: Option<(u64, u64)>,
    pub pending_seq: u64,
}

pub(crate) struct ThumbDone {
    pub asset_id: u64,
    pub frames: Vec<image::RgbaImage>,
}

pub(crate) enum ExportMsg {
    Progress(f32, String),
    Done(Result<PathBuf, String>),
}

pub(crate) struct ExportState {
    pub progress: f32,
    pub label: String,
    pub path: PathBuf,
}

pub(crate) struct MemTest {
    pub frames: Vec<image::RgbaImage>,
    pub canvas: image::RgbaImage,
    pub remaining: u32,
    pub total: u32,
    pub peak: u64,
    pub start: u64,
}

/// Small frame picker window for a project card cover.
pub(crate) struct CoverPicker {
    pub path: PathBuf,
    pub project: Project,
    pub duration: f64,
    pub time: f64,
    pub tex: Option<TextureHandle>,
    pub tex_time: Option<f64>,
}

#[derive(Clone)]
pub(crate) struct VideoFile {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

pub struct DogCutApp {
    pub(crate) screen: Screen,
    pub(crate) project: Project,
    pub(crate) tools: MediaTools,
    pub(crate) cache_dir: PathBuf,
    pub(crate) projects_dir: PathBuf,
    pub(crate) preview_worker: PreviewWorker,
    pub(crate) thumb_tx: Sender<ThumbDone>,
    pub(crate) thumb_rx: Receiver<ThumbDone>,
    pub(crate) thumb_pending: HashSet<u64>,
    pub(crate) bank: AudioBank,
    pub(crate) audio: AudioEngine,
    pub(crate) project_path: Option<PathBuf>,
    pub(crate) dirty: bool,
    pub(crate) selected_clip: Option<u64>,
    pub(crate) selected_track: Option<usize>,
    pub(crate) playhead: f64,
    pub(crate) playing: bool,
    pub(crate) play_from: f64,
    pub(crate) play_started: Instant,
    pub(crate) zoom: f32,
    pub(crate) scroll_x: f32,
    pub(crate) scroll_y: f32,
    pub(crate) snap: bool,
    pub(crate) undo: Vec<Project>,
    pub(crate) redo: Vec<Project>,
    pub(crate) status: String,
    pub(crate) import_tx: Sender<ImportResult>,
    pub(crate) import_rx: Receiver<ImportResult>,
    pub(crate) pending_imports: usize,
    pub(crate) preview_tex: Option<TextureHandle>,
    pub(crate) preview_key: (u64, u64),
    pub(crate) preview_rev: u64,
    pub(crate) thumbs: HashMap<u64, Vec<TextureHandle>>,
    /// 0.4.15 timeline waveform peaks per asset, 0..1 per bucket.
    pub(crate) waveforms: HashMap<u64, Vec<f32>>,
    /// 0.4.15 full screen preview mode.
    pub(crate) theater_mode: bool,
    /// 0.4.16 home project search and sort order (0 newest, 1 name, 2 longest).
    pub(crate) home_search: String,
    pub(crate) home_sort: u8,
    /// 0.4.18 effects panel name search.
    pub(crate) effect_search: String,
    /// 0.4.18 right-click menu on empty timeline space.
    pub(crate) tl_empty_menu: Option<Pos2>,
    pub(crate) logo_tex: Option<TextureHandle>,
    pub(crate) drag: Option<DragState>,
    pub(crate) drag_changed: bool,
    pub(crate) scrub: bool,
    pub(crate) last_timeline_width: f32,
    pub(crate) show_export: bool,
    pub(crate) show_mixer: bool,
    pub(crate) show_settings: bool,
    pub(crate) selected_clips: Vec<u64>,
    pub(crate) marquee: Option<(Pos2, Pos2)>,
    pub(crate) multi_clipboard: Vec<Clip>,
    pub(crate) export_speed: u8,
    pub(crate) hw_encoder: Option<HwEncoder>,
    pub(crate) hw_probe_rx: Option<mpsc::Receiver<Vec<HwEncoder>>>,
    pub(crate) export_rx: Option<Receiver<ExportMsg>>,
    pub(crate) exporting: Option<ExportState>,
    pub(crate) export_result: Option<Result<PathBuf, String>>,
    /// 0.4.12 batch export ranges and media/template helpers.
    pub(crate) export_ranges: Vec<(f64, f64)>,
    pub(crate) media_search: String,
    pub(crate) media_sort: u8,
    pub(crate) media_fav_only: bool,
    pub(crate) snap_beats: bool,
    pub(crate) import_library_only: bool,
    pub(crate) templates: Vec<ProjectCard>,
    /// 0.4.13 preview quality, version history and curve editor state.
    pub(crate) preview_quality: u8,
    pub(crate) quality_menu_pos: Option<Pos2>,
    pub(crate) quality_menu_fresh: bool,
    pub(crate) show_versions: bool,
    pub(crate) versions: Vec<library::VersionEntry>,
    pub(crate) version_confirm: Option<PathBuf>,
    pub(crate) curve_channel: u8,
    pub(crate) curve_drag: Option<(u8, usize)>,
    pub(crate) show_perf: bool,
    pub(crate) mem_now: u64,
    pub(crate) mem_peak: u64,
    pub(crate) mem_last: Instant,
    pub(crate) mem_test: Option<MemTest>,
    pub(crate) mem_report: Option<String>,
    pub(crate) active_tab: ToolTab,
    pub(crate) inspector_tab: InspectorTab,
    pub(crate) renaming: bool,
    pub(crate) name_buf: String,
    pub(crate) preview_zoom: f32,
    pub(crate) projects: Vec<ProjectCard>,
    pub(crate) video_files: Vec<VideoFile>,
    pub(crate) selected_video: Option<usize>,
    pub(crate) action_times: Vec<(String, f64)>,
    pub(crate) menu_open: bool,
    pub(crate) fit_pending: bool,
    pub(crate) pick_color_mode: bool,
    /// 0.4.6 crop box editor on the preview.
    pub(crate) crop_mode: bool,
    pub(crate) crop_before: Option<Project>,
    pub(crate) crop_corner: Option<u8>,
    /// 0.4.7 mask drag on the preview: 0 move, 1..4 corner resize.
    pub(crate) mask_drag: Option<u8>,
    pub(crate) mask_grab: (f32, f32),
    /// Shortcut help panel.
    pub(crate) help_open: bool,
    /// Unsaved recovery snapshot found at start, offered on the home screen.
    pub(crate) recovery: Option<Project>,
    pub(crate) last_recovery: Instant,
    pub(crate) box_draw_mode: bool,
    pub(crate) box_drag_start: Option<(f32, f32)>,
    pub(crate) box_before: Option<Project>,
    pub(crate) preview_frame: Option<image::RgbaImage>,
    pub(crate) silence_threshold_db: f32,
    // 0.3.0: project cards, cover picker, context menu and dialogs.
    pub(crate) home_selected: Option<PathBuf>,
    pub(crate) home_menu: Option<(PathBuf, Pos2)>,
    pub(crate) home_rename: Option<(PathBuf, String)>,
    pub(crate) home_delete: Option<PathBuf>,
    pub(crate) cover_picker: Option<CoverPicker>,
    pub(crate) card_tex: HashMap<String, TextureHandle>,
    // 0.3.0: right sidebar state and layout check.
    pub(crate) tool_panel_visible: bool,
    pub(crate) inspector_rect: Rect,
    pub(crate) inspector_content_right: f32,
    pub(crate) text_subtab: u8,
    pub(crate) transform_open: bool,
    pub(crate) font_picker_open: bool,
    pub(crate) uniform_scale: bool,
    pub(crate) font_list: Option<Vec<(String, String)>>,
    pub(crate) fonts_def: Option<egui::FontDefinitions>,
    /// 0.3.1 animation panel: active sub-tab (0 In, 1 Out, 2 Loop, 3 Mix).
    pub(crate) anim_sub: u8,
    /// 0.3.2 Video tab sub-panel: 0 Basic, 1 Remove BG, 2 Mask, 3 Retouch.
    pub(crate) video_sub: u8,
    /// Cached preview textures for the animation tiles.
    pub(crate) anim_tex: std::collections::HashMap<String, egui::TextureHandle>,
    // 0.3.0: offline text to speech.
    pub(crate) tts_voices: Option<Vec<crate::tts::Voice>>,
    pub(crate) tts_voice: usize,
    pub(crate) tts_rate: i32,
    pub(crate) tts_rx: Option<Receiver<Result<PathBuf, String>>>,
    pub(crate) tts_busy: bool,
    pub(crate) tts_msg: String,
    pub(crate) tts_place_at: Option<f64>,
    pub(crate) tts_wav_counter: u32,
    // Timeline geometry from the last frame, used for media drag and drop.
    pub(crate) tl_content: Rect,
    pub(crate) tl_tracks_top: f32,
    pub(crate) tl_display: Vec<usize>,
    pub(crate) asset_drag: Option<AssetDrag>,
    // Overlay editing: timeline blocks and canvas dragging.
    pub(crate) selected_overlay: Option<u64>,
    pub(crate) overlay_drag: Option<OverlayDrag>,
    pub(crate) canvas_overlay_drag: Option<CanvasOverlayDrag>,
    pub(crate) clip_drag: Option<ClipDragState>,
    pub(crate) kf_menu: Option<(u64, usize, Pos2)>,
    pub(crate) overlay_hits: Vec<(u64, Rect)>,
    // 0.3.3 content panels.
    pub(crate) sticker_search: String,
    pub(crate) sticker_cat: usize,
    pub(crate) sticker_tint: [u8; 3],
    pub(crate) sticker_tint_amt: f32,
    pub(crate) effect_cat: usize,
    pub(crate) transition_cat: usize,
    /// 0.4.21 transition name filter in the Transitions panel.
    pub(crate) transition_search: String,
    /// 0.4.22 look name filter in the Filters panel.
    pub(crate) filter_search: String,
    /// 0.4.23 style name filter for the 36 text style presets.
    pub(crate) style_search: String,
    pub(crate) filter_cat: usize,
    pub(crate) selected_join: Option<u64>,
    pub(crate) caption_input: String,
    pub(crate) content_tex: HashMap<String, TextureHandle>,
    // 0.4.0: full app themes (Black, White, Light Azure, Light Rose).
    pub(crate) theme_kind: ThemeKind,
    pub(crate) theme_menu_open: bool,
    pub(crate) theme_menu_pos: Option<Pos2>,
    pub(crate) aspect_menu_pos: Option<Pos2>,
    pub(crate) aspect_menu_fresh: bool,
    // Timeline clip menu and clipboard.
    pub(crate) clip_menu: Option<(u64, Pos2)>,
    pub(crate) clip_clipboard: Option<Clip>,
    pub(crate) overlay_clipboard: Option<Overlay>,
    pub(crate) overlay_menu: Option<(u64, Pos2)>,
    // 0.4.8: transition drag from the panel to a timeline join.
    pub(crate) trans_drag: Option<(u16, Pos2)>,
    pub(crate) join_drop_rects: Vec<(u64, Rect)>,
    // 0.4.8: clip settings clipboard and saved text styles.
    pub(crate) settings_clipboard: Option<Clip>,
    pub(crate) my_text_presets: Vec<Overlay>,
    // 0.4.9: voiceover recorder, export range and PNG/MP3 export.
    pub(crate) voice_rec: Option<crate::voice::Recorder>,
    pub(crate) voice_counter: u32,
    pub(crate) voice_level: f32,
    pub(crate) export_range_on: bool,
    pub(crate) export_in: Option<f64>,
    pub(crate) export_out: Option<f64>,
    pub(crate) audio_export: bool,
    /// 0.4.16 true while a GIF export runs.
    pub(crate) gif_export: bool,
    /// 0.4.14 export presets, bitrate/CRF, encoder list and custom presets.
    pub(crate) export_preset: u8,
    pub(crate) export_w: u32,
    pub(crate) export_h: u32,
    pub(crate) export_fps_val: u32,
    pub(crate) export_crf: u8,
    pub(crate) export_bitrate: f32,
    pub(crate) export_encoder: HwEncoder,
    pub(crate) hw_supported: Vec<HwEncoder>,
    pub(crate) export_presets: Vec<dogcut_core::export::ExportPreset>,
    pub(crate) preset_name_buf: String,
    pub(crate) preset_sel: Option<usize>,
    /// 0.4.14 missing media relink, clip rename/label and Auto enhance undo.
    pub(crate) show_relink: bool,
    pub(crate) relink_list: Vec<u64>,
    pub(crate) relink_note: String,
    pub(crate) track_resize: Option<(usize, f32, f32)>,
    pub(crate) renaming_clip: Option<u64>,
    pub(crate) clip_name_buf: String,
    pub(crate) auto_undo: Option<AutoUndo>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AutoUndo {
    pub clip_id: u64,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub adjust_temp: f32,
    pub adjust_sharpen: f32,
    pub volume: f32,
    pub normalize: bool,
}

impl DogCutApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        Self::new_headless(&cc.egui_ctx)
    }

    pub fn new_headless(ctx: &egui::Context) -> Self {
        let tools = MediaTools::discover();
        let cache_dir = default_cache_dir();
        let projects_dir = default_projects_dir();
        Self::build(ctx, tools, cache_dir, projects_dir)
    }

    fn build(
        ctx: &egui::Context,
        tools: MediaTools,
        cache_dir: PathBuf,
        projects_dir: PathBuf,
    ) -> Self {
        let (import_tx, import_rx) = mpsc::channel();
        let (thumb_tx, thumb_rx) = mpsc::channel();
        let preview_worker = if cfg!(test) {
            // Unit tests do not need a background render thread.
            let (tx, _job_rx) = mpsc::channel();
            let (done_tx, rx) = mpsc::channel();
            drop(done_tx);
            PreviewWorker { tx, rx, next_seq: 1, pending_key: None, pending_seq: 0 }
        } else {
            Self::spawn_preview_worker(cache_dir.clone())
        };
        let (mem_now, mem_peak) = process_memory_bytes();
        let mut status = String::new();
        if !tools.available() {
            status = "ffmpeg was not found. Keep ffmpeg.exe and ffprobe.exe next to DogCut.exe.".into();
        }
        let saved_theme = std::fs::read_to_string(cache_dir.join("theme.txt"))
            .ok()
            .and_then(|t| t.trim().parse::<u8>().ok())
            .map(ThemeKind::from_id)
            .unwrap_or(ThemeKind::Black);
        theme::apply(ctx, saved_theme);
        let recovery = Project::load(&cache_dir.join("recovery.dogcut")).ok().filter(|p| {
            !p.tracks.iter().all(|t| t.clips.is_empty()) || !p.overlays.is_empty() || !p.assets.is_empty()
        });
        let mut app = Self {
            screen: Screen::Home,
            project: Project::new(),
            preview_worker,
            thumb_tx,
            thumb_rx,
            thumb_pending: HashSet::new(),
            tools,
            cache_dir,
            projects_dir,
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
            zoom: 12.0,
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
            thumbs: HashMap::new(),
            waveforms: HashMap::new(),
            theater_mode: false,
            home_search: String::new(),
            home_sort: 0,
            effect_search: String::new(),
            tl_empty_menu: None,
            logo_tex: None,
            drag: None,
            drag_changed: false,
            scrub: false,
            last_timeline_width: 800.0,
            show_export: false,
            export_speed: 1,
            hw_encoder: None,
            hw_probe_rx: None,
            export_rx: None,
            exporting: None,
            export_result: None,
            export_ranges: Vec::new(),
            media_search: String::new(),
            media_sort: 0,
            media_fav_only: false,
            snap_beats: false,
            import_library_only: false,
            templates: Vec::new(),
            preview_quality: 0,
            quality_menu_pos: None,
            quality_menu_fresh: false,
            show_versions: false,
            versions: Vec::new(),
            version_confirm: None,
            curve_channel: 0,
            curve_drag: None,
            show_perf: false,
            mem_now,
            mem_peak,
            mem_last: Instant::now(),
            mem_test: None,
            mem_report: None,
            active_tab: ToolTab::Media,
            inspector_tab: InspectorTab::Video,
            renaming: false,
            name_buf: String::new(),
            preview_zoom: 1.0,
            projects: Vec::new(),
            video_files: Vec::new(),
            selected_video: None,
            action_times: Vec::new(),
            menu_open: false,
            fit_pending: false,
            crop_mode: false,
            crop_before: None,
            crop_corner: None,
            mask_drag: None,
            mask_grab: (0.0, 0.0),
            help_open: false,
            recovery,
            last_recovery: Instant::now(),
            pick_color_mode: false,
            box_draw_mode: false,
            box_drag_start: None,
            box_before: None,
            preview_frame: None,
            silence_threshold_db: -40.0,
            home_selected: None,
            home_menu: None,
            home_rename: None,
            home_delete: None,
            cover_picker: None,
            card_tex: HashMap::new(),
            tool_panel_visible: true,
            inspector_rect: Rect::NOTHING,
            inspector_content_right: 0.0,
            text_subtab: 0,
            transform_open: true,
            font_picker_open: false,
            uniform_scale: true,
            font_list: None,
            fonts_def: None,
            anim_sub: 0,
            video_sub: 0,
            anim_tex: std::collections::HashMap::new(),
            tts_voices: None,
            tts_voice: 0,
            tts_rate: 0,
            tts_rx: None,
            tts_busy: false,
            tts_msg: String::new(),
            tts_place_at: None,
            tts_wav_counter: 0,
            tl_content: Rect::NOTHING,
            tl_tracks_top: 0.0,
            tl_display: Vec::new(),
            asset_drag: None,
            selected_overlay: None,
            overlay_drag: None,
            canvas_overlay_drag: None,
            clip_drag: None,
            kf_menu: None,
            overlay_hits: Vec::new(),
            sticker_search: String::new(),
            sticker_cat: 0,
            sticker_tint: [255, 255, 255],
            sticker_tint_amt: 0.0,
            effect_cat: 0,
            transition_cat: 0,
            transition_search: String::new(),
            filter_search: String::new(),
            style_search: String::new(),
            filter_cat: 0,
            selected_join: None,
            caption_input: String::new(),
            content_tex: HashMap::new(),
            theme_kind: saved_theme,
            theme_menu_open: false,
            theme_menu_pos: None,
            aspect_menu_pos: None,
            aspect_menu_fresh: false,
            clip_menu: None,
            clip_clipboard: None,
            show_mixer: false,
            show_settings: false,
            selected_clips: Vec::new(),
            marquee: None,
            multi_clipboard: Vec::new(),
            overlay_clipboard: None,
            overlay_menu: None,
            trans_drag: None,
            join_drop_rects: Vec::new(),
            settings_clipboard: None,
            my_text_presets: Vec::new(),
            voice_rec: None,
            voice_counter: 0,
            voice_level: 0.0,
            export_range_on: false,
            export_in: None,
            export_out: None,
            audio_export: false,
            gif_export: false,
            export_preset: 0,
            export_w: 1920,
            export_h: 1080,
            export_fps_val: 30,
            export_crf: 20,
            export_bitrate: 12.0,
            export_encoder: HwEncoder::Auto,
            hw_supported: Vec::new(),
            export_presets: Vec::new(),
            preset_name_buf: String::new(),
            preset_sel: None,
            show_relink: false,
            relink_list: Vec::new(),
            relink_note: String::new(),
            track_resize: None,
            renaming_clip: None,
            clip_name_buf: String::new(),
            auto_undo: None,
        };
        app.load_export_presets();
        app.ensure_logo(ctx);
        app.refresh_projects();
        app
    }

    // ------------------------------------------------------------------
    // 0.4.0 Theme picker (whole app: Black, White, Light Azure, Light Rose)
    // ------------------------------------------------------------------

    pub(crate) fn theme_button(&mut self, ui: &mut egui::Ui) {
        let tip = format!("Theme: {}", self.theme_kind.label());
        let resp = crate::icons::icon_button(ui, Icon::Palette, egui::vec2(30.0, 28.0), self.theme_menu_open, &tip);
        if resp.clicked() {
            self.theme_menu_open = !self.theme_menu_open;
            if self.theme_menu_open {
                self.theme_menu_pos = Some(Pos2::new(resp.rect.right(), resp.rect.bottom()));
            }
        }
    }

    pub(crate) fn set_theme(&mut self, ctx: &egui::Context, kind: ThemeKind) {
        self.theme_kind = kind;
        self.theme_menu_open = false;
        theme::apply(ctx, kind);
        let _ = std::fs::write(self.cache_dir.join("theme.txt"), kind.id().to_string());
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = format!("Theme: {}", kind.label());
    }

    pub(crate) fn theme_menu(&mut self, ctx: &egui::Context) {
        if !self.theme_menu_open {
            return;
        }
        let screen = ctx.screen_rect();
        let (ax, ay) = self
            .theme_menu_pos
            .map(|p| (p.x - 212.0, p.y + 4.0))
            .unwrap_or((screen.right() - 214.0, 48.0));
        let pos = Pos2::new(ax.clamp(8.0, (screen.right() - 212.0).max(8.0)), ay.clamp(8.0, (screen.bottom() - 190.0).max(8.0)));
        let mut pick: Option<ThemeKind> = None;
        egui::Area::new(egui::Id::new("dogcut_theme_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(panel_2())
                    .stroke(Stroke::new(1.0_f32, border_soft()))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(196.0);
                        ui.label(egui::RichText::new("THEME").size(10.0).color(text_3()).strong());
                        ui.add_space(4.0);
                        for k in ThemeKind::ALL {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(196.0, 34.0), Sense::click());
                            let p = ui.painter_at(rect);
                            let is_active = self.theme_kind == k;
                            if is_active {
                                rr_fill(&p, rect, 8.0, active());
                            } else if resp.hovered() {
                                rr_fill(&p, rect, 8.0, hover());
                            }
                            let dot_c = Pos2::new(rect.left() + 16.0, rect.center().y);
                            p.circle_filled(dot_c, 7.0, k.dot());
                            p.circle_stroke(dot_c, 7.0, Stroke::new(1.0_f32, border()));
                            p.text(
                                Pos2::new(rect.left() + 32.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                k.label(),
                                FontId::new(12.5, egui::FontFamily::Proportional),
                                if is_active { text() } else { text_2() },
                            );
                            if is_active {
                                draw_icon(&p, Pos2::new(rect.right() - 16.0, rect.center().y), Icon::Check, 13.0, text());
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                pick = Some(k);
                            }
                        }
                    });
            });
        if let Some(k) = pick {
            self.set_theme(ctx, k);
        }
    }

    // ------------------------------------------------------------------
    // 0.4.3 Canvas aspect ratio (16:9, 9:16, 1:1, 4:5)
    // ------------------------------------------------------------------

    pub(crate) fn set_aspect(&mut self, aspect: u8) {
        self.aspect_menu_pos = None;
        if self.project.aspect == aspect {
            return;
        }
        self.push_undo();
        self.project.set_aspect(aspect);
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
        self.status = format!(
            "Canvas {}  ({} x {})",
            Project::aspect_name(aspect),
            self.project.width,
            self.project.height
        );
    }

    /// 0.4.13 dropdown on the preview: Full, Half or Quarter.
    pub(crate) fn preview_quality_menu(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.quality_menu_pos else {
            return;
        };
        let opened_this_frame = self.quality_menu_fresh;
        self.quality_menu_fresh = false;
        let screen = ctx.screen_rect();
        let pos = Pos2::new(
            anchor.x.clamp(8.0, (screen.right() - 196.0).max(8.0)),
            anchor.y.clamp(8.0, (screen.bottom() - 150.0).max(8.0)),
        );
        let mut pick: Option<u8> = None;
        let mut close = false;
        egui::Area::new(egui::Id::new("dogcut_quality_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(panel_2())
                    .stroke(Stroke::new(1.0_f32, border_soft()))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(7.0))
                    .show(ui, |ui| {
                        ui.set_width(180.0);
                        ui.label(egui::RichText::new("PREVIEW QUALITY").size(10.0).color(text_3()).strong());
                        ui.add_space(3.0);
                        for (q, name, tip) in [
                            (0u8, "Full", "Best picture. Export is always Full."),
                            (1u8, "Half", "Smaller picture for smooth playback. Frames cache on disk."),
                            (2u8, "Quarter", "Fastest picture for slow PCs. Frames cache on disk."),
                        ] {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(176.0, 34.0), Sense::click());
                            let p = ui.painter_at(rect);
                            let is_active = self.preview_quality == q;
                            if is_active {
                                rr_fill(&p, rect, 7.0, active());
                            } else if resp.hovered() {
                                rr_fill(&p, rect, 7.0, hover());
                            }
                            p.text(Pos2::new(rect.left() + 10.0, rect.top() + 11.0), egui::Align2::LEFT_CENTER, name, FontId::new(12.5, egui::FontFamily::Proportional), if is_active { text() } else { text_2() });
                            p.text(Pos2::new(rect.left() + 10.0, rect.top() + 25.0), egui::Align2::LEFT_CENTER, tip, FontId::new(9.0, egui::FontFamily::Proportional), text_3());
                            if is_active {
                                draw_icon(&p, Pos2::new(rect.right() - 16.0, rect.center().y), Icon::Check, 13.0, text());
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                pick = Some(q);
                            }
                        }
                    });
            });
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let outside = !opened_this_frame
            && ctx.input(|i| {
                i.pointer.any_pressed()
                    && !i
                        .pointer
                        .interact_pos()
                        .map(|p| Rect::from_min_size(pos, Vec2::new(194.0, 132.0)).contains(p))
                        .unwrap_or(false)
            });
        if esc || outside {
            close = true;
        }
        if let Some(q) = pick {
            self.preview_quality = q;
            self.preview_key = (u64::MAX, u64::MAX);
            self.preview_worker.pending_key = None;
            self.preview_rev = self.preview_rev.wrapping_add(1);
            self.status = format!("Preview quality: {}", preview_quality_name(q));
            close = true;
        }
        if close {
            self.quality_menu_pos = None;
        }
    }

    pub(crate) fn aspect_menu(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.aspect_menu_pos else {
            return;
        };
        let opened_this_frame = self.aspect_menu_fresh;
        self.aspect_menu_fresh = false;
        let screen = ctx.screen_rect();
        let pos = Pos2::new(
            anchor.x.clamp(8.0, (screen.right() - 180.0).max(8.0)),
            anchor.y.clamp(8.0, (screen.bottom() - 276.0).max(8.0)),
        );
        let mut pick: Option<u8> = None;
        let mut close = false;
        egui::Area::new(egui::Id::new("dogcut_aspect_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(panel_2())
                    .stroke(Stroke::new(1.0_f32, border_soft()))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(164.0);
                        ui.label(egui::RichText::new("RATIO").size(10.0).color(text_3()).strong());
                        ui.add_space(4.0);
                        // 0.4.19 seven ratios: 16:9, 9:16, 1:1, 4:5, 4:3, 3:4 and 21:9.
                        for a in 0u8..7 {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(164.0, 32.0), Sense::click());
                            let p = ui.painter_at(rect);
                            let is_active = self.project.aspect == a;
                            if is_active {
                                rr_fill(&p, rect, 8.0, active());
                            } else if resp.hovered() {
                                rr_fill(&p, rect, 8.0, hover());
                            }
                            // Small canvas glyph with the preset shape.
                            let (aw, ah) = Project::aspect_ratio(a);
                            let k = 14.0 / (aw.max(ah) as f32);
                            let g = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::new(aw as f32 * k, ah as f32 * k));
                            rr_stroke(&p, g, 2.0, Stroke::new(1.4_f32, if is_active || resp.hovered() { text() } else { text_2() }));
                            p.text(
                                Pos2::new(rect.left() + 36.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                Project::aspect_name(a),
                                FontId::new(12.5, egui::FontFamily::Proportional),
                                if is_active { text() } else { text_2() },
                            );
                            if is_active {
                                draw_icon(&p, Pos2::new(rect.right() - 16.0, rect.center().y), Icon::Check, 13.0, text());
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                pick = Some(a);
                            }
                        }
                    });
            });
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let outside = !opened_this_frame
            && ctx.input(|i| {
                i.pointer.any_click()
                    && i.pointer
                        .interact_pos()
                        .map(|p| !egui::Rect::from_min_size(pos, Vec2::new(180.0, 262.0)).contains(p))
                        .unwrap_or(false)
            });
        if esc || outside {
            close = true;
        }
        if let Some(a) = pick {
            self.set_aspect(a);
        } else if close {
            self.aspect_menu_pos = None;
        }
    }

    // ------------------------------------------------------------------
    // Helpers, history and state
    // ------------------------------------------------------------------

    pub(crate) fn timed<R>(&mut self, name: &str, f: impl FnOnce(&mut Self) -> R) -> R {
        let t = Instant::now();
        let r = f(self);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        self.action_times.push((name.to_string(), ms));
        if self.action_times.len() > 24 {
            self.action_times.remove(0);
        }
        r
    }

    pub(crate) fn total_duration(&self) -> f64 {
        self.project.total_duration()
    }

    pub(crate) fn push_undo(&mut self) {
        if self.undo.len() >= 50 {
            self.undo.remove(0);
        }
        self.undo.push(self.project.clone());
        self.redo.clear();
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
    }

    pub(crate) fn validate_selection(&mut self) {
        if let Some(id) = self.selected_clip {
            if self.project.clip(id).is_none() {
                self.selected_clip = None;
            }
        }
    }

    /// 0.4.18/0.4.21 give every join on the first video track the same
    /// transition and duration as the selected join. Returns the join count.
    pub(crate) fn apply_transition_to_all_joins(&mut self) -> usize {
        let cid = self.selected_join.or(self.selected_clip);
        let Some(clip) = cid.and_then(|id| self.project.clip(id)).cloned() else {
            self.status = "Select a join first.".into();
            return 0;
        };
        let tid = clip.transition_in;
        let dur = clip.transition_dur.max(0.1);
        if tid == 0 {
            self.status = "Pick a transition first.".into();
            return 0;
        }
        let has_join = self
            .project
            .tracks
            .iter()
            .find(|t| t.kind == TrackKind::Video)
            .map(|t| (1..t.clips.len()).any(|i| (t.clips[i].start - t.clips[i - 1].end()).abs() < 0.05))
            .unwrap_or(false);
        if !has_join {
            self.status = "No other joins on the main video track.".into();
            return 0;
        }
        self.push_undo();
        let mut n = 0usize;
        for t in self.project.tracks.iter_mut() {
            if t.kind != TrackKind::Video {
                continue;
            }
            for i in 1..t.clips.len() {
                if (t.clips[i].start - t.clips[i - 1].end()).abs() < 0.05 {
                    t.clips[i].transition_in = tid;
                    t.clips[i].transition_dur = dur;
                    n += 1;
                }
            }
            break;
        }
        self.auto_save();
        self.status = format!("Applied {} to {n} join(s)", dogcut_core::transitions::trans_name(tid));
        n
    }

    /// 0.4.20 zoom the timeline to show the selected clips with a small margin.
    pub(crate) fn zoom_to_selection(&mut self) {
        let mut lo = f64::MAX;
        let mut hi = 0.0_f64;
        let mut n = 0usize;
        for t in &self.project.tracks {
            for c in &t.clips {
                if self.selected_clips.contains(&c.id) {
                    lo = lo.min(c.start);
                    hi = hi.max(c.start + c.duration);
                    n += 1;
                }
            }
        }
        if n == 0 {
            self.status = "Select a clip first, then press Z.".into();
            return;
        }
        let width = (self.last_timeline_width - 40.0).max(100.0);
        let span = ((hi - lo) as f32).max(0.5);
        self.zoom = ((width - 24.0) / (span + 0.5)).clamp(4.0, 120.0);
        let total = self.total_duration() as f32;
        let max_scroll = ((total + 10.0) * self.zoom - width).max(0.0);
        self.scroll_x = (lo as f32 * self.zoom - 16.0).clamp(0.0, max_scroll);
        self.fit_pending = false;
        self.status = format!(
            "Zoomed to {} selected clip{}",
            n,
            if n == 1 { "" } else { "s" }
        );
    }

    /// 0.4.16 select every clip on unlocked tracks (Ctrl+A and timeline menu).
    pub(crate) fn select_all_clips(&mut self) {
        self.selected_clips.clear();
        for t in &self.project.tracks {
            if t.locked {
                continue;
            }
            for c in &t.clips {
                self.selected_clips.push(c.id);
            }
        }
        self.selected_clip = self.selected_clips.first().copied();
        self.selected_overlay = None;
        self.status = format!("Selected {} clips", self.selected_clips.len());
    }

    /// 0.4.17 trim a clip to the playhead. `keep_left` keeps the part before
    /// the playhead and drops the rest (trim end); false keeps the part after.
    pub(crate) fn trim_clip_to_playhead(&mut self, cid: u64, keep_left: bool) {
        self.pause();
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let t = self.playhead;
        let ok = if keep_left {
            t > clip.start + 0.05 && t < clip.end() - 1e-6
        } else {
            t > clip.start + 1e-6 && t < clip.end() - 0.05
        };
        if !ok {
            self.status = "Move the playhead inside the clip, away from the edges.".into();
            return;
        }
        self.push_undo();
        if let Some(c) = self.project.clip_mut(cid) {
            if keep_left {
                c.duration = t - c.start;
            } else {
                let d = t - c.start;
                c.in_point += d * c.speed.max(0.01) as f64;
                c.start = t;
                c.duration -= d;
            }
        }
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
        self.status = if keep_left {
            "Trimmed clip end to the playhead"
        } else {
            "Trimmed clip start to the playhead"
        }
        .into();
    }

    pub(crate) fn load_audio_bank(&mut self) {
        self.bank.clear();
        for asset in &self.project.assets {
            if asset.has_audio {
                let path = proxy_audio_path(&self.cache_dir, asset);
                if let Ok(wav) = PcmWav::open(&path) {
                    // 0.4.15 real waveform peaks for the timeline.
                    self.waveforms
                        .entry(asset.id)
                        .or_insert_with(|| dogcut_core::audio::waveform_peaks(&wav, 480));
                    self.bank.insert(asset.id, std::sync::Arc::new(wav));
                }
            }
        }
    }

    pub(crate) fn load_audio_for(&mut self, asset_id: u64) {
        if let Some(asset) = self.project.asset(asset_id).cloned() {
            if asset.has_audio {
                let path = proxy_audio_path(&self.cache_dir, &asset);
                if let Ok(wav) = PcmWav::open(&path) {
                    self.waveforms
                        .entry(asset_id)
                        .or_insert_with(|| dogcut_core::audio::waveform_peaks(&wav, 480));
                    self.bank.insert(asset_id, std::sync::Arc::new(wav));
                }
            }
        }
    }

    pub(crate) fn undo(&mut self) {
        self.pause();
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.project, prev));
            self.after_history_change();
            self.status = "Undo".into();
        }
    }

    pub(crate) fn redo(&mut self) {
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

    pub(crate) fn pause(&mut self) {
        if self.playing {
            let total = self.total_duration();
            self.playhead = (self.play_from + self.play_started.elapsed().as_secs_f64()).min(total);
            self.playing = false;
            self.audio.stop();
        }
    }

    pub(crate) fn start_playback(&mut self, ctx: &egui::Context) {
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

    pub(crate) fn toggle_play(&mut self, ctx: &egui::Context) {
        if self.playing {
            self.pause();
        } else {
            self.start_playback(ctx);
        }
    }

    pub(crate) fn sync_audio_if_playing(&mut self) {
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

    pub(crate) fn seek(&mut self, t: f64) {
        self.pause();
        let t = self.snap_beat(t, 0.12);
        self.playhead = t.clamp(0.0, self.total_duration().max(0.0));
    }

    /// Nearest beat marker to `t` when Snap to beats is on and it is closer
    /// than `max_dist` seconds. Otherwise returns `t`.
    pub(crate) fn snap_beat(&self, t: f64, max_dist: f64) -> f64 {
        if !self.snap_beats {
            return t;
        }
        let mut best = t;
        let mut bd = max_dist;
        for &b in &self.project.beats {
            let d = (t - b).abs();
            if d < bd {
                bd = d;
                best = b;
            }
        }
        best
    }

    // ------------------------------------------------------------------
    // Project library, storage, import
    // ------------------------------------------------------------------

    pub(crate) fn refresh_projects(&mut self) {
        self.projects = library::list_projects(&self.projects_dir);
        self.refresh_templates();
    }

    pub(crate) fn templates_dir(&self) -> PathBuf {
        self.projects_dir.join("templates")
    }

    pub(crate) fn refresh_templates(&mut self) {
        self.templates = library::list_projects(&self.templates_dir());
    }

    pub(crate) fn refresh_video_files(&mut self) {
        self.video_files = scan_user_videos(&self.projects_dir);
        self.selected_video = None;
    }

    fn library_path_for(&self, name: &str) -> PathBuf {
        let safe = sanitize_name(name);
        let mut path = self.projects_dir.join(format!("{safe}.dogcut"));
        let mut n = 2;
        while path.exists() {
            path = self.projects_dir.join(format!("{safe} {n}.dogcut"));
            n += 1;
        }
        path
    }

    /// Save a copy of the project in the project library, so the home screen
    /// always shows the latest state.
    pub(crate) fn save_library_copy(&mut self) {
        let _ = std::fs::create_dir_all(&self.projects_dir);
        let safe = sanitize_name(&self.project.name);
        let path = self.projects_dir.join(format!("{safe}.dogcut"));
        let _ = self.project.save(&path);
    }

    pub(crate) fn auto_save(&mut self) {
        let in_library = self
            .project_path
            .as_ref()
            .map(|p| p.starts_with(&self.projects_dir))
            .unwrap_or(false);
        if in_library {
            if let Some(path) = self.project_path.clone() {
                let _ = self.project.save(&path);
                self.dirty = false;
            }
        }
    }

    /// Write the recovery snapshot every 30 seconds while there are unsaved
    /// changes, so a crash or power cut does not lose work.
    pub(crate) fn recovery_tick(&mut self) {
        if !self.dirty {
            return;
        }
        if self.help_open || self.crop_mode {
            return;
        }
        if self.last_recovery.elapsed() < Duration::from_secs(30) {
            return;
        }
        self.last_recovery = Instant::now();
        let _ = std::fs::create_dir_all(&self.cache_dir);
        let _ = self.project.save(&self.cache_dir.join("recovery.dogcut"));
        let meta = self
            .project_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let _ = std::fs::write(self.cache_dir.join("recovery.path"), meta);
    }

    pub(crate) fn reopen_recovery(&mut self) {
        let Some(project) = self.recovery.take() else { return };
        let meta = std::fs::read_to_string(self.cache_dir.join("recovery.path")).unwrap_or_default();
        let meta = meta.trim().to_string();
        self.project = project;
        self.project_path = if meta.is_empty() { None } else { Some(PathBuf::from(meta)) };
        self.undo.clear();
        self.redo.clear();
        self.selected_clip = None;
        self.selected_track = None;
        self.selected_overlay = None;
        self.playhead = 0.0;
        self.playing = false;
        self.dirty = true;
        self.screen = Screen::Editor;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.load_audio_bank();
        self.status = "Reopened the unsaved project".into();
    }

    pub(crate) fn discard_recovery(&mut self) {
        self.recovery = None;
        let _ = std::fs::remove_file(self.cache_dir.join("recovery.dogcut"));
        let _ = std::fs::remove_file(self.cache_dir.join("recovery.path"));
        self.status = "Discarded the recovery copy".into();
    }

    /// 0.4.13 open the Version history window for the current project.
    pub(crate) fn open_versions(&mut self) {
        self.versions = match &self.project_path {
            Some(p) => library::list_versions(p, &self.projects_dir),
            None => Vec::new(),
        };
        self.version_confirm = None;
        self.show_versions = true;
    }

    /// 0.4.13 open an older version as an unsaved working copy. The current
    /// project file is not touched until the user saves.
    pub(crate) fn open_version(&mut self, path: PathBuf) {
        self.pause();
        let project = match Project::load(&path) {
            Ok(p) => p,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        self.project = project;
        self.project_path = None;
        self.dirty = true;
        self.reset_editor_state();
        self.load_audio_bank();
        self.screen = Screen::Editor;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = "Opened older version as an unsaved copy. Save it to keep it.".into();
    }

    /// 0.4.13 ask for confirmation before a version replaces the current project.
    pub(crate) fn ask_restore_version(&mut self, path: PathBuf) {
        self.version_confirm = Some(path);
    }

    /// 0.4.13 restore a version after the user confirms. The current save is
    /// kept in the version list first, then the chosen version is loaded.
    pub(crate) fn confirm_restore_version(&mut self) {
        let Some(src) = self.version_confirm.take() else { return };
        if let Some(target) = self.project_path.clone() {
            let _ = library::archive_version(&target, &self.projects_dir);
            match library::restore_version(&src, &target) {
                Ok(()) => {
                    self.open_project(target);
                    self.show_versions = false;
                    self.version_confirm = None;
                    self.status = "Restored older version".into();
                }
                Err(e) => self.status = e,
            }
        } else {
            self.open_version(src);
            self.status = "Restored older version as an unsaved project".into();
        }
    }

    /// 0.4.13 import an .srt file as caption overlays with the project style.
    pub(crate) fn import_srt_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("SubRip subtitles", &["srt"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Could not read subtitle file: {e}");
                return;
            }
        };
        let cues = match dogcut_core::captions::parse_srt(&text) {
            Ok(c) => c,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        self.pause();
        self.push_undo();
        let old: Vec<u64> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Caption)
            .map(|o| o.id)
            .collect();
        for id in old {
            self.project.remove_overlay(id);
            if self.selected_overlay == Some(id) {
                self.selected_overlay = None;
            }
        }
        let style = self.project.caption_style.clamp(1, 8);
        let mut first_id = None;
        for cue in &cues {
            let dur = (cue.end - cue.start).max(0.2);
            let oid = self.project.add_overlay(
                OverlayKind::Caption,
                cue.text.clone(),
                StickerShape::Circle,
                cue.start,
                dur,
                0.5,
                0.88,
                0.055,
            );
            if let Some(o) = self.project.overlay_mut(oid) {
                dogcut_core::captions::apply_template(o, style);
            }
            if first_id.is_none() {
                first_id = Some(oid);
            }
        }
        self.selected_overlay = first_id;
        self.selected_clip = None;
        self.selected_track = None;
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = format!("Imported {} subtitle lines with caption style {}", cues.len(), style);
        self.auto_save();
    }

    /// 0.4.13 write the project's caption overlays to an .srt file.
    pub(crate) fn export_srt_dialog(&mut self) {
        let mut cues: Vec<dogcut_core::captions::SrtCue> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Caption && !o.text.trim().is_empty())
            .map(|o| dogcut_core::captions::SrtCue {
                start: o.start.max(0.0),
                end: o.end().max(o.start + 0.05),
                text: o.text.trim().to_string(),
            })
            .collect();
        cues.sort_by(|a, b| a.start.total_cmp(&b.start));
        if cues.is_empty() {
            self.status = "No captions to export. Add captions or import an .srt file first.".into();
            return;
        }
        let base = if self.project.name.trim().is_empty() { "dogcut" } else { self.project.name.trim() };
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("SubRip subtitles", &["srt"])
            .set_file_name(&format!("{base}.srt"))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("srt");
        }
        let text = dogcut_core::captions::format_srt(&cues);
        match std::fs::write(&path, text) {
            Ok(()) => self.status = format!("Exported {} subtitle lines to {}", cues.len(), path.display()),
            Err(e) => self.status = format!("Could not save subtitle file: {e}"),
        }
    }

    pub(crate) fn save_project(&mut self, ask_path: bool) {
        let path: Option<PathBuf> = if !ask_path && self.project_path.is_some() {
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
        if ask_path {
            if let Some(stem) = path.file_stem() {
                self.project.name = stem.to_string_lossy().to_string();
            }
        }
        // 0.4.13: keep the previous saved file as a version before a manual save.
        let archived = library::archive_version(&path, &self.projects_dir);
        match self.project.save(&path) {
            Ok(()) => {
                if let Err(e) = archived {
                    self.status = e;
                }
                if self.show_versions {
                    self.versions = library::list_versions(&path, &self.projects_dir);
                }
                self.project_path = Some(path.clone());
                self.dirty = false;
                let _ = std::fs::remove_file(self.cache_dir.join("recovery.dogcut"));
                let _ = std::fs::remove_file(self.cache_dir.join("recovery.path"));
                self.recovery = None;
                self.save_library_copy();
                self.status = format!(
                    "Saved {}",
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                );
            }
            Err(e) => self.status = e,
        }
    }

    pub(crate) fn back_to_home(&mut self) {
        self.pause();
        self.playing = false;
        self.audio.stop();
        if self.dirty {
            if self
                .project_path
                .as_ref()
                .map(|p| p.starts_with(&self.projects_dir))
                .unwrap_or(false)
            {
                self.auto_save();
            } else {
                self.save_library_copy();
            }
        }
        self.screen = Screen::Home;
        self.menu_open = false;
        self.show_export = false;
        self.show_perf = false;
        self.project = Project::new();
        self.project_path = None;
        self.selected_clip = None;
        self.selected_track = None;
        self.playhead = 0.0;
        self.undo.clear();
        self.redo.clear();
        self.bank.clear();
        self.thumbs.clear();
        self.waveforms.clear();
        self.theater_mode = false;
        self.thumb_pending.clear();
        self.preview_tex = None;
        self.preview_key = (u64::MAX, u64::MAX);
        self.preview_worker.pending_key = None;
        self.pick_color_mode = false;
        self.box_draw_mode = false;
        self.box_drag_start = None;
        self.box_before = None;
        self.preview_frame = None;
        self.asset_drag = None;
        self.selected_overlay = None;
        self.overlay_drag = None;
        self.canvas_overlay_drag = None;
        self.overlay_hits.clear();
        self.tl_content = Rect::NOTHING;
        self.tl_display.clear();
        self.status.clear();
        self.refresh_projects();
    }

    fn reset_editor_state(&mut self) {
        self.selected_clip = None;
        self.selected_track = None;
        self.playhead = 0.0;
        self.playing = false;
        self.audio.stop();
        self.undo.clear();
        self.redo.clear();
        self.drag = None;
        self.drag_changed = false;
        self.scrub = false;
        self.zoom = 12.0;
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
        self.bank.clear();
        self.thumbs.clear();
        self.waveforms.clear();
        self.theater_mode = false;
        self.thumb_pending.clear();
        self.preview_tex = None;
        self.preview_key = (u64::MAX, u64::MAX);
        self.preview_worker.pending_key = None;
        self.pick_color_mode = false;
        self.box_draw_mode = false;
        self.box_drag_start = None;
        self.box_before = None;
        self.preview_frame = None;
        self.asset_drag = None;
        self.selected_overlay = None;
        self.overlay_drag = None;
        self.canvas_overlay_drag = None;
        self.overlay_hits.clear();
        self.tl_content = Rect::NOTHING;
        self.tl_display.clear();
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.fit_pending = true;
        self.renaming = false;
        self.active_tab = ToolTab::Media;
        self.inspector_tab = InspectorTab::Video;
        self.preview_zoom = 1.0;
        self.show_export = false;
        self.export_result = None;
        self.exporting = None;
        self.export_rx = None;
        self.show_perf = false;
        self.export_ranges.clear();
        self.media_search.clear();
        self.media_fav_only = false;
        self.show_versions = false;
        self.versions.clear();
        self.version_confirm = None;
        self.curve_drag = None;
        self.curve_channel = 0;
        self.show_relink = false;
        self.relink_list.clear();
        self.relink_note.clear();
        self.track_resize = None;
        self.tl_empty_menu = None;
        self.effect_search.clear();
        self.transition_search.clear();
        self.filter_search.clear();
        self.style_search.clear();
        self.home_search.clear();
        self.home_sort = 0;
        self.renaming_clip = None;
        self.clip_name_buf.clear();
        self.auto_undo = None;
        self.preset_sel = None;
    }

    /// Start a new empty project straight in the editor. The user can add
    /// photos, videos and music later.
    pub(crate) fn new_empty_project(&mut self) {
        self.pause();
        let mut name = "New project".to_string();
        let mut n = 2;
        while self.projects_dir.join(format!("{}.dogcut", sanitize_name(&name))).exists() {
            name = format!("New project {n}");
            n += 1;
        }
        self.start_blank_project(&name);
        self.refresh_projects();
        self.fit_pending = true;
    }

    pub(crate) fn start_blank_project(&mut self, name: &str) {
        let _ = std::fs::create_dir_all(&self.projects_dir);
        let mut p = Project::new();
        p.name = name.to_string();
        self.project = p;
        self.reset_editor_state();
        let path = self.library_path_for(name);
        let _ = self.project.save(&path);
        self.project_path = Some(path);
        self.dirty = false;
        self.screen = Screen::Editor;
        self.status = "New project".into();
    }

    pub(crate) fn create_new_video(&mut self, path: Option<PathBuf>) {
        let name = path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "New video".into());
        self.start_blank_project(&name);
        if let Some(p) = path {
            self.queue_import(vec![p]);
        }
    }

    pub(crate) fn open_project(&mut self, path: PathBuf) {
        self.pause();
        match Project::load(&path) {
            Ok(mut project) => {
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
                self.reset_editor_state();
                self.load_audio_bank();
                self.screen = Screen::Editor;
                self.status = format!(
                    "Opened {}",
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                );
                self.open_relink_for_missing();
            }
            Err(e) => self.status = e,
        }
    }

    // ------------------------------------------------------------------
    // 0.4.14 export presets, missing media relink, clip labels, Auto enhance
    // ------------------------------------------------------------------

    fn export_presets_path(&self) -> PathBuf {
        self.projects_dir.join("export_presets.json")
    }

    pub(crate) fn load_export_presets(&mut self) {
        self.export_presets = library::load_export_presets(&self.export_presets_path());
    }

    fn store_export_presets(&self) {
        library::save_export_presets(&self.export_presets_path(), &self.export_presets);
    }

    /// Fill width, height, fps, bitrate and CRF from a named export preset.
    pub(crate) fn apply_named_export_preset(&mut self, idx: u8) {
        if let Some(p) = dogcut_core::export::NAMED_PRESETS.get(idx as usize) {
            self.export_preset = idx;
            self.preset_sel = None;
            self.export_w = p.width;
            self.export_h = p.height;
            self.export_fps_val = p.fps;
            self.export_bitrate = p.bitrate_mbps;
            self.export_crf = p.crf;
            self.status = format!("Export preset: {}", p.name);
        } else {
            self.export_preset = 4;
            self.preset_sel = None;
        }
    }

    pub(crate) fn apply_saved_export_preset(&mut self, idx: usize) {
        let Some(p) = self.export_presets.get(idx).cloned() else { return };
        self.export_preset = 4;
        self.preset_sel = Some(idx);
        self.export_w = p.width.clamp(64, 7680);
        self.export_h = p.height.clamp(64, 4320);
        self.export_fps_val = p.fps.clamp(1, 120);
        self.export_bitrate = p.bitrate_mbps.clamp(0.0, 200.0);
        self.export_crf = p.crf.clamp(0, 51);
        self.export_encoder = dogcut_core::export::encoder_by_id(&p.encoder);
        self.status = format!("Export preset: {}", p.name);
    }

    pub(crate) fn save_export_preset(&mut self) {
        let mut name = self.preset_name_buf.trim().to_string();
        if name.is_empty() {
            name = format!("My preset {}", self.export_presets.len() + 1);
        }
        let entry = dogcut_core::export::ExportPreset {
            name: name.clone(),
            width: self.export_w,
            height: self.export_h,
            fps: self.export_fps_val,
            bitrate_mbps: self.export_bitrate,
            crf: self.export_crf,
            encoder: self.export_encoder.id().to_string(),
        };
        if let Some(pos) = self.export_presets.iter().position(|p| p.name.eq_ignore_ascii_case(&name)) {
            self.export_presets[pos] = entry;
            self.preset_sel = Some(pos);
        } else {
            self.export_presets.push(entry);
            self.preset_sel = Some(self.export_presets.len() - 1);
        }
        self.preset_name_buf.clear();
        self.store_export_presets();
        self.status = format!("Saved export preset: {name}");
    }

    pub(crate) fn delete_export_preset(&mut self, idx: usize) {
        if idx < self.export_presets.len() {
            let name = self.export_presets.remove(idx).name;
            if self.preset_sel == Some(idx) {
                self.preset_sel = None;
            } else if let Some(s) = self.preset_sel {
                if s > idx {
                    self.preset_sel = Some(s - 1);
                }
            }
            self.store_export_presets();
            self.status = format!("Deleted export preset: {name}");
        }
    }

    /// Export options from the current fields in the export window.
    pub(crate) fn current_export_options(&self) -> ExportOptions {
        let mut opts = ExportOptions::source(self.export_w.max(64), self.export_h.max(64), self.export_fps_val.max(1));
        opts.crf = self.export_crf;
        opts.speed = self.export_speed;
        opts.bitrate_mbps = self.export_bitrate.max(0.0);
        opts.encoder = if self.export_encoder == HwEncoder::Auto {
            self.hw_encoder.unwrap_or(HwEncoder::Auto)
        } else {
            self.export_encoder
        };
        opts
    }

    /// Show the relink window when some media files cannot be found.
    pub(crate) fn open_relink_for_missing(&mut self) {
        let ids = library::missing_asset_ids(&self.project);
        self.relink_list = ids;
        self.relink_note.clear();
        self.show_relink = !self.relink_list.is_empty();
    }

    /// Point one asset at a new file. Clip trims, effects and keyframes stay.
    pub(crate) fn relink_asset_to(&mut self, asset_id: u64, path: PathBuf) {
        let fresh = match prepare_asset(&self.tools, &self.cache_dir, &path) {
            Ok(a) => a,
            Err(e) => {
                self.relink_note = e;
                return;
            }
        };
        self.push_undo();
        if library::relink_asset(&mut self.project, asset_id, &path, &fresh) {
            self.relink_list.retain(|&id| id != asset_id);
            self.load_audio_for(asset_id);
            self.after_clip_live_edit();
            let name = fresh.name.clone();
            self.relink_note = format!("Relinked {name}");
            self.status = format!("Media relinked: {name}");
        } else {
            self.undo.pop();
        }
        if self.relink_list.is_empty() {
            self.show_relink = false;
        }
    }

    pub(crate) fn relink_skip(&mut self, asset_id: u64) {
        self.relink_list.retain(|&id| id != asset_id);
        if self.relink_list.is_empty() {
            self.show_relink = false;
        }
    }

    /// Search the old folder and the project folder for every missing file by
    /// its original name. Returns how many were fixed.
    pub(crate) fn relink_all_found(&mut self) {
        let ids = self.relink_list.clone();
        let project_dir = self.project_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let mut fixed = 0usize;
        for aid in ids {
            let Some(asset) = self.project.asset(aid).cloned() else { continue };
            if asset.path.is_file() {
                self.relink_list.retain(|&id| id != aid);
                continue;
            }
            let fname = asset.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let mut found = None;
            if let Some(parent) = asset.path.parent() {
                found = library::find_file_by_name(parent, &fname);
            }
            if found.is_none() {
                if let Some(dir) = &project_dir {
                    found = library::find_file_by_name(dir, &fname);
                }
            }
            if let Some(p) = found {
                let before = self.relink_list.len();
                self.relink_asset_to(aid, p);
                if self.relink_list.len() < before {
                    fixed += 1;
                }
            }
        }
        if fixed > 0 {
            self.relink_note = format!("Relinked {fixed} of {} file(s)", self.relink_list.len() + fixed);
        } else {
            self.relink_note = "No matching files were found in the old or project folders. Use Locate or Locate folder.".into();
        }
    }
    
    pub(crate) fn relink_locate(&mut self, asset_id: u64) {
        if self.project.asset(asset_id).is_none() {
            return;
        }
        let dlg = rfd::FileDialog::new();
        if let Some(path) = dlg.pick_file() {
            self.relink_asset_to(asset_id, path);
        }
    }

    pub(crate) fn relink_locate_folder(&mut self, asset_id: u64) {
        let Some(asset) = self.project.asset(asset_id).cloned() else { return };
        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
        let fname = asset.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match library::find_file_by_name(&dir, &fname) {
            Some(p) => self.relink_asset_to(asset_id, p),
            None => self.relink_note = format!("{fname} was not found in that folder."),
        }
    }

    pub(crate) fn set_clip_color(&mut self, clip_id: u64, color: u8) {
        if self.project.clip(clip_id).map(|c| c.color == color).unwrap_or(true) {
            self.clip_menu = None;
            return;
        }
        self.edit_clip(clip_id, |c| c.color = color);
        self.clip_menu = None;
    }

    pub(crate) fn apply_clip_rename(&mut self, clip_id: u64) {
        let name = self.clip_name_buf.trim().to_string();
        self.renaming_clip = None;
        let Some(clip) = self.project.clip(clip_id).cloned() else { return };
        if clip.name == name {
            return;
        }
        self.edit_clip(clip_id, |c| c.name = name.clone());
        self.status = if name.is_empty() { "Clip name reset to media name".into() } else { format!("Clip named {name}") };
    }

    pub(crate) fn auto_enhance_clip(&mut self, clip_id: u64) {
        let Some(clip) = self.project.clip(clip_id).cloned() else { return };
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else { return };
        let is_audio_track = self
            .project
            .tracks
            .iter()
            .any(|t| t.kind == TrackKind::Audio && t.clips.iter().any(|c| c.id == clip_id));
        let want_video = !is_audio_track && asset.kind == TrackKind::Video && !asset.is_image;
        let want_picture = !is_audio_track && asset.kind == TrackKind::Video;
        let want_audio = asset.has_audio;
        let t = clip.in_point + clip.duration * 0.5;
        let res = dogcut_core::tools::auto_enhance_asset(&self.tools, &asset.path, t, want_picture, want_audio);
        match res {
            Ok(v) => {
                if !v.has_video && !v.has_audio {
                    self.status = "Auto enhance could not read this clip. Check that the media file exists.".into();
                    return;
                }
                self.push_undo();
                self.auto_undo = Some(AutoUndo {
                    clip_id,
                    brightness: clip.brightness,
                    contrast: clip.contrast,
                    saturation: clip.saturation,
                    adjust_temp: clip.adjust_temp,
                    adjust_sharpen: clip.adjust_sharpen,
                    volume: clip.volume,
                    normalize: clip.normalize,
                });
                if let Some(c) = self.project.clip_mut(clip_id) {
                    if !is_audio_track && v.has_video {
                        c.brightness = v.brightness.clamp(-0.5, 0.5);
                        c.contrast = v.contrast.clamp(0.5, 1.5);
                        c.saturation = v.saturation.clamp(0.0, 2.0);
                        c.adjust_temp = v.temperature.clamp(-1.0, 1.0);
                        c.adjust_sharpen = v.sharpen.clamp(0.0, 1.0);
                    }
                    if v.has_audio {
                        c.volume = v.gain.clamp(0.0, 2.0);
                    }
                }
                let _ = want_video;
                self.after_clip_live_edit();
                self.status = "Auto enhance applied: brightness, contrast, saturation, temperature, sharpen and audio gain. Use Undo to go back.".into();
            }
            Err(e) => self.status = format!("Auto enhance: {e}"),
        }
    }

    pub(crate) fn undo_auto_enhance(&mut self, clip_id: u64) {
        let Some(prev) = self.auto_undo else { return };
        if prev.clip_id != clip_id {
            return;
        }
        self.push_undo();
        if let Some(c) = self.project.clip_mut(clip_id) {
            c.brightness = prev.brightness;
            c.contrast = prev.contrast;
            c.saturation = prev.saturation;
            c.adjust_temp = prev.adjust_temp;
            c.adjust_sharpen = prev.adjust_sharpen;
            c.volume = prev.volume;
            c.normalize = prev.normalize;
        }
        self.auto_undo = None;
        self.after_clip_live_edit();
        self.status = "Auto enhance undone. Previous values are back.".into();
    }

    pub(crate) fn import_folder_dialog(&mut self) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
        let mut files: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                let ok = matches!(
                    ext.as_str(),
                    "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" | "mts" | "3gp" | "jpg" | "jpeg" | "png" | "bmp" | "webp" | "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg"
                );
                if ok {
                    files.push(p);
                }
            }
        }
        files.sort();
        if files.is_empty() {
            self.status = "No video, photo or audio files in that folder.".into();
            return;
        }
        self.import_library_only = true;
        let n = files.len();
        self.status = format!("Importing {n} files to the media library...");
        self.queue_import(files);
    }

    pub(crate) fn queue_import(&mut self, paths: Vec<PathBuf>) {
        let files: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        if files.is_empty() {
            return;
        }
        // One worker prepares the files in order, so a big folder never starts
        // many ffmpeg processes at the same time.
        let tools = self.tools.clone();
        let cache = self.cache_dir.clone();
        let tx = self.import_tx.clone();
        self.pending_imports += files.len();
        let name = files[0]
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".into());
        self.status = format!("Preparing {name}...");
        std::thread::spawn(move || {
            for path in files {
                let result = prepare_asset(&tools, &cache, &path);
                let _ = tx.send(ImportResult { result });
            }
        });
    }

    fn poll_imports(&mut self) {
        let messages: Vec<ImportResult> = self.import_rx.try_iter().collect();
        let library_only = self.import_library_only;
        let mut last_name = String::new();
        for msg in messages {
            self.pending_imports = self.pending_imports.saturating_sub(1);
            match msg.result {
                Ok(asset) => {
                    last_name = asset.name.clone();
                    if library_only {
                        self.add_library_asset(asset);
                    } else {
                        self.add_ready_asset(asset);
                    }
                }
                Err(e) => self.status = e,
            }
        }
        if library_only && self.pending_imports == 0 {
            self.import_library_only = false;
            if !last_name.is_empty() {
                self.status = format!("Media library: {} file(s) added", self.project.assets.len());
            }
        }
    }

    /// 0.4.12 add a prepared asset to the media library only, no timeline clip.
    pub(crate) fn add_library_asset(&mut self, asset: Asset) {
        let name = asset.name.clone();
        self.push_undo();
        let id = self.project.add_asset(asset);
        self.load_audio_for(id);
        self.status = format!("Added {name} to media");
        self.dirty = true;
        self.auto_save();
    }

    /// 0.4.12 Replace clip: pick a new file. The clip keeps its place, length,
    /// speed, trims, keyframes, animation, filters and effects.
    pub(crate) fn replace_clip_dialog(&mut self, cid: u64) {
        if self.project.clip(cid).is_none() {
            return;
        }
        let Some(track_kind) = self
            .project
            .tracks
            .iter()
            .find(|t| t.clips.iter().any(|c| c.id == cid))
            .map(|t| t.kind)
        else {
            return;
        };
        let dialog = rfd::FileDialog::new();
        let dialog = if track_kind == TrackKind::Audio {
            dialog.add_filter("Audio", &["mp3", "wav", "m4a", "aac", "flac", "ogg", "wma"])
        } else {
            dialog.add_filter(
                "Video and photo",
                &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mts", "3gp", "jpg", "jpeg", "png", "bmp", "webp"],
            )
        };
        let Some(path) = dialog.pick_file() else { return };
        let fresh = match prepare_asset(&self.tools, &self.cache_dir, &path) {
            Ok(a) => a,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        if track_kind == TrackKind::Audio && fresh.kind != TrackKind::Audio {
            self.status = "Pick an audio file for an audio clip.".into();
            return;
        }
        if track_kind == TrackKind::Video && fresh.kind != TrackKind::Video {
            self.status = "Pick a video or photo for a video clip.".into();
            return;
        }
        let name = fresh.name.clone();
        self.pause();
        self.push_undo();
        let new_id = self.project.add_asset(fresh);
        if let Some(c) = self.project.clip_mut(cid) {
            c.asset_id = new_id;
            c.in_point = 0.0;
            // Keep c.duration: the clip keeps its exact length and place.
        }
        self.load_audio_for(new_id);
        self.selected_clip = Some(cid);
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = format!("Replaced clip with {name}; place, length, speed and effects kept");
        self.dirty = true;
        self.preview_worker.pending_key = None;
        self.auto_save();
    }

    /// 0.4.12 Detect beats on the selected clip with plain math.
    pub(crate) fn detect_beats_for(&mut self, cid: u64) {
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else {
            self.status = "Clip has no audio file.".into();
            return;
        };
        if !asset.has_audio {
            self.status = "This clip has no sound to analyse.".into();
            return;
        }
        let wav: Option<std::sync::Arc<PcmWav>> = if let Some(w) = self.bank.get(&asset.id) {
            Some(w.clone())
        } else {
            PcmWav::open(&proxy_audio_path(&self.cache_dir, &asset)).ok().map(std::sync::Arc::new)
        };
        let Some(wav) = wav else {
            self.status = "Audio is not ready yet. Try again in a moment.".into();
            return;
        };
        let speed = clip.speed.max(0.01) as f64;
        let from = clip.in_point.max(0.0);
        let to = from + clip.duration.max(0.0) * speed;
        let raw = detect_beats(&wav, from, to);
        let mut found: Vec<f64> = raw
            .into_iter()
            .map(|t| clip.start + (t - from) / speed)
            .filter(|&t| t >= clip.start - 0.001 && t <= clip.end() + 0.001)
            .collect();
        found.sort_by(|a, b| a.total_cmp(b));
        found.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        if found.is_empty() {
            self.status = "No clear beats found in this clip. Try a song with a steady drum.".into();
            return;
        }
        self.push_undo();
        for &b in &found {
            if !self.project.beats.iter().any(|&x| (x - b).abs() < 0.05) {
                self.project.beats.push(b);
            }
        }
        self.project.beats.sort_by(|a, b| a.total_cmp(b));
        let n = found.len();
        self.dirty = true;
        self.auto_save();
        self.status = format!("Found {n} beats. Turn on Snap to beats to snap clips and playhead.");
    }

    /// 0.4.12 add the current In/Out range to the batch export list.
    pub(crate) fn add_export_range(&mut self) {
        match (self.export_in, self.export_out) {
            (Some(a), Some(b)) if b > a + 0.05 => {
                if !self.export_ranges.iter().any(|&(x, y)| (x - a).abs() < 0.02 && (y - b).abs() < 0.02) {
                    self.export_ranges.push((a, b));
                }
                self.status = format!("Range added ({} in list)", self.export_ranges.len());
            }
            _ => {
                self.status = "Set the In and Out points on the timeline first.".into();
            }
        }
    }

    /// 0.4.12 export every range in one run: name_01.mp4, name_02.mp4 ...
    pub(crate) fn start_batch_export(&mut self, opts: ExportOptions, folder: PathBuf) {
        let ranges: Vec<(f64, f64)> = self
            .export_ranges
            .iter()
            .copied()
            .filter(|&(a, b)| b > a + 0.05)
            .collect();
        if ranges.is_empty() {
            self.status = "No ranges in the list. Add a range from In/Out first.".into();
            return;
        }
        let _ = std::fs::create_dir_all(&folder);
        let (tx, rx) = mpsc::channel();
        self.export_rx = Some(rx);
        self.exporting = Some(ExportState {
            progress: 0.0,
            label: "Starting batch export...".into(),
            path: folder.clone(),
        });
        self.export_result = None;
        self.audio_export = false;
        let tools = self.tools.clone();
        let project = self.project.clone();
        let base = library::sanitize_project_name(&self.project.name);
        std::thread::spawn(move || {
            let n = ranges.len();
            for (i, (a, b)) in ranges.iter().enumerate() {
                let part = project.slice_range(*a, *b);
                let name = format!("{base}_{:02}.mp4", i + 1);
                let out = folder.join(&name);
                let idx = i;
                let res = export_video(&tools, &part, opts, &out, |p, text| {
                    let overall = (idx as f32 + p) / n as f32;
                    let _ = tx.send(ExportMsg::Progress(overall, format!("{name}: {text}")));
                });
                if let Err(e) = res {
                    let _ = tx.send(ExportMsg::Done(Err(format!("Range {} failed: {e}", i + 1))));
                    return;
                }
            }
            let _ = tx.send(ExportMsg::Done(Ok(folder)));
        });
    }

    /// 0.4.12 save the current project (tracks, text styles, transitions and
    /// settings) as a template. Media paths are cleared so a new project asks
    /// for the files again.
    pub(crate) fn save_as_template(&mut self) {
        let mut tpl = self.project.clone();
        tpl.name = self.project.name.clone();
        for a in &mut tpl.assets {
            if !a.name.starts_with("SFX ") {
                a.path = PathBuf::new();
            }
        }
        tpl.markers.clear();
        tpl.beats.clear();
        tpl.favorites.clear();
        let dir = self.templates_dir();
        let _ = std::fs::create_dir_all(&dir);
        let name = format!("{} template", tpl.name);
        let path = library::unique_project_path(&dir, &name);
        if let Some(stem) = path.file_stem() {
            tpl.name = stem.to_string_lossy().to_string();
        }
        match tpl.save(&path) {
            Ok(()) => {
                self.refresh_templates();
                self.status = format!("Saved template: {}", tpl.name);
            }
            Err(e) => self.status = e,
        }
    }

    /// 0.4.12 New from template: keep the layout and settings, ask for the
    /// media again, and match the picked files to the template media names.
    pub(crate) fn new_from_template(&mut self, path: PathBuf) {
        self.pause();
        let mut tpl = match Project::load(&path) {
            Ok(p) => p,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let needed = tpl.assets.iter().filter(|a| !a.name.starts_with("SFX ")).count();
        let mut picked: Vec<PathBuf> = rfd::FileDialog::new()
            .add_filter(
                "Video, photo and audio",
                &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mts", "3gp", "jpg", "jpeg", "png", "bmp", "webp", "mp3", "wav", "m4a", "aac", "flac", "ogg"],
            )
            .pick_files()
            .unwrap_or_default();
        let mut linked = 0usize;
        for a in &mut tpl.assets {
            if a.name.starts_with("SFX ") {
                continue;
            }
            let want = a.name.to_ascii_lowercase();
            let hit = picked.iter().position(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase() == want)
                    .unwrap_or(false)
            });
            let Some(idx) = hit else { continue };
            let file = picked.remove(idx);
            if let Ok(fresh) = prepare_asset(&self.tools, &self.cache_dir, &file) {
                if fresh.kind == a.kind {
                    a.path = fresh.path;
                    a.cache_key = fresh.cache_key;
                    a.duration = fresh.duration;
                    a.width = fresh.width;
                    a.height = fresh.height;
                    a.fps = fresh.fps;
                    a.has_audio = fresh.has_audio;
                    a.is_image = fresh.is_image;
                    linked += 1;
                }
            }
        }
        tpl.cover_frame = None;
        self.project = tpl;
        self.project_path = None;
        self.dirty = true;
        self.reset_editor_state();
        self.load_audio_bank();
        self.screen = Screen::Editor;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = if needed == 0 {
            "New project from template".into()
        } else {
            format!(
                "New project from template: linked {linked} of {needed} media files. Right-click a clip > Replace clip for missing files."
            )
        };
        self.auto_save();
    }

    /// Keep the first video or photo resolution and frame rate for export.
    pub(crate) fn adopt_video_format(&mut self, asset: &Asset) {
        let is_video = asset.kind == TrackKind::Video;
        let has_video_clip = self
            .project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Video)
            .flat_map(|t| t.clips.iter())
            .any(|c| {
                self.project
                    .asset(c.asset_id)
                    .map(|a| a.kind == TrackKind::Video)
                    .unwrap_or(false)
            });
        if is_video && !has_video_clip {
            self.project.width = (asset.width & !1).max(2);
            self.project.height = (asset.height & !1).max(2);
            self.project.aspect = Project::aspect_from_dims(self.project.width, self.project.height);
            self.project.fps = asset.fps.round().clamp(1.0, 120.0) as u32;
        }
    }

    pub(crate) fn add_ready_asset(&mut self, asset: Asset) {
        self.pause();
        self.push_undo();
        let name = asset.name.clone();
        self.adopt_video_format(&asset);
        let first_clip = self.project.tracks.iter().all(|t| t.clips.is_empty());
        let is_voice = name.starts_with("voice-");
        let voice_dur = asset.duration;
        let asset_kind = asset.kind;
        let id = self.project.add_asset(asset);
        self.load_audio_for(id);
        // A voice made by Text to speech goes to the audio track at the text
        // start when there is room, otherwise at the end of the track.
        let mut placed = None;
        if is_voice && asset_kind == TrackKind::Audio {
            if let Some(start) = self.tts_place_at.take() {
                if let Some(ti) = self.project.tracks.iter().position(|t| t.kind == TrackKind::Audio) {
                    if let Some(s) = Self::resolve_drop_start(&self.project, ti, None, start, voice_dur) {
                        placed = self.project.add_clip(ti, id, s, 0.0, voice_dur, 1.0);
                    }
                }
            }
        }
        if placed.is_none() {
            placed = self.project.append_asset(id);
        }
        if let Some(cid) = placed {
            self.selected_clip = Some(cid);
            self.selected_overlay = None;
            self.status = format!("Added {name}");
            if first_clip {
                self.fit_pending = true;
            }
        } else {
            self.status = format!("Could not place {name} on the timeline.");
        }
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.dirty = true;
        self.auto_save();
    }

    /// First free start on `track` for a clip of `dur` seconds, nearest to
    /// `want`. Tries a small push to the right past overlapping clips and a
    /// small push to the left before them, so dragging a clip can reorder
    /// clips on a track.
    pub(crate) fn resolve_drop_start(
        project: &Project,
        track: usize,
        ignore: Option<u64>,
        want: f64,
        dur: f64,
    ) -> Option<f64> {
        let t = project.tracks.get(track)?;
        let want = want.max(0.0);
        let overlaps = |s: f64| -> bool {
            t.clips.iter().any(|c| Some(c.id) != ignore && s < c.end() - 1e-6 && s + dur > c.start + 1e-6)
        };
        if !overlaps(want) {
            return Some(want);
        }
        // Push right until free.
        let mut right = want;
        let mut right_ok = false;
        for _ in 0..64 {
            let hit = t
                .clips
                .iter()
                .filter(|c| Some(c.id) != ignore && right < c.end() - 1e-6 && right + dur > c.start + 1e-6)
                .max_by(|a, b| a.end().total_cmp(&b.end()));
            match hit {
                Some(c) => right = c.end(),
                None => {
                    right_ok = true;
                    break;
                }
            }
        }
        // Push left until free.
        let mut left = want;
        let mut left_ok = false;
        for _ in 0..64 {
            let hit = t
                .clips
                .iter()
                .filter(|c| Some(c.id) != ignore && left < c.end() - 1e-6 && left + dur > c.start + 1e-6)
                .min_by(|a, b| a.start.total_cmp(&b.start));
            match hit {
                Some(c) => {
                    let cand = c.start - dur;
                    if cand < -1e-6 {
                        break;
                    }
                    left = cand;
                }
                None => {
                    left_ok = true;
                    break;
                }
            }
        }
        match (left_ok, right_ok) {
            (true, true) => {
                if (left - want).abs() <= (right - want).abs() {
                    Some(left.max(0.0))
                } else {
                    Some(right)
                }
            }
            (true, false) => Some(left.max(0.0)),
            (false, true) => Some(right),
            (false, false) => None,
        }
    }

    /// Drop a media asset from the left panel onto the timeline at `pos`.
    /// The lane under the pointer picks the track: the top row is the overlay
    /// track (images and texts), then video tracks, then audio tracks.
    pub(crate) fn drop_asset_on_timeline(&mut self, asset_id: u64, pos: Pos2) -> bool {
        if self.screen != Screen::Editor || self.tl_content == Rect::NOTHING {
            return false;
        }
        if !self.tl_content.contains(pos) || pos.y < self.tl_tracks_top {
            return false;
        }
        let Some(asset) = self.project.asset(asset_id).cloned() else {
            return false;
        };
        let zoom = self.zoom.max(0.1) as f64;
        let time = (((pos.x - self.tl_content.left() + self.scroll_x) as f64) / zoom).max(0.0);
        // Map the pointer row with the current track heights.
        let rel_y = pos.y - self.tl_tracks_top;
        let mut row: isize = if rel_y < TRACK_H + TRACK_GAP { 0 } else { -1 };
        let mut lane_y = TRACK_H + TRACK_GAP;
        for (di, &ti) in self.tl_display.iter().enumerate() {
            let h = self.project.tracks.get(ti).map(|t| if t.height > 0.0 { t.height.clamp(40.0, 170.0) } else { TRACK_H }).unwrap_or(TRACK_H);
            if rel_y >= lane_y && rel_y < lane_y + h + TRACK_GAP * 0.5 {
                row = di as isize + 1;
                break;
            }
            lane_y += h + TRACK_GAP;
        }
        if row < 0 {
            row = self.tl_display.len() as isize;
        }
        let dur = asset.duration.max(0.1);

        let video_tracks: Vec<usize> = self
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TrackKind::Video)
            .map(|(i, _)| i)
            .collect();
        let audio_tracks: Vec<usize> = self
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TrackKind::Audio)
            .map(|(i, _)| i)
            .collect();
        let mut order: Vec<usize> = Vec::new();
        let push = |v: usize, order: &mut Vec<usize>| {
            if !order.contains(&v) {
                order.push(v);
            }
        };
        match asset.kind {
            TrackKind::Video => {
                if row > 0 {
                    if let Some(&ti) = self.tl_display.get((row - 1) as usize) {
                        if self.project.tracks.get(ti).map(|t| t.kind == TrackKind::Video).unwrap_or(false) {
                            push(ti, &mut order);
                        }
                    }
                }
                if asset.is_image || row <= 0 {
                    if let Some(&overlay) = video_tracks.get(1) {
                        push(overlay, &mut order);
                    }
                }
                for &v in &video_tracks {
                    push(v, &mut order);
                }
            }
            TrackKind::Audio => {
                if row > 0 {
                    if let Some(&ti) = self.tl_display.get((row - 1) as usize) {
                        if self.project.tracks.get(ti).map(|t| t.kind == TrackKind::Audio).unwrap_or(false) {
                            push(ti, &mut order);
                        }
                    }
                }
                for &a in &audio_tracks {
                    push(a, &mut order);
                }
            }
        }
        let mut placed: Option<(usize, f64)> = None;
        for ti in order {
            if let Some(s) = Self::resolve_drop_start(&self.project, ti, None, time, dur) {
                placed = Some((ti, s));
                break;
            }
        }
        let (ti, start) = match placed {
            Some(v) => v,
            None => {
                let ti = self.project.add_track(asset.kind);
                let s = Self::resolve_drop_start(&self.project, ti, None, time, dur).unwrap_or(time);
                (ti, s)
            }
        };
        self.pause();
        self.push_undo();
        self.adopt_video_format(&asset);
        let name = asset.name.clone();
        let first_clip = self.project.tracks.iter().all(|t| t.clips.is_empty());
        match self.project.add_clip(ti, asset_id, start, 0.0, dur.min(asset.duration), 1.0) {
            Some(cid) => {
                self.selected_clip = Some(cid);
                self.selected_track = Some(ti);
                self.selected_overlay = None;
                self.overlay_hits.clear();
                self.status = format!("Added {name} at {:.1}s", start);
                if first_clip {
                    self.fit_pending = true;
                }
                if let Some(c) = self.project.clip(cid) {
                    self.playhead = c.start;
                }
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.dirty = true;
                self.auto_save();
                true
            }
            None => {
                self.undo.pop();
                self.status = format!("Could not place {name} on the timeline.");
                false
            }
        }
    }

    /// Finish a drag of a media item from the left panel when the mouse is
    /// released over the timeline.
    pub(crate) fn handle_asset_drag(&mut self, ctx: &egui::Context) {
        let Some(drag) = self.asset_drag.clone() else { return };
        let (down, pos) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos().or(i.pointer.interact_pos())));
        if let Some(p) = pos {
            if let Some(d) = self.asset_drag.as_mut() {
                d.pos = p;
            }
        }
        if !down {
            let drop_pos = pos.unwrap_or(drag.pos);
            self.asset_drag = None;
            if self.screen == Screen::Editor {
                self.timed("Drop media on timeline", |s| s.drop_asset_on_timeline(drag.asset_id, drop_pos));
            }
        } else {
            ctx.request_repaint();
        }
    }

    /// Floating card that follows the pointer while a media item is dragged.
    pub(crate) fn draw_asset_drag_overlay(&self, ctx: &egui::Context) {
        let Some(drag) = &self.asset_drag else { return };
        let Some(asset) = self.project.asset(drag.asset_id) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("asset_drag_ghost")));
        let label = truncate_name(&asset.name, 22);
        let galley = painter.layout_no_wrap(label, FontId::new(12.0, egui::FontFamily::Proportional), text());
        let rect = Rect::from_min_size(drag.pos + egui::vec2(14.0, 10.0), galley.size() + egui::vec2(20.0, 12.0));
        rr_fill(&painter, rect, 6.0, shade(34, 34, 36));
        rr_stroke(&painter, rect, 6.0, egui::Stroke::new(1.0_f32, shade(120, 120, 122)));
        painter.galley(rect.min + egui::vec2(10.0, 6.0), galley, text());
    }

    pub(crate) fn add_existing_asset(&mut self, asset_id: u64) {
        self.pause();
        self.push_undo();
        match self.project.append_asset(asset_id) {
            Some(cid) => {
                self.selected_clip = Some(cid);
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.status = "Added to timeline".into();
                self.auto_save();
            }
            None => {
                self.undo.pop();
                self.status = "Could not add this file to the timeline.".into();
            }
        }
    }

    pub(crate) fn import_dialog(&mut self, audio_only: bool) {
        let dialog = rfd::FileDialog::new();
        let dialog = if audio_only {
            dialog.add_filter("Audio", &["mp3", "wav", "m4a", "aac", "flac", "ogg", "wma"])
        } else {
            dialog
                .add_filter(
                    "Video, photo and audio",
                    &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mts", "3gp", "jpg", "jpeg", "png", "bmp", "webp", "mp3", "wav", "m4a", "aac", "flac", "ogg"],
                )
                .add_filter("Photos", &["jpg", "jpeg", "png", "bmp", "webp"])
        };
        if let Some(paths) = dialog.pick_files() {
            self.queue_import(paths);
        }
    }

    // ------------------------------------------------------------------
    // Editing actions
    // ------------------------------------------------------------------

    pub(crate) fn split_selected(&mut self) {
        self.pause();
        if let Some(id) = self.selected_clip {
            if self.project.clip_locked(id) {
                self.status = "Track is locked".into();
                return;
            }
        }
        self.push_undo();
        let n = self.project.split_at(self.selected_clip, self.playhead);
        if n == 0 {
            self.undo.pop();
            self.status = "Move the playhead inside a clip to split it.".into();
        } else {
            self.status = "Split".into();
            self.preview_rev = self.preview_rev.wrapping_add(1);
            self.auto_save();
        }
    }

    /// Split every clip that crosses the playhead on unlocked tracks.
    pub(crate) fn split_all_at_playhead(&mut self) {
        self.pause();
        let t = self.playhead;
        let ids: Vec<u64> = self
            .project
            .tracks
            .iter()
            .filter(|tr| !tr.locked)
            .flat_map(|tr| tr.clips.iter())
            .filter(|c| t > c.start + 0.05 && t < c.end() - 0.05)
            .map(|c| c.id)
            .collect();
        if ids.is_empty() {
            self.status = "Move the playhead inside a clip to split it.".into();
            return;
        }
        self.push_undo();
        let mut n = 0;
        for id in ids {
            if self.project.split_clip(id, t).is_some() {
                n += 1;
            }
        }
        if n == 0 {
            self.undo.pop();
            self.status = "Nothing to split at the playhead.".into();
        } else {
            self.status = format!("Split {n} clip{}", if n == 1 { "" } else { "s" });
            self.preview_rev = self.preview_rev.wrapping_add(1);
            self.auto_save();
        }
    }

    pub(crate) fn duplicate_selected(&mut self) {
        let Some(id) = self.selected_clip else {
            self.status = "Select a clip first.".into();
            return;
        };
        self.timed("Duplicate clip", |s| s.duplicate_clip(id));
    }

    /// 0.4.10: any project setting changed (mixer, markers, canvas, tools).
    pub(crate) fn project_changed(&mut self, what: &str) {
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.sync_audio_if_playing();
        self.auto_save();
        if !what.is_empty() {
            self.status = what.into();
        }
    }

    /// 0.4.10: the full set of selected clips (one or many).
    pub(crate) fn selection_ids(&self) -> Vec<u64> {
        let mut ids = self.selected_clips.clone();
        if let Some(id) = self.selected_clip {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.retain(|id| self.project.clip(*id).is_some());
        ids
    }

    /// 0.4.10: add a marker at the playhead (M key).
    pub(crate) fn add_marker_at_playhead(&mut self) {
        let t = self.playhead.max(0.0);
        if self.project.markers.iter().any(|m| (*m - t).abs() < 0.05) {
            self.status = "Marker already here".into();
            return;
        }
        self.push_undo();
        self.project.markers.push(t);
        self.project.markers.sort_by(|a, b| a.total_cmp(b));
        self.project_changed("Marker added");
    }

    /// 0.4.10: delete the marker nearest to `t` (right click on a flag).
    pub(crate) fn remove_marker_near(&mut self, t: f64) -> bool {
        let Some((i, _)) = self
            .project
            .markers
            .iter()
            .enumerate()
            .min_by(|a, b| (*a.1 - t).abs().total_cmp(&(*b.1 - t).abs()))
        else {
            return false;
        };
        if (self.project.markers[i] - t).abs() > 0.6 {
            return false;
        }
        self.push_undo();
        self.project.markers.remove(i);
        self.project_changed("Marker removed");
        true
    }

    /// 0.4.10: ripple delete the selected clip and close the gap on its track.
    pub(crate) fn ripple_delete_selected(&mut self) {
        let Some(id) = self.selected_clip else {
            self.status = "Select a clip first.".into();
            return;
        };
        let Some((ti, clip)) = self
            .project
            .tracks
            .iter()
            .enumerate()
            .find_map(|(ti, t)| t.clips.iter().find(|c| c.id == id).map(|c| (ti, c.clone())))
        else {
            return;
        };
        if self.project.tracks[ti].locked {
            self.status = "Track is locked".into();
            return;
        }
        self.pause();
        self.push_undo();
        let gap = clip.duration;
        let removed_end = clip.end();
        let track = &mut self.project.tracks[ti];
        track.clips.retain(|c| c.id != id);
        for c in track.clips.iter_mut() {
            if c.start >= removed_end - 1e-6 {
                c.start = (c.start - gap).max(clip.start).max(0.0);
            }
        }
        self.selected_clip = None;
        self.selected_clips.retain(|&x| x != id);
        self.drag = None;
        self.status = "Ripple delete: gap closed".into();
        self.preview_rev = self.preview_rev.wrapping_add(1);
        let total = self.total_duration();
        if self.playhead > total {
            self.playhead = total;
        }
        self.auto_save();
    }

    /// 0.4.10: copy every selected clip together.
    pub(crate) fn copy_selected_many(&mut self) {
        let ids = self.selection_ids();
        if ids.is_empty() {
            return;
        }
        let mut clips: Vec<Clip> = ids.iter().filter_map(|id| self.project.clip(*id).cloned()).collect();
        if clips.len() <= 1 {
            if let Some(c) = clips.pop() {
                self.clip_clipboard = Some(c);
            }
            self.multi_clipboard.clear();
            self.status = "Clip copied".into();
            return;
        }
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        self.multi_clipboard = clips;
        self.clip_clipboard = None;
        self.status = format!("{} clips copied", self.multi_clipboard.len());
    }

    /// 0.4.10: paste the multi clip clipboard at the playhead as one block.
    fn paste_multi(&mut self) -> bool {
        if self.multi_clipboard.is_empty() {
            return false;
        }
        let clips = self.multi_clipboard.clone();
        let base = clips.iter().map(|c| c.start).fold(f64::INFINITY, f64::min);
        self.pause();
        self.push_undo();
        let mut new_ids = Vec::new();
        for c in &clips {
            let want = if self.project.asset(c.asset_id).map(|a| a.kind) == Some(TrackKind::Audio) {
                TrackKind::Audio
            } else {
                TrackKind::Video
            };
            let Some(track) = self.project.tracks.iter().position(|t| t.kind == want && !t.locked) else {
                continue;
            };
            let at = (self.playhead + (c.start - base)).max(0.0);
            if let Some(id) = self.project.add_clip_copy(c, track, at) {
                new_ids.push(id);
            }
        }
        if new_ids.is_empty() {
            self.undo.pop();
            return true;
        }
        self.selected_clip = new_ids.last().copied();
        self.selected_clips = new_ids.clone();
        self.selected_overlay = None;
        self.drag = None;
        self.status = format!("{} clips pasted", new_ids.len());
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
        true
    }

    pub(crate) fn delete_selected(&mut self) {
        let Some(id) = self.selected_clip else {
            self.status = "Select a clip first.".into();
            return;
        };
        self.pause();
        if self.project.clip_locked(id) {
            self.status = "Track is locked".into();
            return;
        }
        let mut ids = self.selection_ids();
        if !ids.contains(&id) {
            ids.push(id);
        }
        self.push_undo();
        let mut removed = 0usize;
        for cid in ids {
            if self.project.clip_locked(cid) {
                continue;
            }
            if self.project.remove_clip(cid).is_some() {
                removed += 1;
            }
        }
        if removed > 0 {
            self.selected_clip = None;
            self.selected_clips.clear();
            self.drag = None;
            self.status = if removed > 1 { format!("Deleted {removed} clips") } else { "Deleted clip".into() };
            self.preview_rev = self.preview_rev.wrapping_add(1);
            let total = self.total_duration();
            if self.playhead > total {
                self.playhead = total;
            }
            self.auto_save();
        } else {
            self.undo.pop();
        }
    }

    pub(crate) fn nudge_playhead(&mut self, delta: f64) {
        self.seek(self.playhead + delta);
    }

    /// Copy a clip to the in-app clipboard (no system clipboard, no files).
    /// 0.4.8: copy every Video, Speed, Animation, Adjust, Mask and Remove
    /// colour value of a clip. Audio, timing and transition values stay out.
    fn apply_clip_settings(dst: &mut Clip, src: &Clip) {
        dst.scale = src.scale;
        dst.pos_x = src.pos_x;
        dst.pos_y = src.pos_y;
        dst.rotation = src.rotation;
        dst.opacity = src.opacity;
        dst.blend = src.blend;
        dst.fit = src.fit;
        dst.reverse = src.reverse;
        dst.crop_on = src.crop_on;
        dst.crop_x = src.crop_x;
        dst.crop_y = src.crop_y;
        dst.crop_w = src.crop_w;
        dst.crop_h = src.crop_h;
        dst.rotate90 = src.rotate90;
        dst.flip_h = src.flip_h;
        dst.flip_v = src.flip_v;
        dst.brightness = src.brightness;
        dst.contrast = src.contrast;
        dst.saturation = src.saturation;
        dst.blur = src.blur;
        dst.key_mode = src.key_mode;
        dst.key_color = src.key_color;
        dst.key_tolerance = src.key_tolerance;
        dst.key_feather = src.key_feather;
        dst.key_spill = src.key_spill;
        dst.key_shrink = src.key_shrink;
        dst.mask_shape = src.mask_shape;
        dst.mask_x = src.mask_x;
        dst.mask_y = src.mask_y;
        dst.mask_w = src.mask_w;
        dst.mask_h = src.mask_h;
        dst.mask_feather = src.mask_feather;
        dst.mask_rot = src.mask_rot;
        dst.mask_invert = src.mask_invert;
        dst.adjust_exposure = src.adjust_exposure;
        dst.adjust_highlights = src.adjust_highlights;
        dst.adjust_shadows = src.adjust_shadows;
        dst.adjust_temp = src.adjust_temp;
        dst.adjust_tint = src.adjust_tint;
        dst.adjust_sharpen = src.adjust_sharpen;
        dst.adjust_vignette = src.adjust_vignette;
        dst.color_curves = src.color_curves;
        dst.speed = src.speed;
        dst.speed_curve = src.speed_curve;
        dst.speed_ramp = src.speed_ramp;
        dst.speed_points = src.speed_points.clone();
        dst.pitch_speed = src.pitch_speed;
        dst.anim_in = src.anim_in;
        dst.anim_out = src.anim_out;
        dst.anim_loop = src.anim_loop;
        dst.anim_dur_in = src.anim_dur_in;
        dst.anim_dur_out = src.anim_dur_out;
        dst.anim_dur_loop = src.anim_dur_loop;
        dst.anim_ease_in = src.anim_ease_in;
        dst.anim_ease_out = src.anim_ease_out;
        dst.anim_ease_loop = src.anim_ease_loop;
        dst.effect_id = src.effect_id;
        dst.effect_intensity = src.effect_intensity;
        dst.effect_speed = src.effect_speed;
        dst.filter_id = src.filter_id;
        dst.filter_strength = src.filter_strength;
    }

    pub(crate) fn copy_clip_settings(&mut self, id: u64) {
        if let Some(c) = self.project.clip(id).cloned() {
            self.settings_clipboard = Some(c);
            self.status = "Clip settings copied".into();
        }
    }

    pub(crate) fn paste_clip_settings(&mut self, id: u64) {
        let Some(src) = self.settings_clipboard.clone() else {
            self.status = "Copy settings from a clip first".into();
            return;
        };
        self.push_undo();
        if let Some(c) = self.project.clip_mut(id) {
            Self::apply_clip_settings(c, &src);
            self.status = "Clip settings pasted".into();
            self.after_clip_live_edit();
        }
    }

    /// 0.4.8: move a video clip's sound to a new audio clip on an audio track
    /// below. The video clip is left silent.
    pub(crate) fn extract_audio_from_clip(&mut self, cid: u64) {
        self.pause();
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else { return };
        if !asset.has_audio || asset.kind != TrackKind::Video {
            self.status = "This clip has no sound to detach".into();
            return;
        }
        self.push_undo();
        let audio_asset = Asset {
            id: 0,
            name: format!("{} audio", asset.name),
            path: asset.path.clone(),
            kind: TrackKind::Audio,
            duration: asset.duration,
            width: 0,
            height: 0,
            fps: 0.0,
            has_audio: true,
            cache_key: format!("{}::audio", asset.cache_key),
            is_image: false,
        };
        let aid = self.project.add_asset(audio_asset);
        // Find a free audio track at this time, or add a new audio track.
        let mut chosen: Option<usize> = None;
        for (ti, t) in self.project.tracks.iter().enumerate() {
            if t.kind != TrackKind::Audio || t.hidden || t.locked {
                continue;
            }
            let free = !t.clips.iter().any(|c| {
                clip.start < c.end() - 1e-6 && clip.start + clip.duration > c.start + 1e-6
            });
            if free {
                chosen = Some(ti);
                break;
            }
        }
        let ti = chosen.unwrap_or_else(|| self.project.add_track(TrackKind::Audio));
        let Some(nid) = self.project.add_clip(ti, aid, clip.start, clip.in_point, clip.duration, clip.volume) else {
            self.undo.pop();
            self.status = "Could not find a free audio track".into();
            return;
        };
        let mut nc = clip.clone();
        nc.id = nid;
        nc.asset_id = aid;
        nc.muted = false;
        nc.transition_in = 0;
        // Keep volume keys, fades, Ducking, speed curve and audio effects.
        if let Some(track) = self.project.tracks.get_mut(ti) {
            if let Some(slot) = track.clips.iter_mut().find(|c| c.id == nid) {
                nc.start = clip.start;
                nc.in_point = clip.in_point;
                nc.duration = clip.duration;
                *slot = nc;
            }
        }
        // The video clip goes silent and keeps only its picture, motion keys
        // (volume keys are now on the audio clip) and visual fades.
        if let Some(v) = self.project.clip_mut(cid) {
            v.muted = true;
            v.volume = 0.0;
            v.duck = false;
            v.audio_fade_in = 0.0;
            v.audio_fade_out = 0.0;
            for k in v.keyframes.iter_mut() {
                k.volume = 0.0;
            }
        }
        self.selected_clip = Some(nid);
        self.selected_track = Some(ti);
        self.status = "Audio detached to a new audio clip".into();
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.sync_audio_if_playing();
        self.auto_save();
    }

    /// 0.4.8: save the current text style as a reusable preset.
    pub(crate) fn save_text_preset(&mut self, oid: u64) {
        let Some(ov) = self.project.overlay(oid).cloned() else { return };
        if ov.kind != OverlayKind::Text {
            return;
        }
        let mut p = ov;
        p.id = 0;
        p.keyframes.clear();
        self.my_text_presets.push(p);
        let n = self.my_text_presets.len();
        self.status = format!("Saved to My presets ({n})");
    }

    pub(crate) fn copy_clip(&mut self, id: u64) {
        if let Some(clip) = self.project.clip(id).cloned() {
            self.clip_clipboard = Some(clip);
            self.status = "Clip copied".into();
        }
    }

    /// Paste the copied clip at the playhead on a track of the same kind.
    pub(crate) fn paste_clip(&mut self) {
        self.pause();
        if self.paste_multi() {
            return;
        }
        let Some(clip) = self.clip_clipboard.clone() else {
            self.status = "Copy a clip first".into();
            return;
        };
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else {
            return;
        };
        let want = if asset.kind == TrackKind::Audio {
            TrackKind::Audio
        } else {
            TrackKind::Video
        };
        let track = self
            .selected_track
            .filter(|&t| {
                self.project
                    .tracks
                    .get(t)
                    .map(|tr| tr.kind == want && !tr.locked)
                    .unwrap_or(false)
            })
            .or_else(|| self.project.tracks.iter().position(|t| t.kind == want && !t.locked));
        let Some(track) = track else {
            self.status = "Add a track of this kind first".into();
            return;
        };
        self.push_undo();
        match self.project.add_clip_copy(&clip, track, self.playhead) {
            Some(id) => {
                self.selected_clip = Some(id);
                self.selected_track = Some(track);
                self.selected_overlay = None;
                self.drag = None;
                self.status = "Clip pasted".into();
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.auto_save();
            }
            None => {
                self.undo.pop();
            }
        }
    }

    /// Duplicate a clip right after itself.
    pub(crate) fn duplicate_clip(&mut self, id: u64) {
        self.pause();
        if self.project.clip_locked(id) {
            self.status = "Track is locked".into();
            return;
        }
        self.push_undo();
        match self.project.duplicate_clip(id) {
            Some(new_id) => {
                self.selected_clip = Some(new_id);
                self.selected_overlay = None;
                self.drag = None;
                self.status = "Clip duplicated".into();
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.auto_save();
            }
            None => {
                self.undo.pop();
            }
        }
    }

    /// Mute or unmute a clip's own audio.
    pub(crate) fn toggle_clip_mute(&mut self, id: u64) {
        if self.project.clip_locked(id) {
            self.status = "Track is locked".into();
            return;
        }
        let muted = self.project.clip(id).map(|c| c.muted).unwrap_or(false);
        self.edit_clip(id, |c| c.muted = !muted);
        self.status = if muted { "Clip audio on" } else { "Clip audio muted" }.into();
    }

    /// Fit (true) or Fill (false) for one video or photo clip.
    pub(crate) fn set_clip_fit(&mut self, cid: u64, fit: bool) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        self.edit_clip(cid, |c| c.fit = fit);
        self.status = if fit { "Fit: whole picture with bars".into() } else { "Fill: covers the frame".into() };
    }

    /// Reverse or un-reverse one clip (picture and own audio).
    pub(crate) fn toggle_clip_reverse(&mut self, cid: u64) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        let rev = self.project.clip(cid).map(|c| c.reverse).unwrap_or(false);
        self.edit_clip(cid, |c| c.reverse = !rev);
        self.status = if rev { "Reverse off".into() } else { "Reverse on".into() };
    }

    /// Make a 3 second still clip from the video frame at the playhead and
    /// place it right after the source clip on the same track.
    pub(crate) fn freeze_frame(&mut self) {
        self.pause();
        let Some(cid) = self.selected_clip else {
            self.status = "Select a video clip first.".into();
            return;
        };
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else { return };
        if asset.is_image || asset.kind != TrackKind::Video {
            self.status = "Freeze frame needs a video clip.".into();
            return;
        }
        let local = (self.playhead - clip.start).clamp(0.0, clip.duration.max(0.01));
        let mut offset = dogcut_core::tools::source_offset_for_local(&clip, local);
        if clip.reverse {
            offset = (clip.source_span() - offset).clamp(0.0, clip.source_span());
        }
        let t_src = (clip.in_point + offset).clamp(0.0, (asset.duration - 0.05).max(0.0));
        let dir = self.cache_dir.join("freeze");
        if std::fs::create_dir_all(&dir).is_err() {
            self.status = "Could not create the freeze folder.".into();
            return;
        }
        let file = dir.join(format!("freeze-{}-{:07}.png", cid, (t_src * 1000.0).round() as i64));
        let mut cmd = dogcut_core::process::hidden_command(&self.tools.ffmpeg);
        cmd.arg("-y")
            .arg("-hide_banner")
            .arg("-v")
            .arg("error")
            .arg("-ss")
            .arg(format!("{t_src:.3}"))
            .arg("-i")
            .arg(&asset.path)
            .arg("-frames:v")
            .arg("1")
            .arg(&file)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let ok = cmd
            .spawn()
            .and_then(|mut c| c.wait())
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok || !file.is_file() {
            self.status = "Could not read the video frame.".into();
            return;
        }
        let mut img_asset = match prepare_asset(&self.tools, &self.cache_dir, &file) {
            Ok(a) => a,
            Err(e) => {
                self.status = format!("Freeze frame failed: {e}");
                return;
            }
        };
        img_asset.name = format!("Freeze {:.1}s", t_src);
        img_asset.duration = 3.0;
        img_asset.width = (asset.width & !1).max(2);
        img_asset.height = (asset.height & !1).max(2);
        self.push_undo();
        let aid = self.project.add_asset(img_asset);
        match self.project.add_freeze_copy(cid, aid, 3.0) {
            Some(new_id) => {
                self.selected_clip = Some(new_id);
                self.selected_overlay = None;
                self.drag = None;
                self.status = "Freeze frame added".into();
                self.preview_rev = self.preview_rev.wrapping_add(1);
                self.dirty = true;
                self.auto_save();
            }
            None => {
                self.undo.pop();
                self.status = "Could not place the freeze frame.".into();
            }
        }
    }

    /// Toggle a track state: 0 = hide, 1 = lock, 2 = mute.
    pub(crate) fn toggle_track(&mut self, ti: usize, what: u8) {
        self.pause();
        let Some(track) = self.project.tracks.get(ti) else { return };
        let (name, hidden, locked, muted) = (track.name.clone(), track.hidden, track.locked, track.muted);
        self.push_undo();
        let Some(track) = self.project.tracks.get_mut(ti) else {
            self.undo.pop();
            return;
        };
        let msg = match what {
            0 => {
                track.hidden = !hidden;
                if track.hidden { format!("{name}: hidden") } else { format!("{name}: shown") }
            }
            1 => {
                track.locked = !locked;
                if track.locked { format!("{name}: locked") } else { format!("{name}: unlocked") }
            }
            _ => {
                track.muted = !muted;
                if track.muted { format!("{name}: muted") } else { format!("{name}: sound on") }
            }
        };
        self.status = msg;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.drag = None;
        self.auto_save();
    }

    /// Value for a fade handle drag: `dt` is the pointer move in seconds.
    /// Fade in grows to the right, fade out grows to the left, and both stop
    /// at 45 percent of the clip length (the same cap the export uses).
    pub(crate) fn fade_drag_value(origin: f32, dt: f32, duration: f64, fade_in: bool) -> f32 {
        let maxf = (duration as f32 * 0.45).max(0.0);
        let raw = if fade_in { origin + dt } else { origin - dt };
        raw.clamp(0.0, maxf)
    }

    /// Change timeline zoom and keep the playhead in view. If the playhead
    /// was on screen it stays at the same screen position; if it was off
    /// screen the view scrolls to centre it.
    pub(crate) fn set_timeline_zoom(&mut self, new_zoom: f32) {
        let nz = new_zoom.clamp(4.0, 120.0);
        let cw = if self.tl_content == Rect::NOTHING {
            (self.last_timeline_width - 40.0).max(120.0)
        } else {
            self.tl_content.width().max(120.0)
        };
        let play_x = self.playhead as f32 * self.zoom - self.scroll_x;
        let mut sx = self.playhead as f32 * nz - play_x;
        if play_x < 0.0 || play_x > cw {
            sx = self.playhead as f32 * nz - cw * 0.5;
        }
        let total = self.total_duration() as f32;
        let max_scroll = ((total + 10.0) * nz - cw).max(0.0);
        self.scroll_x = sx.clamp(0.0, max_scroll);
        self.zoom = nz;
        self.fit_pending = false;
    }

    /// Add a keyframe at the playhead with the values shown there, or remove
    /// the keyframe that is already there.
    pub(crate) fn toggle_clip_keyframe(&mut self, cid: u64, at: Option<f64>) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        let Some(clip) = self.project.clip(cid) else { return };
        let local = match at {
            Some(v) => v,
            None => self.playhead - clip.start,
        };
        if local < -0.001 || local > clip.duration + 0.001 {
            self.status = "Move the playhead over the clip to add a keyframe.".into();
            return;
        }
        let local = local.clamp(0.0, clip.duration.max(0.0));
        self.push_undo();
        let removed = self
            .project
            .clip_mut(cid)
            .map(|c| c.remove_keyframe_at(local))
            .unwrap_or(false);
        if removed {
            self.status = "Keyframe removed".into();
        } else {
            if let Some(c) = self.project.clip_mut(cid) {
                c.set_keyframe_at(local);
            }
            self.status = format!("Keyframe added at {:.2}s", self.playhead);
        }
        self.after_clip_live_edit();
    }

    /// Add (or update) a keyframe at `local` seconds and change one value on it.
    pub(crate) fn update_clip_keyframe(
        &mut self,
        cid: u64,
        local: f64,
        f: impl FnOnce(&mut dogcut_core::model::ClipKeyframe),
    ) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        if let Some(c) = self.project.clip_mut(cid) {
            let t = local.clamp(0.0, c.duration.max(0.0));
            let i = c.set_keyframe_at(t);
            if let Some(k) = c.keyframes.get_mut(i) {
                f(k);
            }
        }
        self.after_clip_live_edit();
    }

    pub(crate) fn remove_clip_keyframe(&mut self, cid: u64, local: f64) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        self.push_undo();
        let removed = self
            .project
            .clip_mut(cid)
            .map(|c| c.remove_keyframe_at(local))
            .unwrap_or(false);
        if removed {
            self.after_clip_live_edit();
            self.status = "Keyframe removed".into();
        } else {
            self.undo.pop();
        }
    }

    pub(crate) fn clear_clip_keyframes(&mut self, cid: u64) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        self.push_undo();
        if let Some(c) = self.project.clip_mut(cid) {
            c.keyframes.clear();
        }
        self.after_clip_live_edit();
        self.status = "Keyframes cleared".into();
    }

    /// Turn the crop box editor on or off for the selected clip.
    pub(crate) fn toggle_crop_mode(&mut self) {
        if self.crop_mode {
            self.confirm_crop();
            return;
        }
        let Some(cid) = self.selected_clip else {
            self.status = "Select a clip first.".into();
            return;
        };
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        let Some(asset) = self.project.clip(cid).and_then(|c| self.project.asset(c.asset_id)) else { return };
        if asset.kind != TrackKind::Video {
            self.status = "Crop needs a video or photo clip.".into();
            return;
        }
        self.pause();
        self.crop_before = Some(self.project.clone());
        if let Some(c) = self.project.clip_mut(cid) {
            c.crop_w = c.crop_w.clamp(0.1, 1.0);
            c.crop_h = c.crop_h.clamp(0.1, 1.0);
            c.crop_x = c.crop_x.clamp(0.0, 1.0 - c.crop_w);
            c.crop_y = c.crop_y.clamp(0.0, 1.0 - c.crop_h);
        }
        self.crop_mode = true;
        self.crop_corner = None;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = "Drag the corners. Click the check to apply or the X to cancel.".into();
    }

    pub(crate) fn confirm_crop(&mut self) {
        if !self.crop_mode {
            return;
        }
        self.crop_mode = false;
        self.crop_corner = None;
        if let Some(cid) = self.selected_clip {
            let full = self
                .project
                .clip(cid)
                .map(|c| c.crop_x <= 0.001 && c.crop_y <= 0.001 && c.crop_w >= 0.999 && c.crop_h >= 0.999)
                .unwrap_or(true);
            if let Some(c) = self.project.clip_mut(cid) {
                c.crop_on = !full;
            }
        }
        if let Some(before) = self.crop_before.take() {
            if self.undo.len() >= 50 {
                self.undo.remove(0);
            }
            self.undo.push(before);
            self.redo.clear();
        }
        self.after_clip_live_edit();
        self.status = "Crop applied".into();
    }

    pub(crate) fn cancel_crop(&mut self) {
        if !self.crop_mode {
            return;
        }
        self.crop_mode = false;
        self.crop_corner = None;
        if let Some(before) = self.crop_before.take() {
            self.project = before;
        }
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.status = "Crop cancelled".into();
    }

    /// Rotate the selected clip a quarter turn. `right` turns clockwise.
    pub(crate) fn rotate_clip90(&mut self, cid: u64, right: bool) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        self.edit_clip(cid, |c| {
            c.rotate90 = if right { (c.rotate90 + 1) % 4 } else { (c.rotate90 + 3) % 4 };
        });
        self.status = if right { "Rotated 90 right".into() } else { "Rotated 90 left".into() };
    }

    pub(crate) fn flip_clip(&mut self, cid: u64, horizontal: bool) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        self.edit_clip(cid, |c| {
            if horizontal {
                c.flip_h = !c.flip_h;
            } else {
                c.flip_v = !c.flip_v;
            }
        });
        self.status = if horizontal { "Flipped horizontal".into() } else { "Flipped vertical".into() };
    }

    pub(crate) fn reset_clip_xform(&mut self, cid: u64) {
        if self.project.clip_locked(cid) {
            self.status = "Track is locked".into();
            return;
        }
        self.edit_clip(cid, |c| {
            c.crop_on = false;
            c.crop_x = 0.0;
            c.crop_y = 0.0;
            c.crop_w = 1.0;
            c.crop_h = 1.0;
            c.rotate90 = 0;
            c.flip_h = false;
            c.flip_v = false;
        });
        self.status = "Crop, rotate and flip reset".into();
    }

    pub(crate) fn fit_timeline(&mut self) {
        let total = self.total_duration();
        let width = (self.last_timeline_width - 40.0).max(100.0);
        self.zoom = ((width - 20.0) / (total.max(2.0) as f32 + 1.0)).clamp(2.0, 120.0);
        self.scroll_x = 0.0;
    }

    pub(crate) fn display_tracks(&self) -> Vec<usize> {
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

    pub(crate) fn snap_points(&self, ignore: Option<u64>) -> Vec<f64> {
        // Timeline start, playhead, timeline end and every clip edge.
        let mut pts = vec![0.0, self.playhead, self.total_duration()];
        for track in &self.project.tracks {
            for c in &track.clips {
                if Some(c.id) == ignore {
                    continue;
                }
                pts.push(c.start);
                pts.push(c.end());
            }
        }
        if self.snap_beats {
            pts.extend(self.project.beats.iter().copied());
        }
        pts
    }

    pub(crate) fn snap_value(&self, value: f64, ignore: Option<u64>) -> Option<f64> {
        let threshold = 8.0 / self.zoom.max(0.1) as f64;
        let mut best: Option<(f64, f64)> = None;
        let mut pts = self.snap_points(ignore);
        if self.snap_beats && !self.snap {
            // Only beat markers snap when normal Snap is off.
            pts.retain(|p| self.project.beats.iter().any(|b| (b - p).abs() < 1e-9));
        }
        for p in pts {
            let d = (value - p).abs();
            if d <= threshold && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((p, d));
            }
        }
        best.map(|(p, _)| p)
    }

    pub(crate) fn set_tool_tab(&mut self, tab: ToolTab) {
        if self.active_tab == tab && self.tool_panel_visible {
            // Clicking the active tool again closes its panel.
            self.tool_panel_visible = false;
        } else {
            self.active_tab = tab;
            self.tool_panel_visible = true;
        }
    }

    // ------------------------------------------------------------------
    // Removal tools
    // ------------------------------------------------------------------

    /// Start picking a key colour from the preview. The next click on the
    /// preview stores that pixel as the clip colour.
    pub(crate) fn begin_pick_color(&mut self) {
        if self.selected_clip.is_none() {
            self.status = "Select a clip on the timeline first.".into();
            return;
        }
        self.pause();
        self.pick_color_mode = true;
        self.box_draw_mode = false;
        self.box_drag_start = None;
        self.preview_frame = None;
        self.preview_key = (u64::MAX, u64::MAX);
        self.preview_worker.pending_key = None;
        self.status = "Click a pixel in the preview to pick the key colour.".into();
    }

    pub(crate) fn finish_pick_color(&mut self, rgb: [u8; 3]) {
        let mode = if self.active_tab == ToolTab::GreenScreen {
            KeyMode::Chroma
        } else {
            KeyMode::Color
        };
        self.pick_color_mode = false;
        self.preview_frame = None;
        if let Some(cid) = self.selected_clip {
            self.edit_clip(cid, |c| {
                c.key_mode = mode;
                c.key_color = rgb;
            });
            self.status = format!("Key colour picked: R {} G {} B {}", rgb[0], rgb[1], rgb[2]);
        }
    }

    pub(crate) fn begin_draw_box(&mut self) {
        self.pause();
        self.box_draw_mode = true;
        self.pick_color_mode = false;
        self.box_drag_start = None;
        self.box_before = None;
        self.status = "Drag on the preview to draw the watermark box.".into();
    }

    pub(crate) fn begin_box_drag(&mut self, p: (f32, f32)) {
        self.pause();
        self.box_before = Some(self.project.clone());
        self.box_drag_start = Some((p.0.clamp(0.0, 1.0), p.1.clamp(0.0, 1.0)));
        self.apply_box_drag(self.box_drag_start.unwrap());
    }

    pub(crate) fn apply_box_drag(&mut self, cur: (f32, f32)) {
        let Some((sx, sy)) = self.box_drag_start else { return };
        let cx = cur.0.clamp(0.0, 1.0);
        let cy = cur.1.clamp(0.0, 1.0);
        let x = sx.min(cx);
        let y = sy.min(cy);
        let bw = (sx.max(cx) - x).max(0.03).min(1.0 - x);
        let bh = (sy.max(cy) - y).max(0.03).min(1.0 - y);
        self.project.watermark_box = [x, y, bw, bh];
        self.project.watermark_enabled = true;
        if self.project.watermark_mode == WatermarkMode::Off {
            self.project.watermark_mode = WatermarkMode::Delogo;
        }
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
    }

    pub(crate) fn finish_box_drag(&mut self) {
        if self.box_drag_start.take().is_some() {
            if let Some(before) = self.box_before.take() {
                if self.undo.len() >= 50 {
                    self.undo.remove(0);
                }
                self.undo.push(before);
                self.redo.clear();
            }
            self.box_draw_mode = false;
            self.auto_save();
            self.status = "Watermark box set. The same box is reused on every frame.".into();
        }
    }

    pub(crate) fn edit_watermark(&mut self, f: impl FnOnce(&mut Project)) {
        self.push_undo();
        f(&mut self.project);
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// Trim quiet parts from the selected audio or video clip below the
    /// threshold. Plain RMS loudness math on the cached PCM audio.
    pub(crate) fn remove_silent_parts(&mut self) {
        self.pause();
        let Some(cid) = self.selected_clip else {
            self.status = "Select an audio or video clip on the timeline first.".into();
            return;
        };
        let Some(clip) = self.project.clip(cid).cloned() else { return };
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else { return };
        if !asset.has_audio {
            self.status = "This clip has no audio to check.".into();
            return;
        }
        if !self.bank.contains_key(&asset.id) {
            self.load_audio_for(asset.id);
        }
        let Some(wav) = self.bank.get(&asset.id).cloned() else {
            self.status = "Audio cache is not ready for this clip.".into();
            return;
        };
        let threshold = self.silence_threshold_db;
        let src_start = clip.in_point;
        let src_end = (clip.in_point + clip.source_span()).min(wav.frames as f64 / wav.sample_rate.max(1) as f64);
        if src_end <= src_start + 0.05 {
            self.status = "Clip is too short to check.".into();
            return;
        }
        let segs = find_sound_segments(&wav, src_start, src_end, threshold);
        let total_kept: f64 = segs.iter().map(|(s, e)| e - s).sum();
        let span = src_end - src_start;
        if segs.is_empty() || span - total_kept < 0.08 {
            self.status = format!("No silent parts found below {threshold:.0} dB in this clip.");
            return;
        }
        self.push_undo();
        match self.project.replace_with_sound_segments(cid, &segs) {
            Some((_removed_src, removed_tl, first)) => {
                self.selected_clip = Some(first);
                self.dirty = true;
                self.preview_rev = self.preview_rev.wrapping_add(1);
                let total = self.total_duration();
                if self.playhead > total {
                    self.playhead = total;
                }
                self.sync_audio_if_playing();
                self.auto_save();
                self.status = format!("Removed {:.2} s of silent parts below {:.0} dB.", removed_tl, threshold);
            }
            None => {
                self.undo.pop();
                self.status = "Could not trim this clip.".into();
            }
        }
    }

    /// Change clip speed and keep the source span. The clip length changes so
    /// the same source frames are played faster or slower.
    pub(crate) fn apply_speed(&mut self, clip_id: u64, new_speed: f32) {
        let new_speed = new_speed.clamp(0.1, 10.0);
        let Some(clip) = self.project.clip(clip_id).cloned() else { return };
        if (clip.speed - new_speed).abs() < 0.001 {
            return;
        }
        let Some(asset) = self.project.asset(clip.asset_id).cloned() else { return };
        let span = (clip.duration * clip.speed.max(0.01) as f64).min((asset.duration - clip.in_point).max(0.05));
        let mut new_dur = span / new_speed as f64;
        if let Some((ti, _)) = self.project.locate_clip(clip_id) {
            let next_start = self.project.tracks[ti]
                .clips
                .iter()
                .filter(|c| c.id != clip_id && c.start >= clip.start - 1e-6)
                .map(|c| c.start)
                .filter(|s| *s >= clip.start + 0.05)
                .fold(f64::INFINITY, f64::min);
            if new_dur > next_start - clip.start - 0.01 {
                new_dur = (next_start - clip.start - 0.01).max(0.0);
            }
        }
        if new_dur < 0.1 {
            self.status = "No room to change speed here.".into();
            return;
        }
        self.push_undo();
        if let Some(c) = self.project.clip_mut(clip_id) {
            c.speed = new_speed;
            // Keep the original voice pitch for speed changes.
            c.pitch_speed = false;
            c.duration = new_dur;
            c.fade_in = c.fade_in.min((new_dur * 0.45) as f32);
            c.fade_out = c.fade_out.min((new_dur * 0.45) as f32);
        }
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.sync_audio_if_playing();
        self.auto_save();
    }

    pub(crate) fn add_text_overlay(&mut self, kind: OverlayKind) {
        self.pause();
        let start = self.playhead.min(self.total_duration());
        let remaining = (self.total_duration() - start).max(0.0);
        let duration = if remaining > 0.2 { remaining.min(3.0) } else { 3.0 };
        self.push_undo();
        let (text, shape, x, y, size) = match kind {
            OverlayKind::Text => ("Your text".to_string(), StickerShape::Circle, 0.5, 0.5, 0.085),
            OverlayKind::Caption => ("Caption".to_string(), StickerShape::Circle, 0.5, 0.88, 0.055),
            OverlayKind::Sticker => (String::new(), StickerShape::Circle, 0.5, 0.45, 0.22),
        };
        let oid = self
            .project
            .add_overlay(kind, text, shape, start, duration, x, y, size);
        self.selected_overlay = Some(oid);
        self.selected_clip = None;
        self.selected_track = None;
        self.status = match kind {
            OverlayKind::Text => "Added text".into(),
            OverlayKind::Caption => "Added caption".into(),
            OverlayKind::Sticker => "Added sticker".into(),
        };
        self.dirty = true;
        self.auto_save();
    }

    pub(crate) fn add_sticker_overlay(&mut self, shape: StickerShape) {
        self.pause();
        let start = self.playhead.min(self.total_duration());
        let remaining = (self.total_duration() - start).max(0.0);
        let duration = if remaining > 0.2 { remaining.min(3.0) } else { 3.0 };
        self.push_undo();
        let avatar = matches!(
            shape,
            StickerShape::AvatarRound | StickerShape::AvatarCat | StickerShape::AvatarBot | StickerShape::AvatarStar
        );
        let size = if avatar { 0.30 } else { 0.22 };
        let oid = self
            .project
            .add_overlay(OverlayKind::Sticker, "", shape, start, duration, 0.5, 0.42, size);
        self.selected_overlay = Some(oid);
        self.selected_clip = None;
        self.status = if avatar { "Added avatar overlay (plain code drawing, no AI model)".into() } else { "Added sticker".into() };
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// 0.3.3: add one vector sticker at the playhead as an overlay clip. It
    /// behaves like a text clip (drag, scale, rotate, opacity, keyframes,
    /// animation presets). New stickers take the current tint.
    pub(crate) fn add_sticker_id(&mut self, sticker_id: u16) {
        self.pause();
        let Some(def) = dogcut_core::stickers::sticker(sticker_id) else { return };
        let start = self.playhead.min(self.total_duration());
        let remaining = (self.total_duration() - start).max(0.0);
        let duration = if remaining > 0.2 { remaining.min(3.0) } else { 3.0 };
        self.push_undo();
        let oid = self
            .project
            .add_overlay(OverlayKind::Sticker, "", StickerShape::Circle, start, duration, 0.5, 0.42, 0.26);
        let (tint, amt) = (self.sticker_tint, self.sticker_tint_amt);
        if let Some(o) = self.project.overlay_mut(oid) {
            o.sticker = sticker_id;
            o.tint = tint;
            o.tint_amount = amt;
        }
        self.selected_overlay = Some(oid);
        self.selected_clip = None;
        self.selected_track = None;
        self.status = format!("Added sticker: {}", def.name);
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// 0.3.3: add a manual caption at the playhead. It copies the style of the
    /// last caption so all captions stay consistent.
    pub(crate) fn add_caption_overlay(&mut self, text: String) {
        self.pause();
        let default_caption_style = self.project.caption_style.clamp(1, 8);
        let start = self.playhead.min(self.total_duration());
        let remaining = (self.total_duration() - start).max(0.0);
        let duration = if remaining > 0.2 { remaining.min(3.0) } else { 3.0 };
        let style_src = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Caption)
            .max_by(|a, b| a.start.total_cmp(&b.start))
            .cloned();
        self.push_undo();
        let oid = self
            .project
            .add_overlay(OverlayKind::Caption, text, StickerShape::Circle, start, duration, 0.5, 0.88, 0.055);
        if let Some(src) = style_src {
            if let Some(o) = self.project.overlay_mut(oid) {
                o.font_path = src.font_path;
                o.font_name = src.font_name;
                o.size = src.size;
                o.color = src.color;
                o.bold = src.bold;
                o.italic = src.italic;
                o.underline = src.underline;
                o.case_mode = src.case_mode;
                o.align = src.align;
                o.stroke_enabled = src.stroke_enabled;
                o.stroke_width = src.stroke_width;
                o.stroke_color = src.stroke_color;
                o.bg_enabled = src.bg_enabled;
                o.bg_color = src.bg_color;
                o.bg_opacity = src.bg_opacity;
                o.bg_padding = src.bg_padding;
                o.bg_radius = src.bg_radius;
                o.glow_enabled = src.glow_enabled;
                o.glow_color = src.glow_color;
                o.glow_radius = src.glow_radius;
                o.x = src.x;
                o.y = src.y;
                o.caption_style = src.caption_style;
                o.caption_two_lines = src.caption_two_lines;
            }
        } else if let Some(o) = self.project.overlay_mut(oid) {
            dogcut_core::captions::apply_template(o, default_caption_style);
            // Templates reset position; keep the new caption at the chosen y.
            o.y = 0.88;
        }
        self.selected_overlay = Some(oid);
        self.selected_clip = None;
        self.selected_track = None;
        self.status = "Added caption".into();
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// 0.3.3: delete every caption on the overlay track as one undo step.
    pub(crate) fn delete_all_captions(&mut self) {
        let ids: Vec<u64> = self
            .project
            .overlays
            .iter()
            .filter(|o| o.kind == OverlayKind::Caption)
            .map(|o| o.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        self.push_undo();
        for id in &ids {
            self.project.remove_overlay(*id);
            if self.selected_overlay == Some(*id) {
                self.selected_overlay = None;
            }
        }
        self.status = format!("Deleted {} caption(s)", ids.len());
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// Right-click overlay menu actions (text, caption, sticker).
    pub(crate) fn copy_overlay(&mut self, id: u64) {
        if let Some(ov) = self.project.overlay(id).cloned() {
            self.overlay_clipboard = Some(ov);
            self.status = "Overlay copied".into();
        }
    }

    pub(crate) fn paste_overlay(&mut self) {
        self.pause();
        let Some(src) = self.overlay_clipboard.clone() else {
            self.status = "Copy an overlay first".into();
            return;
        };
        self.push_undo();
        let start = self.playhead.max(0.0);
        let id = self.project.add_overlay_copy(&src, start);
        self.selected_overlay = Some(id);
        self.selected_clip = None;
        self.selected_track = None;
        self.overlay_drag = None;
        self.status = "Overlay pasted".into();
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.dirty = true;
        self.auto_save();
    }

    pub(crate) fn duplicate_overlay(&mut self, id: u64) {
        self.pause();
        let Some(src) = self.project.overlay(id).cloned() else { return };
        self.push_undo();
        let start = src.end();
        let new_id = self.project.add_overlay_copy(&src, start);
        self.selected_overlay = Some(new_id);
        self.selected_clip = None;
        self.selected_track = None;
        self.overlay_drag = None;
        self.status = "Overlay duplicated".into();
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.dirty = true;
        self.auto_save();
    }

    pub(crate) fn open_overlay_editor(&mut self, id: u64) {
        let Some(ov) = self.project.overlay(id).cloned() else { return };
        self.selected_overlay = Some(id);
        self.selected_clip = None;
        self.selected_track = None;
        self.overlay_drag = None;
        self.active_tab = if ov.kind == OverlayKind::Sticker {
            ToolTab::Stickers
        } else if ov.kind == OverlayKind::Caption {
            ToolTab::Captions
        } else {
            ToolTab::Text
        };
        self.status = "Edit overlay".into();
    }

    pub(crate) fn remove_overlay(&mut self, id: u64) {
        self.push_undo();
        if self.project.remove_overlay(id).is_some() {
            if self.selected_overlay == Some(id) {
                self.selected_overlay = None;
            }
            if self.selected_join == Some(id) {
                self.selected_join = None;
            }
            let total = self.total_duration();
            if self.playhead > total {
                self.playhead = total;
            }
            self.status = "Removed overlay".into();
            self.preview_rev = self.preview_rev.wrapping_add(1);
            self.dirty = true;
            self.auto_save();
        } else {
            self.undo.pop();
        }
    }

    pub(crate) fn select_overlay(&mut self, id: Option<u64>) {
        self.selected_overlay = id;
        if id.is_some() {
            self.selected_clip = None;
            self.selected_track = None;
        }
    }

    // ------------------------------------------------------------------
    // 0.3.0: overlay text editing, keyframes, TTS, project card actions
    // ------------------------------------------------------------------

    /// Time inside an overlay at the playhead, in seconds from its start.
    pub(crate) fn overlay_local_time(&self, id: u64) -> f64 {
        let start = self.project.overlay(id).map(|o| o.start).unwrap_or(0.0);
        (self.playhead - start).max(0.0)
    }

    /// Change one overlay. Pushes an undo step when `push_undo` is true and
    /// refreshes the preview and the saved project file.
    pub(crate) fn edit_overlay(
        &mut self,
        id: u64,
        push_undo: bool,
        f: impl FnOnce(&mut dogcut_core::model::Overlay),
    ) {
        if push_undo {
            self.push_undo();
        }
        if let Some(o) = self.project.overlay_mut(id) {
            f(o);
        }
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
    }

    /// Add or remove a keyframe at the playhead, holding scale, position,
    /// rotation and opacity.
    pub(crate) fn toggle_overlay_keyframe(&mut self, id: u64) {
        let t = self.overlay_local_time(id);
        self.push_undo();
        let mut added = true;
        if let Some(o) = self.project.overlay_mut(id) {
            if o.remove_keyframe_at(t) {
                added = false;
            } else {
                o.add_keyframe(t);
            }
        }
        self.dirty = true;
        self.preview_rev = self.preview_rev.wrapping_add(1);
        self.auto_save();
        self.status = if added {
            format!("Keyframe added at {:.2}s", self.playhead)
        } else {
            format!("Keyframe removed at {:.2}s", self.playhead)
        };
    }

    /// Create an offline voice WAV on a worker thread, then import it on the
    /// audio track at `place_at` timeline seconds.
    pub(crate) fn start_tts(&mut self, text: String, voice_id: Option<String>, place_at: f64) {
        if self.tts_busy {
            return;
        }
        if !crate::tts::available() {
            self.tts_msg = "Text to speech uses the built-in Windows voices. It is only available on Windows.".into();
            return;
        }
        self.tts_wav_counter += 1;
        let dir = self.cache_dir.join("tts");
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.join(format!("voice-{}.wav", self.tts_wav_counter));
        let _ = std::fs::remove_file(&out);
        let (tx, rx) = mpsc::channel();
        self.tts_rx = Some(rx);
        self.tts_busy = true;
        self.tts_msg = "Making voice...".into();
        self.tts_place_at = Some(place_at.max(0.0));
        let rate = self.tts_rate;
        std::thread::spawn(move || {
            let res = crate::tts::synthesize(&text, voice_id.as_deref(), rate, &out).map(|_| out);
            let _ = tx.send(res);
        });
    }

    pub(crate) fn poll_tts(&mut self) {
        let msg = self.tts_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(res) = msg {
            self.tts_rx = None;
            self.tts_busy = false;
            match res {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    self.tts_msg = format!("Voice ready. Adding {name}.");
                    self.queue_import(vec![path]);
                }
                Err(e) => {
                    self.tts_msg = e;
                    self.tts_place_at = None;
                }
            }
        }
    }

    /// Open the project folder in Explorer with the project file selected.
    /// Explorer is a GUI program and is started hidden (no console window).
    pub(crate) fn reveal_in_folder(&mut self, path: &Path) {
        #[cfg(windows)]
        {
            let arg = format!("/select,{}", path.to_string_lossy());
            let res = dogcut_core::process::hidden_command("explorer.exe")
                .arg(arg)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            match res {
                Ok(_) => self.status = "Opened the project folder".into(),
                Err(e) => self.status = format!("Could not open the folder: {e}"),
            }
        }
        #[cfg(not(windows))]
        {
            self.status = format!("Project file: {}", path.display());
        }
    }

    /// Delete the selected overlay if one is selected, otherwise the clip.
    pub(crate) fn delete_selection(&mut self) {
        if let Some(id) = self.selected_overlay {
            self.remove_overlay(id);
        } else {
            self.delete_selected();
        }
    }

    // ------------------------------------------------------------------
    // Memory test and export workers
    // ------------------------------------------------------------------

    fn sample_memory(&mut self) {
        if self.mem_last.elapsed() >= Duration::from_millis(500) {
            let (cur, peak) = process_memory_bytes();
            self.mem_now = cur;
            self.mem_peak = self.mem_peak.max(peak).max(cur);
            self.mem_last = Instant::now();
        }
    }

    pub(crate) fn start_mem_test(&mut self) {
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

    pub(crate) fn run_mem_test_step(&mut self, ctx: &egui::Context) {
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

    pub(crate) fn start_export(&mut self, opts: ExportOptions, output: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.export_rx = Some(rx);
        self.exporting = Some(ExportState {
            progress: 0.0,
            label: "Starting encoder...".into(),
            path: output.clone(),
        });
        self.export_result = None;
        self.audio_export = false;
        self.gif_export = false;
        let tools = self.tools.clone();
        let mut project = self.project.clone();
        // 0.4.9: export only the In..Out range when the range switch is on.
        if self.export_range_on {
            if let (Some(a), Some(b)) = (self.export_in, self.export_out) {
                if b > a + 0.05 {
                    project = project.slice_range(a, b);
                }
            }
        }
        std::thread::spawn(move || {
            let result = export_video(&tools, &project, opts, &output, |p, text| {
                let _ = tx.send(ExportMsg::Progress(p, text));
            });
            let _ = tx.send(ExportMsg::Done(result));
        });
    }

    /// 0.4.9: export the mixed sound as an MP3 file.
    pub(crate) fn start_audio_export(&mut self, opts: ExportOptions, output: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.export_rx = Some(rx);
        self.exporting = Some(ExportState {
            progress: 0.0,
            label: "Starting MP3 encoder...".into(),
            path: output.clone(),
        });
        self.export_result = None;
        self.audio_export = true;
        self.gif_export = false;
        let tools = self.tools.clone();
        let mut project = self.project.clone();
        if self.export_range_on {
            if let (Some(a), Some(b)) = (self.export_in, self.export_out) {
                if b > a + 0.05 {
                    project = project.slice_range(a, b);
                }
            }
        }
        std::thread::spawn(move || {
            let result = export_audio_mp3(&tools, &project, opts, &output, |p, text| {
                let _ = tx.send(ExportMsg::Progress(p, text));
            });
            let _ = tx.send(ExportMsg::Done(result));
        });
    }

    /// 0.4.16: export a short GIF (480 px wide, 15 fps, up to 8 seconds).
    pub(crate) fn start_gif_export(&mut self, opts: ExportOptions, output: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.export_rx = Some(rx);
        self.exporting = Some(ExportState {
            progress: 0.0,
            label: "Starting GIF export...".into(),
            path: output.clone(),
        });
        self.export_result = None;
        self.audio_export = false;
        self.gif_export = true;
        let tools = self.tools.clone();
        let mut project = self.project.clone();
        if self.export_range_on {
            if let (Some(a), Some(b)) = (self.export_in, self.export_out) {
                if b > a + 0.05 {
                    project = project.slice_range(a, b);
                }
            }
        }
        std::thread::spawn(move || {
            let result = export_gif(&tools, &project, opts, &output, |p, text| {
                let _ = tx.send(ExportMsg::Progress(p, text));
            });
            let _ = tx.send(ExportMsg::Done(result));
        });
    }

    // ------------------------------------------------------------------
    // 0.4.9 voiceover, layout and export range
    // ------------------------------------------------------------------

    pub(crate) fn poll_voice(&mut self) {
        if let Some(rec) = &self.voice_rec {
            self.voice_level = rec.level();
        }
    }

    pub(crate) fn toggle_voiceover(&mut self) {
        if self.voice_rec.is_some() {
            self.stop_voiceover();
            return;
        }
        match crate::voice::start() {
            Ok(rec) => {
                self.voice_rec = Some(rec);
                self.voice_level = 0.0;
                self.status = "Recording voiceover from the default microphone. Play the video and talk, then press Stop.".into();
            }
            Err(e) => self.status = e,
        }
    }

    pub(crate) fn stop_voiceover(&mut self) {
        let Some(rec) = self.voice_rec.take() else { return };
        self.voice_level = 0.0;
        self.voice_counter += 1;
        let dir = self.cache_dir.join("voiceover");
        let raw = dir.join(format!("voiceover-{}.wav", self.voice_counter));
        match rec.stop(&raw) {
            Ok((dur, _rate)) if dur > 0.15 => {
                let key = dogcut_core::media::cache_key_for(&raw);
                let cached = dogcut_core::media::asset_cache_dir(&self.cache_dir, &key).join("audio.wav");
                if let Some(parent) = cached.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::copy(&raw, &cached);
                self.push_undo();
                let aid = self.project.add_asset(Asset {
                    id: 0,
                    name: format!("Voiceover {}", self.voice_counter),
                    path: raw.clone(),
                    kind: TrackKind::Audio,
                    duration: dur,
                    width: 0,
                    height: 0,
                    fps: 0.0,
                    has_audio: true,
                    cache_key: key,
                    is_image: false,
                });
                let at = self.playhead.max(0.0);
                let mut chosen: Option<usize> = None;
                for (ti, t) in self.project.tracks.iter().enumerate() {
                    if t.kind != TrackKind::Audio || t.hidden || t.locked {
                        continue;
                    }
                    let free = !t.clips.iter().any(|c| at < c.end() - 1e-6 && at + dur > c.start + 1e-6);
                    if free {
                        chosen = Some(ti);
                        break;
                    }
                }
                let ti = chosen.unwrap_or_else(|| self.project.add_track(TrackKind::Audio));
                if let Some(cid) = self.project.add_clip(ti, aid, at, 0.0, dur, 1.0) {
                    self.selected_clip = Some(cid);
                    self.selected_track = Some(ti);
                    self.selected_overlay = None;
                    self.load_audio_for(aid);
                    self.after_clip_live_edit();
                    self.status = format!("Voiceover added at {}", crate::theme::format_time(at));
                } else {
                    self.undo.pop();
                    self.status = "Could not add the voiceover clip".into();
                }
            }
            Ok(_) => self.status = "Recording was too short. The voiceover was not added.".into(),
            Err(e) => self.status = e,
        }
    }

    /// 0.4.11: write the code-made sound effect WAV into the app cache and
    /// copy it to the asset audio cache so the mixer, preview and export can
    /// read it like any imported audio file.
    fn ensure_sfx_asset(&mut self, id: usize) -> Option<(Asset, PathBuf, f64)> {
        let def = dogcut_core::sfx::SOUND_FX.get(id)?;
        let name = def.name;
        let dir = self.cache_dir.join("sfx");
        let raw = dir.join(format!("sfx-{id}.wav"));
        let samples = dogcut_core::sfx::render(id);
        if !raw.is_file() {
            dogcut_core::sfx::save_wav(&raw, &samples).ok()?;
        }
        let dur = samples.len() as f64 / 2.0 / dogcut_core::sfx::SFX_RATE as f64;
        let key = dogcut_core::media::cache_key_for(&raw);
        let cached = dogcut_core::media::asset_cache_dir(&self.cache_dir, &key).join("audio.wav");
        if !cached.is_file() {
            if let Some(parent) = cached.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::copy(&raw, &cached);
        }
        let asset = Asset {
            id: 0,
            name: format!("SFX {name}"),
            path: raw.clone(),
            kind: TrackKind::Audio,
            duration: dur,
            width: 0,
            height: 0,
            fps: 0.0,
            has_audio: true,
            cache_key: key,
            is_image: false,
        };
        Some((asset, raw, dur))
    }

    /// 0.4.11: short preview play of one code-made sound effect.
    pub(crate) fn preview_sfx(&mut self, id: usize) {
        let Some((asset, raw, dur)) = self.ensure_sfx_asset(id) else {
            self.status = "Could not make the sound effect".into();
            return;
        };
        self.pause();
        let Ok(wav) = dogcut_core::audio::PcmWav::open(&raw) else {
            self.status = "Could not read the sound effect".into();
            return;
        };
        let mut tmp = Project::new();
        let aid = tmp.add_asset(asset);
        let Some(ti) = tmp.tracks.iter().position(|t| t.kind == TrackKind::Audio) else { return };
        let _ = tmp.add_clip(ti, aid, 0.0, 0.0, dur, 1.0);
        let mut bank = dogcut_core::audio::AudioBank::new();
        bank.insert(aid, std::sync::Arc::new(wav));
        let mix = dogcut_core::audio::TimelineAudio::from_project(&tmp, &bank);
        self.audio.play(mix);
        self.status = format!("Playing {}", dogcut_core::sfx::SOUND_FX[id].name);
    }

    /// 0.4.11: add a code-made sound effect at the playhead on a free audio track.
    pub(crate) fn add_sfx(&mut self, id: usize) {
        let Some((mut asset, _raw, dur)) = self.ensure_sfx_asset(id) else {
            self.status = "Could not make the sound effect".into();
            return;
        };
        self.pause();
        self.push_undo();
        let at = self.playhead.max(0.0);
        // Reuse an asset with the same file so the media list stays short.
        let aid = if let Some(a) = self.project.assets.iter().find(|a| a.path == asset.path).cloned() {
            a.id
        } else {
            asset.id = 0;
            self.project.add_asset(asset)
        };
        let mut chosen: Option<usize> = None;
        for (ti, t) in self.project.tracks.iter().enumerate() {
            if t.kind != TrackKind::Audio || t.hidden || t.locked {
                continue;
            }
            let free = !t.clips.iter().any(|c| at < c.end() - 1e-6 && at + dur > c.start + 1e-6);
            if free {
                chosen = Some(ti);
                break;
            }
        }
        let ti = chosen.unwrap_or_else(|| self.project.add_track(TrackKind::Audio));
        if let Some(cid) = self.project.add_clip(ti, aid, at, 0.0, dur, 1.0) {
            self.selected_clip = Some(cid);
            self.selected_clips = vec![cid];
            self.selected_track = Some(ti);
            self.selected_overlay = None;
            self.load_audio_for(aid);
            self.after_clip_live_edit();
            self.status = format!(
                "{} added at {}",
                dogcut_core::sfx::SOUND_FX[id].name,
                crate::theme::format_time(at)
            );
        } else {
            self.undo.pop();
            self.status = "Could not add the sound effect".into();
        }
    }

    /// 0.4.9: put the selected clips into a split screen layout. The core
    /// helper does the work; this wrapper handles undo, selection and status.
    pub(crate) fn apply_layout(&mut self, id: u8) {
        let Some(def) = dogcut_core::layouts::layout(id) else { return };
        let need = def.cells.len();
        let Some(mut ti) = self.project.tracks.iter().position(|t| t.kind == TrackKind::Video && !t.locked) else {
            self.status = "Add a video clip to the timeline first".into();
            return;
        };
        if let Some(sel) = self.selected_clip {
            if let Some(t) = self.project.tracks.iter().position(|t| t.clips.iter().any(|c| c.id == sel)) {
                if self.project.tracks[t].kind == TrackKind::Video {
                    ti = t;
                }
            }
        }
        let anchor = self
            .selected_clip
            .and_then(|sel| self.project.clip(sel).map(|c| c.start))
            .unwrap_or(self.playhead);
        self.pause();
        self.push_undo();
        match dogcut_core::layouts::apply_to_project(&mut self.project, ti, anchor, id) {
            Ok((first, ti)) => {
                self.selected_clip = Some(first);
                self.selected_track = Some(ti);
                self.selected_overlay = None;
                self.after_clip_live_edit();
                self.status = format!("{}: {} clips in boxes. Use the Video tab Fit or Fill for each box.", def.name, need);
            }
            Err(e) => {
                self.undo.pop();
                self.status = e;
            }
        }
    }

    fn poll_export(&mut self) {
        if self.hw_probe_rx.is_some() {
            let mut result: Option<Vec<HwEncoder>> = None;
            if let Some(rx) = &self.hw_probe_rx {
                match rx.try_recv() {
                    Ok(v) => result = Some(v),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    Err(_) => result = Some(vec![HwEncoder::Cpu]),
                }
            }
            if let Some(v) = result {
                self.hw_supported = v;
                if !self.hw_supported.is_empty() {
                    let auto = self.hw_supported.iter().copied().find(|e| e.is_hw()).unwrap_or(HwEncoder::Cpu);
                    self.hw_encoder = Some(auto);
                }
                self.hw_probe_rx = None;
            }
        }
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
        if dropped.is_empty() {
            return;
        }
        match self.screen {
            Screen::Editor => self.queue_import(dropped),
            Screen::Home | Screen::NewVideo => {
                if let Some(first) = dropped.iter().find(|p| is_video_path(p) || is_image_path(p)).cloned() {
                    self.create_new_video(Some(first));
                    let rest: Vec<PathBuf> = dropped.into_iter().filter(|p| is_video_path(p) || is_image_path(p) || is_audio_path(p)).collect();
                    if rest.len() > 1 {
                        self.queue_import(rest);
                    }
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.screen != Screen::Editor {
            if self.screen == Screen::NewVideo && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.screen = Screen::Home;
            }
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let (command, shift, space, del, s, z, y, e, o, c, v, d, akey, left, right, home, end, esc, mkey, ikey, fkey, qkey, wkey, eqkey, minuskey) = ctx.input(|i| {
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
                i.key_pressed(egui::Key::C),
                i.key_pressed(egui::Key::V),
                i.key_pressed(egui::Key::D),
                i.key_pressed(egui::Key::A),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::Home),
                i.key_pressed(egui::Key::End),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::M),
                i.key_pressed(egui::Key::I),
                i.key_pressed(egui::Key::F),
                i.key_pressed(egui::Key::Q),
                i.key_pressed(egui::Key::W),
                i.key_pressed(egui::Key::Equals) || i.key_pressed(egui::Key::Plus),
                i.key_pressed(egui::Key::Minus),
            )
        });
        if esc {
            if self.crop_mode {
                self.cancel_crop();
            }
            self.theater_mode = false;
            self.help_open = false;
            self.menu_open = false;
            self.pick_color_mode = false;
            self.box_draw_mode = false;
            self.box_drag_start = None;
            self.box_before = None;
            self.selected_overlay = None;
            return;
        }
        if command && s {
            self.save_project(false);
        } else if command && o {
            if let Some(path) = rfd::FileDialog::new().add_filter("DogCut project", &["dogcut"]).pick_file() {
                self.timed("Open project", |s| s.open_project(path));
            }
        } else if command && e {
            self.export_result = None;
            self.show_export = true;
        } else if command && z && !shift {
            self.undo();
        } else if (command && z && shift) || (command && y) {
            self.redo();
        } else if command && c {
            if !self.selected_clips.is_empty() {
                self.copy_selected_many();
            } else if let Some(id) = self.selected_clip {
                self.copy_clip(id);
            }
        } else if command && v {
            self.paste_clip();
        } else if command && d {
            self.duplicate_selected();
        } else if command && akey {
            self.select_all_clips();
        } else if space {
            let ctx = ctx.clone();
            self.timed("Play", |s| s.toggle_play(&ctx));
        } else if del {
            self.timed("Delete clip", |s| s.delete_selection());
        } else if mkey && !command {
            self.add_marker_at_playhead();
        } else if fkey && !command && self.selected_overlay.is_none() && !self.crop_mode {
            self.theater_mode = !self.theater_mode;
            self.status = if self.theater_mode { "Full screen preview. Esc exits.".into() } else { "Full screen preview off".into() };
        } else if ikey && !command {
            self.export_in = Some(self.playhead);
            self.status = format!("In point set at {}", crate::theme::format_time(self.playhead));
        } else if o && !command {
            self.export_out = Some(self.playhead);
            self.status = format!("Out point set at {}", crate::theme::format_time(self.playhead));
        } else if (eqkey || minuskey) && !command {
            // 0.4.20 zoom keys: = zooms in and - zooms out around the playhead.
            let nz = if eqkey { self.zoom * 1.25 } else { self.zoom / 1.25 };
            self.set_timeline_zoom(nz);
            self.status = format!("Timeline zoom {:.0}", self.zoom.round());
        } else if z && !command && shift {
            self.fit_timeline();
            self.status = "Zoomed to fit the project".into();
        } else if z && !command {
            self.zoom_to_selection();
        } else if s && !command {
            self.timed("Split", |s| s.split_selected());
        } else if (qkey || wkey) && !command {
            if let Some(id) = self.selected_clip {
                self.trim_clip_to_playhead(id, wkey);
            } else {
                self.status = "Select a clip first, then press Q or W.".into();
            }
        } else if left && !command {
            self.nudge_playhead(-1.0 / self.project.fps.max(1) as f64);
        } else if right && !command {
            self.nudge_playhead(1.0 / self.project.fps.max(1) as f64);
        } else if home && !command {
            self.pause();
            self.seek(0.0);
        } else if end && !command {
            self.pause();
            self.seek(self.total_duration());
        }
    }

    // ------------------------------------------------------------------
    // Textures: logo and thumbnails
    // ------------------------------------------------------------------

    pub(crate) fn ensure_logo(&mut self, ctx: &egui::Context) {
        if self.logo_tex.is_some() {
            return;
        }
        let bytes = include_bytes!("../../assets/logo.png");
        if let Ok(img) = image::load_from_memory(bytes) {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
            self.logo_tex = Some(ctx.load_texture("dogcut-logo", color, TextureOptions::LINEAR));
        }
    }

    /// Thumbnails are decoded on short worker threads. The UI only uploads
    /// the finished small images as textures.
    pub(crate) fn ensure_thumbs(&mut self, ctx: &egui::Context) {
        let done: Vec<ThumbDone> = self.thumb_rx.try_iter().collect();
        for d in done {
            self.thumb_pending.remove(&d.asset_id);
            if d.frames.is_empty() {
                continue;
            }
            let mut handles: Vec<TextureHandle> = Vec::new();
            for (k, img) in d.frames.into_iter().enumerate() {
                let (w, h) = img.dimensions();
                let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                handles.push(ctx.load_texture(
                    format!("thumb-{}-{}", d.asset_id, k),
                    color,
                    TextureOptions::LINEAR,
                ));
            }
            self.thumbs.insert(d.asset_id, handles);
        }
        let assets: Vec<Asset> = self
            .project
            .assets
            .iter()
            .filter(|a| {
                a.kind == TrackKind::Video
                    && !self.thumbs.contains_key(&a.id)
                    && !self.thumb_pending.contains(&a.id)
            })
            .cloned()
            .collect();
        for asset in assets {
            self.thumb_pending.insert(asset.id);
            let tx = self.thumb_tx.clone();
            let cache = self.cache_dir.clone();
            std::thread::spawn(move || {
                let mut frames: Vec<image::RgbaImage> = Vec::new();
                if let Ok(index) = Mjpeg::open(&proxy_video_path(&cache, &asset)) {
                    let n = index.frame_count();
                    for k in 0..3usize {
                        let idx = (n.saturating_sub(1) * (k * 2 + 1)) / 6;
                        if let Some(img) = index.decode(idx) {
                            frames.push(image::imageops::resize(&img, 96, 54, image::imageops::FilterType::Triangle));
                        }
                    }
                }
                let _ = tx.send(ThumbDone { asset_id: asset.id, frames });
            });
        }
        if !self.thumb_pending.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(25));
        }
    }

    /// Preview frames are composed on a worker thread. The UI sends the newest
    /// request only and uploads the finished frame when it arrives.
    fn spawn_preview_worker(cache_dir: PathBuf) -> PreviewWorker {
        let (tx, job_rx) = mpsc::channel::<PreviewJob>();
        let (done_tx, rx) = mpsc::channel::<PreviewDone>();
        std::thread::spawn(move || {
            let mut engine = PreviewEngine::new(cache_dir);
            while let Ok(mut job) = job_rx.recv() {
                while let Ok(newer) = job_rx.try_recv() {
                    job = newer;
                }
                let (pw, ph) = (job.width.max(2), job.height.max(2));
                let mut img = if job.quality > 0 {
                    engine.render_cached(&job.project, job.time, pw, ph)
                } else {
                    engine.render(&job.project, job.time, pw, ph)
                };
                if job.project.watermark_enabled && job.project.watermark_mode != WatermarkMode::Off {
                    dogcut_core::keyer::apply_watermark_preview(&mut img, job.project.watermark_mode, job.project.watermark_box);
                }
                let pick_frame = if job.pick { Some(img.clone()) } else { None };
                if done_tx
                    .send(PreviewDone { seq: job.seq, key: job.key, image: img, pick_frame })
                    .is_err()
                {
                    break;
                }
            }
        });
        PreviewWorker {
            tx,
            rx,
            next_seq: 1,
            pending_key: None,
            pending_seq: 0,
        }
    }

    pub(crate) fn poll_preview(&mut self, ctx: &egui::Context) {
        let frame_key = ((self.playhead * 30.0).floor().max(0.0) as u64, self.preview_rev);
        let mut latest: Option<PreviewDone> = None;
        while let Ok(done) = self.preview_worker.rx.try_recv() {
            latest = Some(done);
        }
        if let Some(done) = latest {
            if done.seq == self.preview_worker.pending_seq {
                self.preview_worker.pending_key = None;
            }
            if done.key == frame_key {
                let (w, h) = done.image.dimensions();
                let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], done.image.as_raw());
                if let Some(tex) = &mut self.preview_tex {
                    tex.set(color, TextureOptions::LINEAR);
                } else {
                    self.preview_tex = Some(ctx.load_texture("preview", color, TextureOptions::LINEAR));
                }
                self.preview_key = frame_key;
                self.preview_frame = if self.pick_color_mode { done.pick_frame } else { None };
            }
        }
        if frame_key != self.preview_key && self.preview_worker.pending_key != Some(frame_key) {
            let seq = self.preview_worker.next_seq;
            self.preview_worker.next_seq += 1;
            // In crop mode the preview shows the whole frame behind the box.
            let mut job_project = self.project.clone();
            if self.crop_mode {
                if let Some(cid) = self.selected_clip {
                    if let Some(c) = job_project.clip_mut(cid) {
                        c.crop_on = false;
                    }
                }
            }
            // 0.4.13 preview quality: Full, Half or Quarter size.
            let (fw, fh) = job_project.preview_size();
            let q = if self.pick_color_mode { 0 } else { self.preview_quality.min(2) };
            let div = match q {
                1 => 2u32,
                2 => 4u32,
                _ => 1u32,
            };
            let qw = (((fw / div) & !1).max(2)).min(fw);
            let qh = (((fh / div) & !1).max(2)).min(fh);
            let job = PreviewJob {
                seq,
                key: frame_key,
                project: job_project,
                time: self.playhead,
                pick: self.pick_color_mode,
                width: qw,
                height: qh,
                quality: q,
            };
            if self.preview_worker.tx.send(job).is_ok() {
                self.preview_worker.pending_key = Some(frame_key);
                self.preview_worker.pending_seq = seq;
            }
        }
        if self.preview_worker.pending_key.is_some() {
            ctx.request_repaint_after(Duration::from_millis(5));
        }
    }

    // ------------------------------------------------------------------
    // Root UI
    // ------------------------------------------------------------------

    pub fn ui_root(&mut self, ctx: &egui::Context) {
        self.poll_imports();
        self.poll_export();
        self.poll_tts();
        self.poll_voice();
        self.update_playback(ctx);
        self.sample_memory();
        self.poll_preview(ctx);
        self.run_mem_test_step(ctx);
        self.handle_dropped(ctx);
        self.handle_shortcuts(ctx);
        self.recovery_tick();
        self.validate_selection();
        self.ensure_logo(ctx);

        match self.screen {
            Screen::Home => self.home_ui(ctx),
            Screen::NewVideo => self.new_video_ui(ctx),
            Screen::Editor => {
                self.ensure_thumbs(ctx);
                self.editor_ui(ctx);
                self.handle_asset_drag(ctx);
                self.draw_asset_drag_overlay(ctx);
            }
        }
        self.drop_overlay(ctx);
        self.theme_menu(ctx);
        self.aspect_menu(ctx);
        self.preview_quality_menu(ctx);

        if self.show_mixer {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if self.playing
            || self.export_rx.is_some()
            || self.mem_test.is_some()
            || self.pending_imports > 0
        {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }
}

impl Drop for DogCutApp {
    fn drop(&mut self) {
        // A clean exit with no unsaved changes removes the recovery copy.
        if !self.dirty {
            let _ = std::fs::remove_file(self.cache_dir.join("recovery.dogcut"));
            let _ = std::fs::remove_file(self.cache_dir.join("recovery.path"));
        }
    }
}

impl eframe::App for DogCutApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui_root(ctx);
    }
}

// ----------------------------------------------------------------------
// Shared helpers
// ----------------------------------------------------------------------

pub(crate) fn truncate_name(name: &str, max_chars: usize) -> String {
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

pub(crate) fn sanitize_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_alphanumeric() || ch == ' ' || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch == '.' || ch == '/' || ch == '\\' || ch == ':' {
            out.push('_');
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        "project".into()
    } else {
        out.chars().take(60).collect()
    }
}

pub(crate) fn is_video_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" | "mts" | "3gp")
    )
}

pub(crate) fn is_audio_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "wma")
    )
}

/// Look in the user's Videos, Desktop and Downloads folders for videos.
fn scan_user_videos(projects_dir: &Path) -> Vec<VideoFile> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["USERPROFILE", "HOME"] {
        if let Some(base) = std::env::var_os(var) {
            let base = PathBuf::from(base);
            for sub in ["Videos", "Desktop", "Downloads"] {
                let dir = base.join(sub);
                if dir.is_dir() {
                    roots.push(dir);
                }
            }
        }
    }
    if cfg!(windows) {
        if let Some(public) = std::env::var_os("PUBLIC") {
            let dir = PathBuf::from(public).join("Videos");
            if dir.is_dir() {
                roots.push(dir);
            }
        }
    }
    // Also include media used by projects in the library.
    if let Ok(rd) = std::fs::read_dir(projects_dir) {
        for entry in rd.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("dogcut") {
                if let Ok(p) = Project::load(&entry.path()) {
                    for a in p.assets {
                        if is_video_path(&a.path) || is_image_path(&a.path) {
                            if let Some(dir) = a.path.parent() {
                                let dir = dir.to_path_buf();
                                if !roots.contains(&dir) {
                                    roots.push(dir);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut files: Vec<(u64, VideoFile)> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() || !(is_video_path(&path) || is_image_path(&path)) {
                continue;
            }
            if !seen.insert(path.clone()) {
                continue;
            }
            let meta = entry.metadata().ok();
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "video".into());
            files.push((modified, VideoFile { path, name, size }));
        }
    }
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    files.into_iter().take(80).map(|(_, f)| f).collect()
}


/// 0.4.13 name for a preview quality choice.
pub(crate) fn preview_quality_name(q: u8) -> &'static str {
    match q {
        1 => "Half",
        2 => "Quarter",
        _ => "Full",
    }
}

pub(crate) fn format_modified(t: SystemTime) -> String {
    let Ok(d) = t.duration_since(UNIX_EPOCH) else { return "just now".into() };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else { return "just now".into() };
    let secs = now.as_secs().saturating_sub(d.as_secs());
    if secs < 60 {
        "just now".into()
    } else if secs < 3600 {
        format!("{} min ago", secs / 60)
    } else if secs < 86400 {
        format!("{} h ago", secs / 3600)
    } else {
        format!("{} d ago", secs / 86400)
    }
}

pub(crate) fn draw_drop_overlay(ctx: &egui::Context) {
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if !hovering {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop_overlay")));
    let screen = ctx.screen_rect();
    painter.rect_filled(screen, egui::Rounding::ZERO, Color32::from_black_alpha(170));
    let card = Rect::from_center_size(screen.center(), egui::vec2(420.0, 130.0));
    rr_fill(&painter, card, 10.0, shade(22, 22, 23));
    rr_stroke(&painter, card, 10.0, egui::Stroke::new(1.5_f32, shade(150, 150, 150)));
    painter.text(card.center() + egui::vec2(0.0, -12.0), egui::Align2::CENTER_CENTER, "Drop to import", FontId::new(22.0, egui::FontFamily::Proportional), text());
    painter.text(card.center() + egui::vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, "Photos, videos and audio files", FontId::new(12.5, egui::FontFamily::Proportional), text_2());
}

/// Headless timing of the main clicks. It runs the real UI code and one
/// repaint frame per action on the CI machine (no GPU needed).
pub fn run_ui_bench(ctx: &egui::Context) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    let tools = MediaTools::discover();
    let cache = default_cache_dir();
    let work = std::env::var_os("DOGCUT_SELFTEST_WORK")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("dogcut-selftest"));
    let Ok((vid, aud)) = dogcut_core::selftest::ensure_sample(&tools, &cache, &work) else {
        return out;
    };
    let projects_dir = work.join("bench-projects");
    let _ = std::fs::remove_dir_all(&projects_dir);
    let _ = std::fs::create_dir_all(&projects_dir);
    let mut app = DogCutApp::build(ctx, tools.clone(), cache.clone(), projects_dir.clone());
    app.refresh_projects();
    run_frame(ctx, &mut app);

    // A saved project with one clip and audio, as if made earlier.
    let mut p = Project::new();
    p.name = "Bench".into();
    p.width = vid.width & !1;
    p.height = vid.height & !1;
    p.fps = vid.fps.round().max(1.0) as u32;
    let v_id = p.add_asset(vid.clone());
    let a_id = p.add_asset(aud.clone());
    let _ = p.add_clip(0, v_id, 0.0, 0.0, 2.5, 1.0);
    let _ = p.add_clip(2, a_id, 0.0, 0.0, 2.5, 1.0);
    let project_file = projects_dir.join("Bench.dogcut");
    let _ = p.save(&project_file);

    let t = Instant::now();
    app.open_project(project_file);
    run_frame(ctx, &mut app);
    out.push(("open project".into(), t.elapsed().as_secs_f64() * 1000.0));

    // New empty project flow: open the editor with no media, then add a photo
    // and music after the project was started.
    let t = Instant::now();
    app.new_empty_project();
    run_frame(ctx, &mut app);
    out.push(("new empty project".into(), t.elapsed().as_secs_f64() * 1000.0));
    if app.project.total_duration() > 0.0 || !app.project.assets.is_empty() {
        out.push(("empty project check FAILED".into(), 999.0));
    }

    let photo_path = work.join("sample-photo.png");
    let mut photo_id = None;
    if photo_path.is_file() {
        let t = Instant::now();
        if let Ok(asset) = prepare_asset(&tools, &cache, &photo_path) {
            let key = asset.cache_key.clone();
            app.add_ready_asset(asset);
            run_frame(ctx, &mut app);
            photo_id = app.project.asset_by_key(&key).map(|a| a.id);
        }
        out.push(("add photo to empty project".into(), t.elapsed().as_secs_f64() * 1000.0));
    }
    let t = Instant::now();
    if let Ok(audio) = prepare_asset(&tools, &cache, &aud.path) {
        app.add_ready_asset(audio);
    }
    run_frame(ctx, &mut app);
    out.push(("add music to empty project".into(), t.elapsed().as_secs_f64() * 1000.0));
    {
        let has_photo = app
            .project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Video)
            .flat_map(|t| t.clips.iter())
            .any(|c| app.project.asset(c.asset_id).map(|a| a.is_image).unwrap_or(false));
        let has_audio = app
            .project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Audio)
            .any(|t| !t.clips.is_empty());
        if !has_photo || !has_audio {
            out.push(("empty project add media check FAILED".into(), 999.0));
        }
    }
    if let Some(pid) = photo_id {
        // Drop the photo on the top overlay row of the timeline.
        run_frame(ctx, &mut app);
        let pos = Pos2::new(app.tl_content.left() + 40.0, app.tl_tracks_top + 14.0);
        let t = Instant::now();
        app.drop_asset_on_timeline(pid, pos);
        run_frame(ctx, &mut app);
        out.push(("drop photo on overlay track".into(), t.elapsed().as_secs_f64() * 1000.0));
        let videos: Vec<usize> = app
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TrackKind::Video)
            .map(|(i, _)| i)
            .collect();
        let overlay_ok = videos
            .get(1)
            .map(|&ti| app.project.tracks[ti].clips.iter().any(|c| c.asset_id == pid))
            .unwrap_or(false);
        if !overlay_ok {
            out.push(("overlay track drop check FAILED".into(), 999.0));
        }
    }

    let t = Instant::now();
    if let Ok(asset) = prepare_asset(&tools, &cache, &vid.path) {
        app.add_ready_asset(asset);
    }
    run_frame(ctx, &mut app);
    out.push(("import (cached)".into(), t.elapsed().as_secs_f64() * 1000.0));

    app.playhead = 0.5;
    let t = Instant::now();
    app.toggle_play(ctx);
    run_frame(ctx, &mut app);
    out.push(("play".into(), t.elapsed().as_secs_f64() * 1000.0));
    app.pause();

    app.playhead = 1.0;
    if app.selected_clip.is_none() {
        app.selected_clip = app.project.tracks.iter().flat_map(|t| t.clips.iter()).map(|c| c.id).next();
    }
    let t = Instant::now();
    app.split_selected();
    run_frame(ctx, &mut app);
    out.push(("split".into(), t.elapsed().as_secs_f64() * 1000.0));

    let t = Instant::now();
    app.set_tool_tab(ToolTab::Filters);
    run_frame(ctx, &mut app);
    out.push(("tab switch".into(), t.elapsed().as_secs_f64() * 1000.0));

    // 0.4.21: every control added in 0.4.15 to 0.4.20 must answer a click and
    // repaint under 500 ms. main.rs fails the self-test when a row is 500 ms
    // or more, so these rows are checked on every Windows build.
    let t = Instant::now();
    app.select_all_clips();
    run_frame(ctx, &mut app);
    out.push(("select all clips".into(), t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    app.set_timeline_zoom(app.zoom * 1.25);
    run_frame(ctx, &mut app);
    out.push(("zoom timeline in key".into(), t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    app.set_timeline_zoom(app.zoom / 1.25);
    run_frame(ctx, &mut app);
    out.push(("zoom timeline out key".into(), t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    app.zoom_to_selection();
    run_frame(ctx, &mut app);
    out.push(("zoom to selected clip".into(), t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    app.fit_timeline();
    run_frame(ctx, &mut app);
    out.push(("zoom to fit project".into(), t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    app.theater_mode = true;
    run_frame(ctx, &mut app);
    app.theater_mode = false;
    run_frame(ctx, &mut app);
    out.push(("full screen preview toggle".into(), t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    app.export_in = Some(0.2);
    app.export_out = Some(1.2);
    run_frame(ctx, &mut app);
    out.push(("set in and out points".into(), t.elapsed().as_secs_f64() * 1000.0));
    app.export_in = None;
    app.export_out = None;
    for (a, label) in [(4u8, "canvas ratio 4:3"), (5, "canvas ratio 3:4"), (6, "canvas ratio 21:9")] {
        let t = Instant::now();
        app.set_aspect(a);
        run_frame(ctx, &mut app);
        out.push((label.into(), t.elapsed().as_secs_f64() * 1000.0));
    }
    app.set_aspect(0);
    run_frame(ctx, &mut app);
    let t = Instant::now();
    app.aspect_menu_pos = Some(Pos2::new(360.0, 96.0));
    app.aspect_menu_fresh = true;
    run_frame(ctx, &mut app);
    out.push(("ratio menu open".into(), t.elapsed().as_secs_f64() * 1000.0));
    app.aspect_menu_pos = None;
    run_frame(ctx, &mut app);
    let t = Instant::now();
    app.tl_empty_menu = Some(Pos2::new(520.0, 700.0));
    run_frame(ctx, &mut app);
    out.push(("timeline empty menu".into(), t.elapsed().as_secs_f64() * 1000.0));
    app.tl_empty_menu = None;
    run_frame(ctx, &mut app);
    if let Some(cid) = app.selected_clip {
        let mid = app.project.clip(cid).map(|c| c.start + c.duration * 0.5).unwrap_or(1.0);
        app.playhead = mid;
        let t = Instant::now();
        app.trim_clip_to_playhead(cid, true);
        run_frame(ctx, &mut app);
        out.push(("trim clip to playhead".into(), t.elapsed().as_secs_f64() * 1000.0));
    }

    // Removal tool clicks: auto-pick key colour from a clicked pixel, draw a
    // watermark box once, and run the silent-parts tool.
    app.set_tool_tab(ToolTab::GreenScreen);
    let t = Instant::now();
    app.begin_pick_color();
    app.finish_pick_color([20, 190, 70]);
    run_frame(ctx, &mut app);
    out.push(("pick key colour".into(), t.elapsed().as_secs_f64() * 1000.0));

    app.set_tool_tab(ToolTab::Watermark);
    let t = Instant::now();
    app.begin_draw_box();
    app.begin_box_drag((0.60, 0.10));
    app.apply_box_drag((0.90, 0.30));
    app.finish_box_drag();
    run_frame(ctx, &mut app);
    out.push(("draw watermark box".into(), t.elapsed().as_secs_f64() * 1000.0));

    app.set_tool_tab(ToolTab::Silence);
    let t = Instant::now();
    app.remove_silent_parts();
    run_frame(ctx, &mut app);
    out.push(("remove silent parts".into(), t.elapsed().as_secs_f64() * 1000.0));

    // Visit every screen, tab and panel once to catch runtime problems.
    app.add_text_overlay(OverlayKind::Text);
    app.add_sticker_overlay(StickerShape::Star);
    app.add_text_overlay(OverlayKind::Caption);
    for tab in TOOL_TABS {
        app.set_tool_tab(tab);
        run_frame(ctx, &mut app);
    }
    if let Some(cid) = app.selected_clip {
        app.selected_clip = Some(cid);
        for tab in [
            InspectorTab::Video,
            InspectorTab::Audio,
            InspectorTab::Speed,
            InspectorTab::Animation,
            InspectorTab::Adjust,
            InspectorTab::Ai,
        ] {
            app.inspector_tab = tab;
            if tab == InspectorTab::Animation {
                for sub in 0..=3u8 {
                    app.anim_sub = sub;
                    run_frame(ctx, &mut app);
                }
            } else if tab == InspectorTab::Video {
                for sub in 0..=3u8 {
                    app.video_sub = sub;
                    let t = Instant::now();
                    run_frame(ctx, &mut app);
                    out.push((format!("video sub-tab {sub}"), t.elapsed().as_secs_f64() * 1000.0));
                }
            } else {
                run_frame(ctx, &mut app);
            }
        }
    }
    // 0.3.0: right sidebar layout at 1366x768 with nothing clipped.
    match check_sidebar_layout(ctx, &mut app) {
        Ok(()) => out.push(("sidebar layout 1366x768".into(), 0.0)),
        Err(e) => out.push((format!("sidebar layout check FAILED: {e}"), 999.0)),
    }
    // 0.3.3: content panels (stickers, effects, transitions, filters,
    // captions) through the real UI code at 1366x768.
    {
        app.selected_overlay = None;
        app.playhead = 0.2;
        let t = Instant::now();
        app.add_sticker_id(dogcut_core::stickers::STICKERS[10].id);
        run_frame(ctx, &mut app);
        out.push(("add sticker".into(), t.elapsed().as_secs_f64() * 1000.0));
        let t = Instant::now();
        app.active_tab = ToolTab::Stickers;
        app.inspector_tab = InspectorTab::Video;
        run_frame(ctx, &mut app);
        out.push(("stickers panel".into(), t.elapsed().as_secs_f64() * 1000.0));
        if let Some(cid) = app.project.tracks.iter().flat_map(|t| t.clips.iter()).map(|c| c.id).next() {
            app.selected_overlay = None;
            app.selected_clip = Some(cid);
            app.selected_join = Some(cid);
            let t = Instant::now();
            app.active_tab = ToolTab::Effects;
            run_frame(ctx, &mut app);
            out.push(("effects panel".into(), t.elapsed().as_secs_f64() * 1000.0));
            let t = Instant::now();
            app.effect_search = "glow".into();
            run_frame(ctx, &mut app);
            out.push(("effect search".into(), t.elapsed().as_secs_f64() * 1000.0));
            app.effect_search.clear();
            run_frame(ctx, &mut app);
            let t = Instant::now();
            app.filter_search = "film".into();
            app.active_tab = ToolTab::Filters;
            run_frame(ctx, &mut app);
            out.push(("filter search".into(), t.elapsed().as_secs_f64() * 1000.0));
            app.filter_search.clear();
            run_frame(ctx, &mut app);
            let t = Instant::now();
            app.active_tab = ToolTab::Transitions;
            run_frame(ctx, &mut app);
            out.push(("transitions panel".into(), t.elapsed().as_secs_f64() * 1000.0));
            let t = Instant::now();
            app.transition_search = "zoom".into();
            run_frame(ctx, &mut app);
            out.push(("transition search".into(), t.elapsed().as_secs_f64() * 1000.0));
            app.transition_search.clear();
            run_frame(ctx, &mut app);
            if let Some(cid) = app.selected_clip {
                app.edit_clip(cid, |c| {
                    c.transition_in = 1;
                    c.transition_dur = 0.4;
                });
            }
            let t = Instant::now();
            app.apply_transition_to_all_joins();
            run_frame(ctx, &mut app);
            out.push(("apply transition to all".into(), t.elapsed().as_secs_f64() * 1000.0));
            let t = Instant::now();
            app.active_tab = ToolTab::Filters;
            run_frame(ctx, &mut app);
            out.push(("filters panel".into(), t.elapsed().as_secs_f64() * 1000.0));
        }
        let t = Instant::now();
        app.active_tab = ToolTab::Captions;
        app.caption_input = "Bench caption".into();
        app.add_caption_overlay("Bench caption".into());
        run_frame(ctx, &mut app);
        out.push(("add caption".into(), t.elapsed().as_secs_f64() * 1000.0));
        app.delete_all_captions();
        run_frame(ctx, &mut app);
        app.add_caption_overlay("Bench caption".into());
        run_frame(ctx, &mut app);
        app.active_tab = ToolTab::Media;
        app.inspector_tab = InspectorTab::Text;
        app.selected_overlay = None;
        app.selected_clip = None;
        app.selected_join = None;
    }
    // 0.3.0: text presets, bubbles and effects through the real UI code.
    app.selected_clip = None;
    app.add_text_overlay(OverlayKind::Text);
    if let Some(oid) = app.selected_overlay {
        for sub in 0..3u8 {
            app.text_subtab = sub;
            run_frame(ctx, &mut app);
        }
        // 0.4.23 text style name search in the Basic sub-tab.
        app.text_subtab = 0;
        let t = Instant::now();
        app.style_search = "neon".into();
        run_frame(ctx, &mut app);
        out.push(("text style search".into(), t.elapsed().as_secs_f64() * 1000.0));
        app.style_search.clear();
        run_frame(ctx, &mut app);
        // 0.3.1: text Animation tab (In | Out | Loop) through the real UI.
        app.inspector_tab = InspectorTab::Animation;
        for sub in 0..=2u8 {
            app.anim_sub = sub;
            let t = Instant::now();
            run_frame(ctx, &mut app);
            out.push((format!("text animation tab {sub}"), t.elapsed().as_secs_f64() * 1000.0));
        }
        app.inspector_tab = InspectorTab::Text;
        for preset in [1u32, 14, 20, 26] {
            let t = Instant::now();
            app.edit_overlay(oid, true, |o| dogcut_core::art::apply_style_preset(o, preset));
            run_frame(ctx, &mut app);
            out.push((format!("text style preset {preset}"), t.elapsed().as_secs_f64() * 1000.0));
        }
        for bubble in [1u32, 4, 5, 10, 16] {
            let t = Instant::now();
            app.edit_overlay(oid, true, |o| dogcut_core::art::apply_bubble_preset(o, bubble));
            run_frame(ctx, &mut app);
            out.push((format!("bubble preset {bubble}"), t.elapsed().as_secs_f64() * 1000.0));
        }
        for effect in [1u32, 3, 4, 6, 9, 15] {
            let t = Instant::now();
            app.edit_overlay(oid, true, |o| dogcut_core::art::apply_effect_preset(o, effect));
            run_frame(ctx, &mut app);
            out.push((format!("text effect {effect}"), t.elapsed().as_secs_f64() * 1000.0));
        }
        // Keyframe diamonds at the playhead: add one at the overlay start,
        // then move the playhead and change position and scale.
        let (start, dur) = app
            .project
            .overlay(oid)
            .map(|o| (o.start, o.duration.max(0.1)))
            .unwrap_or((0.0, 3.0));
        app.playhead = start;
        app.toggle_overlay_keyframe(oid);
        let t2 = (dur * 0.6).min(dur - 0.02).max(0.02);
        app.playhead = start + t2;
        app.edit_overlay(oid, false, |o| {
            let i = o.add_keyframe(t2);
            o.keyframes[i].x = 0.75;
            o.keyframes[i].scale = 1.6;
        });
        app.toggle_overlay_keyframe(oid);
        app.toggle_overlay_keyframe(oid);
        run_frame(ctx, &mut app);
        let has_kf = app.project.overlay(oid).map(|o| o.keyframes.len() >= 2).unwrap_or(false);
        if !has_kf {
            out.push(("keyframe diamond check FAILED".into(), 999.0));
        }
        run_frame(ctx, &mut app);
    }
    // 0.3.0: home screen with project cards, cover and right-click actions.
    app.back_to_home();
    run_frame(ctx, &mut app);
    app.refresh_projects();
    let t = Instant::now();
    app.home_search = "bench".into();
    run_frame(ctx, &mut app);
    out.push(("home search".into(), t.elapsed().as_secs_f64() * 1000.0));
    app.home_search.clear();
    let t = Instant::now();
    app.home_sort = (app.home_sort + 1) % 3;
    run_frame(ctx, &mut app);
    out.push(("home sort".into(), t.elapsed().as_secs_f64() * 1000.0));
    app.home_sort = 0;
    run_frame(ctx, &mut app);
    if !app.projects.is_empty() {
        let card = app.projects.iter().find(|c| c.duration > 0.1).cloned().unwrap_or_else(|| app.projects[0].clone());
        app.home_selected = Some(card.path.clone());
        let t = Instant::now();
        let cover_ok = dogcut_core::library::set_cover_frame(&card.path, Some(0.5)).is_ok();
        out.push(("project card cover".into(), t.elapsed().as_secs_f64() * 1000.0));
        if !cover_ok || dogcut_core::library::cover_image_from_file(&card.path, &cache, None).is_none() {
            out.push(("project card thumbnail check FAILED".into(), 999.0));
        }
        let t = Instant::now();
        let dup = dogcut_core::library::duplicate_project(&card.path, &projects_dir);
        out.push(("project card duplicate".into(), t.elapsed().as_secs_f64() * 1000.0));
        if let Ok(d) = dup {
            let ren = dogcut_core::library::rename_project(&d, &projects_dir, "Bench renamed");
            out.push(("project card rename".into(), 0.0));
            if let Ok(r) = ren {
                let _ = dogcut_core::library::delete_project(&r);
                out.push(("project card delete".into(), 0.0));
            } else {
                out.push(("project card rename check FAILED".into(), 999.0));
            }
        } else {
            out.push(("project card duplicate check FAILED".into(), 999.0));
        }
        app.refresh_projects();
        run_frame(ctx, &mut app);
    }
    // Home context menu and dialogs open once to catch runtime problems.
    let menu_card = app.projects.first().map(|c| c.path.clone());
    app.home_menu = menu_card.clone().map(|p| (p, Pos2::new(420.0, 320.0)));
    run_frame(ctx, &mut app);
    app.home_menu = None;
    app.home_rename = menu_card.clone().map(|p| (p, "Bench".to_string()));
    run_frame(ctx, &mut app);
    app.home_rename = None;
    app.home_delete = menu_card.clone();
    run_frame(ctx, &mut app);
    app.home_delete = None;
    if let Some(p) = menu_card.clone() {
        if let Ok(project) = Project::load(&p) {
            let duration = project.total_duration().max(0.0);
            let mut picker = CoverPicker {
                path: p,
                project,
                duration,
                time: 0.4_f64.min(duration),
                tex: None,
                tex_time: None,
            };
            picker.tex_time = None;
            app.cover_picker = Some(picker);
            run_frame(ctx, &mut app);
            app.cover_picker = None;
        }
    }
    app.show_perf = true;
    run_frame(ctx, &mut app);
    app.show_perf = false;
    app.show_export = true;
    run_frame(ctx, &mut app);
    app.show_export = false;
    app.screen = Screen::NewVideo;
    app.refresh_video_files();
    if !app.video_files.is_empty() {
        app.selected_video = Some(0);
    }
    run_frame(ctx, &mut app);
    app.screen = Screen::Editor;
    run_frame(ctx, &mut app);

    let t = Instant::now();
    app.back_to_home();
    run_frame(ctx, &mut app);
    out.push(("back to menu".into(), t.elapsed().as_secs_f64() * 1000.0));
    out
}

pub(crate) fn run_frame(ctx: &egui::Context, app: &mut DogCutApp) {
    run_frame_size(ctx, app, 1440.0, 900.0);
}

pub(crate) fn run_frame_size(ctx: &egui::Context, app: &mut DogCutApp, w: f32, h: f32) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.ui_root(ctx));
}

/// Headless layout check: the right sidebar must fit in a 1366 x 768 window at
/// its fixed width, and no control inside it may stick out to the right.
pub fn check_sidebar_layout(ctx: &egui::Context, app: &mut DogCutApp) -> Result<(), String> {
    app.screen = Screen::Editor;
    app.tool_panel_visible = true;
    app.add_text_overlay(OverlayKind::Text);
    if let Some(oid) = app.selected_overlay {
        app.edit_overlay(oid, false, |o| {
            o.text = "Sidebar fit check".into();
        });
    }
    app.inspector_tab = InspectorTab::Text;
    app.text_subtab = 0;
    run_frame_size(ctx, app, 1366.0, 768.0);
    let r = app.inspector_rect;
    if r.width() < 320.0 || r.width() > 336.0 {
        return Err(format!("right sidebar width is {:.1}px, expected about 330px", r.width()));
    }
    if r.right() > 1366.5 {
        return Err(format!("right sidebar is cut off at the right edge (right = {:.1}px)", r.right()));
    }
    if r.left() < 1366.0 - 340.0 {
        return Err(format!("right sidebar starts too far left ({:.1}px)", r.left()));
    }
    if app.inspector_content_right > r.right() + 0.5 {
        return Err(format!(
            "a control in the right sidebar is clipped (content right {:.1}px, panel right {:.1}px)",
            app.inspector_content_right,
            r.right()
        ));
    }
    // Visit every text sub-tab and inspector tab at the small size too.
    for sub in 0..3u8 {
        app.text_subtab = sub;
        run_frame_size(ctx, app, 1366.0, 768.0);
    }
    for tab in [InspectorTab::Tracking, InspectorTab::Tts, InspectorTab::Avatar, InspectorTab::Animation] {
        app.inspector_tab = tab;
        run_frame_size(ctx, app, 1366.0, 768.0);
    }
    app.inspector_tab = InspectorTab::Text;
    run_frame_size(ctx, app, 1366.0, 768.0);
    if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
        return Err("a control in a text sub-tab is clipped at 1366x768".into());
    }
    // 0.3.1: Animation tab at 1366x768: text In/Out/Loop and clip In/Out/Loop/Mix.
    app.inspector_tab = InspectorTab::Animation;
    for sub in 0..=2u8 {
        app.anim_sub = sub;
        run_frame_size(ctx, app, 1366.0, 768.0);
        if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
            return Err(format!("text animation sub-tab {sub} is clipped at 1366x768"));
        }
    }
    app.selected_overlay = None;
    app.selected_clip = app.project.tracks.iter().flat_map(|t| t.clips.iter()).map(|c| c.id).next();
    if app.selected_clip.is_some() {
        for sub in 0..=3u8 {
            app.anim_sub = sub;
            run_frame_size(ctx, app, 1366.0, 768.0);
            if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
                return Err(format!("clip animation sub-tab {sub} is clipped at 1366x768"));
            }
        }
        // 0.3.2: video, speed, audio and adjust panels at 1366x768. Force
        // controls visible (mask on, key on, speed curve custom) so nothing
        // is hidden during the fit check.
        if let Some(cid) = app.selected_clip {
            if let Some(c) = app.project.clip_mut(cid) {
                c.mask_shape = 3;
                c.key_mode = dogcut_core::model::KeyMode::Color;
                c.speed_curve = 5;
            }
        }
        app.inspector_tab = InspectorTab::Video;
        for sub in 0..=3u8 {
            app.video_sub = sub;
            run_frame_size(ctx, app, 1366.0, 768.0);
            if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
                return Err(format!("video sub-tab {sub} is clipped at 1366x768"));
            }
        }
        for tab in [InspectorTab::Audio, InspectorTab::Speed, InspectorTab::Adjust] {
            app.inspector_tab = tab;
            run_frame_size(ctx, app, 1366.0, 768.0);
            if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
                return Err(format!("clip {} tab is clipped at 1366x768", tab.label()));
            }
        }
        if let Some(cid) = app.selected_clip {
            if let Some(c) = app.project.clip_mut(cid) {
                c.mask_shape = 0;
                c.key_mode = dogcut_core::model::KeyMode::None;
                c.speed_curve = 0;
            }
        }
    }
    // 0.3.3: content panels (stickers, effects, transitions, filters and
    // captions) at 1366x768 with a clip, a sticker and a caption present.
    app.add_sticker_id(dogcut_core::stickers::STICKERS[6].id);
    let sticker_oid = app.selected_overlay;
    app.playhead = 0.2;
    app.add_caption_overlay("Panel fit check".into());
    let caption_oid = app.selected_overlay;
    app.selected_clip = app.project.tracks.iter().flat_map(|t| t.clips.iter()).map(|c| c.id).next();
    if app.selected_clip.is_some() {
        app.selected_join = app.selected_clip;
    }
    for (tab, name) in [
        (ToolTab::Stickers, "Stickers"),
        (ToolTab::Effects, "Effects"),
        (ToolTab::Transitions, "Transitions"),
        (ToolTab::Filters, "Filters"),
        (ToolTab::Captions, "Captions"),
    ] {
        app.active_tab = tab;
        run_frame_size(ctx, app, 1366.0, 768.0);
        if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
            return Err(format!("{name} panel is clipped at 1366x768"));
        }
    }
    if let Some(id) = sticker_oid {
        app.select_overlay(Some(id));
        app.inspector_tab = InspectorTab::Video;
        run_frame_size(ctx, app, 1366.0, 768.0);
        if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
            return Err("sticker inspector is clipped at 1366x768".into());
        }
        app.inspector_tab = InspectorTab::Animation;
        run_frame_size(ctx, app, 1366.0, 768.0);
        if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
            return Err("sticker animation tab is clipped at 1366x768".into());
        }
    }
    if let Some(id) = caption_oid {
        app.select_overlay(Some(id));
        app.active_tab = ToolTab::Captions;
        app.inspector_tab = InspectorTab::Video;
        run_frame_size(ctx, app, 1366.0, 768.0);
        if app.inspector_content_right > app.inspector_rect.right() + 0.5 {
            return Err("caption inspector is clipped at 1366x768".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod visual_tests {
    static APP_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn lock_app() -> std::sync::MutexGuard<'static, ()> {
        APP_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    use super::*;
    use dogcut_core::art;
    use eframe::egui::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
    use eframe::egui::{TextureId, FullOutput};
    use std::collections::HashMap;

    struct Tex {
        w: usize,
        h: usize,
        px: Vec<Color32>,
    }

    fn apply_textures(texes: &mut HashMap<TextureId, Tex>, out: &FullOutput) {
        for (id, delta) in &out.textures_delta.set {
            let (w, h, px): (usize, usize, Vec<Color32>) = match &delta.image {
                ImageData::Color(img) => (img.size[0], img.size[1], img.pixels.clone()),
                ImageData::Font(f) => {
                    let mut v = Vec::with_capacity(f.size[0] * f.size[1]);
                    for c in &f.pixels {
                        let a = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                        v.push(Color32::from_rgba_premultiplied(a, a, a, a));
                    }
                    (f.size[0], f.size[1], v)
                }
            };
            let entry = texes.entry(*id).or_insert(Tex { w, h, px: Vec::new() });
            if let Some([ox, oy]) = delta.pos {
                for y in 0..h {
                    for x in 0..w {
                        let (tx, ty) = (ox + x, oy + y);
                        if tx < entry.w && ty < entry.h {
                            entry.px[ty * entry.w + tx] = px[y * w + x];
                        }
                    }
                }
            } else {
                entry.w = w;
                entry.h = h;
                entry.px = px;
            }
        }
        for id in &out.textures_delta.free {
            texes.remove(id);
        }
    }

    fn rasterize(
        prims: Vec<ClippedPrimitive>,
        texes: &HashMap<TextureId, Tex>,
        fb: &mut [u8],
        w: usize,
        h: usize,
        ppp: f32,
        bg: Color32,
    ) {
        for (i, p) in fb.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let _ = i;
            p[0] = bg.r();
            p[1] = bg.g();
            p[2] = bg.b();
            p[3] = 255;
        }
        for cp in prims {
            let Primitive::Mesh(mesh) = cp.primitive else { continue };
            let Some(tex) = texes.get(&mesh.texture_id) else { continue };
            let clip = cp.clip_rect;
            let cx0 = (clip.min.x * ppp).floor().max(0.0) as i32;
            let cy0 = (clip.min.y * ppp).floor().max(0.0) as i32;
            let cx1 = (clip.max.x * ppp).ceil().min(w as f32) as i32;
            let cy1 = (clip.max.y * ppp).ceil().min(h as f32) as i32;
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v: [Vertex; 3] = [
                    mesh.vertices[tri[0] as usize],
                    mesh.vertices[tri[1] as usize],
                    mesh.vertices[tri[2] as usize],
                ];
                let p0 = [v[0].pos.x * ppp, v[0].pos.y * ppp];
                let p1 = [v[1].pos.x * ppp, v[1].pos.y * ppp];
                let p2 = [v[2].pos.x * ppp, v[2].pos.y * ppp];
                let area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (p1[1] - p0[1]);
                if area.abs() < 1e-6 {
                    continue;
                }
                let minx = p0[0].min(p1[0]).min(p2[0]).floor().max(cx0 as f32) as i32;
                let maxx = p0[0].max(p1[0]).max(p2[0]).ceil().min((cx1 - 1) as f32) as i32;
                let miny = p0[1].min(p1[1]).min(p2[1]).floor().max(cy0 as f32) as i32;
                let maxy = p0[1].max(p1[1]).max(p2[1]).ceil().min((cy1 - 1) as f32) as i32;
                if maxx < minx || maxy < miny {
                    continue;
                }
                for y in miny..=maxy {
                    for x in minx..=maxx {
                        let qx = x as f32 + 0.5;
                        let qy = y as f32 + 0.5;
                        let w0 = ((p1[0] - qx) * (p2[1] - qy) - (p2[0] - qx) * (p1[1] - qy)) / area;
                        let w1 = ((p2[0] - qx) * (p0[1] - qy) - (p0[0] - qx) * (p2[1] - qy)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                            continue;
                        }
                        let u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x;
                        let vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                        let tx = ((u * tex.w as f32).floor() as i32).clamp(0, tex.w as i32 - 1) as usize;
                        let ty = ((vv * tex.h as f32).floor() as i32).clamp(0, tex.h as i32 - 1) as usize;
                        let tc = tex.px[ty * tex.w + tx];
                        let mix = |k: usize| -> f32 {
                            w0 * v[0].color[k] as f32 + w1 * v[1].color[k] as f32 + w2 * v[2].color[k] as f32
                        };
                        let (cr, cg, cb, ca) = (mix(0), mix(1), mix(2), mix(3));
                        let sa = ca / 255.0 * (tc.a() as f32 / 255.0);
                        if sa <= 0.001 {
                            continue;
                        }
                        let sr = (tc.r() as f32 * cr / 255.0) * sa / 255.0 * 255.0;
                        let sg = (tc.g() as f32 * cg / 255.0) * sa / 255.0 * 255.0;
                        let sb = (tc.b() as f32 * cb / 255.0) * sa / 255.0 * 255.0;
                        let dst = &mut fb[(y as usize * w + x as usize) * 4..][..4];
                        dst[0] = (sr + dst[0] as f32 * (1.0 - sa)).clamp(0.0, 255.0) as u8;
                        dst[1] = (sg + dst[1] as f32 * (1.0 - sa)).clamp(0.0, 255.0) as u8;
                        dst[2] = (sb + dst[2] as f32 * (1.0 - sa)).clamp(0.0, 255.0) as u8;
                        dst[3] = 255;
                    }
                }
            }
        }
    }

    fn shot_frame(
        ctx: &egui::Context,
        app: &mut DogCutApp,
        texes: &mut HashMap<TextureId, Tex>,
        w: usize,
        h: usize,
    ) -> image::RgbaImage {
        // Advance the frame clock so egui fade-in animations finish in shots.
        static SHOT_CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let tick = SHOT_CLOCK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32))),
            time: Some(1000.0 + tick as f64 * 5.0),
            ..Default::default()
        };
        let out = ctx.run(input, |c| app.ui_root(c));
        apply_textures(texes, &out);
        let prims = ctx.tessellate(out.shapes, 1.0);
        let mut fb = vec![0u8; w * h * 4];
        let bg = theme::bg();
        rasterize(prims, texes, &mut fb, w, h, 1.0, bg);
        image::RgbaImage::from_raw(w as u32, h as u32, fb).unwrap_or_else(|| image::RgbaImage::new(w as u32, h as u32))
    }

    #[test]
    fn four_themes_are_distinct_and_style_every_surface() {
        let _app_lock = lock_app();
        let kinds = ThemeKind::ALL;
        assert_eq!(kinds.len(), 4);
        assert_eq!(ThemeKind::default(), ThemeKind::Black);
        let mut seen: Vec<(u8, u8, u8, u8, u8, u8, u8, u8, u8)> = Vec::new();
        let lum = |c: Color32| c.r() as f32 * 0.299 + c.g() as f32 * 0.587 + c.b() as f32 * 0.114;
        for k in kinds {
            assert_eq!(ThemeKind::from_id(k.id()), k);
            theme::set_current(k);
            // Text stays readable on its background on every theme.
            let (bg, tx) = (theme::bg(), theme::text());
            assert!((lum(bg) - lum(tx)).abs() > 80.0, "theme {:?} has low text contrast", k);
            // All surfaces move together with the theme.
            assert_ne!(theme::panel(), theme::border_soft());
            assert_ne!(theme::raised(), theme::hover());
            if k != ThemeKind::Black {
                assert_ne!(
                    theme::shade(30, 30, 32),
                    Color32::from_rgb(30, 30, 32),
                    "shade must follow the active theme"
                );
            }
            seen.push((
                k.id(), bg.r(), bg.g(), bg.b(), theme::panel().r(), theme::text().r(),
                theme::border().r(), theme::raised().r(), theme::shade(228, 228, 228).r(),
            ));
        }
        for i in 0..seen.len() {
            for j in i + 1..seen.len() {
                assert_ne!(seen[i].1..=seen[i].8, seen[j].1..=seen[j].8, "themes {} and {} are identical", i, j);
            }
        }
        theme::set_current(ThemeKind::Black);
        assert!(lum(theme::bg()) < 40.0, "Black is the dark default");
        theme::set_current(ThemeKind::White);
        assert!(lum(theme::bg()) > 200.0, "White is light");
        theme::set_current(ThemeKind::LightAzure);
        let a = theme::bg();
        assert!(a.b() >= a.r() + 60, "Light Azure must be clearly blue, not near white");
        for surface in [theme::panel(), theme::panel_2(), theme::raised(), theme::hover(), theme::active(), theme::border_soft()] {
            assert!(surface.b() >= surface.r() + 40, "every Light Azure surface must be blue-tinted");
        }
        theme::set_current(ThemeKind::LightRose);
        let r = theme::bg();
        assert!(r.r() >= r.b() + 25 && r.r() >= r.g() + 50, "Light Rose must be clearly pink, not near white");
        for surface in [theme::panel(), theme::panel_2(), theme::raised(), theme::hover(), theme::active(), theme::border_soft()] {
            assert!(surface.r() >= surface.b() + 15 && surface.r() > surface.g(), "every Light Rose surface must be pink-tinted");
        }
        theme::set_current(ThemeKind::Black);
    }

    /// Offline CPU screenshots of the real app UI for each theme and the text
    /// preset grid. Ignored by default; run with:
    /// DOGCUT_SHOT_DIR=docs/shots cargo test -p dogcut-app theme_screenshots -- --ignored --nocapture
    #[test]
    #[ignore]
    fn theme_screenshots() {
        let dir = std::env::var("DOGCUT_SHOT_DIR").unwrap_or_else(|_| "target/shots".into());
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        let work = std::env::temp_dir().join("dogcut-shots");
        let _ = std::fs::create_dir_all(&work);
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let tools = MediaTools::discover();
        let mut app = DogCutApp::build(&ctx, tools, work.join("cache"), work.join("projects"));
        app.screen = Screen::Editor;
        app.add_text_overlay(OverlayKind::Text);
        if let Some(oid) = app.selected_overlay {
            app.edit_overlay(oid, false, |o| {
                o.text = "Your text".into();
                o.size = 0.09;
                art::apply_style_preset(o, 5);
            });
            app.selected_overlay = Some(oid);
        }
        app.inspector_tab = InspectorTab::Text;
        app.text_subtab = 0;
        app.active_tab = ToolTab::Text;
        app.tool_panel_visible = true;
        let (w, h) = (1600usize, 900usize);
        let mut texes: HashMap<TextureId, Tex> = HashMap::new();
        for kind in ThemeKind::ALL {
            app.set_theme(&ctx, kind);
            let slug = kind.label().to_lowercase().replace(' ', "-");
            // Editor with the text panel open.
            app.screen = Screen::Editor;
            let mut img = image::RgbaImage::new(w as u32, h as u32);
            for _ in 0..4 {
                img = shot_frame(&ctx, &mut app, &mut texes, w, h);
            }
            let path = dir.join(format!("theme-{slug}.png"));
            img.save(&path).expect("save theme screenshot");
            println!("wrote {}", path.display());
            // Home screen: start, new project and recent projects.
            app.screen = Screen::Home;
            let mut home = image::RgbaImage::new(w as u32, h as u32);
            for _ in 0..4 {
                home = shot_frame(&ctx, &mut app, &mut texes, w, h);
            }
            let hpath = dir.join(format!("home-{slug}.png"));
            home.save(&hpath).expect("save home screenshot");
            println!("wrote {}", hpath.display());
            app.screen = Screen::Editor;
        }
        // Content panel shots in the default theme.
        app.set_theme(&ctx, ThemeKind::Black);
        app.selected_overlay = None;
        for (tab, name) in [(ToolTab::Stickers, "panel-stickers"), (ToolTab::Captions, "panel-captions")] {
            app.active_tab = tab;
            let mut img = image::RgbaImage::new(w as u32, h as u32);
            for _ in 0..3 {
                img = shot_frame(&ctx, &mut app, &mut texes, w, h);
            }
            let path = dir.join(format!("{name}.png"));
            img.save(&path).expect("save panel screenshot");
            println!("wrote {}", path.display());
        }

        // 0.4.24 full surface tour: a demo project with two touching video
        // clips and one audio clip, then every panel, menu and dialog.
        {
            let snap = |app: &mut DogCutApp, texes: &mut HashMap<TextureId, Tex>, name: &str, frames: usize, sw: usize, sh: usize| {
                let mut img = image::RgbaImage::new(sw as u32, sh as u32);
                for _ in 0..frames {
                    img = shot_frame(&ctx, app, texes, sw, sh);
                }
                let path = dir.join(format!("{name}.png"));
                img.save(&path).expect("save surface screenshot");
                println!("wrote {}", path.display());
            };
            let mut p = Project::new();
            p.name = "Demo".into();
            let aid = p.add_asset(Asset {
                id: 0,
                name: "clip.mp4".into(),
                path: work.join("clip.mp4"),
                kind: TrackKind::Video,
                duration: 20.0,
                width: 1920,
                height: 1080,
                fps: 30.0,
                has_audio: true,
                cache_key: "shot-clip".into(),
                is_image: false,
            });
            let c1 = p.add_clip(0, aid, 0.0, 0.0, 5.0, 1.0).unwrap();
            let c2 = p.add_clip(0, aid, 5.0, 0.0, 4.0, 1.0).unwrap();
            let _ = p.add_clip(2, aid, 0.0, 0.0, 9.0, 1.0);
            if let Some(c) = p.clip_mut(c2) {
                c.transition_in = 2;
                c.transition_dur = 0.5;
            }
            if let Some(c) = p.clip_mut(c1) {
                c.effect_id = 1;
                c.effect_intensity = 0.8;
                c.filter_id = 1;
                c.filter_strength = 0.85;
                c.mask_shape = 1;
            }
            app.project = p;
            app.playhead = 1.2;
            app.last_timeline_width = 1100.0;
            app.fit_timeline();
            app.screen = Screen::Editor;
            app.tool_panel_visible = true;
            app.selected_overlay = None;
            app.selected_clip = Some(c1);
            app.selected_join = Some(c2);
            app.inspector_tab = InspectorTab::Video;
            app.video_sub = 0;
            app.active_tab = ToolTab::Effects;
            snap(&mut app, &mut texes, "editor-timeline", 4, w, h);

            app.active_tab = ToolTab::Effects;
            snap(&mut app, &mut texes, "panel-effects", 3, w, h);
            app.active_tab = ToolTab::Transitions;
            snap(&mut app, &mut texes, "panel-transitions", 3, w, h);
            app.active_tab = ToolTab::Filters;
            snap(&mut app, &mut texes, "panel-filters", 3, w, h);
            app.active_tab = ToolTab::Stickers;
            snap(&mut app, &mut texes, "panel-stickers-clip", 3, w, h);

            // Adjust, Speed, Masks, Background removal and Keyframe tabs.
            app.active_tab = ToolTab::Text;
            app.inspector_tab = InspectorTab::Adjust;
            snap(&mut app, &mut texes, "panel-adjust", 3, w, h);
            app.inspector_tab = InspectorTab::Speed;
            snap(&mut app, &mut texes, "panel-speed", 3, w, h);
            app.inspector_tab = InspectorTab::Video;
            app.video_sub = 2;
            snap(&mut app, &mut texes, "panel-masks", 3, w, h);
            app.video_sub = 1;
            snap(&mut app, &mut texes, "panel-remove-bg", 3, w, h);
            app.video_sub = 0;
            app.inspector_tab = InspectorTab::Keyframe;
            snap(&mut app, &mut texes, "panel-keyframes", 3, w, h);
            app.inspector_tab = InspectorTab::Animation;
            snap(&mut app, &mut texes, "panel-animation", 3, w, h);

            // Auto captions panel with one caption in the list.
            app.selected_clip = None;
            app.selected_overlay = None;
            app.active_tab = ToolTab::Captions;
            app.caption_input = "Hello DogCut".into();
            app.add_caption_overlay("Hello DogCut".into());
            app.selected_overlay = None;
            snap(&mut app, &mut texes, "panel-auto-captions", 3, w, h);

            // Text basic and the full style grid on a taller window.
            app.active_tab = ToolTab::Text;
            app.add_text_overlay(OverlayKind::Text);
            if let Some(oid) = app.selected_overlay {
                app.edit_overlay(oid, false, |o| {
                    o.text = "Your text".into();
                    o.size = 0.09;
                    art::apply_style_preset(o, 5);
                });
                app.selected_overlay = Some(oid);
            }
            app.inspector_tab = InspectorTab::Text;
            app.text_subtab = 0;
            snap(&mut app, &mut texes, "panel-text-basic", 3, w, h);
            snap(&mut app, &mut texes, "panel-text-styles", 3, w, 1400);
            app.selected_overlay = None;

            // Export dialog, ratio menu, shortcuts and right-click menus.
            app.show_export = true;
            snap(&mut app, &mut texes, "dialog-export", 3, w, h);
            app.show_export = false;
            app.aspect_menu_pos = Some(Pos2::new(980.0, 62.0));
            app.aspect_menu_fresh = true;
            snap(&mut app, &mut texes, "menu-ratio", 3, w, h);
            app.aspect_menu_pos = None;
            app.help_open = true;
            snap(&mut app, &mut texes, "panel-shortcuts", 3, w, h);
            app.help_open = false;
            app.clip_menu = Some((c1, Pos2::new(640.0, 600.0)));
            snap(&mut app, &mut texes, "menu-clip", 3, w, h);
            app.clip_menu = None;
            app.tl_empty_menu = Some(Pos2::new(640.0, 600.0));
            snap(&mut app, &mut texes, "menu-timeline-empty", 3, w, h);
            app.tl_empty_menu = None;
            app.home_menu = Some((work.join("Demo.dogcut"), Pos2::new(640.0, 600.0)));
            app.screen = Screen::Home;
            snap(&mut app, &mut texes, "menu-home-card", 3, w, h);
            app.home_menu = None;
            app.screen = Screen::Editor;
            app.show_settings = true;
            snap(&mut app, &mut texes, "panel-settings", 3, w, h);
            app.show_settings = false;
        }
    }

    #[test]
    fn detach_audio_copy_settings_and_text_preset() {
        let _app_lock = lock_app();
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let tools = MediaTools::discover();
        let work = std::env::temp_dir().join("dogcut-048-app-test");
        let _ = std::fs::create_dir_all(&work);
        let mut app = DogCutApp::build(&ctx, tools, work.join("cache"), work.join("projects"));
        app.screen = Screen::Editor;
        let mut p = dogcut_core::model::Project::new();
        let aid = p.add_asset(dogcut_core::model::Asset {
            id: 0,
            name: "clip.mp4".into(),
            path: work.join("clip.mp4"),
            kind: dogcut_core::model::TrackKind::Video,
            duration: 8.0,
            width: 640,
            height: 360,
            fps: 30.0,
            has_audio: true,
            cache_key: "detach-test".into(),
            is_image: false,
        });
        let c1 = p.add_clip(0, aid, 0.0, 0.0, 3.0, 0.6).unwrap();
        let c2 = p.add_clip(0, aid, 3.0, 0.0, 3.0, 1.0).unwrap();
        {
            let c = p.clip_mut(c1).unwrap();
            c.brightness = 0.25;
            c.scale = 0.8;
            c.mask_shape = 3;
            c.key_mode = dogcut_core::model::KeyMode::Color;
            c.fade_in = 0.5;
            c.duck = true;
            c.speed_curve = 5;
            c.speed_points = vec![0.4, 2.0, 0.7];
            c.set_keyframe_at(0.0);
            c.set_keyframe_at(1.0);
            for k in c.keyframes.iter_mut() {
                k.volume = 0.4;
            }
        }
        app.project = p;
        // Copy and paste settings to a fresh clip.
        app.copy_clip_settings(c1);
        app.paste_clip_settings(c2);
        let dst = app.project.clip(c2).unwrap();
        assert!((dst.brightness - 0.25).abs() < 1e-6);
        assert!((dst.scale - 0.8).abs() < 1e-6);
        assert_eq!(dst.mask_shape, 3);
        assert_eq!(dst.key_mode, dogcut_core::model::KeyMode::Color);
        assert_eq!(dst.speed_curve, 5);
        assert_eq!(dst.speed_points, vec![0.4, 2.0, 0.7]);
        // The source clip still has its own volume and timing.
        assert!((app.project.clip(c1).unwrap().volume - 0.6).abs() < 1e-6);
        // Detach audio: new audio clip keeps the sound settings, video is silent.
        app.extract_audio_from_clip(c1);
        let vid = app.project.clip(c1).unwrap().clone();
        assert!(vid.muted && vid.volume == 0.0);
        assert!(vid.keyframes.iter().all(|k| k.volume == 0.0));
        let mut found = None;
        for t in app.project.tracks.iter() {
            if t.kind == dogcut_core::model::TrackKind::Audio {
                for c in t.clips.iter() {
                    if (c.start - 0.0).abs() < 1e-6 && (c.duration - 3.0).abs() < 1e-6 {
                        found = Some(c.clone());
                    }
                }
            }
        }
        let aud = found.expect("audio clip on an audio track");
        assert!((aud.volume - 0.6).abs() < 1e-6);
        assert!((aud.fade_in - 0.5).abs() < 1e-6);
        assert!(aud.duck);
        assert!(aud.keyframes.iter().any(|k| (k.volume - 0.4).abs() < 1e-6));
        assert_eq!(aud.speed_curve, 5);
        assert_eq!(aud.speed_points, vec![0.4, 2.0, 0.7]);
        // Save as my preset for text blocks.
        app.add_text_overlay(dogcut_core::model::OverlayKind::Text);
        let oid = app.selected_overlay.expect("text overlay");
        app.save_text_preset(oid);
        assert_eq!(app.my_text_presets.len(), 1);
    }

    #[test]
    fn fade_drag_clamps_to_45_percent() {
        let v = DogCutApp::fade_drag_value(0.5, 1.0, 4.0, true);
        assert!((v - 1.5).abs() < 1e-6);
        let v = DogCutApp::fade_drag_value(0.5, -2.0, 4.0, true);
        assert_eq!(v, 0.0);
        // Fade out grows when the pointer moves left.
        let v = DogCutApp::fade_drag_value(0.2, -0.6, 4.0, false);
        assert!((v - 0.8).abs() < 1e-6);
        // The cap is 45 percent of 4.0 seconds = 1.8 seconds.
        let v = DogCutApp::fade_drag_value(1.0, 5.0, 4.0, true);
        assert!((v - 1.8).abs() < 1e-5, "cap {v}");
    }

    #[test]
    fn timeline_zoom_keeps_playhead_in_view() {
        let _app_lock = lock_app();
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let tools = MediaTools::discover();
        let work = std::env::temp_dir().join("dogcut-zoom-test");
        let _ = std::fs::create_dir_all(&work);
        let mut app = DogCutApp::build(&ctx, tools, work.join("cache"), work.join("projects"));
        app.screen = Screen::Editor;
        let mut p = dogcut_core::model::Project::new();
        let aid = p.add_asset(dogcut_core::model::Asset {
            id: 0,
            name: "a.mp4".into(),
            path: work.join("a.mp4"),
            kind: dogcut_core::model::TrackKind::Video,
            duration: 120.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: false,
            cache_key: "zoom-test".into(),
            is_image: false,
        });
        p.add_clip(0, aid, 0.0, 0.0, 120.0, 1.0).unwrap();
        app.project = p;
        app.tl_content = egui::Rect::from_min_size(egui::Pos2::new(100.0, 500.0), egui::Vec2::new(800.0, 300.0));
        app.zoom = 10.0;
        app.playhead = 30.0;
        app.scroll_x = 100.0;
        // On screen at x = 200 in the content area; zoom in keeps it there.
        app.set_timeline_zoom(20.0);
        assert_eq!(app.zoom, 20.0);
        let screen_x = app.playhead as f32 * app.zoom - app.scroll_x;
        assert!((screen_x - 200.0).abs() < 1.0, "playhead moved to {screen_x}");
        // Off screen right: zoom brings it back into view.
        app.zoom = 10.0;
        app.playhead = 100.0;
        app.scroll_x = 0.0;
        app.set_timeline_zoom(20.0);
        let screen_x = app.playhead as f32 * app.zoom - app.scroll_x;
        assert!((0.0..=800.0).contains(&screen_x), "playhead at {screen_x}");
    }

    #[test]
    fn trim_to_playhead_keeps_the_right_half() {
        let _app_lock = lock_app();
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let tools = MediaTools::discover();
        let work = std::env::temp_dir().join("dogcut-trim-test");
        let _ = std::fs::create_dir_all(&work);
        let mut app = DogCutApp::build(&ctx, tools, work.join("cache"), work.join("projects"));
        app.screen = Screen::Editor;
        let mut p = dogcut_core::model::Project::new();
        let aid = p.add_asset(dogcut_core::model::Asset {
            id: 0,
            name: "a.mp4".into(),
            path: work.join("a.mp4"),
            kind: dogcut_core::model::TrackKind::Video,
            duration: 20.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: false,
            cache_key: "trim-test".into(),
            is_image: false,
        });
        let cid = p.add_clip(0, aid, 1.0, 2.0, 4.0, 1.0).unwrap();
        p.clip_mut(cid).unwrap().speed = 2.0;
        app.project = p;
        // Playhead before the clip does nothing.
        app.playhead = 0.5;
        app.trim_clip_to_playhead(cid, false);
        assert!((app.project.clip(cid).unwrap().start - 1.0).abs() < 1e-9);
        // Trim the start to the playhead at 2.0 s: 1 s of timeline = 2 s of source.
        app.playhead = 2.0;
        app.trim_clip_to_playhead(cid, false);
        let c = app.project.clip(cid).unwrap();
        assert!((c.start - 2.0).abs() < 1e-9, "start {}", c.start);
        assert!((c.duration - 3.0).abs() < 1e-9, "duration {}", c.duration);
        assert!((c.in_point - 4.0).abs() < 1e-9, "in_point {}", c.in_point);
        // Trim the end to the playhead at 3.0 s keeps the first second.
        app.playhead = 3.0;
        app.trim_clip_to_playhead(cid, true);
        let c = app.project.clip(cid).unwrap();
        assert!((c.start - 2.0).abs() < 1e-9);
        assert!((c.duration - 1.0).abs() < 1e-9, "duration {}", c.duration);
        // Undo brings the full clip back.
        app.undo();
        let c = app.project.clip(cid).unwrap();
        assert!((c.duration - 3.0).abs() < 1e-9, "undo duration {}", c.duration);
    }

    #[test]
    fn zoom_to_selection_fits_the_clip() {
        let _app_lock = lock_app();
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let tools = MediaTools::discover();
        let work = std::env::temp_dir().join("dogcut-zoomsel-test");
        let _ = std::fs::create_dir_all(&work);
        let mut app = DogCutApp::build(&ctx, tools, work.join("cache"), work.join("projects"));
        app.screen = Screen::Editor;
        let mut p = dogcut_core::model::Project::new();
        let aid = p.add_asset(dogcut_core::model::Asset {
            id: 0,
            name: "a.mp4".into(),
            path: work.join("a.mp4"),
            kind: dogcut_core::model::TrackKind::Video,
            duration: 40.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: false,
            cache_key: "zoom-test".into(),
            is_image: false,
        });
        let cid = p.add_clip(0, aid, 10.0, 0.0, 20.0, 1.0).unwrap();
        app.project = p;
        app.last_timeline_width = 1040.0;
        app.zoom = 10.0;
        app.scroll_x = 0.0;
        // With no selection the zoom stays where it was.
        app.zoom_to_selection();
        assert!((app.zoom - 10.0).abs() < 1e-6);
        app.selected_clips = vec![cid];
        app.zoom_to_selection();
        let width = 1000.0_f32;
        let left = 10.0 * app.zoom - app.scroll_x;
        let right = 30.0 * app.zoom - app.scroll_x;
        assert!((0.0..40.0).contains(&left), "left edge at {left}");
        assert!(right <= width && right > width - 40.0, "right edge at {right}");
    }

}
