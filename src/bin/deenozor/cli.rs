//! Command-line surface, defined with clap's derive API.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// A Deezer client for the terminal.
#[derive(Debug, Parser)]
#[command(
    name = "deenozor",
    version,
    about = "Browse Deezer from the terminal",
    long_about = "Browse Deezer from the terminal: search, tracks, albums, artists, \
                  playlists, charts, genres, radio stations, previews and full-track \
                  downloads with DEEZER_ARL.\n\n\
                  The public Deezer API needs no authentication; full streams need an ARL."
)]
pub struct Cli {
    /// Print raw JSON instead of formatted output
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Search tracks, albums, artists or playlists
    Search(SearchArgs),
    /// Show a track by id
    Track {
        /// Deezer track id
        id: u64,
    },
    /// Show an album and its tracklist
    Album {
        /// Deezer album id
        id: u64,
    },
    /// Show an artist, with top tracks, albums or related artists
    Artist(ArtistArgs),
    /// Show a playlist and its tracks
    Playlist {
        /// Deezer playlist id
        id: u64,
    },
    /// Browse the Deezer charts
    Chart(ChartArgs),
    /// List every genre
    Genres,
    /// Show a genre and its artists
    Genre(GenreArgs),
    /// List radio stations
    Radios,
    /// Show a radio station and its tracks
    Radio(RadioArgs),
    /// Download a track's 30-second preview
    Preview(PreviewArgs),
    /// Download a full track using DEEZER_ARL
    Stream(StreamArgs),
    /// Show the account from DEEZER_ARL
    Account,
    /// Resolve a deezer.com link and show what it points at
    Link {
        /// A deezer.com URL (track, album, artist or playlist)
        url: String,
    },
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// What to search for
    pub query: String,

    /// Resource type to search
    #[arg(short = 't', long = "type", value_enum, default_value_t = SearchKind::Track)]
    pub kind: SearchKind,

    /// Number of results (1-100)
    #[arg(short = 'n', long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,

    /// Result offset, for paging
    #[arg(long, default_value_t = 0)]
    pub index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SearchKind {
    Track,
    Album,
    Artist,
    Playlist,
}

#[derive(Debug, Args)]
pub struct ArtistArgs {
    /// Deezer artist id
    pub id: u64,

    /// Show the artist's top tracks
    #[arg(long)]
    pub top: bool,

    /// Show the artist's albums
    #[arg(long)]
    pub albums: bool,

    /// Show related artists
    #[arg(long)]
    pub related: bool,

    /// Number of items per section
    #[arg(short = 'n', long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,
}

#[derive(Debug, Args)]
pub struct ChartArgs {
    /// Chart section to show
    #[arg(short, long, value_enum, default_value_t = ChartKind::All)]
    pub kind: ChartKind,

    /// Number of entries (1-100)
    #[arg(short = 'n', long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ChartKind {
    All,
    Tracks,
    Albums,
    Artists,
    Playlists,
}

#[derive(Debug, Args)]
pub struct GenreArgs {
    /// Deezer genre id
    pub id: u64,

    /// Number of artists to show
    #[arg(short = 'n', long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,
}

#[derive(Debug, Args)]
pub struct RadioArgs {
    /// Deezer radio id
    pub id: u64,

    /// Number of tracks to show
    #[arg(short = 'n', long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,
}

#[derive(Debug, Args)]
pub struct PreviewArgs {
    /// Deezer track id
    pub id: u64,

    /// Write the MP3 here instead of "<artist> - <title>.mp3"
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Only print the preview URL, do not download
    #[arg(long)]
    pub url: bool,
}

#[derive(Debug, Args)]
pub struct StreamArgs {
    /// Deezer track id
    pub id: u64,

    /// Output file (default: "<track-id>.mp3")
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Stream format; auto picks the best the account allows
    #[arg(short, long, value_enum, default_value_t = StreamFormatArg::Auto)]
    pub format: StreamFormatArg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum StreamFormatArg {
    Auto,
    Mp3_128,
    Mp3_320,
}
