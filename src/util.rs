//! Small formatting and URL-parsing helpers shared by the library and the CLI.

use url::Url;

use crate::error::{Error, Result};

/// The kinds of Deezer resources a web URL can point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Track(u64),
    Album(u64),
    Artist(u64),
    Playlist(u64),
}

impl Resource {
    pub fn kind(&self) -> &'static str {
        match self {
            Resource::Track(_) => "track",
            Resource::Album(_) => "album",
            Resource::Artist(_) => "artist",
            Resource::Playlist(_) => "playlist",
        }
    }

    pub fn id(&self) -> u64 {
        match self {
            Resource::Track(id)
            | Resource::Album(id)
            | Resource::Artist(id)
            | Resource::Playlist(id) => *id,
        }
    }
}

/// Format a number of seconds as `M:SS` or `H:MM:SS`.
pub fn format_duration(seconds: u64) -> String {
    let hours = seconds / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// Format an integer with thin thousands separators: `1234567` -> `1,234,567`.
pub fn format_number(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Truncate a string to `max` characters, appending `…` when shortened.
/// Character-aware so multi-byte titles survive.
pub fn clip(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Turn a title into a safe filename component.
pub fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let cleaned = out
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches([' ', '.'])
        .to_string();
    let clipped: String = cleaned.chars().take(120).collect();
    if clipped.is_empty() {
        "preview".to_string()
    } else {
        clipped
    }
}

/// Parse a deezer.com URL into a [`Resource`].
///
/// Accepts links with or without a language prefix and with query strings or
/// fragments, e.g. `https://www.deezer.com/fr/track/3135556?utm=...`.
pub fn parse_deezer_url(input: &str) -> Result<Resource> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err(Error::InvalidUrl(input.to_string()));
    }
    let with_scheme = if raw.contains("://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| Error::InvalidUrl(input.to_string()))?;

    let host = url
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .ok_or_else(|| Error::InvalidUrl(input.to_string()))?;
    if host != "deezer.com" && !host.ends_with(".deezer.com") {
        return Err(Error::InvalidUrl(input.to_string()));
    }

    let segments: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    if segments.is_empty() {
        return Err(Error::UnsupportedUrl(input.to_string()));
    }

    // Drop an optional locale segment ("en", "fr", "us", ...).
    let (kind, id) = match segments.as_slice() {
        [kind, id] => (*kind, *id),
        [maybe_locale, kind, id] if maybe_locale.len() <= 5 => {
            let _ = maybe_locale;
            (*kind, *id)
        }
        _ => return Err(Error::UnsupportedUrl(input.to_string())),
    };

    let id: u64 = id
        .parse()
        .map_err(|_| Error::UnsupportedUrl(input.to_string()))?;
    match kind.to_ascii_lowercase().as_str() {
        "track" => Ok(Resource::Track(id)),
        "album" => Ok(Resource::Album(id)),
        "artist" => Ok(Resource::Artist(id)),
        "playlist" => Ok(Resource::Playlist(id)),
        _ => Err(Error::UnsupportedUrl(input.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(9), "0:09");
        assert_eq!(format_duration(224), "3:44");
        assert_eq!(format_duration(3_600), "1:00:00");
        assert_eq!(format_duration(7_384), "2:03:04");
    }

    #[test]
    fn numbers() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(1_000), "1,000");
        assert_eq!(format_number(1_234_567), "1,234,567");
    }

    #[test]
    fn clipping_is_char_aware() {
        assert_eq!(clip("hello", 10), "hello");
        assert_eq!(clip("hello", 5), "hello");
        assert_eq!(clip("hello", 4), "hel…");
        assert_eq!(clip("éééé", 2), "é…");
        assert_eq!(clip("abc", 0), "");
    }

    #[test]
    fn filenames_are_clean() {
        assert_eq!(sanitize_filename("AC/DC: Back in Black?"), "AC_DC_ Back in Black_");
        assert_eq!(sanitize_filename("  spaced   out  "), "spaced out");
        assert_eq!(sanitize_filename(""), "preview");
        assert_eq!(sanitize_filename("...."), "preview");
    }

    #[test]
    fn parses_canonical_links() {
        assert_eq!(
            parse_deezer_url("https://www.deezer.com/track/3135556").unwrap(),
            Resource::Track(3_135_556)
        );
        assert_eq!(
            parse_deezer_url("https://www.deezer.com/fr/album/302127?utm=1").unwrap(),
            Resource::Album(302_127)
        );
        assert_eq!(
            parse_deezer_url("https://deezer.com/en/artist/27#top").unwrap(),
            Resource::Artist(27)
        );
        assert_eq!(
            parse_deezer_url("www.deezer.com/playlist/908622995").unwrap(),
            Resource::Playlist(908_622_995)
        );
    }

    #[test]
    fn rejects_foreign_and_weird_links() {
        assert!(parse_deezer_url("https://example.com/track/1").is_err());
        assert!(parse_deezer_url("https://www.deezer.com/profile/1").is_err());
        assert!(parse_deezer_url("https://www.deezer.com/track/notanid").is_err());
        assert!(parse_deezer_url("").is_err());
    }
}
