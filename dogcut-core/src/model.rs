use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROJECT_VERSION: u32 = 3;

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
}

impl Clip {
    pub fn end(&self) -> f64 {
        self.start + self.duration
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
pub enum StickerShape {
    Square,
    Circle,
    Triangle,
    Star,
}

impl Default for StickerShape {
    fn default() -> Self {
        StickerShape::Circle
    }
}

/// A title, caption or sticker placed on top of the video.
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
    /// Size as a share of the frame height (0..1).
    pub size: f32,
    /// Gray level 0..255.
    #[serde(default = "default_gray")]
    pub gray: u8,
}

fn default_gray() -> u8 {
    240
}

impl Overlay {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub kind: TrackKind,
    pub name: String,
    pub clips: Vec<Clip>,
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
        });
        self.tracks.len() - 1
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
        let gray = match kind {
            OverlayKind::Caption => 248,
            _ => 240,
        };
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
        });
        id
    }

    pub fn overlay(&self, id: u64) -> Option<&Overlay> {
        self.overlays.iter().find(|o| o.id == id)
    }

    pub fn overlay_mut(&mut self, id: u64) -> Option<&mut Overlay> {
        self.overlays.iter_mut().find(|o| o.id == id)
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
        Ok(p)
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
}
