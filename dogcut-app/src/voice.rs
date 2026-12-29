//! 0.4.9 voiceover recorder. Records the Windows default microphone into a
//! 16-bit mono WAV file and shows a live level while recording. Plain audio
//! capture only: no speech model, no network.

#[cfg(windows)]
mod imp {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::fs::File;
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    pub struct Recorder {
        stream: cpal::Stream,
        samples: Arc<Mutex<Vec<f32>>>,
        level: Arc<Mutex<f32>>,
        rate: u32,
    }

    pub fn start() -> Result<Recorder, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "No microphone was found. Plug in a microphone and try again.".to_string())?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("The microphone is not ready: {e}"))?;
        let rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::with_capacity(rate as usize * 20)));
        let level: Arc<Mutex<f32>> = Arc::new(Mutex::new(0.0));
        let cfg: cpal::StreamConfig = supported.clone().into();
        let s2 = samples.clone();
        let l2 = level.clone();
        let push_mono = move |buf: &[f32]| {
            if let Ok(mut v) = s2.lock() {
                let mut peak = 0.0f32;
                let ch = channels.max(1);
                for frame in buf.chunks(ch) {
                    let mut sum = 0.0f32;
                    for &x in frame {
                        sum += x;
                    }
                    let m = (sum / ch as f32).clamp(-1.0, 1.0);
                    peak = peak.max(m.abs());
                    v.push(m);
                }
                if let Ok(mut lv) = l2.lock() {
                    *lv = (*lv * 0.65 + (peak * 3.5).min(1.0) * 0.35).clamp(0.0, 1.0);
                }
            }
        };
        let err_fn = |_e| {};
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => {
                let pm = push_mono.clone();
                device.build_input_stream(
                    &cfg,
                    move |data: &[f32], _: &cpal::InputCallbackInfo| pm(data),
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let pm = push_mono.clone();
                let mut tmp: Vec<f32> = Vec::new();
                device.build_input_stream(
                    &cfg,
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        tmp.clear();
                        tmp.extend(data.iter().map(|&x| x as f32 / 32768.0));
                        pm(&tmp);
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let pm = push_mono.clone();
                let mut tmp: Vec<f32> = Vec::new();
                device.build_input_stream(
                    &cfg,
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        tmp.clear();
                        tmp.extend(data.iter().map(|&x| (x as f32 - 32768.0) / 32768.0));
                        pm(&tmp);
                    },
                    err_fn,
                    None,
                )
            }
            other => return Err(format!("This microphone format ({other:?}) is not supported.")),
        }
        .map_err(|e| format!("Could not open the microphone: {e}"))?;
        stream.play().map_err(|e| format!("Could not start recording: {e}"))?;
        Ok(Recorder { stream, samples, level, rate })
    }

    impl Recorder {
        pub fn level(&self) -> f32 {
            self.level.lock().map(|v| *v).unwrap_or(0.0)
        }

        /// Stop capture and write the recorded samples to a WAV file.
        /// Returns (duration seconds, sample rate).
        pub fn stop(self, path: &std::path::Path) -> Result<(f64, u32), String> {
            drop(self.stream);
            let samples = self.samples.lock().map(|v| v.clone()).unwrap_or_default();
            let frames = samples.len();
            if frames == 0 {
                return Ok((0.0, self.rate));
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut f = File::create(path).map_err(|e| format!("Could not save the voiceover: {e}"))?;
            let data_len = (frames * 2) as u32;
            let mut hdr = Vec::with_capacity(44);
            hdr.extend_from_slice(b"RIFF");
            hdr.extend_from_slice(&(36 + data_len).to_le_bytes());
            hdr.extend_from_slice(b"WAVEfmt ");
            hdr.extend_from_slice(&16u32.to_le_bytes());
            hdr.extend_from_slice(&1u16.to_le_bytes());
            hdr.extend_from_slice(&1u16.to_le_bytes());
            hdr.extend_from_slice(&self.rate.to_le_bytes());
            hdr.extend_from_slice(&(self.rate * 2).to_le_bytes());
            hdr.extend_from_slice(&2u16.to_le_bytes());
            hdr.extend_from_slice(&16u16.to_le_bytes());
            hdr.extend_from_slice(b"data");
            hdr.extend_from_slice(&data_len.to_le_bytes());
            f.write_all(&hdr).map_err(|e| e.to_string())?;
            let mut bytes = Vec::with_capacity(frames * 2);
            for s in &samples {
                let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            f.write_all(&bytes).map_err(|e| e.to_string())?;
            Ok((frames as f64 / self.rate as f64, self.rate))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct Recorder {
        _priv: (),
    }

    pub fn start() -> Result<Recorder, String> {
        Err("Voice recording uses the Windows microphone. It is only available on Windows.".into())
    }

    impl Recorder {
        pub fn level(&self) -> f32 {
            0.0
        }

        pub fn stop(self, _path: &std::path::Path) -> Result<(f64, u32), String> {
            Ok((0.0, 0))
        }
    }
}

pub use imp::{start, Recorder};
