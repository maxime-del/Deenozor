//! Data types mirroring the JSON returned by the Deezer API.
//!
//! Deezer is loose about which fields it includes: nested artist/album objects
//! in search results are smaller than their dedicated endpoints, and some
//! endpoints omit `total` or `nb_tracks`. Every non-essential field is therefore
//! optional, and unknown fields are ignored (serde's default behaviour), so the
//! models keep working as the API drifts.

use serde::{Deserialize, Serialize};

/// A paginated Deezer response (`{"data": [...], "total": N, "next": "..."}`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(bound(
    serialize = "T: Serialize",
    deserialize = "T: serde::de::DeserializeOwned"
))]
pub struct Page<T> {
    #[serde(default)]
    pub data: Vec<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev: Option<String>,
    /// Playlists embed a checksum alongside their track page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
}

impl<T> Page<T> {
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }
}

/// A track. Some fields are only present on the dedicated `/track/{id}` endpoint.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Track {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub readable: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub title_short: Option<String>,
    #[serde(default)]
    pub title_version: Option<String>,
    #[serde(default)]
    pub isrc: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
    /// Duration in seconds.
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub track_position: Option<u32>,
    #[serde(default)]
    pub disk_number: Option<u32>,
    #[serde(default)]
    pub rank: Option<u64>,
    #[serde(default)]
    pub explicit_lyrics: Option<bool>,
    /// URL of the public 30-second MP3 preview.
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub bpm: Option<f64>,
    #[serde(default)]
    pub gain: Option<f64>,
    #[serde(default)]
    pub md5_image: Option<String>,
    #[serde(default)]
    pub artist: Option<Artist>,
    #[serde(default)]
    pub album: Option<Album>,
    #[serde(default)]
    pub contributors: Option<Vec<Artist>>,
}

/// An artist.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Artist {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub share: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub picture_small: Option<String>,
    #[serde(default)]
    pub picture_medium: Option<String>,
    #[serde(default)]
    pub picture_big: Option<String>,
    #[serde(default)]
    pub picture_xl: Option<String>,
    #[serde(default)]
    pub nb_album: Option<u64>,
    #[serde(default)]
    pub nb_fan: Option<u64>,
    #[serde(default)]
    pub radio: Option<bool>,
    #[serde(default)]
    pub tracklist: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// An album. `tracks` is embedded by `/album/{id}` but absent in search results.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Album {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub upc: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub share: Option<String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub cover_small: Option<String>,
    #[serde(default)]
    pub cover_medium: Option<String>,
    #[serde(default)]
    pub cover_big: Option<String>,
    #[serde(default)]
    pub cover_xl: Option<String>,
    #[serde(default)]
    pub md5_image: Option<String>,
    #[serde(default)]
    pub genre_id: Option<u64>,
    #[serde(default)]
    pub genres: Option<Page<Genre>>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub nb_tracks: Option<u64>,
    /// Total album duration in seconds.
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub fans: Option<u64>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub record_type: Option<String>,
    #[serde(default)]
    pub available: Option<bool>,
    #[serde(default)]
    pub tracklist: Option<String>,
    #[serde(default)]
    pub explicit_lyrics: Option<bool>,
    #[serde(default)]
    pub artist: Option<Artist>,
    #[serde(default)]
    pub contributors: Option<Vec<Artist>>,
    #[serde(default)]
    pub tracks: Option<Page<Track>>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// A playlist.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Playlist {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Total playlist duration in seconds.
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub public: Option<bool>,
    #[serde(default)]
    pub is_loved_track: Option<bool>,
    #[serde(default)]
    pub collaborative: Option<bool>,
    #[serde(default)]
    pub nb_tracks: Option<u64>,
    #[serde(default)]
    pub fans: Option<u64>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub share: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub picture_small: Option<String>,
    #[serde(default)]
    pub picture_medium: Option<String>,
    #[serde(default)]
    pub picture_big: Option<String>,
    #[serde(default)]
    pub picture_xl: Option<String>,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub tracklist: Option<String>,
    #[serde(default)]
    pub creation_date: Option<String>,
    #[serde(default)]
    pub add_date: Option<String>,
    #[serde(default)]
    pub mod_date: Option<String>,
    #[serde(default)]
    pub md5_image: Option<String>,
    #[serde(default)]
    pub picture_type: Option<String>,
    #[serde(default)]
    pub creator: Option<User>,
    #[serde(default)]
    pub tracks: Option<Page<Track>>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// A Deezer user, as seen in a playlist's `creator` field.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct User {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tracklist: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// A genre.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Genre {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub picture_small: Option<String>,
    #[serde(default)]
    pub picture_medium: Option<String>,
    #[serde(default)]
    pub picture_big: Option<String>,
    #[serde(default)]
    pub picture_xl: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// A radio station.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Radio {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub share: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub picture_small: Option<String>,
    #[serde(default)]
    pub picture_medium: Option<String>,
    #[serde(default)]
    pub picture_big: Option<String>,
    #[serde(default)]
    pub picture_xl: Option<String>,
    #[serde(default)]
    pub tracklist: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// The response of `/chart`: four ranked pages (plus podcasts, kept raw).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Chart {
    #[serde(default)]
    pub tracks: Option<Page<Track>>,
    #[serde(default)]
    pub albums: Option<Page<Album>>,
    #[serde(default)]
    pub artists: Option<Page<Artist>>,
    #[serde(default)]
    pub playlists: Option<Page<Playlist>>,
    #[serde(default)]
    pub podcasts: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_track_with_nested_objects() {
        let json = r#"{
            "data": [{
                "id": 67238732,
                "readable": true,
                "title": "Instant Crush (feat. Julian Casablancas)",
                "duration": 337,
                "preview": "https://cdnt-preview.dzcdn.net/api/1/1/abc",
                "artist": { "id": 27, "name": "Daft Punk" },
                "album": { "id": 302127, "title": "Random Access Memories" }
            }],
            "total": 300,
            "next": "https://api.deezer.com/search/track?q=daft&index=1"
        }"#;
        let page: Page<Track> = serde_json::from_str(json).unwrap();
        assert_eq!(page.total, Some(300));
        assert_eq!(page.data.len(), 1);
        let track = &page.data[0];
        assert_eq!(track.id, 67_238_732);
        assert_eq!(track.duration, Some(337));
        assert_eq!(track.artist.as_ref().unwrap().name, "Daft Punk");
        assert_eq!(track.album.as_ref().unwrap().id, 302_127);
    }

    #[test]
    fn parses_chart_with_all_sections() {
        let json = r#"{
            "tracks": { "data": [{ "id": 1, "title": "A" }], "total": 1 },
            "albums": { "data": [{ "id": 2, "title": "B" }], "total": 1 },
            "artists": { "data": [{ "id": 3, "name": "C" }], "total": 1 },
            "playlists": { "data": [{ "id": 4, "title": "D" }], "total": 1 },
            "podcasts": { "data": [], "total": 0 }
        }"#;
        let chart: Chart = serde_json::from_str(json).unwrap();
        assert_eq!(chart.tracks.unwrap().data[0].id, 1);
        assert_eq!(chart.albums.unwrap().data[0].id, 2);
        assert_eq!(chart.artists.unwrap().data[0].id, 3);
        assert_eq!(chart.playlists.unwrap().data[0].id, 4);
    }

    #[test]
    fn parses_playlist_with_creator_and_tracks() {
        let json = r#"{
            "id": 908622995,
            "title": "Pop & Hits",
            "nb_tracks": 50,
            "creator": { "id": 1687950, "name": "Alexandre", "type": "user" },
            "tracks": {
                "data": [{ "id": 530300721, "title": "Redemption Song" }],
                "checksum": "abc"
            },
            "type": "playlist"
        }"#;
        let playlist: Playlist = serde_json::from_str(json).unwrap();
        assert_eq!(playlist.creator.as_ref().unwrap().name, "Alexandre");
        assert_eq!(playlist.tracks.as_ref().unwrap().data[0].id, 530_300_721);
        assert_eq!(playlist.kind.as_deref(), Some("playlist"));
    }

    #[test]
    fn parses_album_with_genres_page_and_tracklist() {
        let json = r#"{
            "id": 302127,
            "title": "Discovery",
            "genres": { "data": [{ "id": 132, "name": "Pop" }] },
            "contributors": [{ "id": 27, "name": "Daft Punk" }],
            "tracks": { "data": [{ "id": 1, "title": "One More Time" }] }
        }"#;
        let album: Album = serde_json::from_str(json).unwrap();
        let genres = album.genres.unwrap();
        assert_eq!(genres.data[0].name, "Pop");
        assert_eq!(album.contributors.unwrap()[0].name, "Daft Punk");
        assert_eq!(album.tracks.unwrap().data[0].title, "One More Time");
    }

    #[test]
    fn tolerates_missing_and_unknown_fields() {
        let json = r#"{ "id": 9, "title": "Minimal", "brand_new_field": [1, 2, 3] }"#;
        let album: Album = serde_json::from_str(json).unwrap();
        assert_eq!(album.id, 9);
        assert_eq!(album.title, "Minimal");
        assert!(album.tracks.is_none());
    }
}
