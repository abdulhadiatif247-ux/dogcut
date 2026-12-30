//! DogCut vector icon set. Every tool, tab and action icon is drawn in code
//! with clean lines and shapes. No emoji and no image files.

use crate::theme::*;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Menu,
    Media,
    Audio,
    Text,
    Stickers,
    Effects,
    Transitions,
    Captions,
    Filters,
    Green,
    Colour,
    Background,
    Watermark,
    Silence,
    Video,
    Speed,
    Animation,
    Adjust,
    Ai,
    Tracking,
    Tts,
    Avatar,
    Trash,
    Copy,
    Scissors,
    Plus,
    Minus,
    Diamond,
    DiamondFilled,
    Undo,
    Redo,
    Open,
    Rename,
    Duplicate,
    Export,
    Cover,
    Folder,
    Star,
    Smile,
    Robot,
    Check,
    Sparkle,
    ChevronDown,
    ChevronRight,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    AlignTop,
    AlignMiddle,
    AlignBottom,
    Bold,
    Underline,
    Italic,
    Info,
    Reset,
    Fit,
    Home,
    ArrowLeft,
    ArrowRight,
    Snap,
    Palette,
    VideoPlus,
    AudioPlus,
    Eye,
    EyeOff,
    Lock,
    LockOpen,
    Volume,
    Mute,
    FitClip,
    FillClip,
    Freeze,
    Reverse,
    Crop,
    RotateLeft,
    RotateRight,
    FlipH,
    FlipV,
    Help,
    SplitAll,
    Close,
    Layout,
    Mic,
    Mixer,
    Settings,
    Marker,
    Ripple,
    Fullscreen,
}

/// Draw one vector icon centered at `c`, about `s` pixels wide and tall.
pub fn draw_icon(p: &egui::Painter, c: Pos2, icon: Icon, s: f32, color: Color32) {
    let w = (s * 0.085).clamp(1.25, 2.1);
    let st = Stroke::new(w, color);
    let _thin = Stroke::new((w * 0.8).max(1.0), color);
    let pt = |x: f32, y: f32| Pos2::new(c.x + x * s, c.y + y * s);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], st);
    };
    let poly = |pts: &[(f32, f32)]| {
        for i in 0..pts.len() {
            line(pts[i], pts[(i + 1) % pts.len()]);
        }
    };
    let fill_poly = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::convex_polygon(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    let circle =
        |x: f32, y: f32, r: f32| p.circle_stroke(pt(x, y), r * s, st);
    let disc = |x: f32, y: f32, r: f32| p.circle_filled(pt(x, y), r * s, color);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let r2 = Rect::from_min_max(pt(x0, y0), pt(x1, y1));
        rr_stroke(p, r2, r * s, st);
    };
    let fill_rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let r2 = Rect::from_min_max(pt(x0, y0), pt(x1, y1));
        rr_fill(p, r2, r * s, color);
    };
    match icon {
        Icon::Menu => {
            line((-0.34, -0.22), (0.34, -0.22));
            line((-0.34, 0.0), (0.34, 0.0));
            line((-0.34, 0.22), (0.34, 0.22));
        }
        Icon::Media => {
            rect(-0.38, -0.28, 0.38, 0.28, 0.09);
            fill_poly(&[(-0.10, -0.14), (0.18, 0.0), (-0.10, 0.14)]);
        }
        Icon::Audio => {
            disc(-0.20, 0.24, 0.11);
            line((-0.09, 0.24), (-0.09, -0.28));
            line((-0.09, -0.28), (0.26, -0.20));
            line((0.26, -0.20), (0.26, 0.16));
            disc(0.16, 0.16, 0.09);
        }
        Icon::Eye => {
            let almond = [(-0.36, 0.0), (-0.20, -0.17), (0.0, -0.23), (0.20, -0.17), (0.36, 0.0), (0.20, 0.17), (0.0, 0.23), (-0.20, 0.17)];
            for i in 0..almond.len() {
                line(almond[i], almond[(i + 1) % almond.len()]);
            }
            circle(0.0, 0.0, 0.10);
            disc(0.0, 0.0, 0.04);
        }
        Icon::EyeOff => {
            let almond = [(-0.36, 0.0), (-0.20, -0.17), (0.0, -0.23), (0.20, -0.17), (0.36, 0.0), (0.20, 0.17), (0.0, 0.23), (-0.20, 0.17)];
            for i in 0..almond.len() {
                line(almond[i], almond[(i + 1) % almond.len()]);
            }
            circle(0.0, 0.0, 0.10);
            line((-0.34, 0.34), (0.34, -0.34));
        }
        Icon::Lock => {
            rect(-0.26, -0.04, 0.26, 0.32, 0.06);
            poly(&[(-0.14, -0.04), (-0.14, -0.22), (-0.08, -0.30), (0.08, -0.30), (0.14, -0.22), (0.14, -0.04)]);
            line((0.0, 0.10), (0.0, 0.20));
        }
        Icon::LockOpen => {
            rect(-0.26, -0.04, 0.26, 0.32, 0.06);
            poly(&[(-0.14, -0.04), (-0.14, -0.22), (-0.08, -0.30), (0.08, -0.30), (0.14, -0.22)]);
            line((0.0, 0.10), (0.0, 0.20));
        }
        Icon::Volume => {
            poly(&[(-0.34, -0.12), (-0.18, -0.12), (0.0, -0.28), (0.0, 0.28), (-0.18, 0.12), (-0.34, 0.12)]);
            line((0.12, -0.14), (0.12, 0.14));
            poly(&[(0.22, -0.24), (0.30, -0.10), (0.30, 0.10), (0.22, 0.24)]);
        }
        Icon::Mute => {
            poly(&[(-0.34, -0.12), (-0.18, -0.12), (0.0, -0.28), (0.0, 0.28), (-0.18, 0.12), (-0.34, 0.12)]);
            line((0.14, -0.14), (0.32, 0.14));
            line((0.32, -0.14), (0.14, 0.14));
        }
        Icon::FitClip => {
            rect(-0.36, -0.28, 0.36, 0.28, 0.07);
            fill_rect(-0.28, -0.12, 0.28, 0.12, 0.02);
        }
        Icon::FillClip => {
            rect(-0.36, -0.28, 0.36, 0.28, 0.07);
            fill_rect(-0.27, -0.19, 0.27, 0.19, 0.02);
        }
        Icon::Freeze => {
            line((-0.32, 0.0), (0.32, 0.0));
            line((-0.16, -0.28), (0.16, 0.28));
            line((-0.16, 0.28), (0.16, -0.28));
            for (x, y) in [(0.32f32, 0.0f32), (-0.16, -0.28), (-0.16, 0.28)] {
                line((x, y), (x + 0.10, y + 0.06));
                line((x, y), (x + 0.06, y + 0.10));
            }
        }
        Icon::Crop => {
            poly(&[(-0.28, -0.34), (-0.28, 0.20), (0.26, 0.20)]);
            poly(&[(-0.34, -0.20), (0.20, -0.20), (0.20, 0.34)]);
        }
        Icon::RotateLeft | Icon::RotateRight => {
            let dir = if matches!(icon, Icon::RotateRight) { 1.0 } else { -1.0 };
            let mut prev = (0.30 * dir, 0.0f32);
            for i in 1..=16 {
                let a = (i as f32 / 16.0) * std::f32::consts::TAU * 0.78;
                let cur = (0.30 * a.cos() * dir, 0.30 * a.sin());
                line(prev, cur);
                prev = cur;
            }
            line(prev, (prev.0 - 0.13, prev.1 + 0.05));
            line(prev, (prev.0 - 0.03, prev.1 - 0.14));
        }
        Icon::FlipH => {
            line((0.0, -0.30), (0.0, 0.30));
            poly(&[(-0.34, -0.18), (-0.10, -0.18), (-0.22, 0.14)]);
            poly(&[(0.34, 0.18), (0.10, 0.18), (0.22, -0.14)]);
        }
        Icon::FlipV => {
            line((-0.30, 0.0), (0.30, 0.0));
            poly(&[(-0.18, -0.34), (-0.18, -0.10), (0.14, -0.22)]);
            poly(&[(0.18, 0.34), (0.18, 0.10), (-0.14, 0.22)]);
        }
        Icon::Help => {
            let mut prev = (-0.20, -0.18f32);
            for i in 0..=10 {
                let a = 3.4 + (i as f32 / 10.0) * 3.1;
                let cur = (0.13 * a.cos(), -0.18 + 0.14 * a.sin());
                line(prev, cur);
                prev = cur;
            }
            line(prev, (0.0, 0.05));
            line((0.0, 0.05), (0.0, 0.13));
            p.circle_filled(pt(0.0, 0.28), (s * 0.045).max(1.2), color);
        }
        Icon::SplitAll => {
            // Two stacked clips split by one dashed cut line.
            rect(-0.34, -0.30, 0.34, -0.06, 0.03);
            rect(-0.34, 0.08, 0.34, 0.30, 0.03);
            line((0.0, -0.36), (0.0, -0.26));
            line((0.0, -0.10), (0.0, 0.10));
            line((0.0, 0.26), (0.0, 0.36));
        }
        Icon::Close => {
            line((-0.24, -0.24), (0.24, 0.24));
            line((0.24, -0.24), (-0.24, 0.24));
        }
        Icon::Layout => {
            line((-0.30, -0.28), (0.30, -0.28));
            line((0.30, -0.28), (0.30, 0.28));
            line((0.30, 0.28), (-0.30, 0.28));
            line((-0.30, 0.28), (-0.30, -0.28));
            line((0.0, -0.28), (0.0, 0.28));
        }
        Icon::Mic => {
            line((-0.11, -0.08), (-0.11, -0.22));
            line((-0.11, -0.22), (0.0, -0.32));
            line((0.0, -0.32), (0.11, -0.22));
            line((0.11, -0.22), (0.11, -0.08));
            line((-0.11, 0.02), (-0.11, -0.08));
            line((0.11, 0.02), (0.11, -0.08));
            line((-0.11, 0.02), (0.0, 0.12));
            line((0.0, 0.12), (0.11, 0.02));
            line((-0.22, 0.0), (-0.22, 0.10));
            line((0.22, 0.0), (0.22, 0.10));
            line((-0.22, 0.10), (-0.10, 0.24));
            line((0.22, 0.10), (0.10, 0.24));
            line((-0.10, 0.24), (0.10, 0.24));
            line((0.0, 0.24), (0.0, 0.34));
        }
        Icon::Mixer => {
            for i in 0..3 {
                let x = -0.24 + i as f32 * 0.24;
                line((x, -0.28), (x, 0.28));
                let y = [-0.10, 0.12, -0.02][i];
                line((x - 0.07, y), (x + 0.07, y));
            }
        }
        Icon::Settings => {
            let mut prev = (0.0f32, 0.0f32);
            for i in 0..=16 {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                let r = if i % 2 == 0 { 0.32 } else { 0.23 };
                let p = (a.cos() * r, a.sin() * r);
                if i > 0 {
                    line(prev, p);
                }
                prev = p;
            }
            let mut prev = (0.12f32, 0.0f32);
            for i in 1..=10 {
                let a = i as f32 / 10.0 * std::f32::consts::TAU;
                let p = (a.cos() * 0.12, a.sin() * 0.12);
                line(prev, p);
                prev = p;
            }
        }
        Icon::Marker => {
            line((-0.16, -0.30), (-0.16, 0.30));
            line((-0.16, -0.28), (0.26, -0.28));
            line((0.26, -0.28), (0.12, -0.10));
            line((0.12, -0.10), (0.26, 0.08));
            line((0.26, 0.08), (-0.16, 0.08));
        }
        Icon::Ripple => {
            line((-0.28, -0.20), (-0.04, -0.20));
            line((-0.04, -0.20), (0.10, -0.06));
            line((0.10, -0.06), (-0.04, 0.08));
            line((-0.04, 0.08), (-0.28, 0.08));
            line((0.00, 0.26), (0.28, 0.26));
            line((0.16, 0.14), (0.28, 0.26));
            line((0.16, 0.38), (0.28, 0.26));
        }
        Icon::Reverse => {
            let mut prev = (0.30f32, 0.02f32);
            for i in 1..=18 {
                let a = 0.6 + (i as f32 / 18.0) * std::f32::consts::TAU * 0.78;
                let cur = (0.30 * a.cos(), 0.30 * a.sin());
                line(prev, cur);
                prev = cur;
            }
            line(prev, (prev.0 - 0.15, prev.1 - 0.02));
            line(prev, (prev.0 + 0.02, prev.1 - 0.15));
        }
        Icon::Text => {
            line((-0.30, -0.26), (0.30, -0.26));
            line((0.0, -0.26), (0.0, 0.30));
            line((-0.14, 0.30), (0.14, 0.30));
        }
        Icon::Stickers => {
            circle(0.0, 0.0, 0.34);
            disc(-0.13, -0.09, 0.055);
            disc(0.13, -0.09, 0.055);
            line((-0.14, 0.13), (0.0, 0.20));
            line((0.0, 0.20), (0.14, 0.13));
            // Peeling corner.
            line((0.18, -0.28), (0.36, -0.10));
        }
        Icon::Effects => {
            // Four-point sparkle.
            let sparkle = |sx: f32, sy: f32, r: f32| {
                line((sx - r, sy), (sx + r, sy));
                line((sx, sy - r), (sx, sy + r));
                line((sx - r * 0.6, sy), (sx, sy - r * 0.6));
                line((sx + r * 0.6, sy), (sx, sy - r * 0.6));
                line((sx - r * 0.6, sy), (sx, sy + r * 0.6));
                line((sx + r * 0.6, sy), (sx, sy + r * 0.6));
            };
            sparkle(-0.12, -0.12, 0.24);
            line((0.22, 0.14), (0.34, 0.14));
            line((0.28, 0.08), (0.28, 0.20));
        }
        Icon::Transitions => {
            fill_poly(&[(-0.38, -0.28), (-0.10, 0.0), (-0.38, 0.28)]);
            rect(0.02, -0.28, 0.38, 0.28, 0.05);
            line((-0.28, 0.0), (-0.10, 0.0));
            line((-0.02, 0.0), (0.14, 0.0));
        }
        Icon::Captions => {
            rect(-0.40, -0.28, 0.40, 0.28, 0.10);
            line((-0.24, -0.04), (-0.06, -0.04));
            line((0.02, -0.04), (0.24, -0.04));
            line((-0.24, 0.10), (0.08, 0.10));
            line((0.16, 0.10), (0.24, 0.10));
        }
        Icon::Filters => {
            circle(-0.16, -0.10, 0.22);
            circle(0.16, -0.10, 0.22);
            circle(0.0, 0.14, 0.22);
        }
        Icon::Green => {
            rect(-0.38, -0.28, 0.38, 0.28, 0.07);
            rect(-0.24, -0.15, 0.06, 0.06, 0.04);
            fill_rect(0.14, -0.15, 0.24, 0.18, 0.02);
        }
        Icon::Colour => {
            circle(-0.04, 0.0, 0.32);
            rect(-0.38, -0.28, 0.38, 0.28, 0.07);
            disc(-0.20, -0.12, 0.08);
            disc(0.20, -0.12, 0.08);
            disc(0.0, 0.16, 0.08);
            line((0.04, -0.02), (0.30, -0.22));
            circle(0.30, -0.22, 0.07);
        }
        Icon::Background => {
            circle(0.0, -0.12, 0.16);
            line((-0.32, 0.30), (-0.12, -0.02));
            line((0.32, 0.30), (0.12, -0.02));
            line((-0.38, -0.30), (0.38, 0.34));
        }
        Icon::Watermark => {
            rect(-0.38, -0.26, 0.38, 0.24, 0.07);
            line((-0.20, 0.0), (0.10, 0.0));
            line((0.22, -0.30), (0.36, -0.16));
            line((0.36, -0.30), (0.22, -0.16));
        }
        Icon::Silence => {
            for (i, hh) in [0.14f32, 0.30, 0.18, 0.34, 0.14].iter().enumerate() {
                let x = -0.32 + i as f32 * 0.13;
                line((x, -hh), (x, *hh));
            }
            line((0.22, -0.28), (0.40, 0.28));
        }
        Icon::Video => {
            rect(-0.38, -0.26, 0.18, 0.26, 0.09);
            fill_poly(&[(0.20, -0.06), (0.42, -0.22), (0.42, 0.22), (0.20, 0.06)]);
        }
        Icon::Speed => {
            circle(0.0, 0.06, 0.32);
            line((0.0, 0.06), (0.18, -0.16));
            disc(0.0, 0.06, 0.06);
            line((-0.36, -0.16), (-0.24, -0.24));
            line((0.36, -0.16), (0.24, -0.24));
        }
        Icon::Animation => {
            fill_poly(&[(-0.34, -0.30), (0.36, 0.0), (-0.34, 0.30)]);
            line((0.32, -0.34), (0.42, -0.24));
            line((0.42, -0.34), (0.32, -0.24));
        }
        Icon::Adjust => {
            line((-0.34, -0.22), (0.34, -0.22));
            disc(-0.10, -0.22, 0.10);
            line((-0.34, 0.02), (0.34, 0.02));
            disc(0.16, 0.02, 0.10);
            line((-0.34, 0.26), (0.34, 0.26));
            disc(-0.02, 0.26, 0.10);
        }
        Icon::Ai => {
            circle(0.0, -0.06, 0.28);
            line((-0.16, -0.14), (-0.06, -0.14));
            line((0.06, -0.14), (0.16, -0.14));
            line((-0.12, 0.10), (0.12, 0.10));
            line((0.0, -0.34), (0.0, -0.44));
            disc(0.0, -0.46, 0.05);
            line((-0.30, 0.34), (0.30, 0.34));
        }
        Icon::Tracking => {
            circle(0.0, 0.0, 0.22);
            disc(0.0, 0.0, 0.06);
            line((-0.44, 0.0), (-0.26, 0.0));
            line((0.26, 0.0), (0.44, 0.0));
            line((0.0, -0.44), (0.0, -0.26));
            line((0.0, 0.26), (0.0, 0.44));
        }
        Icon::Tts => {
            // Speech bubble with sound waves.
            rect(-0.42, -0.30, 0.18, 0.18, 0.10);
            line((-0.24, 0.18), (-0.30, 0.36));
            line((-0.30, 0.36), (-0.08, 0.18));
            line((0.30, -0.16), (0.36, -0.04));
            line((0.36, -0.04), (0.30, 0.08));
            line((0.42, -0.24), (0.46, -0.04));
            line((0.46, -0.04), (0.42, 0.16));
        }
        Icon::Avatar => {
            circle(0.0, -0.12, 0.20);
            line((-0.32, 0.34), (-0.22, 0.12));
            line((-0.22, 0.12), (0.0, 0.04));
            line((0.0, 0.04), (0.22, 0.12));
            line((0.22, 0.12), (0.32, 0.34));
        }
        Icon::Trash => {
            line((-0.30, -0.24), (0.30, -0.24));
            line((-0.10, -0.24), (-0.06, -0.34));
            line((-0.06, -0.34), (0.06, -0.34));
            line((0.06, -0.34), (0.10, -0.24));
            line((-0.22, -0.24), (-0.18, 0.34));
            line((-0.18, 0.34), (0.18, 0.34));
            line((0.18, 0.34), (0.22, -0.24));
            line((-0.07, -0.12), (-0.07, 0.22));
            line((0.07, -0.12), (0.07, 0.22));
        }
        Icon::Copy | Icon::Duplicate => {
            rect(-0.30, -0.34, 0.18, 0.16, 0.06);
            rect(-0.14, -0.14, 0.34, 0.34, 0.06);
        }
        Icon::Scissors => {
            circle(-0.26, 0.24, 0.12);
            circle(-0.26, -0.24, 0.12);
            line((-0.16, 0.18), (0.36, -0.20));
            line((-0.16, -0.18), (0.36, 0.20));
            disc(0.04, 0.0, 0.05);
        }
        Icon::Plus => {
            line((-0.30, 0.0), (0.30, 0.0));
            line((0.0, -0.30), (0.0, 0.30));
        }
        Icon::Minus => {
            line((-0.30, 0.0), (0.30, 0.0));
        }
        Icon::Diamond => {
            poly(&[(0.0, -0.32), (0.30, 0.0), (0.0, 0.32), (-0.30, 0.0)]);
        }
        Icon::DiamondFilled => {
            fill_poly(&[(0.0, -0.30), (0.28, 0.0), (0.0, 0.30), (-0.28, 0.0)]);
            line((0.0, -0.30), (0.0, 0.30));
        }
        Icon::Undo => {
            line((-0.26, -0.10), (-0.40, -0.24));
            line((-0.26, -0.10), (-0.12, -0.24));
            line((-0.26, -0.10), (0.10, -0.10));
            line((0.10, -0.10), (0.32, 0.02));
            line((0.32, 0.02), (0.30, 0.26));
            line((0.30, 0.26), (0.10, 0.34));
            line((0.10, 0.34), (-0.20, 0.34));
        }
        Icon::Redo => {
            line((0.26, -0.10), (0.40, -0.24));
            line((0.26, -0.10), (0.12, -0.24));
            line((0.26, -0.10), (-0.10, -0.10));
            line((-0.10, -0.10), (-0.32, 0.02));
            line((-0.32, 0.02), (-0.30, 0.26));
            line((-0.30, 0.26), (-0.10, 0.34));
            line((-0.10, 0.34), (0.20, 0.34));
        }
        Icon::Sparkle => {
            fill_poly(&[(0.0, -0.36), (0.10, -0.10), (0.36, 0.0), (0.10, 0.10), (0.0, 0.36), (-0.10, 0.10), (-0.36, 0.0), (-0.10, -0.10)]);
        }
        Icon::Open => {
            rect(-0.38, -0.20, 0.38, 0.30, 0.06);
            line((-0.38, -0.20), (-0.24, -0.34));
            line((-0.24, -0.34), (0.04, -0.34));
            line((0.04, -0.34), (0.12, -0.20));
        }
        Icon::Rename => {
            line((-0.36, -0.24), (0.04, -0.24));
            line((0.12, -0.24), (0.36, -0.24));
            line((0.04, -0.24), (0.04, -0.08));
            line((0.12, -0.24), (0.12, -0.08));
            poly(&[(-0.28, 0.34), (-0.22, 0.10), (0.26, 0.10), (0.32, 0.34)]);
        }
        Icon::Export => {
            line((0.0, -0.10), (0.0, 0.36));
            line((-0.18, -0.14), (0.0, -0.34));
            line((0.0, -0.34), (0.18, -0.14));
            line((0.0, 0.36), (-0.34, 0.36));
        }
        Icon::Cover => {
            rect(-0.36, -0.28, 0.36, 0.28, 0.07);
            line((-0.28, -0.10), (-0.12, 0.06));
            line((-0.12, 0.06), (-0.02, -0.04));
            line((-0.02, -0.04), (0.24, 0.16));
            disc(0.18, -0.12, 0.07);
        }
        Icon::Folder => {
            poly(&[
                (-0.38, -0.26),
                (-0.10, -0.26),
                (-0.02, -0.16),
                (0.38, -0.16),
                (0.38, 0.28),
                (-0.38, 0.28),
            ]);
        }
        Icon::Star => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 0.36 } else { 0.15 };
                pts.push((a.cos() * r, a.sin() * r));
            }
            poly(&pts);
        }
        Icon::Smile => {
            circle(0.0, 0.0, 0.34);
            disc(-0.12, -0.10, 0.055);
            disc(0.12, -0.10, 0.055);
            line((-0.16, 0.10), (-0.06, 0.20));
            line((-0.06, 0.20), (0.06, 0.20));
            line((0.06, 0.20), (0.16, 0.10));
        }
        Icon::Robot => {
            rect(-0.28, -0.14, 0.28, 0.26, 0.08);
            line((0.0, -0.14), (0.0, -0.32));
            disc(0.0, -0.36, 0.05);
            disc(-0.12, 0.04, 0.05);
            disc(0.12, 0.04, 0.05);
            line((-0.10, 0.18), (0.10, 0.18));
            line((-0.34, 0.02), (-0.28, 0.02));
            line((0.28, 0.02), (0.34, 0.02));
        }
        Icon::Check => {
            line((-0.30, 0.02), (-0.08, 0.24));
            line((-0.08, 0.24), (0.30, -0.22));
        }
        Icon::ChevronDown => {
            line((-0.26, -0.12), (0.0, 0.16));
            line((0.0, 0.16), (0.26, -0.12));
        }
        Icon::ChevronRight => {
            line((-0.12, -0.26), (0.16, 0.0));
            line((0.16, 0.0), (-0.12, 0.26));
        }
        Icon::ArrowLeft => {
            line((0.30, 0.0), (-0.30, 0.0));
            line((-0.30, 0.0), (-0.10, -0.20));
            line((-0.30, 0.0), (-0.10, 0.20));
        }
        Icon::ArrowRight => {
            line((-0.30, 0.0), (0.30, 0.0));
            line((0.30, 0.0), (0.10, -0.20));
            line((0.30, 0.0), (0.10, 0.20));
        }
        Icon::AlignLeft => {
            line((-0.32, -0.24), (0.32, -0.24));
            line((-0.32, -0.08), (0.10, -0.08));
            line((-0.32, 0.08), (0.32, 0.08));
            line((-0.32, 0.24), (0.06, 0.24));
        }
        Icon::AlignCenter => {
            line((-0.32, -0.24), (0.32, -0.24));
            line((-0.14, -0.08), (0.14, -0.08));
            line((-0.32, 0.08), (0.32, 0.08));
            line((-0.10, 0.24), (0.10, 0.24));
        }
        Icon::AlignRight => {
            line((-0.32, -0.24), (0.32, -0.24));
            line((-0.10, -0.08), (0.32, -0.08));
            line((-0.32, 0.08), (0.32, 0.08));
            line((-0.06, 0.24), (0.32, 0.24));
        }
        Icon::AlignJustify => {
            line((-0.32, -0.24), (0.32, -0.24));
            line((-0.32, -0.08), (0.32, -0.08));
            line((-0.32, 0.08), (0.32, 0.08));
            line((-0.32, 0.24), (0.32, 0.24));
        }
        Icon::AlignTop => {
            line((-0.30, -0.28), (0.30, -0.28));
            fill_rect(-0.20, -0.16, 0.20, 0.10, 0.03);
            line((-0.30, 0.26), (0.30, 0.26));
        }
        Icon::AlignMiddle => {
            line((-0.30, -0.28), (0.30, -0.28));
            fill_rect(-0.20, -0.08, 0.20, 0.08, 0.03);
            line((-0.30, 0.28), (0.30, 0.28));
            line((-0.30, 0.0), (-0.30, 0.0));
        }
        Icon::AlignBottom => {
            line((-0.30, 0.28), (0.30, 0.28));
            fill_rect(-0.20, -0.10, 0.20, 0.16, 0.03);
            line((-0.30, -0.26), (0.30, -0.26));
        }
        Icon::Bold => {
            line((-0.20, -0.28), (-0.20, 0.28));
            line((-0.20, -0.28), (0.06, -0.28));
            line((0.06, -0.28), (0.18, -0.22));
            line((0.18, -0.22), (0.18, -0.10));
            line((0.18, -0.10), (0.06, -0.02));
            line((0.06, -0.02), (-0.20, -0.02));
            line((0.06, -0.02), (0.22, 0.06));
            line((0.22, 0.06), (0.22, 0.20));
            line((0.22, 0.20), (0.08, 0.28));
            line((0.08, 0.28), (-0.20, 0.28));
        }
        Icon::Underline => {
            line((-0.24, -0.30), (-0.24, 0.02));
            line((-0.24, 0.02), (-0.12, 0.20));
            line((-0.12, 0.20), (0.12, 0.20));
            line((0.12, 0.20), (0.24, 0.02));
            line((0.24, 0.02), (0.24, -0.30));
            line((-0.30, 0.34), (0.30, 0.34));
        }
        Icon::Italic => {
            line((0.04, -0.30), (-0.12, 0.30));
            line((-0.16, -0.30), (0.24, -0.30));
            line((-0.24, 0.30), (0.16, 0.30));
        }
        Icon::Info => {
            circle(0.0, 0.0, 0.34);
            disc(0.0, -0.16, 0.05);
            line((0.0, -0.02), (0.0, 0.20));
        }
        Icon::Reset => {
            line((0.26, -0.26), (0.0, -0.32));
            line((0.0, -0.32), (-0.26, -0.16));
            line((-0.26, -0.16), (-0.32, 0.14));
            line((-0.32, 0.14), (-0.12, 0.30));
            line((-0.12, 0.30), (0.16, 0.28));
            line((0.16, 0.28), (0.34, 0.10));
            line((0.34, 0.10), (0.34, -0.06));
            line((0.34, -0.06), (0.18, -0.06));
            line((0.34, -0.06), (0.34, -0.24));
        }
        Icon::Fullscreen => {
            // Four corner brackets around an empty screen.
            poly(&[(-0.34, -0.18), (-0.34, -0.34), (-0.18, -0.34)]);
            poly(&[(0.18, -0.34), (0.34, -0.34), (0.34, -0.18)]);
            poly(&[(0.34, 0.18), (0.34, 0.34), (0.18, 0.34)]);
            poly(&[(-0.18, 0.34), (-0.34, 0.34), (-0.34, 0.18)]);
            line((-0.12, 0.0), (0.12, 0.0));
            line((0.0, -0.12), (0.0, 0.12));
        }
        Icon::Fit => {
            poly(&[(-0.32, -0.16), (-0.32, -0.32), (-0.16, -0.32)]);
            poly(&[(0.16, -0.32), (0.32, -0.32), (0.32, -0.16)]);
            poly(&[(0.32, 0.16), (0.32, 0.32), (0.16, 0.32)]);
            poly(&[(-0.16, 0.32), (-0.32, 0.32), (-0.32, 0.16)]);
        }
        Icon::Home => {
            poly(&[(-0.36, 0.0), (0.0, -0.32), (0.36, 0.0)]);
            line((-0.26, -0.06), (-0.26, 0.30));
            line((-0.26, 0.30), (0.26, 0.30));
            line((0.26, 0.30), (0.26, -0.06));
            line((-0.06, 0.30), (-0.06, 0.10));
            line((-0.06, 0.10), (0.06, 0.10));
            line((0.06, 0.10), (0.06, 0.30));
        }
        Icon::Snap => {
            // Magnet: a soft U shape with two poles.
            line((-0.26, -0.28), (-0.26, 0.06));
            line((0.26, -0.28), (0.26, 0.06));
            line((-0.26, 0.06), (-0.20, 0.22));
            line((-0.20, 0.22), (-0.08, 0.32));
            line((-0.08, 0.32), (0.08, 0.32));
            line((0.08, 0.32), (0.20, 0.22));
            line((0.20, 0.22), (0.26, 0.06));
            line((-0.26, -0.14), (-0.12, -0.14));
            line((0.12, -0.14), (0.26, -0.14));
        }
        Icon::Palette => {
            // Painter palette with four dots.
            circle(0.0, 0.0, 0.34);
            disc(-0.16, -0.10, 0.062);
            disc(0.02, -0.20, 0.062);
            disc(0.18, -0.06, 0.062);
            disc(0.08, 0.16, 0.062);
            p.circle_filled(pt(-0.20, 0.14), 0.09 * s, bg_dot(color));
        }
        Icon::VideoPlus => {
            rect(-0.40, -0.22, 0.10, 0.28, 0.08);
            fill_poly(&[(0.12, 0.03), (0.34, -0.10), (0.34, 0.22), (0.12, 0.10)]);
            line((0.26, -0.28), (0.26, -0.10));
            line((0.18, -0.19), (0.34, -0.19));
        }
        Icon::AudioPlus => {
            disc(-0.24, 0.22, 0.11);
            line((-0.13, 0.22), (-0.13, -0.24));
            line((-0.13, -0.24), (0.10, -0.18));
            line((0.10, -0.18), (0.10, -0.02));
            line((0.18, -0.28), (0.34, -0.28));
            line((0.26, -0.36), (0.26, -0.20));
        }
    }
}

/// Dot colour for detail icons: a soft hole in the palette icon.
fn bg_dot(_c: Color32) -> Color32 {
    panel()
}

/// Small square icon button with a tooltip. Active buttons show a light fill.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: Vec2, active: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(rect);
    let fill = if resp.is_pointer_button_down_on() {
        shade(205, 205, 205)
    } else if active {
        shade(232, 232, 232)
    } else if resp.hovered() {
        hover()
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        rr_fill(&p, rect, 5.0, fill);
    }
    let col = if active { on_primary() } else if resp.hovered() { bright() } else { text_2() };
    draw_icon(&p, rect.center(), icon, size.x.min(size.y) * 0.62, col);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tip)
    }
}

/// Compact vertical tab: icon above a small label, like the CapCut tab strip.
pub fn icon_tab(ui: &mut Ui, icon: Icon, label: &str, active: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let p = ui.painter_at(rect);
    if resp.hovered() && !active {
        rr_fill(&p, rect, 5.0, shade(30, 30, 31));
    }
    if active {
        let bar = Rect::from_min_size(Pos2::new(rect.left() + width * 0.22, rect.bottom() - 2.0), Vec2::new(width * 0.56, 2.0));
        rr_fill(&p, bar, 1.0, text());
    }
    let col = if active { bright() } else if resp.hovered() { text() } else { text_2() };
    draw_icon(&p, Pos2::new(rect.center().x, rect.top() + 15.0), icon, 17.0, col);
    let mut fs = 9.5f32;
    let mut gal = p.layout_no_wrap(label.to_owned(), FontId::new(fs, egui::FontFamily::Proportional), col);
    if gal.size().x > width - 2.0 {
        fs = (fs * (width - 2.0) / gal.size().x).max(6.0);
        gal = p.layout_no_wrap(label.to_owned(), FontId::new(fs, egui::FontFamily::Proportional), col);
    }
    p.galley(
        Pos2::new(rect.center().x - gal.size().x / 2.0, rect.bottom() - 7.0 - gal.size().y / 2.0),
        gal,
        col,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(label)
}

/// A menu row with an icon and label, used by the main menu and the project
/// card right-click menu.
pub fn icon_menu_row(ui: &mut Ui, icon: Icon, label: &str, hint: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter_at(rect);
    if resp.hovered() {
        rr_fill(&p, rect, 5.0, hover());
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let col = if resp.hovered() { bright() } else { text() };
    draw_icon(&p, Pos2::new(rect.left() + 16.0, rect.center().y), icon, 15.0, col);
    p.text(
        rect.left_center() + Vec2::new(32.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(12.5, egui::FontFamily::Proportional),
        col,
    );
    if !hint.is_empty() {
        p.text(
            rect.right_center() + Vec2::new(-10.0, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::new(10.5, egui::FontFamily::Proportional),
            text_3(),
        );
    }
    resp.clicked()
}

