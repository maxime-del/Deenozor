use std::time::{Duration, Instant};

/// A small playback clock used by the silent backend and as a fallback when no
/// audio device can be opened.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    base: Duration,
    started: Option<Instant>,
    playing: bool,
    duration: Duration,
}

impl Clock {
    pub(crate) fn play(&mut self, duration: Duration) {
        self.base = Duration::ZERO;
        self.duration = duration;
        self.started = Some(Instant::now());
        self.playing = true;
    }

    pub(crate) fn resume(&mut self) {
        if self.playing {
            return;
        }
        if self.base >= self.duration && self.duration > Duration::ZERO {
            self.base = Duration::ZERO;
        }
        self.started = Some(Instant::now());
        self.playing = true;
    }

    pub(crate) fn pause(&mut self) {
        if self.playing {
            self.base = self.position();
            self.started = None;
            self.playing = false;
        }
    }

    pub(crate) fn seek(&mut self, position: Duration) {
        self.base = position.min(self.duration);
        if self.playing {
            self.started = Some(Instant::now());
        }
    }

    pub(crate) fn stop(&mut self) {
        self.base = Duration::ZERO;
        self.started = None;
        self.playing = false;
        self.duration = Duration::ZERO;
    }

    pub(crate) fn position(&self) -> Duration {
        let elapsed = self
            .started
            .map(|started| started.elapsed())
            .unwrap_or_default();
        (self.base + elapsed).min(self.duration)
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.duration > Duration::ZERO && self.position() >= self.duration
    }
}
