use thiserror::Error;

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong while talking to Deezer.
#[derive(Debug, Error)]
pub enum Error {
    /// The underlying HTTP request failed (DNS, TLS, timeout, ...).
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),

    /// A response body could not be deserialized.
    #[error("could not decode Deezer response: {0}")]
    Json(#[from] serde_json::Error),

    /// Deezer answered with an `{"error": {...}}` envelope.
    #[error("Deezer API error {code} ({kind}): {message}")]
    Api {
        kind: String,
        message: String,
        code: i64,
    },

    /// Deezer answered with an unexpected non-success status and a non-JSON body.
    #[error("unexpected HTTP status {0} from Deezer")]
    HttpStatus(u16),

    /// Writing a downloaded preview failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// The string passed to the `link` command is not a URL.
    #[error("invalid Deezer URL: {0}")]
    InvalidUrl(String),

    /// The URL is a Deezer URL, but not one we can resolve (short links, profiles, ...).
    #[error("unsupported Deezer URL: {0}")]
    UnsupportedUrl(String),

    /// The track exists but has no public preview.
    #[error("no preview available for track {0}")]
    NoPreview(u64),

    /// An account/session or full-stream error from Deezer's private API.
    #[error("Deezer account error: {0}")]
    Private(String),
}
