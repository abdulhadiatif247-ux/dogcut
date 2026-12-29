use dogcut_core::audio::TimelineAudio;

#[cfg(windows)]
mod platform {
    use super::TimelineAudio;
    use rodio::source::Source;
    use rodio::{OutputStream, Sink};
    use std::time::Duration;

    struct MixSource {
        inner: TimelineAudio,
        flip: bool,
    }

    impl Iterator for MixSource {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            if self.inner.sample_pos >= self.inner.total_samples() {
                return None;
            }
            let (l, r) = self.inner.next_stereo();
            self.flip = !self.flip;
            Some(if self.flip { r } else { l })
        }
    }

    impl Source for MixSource {
        fn current_frame_len(&self) -> Option<usize> {
            None
        }
        fn channels(&self) -> u16 {
            2
        }
        fn sample_rate(&self) -> u32 {
            48_000
        }
        fn total_duration(&self) -> Option<Duration> {
            Some(Duration::from_secs_f64(
                self.inner.total_frames as f64 / 48_000.0,
            ))
        }
    }

    pub struct AudioEngine {
        stream: Option<(OutputStream, rodio::OutputStreamHandle)>,
        sink: Option<Sink>,
    }

    impl AudioEngine {
        pub fn new() -> Self {
            // Unit tests run without a sound card or audio thread.
            if cfg!(test) {
                return Self { stream: None, sink: None };
            }
            let stream = OutputStream::try_default().ok();
            Self { stream, sink: None }
        }

        pub fn play(&mut self, mix: TimelineAudio) {
            self.stop();
            if self.stream.is_none() {
                self.stream = OutputStream::try_default().ok();
            }
            let Some((_, handle)) = &self.stream else { return };
            if let Ok(sink) = Sink::try_new(handle) {
                sink.append(MixSource { inner: mix, flip: true });
                sink.play();
                self.sink = Some(sink);
            }
        }

        pub fn stop(&mut self) {
            if let Some(sink) = self.sink.take() {
                sink.stop();
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::TimelineAudio;

    pub struct AudioEngine;

    impl AudioEngine {
        pub fn new() -> Self {
            Self
        }
        pub fn play(&mut self, _mix: TimelineAudio) {}
        pub fn stop(&mut self) {}
    }
}

pub use platform::AudioEngine;
