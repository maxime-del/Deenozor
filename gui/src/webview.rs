//! Embedded Deezer web player.
//!
//! On Windows this is a WebView2 child window hosted inside the eframe window,
//! so sign-in happens in-app and navigation back to `www.deezer.com` tells us
//! the session is ready. Other platforms fall back to opening the browser.

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug)]
pub enum WebEvent {
    Url(String),
}

#[cfg(target_os = "windows")]
mod windows;
#[cfg(not(target_os = "windows"))]
mod fallback;

#[cfg(target_os = "windows")]
pub use windows::EmbeddedWebView;
#[cfg(not(target_os = "windows"))]
pub use fallback::EmbeddedWebView;
