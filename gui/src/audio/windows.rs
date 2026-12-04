use std::io::Cursor;
use std::time::Duration;

use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};

use super::clock::Clock;

/// Real audio playback through the Windows default output device (WASAPI).
///
/// If no device can be opened, the engine falls back to the silent clock so the
/// rest of the app keeps working.
pub struct AudioEngine {
    stream: Option<OutputStream>,
    sink: Option<Sink>,
    clock: Clock,
    duration: Duration,
    volume: f32,
}

impl AudioEngine {
    pub fn new() -> Self {
        let stream = OutputStreamBuilder::open_default_stream()
            .ok()
            .map(|mut stream| {
                stream.log_on_drop(false);
                stream
            });
        let engine = Self {
            stream,
            sink: None,
            clock: Clock::default(),
            duration: Duration::ZERO,
            volume: 0.8,
        };
        engine.apply_volume();
        engine
    }

    pub fn play(
        &mut self,
        bytes: Vec<u8>,
        duration_hint: Option<Duration>,
    ) -> Result<Duration, String> {
        if let Some(stream) = &self.stream {
            let audio = super::id3::strip_id3(bytes);
            let decoder = Decoder::new(Cursor::new(audio))
                .map_err(|error| format!("Could not decode preview: {error}"))?;
            let duration = decoder
                .total_duration()
                .or(duration_hint)
                .unwrap_or_else(|| Duration::from_secs(30));
            let sink = Sink::connect_new(stream.mixer());
            sink.set_volume(self.volume);
            sink.append(decoder);
            self.sink = Some(sink);
            self.duration = duration;
            self.clock.stop();
            Ok(duration)
        } else {
            let duration = duration_hint.unwrap_or_else(|| Duration::from_secs(30));
            self.duration = duration;
            self.clock.play(duration);
            Ok(duration)
        }
    }

    pub fn pause(&mut self) {
        if let Some(sink) = &self.sink {
            sink.pause();
        }
        self.clock.pause();
    }

    pub fn resume(&mut self) {
        if let Some(sink) = &self.sink {
            sink.play();
        }
        self.clock.resume();
    }

    pub fn seek(&mut self, position: Duration) {
        if let Some(sink) = &self.sink {
            let _ = sink.try_seek(position);
        }
        self.clock.seek(position);
    }

    pub fn stop(&mut self) {
        if let Some(sink) = &self.sink {
            sink.stop();
        }
        self.sink = None;
        self.clock.stop();
        self.duration = Duration::ZERO;
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        self.apply_volume();
    }

    fn apply_volume(&self) {
        if let Some(sink) = &self.sink {
            sink.set_volume(self.volume);
        }
    }

    pub fn position(&self) -> Duration {
        match &self.sink {
            Some(sink) => sink.get_pos(),
            None => self.clock.position(),
        }
    }

    pub fn is_finished(&self) -> bool {
        match &self.sink {
            Some(sink) => sink.empty(),
            None => self.clock.is_finished(),
        }
    }
}
