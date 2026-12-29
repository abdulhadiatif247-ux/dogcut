//! Project library helpers shared by the home screen and the self-test.
//!
//! Project cards, real thumbnails from the preview copy, cover frames, rename,
//! duplicate and delete. No UI code here.

use crate::media::{preview_fps, proxy_video_path};
use crate::model::{Asset, Clip, Project, TrackKind};
use crate::preview::Mjpeg;
use image::{imageops, RgbaImage};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// One saved project shown as a card on the home screen.
#[derive(Clone, Debug)]
pub struct ProjectCard {
    pub path: PathBuf,
    pub name: String,
    pub modified: SystemTime,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration: f64,
    pub cover_frame: Option<f64>,
}

/// Make a project name safe for a file name.
pub fn sanitize_project_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let out = out.trim().trim_end_matches('.').to_string();
    if out.is_empty() {
        "Untitled".to_string()
    } else {
        out
    }
}

/// A free `<name>.dogcut` path in `dir`, adding " 2", " 3" ... when taken.
pub fn unique_project_path(dir: &Path, name: &str) -> PathBuf {
    let safe = sanitize_project_name(name);
    let mut path = dir.join(format!("{safe}.dogcut"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{safe} {n}.dogcut"));
        n += 1;
    }
    path
}

/// List every saved `.dogcut` project in `dir`, newest first.
pub fn list_projects(dir: &Path) -> Vec<ProjectCard> {
    let mut out: Vec<ProjectCard> = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("dogcut")) != Some(true) {
            continue;
        }
        let Ok(project) = Project::load(&path) else { continue };
        let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        out.push(ProjectCard {
            path,
            name: project.name.clone(),
            modified,
            width: project.width,
            height: project.height,
            fps: project.fps,
            duration: project.total_duration(),
            cover_frame: project.cover_frame,
        });
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.modified));
    out
}

/// Copy a project under a new name ("Name copy"). Returns the new path.
pub fn duplicate_project(path: &Path, dir: &Path) -> Result<PathBuf, String> {
    let mut project = Project::load(path)?;
    let base = project.name.trim().to_string();
    let copy_name = if base.is_empty() { "Untitled copy".to_string() } else { format!("{base} copy") };
    project.name = copy_name.clone();
    let new_path = unique_project_path(dir, &copy_name);
    project.save(&new_path)?;
    Ok(new_path)
}

/// Rename a project and move its file to the matching `.dogcut` name.
pub fn rename_project(path: &Path, dir: &Path, new_name: &str) -> Result<PathBuf, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("The project name is empty.".into());
    }
    let mut project = Project::load(path)?;
    project.name = trimmed.to_string();
    let new_path = unique_project_path(dir, trimmed);
    project.save(&new_path)?;
    if new_path != path {
        let _ = std::fs::remove_file(path);
    }
    Ok(new_path)
}

/// Remove a project file.
pub fn delete_project(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("Could not delete project: {e}"))
}

/// Save a chosen cover frame (timeline seconds, None = first frame).
pub fn set_cover_frame(path: &Path, frame: Option<f64>) -> Result<(), String> {
    let mut project = Project::load(path)?;
    project.cover_frame = frame.map(|t| t.max(0.0));
    project.save(path)
}

/// Find the clip and source time that the cover frame should come from.
fn cover_source(project: &Project, timeline_time: f64) -> Option<(&Clip, &Asset, f64)> {
    let mut first: Option<(&Clip, &Asset)> = None;
    for track in project.tracks.iter().filter(|t| t.kind == TrackKind::Video) {
        for clip in &track.clips {
            let Some(asset) = project.asset(clip.asset_id) else { continue };
            if asset.kind != TrackKind::Video {
                continue;
            }
            if first.is_none() {
                first = Some((clip, asset));
            }
            if timeline_time >= clip.start && timeline_time < clip.end() {
                let local = (timeline_time - clip.start).max(0.0);
                let src = clip.in_point + local * clip.speed.max(0.01) as f64;
                return Some((clip, asset, src));
            }
        }
    }
    first.map(|(c, a)| (c, a, c.in_point))
}

/// Resize an image into a w x h frame with black bars (aspect kept).
pub fn letterbox(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (iw, ih) = img.dimensions();
    let mut out = RgbaImage::from_pixel(w, h, image::Rgba([12, 12, 13, 255]));
    if iw == 0 || ih == 0 {
        return out;
    }
    let scale = (w as f32 / iw as f32).min(h as f32 / ih as f32);
    let nw = ((iw as f32 * scale).round() as u32).max(1).min(w);
    let nh = ((ih as f32 * scale).round() as u32).max(1).min(h);
    let small = imageops::resize(img, nw, nh, imageops::FilterType::Triangle);
    let ox = ((w - nw) / 2) as i64;
    let oy = ((h - nh) / 2) as i64;
    imageops::replace(&mut out, &small, ox, oy);
    out
}

/// A letterboxed cover frame for a project card (480 x 270). `timeline_time`
/// overrides the saved cover; when both are None the first frame is used.
pub fn project_cover_image(
    project: &Project,
    cache_dir: &Path,
    timeline_time: Option<f64>,
) -> Option<RgbaImage> {
    let time = timeline_time.or(project.cover_frame).unwrap_or(0.0).max(0.0);
    if let Some((_, asset, src_time)) = cover_source(project, time) {
        let path = proxy_video_path(cache_dir, asset);
        if let Ok(index) = Mjpeg::open(&path) {
            let fps = preview_fps(asset.fps);
            let frame = (src_time * fps).floor().max(0.0) as usize;
            let idx = frame.min(index.frame_count().saturating_sub(1));
            if let Some(img) = index.decode(idx) {
                return Some(letterbox(&img, 480, 270));
            }
        }
    }
    // No clip yet: use the first video or photo asset in the project.
    for asset in project.assets.iter().filter(|a| a.kind == TrackKind::Video) {
        let path = proxy_video_path(cache_dir, asset);
        if let Ok(index) = Mjpeg::open(&path) {
            let frame = (time * preview_fps(asset.fps)).floor().max(0.0) as usize;
            let idx = frame.min(index.frame_count().saturating_sub(1));
            if let Some(img) = index.decode(idx) {
                return Some(letterbox(&img, 480, 270));
            }
        }
    }
    None
}

/// Cover image of a project file at its saved cover frame.
pub fn cover_image_from_file(path: &Path, cache_dir: &Path, timeline_time: Option<f64>) -> Option<RgbaImage> {
    let project = Project::load(path).ok()?;
    project_cover_image(&project, cache_dir, timeline_time)
}

/// A small preview of one timeline frame for the cover picker, without
/// letterboxing (keeps the full frame).
pub fn cover_preview_image(project: &Project, cache_dir: &Path, timeline_time: f64) -> Option<RgbaImage> {
    let time = timeline_time.max(0.0);
    if let Some((_, asset, src_time)) = cover_source(project, time) {
        let path = proxy_video_path(cache_dir, asset);
        let index = Mjpeg::open(&path).ok()?;
        let fps = preview_fps(asset.fps);
        let frame = (src_time * fps).floor().max(0.0) as usize;
        let idx = frame.min(index.frame_count().saturating_sub(1));
        if let Some(img) = index.decode(idx) {
            return Some(letterbox(&img, 480, 270));
        }
    }
    project_cover_image(project, cache_dir, Some(time))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StickerShape;

    #[test]
    fn rename_duplicate_delete_work() {
        let dir = std::env::temp_dir().join(format!("dogcut-lib-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = Project::new();
        p.name = "Alpha".into();
        let path = dir.join("Alpha.dogcut");
        p.save(&path).unwrap();

        let renamed = rename_project(&path, &dir, "Beta").unwrap();
        assert!(renamed.exists());
        assert!(!path.exists());
        assert_eq!(Project::load(&renamed).unwrap().name, "Beta");

        let copy = duplicate_project(&renamed, &dir).unwrap();
        assert!(copy.exists());
        assert_eq!(Project::load(&copy).unwrap().name, "Beta copy");

        set_cover_frame(&copy, Some(1.5)).unwrap();
        assert_eq!(Project::load(&copy).unwrap().cover_frame, Some(1.5));

        let cards = list_projects(&dir);
        assert_eq!(cards.len(), 2);

        delete_project(&copy).unwrap();
        assert!(!copy.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_defaults_round_trip() {
        let mut p = Project::new();
        let id = p.add_overlay(crate::model::OverlayKind::Text, "Hi", StickerShape::Circle, 0.0, 1.0, 0.5, 0.5, 0.1);
        let ov = p.overlay_mut(id).unwrap();
        crate::art::apply_style_preset(ov, 3);
        crate::art::apply_bubble_preset(ov, 4);
        crate::art::apply_effect_preset(ov, 15);
        let s = serde_json::to_string(&p).unwrap();
        let q: Project = serde_json::from_str(&s).unwrap();
        assert_eq!(q.overlay(id).unwrap().color, p.overlay(id).unwrap().color);
    }
}
