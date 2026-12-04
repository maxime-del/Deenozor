//! # deenozor
//!
//! An async client for the public [Deezer API](https://developers.deezer.com/api),
//! plus the `deenozor` command-line client built on top of it.
//!
//! The public API does not require authentication, so this crate works out of
//! the box for browsing music metadata: search, tracks, albums, artists,
//! playlists, charts, genres and radio stations. Playback of full tracks is
//! DRM-protected and out of scope; each track's public 30-second preview can be
//! downloaded with [`DeezerClient::preview`](crate::client::DeezerClient::preview).
//!
//! ```no_run
//! use deenozor::DeezerClient;
//!
//! # async fn run() -> deenozor::Result<()> {
//! let deezer = DeezerClient::new()?;
//! let page = deezer.search_tracks("daft punk", 5, 0).await?;
//! for track in &page.data {
//!     let artist = track.artist.as_ref().map(|a| a.name.as_str()).unwrap_or("?");
//!     println!("{} — {}", track.title, artist);
//! }
//! # Ok(())
//! # }
//! ```
pub mod client;
pub mod error;
pub mod models;
pub mod private;
pub mod util;

pub use client::DeezerClient;
pub use error::{Error, Result};
pub use models::*;
pub use private::{DeezerSession, StreamFormat, UserProfile};
