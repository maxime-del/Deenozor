//! Async HTTP client for the public Deezer API.

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::models::{
    Album, Artist, Chart, Genre, Page, Playlist, Radio, Track,
};

/// The public Deezer API root.
pub const DEFAULT_BASE_URL: &str = "https://api.deezer.com";

/// A reusable, cheap-to-clone Deezer API client.
///
/// The client is stateless: all methods take `&self` and are safe to call
/// concurrently. It only talks to the public API, which needs no authentication.
#[derive(Debug, Clone)]
pub struct DeezerClient {
    http: reqwest::Client,
    base: String,
}

impl DeezerClient {
    /// Create a client pointed at the public Deezer API.
    pub fn new() -> Result<Self> {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// Create a client pointed at a custom API root (useful for tests or proxies).
    pub fn with_base_url(base: impl Into<String>) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("deenozor/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(20))
            .build()?;
        Ok(Self {
            http,
            base: base.into(),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base
    }

    async fn get_value(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let url = format!(
            "{}/{}",
            self.base.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        let response = self.http.get(&url).query(query).send().await?;
        let status = response.status().as_u16();
        let body = response.text().await?;
        decode_body(status, &body)
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        let value = self.get_value(path, query).await?;
        Ok(serde_json::from_value(value)?)
    }

    /// Fetch an absolute URL (used for preview downloads) and return its bytes.
    pub async fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let response = self.http.get(url).send().await?;
        if !response.status().is_success() {
            return Err(Error::HttpStatus(response.status().as_u16()));
        }
        Ok(response.bytes().await?.to_vec())
    }

    // ------------------------------------------------------------------
    // Search
    // ------------------------------------------------------------------

    /// Search tracks. `limit` is clamped to Deezer's 1..=100 range.
    pub async fn search_tracks(&self, query: &str, limit: u32, index: u32) -> Result<Page<Track>> {
        self.get("search/track", &search_params(query, limit, index))
            .await
    }

    /// Search albums.
    pub async fn search_albums(&self, query: &str, limit: u32, index: u32) -> Result<Page<Album>> {
        self.get("search/album", &search_params(query, limit, index))
            .await
    }

    /// Search artists.
    pub async fn search_artists(
        &self,
        query: &str,
        limit: u32,
        index: u32,
    ) -> Result<Page<Artist>> {
        self.get("search/artist", &search_params(query, limit, index))
            .await
    }

    /// Search playlists.
    pub async fn search_playlists(
        &self,
        query: &str,
        limit: u32,
        index: u32,
    ) -> Result<Page<Playlist>> {
        self.get("search/playlist", &search_params(query, limit, index))
            .await
    }

    // ------------------------------------------------------------------
    // Tracks
    // ------------------------------------------------------------------

    /// Fetch a single track by id.
    pub async fn track(&self, id: u64) -> Result<Track> {
        self.get(&format!("track/{id}"), &[]).await
    }

    /// Fetch a track's 30-second preview: returns `(url, mp3 bytes)`.
    pub async fn preview(&self, id: u64) -> Result<(String, Vec<u8>)> {
        let track = self.track(id).await?;
        let url = track.preview.ok_or(Error::NoPreview(id))?;
        let bytes = self.fetch_bytes(&url).await?;
        Ok((url, bytes))
    }

    // ------------------------------------------------------------------
    // Albums
    // ------------------------------------------------------------------

    /// Fetch an album, including its embedded tracklist.
    pub async fn album(&self, id: u64) -> Result<Album> {
        self.get(&format!("album/{id}"), &[]).await
    }

    /// Fetch an album's tracks as a paginated list.
    pub async fn album_tracks(&self, id: u64, limit: u32, index: u32) -> Result<Page<Track>> {
        let params = [
            ("limit", clamp_list_limit(limit).to_string()),
            ("index", index.to_string()),
        ];
        self.get(&format!("album/{id}/tracks"), &params).await
    }

    // ------------------------------------------------------------------
    // Artists
    // ------------------------------------------------------------------

    /// Fetch an artist by id.
    pub async fn artist(&self, id: u64) -> Result<Artist> {
        self.get(&format!("artist/{id}"), &[]).await
    }

    /// Fetch an artist's most popular tracks.
    pub async fn artist_top(&self, id: u64, limit: u32) -> Result<Page<Track>> {
        let params = [("limit", clamp_list_limit(limit).to_string())];
        self.get(&format!("artist/{id}/top"), &params).await
    }

    /// Fetch an artist's albums.
    pub async fn artist_albums(&self, id: u64, limit: u32, index: u32) -> Result<Page<Album>> {
        let params = [
            ("limit", clamp_list_limit(limit).to_string()),
            ("index", index.to_string()),
        ];
        self.get(&format!("artist/{id}/albums"), &params).await
    }

    /// Fetch artists related to an artist.
    pub async fn artist_related(&self, id: u64, limit: u32) -> Result<Page<Artist>> {
        let params = [("limit", clamp_list_limit(limit).to_string())];
        self.get(&format!("artist/{id}/related"), &params).await
    }

    // ------------------------------------------------------------------
    // Playlists
    // ------------------------------------------------------------------

    /// Fetch a playlist by id.
    pub async fn playlist(&self, id: u64) -> Result<Playlist> {
        self.get(&format!("playlist/{id}"), &[]).await
    }

    /// Fetch a playlist's tracks as a paginated list.
    pub async fn playlist_tracks(&self, id: u64, limit: u32, index: u32) -> Result<Page<Track>> {
        let params = [
            ("limit", clamp_list_limit(limit).to_string()),
            ("index", index.to_string()),
        ];
        self.get(&format!("playlist/{id}/tracks"), &params)
            .await
    }

    // ------------------------------------------------------------------
    // Charts
    // ------------------------------------------------------------------

    /// Fetch the full chart (tracks, albums, artists, playlists, podcasts).
    pub async fn chart(&self) -> Result<Chart> {
        self.get("chart", &[]).await
    }

    pub async fn chart_tracks(&self, limit: u32, index: u32) -> Result<Page<Track>> {
        self.chart_page("tracks", limit, index).await
    }

    pub async fn chart_albums(&self, limit: u32, index: u32) -> Result<Page<Album>> {
        self.chart_page("albums", limit, index).await
    }

    pub async fn chart_artists(&self, limit: u32, index: u32) -> Result<Page<Artist>> {
        self.chart_page("artists", limit, index).await
    }

    pub async fn chart_playlists(&self, limit: u32, index: u32) -> Result<Page<Playlist>> {
        self.chart_page("playlists", limit, index).await
    }

    async fn chart_page<T: DeserializeOwned>(
        &self,
        kind: &str,
        limit: u32,
        index: u32,
    ) -> Result<Page<T>> {
        let params = [
            ("limit", clamp_list_limit(limit).to_string()),
            ("index", index.to_string()),
        ];
        self.get(&format!("chart/0/{kind}"), &params).await
    }

    // ------------------------------------------------------------------
    // Genres
    // ------------------------------------------------------------------

    /// List every genre.
    pub async fn genres(&self) -> Result<Page<Genre>> {
        self.get("genre", &[]).await
    }

    /// Fetch a single genre.
    pub async fn genre(&self, id: u64) -> Result<Genre> {
        self.get(&format!("genre/{id}"), &[]).await
    }

    /// Fetch artists belonging to a genre.
    pub async fn genre_artists(&self, id: u64, limit: u32) -> Result<Page<Artist>> {
        let params = [("limit", clamp_list_limit(limit).to_string())];
        self.get(&format!("genre/{id}/artists"), &params).await
    }

    // ------------------------------------------------------------------
    // Radio
    // ------------------------------------------------------------------

    /// List radio stations.
    pub async fn radios(&self) -> Result<Page<Radio>> {
        self.get("radio", &[]).await
    }

    /// Fetch a single radio station.
    pub async fn radio(&self, id: u64) -> Result<Radio> {
        self.get(&format!("radio/{id}"), &[]).await
    }

    /// Fetch the tracks of a radio station.
    pub async fn radio_tracks(&self, id: u64, limit: u32) -> Result<Page<Track>> {
        let params = [("limit", clamp_list_limit(limit).to_string())];
        self.get(&format!("radio/{id}/tracks"), &params).await
    }
}

fn search_params(query: &str, limit: u32, index: u32) -> [(&'static str, String); 3] {
    [
        ("q", query.to_string()),
        ("limit", limit.clamp(1, 100).to_string()),
        ("index", index.to_string()),
    ]
}

fn clamp_list_limit(limit: u32) -> u32 {
    limit.clamp(1, 2_000)
}

/// Interpret a Deezer response body.
///
/// Deezer signals most errors with HTTP 200 and an `{"error": {...}}` envelope,
/// so the body wins over the status code when it contains one.
pub(crate) fn decode_body(status: u16, body: &str) -> Result<Value> {
    let parsed: std::result::Result<Value, serde_json::Error> = serde_json::from_str(body);
    match parsed {
        Ok(value) => {
            if let Some(error) = value.get("error") {
                let kind = error
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("ApiError")
                    .to_string();
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error")
                    .to_string();
                let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
                return Err(Error::Api {
                    kind,
                    message,
                    code,
                });
            }
            if !(200..300).contains(&status) {
                return Err(Error::HttpStatus(status));
            }
            Ok(value)
        }
        Err(err) => {
            if (200..300).contains(&status) {
                Err(Error::Json(err))
            } else {
                Err(Error::HttpStatus(status))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_successful_body() {
        let value = decode_body(200, r#"{"data":[{"id":1}]}"#).unwrap();
        assert_eq!(value["data"][0]["id"], 1);
    }

    #[test]
    fn surfaces_api_error_even_with_http_200() {
        let err = decode_body(
            200,
            r#"{"error":{"type":"DataException","message":"no data","code":800}}"#,
        )
        .unwrap_err();
        match err {
            Error::Api {
                kind,
                message,
                code,
            } => {
                assert_eq!(kind, "DataException");
                assert_eq!(message, "no data");
                assert_eq!(code, 800);
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn non_json_failure_reports_status() {
        let err = decode_body(502, "<html>bad gateway</html>").unwrap_err();
        assert!(matches!(err, Error::HttpStatus(502)));
    }

    #[test]
    fn non_json_success_reports_decode_error() {
        let err = decode_body(200, "<html>nope</html>").unwrap_err();
        assert!(matches!(err, Error::Json(_)));
    }

    #[test]
    fn limits_are_clamped() {
        assert_eq!(search_params("x", 999, 0)[1].1, "100");
        assert_eq!(search_params("x", 0, 0)[1].1, "1");
        assert_eq!(clamp_list_limit(0), 1);
        assert_eq!(clamp_list_limit(5_000), 2_000);
    }
}
