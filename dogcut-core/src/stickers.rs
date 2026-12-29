//! DogCut 0.3.3 stickers: 128 stickers drawn in code as clean vector shapes.
//!
//! No emoji font, no images, no downloads. Every sticker is a list of plain
//! signed-distance shapes drawn into an RGBA image. The same renderer feeds
//! the panel thumbnails, the preview and the exported MP4.

use image::RgbaImage;

pub const CATEGORIES: [&str; 11] = [
    "Yours", "Trending", "Shapes", "Emoji", "Love", "Icons", "Symbols", "Arrows", "Frames", "Speech",
    "Numbers",
];

pub struct StickerDef {
    pub id: u16,
    pub name: &'static str,
    pub cat: &'static str,
}

macro_rules! st {
    ($id:expr, $name:expr, $cat:expr) => {
        StickerDef { id: $id, name: $name, cat: $cat }
    };
}

pub const STICKERS: [StickerDef; 130] = [
    // Yours
    st!(1, "Square", "Yours"), st!(2, "Circle", "Yours"), st!(3, "Triangle", "Yours"), st!(4, "Star", "Yours"),
    st!(5, "Avatar Round", "Yours"), st!(6, "Avatar Cat", "Yours"), st!(7, "Avatar Bot", "Yours"), st!(8, "Avatar Star", "Yours"),
    // Trending
    st!(9, "Sparkle", "Trending"), st!(10, "Flame", "Trending"), st!(11, "Crown", "Trending"), st!(12, "Rocket", "Trending"),
    st!(13, "Trophy", "Trending"), st!(14, "Gift", "Trending"), st!(15, "Sunglasses Face", "Trending"), st!(16, "Party Face", "Trending"),
    st!(17, "Lightning", "Trending"), st!(18, "Music Note", "Trending"), st!(19, "Camera", "Trending"), st!(20, "Party Balloon", "Trending"),
    // Shapes
    st!(21, "Circle", "Shapes"), st!(22, "Square", "Shapes"), st!(23, "Rounded Square", "Shapes"), st!(24, "Triangle", "Shapes"),
    st!(25, "Diamond", "Shapes"), st!(26, "Pentagon", "Shapes"), st!(27, "Hexagon", "Shapes"), st!(28, "Octagon", "Shapes"),
    st!(29, "Five Star", "Shapes"), st!(30, "Six Star", "Shapes"), st!(31, "Ring", "Shapes"), st!(32, "Crescent", "Shapes"),
    // Emoji
    st!(33, "Smile", "Emoji"), st!(34, "Laugh", "Emoji"), st!(35, "Wink", "Emoji"), st!(36, "Sad", "Emoji"),
    st!(37, "Angry", "Emoji"), st!(38, "Surprise", "Emoji"), st!(39, "Cool Face", "Emoji"), st!(40, "Love Eyes", "Emoji"),
    st!(41, "Cry", "Emoji"), st!(42, "Sleepy", "Emoji"), st!(43, "Sick", "Emoji"), st!(44, "Blush", "Emoji"),
    st!(45, "Thinking", "Emoji"), st!(46, "Wow", "Emoji"),
    // Love
    st!(47, "Heart", "Love"), st!(48, "Heart Outline", "Love"), st!(49, "Broken Heart", "Love"), st!(50, "Heart Arrow", "Love"),
    st!(51, "Double Heart", "Love"), st!(52, "Heart Ring", "Love"), st!(53, "Lips", "Love"), st!(54, "Rose", "Love"),
    st!(55, "Love Letter", "Love"), st!(56, "Heart Burst", "Love"),
    // Icons
    st!(57, "Camera", "Icons"), st!(58, "Video Cam", "Icons"), st!(59, "Music Note", "Icons"), st!(60, "Play", "Icons"),
    st!(61, "Pause", "Icons"), st!(62, "Bell", "Icons"), st!(63, "Gift Box", "Icons"), st!(64, "Crown", "Icons"),
    st!(65, "Trophy", "Icons"), st!(66, "Rocket", "Icons"), st!(67, "Bulb", "Icons"), st!(68, "Cloud", "Icons"),
    st!(69, "Sun", "Icons"), st!(70, "Moon", "Icons"), st!(71, "Umbrella", "Icons"), st!(72, "Coffee Cup", "Icons"),
    st!(73, "Pizza", "Icons"), st!(74, "Ice Cream", "Icons"), st!(75, "Flower", "Icons"), st!(76, "Leaf", "Icons"),
    st!(77, "Tree", "Icons"), st!(78, "House", "Icons"), st!(79, "Car", "Icons"), st!(80, "Red Balloon", "Icons"),
    // Symbols
    st!(81, "Check", "Symbols"), st!(82, "Cross", "Symbols"), st!(83, "Plus", "Symbols"), st!(84, "Minus", "Symbols"),
    st!(85, "Question", "Symbols"), st!(86, "Exclamation", "Symbols"), st!(87, "Percent", "Symbols"), st!(88, "Copyright", "Symbols"),
    st!(89, "Power", "Symbols"), st!(90, "Wifi", "Symbols"), st!(91, "Infinity", "Symbols"), st!(92, "At Sign", "Symbols"),
    // Arrows
    st!(93, "Arrow Left", "Arrows"), st!(94, "Arrow Right", "Arrows"), st!(95, "Arrow Up", "Arrows"), st!(96, "Arrow Down", "Arrows"),
    st!(97, "Arrow Up Left", "Arrows"), st!(98, "Arrow Up Right", "Arrows"), st!(99, "Double Right", "Arrows"), st!(100, "Double Left", "Arrows"),
    st!(101, "Undo", "Arrows"), st!(102, "Refresh", "Arrows"),
    // Frames
    st!(103, "Square Frame", "Frames"), st!(104, "Circle Frame", "Frames"), st!(105, "Rounded Frame", "Frames"), st!(106, "Polaroid", "Frames"),
    st!(107, "Film Strip", "Frames"), st!(108, "Dashed Frame", "Frames"), st!(109, "Corner Frame", "Frames"), st!(110, "Double Frame", "Frames"),
    // Speech
    st!(111, "Round Bubble", "Speech"), st!(112, "Box Bubble", "Speech"), st!(113, "Thought Bubble", "Speech"), st!(114, "Shout Bubble", "Speech"),
    st!(115, "Heart Bubble", "Speech"), st!(116, "Star Bubble", "Speech"), st!(117, "Square Bubble", "Speech"), st!(118, "Dots Bubble", "Speech"),
    // Numbers
    st!(119, "Zero", "Numbers"), st!(120, "One", "Numbers"), st!(121, "Two", "Numbers"), st!(122, "Three", "Numbers"),
    st!(123, "Four", "Numbers"), st!(124, "Five", "Numbers"), st!(125, "Six", "Numbers"), st!(126, "Seven", "Numbers"),
    st!(127, "Eight", "Numbers"), st!(128, "Nine", "Numbers"),
    st!(129, "Underline", "Symbols"), st!(130, "Sparks", "Trending"),
];

pub fn sticker(id: u16) -> Option<&'static StickerDef> {
    let idx = id.checked_sub(1)? as usize;
    STICKERS.get(idx)
}

pub fn sticker_name(id: u16) -> &'static str {
    sticker(id).map(|s| s.name).unwrap_or("Sticker")
}

// ---------------------------------------------------------------------------
// Colours
// ---------------------------------------------------------------------------

const WHITE: [u8; 3] = [250, 250, 250];
const DARK: [u8; 3] = [42, 44, 56];
const RED: [u8; 3] = [236, 62, 74];
const PINK: [u8; 3] = [255, 112, 150];
const ORANGE: [u8; 3] = [255, 150, 40];
const YELLOW: [u8; 3] = [255, 214, 64];
const GOLD: [u8; 3] = [255, 190, 50];
const GREEN: [u8; 3] = [70, 200, 110];
const TEAL: [u8; 3] = [40, 190, 190];
const BLUE: [u8; 3] = [70, 150, 255];
const SKY: [u8; 3] = [140, 205, 255];
const NAVY: [u8; 3] = [40, 62, 120];
const PURPLE: [u8; 3] = [150, 100, 240];
const LAVENDER: [u8; 3] = [200, 170, 255];
const BROWN: [u8; 3] = [150, 96, 58];
const SKIN: [u8; 3] = [255, 205, 150];
const CREAM: [u8; 3] = [255, 240, 214];
const GRAY: [u8; 3] = [150, 152, 160];
const SILVER: [u8; 3] = [210, 214, 222];

// ---------------------------------------------------------------------------
// SDF helpers (normalised space -1..1 on both axes)
// ---------------------------------------------------------------------------

#[inline]
fn sd_circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r
}

#[inline]
fn sd_box(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (x - cx).abs() - (hw - r).max(0.0);
    let qy = (y - cy).abs() - (hh - r).max(0.0);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

#[inline]
fn sd_segment(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let ex = bx - ax;
    let ey = by - ay;
    let wx = x - ax;
    let wy = y - ay;
    let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
    let dx = wx - ex * t;
    let dy = wy - ey * t;
    (dx * dx + dy * dy).sqrt()
}

fn sd_poly(x: f32, y: f32, pts: &[(f32, f32)]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 1e9;
    }
    let mut d = (x - pts[0].0).powi(2) + (y - pts[0].1).powi(2);
    let mut s = 1.0f32;
    let mut j = n - 1;
    for i in 0..n {
        let ex = pts[j].0 - pts[i].0;
        let ey = pts[j].1 - pts[i].1;
        let wx = x - pts[i].0;
        let wy = y - pts[i].1;
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
        let bx = wx - ex * t;
        let by = wy - ey * t;
        d = d.min(bx * bx + by * by);
        let c1 = y >= pts[i].1;
        let c2 = y < pts[j].1;
        let c3 = ex * wy > ey * wx;
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

fn sd_heart(x: f32, y: f32, cx: f32, cy: f32, s: f32) -> f32 {
    let px = (x - cx) / s;
    let py = (cy - y) / s - 0.25;
    let a = px * px + py * py - 1.0;
    let f = a * a * a - px * px * py * py * py;
    // Rough distance from the implicit heart curve.
    f.signum() * f.abs().powf(0.08) * 0.05 * s * 1.0 + 0.0
}

fn star_pts(cx: f32, cy: f32, r1: f32, r2: f32, n: usize, rot: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(n * 2);
    for i in 0..n * 2 {
        let a = rot - std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / n as f32;
        let r = if i % 2 == 0 { r1 } else { r2 };
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    pts
}

fn arc_sd(x: f32, y: f32, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> f32 {
    // Distance to a circular arc from angle a0 to a1 (radians, y down).
    let dx = x - cx;
    let dy = y - cy;
    let mut a = dy.atan2(dx);
    if a1 > a0 {
        while a < a0 {
            a += std::f32::consts::TAU;
        }
        while a > a1 + std::f32::consts::TAU {
            a -= std::f32::consts::TAU;
        }
        if a >= a0 && a <= a1 {
            return ((dx * dx + dy * dy).sqrt() - r).abs();
        }
    }
    let p0 = (cx + r * a0.cos(), cy + r * a0.sin());
    let p1 = (cx + r * a1.cos(), cy + r * a1.sin());
    let d0 = ((x - p0.0).powi(2) + (y - p0.1).powi(2)).sqrt();
    let d1 = ((x - p1.0).powi(2) + (y - p1.1).powi(2)).sqrt();
    d0.min(d1)
}

// ---------------------------------------------------------------------------
// Canvas
// ---------------------------------------------------------------------------

struct Canvas {
    size: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(size: usize) -> Self {
        Self { size, px: vec![[0.0; 4]; size * size] }
    }

    /// Paint a signed distance fill over the whole canvas. `sdf` is in
    /// normalised units (-1..1 across the sticker box).
    fn fill(&mut self, col: [u8; 3], alpha: f32, sdf: impl Fn(f32, f32) -> f32) {
        let s = self.size as f32;
        let half = s * 0.5;
        let aa = 1.0 / half;
        for j in 0..self.size {
            let y = (j as f32 + 0.5) / half - 1.0;
            for i in 0..self.size {
                let x = (i as f32 + 0.5) / half - 1.0;
                let d = sdf(x, y);
                let cov = (0.5 - d / aa).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, col: [u8; 3]) {
        let (x0, x1, y0, y1) = self.bounds(cx - r, cx + r, cy - r, cy + r);
        let aa = 2.0 / self.size as f32;
        for j in y0..y1 {
            let y = self.ny(j);
            for i in x0..x1 {
                let x = self.nx(i);
                let cov = (0.5 - sd_circle(x, y, cx, cy, r) / aa).clamp(0.0, 1.0);
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn disc_a(&mut self, cx: f32, cy: f32, r: f32, col: [u8; 3], a: f32) {
        let (x0, x1, y0, y1) = self.bounds(cx - r, cx + r, cy - r, cy + r);
        let aa = 2.0 / self.size as f32;
        for j in y0..y1 {
            let y = self.ny(j);
            for i in x0..x1 {
                let x = self.nx(i);
                let cov = (0.5 - sd_circle(x, y, cx, cy, r) / aa).clamp(0.0, 1.0) * a;
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, w: f32, col: [u8; 3]) {
        let rr = r + w;
        let (x0, x1, y0, y1) = self.bounds(cx - rr, cx + rr, cy - rr, cy + rr);
        let aa = 2.0 / self.size as f32;
        for j in y0..y1 {
            let y = self.ny(j);
            for i in x0..x1 {
                let x = self.nx(i);
                let d = (sd_circle(x, y, cx, cy, r) - w).abs() - w;
                let cov = (0.5 - d / aa).clamp(0.0, 1.0);
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn rrect(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, col: [u8; 3]) {
        self.rrect_impl(cx, cy, hw, hh, r, col, 1.0, 0.0);
    }

    fn rrect_ring(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, w: f32, col: [u8; 3]) {
        self.rrect_impl(cx, cy, hw, hh, r, col, 1.0, w);
    }

    fn rrect_impl(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, col: [u8; 3], a: f32, ring: f32) {
        let (x0, x1, y0, y1) = self.bounds(cx - hw - 0.05, cx + hw + 0.05, cy - hh - 0.05, cy + hh + 0.05);
        let aa = 2.0 / self.size as f32;
        for j in y0..y1 {
            let y = self.ny(j);
            for i in x0..x1 {
                let x = self.nx(i);
                let d = if ring > 0.0 {
                    (sd_box(x, y, cx, cy, hw, hh, r) + ring * 0.5).abs() - ring * 0.5
                } else {
                    sd_box(x, y, cx, cy, hw, hh, r)
                };
                let cov = (0.5 - d / aa).clamp(0.0, 1.0) * a;
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn poly(&mut self, pts: &[(f32, f32)], col: [u8; 3]) {
        self.fill(col, 1.0, |x, y| sd_poly(x, y, pts));
    }

    fn poly_ring(&mut self, pts: &[(f32, f32)], w: f32, col: [u8; 3]) {
        self.fill(col, 1.0, |x, y| sd_poly(x, y, pts).abs() - w * 0.5);
    }

    fn line(&mut self, ax: f32, ay: f32, bx: f32, by: f32, w: f32, col: [u8; 3]) {
        let (x0, x1, y0, y1) = self.bounds(ax.min(bx) - w, ax.max(bx) + w, ay.min(by) - w, ay.max(by) + w);
        let aa = 2.0 / self.size as f32;
        for j in y0..y1 {
            let y = self.ny(j);
            for i in x0..x1 {
                let x = self.nx(i);
                let d = sd_segment(x, y, ax, ay, bx, by) - w * 0.5;
                let cov = (0.5 - d / aa).clamp(0.0, 1.0);
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, w: f32, col: [u8; 3]) {
        let rr = r + w;
        let (x0, x1, y0, y1) = self.bounds(cx - rr, cx + rr, cy - rr, cy + rr);
        let aa = 2.0 / self.size as f32;
        for j in y0..y1 {
            let y = self.ny(j);
            for i in x0..x1 {
                let x = self.nx(i);
                let d = arc_sd(x, y, cx, cy, r, a0, a1) - w * 0.5;
                let cov = (0.5 - d / aa).clamp(0.0, 1.0);
                if cov > 0.001 {
                    blend(&mut self.px[j * self.size + i], col, cov);
                }
            }
        }
    }

    fn star(&mut self, cx: f32, cy: f32, r1: f32, r2: f32, n: usize, rot: f32, col: [u8; 3]) {
        let pts = star_pts(cx, cy, r1, r2, n, rot);
        self.poly(&pts, col);
    }

    fn heart(&mut self, cx: f32, cy: f32, s: f32, col: [u8; 3]) {
        self.fill(col, 1.0, |x, y| sd_heart(x, y, cx, cy, s));
    }

    fn heart_ring(&mut self, cx: f32, cy: f32, s: f32, w: f32, col: [u8; 3]) {
        self.fill(col, 1.0, |x, y| sd_heart(x, y, cx, cy, s).abs() - w * 0.5);
    }

    #[inline]
    fn nx(&self, i: usize) -> f32 {
        (i as f32 + 0.5) / (self.size as f32 * 0.5) - 1.0
    }

    #[inline]
    fn ny(&self, j: usize) -> f32 {
        (j as f32 + 0.5) / (self.size as f32 * 0.5) - 1.0
    }

    fn bounds(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> (usize, usize, usize, usize) {
        let half = self.size as f32 * 0.5;
        let i0 = (((x0 + 1.0) * half).floor() as i32).clamp(0, self.size as i32) as usize;
        let i1 = (((x1 + 1.0) * half).ceil() as i32).clamp(0, self.size as i32) as usize;
        let j0 = (((y0 + 1.0) * half).floor() as i32).clamp(0, self.size as i32) as usize;
        let j1 = (((y1 + 1.0) * half).ceil() as i32).clamp(0, self.size as i32) as usize;
        (i0, i1.max(i0), j0, j1.max(j0))
    }

    /// Rounded seven-segment digit centred at (cx, cy) with height h.
    fn digit(&mut self, d: u8, cx: f32, cy: f32, h: f32, col: [u8; 3]) {
        let segs: &[u8] = match d {
            0 => &[0, 1, 2, 3, 4, 5],
            1 => &[1, 2],
            2 => &[0, 1, 6, 4, 3],
            3 => &[0, 1, 6, 2, 3],
            4 => &[5, 6, 1, 2],
            5 => &[0, 5, 6, 2, 3],
            6 => &[0, 5, 6, 4, 2, 3],
            7 => &[0, 1, 2],
            8 => &[0, 1, 2, 3, 4, 5, 6],
            _ => &[0, 1, 2, 3, 5, 6],
        };
        let w = h * 0.5;
        let t = h * 0.11;
        let xl = cx - w * 0.5;
        let xr = cx + w * 0.5;
        let yt = cy - h * 0.5;
        let ym = cy;
        let yb = cy + h * 0.5;
        for &s in segs {
            match s {
                0 => self.rrect(cx, yt, w * 0.5, t, t, col),
                1 => self.rrect(xr, (yt + ym) * 0.5, t, h * 0.25, t, col),
                2 => self.rrect(xr, (ym + yb) * 0.5, t, h * 0.25, t, col),
                3 => self.rrect(cx, yb, w * 0.5, t, t, col),
                4 => self.rrect(xl, (ym + yb) * 0.5, t, h * 0.25, t, col),
                5 => self.rrect(xl, (yt + ym) * 0.5, t, h * 0.25, t, col),
                _ => self.rrect(cx, ym, w * 0.5, t, t, col),
            }
        }
    }
}

#[inline]
fn blend(px: &mut [f32; 4], col: [u8; 3], cov: f32) {
    let a = cov.clamp(0.0, 1.0);
    // Straight-alpha "over" in float space.
    let da = px[3];
    let oa = a + da * (1.0 - a);
    if oa <= 1e-6 {
        return;
    }
    for c in 0..3 {
        let sc = col[c] as f32 / 255.0;
        px[c] = (sc * a + px[c] * da * (1.0 - a)) / oa;
    }
    px[3] = oa;
}

// ---------------------------------------------------------------------------
// Faces helper
// ---------------------------------------------------------------------------

fn face_base(c: &mut Canvas, col: [u8; 3]) {
    c.disc(0.0, 0.02, 0.86, DARK);
    c.disc(0.0, 0.0, 0.80, col);
}

fn eye(c: &mut Canvas, x: f32, y: f32, r: f32) {
    c.disc(x, y, r, DARK);
    c.disc(x - r * 0.3, y - r * 0.3, r * 0.32, WHITE);
}

// ---------------------------------------------------------------------------
// Drawing all 128 stickers
// ---------------------------------------------------------------------------

fn draw(c: &mut Canvas, id: u16) {
    match id {
        // ---- Yours ----
        1 => c.rrect(0.0, 0.0, 0.72, 0.72, 0.10, SILVER),
        2 => c.disc(0.0, 0.0, 0.78, SILVER),
        3 => c.poly(&[(0.0, -0.76), (0.78, 0.66), (-0.78, 0.66)], SILVER),
        4 => c.star(0.0, 0.05, 0.82, 0.36, 5, 0.0, SILVER),
        5 => {
            c.disc(0.0, 0.0, 0.86, [38, 40, 56]);
            c.disc(0.0, -0.04, 0.58, [255, 170, 120]);
            eye(c, -0.2, -0.1, 0.075);
            eye(c, 0.2, -0.1, 0.075);
            c.arc(0.0, 0.02, 0.3, 0.35, 2.79, 0.075, DARK);
        }
        6 => {
            c.disc(0.0, 0.05, 0.86, [38, 40, 56]);
            c.poly(&[(-0.55, -0.3), (-0.62, -0.88), (-0.12, -0.56)], [255, 190, 90]);
            c.poly(&[(0.55, -0.3), (0.62, -0.88), (0.12, -0.56)], [255, 190, 90]);
            c.disc(0.0, 0.06, 0.6, [255, 190, 90]);
            eye(c, -0.22, -0.04, 0.075);
            eye(c, 0.22, -0.04, 0.075);
            c.poly(&[(0.0, 0.12), (-0.08, 0.24), (0.08, 0.24)], [220, 90, 110]);
            c.line(-0.42, 0.22, -0.82, 0.12, 0.045, DARK);
            c.line(-0.42, 0.32, -0.82, 0.38, 0.045, DARK);
            c.line(0.42, 0.22, 0.82, 0.12, 0.045, DARK);
            c.line(0.42, 0.32, 0.82, 0.38, 0.045, DARK);
        }
        7 => {
            c.rrect(0.0, 0.08, 0.56, 0.5, 0.16, [38, 40, 56]);
            c.line(0.0, -0.42, 0.0, -0.78, 0.07, [38, 40, 56]);
            c.disc(0.0, -0.84, 0.1, [120, 200, 255]);
            c.disc(-0.2, 0.0, 0.1, [120, 200, 255]);
            c.disc(0.2, 0.0, 0.1, [120, 200, 255]);
            c.rrect(0.0, 0.36, 0.3, 0.07, 0.04, [120, 200, 255]);
            c.disc(-0.6, 0.02, 0.12, [255, 190, 90]);
            c.disc(0.6, 0.02, 0.12, [255, 190, 90]);
        }
        8 => {
            c.disc(0.0, 0.0, 0.86, [38, 40, 56]);
            c.star(0.0, -0.02, 0.62, 0.3, 5, 0.0, [255, 220, 80]);
            eye(c, -0.2, -0.08, 0.07);
            eye(c, 0.2, -0.08, 0.07);
            c.arc(0.0, 0.04, 0.24, 0.35, 2.79, 0.07, DARK);
        }
        // ---- Trending ----
        9 => {
            c.star(0.0, 0.0, 0.92, 0.24, 4, 0.0, GOLD);
            c.star(0.0, 0.0, 0.55, 0.16, 4, 0.0, WHITE);
        }
        10 => {
            c.fill([255, 120, 30], 1.0, |x, y| sd_poly(x, y, &[(0.0, -0.86), (0.42, -0.2), (0.52, 0.24), (0.32, 0.66), (0.0, 0.84), (-0.32, 0.66), (-0.52, 0.24), (-0.36, -0.16), (-0.14, 0.04), (-0.16, -0.4)]));
            c.fill([255, 214, 64], 1.0, |x, y| sd_poly(x, y, &[(0.0, -0.08), (0.3, 0.34), (0.2, 0.66), (0.0, 0.8), (-0.2, 0.66), (-0.3, 0.34)]));
            c.fill(WHITE, 1.0, |x, y| sd_heart(x, y, 0.0, 0.46, 0.18));
        }
        11 => {
            c.poly(&[(-0.72, 0.36), (-0.78, -0.34), (-0.34, -0.02), (0.0, -0.52), (0.34, -0.02), (0.78, -0.34), (0.72, 0.36)], GOLD);
            c.rrect(0.0, 0.46, 0.72, 0.13, 0.07, GOLD);
            c.disc(-0.78, -0.42, 0.1, RED);
            c.disc(0.0, -0.6, 0.1, BLUE);
            c.disc(0.78, -0.42, 0.1, GREEN);
            c.poly(&[(0.0, -0.08), (0.1, 0.14), (0.0, 0.34), (-0.1, 0.14)], RED);
        }
        12 => {
            c.rrect(0.0, 0.02, 0.3, 0.42, 0.16, WHITE);
            c.poly(&[(0.0, -0.88), (0.24, -0.36), (-0.24, -0.36)], RED);
            c.poly(&[(-0.3, -0.1), (-0.58, 0.22), (-0.3, 0.22)], RED);
            c.poly(&[(0.3, -0.1), (0.58, 0.22), (0.3, 0.22)], RED);
            c.poly(&[(-0.28, 0.42), (-0.5, 0.74), (-0.14, 0.56)], RED);
            c.poly(&[(0.28, 0.42), (0.5, 0.74), (0.14, 0.56)], RED);
            c.poly(&[(-0.05, 0.42), (0.0, 0.88), (0.1, 0.42)], ORANGE);
            c.disc(0.0, -0.08, 0.18, [160, 220, 255]);
            c.ring(0.0, -0.08, 0.18, 0.045, NAVY);
        }
        13 => {
            c.fill(GOLD, 1.0, |x, y| sd_poly(x, y, &[(-0.5, -0.62), (0.5, -0.62), (0.44, -0.06), (0.24, 0.2), (-0.24, 0.2), (-0.44, -0.06)]));
            c.arc(-0.5, -0.36, 0.28, -1.57, 1.57, 0.09, GOLD);
            c.arc(0.5, -0.36, 0.28, 1.57, 4.71, 0.09, GOLD);
            c.rrect(0.0, 0.3, 0.1, 0.16, 0.04, GOLD);
            c.rrect(0.0, 0.56, 0.42, 0.13, 0.06, YELLOW);
            c.star(0.0, -0.28, 0.2, 0.09, 5, 0.0, WHITE);
        }
        14 => {
            c.rrect(0.0, 0.14, 0.62, 0.5, 0.09, RED);
            c.rrect(0.0, -0.16, 0.66, 0.16, 0.08, PINK);
            c.rrect(0.0, 0.04, 0.1, 0.62, 0.05, YELLOW);
            c.disc(-0.2, -0.4, 0.16, YELLOW);
            c.disc(0.2, -0.4, 0.16, YELLOW);
            c.ring(-0.2, -0.4, 0.16, 0.06, PINK);
            c.ring(0.2, -0.4, 0.16, 0.06, PINK);
        }
        15 => {
            face_base(c, YELLOW);
            c.rrect(0.0, -0.14, 0.62, 0.13, 0.09, DARK);
            c.rrect(-0.28, -0.14, 0.22, 0.17, 0.08, [30, 32, 40]);
            c.rrect(0.28, -0.14, 0.22, 0.17, 0.08, [30, 32, 40]);
            c.rrect(0.0, -0.18, 0.1, 0.035, 0.02, [30, 32, 40]);
            c.line(-0.44, -0.18, -0.52, -0.22, 0.03, WHITE);
            c.line(0.44, -0.18, 0.52, -0.22, 0.03, WHITE);
            c.arc(0.0, 0.18, 0.36, 0.35, 2.79, 0.085, DARK);
        }
        16 => {
            face_base(c, YELLOW);
            c.poly(&[(0.0, -0.82), (-0.62, -1.02), (-0.4, -0.56)], RED);
            c.poly(&[(0.0, -0.82), (0.62, -1.02), (0.4, -0.56)], GREEN);
            c.disc(0.0, -0.86, 0.1, BLUE);
            eye(c, -0.26, -0.14, 0.085);
            eye(c, 0.26, -0.14, 0.085);
            c.fill(DARK, 1.0, |x, y| sd_poly(x, y, &[(-0.34, 0.22), (0.34, 0.22), (0.22, 0.54), (-0.22, 0.54)]));
            c.fill(RED, 1.0, |x, y| sd_heart(x, y, 0.0, 0.48, 0.14));
        }
        17 => c.poly(&[(0.14, -0.88), (-0.44, 0.06), (-0.02, 0.06), (-0.16, 0.88), (0.46, -0.12), (0.04, -0.12)], YELLOW),
        18 => {
            c.rrect(0.0, 0.18, 0.62, 0.56, 0.14, DARK);
            c.rrect(0.0, 0.18, 0.5, 0.44, 0.08, PINK);
            c.rrect(0.0, -0.62, 0.12, 0.06, 0.03, [38, 40, 56]);
            c.disc(0.0, -0.52, 0.06, YELLOW);
            c.disc(0.0, 0.42, 0.07, GREEN);
            c.poly(&[(0.0, -0.24), (0.2, -0.12), (0.2, 0.12), (0.0, 0.24), (-0.2, 0.12), (-0.2, -0.12)], DARK);
        }
        19 => {
            c.rrect(0.0, 0.12, 0.78, 0.48, 0.14, NAVY);
            c.rrect(0.0, -0.26, 0.34, 0.16, 0.08, NAVY);
            c.disc(0.0, 0.14, 0.36, [30, 40, 70]);
            c.ring(0.0, 0.14, 0.28, 0.06, BLUE);
            c.disc(-0.58, -0.1, 0.08, RED);
        }
        20 => {
            c.disc(0.0, -0.16, 0.56, RED);
            c.fill(RED, 1.0, |x, y| sd_poly(x, y, &[(-0.1, 0.32), (0.1, 0.32), (0.0, 0.52)]));
            c.line(-0.06, 0.5, 0.02, 0.86, 0.035, GRAY);
            c.line(0.06, 0.5, 0.14, 0.84, 0.035, GRAY);
            c.line(-0.2, -0.5, -0.36, -0.42, 0.04, WHITE);
            c.disc(-0.28, -0.3, 0.08, [255, 190, 190]);
        }
        // ---- Shapes ----
        21 => c.disc(0.0, 0.0, 0.76, BLUE),
        22 => c.rrect(0.0, 0.0, 0.74, 0.74, 0.02, GREEN),
        23 => c.rrect(0.0, 0.0, 0.74, 0.74, 0.26, PURPLE),
        24 => c.poly(&[(0.0, -0.8), (0.8, 0.68), (-0.8, 0.68)], ORANGE),
        25 => c.poly(&[(0.0, -0.86), (0.72, 0.0), (0.0, 0.86), (-0.72, 0.0)], TEAL),
        26 => {
            let pts: Vec<(f32, f32)> = (0..5).map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
                (0.78 * a.cos(), 0.78 * a.sin())
            }).collect();
            c.poly(&pts, RED);
        }
        27 => {
            let pts: Vec<(f32, f32)> = (0..6).map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                (0.8 * a.cos(), 0.8 * a.sin())
            }).collect();
            c.poly(&pts, GOLD);
        }
        28 => {
            let pts: Vec<(f32, f32)> = (0..8).map(|i| {
                let a = std::f32::consts::FRAC_PI_8 + i as f32 * std::f32::consts::TAU / 8.0;
                (0.8 * a.cos(), 0.8 * a.sin())
            }).collect();
            c.poly(&pts, PINK);
        }
        29 => c.star(0.0, 0.04, 0.86, 0.36, 5, 0.0, YELLOW),
        30 => c.star(0.0, 0.02, 0.84, 0.44, 6, 0.0, SKY),
        31 => c.ring(0.0, 0.0, 0.66, 0.13, PURPLE),
        32 => {
            c.disc(0.0, 0.0, 0.78, YELLOW);
            c.disc(0.34, -0.2, 0.66, [0, 0, 0]);
        }
        // ---- Emoji ----
        33 => {
            face_base(c, YELLOW);
            eye(c, -0.26, -0.14, 0.09);
            eye(c, 0.26, -0.14, 0.09);
            c.arc(0.0, 0.08, 0.42, 0.34, 2.8, 0.09, DARK);
        }
        34 => {
            face_base(c, YELLOW);
            c.arc(-0.28, -0.12, 0.13, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.arc(0.28, -0.12, 0.13, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.fill(DARK, 1.0, |x, y| sd_poly(x, y, &[(-0.4, 0.16), (0.4, 0.16), (0.26, 0.52), (0.0, 0.58), (-0.26, 0.52)]));
            c.fill(WHITE, 1.0, |x, y| sd_box(x, y, 0.0, 0.22, 0.3, 0.07, 0.04));
            c.fill(RED, 1.0, |x, y| sd_box(x, y, 0.0, 0.4, 0.16, 0.09, 0.06));
        }
        35 => {
            face_base(c, YELLOW);
            eye(c, -0.28, -0.14, 0.09);
            c.arc(0.28, -0.06, 0.14, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.arc(0.0, 0.1, 0.4, 0.34, 2.8, 0.09, DARK);
        }
        36 => {
            face_base(c, YELLOW);
            eye(c, -0.26, -0.14, 0.09);
            eye(c, 0.26, -0.14, 0.09);
            c.arc(0.0, 0.62, 0.36, 3.5, 5.9, 0.09, DARK);
        }
        37 => {
            face_base(c, [255, 180, 60]);
            c.line(-0.46, -0.34, -0.14, -0.2, 0.09, DARK);
            c.line(0.46, -0.34, 0.14, -0.2, 0.09, DARK);
            eye(c, -0.26, -0.06, 0.085);
            eye(c, 0.26, -0.06, 0.085);
            c.arc(0.0, 0.62, 0.32, 3.5, 5.9, 0.09, DARK);
        }
        38 => {
            face_base(c, YELLOW);
            c.disc(-0.24, -0.12, 0.12, DARK);
            c.disc(0.24, -0.12, 0.12, DARK);
            c.ring(0.0, 0.36, 0.18, 0.08, DARK);
        }
        39 => {
            face_base(c, YELLOW);
            c.rrect(0.0, -0.14, 0.6, 0.13, 0.09, DARK);
            c.rrect(-0.27, -0.14, 0.2, 0.16, 0.08, [30, 32, 40]);
            c.rrect(0.27, -0.14, 0.2, 0.16, 0.08, [30, 32, 40]);
            c.rrect(0.0, -0.18, 0.09, 0.03, 0.02, [30, 32, 40]);
            c.arc(0.0, 0.2, 0.34, 0.3, 2.84, 0.08, DARK);
        }
        40 => {
            face_base(c, YELLOW);
            c.heart(-0.28, -0.12, 0.2, RED);
            c.heart(0.28, -0.12, 0.2, RED);
            c.arc(0.0, 0.1, 0.42, 0.34, 2.8, 0.09, DARK);
        }
        41 => {
            face_base(c, YELLOW);
            c.arc(-0.26, -0.08, 0.13, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.arc(0.26, -0.08, 0.13, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.fill(SKY, 1.0, |x, y| sd_poly(x, y, &[(-0.28, 0.04), (0.28, 0.04), (0.2, 0.42), (0.0, 0.5), (-0.2, 0.42)]));
            c.arc(0.0, 0.56, 0.18, 3.5, 5.9, 0.08, DARK);
            c.disc(-0.56, -0.02, 0.07, SKY);
            c.disc(0.56, -0.02, 0.07, SKY);
        }
        42 => {
            face_base(c, YELLOW);
            c.arc(-0.26, -0.12, 0.13, 0.2, 2.94, 0.075, DARK);
            c.arc(0.26, -0.12, 0.13, 0.2, 2.94, 0.075, DARK);
            c.ring(0.0, 0.36, 0.12, 0.07, DARK);
            c.line(0.52, -0.62, 0.86, -0.76, 0.09, SKY);
            c.line(0.6, -0.44, 0.94, -0.5, 0.09, SKY);
            c.line(0.66, -0.26, 0.98, -0.24, 0.09, SKY);
        }
        43 => {
            face_base(c, [150, 220, 130]);
            c.arc(-0.26, -0.12, 0.13, 0.2, 2.94, 0.075, DARK);
            c.arc(0.26, -0.12, 0.13, 0.2, 2.94, 0.075, DARK);
            c.arc(0.0, 0.6, 0.3, 3.6, 5.8, 0.085, DARK);
            c.disc(0.0, 0.22, 0.1, SKY);
            c.disc(-0.3, -0.3, 0.08, [90, 180, 200]);
            c.disc(0.34, -0.28, 0.06, [90, 180, 200]);
        }
        44 => {
            face_base(c, YELLOW);
            c.arc(-0.26, -0.06, 0.13, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.arc(0.26, -0.06, 0.13, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.disc_a(-0.5, 0.12, 0.16, [255, 110, 130], 0.75);
            c.disc_a(0.5, 0.12, 0.16, [255, 110, 130], 0.75);
            c.arc(0.0, 0.14, 0.3, 0.5, 2.64, 0.075, DARK);
        }
        45 => {
            face_base(c, YELLOW);
            eye(c, -0.26, -0.16, 0.08);
            eye(c, 0.26, -0.16, 0.08);
            c.line(-0.46, -0.38, -0.14, -0.42, 0.08, DARK);
            c.line(0.14, -0.34, 0.46, -0.38, 0.08, DARK);
            c.line(-0.02, 0.3, 0.2, 0.3, 0.08, DARK);
            c.disc(0.58, 0.34, 0.15, SKIN);
            c.ring(0.58, 0.34, 0.15, 0.04, DARK);
        }
        46 => {
            face_base(c, YELLOW);
            c.arc(-0.26, -0.12, 0.14, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.arc(0.26, -0.12, 0.14, std::f32::consts::PI, std::f32::consts::TAU, 0.075, DARK);
            c.disc(0.0, 0.32, 0.2, DARK);
            c.fill(WHITE, 1.0, |x, y| sd_box(x, y, 0.0, 0.22, 0.16, 0.04, 0.03));
        }
        // ---- Love ----
        47 => c.heart(0.0, -0.02, 0.72, RED),
        48 => c.heart_ring(0.0, -0.02, 0.72, 0.13, PINK),
        49 => {
            c.fill(RED, 1.0, |x, y| sd_heart(x, y, -0.28, -0.04, 0.6));
            c.fill(RED, 1.0, |x, y| sd_heart(x, y, 0.28, -0.04, 0.6));
            c.poly(&[(-0.12, -0.3), (0.0, 0.34), (0.14, -0.3)], WHITE);
            c.poly(&[(-0.08, 0.02), (0.08, 0.06), (0.02, 0.16)], WHITE);
        }
        50 => {
            c.heart(0.0, 0.08, 0.62, PINK);
            c.line(-0.84, -0.32, 0.56, 0.62, 0.08, GOLD);
            c.poly(&[(0.74, 0.76), (0.46, 0.68), (0.6, 0.46)], GOLD);
            c.poly(&[(-0.84, -0.32), (-0.9, -0.56), (-0.6, -0.44)], RED);
            c.poly(&[(-0.84, -0.32), (-1.02, -0.2), (-0.76, -0.1)], RED);
        }
        51 => {
            c.heart(-0.26, -0.14, 0.56, PINK);
            c.heart(0.26, 0.26, 0.5, RED);
        }
        52 => {
            c.ring(0.0, 0.0, 0.56, 0.13, GOLD);
            c.fill(RED, 1.0, |x, y| sd_heart(x, y, 0.0, 0.54, 0.26));
            c.star(0.0, -0.56, 0.24, 0.1, 5, 0.0, SKY);
        }
        53 => {
            c.fill(RED, 1.0, |x, y| sd_heart(x, y, 0.0, 0.05, 0.78));
            c.fill(DARK, 1.0, |x, y| sd_box(x, y, 0.0, -0.1, 0.56, 0.055, 0.05));
            c.fill(RED, 1.0, |x, y| sd_box(x, y, 0.0, -0.03, 0.6, 0.085, 0.08));
        }
        54 => {
            c.line(0.1, -0.1, 0.22, 0.84, 0.08, GREEN);
            c.fill(GREEN, 1.0, |x, y| sd_poly(x, y, &[(0.16, 0.34), (0.56, 0.2), (0.4, 0.5)]));
            c.fill(GREEN, 1.0, |x, y| sd_poly(x, y, &[(0.12, 0.56), (-0.3, 0.44), (-0.14, 0.72)]));
            c.disc(0.06, -0.34, 0.36, RED);
            c.disc(0.0, -0.38, 0.2, [255, 110, 130]);
            c.arc(0.06, -0.34, 0.26, 3.6, 5.4, 0.05, [180, 30, 50]);
        }
        55 => {
            c.rrect(0.0, 0.04, 0.72, 0.5, 0.08, CREAM);
            c.poly(&[(-0.7, -0.4), (0.0, 0.14), (0.7, -0.4)], [235, 220, 190]);
            c.poly_ring(&[(-0.7, -0.38), (0.0, 0.16), (0.7, -0.38)], 0.06, [190, 170, 140]);
            c.heart(0.0, 0.16, 0.24, RED);
        }
        56 => {
            c.heart(0.0, 0.0, 0.56, RED);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                c.line(0.56 * a.cos(), 0.56 * a.sin(), 0.88 * a.cos(), 0.88 * a.sin(), 0.07, GOLD);
            }
        }
        // ---- Icons ----
        57 => {
            c.rrect(0.0, 0.12, 0.76, 0.5, 0.14, DARK);
            c.rrect(0.0, -0.3, 0.34, 0.16, 0.07, DARK);
            c.disc(0.0, 0.12, 0.38, SILVER);
            c.ring(0.0, 0.12, 0.3, 0.07, DARK);
            c.disc(-0.56, -0.1, 0.08, RED);
         }
        58 => {
            c.rrect(-0.2, 0.04, 0.46, 0.44, 0.1, DARK);
            c.poly(&[(0.26, 0.04), (0.74, -0.3), (0.74, 0.38)], DARK);
            c.ring(-0.2, 0.04, 0.22, 0.07, SILVER);
            c.disc(-0.2, 0.04, 0.08, RED);
         }
        59 => {
            c.rrect(0.0, 0.08, 0.6, 0.52, 0.14, BLUE);
            c.rrect(-0.14, -0.62, 0.1, 0.08, 0.03, DARK);
            c.rrect(0.26, -0.5, 0.1, 0.08, 0.03, DARK);
            c.line(0.0, -0.56, 0.0, -0.26, 0.08, DARK);
            c.line(0.26, -0.44, 0.1, -0.3, 0.08, DARK);
            c.disc(-0.14, 0.3, 0.08, YELLOW);
        }
        60 => {
            c.disc(0.0, 0.0, 0.82, DARK);
            c.poly(&[(-0.24, -0.44), (0.5, 0.0), (-0.24, 0.44)], WHITE);
        }
        61 => {
            c.disc(0.0, 0.0, 0.82, DARK);
            c.rrect(-0.26, 0.0, 0.11, 0.36, 0.06, WHITE);
            c.rrect(0.26, 0.0, 0.11, 0.36, 0.06, WHITE);
        }
        62 => {
            c.arc(0.0, 0.08, 0.5, std::f32::consts::PI, std::f32::consts::TAU, 0.14, GOLD);
            c.rrect(-0.5, 0.16, 0.1, 0.24, 0.06, GOLD);
            c.rrect(0.5, 0.16, 0.1, 0.24, 0.06, GOLD);
            c.rrect(0.0, 0.2, 0.62, 0.1, 0.06, GOLD);
            c.disc(0.0, 0.62, 0.15, [200, 150, 40]);
            c.rrect(0.0, -0.64, 0.09, 0.08, 0.04, GOLD);
        }
        63 => {
            c.rrect(0.0, 0.14, 0.62, 0.5, 0.09, BLUE);
            c.rrect(0.0, -0.18, 0.66, 0.17, 0.08, SKY);
            c.rrect(0.0, 0.02, 0.1, 0.64, 0.05, YELLOW);
            c.ring(-0.2, -0.42, 0.16, 0.06, YELLOW);
            c.ring(0.2, -0.42, 0.16, 0.06, YELLOW);
        }
        64 => {
            c.poly(&[(-0.72, 0.34), (-0.78, -0.36), (-0.34, -0.04), (0.0, -0.56), (0.34, -0.04), (0.78, -0.36), (0.72, 0.34)], YELLOW);
            c.rrect(0.0, 0.48, 0.72, 0.14, 0.07, GOLD);
            c.disc(-0.76, -0.44, 0.1, RED);
            c.disc(0.0, -0.62, 0.1, BLUE);
            c.disc(0.76, -0.44, 0.1, GREEN);
            c.disc(0.0, 0.16, 0.1, RED);
        }
        65 => {
            c.fill(SILVER, 1.0, |x, y| sd_poly(x, y, &[(-0.5, -0.66), (0.5, -0.66), (0.44, -0.08), (0.24, 0.2), (-0.24, 0.2), (-0.44, -0.08)]));
            c.arc(-0.5, -0.38, 0.28, -1.57, 1.57, 0.09, SILVER);
            c.arc(0.5, -0.38, 0.28, 1.57, 4.71, 0.09, SILVER);
            c.rrect(0.0, 0.32, 0.1, 0.16, 0.04, [160, 164, 172]);
            c.rrect(0.0, 0.58, 0.44, 0.14, 0.07, [120, 124, 134]);
        }
        66 => {
            c.rrect(0.0, 0.04, 0.3, 0.42, 0.16, WHITE);
            c.poly(&[(-0.3, -0.1), (-0.6, 0.24), (-0.3, 0.24)], BLUE);
            c.poly(&[(0.3, -0.1), (0.6, 0.24), (0.3, 0.24)], BLUE);
            c.poly(&[(-0.28, 0.44), (-0.52, 0.78), (-0.14, 0.58)], RED);
            c.poly(&[(0.28, 0.44), (0.52, 0.78), (0.14, 0.58)], RED);
            c.disc(0.0, -0.1, 0.18, [120, 200, 255]);
            c.poly(&[(-0.05, 0.42), (0.0, 0.9), (0.1, 0.42)], ORANGE);
        }
        67 => {
            c.disc(0.0, -0.16, 0.5, YELLOW);
            c.rrect(0.0, 0.46, 0.26, 0.2, 0.07, SILVER);
            c.rrect(0.0, 0.7, 0.32, 0.09, 0.04, GRAY);
            c.arc(-0.04, -0.16, 0.22, 2.2, 3.6, 0.06, WHITE);
            c.line(0.0, -0.7, 0.0, -0.86, 0.07, GOLD);
            c.line(-0.52, -0.5, -0.66, -0.6, 0.07, GOLD);
            c.line(0.52, -0.5, 0.66, -0.6, 0.07, GOLD);
        }
        68 => {
            c.disc(-0.36, 0.12, 0.36, SILVER);
            c.disc(0.06, -0.06, 0.46, SILVER);
            c.disc(0.44, 0.16, 0.32, SILVER);
            c.rrect(0.04, 0.32, 0.66, 0.2, 0.2, SILVER);
        }
        69 => {
            c.disc(0.0, 0.0, 0.42, YELLOW);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                c.line(0.56 * a.cos(), 0.56 * a.sin(), 0.84 * a.cos(), 0.84 * a.sin(), 0.1, ORANGE);
            }
        }
        70 => {
            c.disc(0.1, -0.04, 0.56, YELLOW);
            c.disc(0.34, -0.24, 0.5, [70, 80, 140]);
            c.star(-0.5, 0.42, 0.16, 0.07, 4, 0.0, WHITE);
            c.star(0.5, 0.5, 0.12, 0.05, 4, 0.0, WHITE);
            c.star(-0.16, 0.62, 0.1, 0.04, 4, 0.0, WHITE);
        }
        71 => {
            c.arc(0.0, 0.0, 0.8, std::f32::consts::PI, std::f32::consts::TAU, 0.14, RED);
            c.line(0.0, 0.0, 0.0, 0.82, 0.08, DARK);
            c.arc(0.0, 0.82, 0.16, std::f32::consts::PI, std::f32::consts::TAU, 0.08, DARK);
            c.disc(-0.4, 0.24, 0.07, [120, 200, 255]);
            c.disc(0.4, 0.42, 0.06, [120, 200, 255]);
        }
        72 => {
            c.rrect(0.0, 0.14, 0.44, 0.46, 0.14, WHITE);
            c.disc(0.52, 0.1, 0.22, WHITE);
            c.disc(0.52, 0.1, 0.12, [70, 46, 34]);
            c.rrect(0.0, 0.4, 0.3, 0.1, 0.08, [70, 46, 34]);
            c.line(-0.16, -0.44, -0.16, -0.62, 0.07, SILVER);
            c.line(0.08, -0.4, 0.08, -0.6, 0.07, SILVER);
            c.fill(SILVER, 1.0, |x, y| sd_box(x, y, 0.0, 0.68, 0.62, 0.09, 0.06));
        }
        73 => {
            c.poly(&[(0.0, -0.8), (0.78, 0.42), (-0.78, 0.42)], [255, 196, 70]);
            c.rrect(0.0, 0.56, 0.62, 0.16, 0.14, BROWN);
            c.disc(-0.28, 0.14, 0.14, RED);
            c.disc(0.28, 0.16, 0.14, RED);
            c.disc(0.0, -0.14, 0.12, RED);
            c.disc(-0.06, 0.0, 0.06, WHITE);
        }
        74 => {
            c.poly(&[(0.0, 0.0), (0.46, 0.72), (-0.46, 0.72)], [230, 180, 120]);
            c.disc(-0.14, 0.26, 0.5, PINK);
            c.disc(0.14, 0.16, 0.5, [255, 150, 180]);
            c.disc(0.0, -0.36, 0.14, RED);
            c.line(0.0, -0.3, 0.0, 0.06, 0.06, GOLD);
        }
        75 => {
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                c.disc(0.3 * a.cos(), -0.14 + 0.3 * a.sin(), 0.26, [255, 130, 180]);
            }
            c.disc(0.0, -0.14, 0.2, YELLOW);
            c.line(0.0, 0.14, 0.0, 0.84, 0.08, GREEN);
            c.fill(GREEN, 1.0, |x, y| sd_poly(x, y, &[(0.02, 0.5), (0.44, 0.34), (0.3, 0.66)]));
        }
        76 => {
            c.fill(GREEN, 1.0, |x, y| sd_poly(x, y, &[(0.0, -0.84), (0.56, -0.4), (0.6, 0.2), (0.0, 0.84), (-0.6, 0.2), (-0.56, -0.4)]));
            c.line(0.0, -0.66, 0.0, 0.76, 0.07, [30, 120, 60]);
            c.line(0.0, -0.2, 0.3, -0.42, 0.05, [30, 120, 60]);
            c.line(0.0, 0.14, -0.3, -0.06, 0.05, [30, 120, 60]);
        }
        77 => {
            c.rrect(0.0, 0.44, 0.14, 0.42, 0.06, BROWN);
            c.disc(0.0, -0.3, 0.48, GREEN);
            c.disc(-0.44, 0.0, 0.34, [50, 170, 90]);
            c.disc(0.44, 0.0, 0.34, [50, 170, 90]);
            c.disc(0.0, -0.1, 0.2, [90, 220, 130]);
        }
        78 => {
            c.poly(&[(0.0, -0.82), (0.82, -0.06), (-0.82, -0.06)], RED);
            c.rrect(0.0, 0.34, 0.56, 0.44, 0.04, CREAM);
            c.rrect(-0.24, 0.36, 0.14, 0.36, 0.04, BROWN);
            c.rrect(0.24, 0.28, 0.16, 0.16, 0.04, SKY);
            c.rrect(0.44, -0.32, 0.09, 0.24, 0.03, BROWN);
        }
        79 => {
            c.rrect(0.0, 0.16, 0.82, 0.28, 0.14, BLUE);
            c.fill(BLUE, 1.0, |x, y| sd_poly(x, y, &[(-0.44, -0.1), (-0.22, -0.48), (0.3, -0.48), (0.5, -0.1)]));
            c.rrect(0.04, -0.28, 0.26, 0.13, 0.04, SKY);
            c.disc(-0.44, 0.46, 0.2, DARK);
            c.disc(-0.44, 0.46, 0.09, SILVER);
            c.disc(0.44, 0.46, 0.2, DARK);
            c.disc(0.44, 0.46, 0.09, SILVER);
            c.disc(0.74, 0.14, 0.09, YELLOW);
        }
        80 => {
            c.fill(RED, 1.0, |x, y| sd_circle(x, y, 0.0, -0.2, 0.56));
            c.poly(&[(-0.1, 0.32), (0.1, 0.32), (0.0, 0.5)], RED);
            c.line(-0.04, 0.5, 0.04, 0.86, 0.04, GRAY);
            c.line(0.06, 0.5, 0.14, 0.82, 0.04, GRAY);
            c.disc(-0.26, -0.36, 0.1, [255, 170, 170]);
        }
        // ---- Symbols ----
        81 => {
            c.disc(0.0, 0.0, 0.82, GREEN);
            c.fill(WHITE, 1.0, |x, y| sd_segment(x, y, -0.4, 0.02, -0.1, 0.34).min(sd_segment(x, y, -0.1, 0.34, 0.44, -0.34)) - 0.105);
        }
        82 => {
            c.disc(0.0, 0.0, 0.82, RED);
            c.line(-0.34, -0.34, 0.34, 0.34, 0.2, WHITE);
            c.line(0.34, -0.34, -0.34, 0.34, 0.2, WHITE);
        }
        83 => {
            c.rrect(0.0, 0.0, 0.42, 0.42, 0.14, BLUE);
            c.rrect(0.0, 0.0, 0.3, 0.095, 0.04, WHITE);
            c.rrect(0.0, 0.0, 0.095, 0.3, 0.04, WHITE);
        }
        84 => {
            c.rrect(0.0, 0.0, 0.42, 0.42, 0.14, DARK);
            c.rrect(0.0, 0.0, 0.3, 0.095, 0.04, WHITE);
        }
        85 => {
            c.disc(0.0, 0.0, 0.84, PURPLE);
            c.arc(0.0, -0.22, 0.22, 3.5, 6.9, 0.13, WHITE);
            c.line(0.0, -0.08, 0.0, 0.2, 0.15, WHITE);
            c.disc(0.0, 0.46, 0.1, WHITE);
        }
        86 => {
            c.disc(0.0, 0.0, 0.84, ORANGE);
            c.rrect(0.0, -0.2, 0.13, 0.36, 0.08, WHITE);
            c.disc(0.0, 0.46, 0.12, WHITE);
        }
        87 => {
            c.disc(0.0, 0.0, 0.84, TEAL);
            c.ring(-0.3, -0.32, 0.18, 0.09, WHITE);
            c.ring(0.3, 0.32, 0.18, 0.09, WHITE);
            c.line(-0.36, 0.42, 0.36, -0.42, 0.13, WHITE);
        }
        88 => {
            c.ring(0.0, 0.0, 0.62, 0.14, DARK);
            c.arc(0.08, 0.0, 0.28, 0.8, 5.48, 0.12, DARK);
        }
        89 => {
            c.disc(0.0, 0.0, 0.84, [60, 180, 120]);
            c.arc(0.0, 0.02, 0.36, -2.2, 2.2, 0.13, WHITE);
            c.line(0.0, 0.02, 0.0, -0.46, 0.13, WHITE);
        }
        90 => {
            c.disc(0.0, 0.0, 0.84, NAVY);
            for r in [0.22f32, 0.44, 0.66] {
                c.arc(0.0, 0.3, r, 3.93, 5.5, 0.11, WHITE);
            }
            c.disc(0.0, 0.34, 0.1, WHITE);
        }
        91 => {
            c.ring(-0.34, 0.0, 0.32, 0.14, PINK);
            c.ring(0.34, 0.0, 0.32, 0.14, PINK);
        }
        92 => {
            c.disc(0.0, 0.0, 0.84, BLUE);
            c.ring(0.02, 0.02, 0.28, 0.12, WHITE);
            c.arc(0.02, 0.02, 0.32, -0.6, 1.3, 0.13, WHITE);
        }
        // ---- Arrows ----
        93 => {
            c.poly(&[(-0.78, 0.0), (-0.1, -0.6), (-0.1, -0.24), (0.78, -0.24), (0.78, 0.24), (-0.1, 0.24), (-0.1, 0.6)], BLUE);
        }
        94 => {
            c.poly(&[(0.78, 0.0), (0.1, -0.6), (0.1, -0.24), (-0.78, -0.24), (-0.78, 0.24), (0.1, 0.24), (0.1, 0.6)], GREEN);
        }
        95 => {
            c.poly(&[(0.0, -0.78), (0.6, -0.1), (0.24, -0.1), (0.24, 0.78), (-0.24, 0.78), (-0.24, -0.1), (-0.6, -0.1)], ORANGE);
        }
        96 => {
            c.poly(&[(0.0, 0.78), (0.6, 0.1), (0.24, 0.1), (0.24, -0.78), (-0.24, -0.78), (-0.24, 0.1), (-0.6, 0.1)], RED);
        }
        97 => {
            c.line(0.56, 0.56, -0.3, -0.3, 0.2, PURPLE);
            c.poly(&[(-0.66, -0.66), (-0.1, -0.62), (-0.62, -0.1)], PURPLE);
            c.line(-0.56, 0.56, 0.56, -0.56, 0.2, LAVENDER);
            c.poly(&[(0.66, -0.66), (0.1, -0.62), (0.62, -0.1)], LAVENDER);
        }
        98 => {
            c.line(-0.56, 0.56, 0.3, -0.3, 0.2, TEAL);
            c.poly(&[(0.66, -0.66), (0.1, -0.62), (0.62, -0.1)], TEAL);
        }
        99 => {
            c.poly(&[(-0.82, -0.5), (-0.36, 0.0), (-0.82, 0.5), (-0.62, 0.5), (-0.18, 0.0), (-0.62, -0.5)], DARK);
            c.poly(&[(-0.26, -0.5), (0.2, 0.0), (-0.26, 0.5), (-0.06, 0.5), (0.4, 0.0), (-0.06, -0.5)], DARK);
            c.poly(&[(0.34, -0.5), (0.8, 0.0), (0.34, 0.5), (0.54, 0.5), (1.0, 0.0), (0.54, -0.5)], DARK);
        }
        100 => {
            c.poly(&[(0.82, -0.5), (0.36, 0.0), (0.82, 0.5), (0.62, 0.5), (0.18, 0.0), (0.62, -0.5)], DARK);
            c.poly(&[(0.26, -0.5), (-0.2, 0.0), (0.26, 0.5), (0.06, 0.5), (-0.4, 0.0), (0.06, -0.5)], DARK);
            c.poly(&[(-0.34, -0.5), (-0.8, 0.0), (-0.34, 0.5), (-0.54, 0.5), (-1.0, 0.0), (-0.54, -0.5)], DARK);
        }
        101 => {
            c.arc(0.04, 0.1, 0.5, 3.6, 6.9, 0.15, DARK);
            c.poly(&[(-0.9, 0.02), (-0.42, -0.2), (-0.46, 0.26)], DARK);
        }
        102 => {
            c.arc(0.0, 0.05, 0.56, -2.5, 1.9, 0.15, TEAL);
            c.poly(&[(0.7, -0.26), (0.46, 0.2), (0.18, -0.16)], TEAL);
        }
        // ---- Frames ----
        103 => {
            c.rrect_ring(0.0, 0.0, 0.82, 0.82, 0.04, 0.14, WHITE);
            c.rrect_ring(0.0, 0.0, 0.68, 0.68, 0.02, 0.04, GOLD);
        }
        104 => {
            c.ring(0.0, 0.0, 0.72, 0.13, WHITE);
            c.ring(0.0, 0.0, 0.56, 0.04, GOLD);
        }
        105 => {
            c.rrect_ring(0.0, 0.0, 0.8, 0.8, 0.3, 0.16, WHITE);
            c.rrect_ring(0.0, 0.0, 0.62, 0.62, 0.22, 0.04, SKY);
        }
        106 => {
            c.rrect(0.0, 0.0, 0.72, 0.8, 0.06, WHITE);
            c.rrect(0.0, -0.14, 0.56, 0.52, 0.03, [180, 210, 230]);
            c.disc(-0.24, -0.34, 0.12, YELLOW);
            c.poly(&[(-0.56, 0.2), (-0.06, -0.26), (0.26, 0.04), (0.56, -0.14), (0.56, 0.38), (-0.56, 0.38)], [110, 170, 130]);
        }
        107 => {
            c.rrect(0.0, 0.0, 0.8, 0.62, 0.05, DARK);
            for i in 0..4 {
                let x = -0.51 + i as f32 * 0.34;
                c.rrect(x, -0.62, 0.11, 0.08, 0.02, WHITE);
                c.rrect(x, 0.62, 0.11, 0.08, 0.02, WHITE);
            }
            c.rrect(-0.51, 0.0, 0.1, 0.42, 0.03, [70, 72, 90]);
            c.rrect(-0.17, 0.0, 0.1, 0.42, 0.03, [100, 104, 128]);
            c.rrect(0.17, 0.0, 0.1, 0.42, 0.03, [70, 72, 90]);
            c.rrect(0.51, 0.0, 0.1, 0.42, 0.03, [100, 104, 128]);
        }
        108 => {
            for i in 0..6 {
                let t = -0.75 + i as f32 * 0.3;
                c.rrect(t, -0.8, 0.11, 0.055, 0.04, PINK);
                c.rrect(t, 0.8, 0.11, 0.055, 0.04, PINK);
                c.rrect(-0.8, t, 0.055, 0.11, 0.04, PINK);
                c.rrect(0.8, t, 0.055, 0.11, 0.04, PINK);
            }
        }
        109 => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                c.line(0.82 * sx, 0.82 * sy, 0.3 * sx, 0.82 * sy, 0.14, WHITE);
                c.line(0.82 * sx, 0.82 * sy, 0.82 * sx, 0.3 * sy, 0.14, WHITE);
            }
        }
        110 => {
            c.rrect_ring(0.0, 0.0, 0.84, 0.84, 0.05, 0.1, WHITE);
            c.rrect_ring(0.0, 0.0, 0.66, 0.66, 0.04, 0.06, GOLD);
            c.rrect_ring(0.0, 0.0, 0.5, 0.5, 0.03, 0.04, WHITE);
        }
        // ---- Speech ----
        111 => {
            c.disc(0.0, -0.12, 0.64, WHITE);
            c.poly(&[(-0.34, 0.36), (-0.06, 0.36), (-0.44, 0.78)], WHITE);
        }
        112 => {
            c.rrect(0.0, -0.12, 0.74, 0.52, 0.24, SKY);
            c.poly(&[(-0.36, 0.3), (-0.04, 0.3), (-0.5, 0.8)], SKY);
        }
        113 => {
            c.disc(-0.06, -0.16, 0.56, WHITE);
            c.disc(0.46, 0.16, 0.34, WHITE);
            c.disc(0.62, 0.6, 0.2, WHITE);
            c.disc(0.66, 0.82, 0.1, WHITE);
        }
        114 => {
            let mut pts = Vec::new();
            for i in 0..28 {
                let a = i as f32 * std::f32::consts::TAU / 28.0;
                let r = if i % 2 == 0 { 0.86 } else { 0.62 };
                pts.push((r * a.cos(), -0.04 + r * a.sin() * 0.78));
            }
            c.poly(&pts, YELLOW);
        }
        115 => {
            c.heart(-0.02, -0.14, 0.72, PINK);
            c.poly(&[(-0.36, 0.3), (-0.08, 0.36), (-0.46, 0.78)], PINK);
            c.disc(-0.24, -0.26, 0.07, WHITE);
            c.disc(0.02, -0.26, 0.07, WHITE);
            c.disc(0.28, -0.26, 0.07, WHITE);
        }
        116 => {
            c.star(0.0, -0.12, 0.86, 0.62, 7, 0.0, GOLD);
            c.poly(&[(-0.26, 0.44), (0.08, 0.4), (-0.4, 0.8)], GOLD);
            c.disc(-0.2, -0.14, 0.065, DARK);
            c.disc(0.04, -0.14, 0.065, DARK);
            c.disc(0.28, -0.14, 0.065, DARK);
        }
        117 => {
            c.rrect(0.0, -0.12, 0.74, 0.54, 0.06, [70, 200, 130]);
            c.poly(&[(0.2, 0.4), (0.52, 0.4), (0.5, 0.82)], [70, 200, 130]);
            c.rrect_ring(0.0, -0.12, 0.6, 0.4, 0.03, 0.05, WHITE);
        }
        118 => {
            c.rrect(0.0, -0.14, 0.78, 0.5, 0.3, LAVENDER);
            c.poly(&[(-0.3, 0.32), (0.02, 0.32), (-0.42, 0.76)], LAVENDER);
            c.disc(-0.3, -0.14, 0.09, DARK);
            c.disc(0.0, -0.14, 0.09, DARK);
            c.disc(0.3, -0.14, 0.09, DARK);
        }
        129 => {
            c.rrect(0.0, 0.48, 0.82, 0.10, 0.05, GOLD);
            c.rrect(-0.18, 0.68, 0.42, 0.06, 0.03, YELLOW);
        }
        130 => {
            // Sparks: a fan of small rays around a bright centre.
            c.disc(0.0, 0.0, 0.16, YELLOW);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                for (rr, sz) in [(0.46, 0.10), (0.78, 0.06)] {
                    let x = a.cos() * rr;
                    let y = a.sin() * rr;
                    c.disc(x, y, sz, if k % 2 == 0 { ORANGE } else { YELLOW });
                }
            }
        }
        // ---- Numbers (0..9 -> ids 119..128) ----
        119..=128 => {
            let d = (id - 119) as u8;
            c.digit(d, 0.0, 0.0, 1.4, WHITE);
        }
        _ => c.disc(0.0, 0.0, 0.78, SILVER),
    }
}

/// Render one sticker to an RGBA image of `size` x `size` pixels. `tint` and
/// `tint_amount` (0..1) recolour the sticker while keeping its shading.
pub fn render_sticker(id: u16, size: u32, tint: [u8; 3], tint_amount: f32) -> RgbaImage {
    let s = size.clamp(8, 2048) as usize;
    let mut canvas = Canvas::new(s);
    draw(&mut canvas, id);
    let ta = tint_amount.clamp(0.0, 1.0);
    let mut img = RgbaImage::new(s as u32, s as u32);
    let raw = img.as_mut();
    for (i, px) in canvas.px.iter().enumerate() {
        let a = px[3].clamp(0.0, 1.0);
        let mut c = [px[0], px[1], px[2]];
        if ta > 0.001 && a > 0.001 {
            let r = c[0] * 255.0;
            let g = c[1] * 255.0;
            let b = c[2] * 255.0;
            let l = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            let shade = 0.35 + 0.65 * l;
            for k in 0..3 {
                let t = (tint[k] as f32 / 255.0) * shade;
                c[k] = c[k] + (t.clamp(0.0, 1.0) - c[k]) * ta;
            }
        }
        raw[i * 4] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        raw[i * 4 + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        raw[i * 4 + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        raw[i * 4 + 3] = (a * 255.0).round() as u8;
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash_img(img: &RgbaImage) -> u64 {
        let mut h: u64 = 1469598103934665603;
        for &b in img.as_raw() {
            h ^= b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        h
    }

    #[test]
    fn at_least_120_stickers_with_categories() {
        assert_eq!(STICKERS.len(), 130);
        for (i, s) in STICKERS.iter().enumerate() {
            assert_eq!(s.id as usize, i + 1);
            assert!(CATEGORIES.contains(&s.cat), "bad category {}", s.cat);
            assert!(!s.name.is_empty());
        }
        // Each category has stickers.
        for cat in CATEGORIES {
            assert!(STICKERS.iter().any(|s| s.cat == cat), "category {cat} is empty");
        }
    }

    #[test]
    fn every_sticker_draws_unique_art_and_tint_changes_it() {
        let mut hashes = std::collections::HashSet::new();
        for s in STICKERS.iter() {
            let img = render_sticker(s.id, 72, [255, 0, 0], 0.0);
            let opaque = img.pixels().filter(|p| p[3] > 128).count();
            assert!(opaque > 40, "sticker {} ({}) is empty", s.id, s.name);
            let h = hash_img(&img);
            assert!(hashes.insert(h), "sticker {} ({}) looks the same as another sticker", s.id, s.name);
            let tinted = render_sticker(s.id, 72, [255, 0, 0], 0.8);
            assert_ne!(tinted.as_raw(), img.as_raw(), "tint did not change sticker {} ({})", s.id, s.name);
        }
    }
}
