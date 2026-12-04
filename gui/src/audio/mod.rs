//! Audio playback backends.
//!
//! Windows uses rodio/cpal to play the public 30-second MP3 previews. Other
//! platforms build a silent clock backend so the UI can still be developed and
//! tested; it advances the same progress state without opening an audio device.

mod clock;
mod id3;

#[cfg(not(target_os = "windows"))]
mod null;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(not(target_os = "windows"))]
pub use null::AudioEngine;
#[cfg(target_os = "windows")]
pub use windows::AudioEngine;
