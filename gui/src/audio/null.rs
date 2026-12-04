use std::time::Duration;

use super::clock::Clock;

/// Silent development backend. It advances the same clock the UI reads, so the
/// player bar, queue and auto-advance can be exercised without an audio device.
pub struct AudioEngine {
    clock: Clock,
    duration: Duration,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            clock: Clock::default(),
            duration: Duration::ZERO,
        }
    }

    pub fn play(
        &mut self,
        _bytes: Vec<u8>,
        duration_hint: Option<Duration>,
    ) -> Result<Duration, String> {
        let duration = duration_hint.unwrap_or_else(|| Duration::from_secs(30));
        self.duration = duration;
        self.clock.play(duration);
        Ok(duration)
    }

    pub fn pause(&mut self) {
        self.clock.pause();
    }

    pub fn resume(&mut self) {
        self.clock.resume();
    }

    pub fn seek(&mut self, position: Duration) {
        self.clock.seek(position);
    }

    pub fn stop(&mut self) {
        self.clock.stop();
        self.duration = Duration::ZERO;
    }

    pub fn set_volume(&mut self, _volume: f32) {}

    pub fn position(&self) -> Duration {
        self.clock.position()
    }

    pub fn is_finished(&self) -> bool {
        self.clock.is_finished()
    }
}
