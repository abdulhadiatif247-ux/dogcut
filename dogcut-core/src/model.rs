use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROJECT_VERSION: u32 = 1;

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
}

impl Clip {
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
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(Clip::end)
            .fold(0.0, f64::max)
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
        });
        Some(id)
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
        }
        self.tracks[ti].clips.push(Clip {
            id: new_id,
            asset_id: clip.asset_id,
            start: timeline_time,
            in_point: clip.in_point + offset,
            duration: right_duration,
            volume: clip.volume,
        });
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
        let path = std::env::temp_dir().join(format!("dogcut-test-{}.dogcut", std::process::id()));
        p.save(&path).unwrap();
        let q = Project::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(q.tracks.len(), p.tracks.len());
        assert!((q.total_duration() - 9.0).abs() < 1e-9);
    }
}
