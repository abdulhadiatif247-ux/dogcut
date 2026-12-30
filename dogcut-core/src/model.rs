use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROJECT_VERSION: u32 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Video,
    Audio,
}

impl TrackKind {
    pub fn prefix(self) -> &'static str {
        match self {
            TrackKind::Video => "V",
            TrackKind::Audio => "A",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub id: u64,
    pub name: String,
    pub path: PathBuf,
    pub kind: TrackKind,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
    pub cache_key: String,
    /// Still photo imported as a clip.
    #[serde(default)]
    pub is_image: bool,
}

/// 0.4.13 colour curves: 0 All, 1 Red, 2 Green, 3 Blue. Each has three
/// interior points (x, y) in 0..1; endpoints 0,0 and 1,1 are fixed.
pub fn default_color_curves() -> [[[f32; 2]; 3]; 4] {
    [
        [[0.25, 0.25], [0.5, 0.5], [0.75, 0.75]],
        [[0.25, 0.25], [0.5, 0.5], [0.75, 0.75]],
        [[0.25, 0.25], [0.5, 0.5], [0.75, 0.75]],
        [[0.25, 0.25], [0.5, 0.5], [0.75, 0.75]],
    ]
}

fn default_caption_style() -> u8 {
    1
}

fn default_key_color() -> [u8; 3] {
    [0, 177, 64]
}

fn default_key_tolerance() -> f32 {
    0.35
}

fn default_key_feather() -> f32 {
    0.15
}

fn default_key_spill() -> f32 {
    0.6
}

/// Colour key mode on a clip. Chroma is the green screen tool, Color is the
/// any-solid-colour tool and Background is the edge-colour cutout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum KeyMode {
    #[default]
    None,
    Chroma,
    Color,
    Background,
}

/// Watermark remover mode for the whole project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WatermarkMode {
    #[default]
    Off,
    Delogo,
    Blur,
    Clone,
}

fn default_watermark_box() -> [f32; 4] {
    [0.76, 0.04, 0.18, 0.12]
}

fn one() -> f32 {
    1.0
}

fn default_speed() -> f32 {
    1.0
}

fn default_anim_dur() -> f32 {
    0.8
}

fn default_loop_dur() -> f32 {
    2.0
}

fn default_trans_dur() -> f32 {
    0.5
}

fn default_half() -> f32 {
    0.5
}

fn default_pitch_speed() -> bool {
    false
}

/// Keyframe for clip motion and sound. `time` is seconds from clip start.
/// Values hold before the first key and after the last; between keys they
/// change in a straight line.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ClipKeyframe {
    #[serde(default)]
    pub time: f64,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "one")]
    pub volume: f32,
    /// 0.4.11 easing for the segment that starts at this keyframe:
    /// 0 linear, 1 ease in, 2 ease out, 3 ease in and out, 4 hold.
    #[serde(default)]
    pub easing: u8,
}

/// 0.4.11 keyframe easing curve for u in 0..1.
pub fn ease_u(easing: u8, u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    match easing {
        1 => u * u,
        2 => 1.0 - (1.0 - u) * (1.0 - u),
        3 => u * u * (3.0 - 2.0 * u),
        4 => 0.0,
        _ => u,
    }
}

/// 0.4.11 names for the easing menu.
pub fn easing_name(easing: u8) -> &'static str {
    match easing {
        1 => "Ease in",
        2 => "Ease out",
        3 => "Ease in and out",
        4 => "Hold",
        _ => "Linear",
    }
}

/// True when a clip counts as voice for Ducking: its file name says voice, or
/// Voice boost is on.
pub fn is_voice_clip(asset_name: &str, voice_boost: f32) -> bool {
    let n = asset_name.to_ascii_lowercase();
    n.starts_with("voice") || n.contains("voice-") || n.contains("voiceover") || voice_boost > 0.1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub asset_id: u64,
    /// Timeline position in seconds.
    pub start: f64,
    /// First used second inside the source file.
    pub in_point: f64,
    /// Length on the timeline in seconds.
    pub duration: f64,
    /// Linear gain. 1.0 is original volume, 2.0 is +6 dB.
    pub volume: f32,
    /// Size of the clip inside the frame. 1.0 fills the frame.
    #[serde(default = "one")]
    pub scale: f32,
    /// Horizontal offset as a share of the frame width (-0.5..0.5).
    #[serde(default)]
    pub pos_x: f32,
    /// Vertical offset as a share of the frame height (-0.5..0.5).
    #[serde(default)]
    pub pos_y: f32,
    /// Playback speed. 1.0 is normal speed.
    #[serde(default = "default_speed")]
    pub speed: f32,
    /// Fit or Fill inside the canvas. True: Fit keeps the whole picture with
    /// black bars. False (default): Fill covers the canvas and crops the edges.
    #[serde(default)]
    pub fit: bool,
    /// Play the clip backwards (picture and own audio).
    #[serde(default)]
    pub reverse: bool,
    /// 0.4.6 crop box on the source picture, in 0..1 fractions of the frame.
    #[serde(default)]
    pub crop_on: bool,
    #[serde(default)]
    pub crop_x: f32,
    #[serde(default)]
    pub crop_y: f32,
    #[serde(default = "one")]
    pub crop_w: f32,
    #[serde(default = "one")]
    pub crop_h: f32,
    /// Quarter turns clockwise: 0, 1, 2, 3.
    #[serde(default)]
    pub rotate90: u8,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
    /// Fade in from black, in seconds.
    #[serde(default)]
    pub fade_in: f32,
    /// Fade out to black, in seconds.
    #[serde(default)]
    pub fade_out: f32,
    /// Brightness change (-0.5..0.5).
    #[serde(default)]
    pub brightness: f32,
    /// Contrast (1.0 is neutral).
    #[serde(default = "one")]
    pub contrast: f32,
    /// Saturation (1.0 is neutral, 0.0 is black and white).
    #[serde(default = "one")]
    pub saturation: f32,
    /// Blur strength. 0.0 is sharp.
    #[serde(default)]
    pub blur: f32,
    /// Colour key / background remover settings.
    #[serde(default)]
    pub key_mode: KeyMode,
    #[serde(default = "default_key_color")]
    pub key_color: [u8; 3],
    #[serde(default = "default_key_tolerance")]
    pub key_tolerance: f32,
    #[serde(default = "default_key_feather")]
    pub key_feather: f32,
    #[serde(default = "default_key_spill")]
    pub key_spill: f32,
    /// 0.3.2 video tools: rotation in degrees, opacity and blend mode.
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    /// 0 normal, 1 screen, 2 multiply.
    #[serde(default)]
    pub blend: u8,
    /// Edge shrink for the colour keyer (0..1).
    #[serde(default)]
    pub key_shrink: f32,
    /// Mask shape: 0 none, 1 linear, 2 mirror, 3 circle, 4 rectangle,
    /// 5 heart, 6 star, 7 triangle.
    #[serde(default)]
    pub mask_shape: u8,
    #[serde(default = "default_half")]
    pub mask_x: f32,
    #[serde(default = "default_half")]
    pub mask_y: f32,
    #[serde(default = "default_half")]
    pub mask_w: f32,
    #[serde(default = "default_half")]
    pub mask_h: f32,
    #[serde(default)]
    pub mask_feather: f32,
    #[serde(default)]
    pub mask_rot: f32,
    #[serde(default)]
    pub mask_invert: bool,
    /// 0.3.2 adjust tools.
    #[serde(default)]
    pub adjust_exposure: f32,
    #[serde(default)]
    pub adjust_highlights: f32,
    #[serde(default)]
    pub adjust_shadows: f32,
    #[serde(default)]
    pub adjust_temp: f32,
    #[serde(default)]
    pub adjust_tint: f32,
    #[serde(default)]
    pub adjust_sharpen: f32,
    #[serde(default)]
    pub adjust_vignette: f32,
    /// 0.4.13 colour curves for All, Red, Green and Blue.
    #[serde(default = "default_color_curves")]
    pub color_curves: [[[f32; 2]; 3]; 4],
    /// 0.4.14 clip label name (empty = asset name).
    #[serde(default)]
    pub name: String,
    /// 0.4.14 CapCut colour label: 0 none, 1 red, 2 orange, 3 yellow,
    /// 4 green, 5 blue, 6 purple, 7 pink, 8 grey.
    #[serde(default)]
    pub color: u8,
    /// 0.3.2 speed curve: 0 constant, 1 montage, 2 hero, 3 bullet time,
    /// 4 jump cut, 5 custom ramp.
    #[serde(default)]
    pub speed_curve: u8,
    #[serde(default)]
    pub speed_ramp: f32,
    /// 0.4.8 custom speed curve: 3 to 5 relative speed points, evenly spaced in time.
    #[serde(default)]
    pub speed_points: Vec<f32>,
    /// True: pitch follows speed (resample). False: pitch stays constant.
    #[serde(default = "default_pitch_speed")]
    pub pitch_speed: bool,
    /// 0.3.2 audio tab: own audio fade in/out seconds.
    #[serde(default)]
    pub audio_fade_in: f32,
    #[serde(default)]
    pub audio_fade_out: f32,
    /// Noise reduction amount 0..1 (0 = off).
    #[serde(default)]
    pub nr_amount: f32,
    #[serde(default)]
    pub voice_boost: f32,
    #[serde(default)]
    pub bass: f32,
    #[serde(default)]
    pub treble: f32,
    /// 0.4.9 equalizer: mid band 0..1 (0 = flat).
    #[serde(default)]
    pub eq_mid: f32,
    /// 0.4.9 normalize loudness button (plain gain to a steady peak).
    #[serde(default)]
    pub normalize: bool,
    #[serde(default)]
    pub reverb: f32,
    #[serde(default)]
    pub muted: bool,
    /// 0.3.1 animations: preset ids per slot (0 = none, 1..24 = preset).
    #[serde(default)]
    pub anim_in: u32,
    #[serde(default)]
    pub anim_out: u32,
    #[serde(default)]
    pub anim_loop: u32,
    #[serde(default = "default_anim_dur")]
    pub anim_dur_in: f32,
    #[serde(default = "default_anim_dur")]
    pub anim_dur_out: f32,
    #[serde(default = "default_loop_dur")]
    pub anim_dur_loop: f32,
    /// Easing mode per slot: 0 linear, 1 ease in, 2 ease out, 3 ease in out.
    #[serde(default)]
    pub anim_ease_in: u8,
    #[serde(default)]
    pub anim_ease_out: u8,
    #[serde(default)]
    pub anim_ease_loop: u8,
    /// 0.3.3 content panels: video effect id (0 = none).
    #[serde(default)]
    pub effect_id: u16,
    /// Effect intensity 0..1 (0 = off).
    #[serde(default = "one")]
    pub effect_intensity: f32,
    /// Effect speed or size, 0.2..3.0 (1 = normal).
    #[serde(default = "one")]
    pub effect_speed: f32,
    /// 0.3.3 colour filter look (0 = none) and strength 0..1.
    #[serde(default)]
    pub filter_id: u16,
    #[serde(default)]
    pub filter_strength: f32,
    /// 0.3.3 transition at the join before this clip (0 = none) and seconds.
    #[serde(default)]
    pub transition_in: u16,
    #[serde(default = "default_trans_dur")]
    pub transition_dur: f32,
    /// 0.4.7 keyframes: position, scale, rotation, opacity and volume.
    #[serde(default)]
    pub keyframes: Vec<ClipKeyframe>,
    /// 0.4.7 Ducking: drop to 25 percent while a voice clip plays.
    #[serde(default)]
    pub duck: bool,
    /// 0.4.9 split screen: box on the canvas as [x, y, w, h] in 0..1.
    /// All zeros means a normal full frame clip.
    #[serde(default)]
    pub layout_cell: [f32; 4],
    /// 0.4.10 stabilize strength 0..1 (plain math crop smoothing).
    #[serde(default)]
    pub stabilize: f32,
    /// 0.4.10 sharpen amount 0..1.
    #[serde(default)]
    pub sharpen: f32,
}

impl Clip {
    /// True when the clip needs the Rust picture pass for filters or effects.
    pub fn has_panel_fx(&self) -> bool {
        self.effect_id != 0 || (self.filter_id != 0 && self.filter_strength > 0.001)
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration
    }

    /// True when the clip has a crop box, quarter turn or flip.
    pub fn has_source_xform(&self) -> bool {
        self.crop_on || self.rotate90 % 4 != 0 || self.flip_h || self.flip_v
    }

    /// Resolved values at `local` seconds from the clip start, in a straight
    /// line between keyframes. Returns (pos_x, pos_y, scale, rotation,
    /// opacity, volume). Preview, audio mixer and export all use this.
    pub fn state_at(&self, local: f64) -> (f32, f32, f32, f32, f32, f32) {
        let base = (self.pos_x, self.pos_y, self.scale, self.rotation, self.opacity, self.volume);
        if self.keyframes.is_empty() {
            return base;
        }
        let mut ks: Vec<&ClipKeyframe> = self.keyframes.iter().collect();
        ks.sort_by(|a, b| a.time.total_cmp(&b.time));
        let pick = |k: &ClipKeyframe| (k.x, k.y, k.scale, k.rotation, k.opacity, k.volume);
        if local <= ks[0].time {
            return pick(ks[0]);
        }
        let last = ks[ks.len() - 1];
        if local >= last.time {
            return pick(last);
        }
        for w in ks.windows(2) {
            let (a, b) = (w[0], w[1]);
            if local >= a.time && local <= b.time {
                let span = (b.time - a.time).max(1e-9);
                let u = ease_u(a.easing, ((local - a.time) / span) as f32);
                let (pa, pb) = (pick(a), pick(b));
                return (
                    pa.0 + (pb.0 - pa.0) * u,
                    pa.1 + (pb.1 - pa.1) * u,
                    pa.2 + (pb.2 - pa.2) * u,
                    pa.3 + (pb.3 - pa.3) * u,
                    pa.4 + (pb.4 - pa.4) * u,
                    pa.5 + (pb.5 - pa.5) * u,
                );
            }
        }
        pick(last)
    }

    /// Index of the keyframe at `local` seconds (within one frame), if any.
    pub fn keyframe_index_at(&self, local: f64) -> Option<usize> {
        self.keyframes.iter().position(|k| (k.time - local).abs() < 0.035)
    }

    /// Add a keyframe at `local` with the values the clip shows there. When a
    /// keyframe already sits there, it is kept. Returns the keyframe index.
    pub fn set_keyframe_at(&mut self, local: f64) -> usize {
        let t = local.clamp(0.0, self.duration.max(0.0));
        if let Some(i) = self.keyframe_index_at(t) {
            return i;
        }
        let (x, y, scale, rotation, opacity, volume) = self.state_at(t);
        let easing = self.keyframes.last().map(|k| k.easing).unwrap_or(0);
        self.keyframes.push(ClipKeyframe { time: t, x, y, scale, rotation, opacity, volume, easing });
        self.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.keyframes.iter().position(|k| (k.time - t).abs() < 1e-9).unwrap_or(0)
    }

    pub fn remove_keyframe_at(&mut self, local: f64) -> bool {
        if let Some(i) = self.keyframe_index_at(local) {
            self.keyframes.remove(i);
            true
        } else {
            false
        }
    }

    /// Length of source media that this clip uses, in source seconds.
    pub fn source_span(&self) -> f64 {
        self.duration * self.speed.max(0.01) as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverlayKind {
    Text,
    Sticker,
    Caption,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum StickerShape {
    Square,
    #[default]
    Circle,
    Triangle,
    Star,
    /// The avatar shapes below are plain code drawings, not AI models.
    AvatarRound,
    AvatarCat,
    AvatarBot,
    AvatarStar,
}


fn default_gray() -> u8 {
    240
}

fn default_color() -> [u8; 3] {
    [242, 242, 242]
}

fn default_stroke_width() -> f32 {
    4.0
}

fn default_stroke_color() -> [u8; 3] {
    [0, 0, 0]
}

fn default_bg_color() -> [u8; 3] {
    [0, 0, 0]
}

fn default_bg_opacity() -> f32 {
    1.0
}

fn default_bg_padding() -> f32 {
    14.0
}

fn default_glow_radius() -> f32 {
    18.0
}

fn default_shadow_offset() -> f32 {
    6.0
}

fn default_shadow_blur() -> f32 {
    6.0
}

/// One keyframe of the animated transform of an overlay. `time` is seconds
/// from the overlay start. Values hold everything that can animate.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextKeyframe {
    pub id: u64,
    pub time: f64,
    pub scale: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub opacity: f32,
}

/// Animated transform values resolved at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayState {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub opacity: f32,
}

/// A title, caption or sticker placed on top of the video. Text fields keep
/// their defaults for old project files, so 0.2.x projects still load.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Overlay {
    pub id: u64,
    pub kind: OverlayKind,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub shape: StickerShape,
    pub start: f64,
    pub duration: f64,
    /// Center X as a share of the frame width (0..1).
    pub x: f32,
    /// Center Y as a share of the frame height (0..1).
    pub y: f32,
    /// Font size as a share of the frame height (0..1).
    pub size: f32,
    /// Gray level 0..255. Kept for old project files.
    #[serde(default = "default_gray")]
    pub gray: u8,
    /// Fill color.
    #[serde(default = "default_color")]
    pub color: [u8; 3],
    /// Font file path on disk. Empty means the embedded Ubuntu Light font.
    #[serde(default)]
    pub font_path: String,
    /// Font display name for the panel.
    #[serde(default)]
    pub font_name: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    /// 0 normal, 1 UPPER, 2 lower, 3 Title.
    #[serde(default)]
    pub case_mode: u8,
    /// 0 left, 1 center, 2 right, 3 justify.
    #[serde(default)]
    pub align: u8,
    /// 0 top, 1 middle, 2 bottom.
    #[serde(default)]
    pub valign: u8,
    /// Extra character spacing in UI steps (-5..30).
    #[serde(default)]
    pub char_spacing: f32,
    /// Extra character spacing in UI steps (-5..20).
    #[serde(default)]
    pub line_spacing: f32,
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub blend: bool,
    /// Selected preset style tile (0 = none / custom).
    #[serde(default)]
    pub style_preset: u32,
    /// Fallback typeface shape from a style preset: 0 normal, 1 condensed,
    /// 2 wide, 3 script. Keeps preset looks distinct without extra font files.
    #[serde(default)]
    pub font_style: u8,
    /// Bubble shape id (0 = none).
    #[serde(default)]
    pub bubble: u32,
    /// Text effect id (0 = none).
    #[serde(default)]
    pub effect: u32,
    #[serde(default)]
    pub stroke_enabled: bool,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f32,
    #[serde(default = "default_stroke_color")]
    pub stroke_color: [u8; 3],
    #[serde(default)]
    pub bg_enabled: bool,
    #[serde(default = "default_bg_color")]
    pub bg_color: [u8; 3],
    #[serde(default = "default_bg_opacity")]
    pub bg_opacity: f32,
    #[serde(default = "default_bg_padding")]
    pub bg_padding: f32,
    #[serde(default)]
    pub bg_radius: f32,
    #[serde(default)]
    pub glow_enabled: bool,
    #[serde(default = "default_color")]
    pub glow_color: [u8; 3],
    #[serde(default = "default_glow_radius")]
    pub glow_radius: f32,
    #[serde(default)]
    pub shadow_enabled: bool,
    #[serde(default = "default_stroke_color")]
    pub shadow_color: [u8; 3],
    #[serde(default = "default_shadow_offset")]
    pub shadow_offset: f32,
    #[serde(default = "default_shadow_blur")]
    pub shadow_blur: f32,
    #[serde(default)]
    pub keyframes: Vec<TextKeyframe>,
    /// 0.3.1 animations: preset ids per slot (0 = none, 1..24 = preset).
    #[serde(default)]
    pub anim_in: u32,
    #[serde(default)]
    pub anim_out: u32,
    #[serde(default)]
    pub anim_loop: u32,
    #[serde(default = "default_anim_dur")]
    pub anim_dur_in: f32,
    #[serde(default = "default_anim_dur")]
    pub anim_dur_out: f32,
    #[serde(default = "default_loop_dur")]
    pub anim_dur_loop: f32,
    #[serde(default)]
    pub anim_ease_in: u8,
    #[serde(default)]
    pub anim_ease_out: u8,
    #[serde(default)]
    pub anim_ease_loop: u8,
    /// 0.3.3 vector sticker id (0 = legacy StickerShape drawing).
    #[serde(default)]
    pub sticker: u16,
    /// 0.3.3 sticker tint colour and amount 0..1.
    #[serde(default)]
    pub tint: [u8; 3],
    #[serde(default)]
    pub tint_amount: f32,
    /// 0.3.3 caption template style id (0 = none).
    #[serde(default)]
    pub caption_style: u8,
    /// 0.3.3 caption: split long text over two lines.
    #[serde(default)]
    pub caption_two_lines: bool,
}

impl Overlay {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }

    /// Resolve scale, position, rotation and opacity at `t_local` seconds from
    /// the overlay start. With no keyframes the base values are used. With one
    /// keyframe its values hold everywhere. Between keyframes values ease with
    /// a smooth step, so motion starts and stops softly.
    pub fn state_at(&self, t_local: f64) -> OverlayState {
        let base = OverlayState {
            scale: self.scale.max(0.05),
            x: self.x,
            y: self.y,
            rotation: self.rotation,
            opacity: self.opacity.clamp(0.0, 1.0),
        };
        if self.keyframes.is_empty() {
            return base;
        }
        let mut kfs: Vec<&TextKeyframe> = self.keyframes.iter().collect();
        kfs.sort_by(|a, b| a.time.total_cmp(&b.time));
        let st = |k: &TextKeyframe| OverlayState {
            scale: k.scale.max(0.05),
            x: k.x,
            y: k.y,
            rotation: k.rotation,
            opacity: k.opacity.clamp(0.0, 1.0),
        };
        let t = t_local.max(0.0);
        if t <= kfs[0].time {
            return st(kfs[0]);
        }
        let last = kfs[kfs.len() - 1];
        if t >= last.time {
            return st(last);
        }
        for pair in kfs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t >= a.time && t <= b.time {
                let span = (b.time - a.time).max(1e-6);
                let u = ((t - a.time) / span).clamp(0.0, 1.0) as f32;
                // Smooth step: starts and stops softly.
                let e = u * u * (3.0 - 2.0 * u);
                let sa = st(a);
                let sb = st(b);
                let lerp = |p: f32, q: f32| p + (q - p) * e;
                return OverlayState {
                    scale: lerp(sa.scale, sb.scale),
                    x: lerp(sa.x, sb.x),
                    y: lerp(sa.y, sb.y),
                    rotation: lerp(sa.rotation, sb.rotation),
                    opacity: lerp(sa.opacity, sb.opacity),
                };
            }
        }
        base
    }

    /// True when a keyframe sits at (almost) `t_local`.
    pub fn keyframe_index_at(&self, t_local: f64) -> Option<usize> {
        self.keyframes
            .iter()
            .position(|k| (k.time - t_local.max(0.0)).abs() < 0.05)
    }

    /// Add a keyframe at `t_local` with the current animated values, or return
    /// the index of an existing one.
    pub fn add_keyframe(&mut self, t_local: f64) -> usize {
        let t = t_local.clamp(0.0, self.duration.max(0.0));
        if let Some(i) = self.keyframe_index_at(t) {
            return i;
        }
        let state = self.state_at(t);
        let id = self.keyframes.iter().map(|k| k.id + 1).max().unwrap_or(1).max(1);
        self.keyframes.push(TextKeyframe {
            id,
            time: t,
            scale: state.scale,
            x: state.x,
            y: state.y,
            rotation: state.rotation,
            opacity: state.opacity,
        });
        self.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.keyframes.iter().position(|k| (k.time - t).abs() < 1e-9).unwrap_or(0)
    }

    /// Remove the keyframe at `t_local`, if any. Returns true when removed.
    pub fn remove_keyframe_at(&mut self, t_local: f64) -> bool {
        if let Some(i) = self.keyframe_index_at(t_local) {
            self.keyframes.remove(i);
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub kind: TrackKind,
    pub name: String,
    pub clips: Vec<Clip>,
    /// Hidden tracks are left out of the preview and the export.
    #[serde(default)]
    pub hidden: bool,
    /// Locked tracks refuse edits: move, trim, split and delete.
    #[serde(default)]
    pub locked: bool,
    /// Muted tracks are left out of the audio mix and the export audio.
    #[serde(default)]
    pub muted: bool,
    /// 0.4.10 mixer solo: only solo tracks play when any track is solo.
    #[serde(default)]
    pub solo: bool,
    /// 0.4.10 mixer strip volume 0..2 (1 = normal).
    #[serde(default = "default_unit")]
    pub volume: f32,
    /// 0.4.14 track height in pixels. 0 uses the normal height.
    #[serde(default)]
    pub height: f32,
}

fn default_unit() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub tracks: Vec<Track>,
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub overlays: Vec<Overlay>,
    /// Watermark remover settings for the whole video.
    #[serde(default)]
    pub watermark_enabled: bool,
    #[serde(default)]
    pub watermark_mode: WatermarkMode,
    #[serde(default = "default_watermark_box")]
    pub watermark_box: [f32; 4],
    /// Timeline second chosen as the project card cover. None uses the first frame.
    #[serde(default)]
    pub cover_frame: Option<f64>,
    /// Canvas aspect: 0 = 16:9, 1 = 9:16, 2 = 1:1, 3 = 4:5.
    #[serde(default)]
    pub aspect: u8,
    /// 0.4.6 background behind Fit bars: 0 = blurred copy, 1 = colour, 2 = black.
    #[serde(default)]
    pub bg_mode: u8,
    /// Background colour for bg_mode 1.
    #[serde(default = "default_bg_color")]
    pub bg_color: [u8; 3],
    /// 0.4.10 timeline markers in seconds.
    #[serde(default)]
    pub markers: Vec<f64>,
    /// 0.4.12 beat markers in timeline seconds from Detect beats.
    #[serde(default)]
    pub beats: Vec<f64>,
    /// 0.4.12 favourite media asset ids.
    #[serde(default)]
    pub favorites: Vec<u64>,
    /// 0.4.13 caption template id used for new captions and imported SRT.
    #[serde(default = "default_caption_style")]
    pub caption_style: u8,
    /// 0.4.10 mixer master volume 0..2 (1 = normal).
    #[serde(default = "default_unit")]
    pub master_volume: f32,
    pub next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        Self::new()
    }
}

impl Project {
    pub fn new() -> Self {
        let mut p = Self {
            version: PROJECT_VERSION,
            name: "Untitled".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            tracks: Vec::new(),
            assets: Vec::new(),
            overlays: Vec::new(),
            watermark_enabled: false,
            watermark_mode: WatermarkMode::Off,
            watermark_box: default_watermark_box(),
            cover_frame: None,
            aspect: 0,
            bg_mode: 0,
            bg_color: default_bg_color(),
            markers: Vec::new(),
            beats: Vec::new(),
            favorites: Vec::new(),
            caption_style: 1,
            master_volume: 1.0,
            next_id: 1,
        };
        p.add_track(TrackKind::Video);
        p.add_track(TrackKind::Video);
        p.add_track(TrackKind::Audio);
        p.add_track(TrackKind::Audio);
        p
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_track(&mut self, kind: TrackKind) -> usize {
        let number = self.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let id = self.new_id();
        self.tracks.push(Track {
            id,
            kind,
            name: format!("{}{}", kind.prefix(), number),
            clips: Vec::new(),
            hidden: false,
            locked: false,
            muted: false,
            solo: false,
            volume: 1.0,
            height: 0.0,
        });
        self.tracks.len() - 1
    }

    /// Aspect preset name shown in the UI.
    pub fn aspect_name(aspect: u8) -> &'static str {
        match aspect {
            1 => "9:16",
            2 => "1:1",
            3 => "4:5",
            4 => "4:3",
            5 => "3:4",
            6 => "21:9",
            _ => "16:9",
        }
    }

    /// Aspect preset as a width:height pair.
    pub fn aspect_ratio(aspect: u8) -> (u32, u32) {
        match aspect {
            1 => (9, 16),
            2 => (1, 1),
            3 => (4, 5),
            4 => (4, 3),
            5 => (3, 4),
            6 => (21, 9),
            _ => (16, 9),
        }
    }

    /// Canvas pixels for an aspect preset at 1080p (`hd`) or 720p quality.
    pub fn aspect_size(aspect: u8, hd: bool) -> (u32, u32) {
        let base = if hd { 1080.0 } else { 720.0 };
        let (aw, ah) = Self::aspect_ratio(aspect);
        let (mut w, mut h) = if aw >= ah {
            ((base * aw as f32 / ah as f32).round() as u32, base as u32)
        } else {
            (base as u32, (base * ah as f32 / aw as f32).round() as u32)
        };
        w &= !1;
        h &= !1;
        (w.max(2), h.max(2))
    }

    /// Closest aspect preset for a source size, used when the first clip or
    /// photo sets the canvas.
    pub fn aspect_from_dims(w: u32, h: u32) -> u8 {
        if w == 0 || h == 0 {
            return 0;
        }
        let r = h as f32 / w as f32;
        if r > 1.45 {
            1
        } else if r > 1.1 {
            3
        } else if r > 0.9 {
            2
        } else {
            0
        }
    }

    /// Preview canvas pixels for the current aspect (720p short side).
    pub fn preview_size(&self) -> (u32, u32) {
        Self::aspect_size(self.aspect, false)
    }

    /// Change the canvas aspect and resize the canvas to match it, keeping
    /// 1080p or 720p quality based on the current canvas size.
    pub fn set_aspect(&mut self, aspect: u8) {
        self.aspect = aspect.min(6);
        let hd = self.width.max(self.height) > 1366;
        let (w, h) = Self::aspect_size(self.aspect, hd);
        self.width = w;
        self.height = h;
    }

    /// Index of the track that holds a clip.
    pub fn track_of_clip(&self, clip_id: u64) -> Option<usize> {
        self.locate_clip(clip_id).map(|(ti, _)| ti)
    }

    /// True when the clip sits on a locked track.
    pub fn clip_locked(&self, clip_id: u64) -> bool {
        self.track_of_clip(clip_id)
            .and_then(|ti| self.tracks.get(ti))
            .map(|t| t.locked)
            .unwrap_or(false)
    }

    pub fn total_duration(&self) -> f64 {
        let clips = self
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(Clip::end)
            .fold(0.0, f64::max);
        let overlays = self
            .overlays
            .iter()
            .map(Overlay::end)
            .fold(0.0, f64::max);
        clips.max(overlays)
    }

    pub fn asset(&self, id: u64) -> Option<&Asset> {
        self.assets.iter().find(|a| a.id == id)
    }

    pub fn asset_mut(&mut self, id: u64) -> Option<&mut Asset> {
        self.assets.iter_mut().find(|a| a.id == id)
    }

    pub fn is_favorite(&self, id: u64) -> bool {
        self.favorites.contains(&id)
    }

    /// Toggle the star on a media asset. Returns the new state.
    pub fn toggle_favorite(&mut self, id: u64) -> bool {
        if let Some(pos) = self.favorites.iter().position(|&x| x == id) {
            self.favorites.remove(pos);
            false
        } else {
            self.favorites.push(id);
            true
        }
    }

    pub fn asset_by_key(&self, key: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.cache_key == key)
    }

    /// Add a prepared asset. If a file with the same cache key already exists,
    /// the existing asset is returned so the cache is not duplicated.
    pub fn add_asset(&mut self, mut asset: Asset) -> u64 {
        if let Some(existing) = self.asset_by_key(&asset.cache_key) {
            return existing.id;
        }
        asset.id = self.new_id();
        let id = asset.id;
        self.assets.push(asset);
        id
    }

    /// Add a clip at an exact position. Returns `None` when the track is not
    /// compatible, the clip is too short, or it would overlap another clip.
    pub fn add_clip(
        &mut self,
        track_index: usize,
        asset_id: u64,
        start: f64,
        in_point: f64,
        duration: f64,
        volume: f32,
    ) -> Option<u64> {
        let asset = self.asset(asset_id)?.clone();
        let track = self.tracks.get(track_index)?;
        if track.kind == TrackKind::Video && asset.kind != TrackKind::Video {
            return None;
        }
        if track.kind == TrackKind::Audio && (asset.kind != TrackKind::Audio || !asset.has_audio) {
            return None;
        }
        if duration <= 0.01 || start < 0.0 || in_point < 0.0 {
            return None;
        }
        let end = start + duration;
        if track.clips.iter().any(|c| start < c.end() - 1e-6 && end > c.start + 1e-6) {
            return None;
        }
        let id = self.new_id();
        self.tracks[track_index].clips.push(Clip {
            id,
            asset_id,
            start,
            in_point,
            duration,
            fit: false,
            reverse: false,
            crop_on: false,
            crop_x: 0.0,
            crop_y: 0.0,
            crop_w: 1.0,
            crop_h: 1.0,
            rotate90: 0,
            flip_h: false,
            flip_v: false,
            volume: volume.clamp(0.0, 2.0),
            scale: 1.0,
            pos_x: 0.0,
            pos_y: 0.0,
            speed: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            blur: 0.0,
            key_mode: KeyMode::None,
            key_color: default_key_color(),
            key_tolerance: default_key_tolerance(),
            key_feather: default_key_feather(),
            key_spill: default_key_spill(),
            anim_in: 0,
            anim_out: 0,
            anim_loop: 0,
            anim_dur_in: default_anim_dur(),
            anim_dur_out: default_anim_dur(),
            anim_dur_loop: default_loop_dur(),
            anim_ease_in: 0,
            anim_ease_out: 0,
            anim_ease_loop: 0,
            rotation: 0.0,
            opacity: 1.0,
            blend: 0,
            key_shrink: 0.0,
            mask_shape: 0,
            mask_x: default_half(),
            mask_y: default_half(),
            mask_w: default_half(),
            mask_h: default_half(),
            mask_feather: 0.0,
            mask_rot: 0.0,
            mask_invert: false,
            adjust_exposure: 0.0,
            adjust_highlights: 0.0,
            adjust_shadows: 0.0,
            adjust_temp: 0.0,
            adjust_tint: 0.0,
            adjust_sharpen: 0.0,
            adjust_vignette: 0.0,
            color_curves: default_color_curves(),
            name: String::new(),
            color: 0,
            speed_curve: 0,
            speed_ramp: 0.0,
            speed_points: Vec::new(),
            pitch_speed: false,
            audio_fade_in: 0.0,
            audio_fade_out: 0.0,
            nr_amount: 0.0,
            voice_boost: 0.0,
            bass: 0.0,
            treble: 0.0,
            eq_mid: 0.0,
            normalize: false,
            reverb: 0.0,
            muted: false,
            effect_id: 0,
            effect_intensity: 1.0,
            effect_speed: 1.0,
            filter_id: 0,
            filter_strength: 0.0,
            transition_in: 0,
            transition_dur: default_trans_dur(),
            keyframes: Vec::new(),
            duck: false,
            layout_cell: [0.0; 4],
            stabilize: 0.0,
            sharpen: 0.0,
        });
        Some(id)
    }

    /// Trim silence from one clip. `segments` are source-time ranges to keep.
    /// The kept parts stay in place and later clips on the same track move
    /// left to close the gap. Returns (removed source seconds, removed timeline
    /// seconds, first new clip id).
    pub fn replace_with_sound_segments(
        &mut self,
        clip_id: u64,
        segments: &[(f64, f64)],
    ) -> Option<(f64, f64, u64)> {
        let (ti, ci) = self.locate_clip(clip_id)?;
        let clip = self.tracks[ti].clips[ci].clone();
        if segments.is_empty() {
            return None;
        }
        let speed = clip.speed.max(0.01) as f64;
        let old_end = clip.end();
        let old_span = clip.source_span();
        let mut cursor = clip.start;
        let mut new_clips = Vec::new();
        let mut first_id = 0u64;
        let mut kept_source = 0.0;
        for (i, (s, e)) in segments.iter().enumerate() {
            let len = ((e - s) / speed).max(0.03);
            kept_source += (e - s).max(0.0);
            let mut c = clip.clone();
            c.id = self.new_id();
            if i == 0 {
                first_id = c.id;
            }
            c.in_point = *s;
            c.duration = len;
            c.start = cursor;
            if i > 0 {
                c.fade_in = 0.0;
            }
            if i + 1 < segments.len() {
                c.fade_out = 0.0;
            }
            c.fade_in = c.fade_in.min((len * 0.45) as f32);
            c.fade_out = c.fade_out.min((len * 0.45) as f32);
            cursor += len;
            new_clips.push(c);
        }
        let new_end = cursor;
        let removed_tl = (old_end - new_end).max(0.0);
        let removed_src = (old_span - kept_source).max(0.0);
        self.tracks[ti].clips.splice(ci..ci + 1, new_clips);
        if removed_tl > 0.0001 {
            for c in self.tracks[ti].clips.iter_mut() {
                if c.start >= old_end - 1e-4 {
                    c.start = (c.start - removed_tl).max(new_end);
                }
            }
        }
        self.tracks[ti].clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        Some((removed_src, removed_tl, first_id))
    }

    /// Place a new asset at the end of the first compatible track.
    pub fn append_asset(&mut self, asset_id: u64) -> Option<u64> {
        let asset = self.asset(asset_id)?.clone();
        if asset.kind == TrackKind::Video {
            let track_index = self.tracks.iter().position(|t| t.kind == TrackKind::Video)?;
            let start = self.tracks[track_index]
                .clips
                .iter()
                .map(Clip::end)
                .fold(0.0, f64::max);
            self.add_clip(track_index, asset_id, start, 0.0, asset.duration, 1.0)
        } else {
            let candidates: Vec<usize> = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.kind == TrackKind::Audio)
                .map(|(i, _)| i)
                .collect();
            if candidates.is_empty() {
                self.add_track(TrackKind::Audio);
                return self.append_asset(asset_id);
            }
            // Use the audio track with the earliest free end.
            let track_index = *candidates
                .iter()
                .min_by(|&&a, &&b| {
                    let ea = self.tracks[a].clips.iter().map(Clip::end).fold(0.0, f64::max);
                    let eb = self.tracks[b].clips.iter().map(Clip::end).fold(0.0, f64::max);
                    ea.total_cmp(&eb)
                })
                .unwrap();
            let start = self.tracks[track_index]
                .clips
                .iter()
                .map(Clip::end)
                .fold(0.0, f64::max);
            self.add_clip(track_index, asset_id, start, 0.0, asset.duration, 1.0)
        }
    }

    pub fn clip(&self, id: u64) -> Option<&Clip> {
        self.tracks.iter().flat_map(|t| t.clips.iter()).find(|c| c.id == id)
    }

    pub fn clip_mut(&mut self, id: u64) -> Option<&mut Clip> {
        self.tracks
            .iter_mut()
            .flat_map(|t| t.clips.iter_mut())
            .find(|c| c.id == id)
    }

    pub fn locate_clip(&self, id: u64) -> Option<(usize, usize)> {
        for (ti, t) in self.tracks.iter().enumerate() {
            if let Some(ci) = t.clips.iter().position(|c| c.id == id) {
                return Some((ti, ci));
            }
        }
        None
    }

    pub fn remove_clip(&mut self, id: u64) -> Option<Clip> {
        let (ti, ci) = self.locate_clip(id)?;
        Some(self.tracks[ti].clips.remove(ci))
    }

    /// Add a copy of `clip` on `track`, at `start` when that spot is free or
    /// after the clips that block it. Returns the new clip id.
    pub fn add_clip_copy(&mut self, clip: &Clip, track: usize, start: f64) -> Option<u64> {
        if track >= self.tracks.len() {
            return None;
        }
        let duration = clip.duration.max(0.05);
        let mut at = start.max(0.0);
        loop {
            let blockers: Vec<f64> = self.tracks[track]
                .clips
                .iter()
                .filter(|c| at < c.end() - 1e-6 && at + duration > c.start + 1e-6)
                .map(Clip::end)
                .collect();
            if blockers.is_empty() {
                break;
            }
            let next = blockers.into_iter().fold(at, f64::max);
            if next <= at + 1e-9 {
                break;
            }
            at = next;
        }
        let id = self.new_id();
        let mut copy = clip.clone();
        copy.id = id;
        copy.start = at;
        copy.duration = duration;
        self.tracks[track].clips.push(copy);
        self.tracks[track].clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        Some(id)
    }

    /// Duplicate a clip right after itself (or at the end of its track when
    /// the next clip is in the way). Returns the new clip id.
    pub fn duplicate_clip(&mut self, clip_id: u64) -> Option<u64> {
        let (track, index) = self.locate_clip(clip_id)?;
        let clip = self.tracks[track].clips[index].clone();
        self.add_clip_copy(&clip, track, clip.end())
    }

    /// Split a clip at a timeline time. Returns (left id, right id).
    pub fn split_clip(&mut self, clip_id: u64, timeline_time: f64) -> Option<(u64, u64)> {
        let (ti, ci) = self.locate_clip(clip_id)?;
        let clip = self.tracks[ti].clips[ci].clone();
        let offset = timeline_time - clip.start;
        if offset <= 0.05 || offset >= clip.duration - 0.05 {
            return None;
        }
        let right_duration = clip.duration - offset;
        let new_id = self.new_id();
        {
            let left = &mut self.tracks[ti].clips[ci];
            left.duration = offset;
            left.fade_out = left.fade_out.min((offset * 0.45) as f32);
        }
        let mut right = clip.clone();
        right.id = new_id;
        right.start = timeline_time;
        right.in_point = clip.in_point + offset * clip.speed.max(0.01) as f64;
        right.duration = right_duration;
        right.fade_in = right.fade_in.min((right_duration * 0.45) as f32);
        self.tracks[ti].clips.push(right);
        self.tracks[ti].clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        Some((clip_id, new_id))
    }

    /// Split the selected clip at the playhead. If none is selected, split every
    /// clip under the playhead. Returns the number of split points.
    pub fn split_at(&mut self, selected: Option<u64>, timeline_time: f64) -> usize {
        if let Some(id) = selected {
            if self.split_clip(id, timeline_time).is_some() {
                return 1;
            }
            let selected_covers = self
                .clip(id)
                .map(|c| timeline_time > c.start + 0.05 && timeline_time < c.end() - 0.05)
                .unwrap_or(false);
            if selected_covers {
                return 0;
            }
        }
        let ids: Vec<u64> = self
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .filter(|c| {
                timeline_time > c.start + 0.05 && timeline_time < c.end() - 0.05
            })
            .map(|c| c.id)
            .collect();
        let mut count = 0;
        for id in ids {
            if self.split_clip(id, timeline_time).is_some() {
                count += 1;
            }
        }
        count
    }

    /// True when [start, end) would overlap a clip on `track_index`, ignoring
    /// `ignore_clip`.
    pub fn overlaps(
        &self,
        track_index: usize,
        ignore_clip: Option<u64>,
        start: f64,
        end: f64,
    ) -> bool {
        let Some(track) = self.tracks.get(track_index) else {
            return true;
        };
        track.clips.iter().any(|c| {
            Some(c.id) != ignore_clip && start < c.end() - 1e-6 && end > c.start + 1e-6
        })
    }

    // ------------------------------------------------------------------
    // Overlays: text, captions and stickers
    // ------------------------------------------------------------------

    pub fn add_overlay(
        &mut self,
        kind: OverlayKind,
        text: impl Into<String>,
        shape: StickerShape,
        start: f64,
        duration: f64,
        x: f32,
        y: f32,
        size: f32,
    ) -> u64 {
        let id = self.new_id();
        let caption = kind == OverlayKind::Caption;
        let gray = if caption { 248 } else { 240 };
        self.overlays.push(Overlay {
            id,
            kind,
            text: text.into(),
            shape,
            start: start.max(0.0),
            duration: duration.max(0.2),
            x,
            y,
            size,
            gray,
            color: if caption { [248, 248, 248] } else { [242, 242, 242] },
            font_path: String::new(),
            font_name: String::new(),
            bold: false,
            italic: false,
            underline: false,
            case_mode: 0,
            align: 1,
            valign: 1,
            char_spacing: 0.0,
            line_spacing: 0.0,
            scale: 1.0,
            rotation: 0.0,
            opacity: 1.0,
            blend: false,
            style_preset: 0,
            font_style: 0,
            bubble: 0,
            effect: 0,
            stroke_enabled: false,
            stroke_width: default_stroke_width(),
            stroke_color: default_stroke_color(),
            bg_enabled: caption,
            bg_color: [0, 0, 0],
            bg_opacity: if caption { 0.6 } else { 1.0 },
            bg_padding: if caption { 10.0 } else { 14.0 },
            bg_radius: if caption { 6.0 } else { 0.0 },
            glow_enabled: false,
            glow_color: default_color(),
            glow_radius: default_glow_radius(),
            shadow_enabled: false,
            shadow_color: default_stroke_color(),
            shadow_offset: default_shadow_offset(),
            shadow_blur: default_shadow_blur(),
            keyframes: Vec::new(),
            anim_in: 0,
            anim_out: 0,
            anim_loop: 0,
            anim_dur_in: default_anim_dur(),
            anim_dur_out: default_anim_dur(),
            anim_dur_loop: default_loop_dur(),
            anim_ease_in: 0,
            anim_ease_out: 0,
            anim_ease_loop: 0,
            sticker: 0,
            tint: [255, 255, 255],
            tint_amount: 0.0,
            caption_style: 0,
            caption_two_lines: false,
        });
        id
    }

    pub fn overlay(&self, id: u64) -> Option<&Overlay> {
        self.overlays.iter().find(|o| o.id == id)
    }

    pub fn overlay_mut(&mut self, id: u64) -> Option<&mut Overlay> {
        self.overlays.iter_mut().find(|o| o.id == id)
    }

    /// Add a freeze-frame still clip after `src_clip_id` on the same track.
    /// The new clip copies the look of the source clip (fit, colour, mask,
    /// transition) but plays at normal speed, forwards, with no audio.
    pub fn add_freeze_copy(&mut self, src_clip_id: u64, asset_id: u64, duration: f64) -> Option<u64> {
        let (ti, _) = self.locate_clip(src_clip_id)?;
        let src = self.clip(src_clip_id)?.clone();
        let mut start = src.end();
        loop {
            let next = self
                .tracks
                .get(ti)?
                .clips
                .iter()
                .filter(|c| start < c.end() - 1e-6 && start + duration > c.start + 1e-6)
                .map(|c| c.end())
                .fold(0.0f64, f64::max);
            if next <= 0.0 {
                break;
            }
            start = next;
        }
        let id = self.new_id();
        let mut c = src;
        c.id = id;
        c.asset_id = asset_id;
        c.start = start;
        c.in_point = 0.0;
        c.duration = duration;
        c.speed = 1.0;
        c.speed_curve = 0;
        c.speed_ramp = 0.0;
        c.pitch_speed = false;
        c.reverse = false;
        c.muted = false;
        c.volume = 1.0;
        c.fade_in = 0.0;
        c.fade_out = 0.0;
        c.audio_fade_in = 0.0;
        c.audio_fade_out = 0.0;
        c.anim_in = 0;
        c.anim_out = 0;
        c.anim_loop = 0;
        self.tracks[ti].clips.push(c);
        Some(id)
    }

    /// Add a copy of an overlay at `start` with a fresh id. Used by
    /// Duplicate and Paste for text, caption and sticker overlays.
    pub fn add_overlay_copy(&mut self, src: &Overlay, start: f64) -> u64 {
        let id = self.new_id();
        let mut copy = src.clone();
        copy.id = id;
        copy.start = start.max(0.0);
        self.overlays.push(copy);
        id
    }

    pub fn remove_overlay(&mut self, id: u64) -> Option<Overlay> {
        let idx = self.overlays.iter().position(|o| o.id == id)?;
        Some(self.overlays.remove(idx))
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let data = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, data).map_err(|e| format!("Could not save project: {e}"))
    }

    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let data = std::fs::read_to_string(path).map_err(|e| format!("Could not open project: {e}"))?;
        let mut p: Project = serde_json::from_str(&data).map_err(|e| format!("Invalid project file: {e}"))?;
        if p.version > PROJECT_VERSION {
            return Err("This project was made by a newer DogCut version.".into());
        }
        // Guarantee unique ids even if a hand-edited file has collisions.
        let mut next = p.next_id.max(1);
        for a in &p.assets {
            next = next.max(a.id + 1);
        }
        for o in &p.overlays {
            next = next.max(o.id + 1);
        }
        for t in &p.tracks {
            next = next.max(t.id + 1);
            for c in &t.clips {
                next = next.max(c.id + 1);
            }
        }
        p.next_id = next;
        // Old captions (before 0.3.0) were drawn on a dark box. Keep that look
        // when the file had no text style fields yet.
        if p.version < 4 {
            for o in p.overlays.iter_mut() {
                if o.kind == OverlayKind::Caption {
                    o.bg_enabled = true;
                    o.bg_color = [0, 0, 0];
                    o.bg_opacity = 0.6;
                    o.bg_padding = 10.0;
                    o.bg_radius = 6.0;
                    o.align = 1;
                    o.valign = 1;
                }
            }
        }
        p.version = PROJECT_VERSION;
        Ok(p)
    }
}

impl Project {
    /// 0.4.9 export range: a copy of the project with only `from..to` seconds,
    /// shifted so the range starts at zero. Clips and overlays are trimmed.
    pub fn slice_range(&self, from: f64, to: f64) -> Project {
        let from = from.max(0.0);
        let to = to.min(self.total_duration());
        let mut out = self.clone();
        if to <= from + 0.02 {
            return out;
        }
        for track in out.tracks.iter_mut() {
            let mut kept = Vec::new();
            for c in track.clips.drain(..) {
                let cs = c.start;
                let ce = c.end();
                let s = cs.max(from);
                let e = ce.min(to);
                if e - s < 0.03 {
                    continue;
                }
                let mut nc = c.clone();
                let trim_start = s - cs;
                nc.start = s - from;
                nc.in_point += trim_start;
                nc.duration = e - s;
                nc.transition_in = if (s - cs).abs() < 1e-6 { nc.transition_in } else { 0 };
                kept.push(nc);
            }
            kept.sort_by(|a, b| a.start.total_cmp(&b.start));
            track.clips = kept;
        }
        let mut ovs = Vec::new();
        for o in out.overlays.drain(..) {
            let os = o.start;
            let oe = o.end();
            let s = os.max(from);
            let e = oe.min(to);
            if e - s < 0.03 {
                continue;
            }
            let mut no = o.clone();
            no.start = s - from;
            no.duration = e - s;
            ovs.push(no);
        }
        out.overlays = ovs;
        out
    }

    /// True when any video clip carries a split screen box.
    pub fn has_layout(&self) -> bool {
        self.tracks.iter().any(|t| t.clips.iter().any(|c| c.layout_cell[2] > 0.001 && c.layout_cell[3] > 0.001))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(id: u64, kind: TrackKind, duration: f64) -> Asset {
        Asset {
            id,
            name: format!("a{id}.mp4"),
            path: PathBuf::from(format!("a{id}.mp4")),
            kind,
            duration,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            cache_key: format!("key{id}"),
            is_image: false,
        }
    }

    #[test]
    fn split_keeps_source_time_and_volume() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Video, 10.0));
        let cid = p.add_clip(0, aid, 0.0, 0.0, 8.0, 0.7).unwrap();
        let (left, right) = p.split_clip(cid, 3.0).unwrap();
        assert_eq!(left, cid);
        let l = p.clip(left).unwrap();
        let r = p.clip(right).unwrap();
        assert!((l.duration - 3.0).abs() < 1e-9);
        assert!((r.start - 3.0).abs() < 1e-9);
        assert!((r.in_point - 3.0).abs() < 1e-9);
        assert!((r.duration - 5.0).abs() < 1e-9);
        assert!((r.volume - 0.7).abs() < 1e-6);
        assert!((p.total_duration() - 8.0).abs() < 1e-9);
    }

    #[test]
    fn split_at_speed_keeps_source_time() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Video, 10.0));
        let cid = p.add_clip(0, aid, 0.0, 0.0, 4.0, 1.0).unwrap();
        p.clip_mut(cid).unwrap().speed = 2.0;
        let (_, right) = p.split_clip(cid, 1.0).unwrap();
        let r = p.clip(right).unwrap();
        assert!((r.in_point - 2.0).abs() < 1e-9);
        assert!((r.duration - 3.0).abs() < 1e-9);
    }

    #[test]
    fn overlap_is_rejected() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Video, 10.0));
        p.add_clip(0, aid, 0.0, 0.0, 5.0, 1.0).unwrap();
        assert!(p.add_clip(0, aid, 4.0, 0.0, 3.0, 1.0).is_none());
        assert!(p.add_clip(0, aid, 5.0, 0.0, 3.0, 1.0).is_some());
        assert!(p.add_clip(2, aid, 0.0, 0.0, 3.0, 1.0).is_none());
    }

    #[test]
    fn append_uses_first_track_then_continues() {
        let mut p = Project::new();
        let a = p.add_asset(asset(1, TrackKind::Video, 4.0));
        let b = p.add_asset(asset(2, TrackKind::Video, 6.0));
        p.append_asset(a).unwrap();
        let cid = p.append_asset(b).unwrap();
        assert!((p.clip(cid).unwrap().start - 4.0).abs() < 1e-9);
        assert!((p.total_duration() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn project_round_trips() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Audio, 9.0));
        p.append_asset(aid).unwrap();
        p.add_overlay(OverlayKind::Text, "Hello", StickerShape::Circle, 0.0, 2.0, 0.5, 0.2, 0.08);
        let path = std::env::temp_dir().join(format!("dogcut-test-{}.dogcut", std::process::id()));
        p.save(&path).unwrap();
        let q = Project::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(q.tracks.len(), p.tracks.len());
        assert!((q.total_duration() - 9.0).abs() < 1e-9);
        assert_eq!(q.overlays.len(), 1);
        assert_eq!(q.overlays[0].text, "Hello");
    }

    #[test]
    fn freeze_frame_lands_after_source_and_keeps_look() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Video, 10.0));
        let a = p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let b = p.add_clip(0, aid, 2.0, 2.0, 3.0, 1.0).unwrap();
        p.clip_mut(a).unwrap().fit = true;
        p.clip_mut(a).unwrap().reverse = true;
        p.clip_mut(a).unwrap().speed = 2.0;
        let still = p.add_asset(asset(2, TrackKind::Video, 5.0));
        let f = p.add_freeze_copy(a, still, 3.0).unwrap();
        let c = p.clip(f).unwrap();
        // The next clip is in the way, so the still lands after it.
        assert!((c.start - 5.0).abs() < 1e-9, "freeze start {}", c.start);
        assert!((c.duration - 3.0).abs() < 1e-9);
        assert_eq!(c.asset_id, still);
        assert!(c.fit, "freeze keeps the Fit choice of the source");
        assert!(!c.reverse && (c.speed - 1.0).abs() < 1e-6);
        assert_eq!(c.in_point, 0.0);
        assert!(p.clip(b).is_some());
        // No overlaps on the track.
        let clips: Vec<&Clip> = p.tracks[0].clips.iter().collect();
        for (i, x) in clips.iter().enumerate() {
            for y in clips.iter().skip(i + 1) {
                assert!(!(x.start < y.end() - 1e-6 && x.end() > y.start + 1e-6));
            }
        }
    }

    #[test]
    fn aspect_presets_and_sizes() {
        assert_eq!(Project::aspect_size(0, true), (1920, 1080));
        assert_eq!(Project::aspect_size(1, true), (1080, 1920));
        assert_eq!(Project::aspect_size(2, true), (1080, 1080));
        assert_eq!(Project::aspect_size(3, true), (1080, 1350));
        assert_eq!(Project::aspect_size(0, false), (1280, 720));
        assert_eq!(Project::aspect_size(1, false), (720, 1280));
        assert_eq!(Project::aspect_size(2, false), (720, 720));
        assert_eq!(Project::aspect_size(3, false), (720, 900));
        // 0.4.19 extra ratios: 4:3, 3:4 and 21:9.
        assert_eq!(Project::aspect_size(4, true), (1440, 1080));
        assert_eq!(Project::aspect_size(5, true), (1080, 1440));
        assert_eq!(Project::aspect_size(6, true), (2520, 1080));
        assert_eq!(Project::aspect_size(4, false), (960, 720));
        assert_eq!(Project::aspect_size(5, false), (720, 960));
        assert_eq!(Project::aspect_size(6, false), (1680, 720));
        assert_eq!(Project::aspect_from_dims(1920, 1080), 0);
        assert_eq!(Project::aspect_from_dims(1080, 1920), 1);
        assert_eq!(Project::aspect_from_dims(1080, 1080), 2);
        assert_eq!(Project::aspect_from_dims(1080, 1350), 3);
        let mut p = Project::new();
        assert_eq!((p.width, p.height), (1920, 1080));
        p.set_aspect(1);
        assert_eq!((p.width, p.height), (1080, 1920));
        assert_eq!(p.preview_size(), (720, 1280));
        // A 720p project stays 720p when the aspect changes.
        let mut q = Project::new();
        q.width = 1280;
        q.height = 720;
        q.set_aspect(2);
        assert_eq!((q.width, q.height), (720, 720));
    }

    #[test]
    fn overlay_copy_and_track_flags() {
        let mut p = Project::new();
        let a = p.add_overlay(OverlayKind::Text, "Hello", StickerShape::Circle, 1.0, 2.0, 0.5, 0.5, 0.08);
        let src = p.overlay(a).unwrap().clone();
        let b = p.add_overlay_copy(&src, 6.0);
        assert_ne!(a, b);
        let copy = p.overlay(b).unwrap();
        assert!((copy.start - 6.0).abs() < 1e-9);
        assert_eq!(copy.text, "Hello");
        assert_eq!(copy.kind, OverlayKind::Text);
        assert_eq!(p.overlays.len(), 2);
        // New tracks start with hide, lock and mute off.
        let ti = p.add_track(TrackKind::Video);
        let t = &p.tracks[ti];
        assert!(!t.hidden && !t.locked && !t.muted);
        let aid = p.add_asset(asset(1, TrackKind::Video, 5.0));
        let cid = p.add_clip(ti, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        assert!(!p.clip_locked(cid));
        p.tracks[ti].locked = true;
        assert!(p.clip_locked(cid));
    }

    #[test]
    fn duplicate_and_copy_never_overlap() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Video, 10.0));
        let a = p.add_clip(0, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let b = p.add_clip(0, aid, 2.0, 2.0, 3.0, 1.0).unwrap();
        // The next clip is in the way, so the copy lands after it.
        let dup = p.duplicate_clip(a).unwrap();
        let d = p.clip(dup).unwrap();
        assert!((d.start - 5.0).abs() < 1e-9, "copy start {}", d.start);
        assert!((d.duration - 2.0).abs() < 1e-9);
        assert_eq!(d.asset_id, aid);
        // A copy pasted on top of a clip slides to the next free spot too.
        let copy = p.clip(b).unwrap().clone();
        let pasted = p.add_clip_copy(&copy, 0, 1.0).unwrap();
        let pstart = p.clip(pasted).unwrap().start;
        assert!((pstart - 7.0).abs() < 1e-9, "paste start {}", pstart);
        // No two clips on the track overlap.
        let clips: Vec<&Clip> = p.tracks[0].clips.iter().collect();
        for (i, x) in clips.iter().enumerate() {
            for y in clips.iter().skip(i + 1) {
                assert!(!(x.start < y.end() - 1e-6 && x.end() > y.start + 1e-6));
            }
        }
    }

    #[test]
    fn old_project_files_still_load_with_new_clip_fields() {
        let old = r#"{
          "version": 1, "name": "Old", "width": 1920, "height": 1080, "fps": 30,
          "tracks": [{"id":2,"kind":"video","name":"V1","clips":[{"id":1,"asset_id":5,"start":0.0,"in_point":0.0,"duration":2.0,"volume":1.0}]}],
          "assets": [{"id":5,"name":"a.mp4","path":"a.mp4","kind":"video","duration":2.0,"width":1920,"height":1080,"fps":30.0,"has_audio":true,"cache_key":"k"}],
          "next_id": 6
        }"#;
        let p: Project = serde_json::from_str(old).unwrap();
        let c = &p.tracks[0].clips[0];
        assert_eq!(c.scale, 1.0);
        assert_eq!(c.speed, 1.0);
        assert_eq!(c.saturation, 1.0);
        assert!(p.overlays.is_empty());
    }

    #[test]
    fn clip_keyframes_interpolate_in_a_straight_line() {
        let mut p = Project::new();
        let aid = p.add_asset(asset(1, TrackKind::Video, 10.0));
        let cid = p.add_clip(0, aid, 0.0, 0.0, 4.0, 1.0).unwrap();
        let c = p.clip_mut(cid).unwrap();
        c.pos_x = 0.1;
        assert_eq!(c.state_at(2.0), (0.1, 0.0, 1.0, 0.0, 1.0, 1.0));
        let i0 = c.set_keyframe_at(0.0);
        c.keyframes[i0].x = 0.0;
        c.keyframes[i0].opacity = 1.0;
        c.keyframes[i0].volume = 0.2;
        let i1 = c.set_keyframe_at(4.0);
        c.keyframes[i1].x = 0.4;
        c.keyframes[i1].scale = 2.0;
        c.keyframes[i1].rotation = 90.0;
        c.keyframes[i1].opacity = 0.0;
        c.keyframes[i1].volume = 1.0;
        let mid = c.state_at(2.0);
        assert!((mid.0 - 0.2).abs() < 1e-5);
        assert!((mid.2 - 1.5).abs() < 1e-5);
        assert!((mid.3 - 45.0).abs() < 1e-4);
        assert!((mid.4 - 0.5).abs() < 1e-5);
        assert!((mid.5 - 0.6).abs() < 1e-5);
        // Values hold before the first key and after the last.
        assert!((c.state_at(-1.0).0 - 0.0).abs() < 1e-6);
        assert!((c.state_at(9.0).0 - 0.4).abs() < 1e-6);
        assert!(c.keyframe_index_at(4.0).is_some());
        assert!(c.remove_keyframe_at(0.0));
        assert_eq!(c.keyframes.len(), 1);
        assert!(crate::model::is_voice_clip("voice-01.mp3", 0.0));
        assert!(crate::model::is_voice_clip("clip.mp4", 0.5));
        assert!(!crate::model::is_voice_clip("music.mp3", 0.0));
    }
    #[test]
    fn slice_range_trims_and_shifts_clips() {
        let mut p = Project::new();
        let a = p.add_asset(Asset {
            id: 0, name: "a.mp4".into(), path: "/tmp/a.mp4".into(), kind: TrackKind::Video,
            duration: 10.0, width: 640, height: 360, fps: 30.0, has_audio: true,
            cache_key: "slice-a".into(), is_image: false,
        });
        p.add_clip(0, a, 0.0, 0.0, 4.0, 1.0).unwrap();
        p.add_clip(0, a, 5.0, 0.0, 5.0, 1.0).unwrap();
        let q = p.slice_range(2.0, 7.0);
        let cl: Vec<&Clip> = q.tracks[0].clips.iter().collect();
        assert_eq!(cl.len(), 2);
        assert!((cl[0].start - 0.0).abs() < 1e-6);
        assert!((cl[0].in_point - 2.0).abs() < 1e-6);
        assert!((cl[0].duration - 2.0).abs() < 1e-6);
        assert!((cl[1].start - 3.0).abs() < 1e-6);
        assert!((cl[1].duration - 2.0).abs() < 1e-6);
    }

    #[test]
    fn audio_filters_include_mid_and_normalize() {
        let mut p = Project::new();
        let a = p.add_asset(Asset {
            id: 0, name: "a.wav".into(), path: "/tmp/a.wav".into(), kind: TrackKind::Audio,
            duration: 4.0, width: 0, height: 0, fps: 0.0, has_audio: true,
            cache_key: "fx-a".into(), is_image: false,
        });
        let ti = p.add_track(TrackKind::Audio);
        let cid = p.add_clip(ti, a, 0.0, 0.0, 4.0, 1.0).unwrap();
        {
            let c = p.clip_mut(cid).unwrap();
            c.bass = 0.5;
            c.eq_mid = 0.5;
            c.treble = 0.5;
            c.normalize = true;
        }
        let f = crate::tools::audio_fx_filters(p.clip(cid).unwrap()).join(",");
        assert!(f.contains("bass="));
        assert!(f.contains("equalizer=f=1200"));
        assert!(f.contains("treble="));
        assert!(f.contains("loudnorm=I=-16"));
    }
}

#[cfg(test)]
mod test_0410 {
    use super::*;

    #[test]
    fn mixer_markers_and_tools_roundtrip() {
        let mut p = Project::new();
        p.markers.push(1.5);
        p.markers.push(4.0);
        p.master_volume = 0.75;
        let ai = p.tracks.iter().position(|t| t.kind == TrackKind::Audio).unwrap();
        p.tracks[ai].solo = true;
        p.tracks[ai].volume = 0.5;
        let aid = p.add_asset(Asset {
            id: 0,
            name: "t.mp4".into(),
            path: std::path::PathBuf::from("t.mp4"),
            kind: TrackKind::Video,
            duration: 4.0,
            width: 640,
            height: 360,
            fps: 30.0,
            has_audio: false,
            cache_key: "t".into(),
            is_image: false,
        });
        let vid = p.tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap();
        let cid = p.add_clip(vid, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        p.clip_mut(cid).unwrap().stabilize = 0.4;
        p.clip_mut(cid).unwrap().sharpen = 0.6;
        let js = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&js).unwrap();
        assert_eq!(back.markers, vec![1.5, 4.0]);
        assert!((back.master_volume - 0.75).abs() < 1e-6);
        assert!(back.tracks[ai].solo);
        assert!((back.tracks[ai].volume - 0.5).abs() < 1e-6);
        let c = back.clip(cid).unwrap();
        assert!((c.stabilize - 0.4).abs() < 1e-6);
        assert!((c.sharpen - 0.6).abs() < 1e-6);
    }

    #[test]
    fn keyframe_easing_changes_the_value_curve() {
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0,
            name: "k.mp4".into(),
            path: std::path::PathBuf::from("k.mp4"),
            kind: TrackKind::Video,
            duration: 4.0,
            width: 640,
            height: 360,
            fps: 30.0,
            has_audio: false,
            cache_key: "k".into(),
            is_image: false,
        });
        let vid = p.tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap();
        let cid = p.add_clip(vid, aid, 0.0, 0.0, 2.0, 1.0).unwrap();
        let c = p.clip_mut(cid).unwrap();
        c.keyframes.push(ClipKeyframe { time: 0.0, x: 0.0, y: 0.0, scale: 1.0, rotation: 0.0, opacity: 1.0, volume: 1.0, easing: 0 });
        c.keyframes.push(ClipKeyframe { time: 2.0, x: 1.0, y: 0.0, scale: 1.0, rotation: 0.0, opacity: 1.0, volume: 1.0, easing: 0 });
        assert!((c.state_at(1.0).0 - 0.5).abs() < 1e-4);
        c.keyframes[0].easing = 4; // hold
        assert!((c.state_at(1.0).0 - 0.0).abs() < 1e-4);
        c.keyframes[0].easing = 1; // ease in
        assert!((c.state_at(1.0).0 - 0.25).abs() < 1e-4);
        c.keyframes[0].easing = 2; // ease out
        assert!((c.state_at(1.0).0 - 0.75).abs() < 1e-4);
        c.keyframes[0].easing = 3; // ease in and out
        assert!((c.state_at(1.0).0 - 0.5).abs() < 1e-4);
        assert!((c.state_at(0.5).0 - 0.15625).abs() < 1e-4);
        let js = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&js).unwrap();
        assert_eq!(back.clip(cid).unwrap().keyframes[0].easing, 3);
    }
}
