//! DogCut 0.3.3 colour filter looks.
//!
//! 30 colour looks built from one plain-math grading model: saturation mix,
//! a 3 x 3 channel mix, per-channel gain and offset, then gamma. The preview
//! and the exporter call the same function, so exported frames match.

pub const CATEGORIES: [&str; 8] = ["All", "B&W", "Warm", "Cool", "Film", "Vivid", "Dream", "Retro"];

#[derive(Clone, Copy)]
pub struct Look {
    pub id: u16,
    pub name: &'static str,
    pub cat: &'static str,
    /// 1.0 keeps colour, 0.0 is grey. Values above 1 add colour.
    pub sat: f32,
    /// Channel mix rows applied after saturation.
    pub mix: [[f32; 3]; 3],
    pub gain: [f32; 3],
    pub offset: [f32; 3],
    pub gamma: [f32; 3],
}

const ID: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

const fn mk_look(
    id: u16,
    name: &'static str,
    cat: &'static str,
    sat: f32,
    mix: [[f32; 3]; 3],
    gain: [f32; 3],
    offset: [f32; 3],
    gamma: [f32; 3],
) -> Look {
    Look { id, name, cat, sat, mix, gain, offset, gamma }
}

const fn simple(id: u16, name: &'static str, cat: &'static str, sat: f32, gain: [f32; 3], offset: [f32; 3]) -> Look {
    mk_look(id, name, cat, sat, ID, gain, offset, [1.0, 1.0, 1.0])
}

/// 30 colour looks. Id 1..=30.
pub const LOOKS: [Look; 30] = [
    // B&W
    simple(1, "Mono", "B&W", 0.0, [1.05, 1.05, 1.05], [-0.02, -0.02, -0.02]),
    mk_look(2, "Noir", "B&W", 0.0, ID, [1.32, 1.32, 1.32], [-0.16, -0.16, -0.16], [1.12, 1.12, 1.12]),
    simple(3, "Silver", "B&W", 0.15, [1.10, 1.08, 1.02], [0.02, 0.02, 0.03]),
    simple(4, "Charcoal", "B&W", 0.0, [1.45, 1.45, 1.45], [-0.22, -0.22, -0.22]),
    // Warm
    simple(5, "Warm", "Warm", 1.08, [1.10, 1.02, 0.88], [0.02, 0.01, 0.0]),
    simple(6, "Golden", "Warm", 1.12, [1.18, 1.04, 0.78], [0.03, 0.02, -0.02]),
    simple(7, "Sunset", "Warm", 1.22, [1.22, 0.96, 0.82], [0.04, 0.0, 0.02]),
    simple(8, "Peach", "Warm", 1.05, [1.12, 1.03, 0.94], [0.04, 0.02, 0.01]),
    simple(9, "Amber", "Warm", 1.15, [1.16, 1.02, 0.74], [0.02, 0.01, -0.03]),
    // Cool
    simple(10, "Cool", "Cool", 1.05, [0.90, 1.02, 1.14], [0.0, 0.01, 0.03]),
    simple(11, "Ocean", "Cool", 1.18, [0.80, 1.04, 1.22], [-0.02, 0.01, 0.04]),
    simple(12, "Cold Blue", "Cool", 1.0, [0.84, 0.98, 1.24], [0.0, 0.01, 0.05]),
    simple(13, "Mint", "Cool", 1.05, [0.88, 1.12, 1.04], [0.0, 0.03, 0.01]),
    simple(14, "Teal", "Cool", 1.2, [0.82, 1.08, 1.10], [0.0, 0.03, 0.02]),
    // Film
    simple(15, "Vintage", "Film", 0.72, [1.06, 1.0, 0.86], [0.06, 0.05, 0.06]),
    mk_look(16, "Faded", "Film", 0.68, ID, [0.88, 0.88, 0.90], [0.10, 0.10, 0.10], [0.94, 0.94, 0.94]),
    mk_look(17, "Film", "Film", 0.86, ID, [1.06, 1.04, 0.96], [0.03, 0.03, 0.05], [1.02, 1.02, 1.04]),
    simple(18, "Matte", "Film", 0.80, [0.94, 0.95, 0.94], [0.09, 0.09, 0.09]),
    // Vivid
    simple(19, "Vivid", "Vivid", 1.45, [1.06, 1.06, 1.06], [-0.02, -0.02, -0.02]),
    simple(20, "Punch", "Vivid", 1.6, [1.14, 1.14, 1.14], [-0.05, -0.05, -0.05]),
    simple(21, "Dramatic", "Vivid", 1.25, [1.24, 1.24, 1.24], [-0.10, -0.10, -0.10]),
    simple(22, "High Key", "Vivid", 1.2, [1.10, 1.10, 1.10], [0.08, 0.08, 0.08]),
    // Dream
    mk_look(23, "Dream", "Dream", 0.92, ID, [1.02, 1.02, 1.04], [0.08, 0.07, 0.10], [0.92, 0.92, 0.92]),
    simple(24, "Pastel", "Dream", 0.78, [0.92, 0.92, 0.94], [0.14, 0.13, 0.14]),
    simple(25, "Rose", "Dream", 1.0, [1.12, 0.96, 1.02], [0.05, 0.01, 0.04]),
    simple(26, "Lavender", "Dream", 1.05, [1.02, 0.94, 1.18], [0.04, 0.02, 0.06]),
    // Retro
    simple(27, "Sepia", "Retro", 0.5, [1.16, 1.0, 0.78], [0.07, 0.04, 0.02]),
    simple(28, "Retro", "Retro", 0.9, [1.14, 0.98, 0.80], [0.05, 0.03, 0.05]),
    mk_look(29, "Cyberpunk", "Retro", 1.35, [[1.06, 0.0, 0.08], [0.0, 0.94, 0.06], [0.10, 0.0, 1.12]], [1.04, 1.0, 1.06], [0.0, 0.0, 0.02], [0.96, 1.0, 0.96]),
    mk_look(30, "Teal Orange", "Retro", 1.3, [[1.08, 0.02, 0.0], [0.0, 1.0, 0.02], [0.0, 0.04, 1.08]], [1.04, 1.0, 1.04], [0.02, 0.0, 0.01], [1.0, 1.0, 1.0]),
];

pub fn look(id: u16) -> Option<&'static Look> {
    if id == 0 || id as usize > LOOKS.len() {
        None
    } else {
        Some(&LOOKS[id as usize - 1])
    }
}

/// Grade one RGB pixel (0..255 floats) and write the result back.
#[inline]
fn grade_px(l: &Look, strength: f32, c: [f32; 3]) -> [f32; 3] {
    let x = [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0];
    let luma = 0.2126 * x[0] + 0.7152 * x[1] + 0.0722 * x[2];
    let mut s = [0.0f32; 3];
    for i in 0..3 {
        s[i] = luma + (x[i] - luma) * l.sat;
    }
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let mut v = l.mix[i][0] * s[0] + l.mix[i][1] * s[1] + l.mix[i][2] * s[2];
        v = (v * l.gain[i] + l.offset[i]).clamp(0.0, 1.0);
        if (l.gamma[i] - 1.0).abs() > 0.001 {
            v = v.powf(l.gamma[i]);
        }
        out[i] = (x[i] + (v - x[i]) * strength).clamp(0.0, 1.0) * 255.0;
    }
    out
}

/// Apply a colour look to RGBA pixels. `strength` 0..1 mixes with the source.
/// Rows of `opaque_alpha_rows` may be 0 (transparent) and are left alone in RGB.
pub fn apply_filter_rgba(buf: &mut [u8], id: u16, strength: f32) {
    let Some(l) = look(id) else { return };
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.001 {
        return;
    }
    for px in buf.as_chunks_mut::<4>().0 {
        if px[3] == 0 {
            continue;
        }
        let o = grade_px(l, s, [px[0] as f32, px[1] as f32, px[2] as f32]);
        px[0] = o[0].round().clamp(0.0, 255.0) as u8;
        px[1] = o[1].round().clamp(0.0, 255.0) as u8;
        px[2] = o[2].round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..24u32 {
            for x in 0..32u32 {
                v.extend_from_slice(&[(x * 8) as u8, (y * 10 + 40) as u8, ((x + y) * 4 + 20) as u8, 255]);
            }
        }
        v
    }

    #[test]
    fn thirty_unique_looks_with_categories() {
        assert_eq!(LOOKS.len(), 30);
        let mut names: Vec<&str> = LOOKS.iter().map(|l| l.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 30);
        for l in LOOKS.iter() {
            assert!(CATEGORIES.contains(&l.cat), "bad category {}", l.cat);
        }
    }

    #[test]
    fn every_look_changes_pixels_and_strength_scales() {
        let base = sample();
        for l in LOOKS.iter() {
            let mut a = base.clone();
            apply_filter_rgba(&mut a, l.id, 1.0);
            assert_ne!(a, base, "filter {} ({}) changed nothing", l.id, l.name);
            let mut h = base.clone();
            apply_filter_rgba(&mut h, l.id, 0.5);
            assert_ne!(h, base, "filter {} at half strength changed nothing", l.id);
            assert_ne!(h, a, "filter {} half strength equals full", l.id);
            let mut z = base.clone();
            apply_filter_rgba(&mut z, l.id, 0.0);
            assert_eq!(z, base, "filter {} at zero strength changed pixels", l.id);
        }
    }
}
