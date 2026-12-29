//! DogCut 0.4.9 split screen layouts. Each layout is a list of boxes on the
//! canvas (x, y, w, h in 0..1). Preview and export place each clip in its box
//! with the same math and a thin separator between boxes.

pub struct LayoutDef {
    pub id: u8,
    pub name: &'static str,
    pub cells: &'static [(f32, f32, f32, f32)],
}

pub const LAYOUTS: [LayoutDef; 7] = [
    LayoutDef { id: 1, name: "2 side by side", cells: &[(0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 0.5, 1.0)] },
    LayoutDef { id: 2, name: "2 stacked", cells: &[(0.0, 0.0, 1.0, 0.5), (0.0, 0.5, 1.0, 0.5)] },
    LayoutDef { id: 3, name: "3 up", cells: &[(0.0, 0.0, 1.0 / 3.0, 1.0), (1.0 / 3.0, 0.0, 1.0 / 3.0, 1.0), (2.0 / 3.0, 0.0, 1.0 / 3.0, 1.0)] },
    LayoutDef { id: 4, name: "3 down", cells: &[(0.0, 0.0, 1.0, 1.0 / 3.0), (0.0, 1.0 / 3.0, 1.0, 1.0 / 3.0), (0.0, 2.0 / 3.0, 1.0, 1.0 / 3.0)] },
    LayoutDef { id: 5, name: "1 big + 2 small", cells: &[(0.0, 0.0, 2.0 / 3.0, 1.0), (2.0 / 3.0, 0.0, 1.0 / 3.0, 0.5), (2.0 / 3.0, 0.5, 1.0 / 3.0, 0.5)] },
    LayoutDef { id: 6, name: "4 grid", cells: &[(0.0, 0.0, 0.5, 0.5), (0.5, 0.0, 0.5, 0.5), (0.0, 0.5, 0.5, 0.5), (0.5, 0.5, 0.5, 0.5)] },
    LayoutDef { id: 7, name: "6 grid", cells: &[(0.0, 0.0, 1.0 / 3.0, 0.5), (1.0 / 3.0, 0.0, 1.0 / 3.0, 0.5), (2.0 / 3.0, 0.0, 1.0 / 3.0, 0.5), (0.0, 0.5, 1.0 / 3.0, 0.5), (1.0 / 3.0, 0.5, 1.0 / 3.0, 0.5), (2.0 / 3.0, 0.5, 1.0 / 3.0, 0.5)] },
];

pub fn layout(id: u8) -> Option<&'static LayoutDef> {
    LAYOUTS.iter().find(|l| l.id == id)
}

/// Pixel box for a layout cell: (x, y, w, h), with a 2 px separator gap and
/// even width and height so the video encoder is happy.
pub fn cell_pixels(cell: [f32; 4], w: u32, h: u32) -> (i32, i32, u32, u32) {
    let sep = 2i32;
    let x0 = (cell[0].clamp(0.0, 1.0) * w as f32).round() as i32;
    let y0 = (cell[1].clamp(0.0, 1.0) * h as f32).round() as i32;
    let x1 = ((cell[0] + cell[2]).clamp(0.0, 1.0) * w as f32).round() as i32;
    let y1 = ((cell[1] + cell[3]).clamp(0.0, 1.0) * h as f32).round() as i32;
    let left = if x0 <= sep { x0 } else { x0 + sep };
    let top = if y0 <= sep { y0 } else { y0 + sep };
    let right = if x1 >= w as i32 - sep { x1 } else { x1 - sep };
    let bottom = if y1 >= h as i32 - sep { y1 } else { y1 - sep };
    let bw = ((right - left).max(2) as u32) & !1;
    let bh = ((bottom - top).max(2) as u32) & !1;
    (left, top, bw, bh)
}

/// Apply a layout to the video track `ti`: take as many video clips as the
/// layout has boxes starting at the selected point (`anchor`), line them up,
/// keep the first on `ti` and move the others to new video tracks above.
/// Each clip keeps its own Fit or Fill. Returns (first clip id, track index).
pub fn apply_to_project(project: &mut crate::model::Project, ti: usize, anchor: f64, id: u8) -> Result<(u64, usize), String> {
    use crate::model::TrackKind;
    let def = layout(id).ok_or_else(|| "Unknown layout".to_string())?;
    let need = def.cells.len();
    let Some(track) = project.tracks.get(ti) else {
        return Err("Add a video clip to the timeline first".into());
    };
    if track.kind != TrackKind::Video || track.locked {
        return Err("This track cannot take a layout".into());
    }
    let mut ids: Vec<u64> = track
        .clips
        .iter()
        .filter(|c| c.start >= anchor - 0.05 || (c.start <= anchor && c.end() > anchor + 0.02))
        .filter(|c| project.asset(c.asset_id).map(|a| a.kind == TrackKind::Video).unwrap_or(false))
        .map(|c| c.id)
        .collect();
    ids.sort_by(|a, b| {
        let sa = project.clip(*a).map(|c| c.start).unwrap_or(0.0);
        let sb = project.clip(*b).map(|c| c.start).unwrap_or(0.0);
        sa.total_cmp(&sb)
    });
    if ids.len() < need {
        return Err(format!("{} needs {need} video clips from this point. This track has {}.", def.name, ids.len()));
    }
    let mut chosen = Vec::new();
    for cid in ids.iter().take(need) {
        if let Some(pos) = project.tracks[ti].clips.iter().position(|c| c.id == *cid) {
            chosen.push(project.tracks[ti].clips.remove(pos));
        }
    }
    let start = chosen.iter().map(|c| c.start).fold(f64::INFINITY, f64::min);
    let dur = chosen.iter().map(|c| c.duration).fold(f64::INFINITY, f64::min).max(0.25);
    for (i, (mut c, cell)) in chosen.into_iter().zip(def.cells.iter()).enumerate() {
        c.start = start;
        c.duration = dur;
        c.layout_cell = [cell.0, cell.1, cell.2, cell.3];
        c.scale = 1.0;
        c.pos_x = 0.0;
        c.pos_y = 0.0;
        c.rotation = 0.0;
        c.transition_in = 0;
        c.keyframes.clear();
        if i == 0 {
            project.tracks[ti].clips.push(c);
        } else {
            let nti = project.add_track(TrackKind::Video);
            project.tracks[nti].clips.push(c);
        }
    }
    project.tracks[ti].clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok((ids[0], ti))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_layouts_cover_the_canvas_and_cells_are_even() {
        assert_eq!(LAYOUTS.len(), 7);
        for l in LAYOUTS.iter() {
            let area: f32 = l.cells.iter().map(|c| c.2 * c.3).sum();
            assert!((area - 1.0).abs() < 0.01, "layout {} area {area}", l.name);
            for &c in l.cells {
                let (x, y, w, h) = cell_pixels([c.0, c.1, c.2, c.3], 1280, 720);
                assert!(x >= 0 && y >= 0 && w >= 2 && h >= 2 && w % 2 == 0 && h % 2 == 0);
                assert!(x as u32 + w <= 1280 && y as u32 + h <= 720);
            }
        }
        assert!(layout(6).unwrap().cells.len() == 4);
        assert!(layout(7).unwrap().cells.len() == 6);
    }

    #[test]
    fn apply_layout_five_takes_three_clips_into_boxes() {
        use crate::model::{Asset, Project, TrackKind};
        let mut p = Project::new();
        let aid = p.add_asset(Asset {
            id: 0, name: "clip.mp4".into(), path: "/tmp/clip.mp4".into(), kind: TrackKind::Video,
            duration: 9.0, width: 640, height: 360, fps: 30.0, has_audio: false,
            cache_key: "layout-test".into(), is_image: false,
        });
        let c1 = p.add_clip(0, aid, 0.0, 0.0, 3.0, 1.0).unwrap();
        p.add_clip(0, aid, 3.0, 0.0, 2.0, 1.0).unwrap();
        p.add_clip(0, aid, 5.0, 0.0, 2.5, 1.0).unwrap();
        let (first, ti) = apply_to_project(&mut p, 0, 0.0, 5).unwrap();
        assert_eq!(first, c1);
        assert_eq!(p.tracks[ti].clips.len(), 1);
        assert_eq!(p.tracks[ti].clips[0].layout_cell, [0.0, 0.0, 2.0 / 3.0, 1.0]);
        assert!((p.tracks[ti].clips[0].duration - 2.0).abs() < 1e-6);
        let cells: Vec<_> = p.tracks.iter().flat_map(|t| t.clips.iter()).filter(|c| c.layout_cell[2] > 0.0).collect();
        assert_eq!(cells.len(), 3);
        assert!(cells.iter().all(|c| c.start.abs() < 1e-6 && (c.duration - 2.0).abs() < 1e-6));
        // Too few clips gives a clear error and changes nothing.
        let mut p2 = Project::new();
        let a2 = p2.add_asset(Asset {
            id: 0, name: "one.mp4".into(), path: "/tmp/one.mp4".into(), kind: TrackKind::Video,
            duration: 4.0, width: 640, height: 360, fps: 30.0, has_audio: false,
            cache_key: "layout-one".into(), is_image: false,
        });
        p2.add_clip(0, a2, 0.0, 0.0, 2.0, 1.0).unwrap();
        assert!(apply_to_project(&mut p2, 0, 0.0, 1).is_err());
        assert_eq!(p2.tracks[0].clips.len(), 1);
    }
}
