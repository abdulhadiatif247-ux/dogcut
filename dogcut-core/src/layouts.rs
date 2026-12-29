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
}
