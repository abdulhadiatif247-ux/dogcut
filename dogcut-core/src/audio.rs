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

pub type AudioBank = HashMap<u64, Arc<PcmWav>>;

#[derive(Clone)]
pub struct MixClip {
    pub wav: Arc<PcmWav>,
    pub start: f64,
    pub in_point: f64,
    pub duration: f64,
    pub volume: f32,
    pub speed: f32,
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
        for track in &project.tracks {
            if track.kind != TrackKind::Audio && track.kind != TrackKind::Video {
                continue;
            }
            for clip in &track.clips {
                if clip.volume <= 0.0001 {
                    continue;
                }
                if let Some(wav) = bank.get(&clip.asset_id) {
                    clips.push(MixClip {
                        wav: wav.clone(),
                        start: clip.start,
                        in_point: clip.in_point,
                        duration: clip.duration,
                        volume: clip.volume.clamp(0.0, 2.0),
                        speed: clip.speed.clamp(0.1, 8.0),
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
        for c in &self.clips {
            if t < c.start || t >= c.start + c.duration {
                continue;
            }
            let local = c.in_point + (t - c.start) * c.speed as f64;
            let src_frame = (local * c.wav.sample_rate as f64) as i64;
            left += c.wav.sample(src_frame, 0) * c.volume;
            right += c.wav.sample(src_frame, 1) * c.volume;
        }
        self.sample_pos += 2;
        // A soft limiter keeps a busy mix from clipping harshly.
        (soft_limit(left), soft_limit(right))
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    if x > 1.0 {
        1.0
    } else if x < -1.0 {
        -1.0
    } else {
        x
    }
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
            let loud = i < 24000 || i >= 48000;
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
}
