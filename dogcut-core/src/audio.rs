use crate::model::{Project, TrackKind};
use memmap2::Mmap;
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

pub const MIX_RATE: u32 = 48_000;

/// A memory-mapped 16-bit PCM WAV file. Only the pages we read stay in RAM.
pub struct PcmWav {
    pub mmap: Mmap,
    pub data_offset: usize,
    pub data_len: usize,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: u16,
    pub frames: u64,
}

impl PcmWav {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Audio cache missing: {e}"))?;
        let mmap = unsafe { Mmap::map(&file) }.map_err(|e| format!("Could not map audio: {e}"))?;
        let data = &mmap[..];
        if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
            return Err("Audio cache is not a WAV file.".into());
        }
        let mut fmt: Option<(u16, u16, u32, u16)> = None;
        let mut data_chunk: Option<(usize, usize)> = None;
        let mut pos = 12usize;
        while pos + 8 <= data.len() {
            let id = &data[pos..pos + 4];
            let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
            let body = pos + 8;
            if id == b"fmt " && size >= 16 && body + 16 <= data.len() {
                let format = u16::from_le_bytes([data[body], data[body + 1]]);
                let channels = u16::from_le_bytes([data[body + 2], data[body + 3]]);
                let rate = u32::from_le_bytes([data[body + 4], data[body + 5], data[body + 6], data[body + 7]]);
                let bits = u16::from_le_bytes([data[body + 14], data[body + 15]]);
                fmt = Some((format, channels, rate, bits));
            } else if id == b"data" {
                let len = size.min(data.len().saturating_sub(body));
                data_chunk = Some((body, len));
            }
            pos = body.saturating_add(size).saturating_add(size & 1);
        }
        let (format, channels, sample_rate, bits) = fmt.ok_or("Audio cache has no format chunk.")?;
        let (data_offset, data_len) = data_chunk.ok_or("Audio cache has no audio data.")?;
        if format != 1 || bits != 16 || channels == 0 || sample_rate == 0 {
            return Err("Audio cache is not 16-bit PCM.".into());
        }
        let frames = (data_len / (2 * channels as usize)) as u64;
        Ok(Self {
            mmap,
            data_offset,
            data_len,
            sample_rate,
            channels,
            bits,
            frames,
        })
    }

    #[inline]
    pub fn sample(&self, frame: i64, channel: u16) -> f32 {
        if frame < 0 || frame as u64 >= self.frames {
            return 0.0;
        }
        let c = channel.min(self.channels.saturating_sub(1)) as usize;
        let idx = self.data_offset + ((frame as usize) * self.channels as usize + c) * 2;
        if idx + 2 > self.mmap.len() {
            return 0.0;
        }
        let v = i16::from_le_bytes([self.mmap[idx], self.mmap[idx + 1]]);
        v as f32 / 32768.0
    }
}

/// 0.4.15 Real waveform for the timeline: peak amplitude (0..1) for `buckets`
/// equal time slices across the whole file. Plain maths on the memory-mapped
/// PCM. Long files read at most about 48 frames per bucket.
pub fn waveform_peaks(wav: &PcmWav, buckets: usize) -> Vec<f32> {
    let buckets = buckets.max(1);
    let frames = wav.frames as i64;
    if frames <= 0 {
        return vec![0.0; buckets];
    }
    let mut peaks = vec![0.0f32; buckets];
    let step = (frames / (buckets as i64 * 48)).max(1);
    for (b, peak) in peaks.iter_mut().enumerate() {
        let f0 = b as i64 * frames / buckets as i64;
        let f1 = (((b as i64 + 1) * frames / buckets as i64).max(f0 + 1)).min(frames);
        let mut f = f0;
        let mut m = 0.0f32;
        while f < f1 {
            let mut v = wav.sample(f, 0).abs();
            if wav.channels > 1 {
                v = v.max(wav.sample(f, 1).abs());
            }
            if v > m {
                m = v;
            }
            f += step;
        }
        *peak = m.min(1.0);
    }
    peaks
}

/// 0.4.12 Detect beats with plain math: short-time energy at 10 ms hops,
/// positive energy change (onset), local peak pick with a minimum gap.
/// Returns times in source seconds inside `from..to`.
pub fn detect_beats(wav: &PcmWav, from: f64, to: f64) -> Vec<f64> {
    let sr = wav.sample_rate as f64;
    let hop = ((sr * 0.01).round() as i64).max(1);
    let from = from.max(0.0);
    let to = to.min(wav.frames as f64 / sr);
    let start = (from * sr) as i64;
    let end = ((to * sr) as i64).min(wav.frames as i64);
    if end - start < hop * 8 {
        return Vec::new();
    }
    let n = ((end - start) / hop) as usize;
    let mut energy = Vec::with_capacity(n);
    for i in 0..n {
        let s0 = start + i as i64 * hop;
        let mut sum = 0.0f64;
        let step = (hop / 64).max(1);
        let mut k = 0i64;
        while k < hop {
            let f = s0 + k;
            let mut v = wav.sample(f, 0) as f64;
            if wav.channels > 1 {
                v = (v + wav.sample(f, 1) as f64) * 0.5;
            }
            sum += v * v;
            k += step;
        }
        let cnt = ((hop + step - 1) / step).max(1) as f64;
        energy.push(sum / cnt);
    }
    // Onset strength: positive change of log energy.
    let mut flux = vec![0.0f64; n];
    for i in 1..n {
        let a = energy[i].max(1e-9).ln();
        let b = energy[i - 1].max(1e-9).ln();
        flux[i] = (a - b).max(0.0);
    }
    let mean = flux.iter().sum::<f64>() / n as f64;
    let mut out = Vec::new();
    let mut last = -(hop as f64) * 100.0;
    let win = 16usize;
    for i in 2..n.saturating_sub(2) {
        let lo = i.saturating_sub(win);
        let hi = (i + win + 1).min(n);
        let local = flux[lo..hi].iter().sum::<f64>() / (hi - lo) as f64;
        let f = flux[i];
        if f <= 0.02 || f < local * 1.5 + mean * 0.2 {
            continue;
        }
        // Local maximum in +-5 hops (50 ms).
        let l = i.saturating_sub(5);
        let h = (i + 6).min(n);
        if (l..h).any(|j| flux[j] > f) {
            continue;
        }
        let t = (start as f64 + i as f64 * hop as f64) / sr;
        if t >= from && t <= to && (t - last) >= 0.18 {
            out.push(t);
            last = t;
        }
    }
    out
}

pub type AudioBank = HashMap<u64, Arc<PcmWav>>;

/// Per-clip preview audio effect state (plain one-pole filters + delay).
#[derive(Clone)]
pub struct AudioFx {
    lp_nr: [f32; 2],
    lp_bass: [f32; 2],
    lp_tr: [f32; 2],
    lp_vlo: [f32; 2],
    lp_vhi: [f32; 2],
    delay: Vec<[f32; 2]>,
    dpos: usize,
}

impl Default for AudioFx {
    fn default() -> Self {
        Self {
            lp_nr: [0.0; 2],
            lp_bass: [0.0; 2],
            lp_tr: [0.0; 2],
            lp_vlo: [0.0; 2],
            lp_vhi: [0.0; 2],
            delay: vec![[0.0; 2]; 2880],
            dpos: 0,
        }
    }
}

/// Peak gain for Normalize: bring the loudest sample to about -1 dB.
/// Plain math on the PCM samples, same idea in preview and export.
pub fn normalize_gain_for(wav: &PcmWav) -> f32 {
    if wav.frames == 0 {
        return 1.0;
    }
    let step = (wav.frames / 24000).max(1);
    let mut peak = 0.0f32;
    let mut f = 0i64;
    while f < wav.frames as i64 {
        peak = peak.max(wav.sample(f, 0).abs()).max(wav.sample(f, 1).abs());
        f += step as i64;
    }
    if peak < 0.02 {
        return 1.0;
    }
    (0.9 / peak).clamp(0.25, 4.0)
}

#[derive(Clone)]
pub struct MixClip {
    pub wav: Arc<PcmWav>,
    pub start: f64,
    pub in_point: f64,
    pub duration: f64,
    pub volume: f32,
    pub speed: f32,
    // 0.3.2 speed curve + audio effects.
    pub curve: u8,
    pub ramp: f32,
    /// 0.4.8 speed curve weights (eight timeline slices, average 1.0).
    pub weights: [f32; 8],
    pub span: f64,
    pub pitch_speed: bool,
    /// Reverse the clip's own audio.
    pub reverse: bool,
    pub audio_fade_in: f32,
    pub audio_fade_out: f32,
    pub nr: f32,
    pub voice: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    /// Gain that brings the clip peak near -1 dB when Normalize is on.
    pub normalize_gain: f32,
    pub reverb: f32,
    pub fx: AudioFx,
    /// Volume keyframes (local seconds, linear gain), sorted by time.
    pub keys: Vec<(f64, f32)>,
    /// Ducking: drop to 25 percent while a voice clip plays.
    pub duck: bool,
    /// Timeline spans of voice clips that duck this clip.
    pub duck_spans: Vec<(f64, f64)>,
}

impl MixClip {
    /// Source offset in seconds for a local timeline time.
    fn source_offset(&self, local: f64) -> f64 {
        if self.curve == 0 {
            return local * self.speed as f64;
        }
        let u = (local / self.duration.max(0.0001)).clamp(0.0, 1.0) as f32;
        let frac = crate::tools::weights_fraction_at(&self.weights, u);
        frac as f64 * self.span
    }

    /// Pitch-preserving preview read: overlapping Hann grains read the source
    /// at 1x around the speed-mapped position (cheap granular stretch).
    fn granular_sample(&self, local: f64) -> (f32, f32) {
        let n = (local.max(0.0) * MIX_RATE as f64) as i64;
        const H: i64 = 1024;
        const N: f64 = 2048.0;
        let g = n / H;
        let rate = self.wav.sample_rate as f64;
        let mut out = (0.0f32, 0.0f32);
        for k in [g, g - 1] {
            if k < 0 {
                continue;
            }
            let start_out = k * H;
            let center_local = (start_out as f64 + N * 0.5) / MIX_RATE as f64;
            if center_local > self.duration {
                continue;
            }
            let center_src = (self.in_point + self.source_offset(center_local)) * rate;
            let src_start = center_src.round() as i64 - (N as i64) / 2 + H - H;
            let age = n - start_out;
            if age < 0 || age >= N as i64 {
                continue;
            }
            let win = 0.5 * (1.0 - (2.0 * std::f64::consts::PI * age as f64 / N).cos());
            let f = (src_start + age) as f64;
            let l = self.wav.sample(f.floor() as i64, 0);
            let r = self.wav.sample(f.floor() as i64, 1);
            out.0 += l * win as f32;
            out.1 += r * win as f32;
        }
        out
    }

    fn apply_fx(&mut self, mut l: f32, mut r: f32, local: f64) -> (f32, f32) {
        let rate = MIX_RATE as f32;
        let coef = |fc: f32| 1.0 - (-2.0 * std::f32::consts::PI * fc / rate).exp();
        let nr = self.nr.clamp(0.0, 1.0);
        if nr > 0.001 {
            let a = coef(4200.0);
            for (i, v) in [l, r].iter().enumerate() {
                self.fx.lp_nr[i] += a * (*v - self.fx.lp_nr[i]);
            }
            l = l * (1.0 - nr) + self.fx.lp_nr[0] * nr;
            r = r * (1.0 - nr) + self.fx.lp_nr[1] * nr;
        }
        let voice = self.voice.clamp(0.0, 1.0);
        if voice > 0.001 {
            let a_lo = coef(300.0);
            let a_hi = coef(4200.0);
            for (i, v) in [l, r].iter().enumerate() {
                self.fx.lp_vlo[i] += a_lo * (*v - self.fx.lp_vlo[i]);
                self.fx.lp_vhi[i] += a_hi * (*v - self.fx.lp_vhi[i]);
            }
            l += voice * (self.fx.lp_vhi[0] - self.fx.lp_vlo[0]) * 2.4;
            r += voice * (self.fx.lp_vhi[1] - self.fx.lp_vlo[1]) * 2.4;
        }
        let bass = self.bass.clamp(0.0, 1.0);
        if bass > 0.001 {
            let a = coef(180.0);
            for (i, v) in [l, r].iter().enumerate() {
                self.fx.lp_bass[i] += a * (*v - self.fx.lp_bass[i]);
            }
            l += bass * self.fx.lp_bass[0] * 2.6;
            r += bass * self.fx.lp_bass[1] * 2.6;
        }
        let treble = self.treble.clamp(0.0, 1.0);
        if treble > 0.001 {
            let a = coef(3000.0);
            for (i, v) in [l, r].iter().enumerate() {
                self.fx.lp_tr[i] += a * (*v - self.fx.lp_tr[i]);
            }
            l += treble * (l - self.fx.lp_tr[0]) * 2.0;
            r += treble * (r - self.fx.lp_tr[1]) * 2.0;
        }
        let mid = self.mid.clamp(0.0, 1.0);
        if mid > 0.001 {
            // Mid band: difference between a 400 Hz and a 3 kHz low-pass.
            let a_lo = coef(400.0);
            let a_hi = coef(3000.0);
            for (i, v) in [l, r].iter().enumerate() {
                self.fx.lp_vlo[i] += a_lo * (*v - self.fx.lp_vlo[i]);
                self.fx.lp_vhi[i] += a_hi * (*v - self.fx.lp_vhi[i]);
            }
            l += mid * (self.fx.lp_vhi[0] - self.fx.lp_vlo[0]) * 2.2;
            r += mid * (self.fx.lp_vhi[1] - self.fx.lp_vlo[1]) * 2.2;
        }
        let rev = self.reverb.clamp(0.0, 1.0);
        if rev > 0.001 {
            let len = self.fx.delay.len();
            let wet = self.fx.delay[self.fx.dpos];
            let fb = 0.25 + rev * 0.45;
            self.fx.delay[self.fx.dpos] = [l + wet[0] * fb, r + wet[1] * fb];
            self.fx.dpos = (self.fx.dpos + 1) % len;
            l += wet[0] * rev * 0.9;
            r += wet[1] * rev * 0.9;
        }
        let gain = self.gain_at(local) * self.normalize_gain;
        (l * gain, r * gain)
    }

    /// Linear gain at `local` seconds: volume keyframes, fades and Ducking.
    fn gain_at(&self, local: f64) -> f32 {
        let mut gain = if self.keys.is_empty() {
            self.volume
        } else if local <= self.keys[0].0 {
            self.keys[0].1
        } else if local >= self.keys[self.keys.len() - 1].0 {
            self.keys[self.keys.len() - 1].1
        } else {
            let mut g = self.keys[self.keys.len() - 1].1;
            for w in self.keys.windows(2) {
                let (a, b) = (w[0], w[1]);
                if local >= a.0 && local <= b.0 {
                    let span = (b.0 - a.0).max(1e-9);
                    let u = ((local - a.0) / span) as f32;
                    g = a.1 + (b.1 - a.1) * u;
                    break;
                }
            }
            g
        };
        if self.duck {
            let t = self.start + local;
            if self.duck_spans.iter().any(|(s, e)| t >= *s && t < *e) {
                gain *= 0.25;
            }
        }
        let remaining = self.duration - local;
        if self.audio_fade_in > 0.001 && local < self.audio_fade_in as f64 {
            gain *= (local / self.audio_fade_in as f64).clamp(0.0, 1.0) as f32;
        }
        if self.audio_fade_out > 0.001 && remaining < self.audio_fade_out as f64 {
            gain *= (remaining / self.audio_fade_out as f64).clamp(0.0, 1.0) as f32;
        }
        gain
    }
}

/// Streaming timeline mixer. It produces 48 kHz stereo samples on demand.
pub struct TimelineAudio {
    pub clips: Vec<MixClip>,
    pub total_frames: u64,
    pub sample_pos: u64,
}

impl TimelineAudio {
    pub fn from_project(project: &Project, bank: &AudioBank) -> Self {
        let mut clips = Vec::new();
        // Voice clips make ducked music clips quieter.
        let mut voice_spans: Vec<(f64, f64)> = Vec::new();
        let any_solo = project.tracks.iter().any(|t| t.solo && !t.hidden && !t.muted);
        let master = project.master_volume.clamp(0.0, 2.0);
        for track in &project.tracks {
            if track.hidden || track.muted || (any_solo && !track.solo) {
                continue;
            }
            for clip in &track.clips {
                if clip.muted || clip.volume <= 0.0001 {
                    continue;
                }
                if let Some(asset) = project.asset(clip.asset_id) {
                    if asset.kind != TrackKind::Video && asset.kind != TrackKind::Audio {
                        continue;
                    }
                    if crate::model::is_voice_clip(&asset.name, clip.voice_boost) {
                        voice_spans.push((clip.start, clip.start + clip.duration));
                    }
                }
            }
        }
        for track in &project.tracks {
            if track.kind != TrackKind::Audio && track.kind != TrackKind::Video {
                continue;
            }
            if track.hidden || track.muted || (any_solo && !track.solo) {
                continue;
            }
            let gain = track.volume.clamp(0.0, 2.0) * master;
            for clip in &track.clips {
                if clip.muted || (clip.volume <= 0.0001 && clip.keyframes.is_empty()) {
                    continue;
                }
                if let Some(wav) = bank.get(&clip.asset_id) {
                    let speed = clip.speed.clamp(0.05, 10.0);
                    let fx = AudioFx {
                        delay: vec![[0.0; 2]; 2880],
                        ..AudioFx::default()
                    };
                    clips.push(MixClip {
                        wav: wav.clone(),
                        start: clip.start,
                        in_point: clip.in_point,
                        duration: clip.duration,
                        volume: (clip.volume * gain).clamp(0.0, 4.0),
                        speed,
                        curve: clip.speed_curve,
                        ramp: clip.speed_ramp,
                        weights: crate::tools::clip_curve_weights(clip),
                        span: clip.source_span(),
                        pitch_speed: clip.pitch_speed,
                        reverse: clip.reverse,
                        audio_fade_in: clip.audio_fade_in.max(clip.fade_in).min(clip.duration as f32 * 0.45),
                        audio_fade_out: clip.audio_fade_out.max(clip.fade_out).min(clip.duration as f32 * 0.45),
                        nr: clip.nr_amount,
                        voice: clip.voice_boost,
                        bass: clip.bass,
                        mid: clip.eq_mid,
                        treble: clip.treble,
                        normalize_gain: if clip.normalize {
                            normalize_gain_for(wav)
                        } else {
                            1.0
                        },
                        reverb: clip.reverb,
                        fx,
                        keys: {
                            let mut k: Vec<(f64, f32)> = clip
                                .keyframes
                                .iter()
                                .map(|k| (k.time, (k.volume * gain).clamp(0.0, 4.0)))
                                .collect();
                            k.sort_by(|a, b| a.0.total_cmp(&b.0));
                            k
                        },
                        duck: clip.duck,
                        duck_spans: {
                            let mut spans: Vec<(f64, f64)> = voice_spans
                                .iter()
                                .copied()
                                .filter(|(s, e)| !(*s >= clip.start - 1e-6 && *e <= clip.start + clip.duration + 1e-6 && (*e - *s - clip.duration).abs() < 1e-3))
                                .collect();
                            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                            spans
                        },
                    });
                }
            }
        }
        let total_frames = (project.total_duration().max(0.0) * MIX_RATE as f64).ceil() as u64;
        Self {
            clips,
            total_frames,
            sample_pos: 0,
        }
    }

    pub fn seek(&mut self, seconds: f64) {
        self.sample_pos = (seconds.max(0.0) * MIX_RATE as f64) as u64 * 2;
    }

    pub fn total_samples(&self) -> u64 {
        self.total_frames * 2
    }

    pub fn next_stereo(&mut self) -> (f32, f32) {
        if self.sample_pos >= self.total_samples() {
            return (0.0, 0.0);
        }
        let frame = self.sample_pos / 2;
        let t = frame as f64 / MIX_RATE as f64;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        for c in &mut self.clips {
            if t < c.start || t >= c.start + c.duration {
                continue;
            }
            let local = t - c.start;
            let (mut l, mut r) = if !c.reverse && ((!c.pitch_speed && (c.speed - 1.0).abs() > 0.001) || (c.curve != 0 && !c.pitch_speed)) {
                c.granular_sample(local)
            } else {
                let src_local = c.source_offset(local);
                let src_local = if c.reverse {
                    (c.span - src_local).clamp(0.0, c.span)
                } else {
                    src_local
                };
                let sf = ((c.in_point + src_local) * c.wav.sample_rate as f64) as i64;
                (c.wav.sample(sf, 0), c.wav.sample(sf, 1))
            };
            let (l2, r2) = c.apply_fx(l, r, local);
            l = l2;
            r = r2;
            left += l;
            right += r;
        }
        self.sample_pos += 2;
        // A soft limiter keeps a busy mix from clipping harshly.
        (soft_limit(left), soft_limit(right))
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    x.clamp(-1.0, 1.0)
}

/// Find the parts of a source range that are louder than `threshold_db`.
/// Uses 50 ms loudness windows and closes gaps shorter than 0.12 s. Plain RMS
/// math, no model.
pub fn find_sound_segments(
    wav: &PcmWav,
    start: f64,
    end: f64,
    threshold_db: f32,
) -> Vec<(f64, f64)> {
    let rate = wav.sample_rate.max(1) as f64;
    let f0 = (start.max(0.0) * rate).round() as i64;
    let f1 = (end * rate).round().max(0.0) as i64;
    let f1 = f1.min(wav.frames as i64);
    if f1 <= f0 {
        return Vec::new();
    }
    let win = ((rate * 0.05).round() as i64).max(1);
    let threshold = 10f32.powf(threshold_db.clamp(-80.0, 0.0) / 20.0);
    let channels = wav.channels;
    let mut segments: Vec<(f64, f64)> = Vec::new();
    let mut cur: Option<(f64, f64)> = None;
    let mut pos = f0;
    while pos < f1 {
        let next = (pos + win).min(f1);
        let mut sum = 0.0f64;
        let mut count = 0u64;
        for frame in pos..next {
            for ch in 0..channels {
                let s = wav.sample(frame, ch) as f64;
                sum += s * s;
                count += 1;
            }
        }
        let rms = if count > 0 { (sum / count as f64).sqrt() as f32 } else { 0.0 };
        let loud = rms >= threshold;
        let ws = pos as f64 / rate;
        let we = next as f64 / rate;
        if loud {
            let merge = cur.as_ref().map(|(_, e)| ws - *e <= 0.12).unwrap_or(false);
            if merge {
                if let Some(c) = cur.as_mut() {
                    c.1 = we;
                }
            } else {
                if let Some(done) = cur.take() {
                    if done.1 - done.0 >= 0.04 {
                        segments.push(done);
                    }
                }
                cur = Some((ws, we));
            }
        }
        pos = next;
    }
    if let Some(done) = cur {
        if done.1 - done.0 >= 0.04 {
            segments.push(done);
        }
    }
    segments
}

/// 0.4.10 mixer: live level (0..1) of one track at `time`, after its volume.
pub fn track_level(project: &Project, bank: &AudioBank, ti: usize, time: f64) -> f32 {
    let Some(track) = project.tracks.get(ti) else { return 0.0 };
    if track.hidden || track.muted {
        return 0.0;
    }
    let any_solo = project.tracks.iter().any(|t| t.solo && !t.hidden && !t.muted);
    if any_solo && !track.solo {
        return 0.0;
    }
    let mut peak = 0.0f32;
    for clip in &track.clips {
        if time < clip.start || time >= clip.end() || clip.muted {
            continue;
        }
        let Some(wav) = bank.get(&clip.asset_id) else { continue };
        let sf = ((clip.in_point + (time - clip.start) * clip.speed as f64) * wav.sample_rate as f64) as i64;
        let v = wav.sample(sf, 0).abs().max(wav.sample(sf, 1).abs());
        peak = peak.max(v * clip.volume * track.volume);
    }
    (peak * project.master_volume.clamp(0.0, 2.0)).clamp(0.0, 1.0)
}

/// 0.4.10 mixer: approximate loudness in LUFS around `time` using a short
/// plain RMS window of the full mix (with track, solo, mute and master gains).
pub fn master_lufs(project: &Project, bank: &AudioBank, time: f64) -> f32 {
    let mut mix = TimelineAudio::from_project(project, bank);
    let start = (time.max(0.0) - 0.05).max(0.0);
    mix.seek(start);
    let frames = (MIX_RATE as usize / 10).max(480);
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for _ in 0..frames {
        let (l, r) = mix.next_stereo();
        let m = (l as f64 + r as f64) * 0.5;
        sum += m * m;
        n += 1;
    }
    if n == 0 {
        return -60.0;
    }
    let ms = (sum / n as f64).max(1e-10);
    let lufs = -0.691 + 10.0 * ms.log10();
    (lufs as f32).clamp(-60.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_wav() -> Arc<PcmWav> {
        // 0.1 s of stereo 48 kHz PCM: left = +0.5, right = -0.5.
        let frames = 4800u32;
        let data_len = frames * 4;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&48000u32.to_le_bytes());
        b.extend_from_slice(&(48000u32 * 4).to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        for _ in 0..frames {
            b.extend_from_slice(&16384i16.to_le_bytes());
            b.extend_from_slice(&(-16384i16).to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("dogcut-audio-test-{}.wav", std::process::id()));
        let mut file = std::fs::File::create(&path).unwrap();
        use std::io::Write;
        file.write_all(&b).unwrap();
        drop(file);
        Arc::new(PcmWav::open(&path).unwrap())
    }

    #[test]
    fn silence_windows_find_loud_parts() {
        // 48 kHz stereo: 0.5 s tone, 0.5 s silence, 0.5 s tone.
        let frames = 24000usize * 3;
        let data_len = frames * 4;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&48000u32.to_le_bytes());
        b.extend_from_slice(&(48000u32 * 4).to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data_len as u32).to_le_bytes());
        for i in 0..frames {
            let loud = !(24000..48000).contains(&i);
            let v: i16 = if loud { 16000 } else { 0 };
            b.extend_from_slice(&v.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("dogcut-silence-test-{}.wav", std::process::id()));
        std::fs::write(&path, &b).unwrap();
        let wav = PcmWav::open(&path).unwrap();
        let segs = find_sound_segments(&wav, 0.0, 1.5, -40.0);
        let _ = std::fs::remove_file(&path);
        assert_eq!(segs.len(), 2, "segments: {segs:?}");
        assert!((segs[0].0 - 0.0).abs() < 0.06);
        assert!((segs[0].1 - 0.5).abs() < 0.06);
        assert!((segs[1].0 - 1.0).abs() < 0.06);
        assert!((segs[1].1 - 1.5).abs() < 0.06);
    }

    #[test]
    fn mixes_with_gain() {
        let wav = test_wav();
        let mut mix = TimelineAudio {
            clips: vec![MixClip {
                wav,
                start: 0.0,
                in_point: 0.0,
                duration: 0.1,
                volume: 0.5,
                speed: 1.0,
                curve: 0,
                ramp: 0.0,
                weights: [1.0; 8],
                span: 0.1,
                pitch_speed: true,
                reverse: false,
                audio_fade_in: 0.0,
                audio_fade_out: 0.0,
                nr: 0.0,
                voice: 0.0,
                bass: 0.0,
                mid: 0.0,
                treble: 0.0,
                normalize_gain: 1.0,
                reverb: 0.0,
                fx: AudioFx::default(),
                keys: Vec::new(),
                duck: false,
                duck_spans: Vec::new(),
            }],
            total_frames: 4800,
            sample_pos: 0,
        };
        let (l, r) = mix.next_stereo();
        assert!((l - 0.25).abs() < 0.01);
        assert!((r + 0.25).abs() < 0.01);
        let _ = std::fs::remove_file(
            std::env::temp_dir().join(format!("dogcut-audio-test-{}.wav", std::process::id())),
        );
    }

    #[test]
    fn volume_keyframes_and_ducking_set_the_gain() {
        let wav = test_wav();
        let mut c = MixClip {
            wav,
            start: 2.0,
            in_point: 0.0,
            duration: 4.0,
            volume: 1.0,
            speed: 1.0,
            curve: 0,
            ramp: 0.0,
            weights: [1.0; 8],
            span: 4.0,
            pitch_speed: true,
            reverse: false,
            audio_fade_in: 0.0,
            audio_fade_out: 0.0,
            nr: 0.0,
            voice: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            normalize_gain: 1.0,
            reverb: 0.0,
            fx: AudioFx::default(),
            keys: vec![(0.0, 0.2), (2.0, 1.0), (4.0, 0.4)],
            duck: true,
            duck_spans: vec![(3.0, 4.0)],
        };
        assert!((c.gain_at(0.0) - 0.2).abs() < 1e-4);
        assert!((c.gain_at(0.5) - 0.4).abs() < 1e-4);
        assert!((c.gain_at(0.9) - 0.56).abs() < 1e-4);
        // Ducked to 25 percent while a voice clip plays from 3.0 to 4.0
        // (local 1.0 to 2.0 because the clip starts at 2.0).
        assert!((c.gain_at(1.5) - 0.8 * 0.25).abs() < 1e-4);
        assert!((c.gain_at(2.5) - 0.85).abs() < 1e-4);
        c.duck = false;
        assert!((c.gain_at(1.5) - 0.8).abs() < 1e-4);
        c.keys.clear();
        c.volume = 0.8;
        assert!((c.gain_at(1.5) - 0.8).abs() < 1e-4);
    }
}


#[cfg(test)]
mod beat_tests {
    use super::*;

    fn click_wav(path: &Path, rate: u32, secs: f64, clicks: &[f64]) {
        let n = (rate as f64 * secs) as usize;
        let mut data = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f64 / rate as f64;
            let near = clicks.iter().any(|&c| t >= c && t < c + 0.03);
            let v = if near { 0.8 } else { 0.0 };
            data.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
        }
        let mut buf = Vec::new();
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&rate.to_le_bytes());
        buf.extend_from_slice(&(rate * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(&data);
        std::fs::write(path, buf).unwrap();
    }

    #[test]
    fn detects_clicks_as_beats() {
        let dir = std::env::temp_dir().join(format!("dogcut-beat-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("clicks.wav");
        let clicks = [0.5, 1.0, 1.5, 2.0, 2.5];
        click_wav(&path, 8000, 3.0, &clicks);
        let wav = PcmWav::open(&path).unwrap();
        let beats = detect_beats(&wav, 0.0, 3.0);
        assert!(beats.len() >= 4 && beats.len() <= 8, "beats: {beats:?}");
        for &c in &clicks {
            assert!(beats.iter().any(|&b| (b - c).abs() < 0.08), "missed click {c}: {beats:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn waveform_peaks_follow_loud_and_quiet_parts() {
        let dir = std::env::temp_dir().join(format!("dogcut-wave-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("waves.wav");
        // Two loud clicks at 0.5 s and 2.0 s, silence elsewhere.
        click_wav(&path, 8000, 3.0, &[0.5, 2.0]);
        let wav = PcmWav::open(&path).unwrap();
        let peaks = waveform_peaks(&wav, 30);
        assert_eq!(peaks.len(), 30);
        // 0.1 s per bucket: bucket 5 covers the first click, 20 the second.
        assert!(peaks[5] > 0.6, "loud click peak missing: {}", peaks[5]);
        assert!(peaks[20] > 0.6, "second click peak missing: {}", peaks[20]);
        // Quiet bucket between the clicks stays low.
        assert!(peaks[12] < 0.05, "quiet part too loud: {}", peaks[12]);
        assert!(peaks.iter().all(|p| (0.0..=1.0).contains(p)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
