//! 0.4.11 code-made sound effects. No network, no model, no sample files:
//! every effect is plain math (sines, noise, envelopes) written as 16-bit WAV.

pub const SFX_RATE: u32 = 44100;

pub struct SfxDef {
    pub name: &'static str,
    pub seconds: f32,
}

pub const SOUND_FX: [SfxDef; 10] = [
    SfxDef { name: "Whoosh", seconds: 0.55 },
    SfxDef { name: "Pop", seconds: 0.22 },
    SfxDef { name: "Click", seconds: 0.10 },
    SfxDef { name: "Riser", seconds: 0.90 },
    SfxDef { name: "Impact", seconds: 0.45 },
    SfxDef { name: "Boom", seconds: 0.70 },
    SfxDef { name: "Camera shutter", seconds: 0.26 },
    SfxDef { name: "Twinkle", seconds: 0.80 },
    SfxDef { name: "Buzzer", seconds: 0.35 },
    SfxDef { name: "Typing", seconds: 0.65 },
];

fn noise(state: &mut u32) -> f32 {
    // Simple linear congruential generator, range -1..1.
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*state >> 8) as f32 / 8388608.0) - 1.0
}

/// Stereo samples for effect `id` (index in SOUND_FX).
pub fn render(id: usize) -> Vec<f32> {
    let def = &SOUND_FX[id.min(SOUND_FX.len() - 1)];
    let n = (def.seconds * SFX_RATE as f32).round().max(16.0) as usize;
    let mut out = vec![0.0f32; n * 2];
    let mut st = 0x1234_5678u32 ^ (id as u32).wrapping_mul(2654435761);
    let mut lp = 0.0f32;
    let mut prev_noise = 0.0f32;
    let tau = std::f32::consts::TAU;
    let mut put = |i: usize, v: f32, pan: f32| {
        if i * 2 + 1 < out.len() {
            out[i * 2] += v * pan;
            out[i * 2 + 1] += v * (1.0 - pan);
        }
    };
    match id {
        0 => {
            // Whoosh: band-pass noise sweeping up then down.
            for i in 0..n {
                let t = i as f32 / n as f32;
                let nz = noise(&mut st);
                let cut = 0.05 + 0.35 * (t * std::f32::consts::PI).sin();
                lp += cut * (nz - lp);
                let hp = lp - prev_noise;
                prev_noise = lp;
                let env = (t * 7.0).min(1.0) * (1.0 - t).powf(1.6);
                put(i, hp * env * 1.8, 0.5 + 0.35 * (t * 2.0 - 1.0));
            }
        }
        1 => {
            // Pop: falling sine with a small click.
            let mut ph = 0.0f32;
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let f = 190.0 + 620.0 * (-t * 26.0).exp();
                ph += tau * f / SFX_RATE as f32;
                let env = (-t * 19.0).exp();
                let click = if i < 90 { noise(&mut st) * 0.35 * (1.0 - i as f32 / 90.0) } else { 0.0 };
                put(i, (ph.sin() * env + click) * 0.85, 0.5);
            }
        }
        2 => {
            // Click: very short bright tick.
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let env = (-t * 140.0).exp();
                let v = (tau * 2200.0 * t).sin() * 0.5 + noise(&mut st) * 0.5;
                put(i, v * env * 0.8, 0.5);
            }
        }
        3 => {
            // Riser: rising sine plus air noise.
            let mut ph = 0.0f32;
            for i in 0..n {
                let t = i as f32 / n as f32;
                let f = 180.0 * 2.0f32.powf(t * 2.4);
                ph += tau * f / SFX_RATE as f32;
                let env = (t * 3.5).min(1.0) * (1.0 - (t - 0.93).max(0.0) / 0.07).clamp(0.0, 1.0);
                let air = noise(&mut st) * 0.22 * t;
                put(i, (ph.sin() * 0.55 + air) * env, 0.5);
            }
        }
        4 => {
            // Impact: low thump with noise burst.
            let mut ph = 0.0f32;
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let f = 52.0 + 90.0 * (-t * 28.0).exp();
                ph += tau * f / SFX_RATE as f32;
                let env = (-t * 9.0).exp();
                let burst = noise(&mut st) * 0.55 * (-t * 24.0).exp();
                put(i, (ph.sin() * 0.9 + burst) * env, 0.5);
            }
        }
        5 => {
            // Boom: deep sine tail with a little rumble.
            let mut ph = 0.0f32;
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let f = 42.0 + 30.0 * (-t * 10.0).exp();
                ph += tau * f / SFX_RATE as f32;
                let env = (-t * 4.2).exp();
                lp += 0.02 * (noise(&mut st) - lp);
                put(i, (ph.sin() * 0.95 + lp * 0.6) * env, 0.5);
            }
        }
        6 => {
            // Camera shutter: two mechanical clicks with a tiny noise flap.
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let c1 = if t < 0.05 { (-t * 190.0).exp() * (tau * 1500.0 * t).sin().max(0.0) } else { 0.0 };
                let t2 = t - 0.085;
                let c2 = if (0.0..0.11).contains(&t2) {
                    (-t2 * 75.0).exp() * (noise(&mut st) * 0.6 + (tau * 850.0 * t2).sin() * 0.4)
                } else {
                    0.0
                };
                put(i, (c1 + c2) * 0.85, 0.5);
            }
        }
        7 => {
            // Twinkle: little bell arpeggio.
            let notes = [1568.0f32, 2093.0, 2637.0, 3136.0, 3951.0];
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let mut v = 0.0f32;
                for (k, f) in notes.iter().enumerate() {
                    let s = t - k as f32 * 0.09;
                    if s >= 0.0 {
                        let env = (-s * 9.0).exp();
                        v += ((tau * *f * s).sin() + 0.35 * (tau * *f * 2.01 * s).sin()) * env * 0.28;
                    }
                }
                put(i, v, 0.5 + 0.18 * (t * 5.0).sin());
            }
        }
        8 => {
            // Buzzer: low square-ish tone with wobble.
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let f = 128.0 + 6.0 * (t * 34.0).sin();
                let ph = (tau * f * t).fract();
                let sq = if ph < 0.45 { 1.0 } else { -1.0 };
                let env = (t * 40.0).min(1.0) * (1.0 - (t - 0.30).max(0.0) / 0.05).clamp(0.0, 1.0);
                put(i, (sq * 0.35 + (tau * f * 0.5 * t).sin() * 0.2) * env, 0.5);
            }
        }
        _ => {
            // Typing: five short key clicks.
            let hits = [0.0f32, 0.11, 0.23, 0.36, 0.50];
            for i in 0..n {
                let t = i as f32 / SFX_RATE as f32;
                let mut v = 0.0f32;
                for (k, h) in hits.iter().enumerate() {
                    let s = t - h;
                    if (0.0..0.03).contains(&s) {
                        let env = (-s * 150.0).exp();
                        let tone = (tau * (1400.0 + k as f32 * 170.0) * s).sin() * 0.4;
                        v += (tone + noise(&mut st) * 0.6) * env * 0.55;
                    }
                }
                put(i, v, 0.5);
            }
        }
    }
    // Soft limiter so the clips stay clean.
    for v in out.iter_mut() {
        *v = v.clamp(-0.95, 0.95);
    }
    out
}

/// Write stereo f32 samples as a 16-bit PCM WAV file.
pub fn save_wav(path: &std::path::Path, samples: &[f32]) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("Could not create sound folder: {e}"))?;
    }
    let data_len = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_len as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&SFX_RATE.to_le_bytes());
    buf.extend_from_slice(&(SFX_RATE * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        buf.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, buf).map_err(|e| format!("Could not write sound file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sound_effects_make_clean_wav_files() {
        let dir = std::env::temp_dir().join("dogcut-sfx-test");
        for (i, def) in SOUND_FX.iter().enumerate() {
            let samples = render(i);
            assert!(samples.len() > 2000, "{} too short", def.name);
            let peak = samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.1 && peak <= 1.0, "{} peak {peak}", def.name);
            let path = dir.join(format!("fx-{i}.wav"));
            save_wav(&path, &samples).unwrap();
            let wav = crate::audio::PcmWav::open(&path).unwrap();
            assert_eq!(wav.channels, 2);
            assert_eq!(wav.sample_rate, SFX_RATE);
            assert_eq!(wav.frames as usize, samples.len() / 2);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
