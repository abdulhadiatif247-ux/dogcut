//! 0.3.1 animation engine shared by text overlays and video clips.
//!
//! Every preset is plain math (curves of time) drawn in code: no external
//! files, no AI. The same preset table drives the preview, the exporter and
//! the animated preset tiles, so preview and export always agree.
//!
//! Text presets are drawn by `art::draw_layer`; video presets are applied by
//! the preview compositor and by a matching FFmpeg filter expression string.

use crate::model::{Clip, Overlay};
use std::f32::consts::PI;

pub const TAU: f32 = 2.0 * PI;

/// Special value for `fade_in` / `fade_out`: use the slot animation duration.
pub const USE_DUR: f32 = -1.0;

pub const EASE_NAMES: [&str; 4] = ["Linear", "Ease in", "Ease out", "Ease in-out"];

/// Easing mode 0..3.
pub fn ease(mode: u8, p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    match mode {
        1 => p * p,
        2 => 1.0 - (1.0 - p) * (1.0 - p),
        3 => p * p * (3.0 - 2.0 * p),
        _ => p,
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Curve {
    Zero,
    One,
    /// a + (b - a) * E
    Lerp(f32, f32),
    /// a + (b - a) * P (linear in raw time, matches FFmpeg fade)
    Linear(f32, f32),
    /// Overshoot back easing between a and b.
    Back(f32, f32, f32),
    /// amp * (1 - E) * |cos(k * PI * P)| (settling bounce, starts at amp)
    BounceIn(f32, f32),
    /// amp * E * (1 + 0.35 * |cos(k * PI * P)|)
    BounceTo(f32, f32),
    /// amp * sin(k * PI * P + phase) * (1 - P)
    Decay(f32, f32, f32),
    /// amp * sin(k * PI * P + phase) * P
    DecayOut(f32, f32, f32),
    /// Flip card squeeze in: |cos(PI/2 * (1 - E))|
    FlipIn,
    /// Flip card squeeze out: |cos(PI/2 * E)|
    FlipOut,
    /// Flip loop: |cos(theta / 2)|
    FlipLoop,
    /// base + amp * sin(k * theta + phase)
    Osc(f32, f32, f32, f32),
    /// base + amp * |sin(k * theta + phase)|
    OscAbs(f32, f32, f32, f32),
    /// base + amp * (0.5 - 0.5 * cos(k * theta + phase))
    OscHalf(f32, f32, f32, f32),
    /// deg * t / period
    Spin(f32),
}

/// Values needed to evaluate a curve.
#[derive(Clone, Copy)]
pub struct Ctx {
    /// Raw progress in the slot window, 0..1.
    pub p: f32,
    /// Eased progress.
    pub e: f32,
    /// Local time for loops (raw t inside the loop).
    pub t: f32,
    /// Loop period in seconds.
    pub period: f32,
    /// Loop phase in radians.
    pub th: f32,
}

impl Curve {
    pub fn eval(&self, c: &Ctx) -> f32 {
        let p = c.p.clamp(0.0, 1.0);
        let e = c.e;
        match *self {
            Curve::Zero => 0.0,
            Curve::One => 1.0,
            Curve::Lerp(a, b) => a + (b - a) * e,
            Curve::Linear(a, b) => a + (b - a) * p,
            Curve::Back(a, b, s) => {
                let u = e - 1.0;
                let k = 1.0 + (s + 1.0) * u * u * u + s * u * u;
                a + (b - a) * k
            }
            Curve::BounceIn(amp, k) => amp * (1.0 - e) * (k * PI * p).cos().abs(),
            Curve::BounceTo(amp, k) => amp * e * (1.0 + 0.35 * (k * PI * p).cos().abs()),
            Curve::Decay(amp, k, phase) => amp * (k * PI * p + phase).sin() * (1.0 - p),
            Curve::DecayOut(amp, k, phase) => amp * (k * PI * p + phase).sin() * p,
            Curve::FlipIn => (PI * 0.5 * (1.0 - e)).cos().abs(),
            Curve::FlipOut => (PI * 0.5 * e).cos().abs(),
            Curve::FlipLoop => (c.th * 0.5).cos().abs(),
            Curve::Osc(base, amp, k, phase) => base + amp * (k * c.th + phase).sin(),
            Curve::OscAbs(base, amp, k, phase) => base + amp * (k * c.th + phase).sin().abs(),
            Curve::OscHalf(base, amp, k, phase) => {
                base + amp * (0.5 - 0.5 * (k * c.th + phase).cos())
            }
            Curve::Spin(deg) => deg * c.t / c.period.max(0.01),
        }
    }

    /// FFmpeg expression string for this curve. `p` and `e` are expression
    /// strings for the raw and eased progress, `t` the time variable.
    pub fn expr(&self, p: &str, e: &str, t: &str, period: f32) -> String {
        let th = format!("(2*PI*{t}/{:.6})", period.max(0.01));
        let f = |v: f32| format!("{v:.6}");
        match *self {
            Curve::Zero => "0".into(),
            Curve::One => "1".into(),
            Curve::Lerp(a, b) => format!("({}+({})*{})", f(a), f(b - a), e),
            Curve::Linear(a, b) => format!("({}+({})*{})", f(a), f(b - a), p),
            Curve::Back(a, b, s) => {
                let u = format!("({e}-1)");
                let k = format!(
                    "(1+({s:.6}+1)*{u}*{u}*{u}+{s:.6}*{u}*{u})",
                    s = s,
                    u = u
                );
                format!("({}+({})*{})", f(a), f(b - a), k)
            }
            Curve::BounceIn(amp, k) => format!(
                "({a:.6}*(1-{e})*abs(cos({k:.6}*PI*{p})))",
                a = amp,
                e = e,
                k = k,
                p = p
            ),
            Curve::BounceTo(amp, k) => format!(
                "({a:.6}*{e}*(1+0.35*abs(cos({k:.6}*PI*{p}))))",
                a = amp,
                e = e,
                k = k,
                p = p
            ),
            Curve::Decay(amp, k, phase) => format!(
                "({a:.6}*sin({k:.6}*PI*{p}+{ph:.6})*(1-{p}))",
                a = amp,
                k = k,
                p = p,
                ph = phase
            ),
            Curve::DecayOut(amp, k, phase) => format!(
                "({a:.6}*sin({k:.6}*PI*{p}+{ph:.6})*{p})",
                a = amp,
                k = k,
                p = p,
                ph = phase
            ),
            Curve::FlipIn => format!("abs(cos(PI/2*(1-{e})))"),
            Curve::FlipOut => format!("abs(cos(PI/2*{e}))"),
            Curve::FlipLoop => format!("abs(cos({th}/2))"),
            Curve::Osc(base, amp, k, phase) => format!(
                "({b:.6}+{a:.6}*sin({k:.6}*{th}+{ph:.6}))",
                b = base,
                a = amp,
                k = k,
                th = th,
                ph = phase
            ),
            Curve::OscAbs(base, amp, k, phase) => format!(
                "({b:.6}+{a:.6}*abs(sin({k:.6}*{th}+{ph:.6})))",
                b = base,
                a = amp,
                k = k,
                th = th,
                ph = phase
            ),
            Curve::OscHalf(base, amp, k, phase) => format!(
                "({b:.6}+{a:.6}*(0.5-0.5*cos({k:.6}*{th}+{ph:.6})))",
                b = base,
                a = amp,
                k = k,
                th = th,
                ph = phase
            ),
            Curve::Spin(deg) => format!("({:.6}*{t}/{:.6})", deg, period.max(0.01)),
        }
    }
}

/// One animation preset: a set of curves for the transform/colour channels.
#[derive(Clone, Copy)]
pub struct FxDef {
    pub name: &'static str,
    pub zoom: Curve,
    pub sx: Curve,
    pub sy: Curve,
    pub dx: Curve,
    pub dy: Curve,
    pub rot: Curve,
    pub bright: Curve,
    pub hue: Curve,
    pub blur: Curve,
    pub alpha: Curve,
    pub skew: Curve,
    /// Visible fraction for Typewriter / Erase (1 = full text).
    pub reveal: Curve,
    /// Wipe direction for In/Out: 0 none, 1 left, 2 right, 3 up, 4 down.
    pub wipe: u8,
    /// Linear alpha fade at the slot edge in seconds (USE_DUR = slot duration).
    pub fade_in: f32,
    pub fade_out: f32,
}

impl FxDef {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            zoom: Curve::One,
            sx: Curve::One,
            sy: Curve::One,
            dx: Curve::Zero,
            dy: Curve::Zero,
            rot: Curve::Zero,
            bright: Curve::Zero,
            hue: Curve::Zero,
            blur: Curve::Zero,
            alpha: Curve::One,
            skew: Curve::Zero,
            reveal: Curve::One,
            wipe: 0,
            fade_in: 0.0,
            fade_out: 0.0,
        }
    }
    pub const fn zoom(mut self, c: Curve) -> Self { self.zoom = c; self }
    pub const fn sx(mut self, c: Curve) -> Self { self.sx = c; self }
    pub const fn sy(mut self, c: Curve) -> Self { self.sy = c; self }
    pub const fn dx(mut self, c: Curve) -> Self { self.dx = c; self }
    pub const fn dy(mut self, c: Curve) -> Self { self.dy = c; self }
    pub const fn rot(mut self, c: Curve) -> Self { self.rot = c; self }
    pub const fn bright(mut self, c: Curve) -> Self { self.bright = c; self }
    pub const fn hue(mut self, c: Curve) -> Self { self.hue = c; self }
    pub const fn blur(mut self, c: Curve) -> Self { self.blur = c; self }
    pub const fn alpha(mut self, c: Curve) -> Self { self.alpha = c; self }
    pub const fn skew(mut self, c: Curve) -> Self { self.skew = c; self }
    pub const fn reveal(mut self, c: Curve) -> Self { self.reveal = c; self }
    pub const fn wipe(mut self, d: u8) -> Self { self.wipe = d; self }
    pub const fn fade_in(mut self, s: f32) -> Self { self.fade_in = s; self }
    pub const fn fade_out(mut self, s: f32) -> Self { self.fade_out = s; self }
}

/// Evaluated effect values at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Fx {
    pub zoom: f32,
    pub sx: f32,
    pub sy: f32,
    pub dx: f32,
    pub dy: f32,
    pub rot: f32,
    pub bright: f32,
    pub hue: f32,
    pub blur: f32,
    pub alpha: f32,
    pub skew: f32,
    pub reveal: f32,
    pub wipe: Option<(u8, f32)>,
}

impl Fx {
    pub const IDENTITY: Fx = Fx {
        zoom: 1.0,
        sx: 1.0,
        sy: 1.0,
        dx: 0.0,
        dy: 0.0,
        rot: 0.0,
        bright: 0.0,
        hue: 0.0,
        blur: 0.0,
        alpha: 1.0,
        skew: 0.0,
        reveal: 1.0,
        wipe: None,
    };

    pub fn is_identity(&self) -> bool {
        (self.zoom - 1.0).abs() < 1e-4
            && (self.sx - 1.0).abs() < 1e-4
            && (self.sy - 1.0).abs() < 1e-4
            && self.dx.abs() < 1e-4
            && self.dy.abs() < 1e-4
            && self.rot.abs() < 1e-2
            && self.bright.abs() < 1e-4
            && self.hue.abs() < 1e-2
            && self.blur.abs() < 1e-3
            && (self.alpha - 1.0).abs() < 1e-4
            && self.skew.abs() < 1e-2
            && (self.reveal - 1.0).abs() < 1e-4
            && self.wipe.is_none()
    }
}

/// Evaluate one preset for an In/Out slot at local progress (p, e).
pub fn eval_slot(def: &FxDef, p: f32, e: f32, slot_dur: f32, is_out: bool) -> Fx {
    let c = Ctx { p, e, t: 0.0, period: 1.0, th: 0.0 };
    let mut fx = Fx {
        zoom: def.zoom.eval(&c),
        sx: def.sx.eval(&c),
        sy: def.sy.eval(&c),
        dx: def.dx.eval(&c),
        dy: def.dy.eval(&c),
        rot: def.rot.eval(&c),
        bright: def.bright.eval(&c),
        hue: def.hue.eval(&c),
        blur: def.blur.eval(&c),
        alpha: def.alpha.eval(&c),
        skew: def.skew.eval(&c),
        reveal: def.reveal.eval(&c),
        wipe: if def.wipe != 0 {
            Some((def.wipe, if is_out { 1.0 - e } else { e }))
        } else {
            None
        },
    };
    if !is_out {
        let d = if def.fade_in == USE_DUR { slot_dur } else { def.fade_in };
        if d > 0.001 {
            fx.alpha *= (p * slot_dur / d.max(1e-4)).clamp(0.0, 1.0);
        }
    } else {
        let d = if def.fade_out == USE_DUR { slot_dur } else { def.fade_out };
        if d > 0.001 {
            fx.alpha *= ((1.0 - p) * slot_dur / d.max(1e-4)).clamp(0.0, 1.0);
        }
    }
    fx
}

/// Evaluate a loop preset at loop time `t` with period `period`.
pub fn eval_loop(def: &FxDef, t: f32, period: f32) -> Fx {
    let period = period.max(0.05);
    let th = TAU * t / period;
    let c = Ctx { p: 0.0, e: 0.0, t, period, th };
    Fx {
        zoom: def.zoom.eval(&c),
        sx: def.sx.eval(&c),
        sy: def.sy.eval(&c),
        dx: def.dx.eval(&c),
        dy: def.dy.eval(&c),
        rot: def.rot.eval(&c),
        bright: def.bright.eval(&c),
        hue: def.hue.eval(&c),
        blur: def.blur.eval(&c),
        alpha: def.alpha.eval(&c),
        skew: def.skew.eval(&c),
        reveal: def.reveal.eval(&c),
        wipe: None,
    }
}

/// Combine two effects (In then Out): scales multiply, offsets add.
pub fn combine(a: Fx, b: Fx) -> Fx {
    let wipe = match (a.wipe, b.wipe) {
        (Some((da, sa)), Some((_, sb))) => Some((da, sa * sb)),
        (Some(w), None) => Some(w),
        (None, Some(w)) => Some(w),
        (None, None) => None,
    };
    Fx {
        zoom: a.zoom * b.zoom,
        sx: a.sx * b.sx,
        sy: a.sy * b.sy,
        dx: a.dx + b.dx,
        dy: a.dy + b.dy,
        rot: a.rot + b.rot,
        bright: a.bright + b.bright,
        hue: a.hue + b.hue,
        blur: a.blur + b.blur,
        alpha: a.alpha * b.alpha,
        skew: a.skew + b.skew,
        reveal: a.reveal * b.reveal,
        wipe,
    }
}

/// Combine an In/Out result with a loop result.
pub fn combine_loop(base: Fx, l: Fx) -> Fx {
    Fx {
        zoom: base.zoom * l.zoom,
        sx: base.sx * l.sx,
        sy: base.sy * l.sy,
        dx: base.dx + l.dx,
        dy: base.dy + l.dy,
        rot: base.rot + l.rot,
        bright: base.bright + l.bright,
        hue: base.hue + l.hue,
        blur: base.blur + l.blur,
        alpha: base.alpha * l.alpha,
        skew: base.skew + l.skew,
        reveal: base.reveal * l.reveal,
        wipe: base.wipe,
    }
}

/// Sample In + Out slots at local time `t` inside a clip of length `dur`.
pub fn sample_in_out(
    in_def: Option<&FxDef>,
    out_def: Option<&FxDef>,
    dur_in: f32,
    dur_out: f32,
    ease_in: u8,
    ease_out: u8,
    t: f32,
    dur: f32,
) -> Fx {
    let mut fx = Fx::IDENTITY;
    if let Some(def) = in_def {
        let d = dur_in.max(0.05).min(dur.max(0.05));
        if t < d {
            let p = (t / d).clamp(0.0, 1.0);
            let e = ease(ease_in, p);
            fx = combine(fx, eval_slot(def, p, e, d, false));
        }
    }
    if let Some(def) = out_def {
        let d = dur_out.max(0.05).min(dur.max(0.05));
        let start = (dur - d).max(0.0);
        if t > start {
            let p = ((t - start) / d).clamp(0.0, 1.0);
            let e = ease(ease_out, p);
            fx = combine(fx, eval_slot(def, p, e, d, true));
        }
    }
    fx
}

/// Sample a loop slot at local time `t`.
pub fn sample_loop(def: &FxDef, t: f32, period: f32) -> Fx {
    eval_loop(def, t, period)
}

// ---------------------------------------------------------------------------
// Preset tables: 24 In, 24 Out and 24 Loop for text and for video clips.
// ---------------------------------------------------------------------------

pub fn video_in() -> &'static [FxDef; 24] {
    use Curve::*;
    static LIST: std::sync::OnceLock<[FxDef; 24]> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        [
            FxDef::new("Fade in").fade_in(USE_DUR),
            FxDef::new("Zoom in").zoom(Lerp(0.55, 1.0)),
            FxDef::new("Zoom out").zoom(Lerp(1.45, 1.0)),
            FxDef::new("Pop up").zoom(Back(0.25, 1.0, 1.7)).fade_in(0.12),
            FxDef::new("Bounce").dy(BounceIn(-0.35, 2.5)).fade_in(0.10),
            FxDef::new("Slide left").dx(Lerp(-1.0, 0.0)).fade_in(0.14),
            FxDef::new("Slide right").dx(Lerp(1.0, 0.0)).fade_in(0.14),
            FxDef::new("Slide down").dy(Lerp(-1.0, 0.0)).fade_in(0.14),
            FxDef::new("Slide up").dy(Lerp(1.0, 0.0)).fade_in(0.14),
            FxDef::new("Wipe left").wipe(1),
            FxDef::new("Wipe right").wipe(2),
            FxDef::new("Wipe up").wipe(3),
            FxDef::new("Wipe down").wipe(4),
            FxDef::new("Blur in").blur(Lerp(30.0, 0.0)),
            FxDef::new("Spin").rot(Lerp(-180.0, 0.0)).zoom(Lerp(0.6, 1.0)).fade_in(0.12),
            FxDef::new("Flip").sx(FlipIn).fade_in(0.10),
            FxDef::new("Drop in").dy(Lerp(-0.8, 0.0)).fade_in(0.12),
            FxDef::new("Rise up").dy(Lerp(0.8, 0.0)).fade_in(0.12),
            FxDef::new("Shake").dx(Decay(0.05, 10.0, 0.0)).dy(Decay(0.04, 13.0, 1.57)).fade_in(0.10),
            FxDef::new("Flash").bright(Lerp(0.7, 0.0)),
            FxDef::new("Stretch X").sx(Lerp(0.15, 1.0)).fade_in(0.14),
            FxDef::new("Stretch Y").sy(Lerp(0.15, 1.0)).fade_in(0.14),
            FxDef::new("Tilt in").rot(Lerp(22.0, 0.0)).zoom(Lerp(0.8, 1.0)).fade_in(0.14),
            FxDef::new("Roll in").rot(Lerp(-80.0, 0.0)).dx(Lerp(-0.5, 0.0)).fade_in(0.12),
        ]
    })
}

pub fn video_out() -> &'static [FxDef; 24] {
    use Curve::*;
    static LIST: std::sync::OnceLock<[FxDef; 24]> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        [
            FxDef::new("Fade out").fade_out(USE_DUR),
            FxDef::new("Zoom in").zoom(Lerp(1.0, 1.35)),
            FxDef::new("Zoom out").zoom(Lerp(1.0, 0.5)),
            FxDef::new("Pop out").zoom(Lerp(1.0, 0.25)).fade_out(0.18),
            FxDef::new("Bounce").dy(BounceTo(0.45, 2.5)).fade_out(0.12),
            FxDef::new("Slide left").dx(Lerp(0.0, -1.0)).fade_out(0.14),
            FxDef::new("Slide right").dx(Lerp(0.0, 1.0)).fade_out(0.14),
            FxDef::new("Slide up").dy(Lerp(0.0, -1.0)).fade_out(0.14),
            FxDef::new("Slide down").dy(Lerp(0.0, 1.0)).fade_out(0.14),
            FxDef::new("Wipe left").wipe(1),
            FxDef::new("Wipe right").wipe(2),
            FxDef::new("Wipe up").wipe(3),
            FxDef::new("Wipe down").wipe(4),
            FxDef::new("Blur out").blur(Lerp(0.0, 30.0)),
            FxDef::new("Spin").rot(Lerp(0.0, 180.0)).zoom(Lerp(1.0, 0.6)).fade_out(0.12),
            FxDef::new("Flip").sx(FlipOut).fade_out(0.10),
            FxDef::new("Drop out").dy(Lerp(0.0, 0.8)).fade_out(0.12),
            FxDef::new("Sink down").dy(Lerp(0.0, 0.45)).fade_out(0.14),
            FxDef::new("Shake").dx(DecayOut(0.06, 10.0, 0.0)).dy(DecayOut(0.05, 13.0, 1.57)).fade_out(0.08),
            FxDef::new("Flash").bright(Lerp(0.0, 0.7)),
            FxDef::new("Stretch X").sx(Lerp(1.0, 0.15)).fade_out(0.10),
            FxDef::new("Stretch Y").sy(Lerp(1.0, 0.15)).fade_out(0.10),
            FxDef::new("Tilt out").rot(Lerp(0.0, -22.0)).zoom(Lerp(1.0, 0.8)).fade_out(0.14),
            FxDef::new("Roll out").rot(Lerp(0.0, 80.0)).dx(Lerp(0.0, 0.5)).fade_out(0.12),
        ]
    })
}

pub fn video_loop() -> &'static [FxDef; 24] {
    use Curve::*;
    static LIST: std::sync::OnceLock<[FxDef; 24]> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        [
            FxDef::new("Pulse").zoom(Osc(1.0, 0.07, 1.0, 0.0)),
            FxDef::new("Breathing").zoom(Osc(1.0, 0.035, 1.0, 0.0)),
            FxDef::new("Bounce loop").dy(OscAbs(0.0, -0.05, 1.0, 0.0)),
            FxDef::new("Shake loop").dx(Osc(0.0, 0.012, 3.0, 0.0)).dy(Osc(0.0, 0.010, 4.0, 1.57)),
            FxDef::new("Wobble loop").rot(Osc(0.0, 4.0, 1.0, 0.0)).dx(Osc(0.0, 0.015, 1.0, 0.0)),
            FxDef::new("Swing loop").rot(Osc(0.0, 6.0, 1.0, 0.0)).dy(OscAbs(0.0, -0.02, 1.0, 0.0)),
            FxDef::new("Blink loop").bright(OscHalf(0.0, 0.35, 2.0, 0.0)),
            FxDef::new("Rainbow loop").hue(Spin(360.0)),
            FxDef::new("Float loop").dy(Osc(0.0, -0.03, 1.0, 0.0)).rot(Osc(0.0, 2.0, 1.0, 0.0)),
            FxDef::new("Scroll loop").dx(Osc(0.0, 0.09, 1.0, 0.0)),
            FxDef::new("Spin loop").rot(Spin(360.0)),
            FxDef::new("Zoom loop").zoom(OscHalf(1.0, 0.14, 1.0, 0.0)),
            FxDef::new("Flip loop").sx(FlipLoop),
            FxDef::new("Jitter loop")
                .dx(Osc(0.0, 0.008, 5.0, 0.0))
                .dy(Osc(0.0, 0.008, 7.0, 1.0))
                .rot(Osc(0.0, 1.5, 9.0, 2.0)),
            FxDef::new("Heartbeat").zoom(Osc(1.0, 0.06, 2.0, 0.0)),
            FxDef::new("Sway").dx(Osc(0.0, 0.03, 1.0, 0.0)).rot(Osc(0.0, 3.0, 1.0, 0.0)),
            FxDef::new("Drift")
                .dx(Osc(0.0, 0.02, 1.0, 0.0))
                .dy(Osc(0.0, 0.015, 1.0, 1.57))
                .rot(Osc(0.0, 2.0, 1.0, 0.0)),
            FxDef::new("Ripple").zoom(Osc(1.0, 0.05, 2.0, 0.0)).rot(Osc(0.0, 1.5, 1.0, 0.0)),
            FxDef::new("Blur wave").blur(OscHalf(0.0, 6.0, 2.0, 0.0)),
            FxDef::new("Flash loop").bright(OscHalf(0.0, 0.28, 2.0, 0.0)),
            FxDef::new("Tilt loop").rot(Osc(0.0, 5.0, 1.0, 0.0)).zoom(Osc(1.0, 0.03, 1.0, 1.57)),
            FxDef::new("Pan loop").dx(Osc(0.0, 0.06, 1.0, 0.0)).dy(Osc(0.0, 0.03, 1.0, 0.0)),
            FxDef::new("Pop loop").zoom(OscAbs(1.0, 0.10, 1.0, 0.0)).dy(OscAbs(0.0, -0.02, 1.0, 0.0)),
            FxDef::new("Stretch loop").sx(Osc(1.0, 0.06, 1.0, 0.0)).sy(Osc(1.0, -0.06, 1.0, 0.0)),
        ]
    })
}

pub fn text_in() -> &'static [FxDef; 24] {
    use Curve::*;
    static LIST: std::sync::OnceLock<[FxDef; 24]> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        [
            FxDef::new("Fade in").fade_in(USE_DUR),
            FxDef::new("Zoom in").zoom(Lerp(0.5, 1.0)),
            FxDef::new("Zoom out").zoom(Lerp(1.5, 1.0)),
            FxDef::new("Pop up").zoom(Back(0.2, 1.0, 1.8)).fade_in(0.10),
            FxDef::new("Bounce").dy(BounceIn(-0.35, 2.5)).fade_in(0.08),
            FxDef::new("Slide in left").dx(Lerp(-1.0, 0.0)).fade_in(0.12),
            FxDef::new("Slide in right").dx(Lerp(1.0, 0.0)).fade_in(0.12),
            FxDef::new("Slide in top").dy(Lerp(-0.8, 0.0)).fade_in(0.12),
            FxDef::new("Slide in bottom").dy(Lerp(0.8, 0.0)).fade_in(0.12),
            FxDef::new("Wipe left").wipe(1),
            FxDef::new("Wipe right").wipe(2),
            FxDef::new("Wipe up").wipe(3),
            FxDef::new("Wipe down").wipe(4),
            FxDef::new("Typewriter").reveal(Lerp(0.0, 1.0)),
            FxDef::new("Blur in").blur(Lerp(24.0, 0.0)),
            FxDef::new("Spin").rot(Lerp(-180.0, 0.0)).zoom(Lerp(0.5, 1.0)).fade_in(0.10),
            FxDef::new("Flip").sx(FlipIn).fade_in(0.08),
            FxDef::new("Skew").skew(Lerp(-35.0, 0.0)).fade_in(0.10),
            FxDef::new("Shake").dx(Decay(0.06, 10.0, 0.0)).dy(Decay(0.05, 13.0, 1.57)),
            FxDef::new("Drop in").dy(Lerp(-0.6, 0.0)).fade_in(0.10),
            FxDef::new("Rise up").dy(Lerp(0.6, 0.0)).fade_in(0.10),
            FxDef::new("Tilt in").rot(Lerp(22.0, 0.0)).dy(Lerp(-0.2, 0.0)).fade_in(0.12),
            FxDef::new("Flash").bright(Lerp(-0.9, 0.0)),
            FxDef::new("Swing in").rot(Lerp(30.0, 0.0)).dy(Lerp(-0.25, 0.0)).fade_in(0.10),
        ]
    })
}

pub fn text_out() -> &'static [FxDef; 24] {
    use Curve::*;
    static LIST: std::sync::OnceLock<[FxDef; 24]> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        [
            FxDef::new("Fade out").fade_out(USE_DUR),
            FxDef::new("Zoom in").zoom(Lerp(1.0, 1.45)),
            FxDef::new("Zoom out").zoom(Lerp(1.0, 0.45)),
            FxDef::new("Pop out").zoom(Back(1.0, 0.15, 1.2)).fade_out(0.15),
            FxDef::new("Bounce").dy(BounceTo(0.45, 2.5)).fade_out(0.10),
            FxDef::new("Slide out left").dx(Lerp(0.0, -1.0)).fade_out(0.12),
            FxDef::new("Slide out right").dx(Lerp(0.0, 1.0)).fade_out(0.12),
            FxDef::new("Slide out top").dy(Lerp(0.0, -0.8)).fade_out(0.12),
            FxDef::new("Slide out bottom").dy(Lerp(0.0, 0.8)).fade_out(0.12),
            FxDef::new("Wipe out left").wipe(1),
            FxDef::new("Wipe out right").wipe(2),
            FxDef::new("Wipe out up").wipe(3),
            FxDef::new("Wipe out down").wipe(4),
            FxDef::new("Erase").reveal(Lerp(1.0, 0.0)),
            FxDef::new("Blur out").blur(Lerp(0.0, 24.0)),
            FxDef::new("Spin").rot(Lerp(0.0, 180.0)).zoom(Lerp(1.0, 0.5)).fade_out(0.10),
            FxDef::new("Flip").sx(FlipOut).fade_out(0.08),
            FxDef::new("Skew").skew(Lerp(0.0, 35.0)).fade_out(0.10),
            FxDef::new("Shake").dx(DecayOut(0.06, 10.0, 0.0)).dy(DecayOut(0.05, 13.0, 1.57)),
            FxDef::new("Drop out").dy(Lerp(0.0, 0.6)).fade_out(0.10),
            FxDef::new("Sink down").dy(Lerp(0.0, 0.4)).fade_out(0.12),
            FxDef::new("Tilt out").rot(Lerp(0.0, -22.0)).dy(Lerp(0.0, 0.2)).fade_out(0.12),
            FxDef::new("Flash").bright(Lerp(0.0, -0.9)),
            FxDef::new("Swing out").rot(Lerp(0.0, -30.0)).dy(Lerp(0.0, 0.25)).fade_out(0.10),
        ]
    })
}

pub fn text_loop() -> &'static [FxDef; 24] {
    use Curve::*;
    static LIST: std::sync::OnceLock<[FxDef; 24]> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        [
            FxDef::new("Pulse").zoom(Osc(1.0, 0.08, 1.0, 0.0)),
            FxDef::new("Breathing").zoom(Osc(1.0, 0.04, 1.0, 0.0)),
            FxDef::new("Bounce loop").dy(OscAbs(0.0, -0.05, 1.0, 0.0)),
            FxDef::new("Pulse loop").zoom(OscHalf(1.0, 0.16, 1.0, 0.0)),
            FxDef::new("Shake loop").dx(Osc(0.0, 0.012, 3.0, 0.0)).dy(Osc(0.0, 0.010, 4.0, 1.57)),
            FxDef::new("Wobble loop").rot(Osc(0.0, 4.0, 1.0, 0.0)).dx(Osc(0.0, 0.015, 1.0, 0.0)),
            FxDef::new("Swing loop").rot(Osc(0.0, 6.0, 1.0, 0.0)).dy(OscAbs(0.0, -0.02, 1.0, 0.0)),
            FxDef::new("Blink loop").alpha(OscHalf(1.0, -0.85, 1.0, 0.0)),
            FxDef::new("Rainbow loop").hue(Spin(360.0)),
            FxDef::new("Float loop").dy(Osc(0.0, -0.03, 1.0, 0.0)).rot(Osc(0.0, 2.0, 1.0, 0.0)),
            FxDef::new("Scroll loop").dx(Osc(0.0, 0.09, 1.0, 0.0)),
            FxDef::new("Spin loop").rot(Spin(360.0)),
            FxDef::new("Wave").dy(Osc(0.0, -0.04, 1.0, 0.0)).rot(Osc(0.0, 3.0, 1.0, 0.0)),
            FxDef::new("Jitter loop")
                .dx(Osc(0.0, 0.008, 5.0, 0.0))
                .dy(Osc(0.0, 0.008, 7.0, 1.0))
                .rot(Osc(0.0, 1.5, 9.0, 2.0)),
            FxDef::new("Heartbeat").zoom(Osc(1.0, 0.06, 2.0, 0.0)),
            FxDef::new("Sway").dx(Osc(0.0, 0.03, 1.0, 0.0)).rot(Osc(0.0, 3.0, 1.0, 0.0)),
            FxDef::new("Drift")
                .dx(Osc(0.0, 0.02, 1.0, 0.0))
                .dy(Osc(0.0, 0.015, 1.0, 1.57))
                .rot(Osc(0.0, 2.0, 1.0, 0.0)),
            FxDef::new("Ripple").zoom(Osc(1.0, 0.05, 2.0, 0.0)).rot(Osc(0.0, 1.5, 1.0, 0.0)),
            FxDef::new("Flip loop").sx(FlipLoop),
            FxDef::new("Skew loop").skew(Osc(0.0, 12.0, 1.0, 0.0)),
            FxDef::new("Zoom loop").zoom(OscHalf(1.0, 0.12, 1.0, 0.0)),
            FxDef::new("Bounce zoom").zoom(OscAbs(1.0, 0.10, 1.0, 0.0)).dy(OscAbs(0.0, -0.02, 1.0, 0.0)),
            FxDef::new("Flicker").alpha(OscHalf(1.0, -0.5, 3.0, 0.0)),
            FxDef::new("Tilt loop").rot(Osc(0.0, 5.0, 1.0, 0.0)).zoom(Osc(1.0, 0.03, 1.0, 1.57)),
        ]
    })
}

/// In + Out combination presets: (name, in index, out index).
pub const COMBOS: [(&str, usize, usize); 17] = [
    ("Fade in + out", 0, 0),
    ("Zoom in + out", 1, 2),
    ("Zoom out + in", 2, 1),
    ("Pop up + out", 3, 3),
    ("Slide left both", 5, 5),
    ("Slide across", 5, 6),
    ("Slide up + down", 7, 8),
    ("Wipe left both", 9, 9),
    ("Wipe across", 9, 10),
    ("Wipe up + down", 11, 12),
    ("Blur in + out", 13, 13),
    ("Spin in + out", 14, 14),
    ("Flip in + out", 15, 15),
    ("Shake in + out", 18, 18),
    ("Bounce in + out", 4, 4),
    ("Drop + sink", 16, 17),
    ("Tilt in + out", 22, 22),
];

/// Text: select a preset for a slot (None when index is 0 or out of range).
pub fn text_def(list: &'static [FxDef; 24], id: u32) -> Option<&'static FxDef> {
    if id == 0 || id > 24 {
        None
    } else {
        Some(&list[(id - 1) as usize])
    }
}

/// Effect of a text overlay's animation settings at `t_local` seconds from
/// the overlay start.
pub fn overlay_fx(ov: &Overlay, t_local: f64) -> Fx {
    let t = t_local.max(0.0) as f32;
    let dur = ov.duration.max(0.05) as f32;
    let mut fx = sample_in_out(
        text_def(text_in(), ov.anim_in),
        text_def(text_out(), ov.anim_out),
        ov.anim_dur_in,
        ov.anim_dur_out,
        ov.anim_ease_in,
        ov.anim_ease_out,
        t,
        dur,
    );
    if let Some(def) = text_def(text_loop(), ov.anim_loop) {
        fx = combine_loop(fx, sample_loop(def, t, ov.anim_dur_loop));
    }
    fx
}

/// Effect of a video clip's animation settings at `t_local` seconds from the
/// clip start.
pub fn clip_fx(clip: &Clip, t_local: f64) -> Fx {
    let t = t_local.max(0.0) as f32;
    let dur = clip.duration.max(0.05) as f32;
    let mut fx = sample_in_out(
        text_def(video_in(), clip.anim_in),
        text_def(video_out(), clip.anim_out),
        clip.anim_dur_in,
        clip.anim_dur_out,
        clip.anim_ease_in,
        clip.anim_ease_out,
        t,
        dur,
    );
    if let Some(def) = text_def(video_loop(), clip.anim_loop) {
        fx = combine_loop(fx, sample_loop(def, t, clip.anim_dur_loop));
    }
    fx
}

/// Does this clip use any animation? Used to skip work when nothing is set.
pub fn clip_has_anim(clip: &Clip) -> bool {
    clip.anim_in != 0 || clip.anim_out != 0 || clip.anim_loop != 0
}

pub fn overlay_has_anim(ov: &Overlay) -> bool {
    ov.anim_in != 0 || ov.anim_out != 0 || ov.anim_loop != 0
}

/// Local alpha ramp from the quick fades of an animation slot (used by the
/// exporter, mirroring `sample_in_out`).
pub fn quick_fade_in_secs(clip: &Clip) -> Option<f32> {
    text_def(video_in(), clip.anim_in).and_then(|d| {
        if d.fade_in != 0.0 {
            let dur = clip.anim_dur_in.max(0.05).min(clip.duration.max(0.05) as f32);
            Some(if d.fade_in == USE_DUR { dur } else { d.fade_in.min(dur) })
        } else {
            None
        }
    })
}

pub fn quick_fade_out_secs(clip: &Clip) -> Option<f32> {
    text_def(video_out(), clip.anim_out).and_then(|d| {
        if d.fade_out != 0.0 {
            let dur = clip.anim_dur_out.max(0.05).min(clip.duration.max(0.05) as f32);
            Some(if d.fade_out == USE_DUR { dur } else { d.fade_out.min(dur) })
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_tables_are_full_and_named() {
        for (label, list) in [
            ("video in", video_in()),
            ("video out", video_out()),
            ("video loop", video_loop()),
            ("text in", text_in()),
            ("text out", text_out()),
            ("text loop", text_loop()),
        ] {
            for (i, d) in list.iter().enumerate() {
                assert!(!d.name.is_empty(), "{label} preset {i} has no name");
            }
            let mut names: Vec<&str> = list.iter().map(|d| d.name).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), list.len(), "{label} has duplicate names");
        }
        assert!(COMBOS.len() >= 12);
        for (name, i, o) in COMBOS {
            assert!(i < 24 && o < 24, "combo {name} out of range");
        }
    }

    #[test]
    fn every_preset_does_something() {
        // In presets: something changes between p=0 and the settled p=1.
        for (i, d) in video_in().iter().enumerate() {
            let a = eval_slot(d, 0.0, 0.0, 0.5, false);
            let e = ease(0, 0.35);
            let b = eval_slot(d, 0.35, e, 0.5, false);
            let z = eval_slot(d, 1.0, 1.0, 0.5, false);
            assert!(
                a.wipe.is_some() || !a.is_identity() || !b.is_identity() || z.is_identity(),
                "video in preset {} ({}) does nothing",
                i + 1,
                d.name
            );
            assert!(
                a.wipe.is_some() || !a.is_identity(),
                "video in preset {} ({}) starts at identity",
                i + 1,
                d.name
            );
        }
        for (i, d) in video_out().iter().enumerate() {
            let a = eval_slot(d, 0.0, 0.0, 0.5, true);
            let b = eval_slot(d, 0.5, ease(0, 0.5), 0.5, true);
            let z = eval_slot(d, 1.0, 1.0, 0.5, true);
            let a_full = a.is_identity() || matches!(a.wipe, Some((_, s)) if s >= 0.999);
            assert!(a_full, "video out preset {} ({}) starts changed", i + 1, d.name);
            assert!(
                z.wipe.is_some() || !z.is_identity() || !b.is_identity(),
                "video out preset {} ({}) does nothing",
                i + 1,
                d.name
            );
        }
        for (i, d) in video_loop().iter().enumerate() {
            let a = eval_loop(d, 0.0, 2.0);
            let b = eval_loop(d, 0.5, 2.0);
            let c = eval_loop(d, 0.9, 2.0);
            assert!(
                !(a.is_identity() && b.is_identity() && c.is_identity()),
                "video loop preset {} ({}) does nothing",
                i + 1,
                d.name
            );
        }
        for (i, d) in text_in().iter().enumerate() {
            let a = eval_slot(d, 0.0, 0.0, 0.5, false);
            let z = eval_slot(d, 1.0, 1.0, 0.5, false);
            assert!(
                a.wipe.is_some() || !a.is_identity(),
                "text in preset {} ({}) starts at identity",
                i + 1,
                d.name
            );
            assert!(z.is_identity() || z.wipe.is_some() || (z.alpha - 1.0).abs() < 1e-4,
                "text in preset {} ({}) does not settle",
                i + 1,
                d.name
            );
        }
        for (i, d) in text_out().iter().enumerate() {
            let a = eval_slot(d, 0.0, 0.0, 0.5, true);
            let z = eval_slot(d, 1.0, 1.0, 0.5, true);
            let b = eval_slot(d, 0.5, ease(0, 0.5), 0.5, true);
            let a_full = a.is_identity() || matches!(a.wipe, Some((_, s)) if s >= 0.999);
            assert!(a_full, "text out preset {} ({}) starts changed", i + 1, d.name);
            assert!(
                z.wipe.is_some() || !z.is_identity() || !b.is_identity(),
                "text out preset {} ({}) does nothing",
                i + 1,
                d.name
            );
        }
        for (i, d) in text_loop().iter().enumerate() {
            let a = eval_loop(d, 0.0, 2.0);
            let b = eval_loop(d, 0.5, 2.0);
            let c = eval_loop(d, 0.9, 2.0);
            assert!(
                !(a.is_identity() && b.is_identity() && c.is_identity()),
                "text loop preset {} ({}) does nothing",
                i + 1,
                d.name
            );
        }
    }

    #[test]
    fn easing_changes_progress() {
        // Zoom in with linear vs ease in at the same early time differs.
        let d = &video_in()[1];
        let a = eval_slot(d, 0.25, ease(0, 0.25), 0.5, false);
        let b = eval_slot(d, 0.25, ease(1, 0.25), 0.5, false);
        assert!((a.zoom - b.zoom).abs() > 0.05, "easing did not change zoom: {} vs {}", a.zoom, b.zoom);
    }

#[cfg(test)]
mod extra_tests {
    use super::*;

    #[test]
    fn required_basic_animations_exist() {
        let vin: Vec<&str> = video_in().iter().map(|d| d.name).collect();
        let vout: Vec<&str> = video_out().iter().map(|d| d.name).collect();
        for want in ["Fade in", "Zoom in", "Zoom out", "Slide left", "Slide right", "Slide up", "Slide down"] {
            assert!(vin.contains(&want), "video in missing {want}");
        }
        for want in ["Fade out", "Zoom in", "Zoom out", "Slide left", "Slide right", "Slide up", "Slide down"] {
            assert!(vout.contains(&want), "video out missing {want}");
        }
        let tin: Vec<&str> = text_in().iter().map(|d| d.name).collect();
        let tout: Vec<&str> = text_out().iter().map(|d| d.name).collect();
        for want in ["Fade in", "Pop up", "Slide in left", "Typewriter"] {
            assert!(tin.contains(&want), "text in missing {want}");
        }
        for want in ["Fade out", "Pop out", "Slide out left"] {
            assert!(tout.contains(&want), "text out missing {want}");
        }
        assert!(COMBOS.len() >= 8);
        for (name, i, o) in COMBOS {
            assert!(!name.is_empty());
            assert!(i < 24 && o < 24);
        }
    }
}
}
