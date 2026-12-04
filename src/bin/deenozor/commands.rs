//! Command dispatch: fetch from the API, then render or print JSON.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use deenozor::models::Artist;
use deenozor::util::{parse_deezer_url, sanitize_filename, Resource};
use deenozor::{DeezerClient, DeezerSession, StreamFormat};
use serde::Serialize;

use crate::cli::{
    ArtistArgs, ChartArgs, ChartKind, Cli, Command, GenreArgs, PreviewArgs, RadioArgs, SearchArgs,
    SearchKind, StreamArgs, StreamFormatArg,
};
use crate::render;

pub async fn run(cli: Cli) -> Result<()> {
    let json = cli.json;
    let client = DeezerClient::new().context("failed to initialize the Deezer client")?;

    match cli.command {
        Command::Search(args) => search(&client, args, json).await,
        Command::Track { id } => show_track(&client, id, json).await,
        Command::Album { id } => show_album(&client, id, json).await,
        Command::Artist(args) => show_artist(&client, args, json).await,
        Command::Playlist { id } => show_playlist(&client, id, json).await,
        Command::Chart(args) => chart(&client, args, json).await,
        Command::Genres => genres(&client, json).await,
        Command::Genre(args) => genre(&client, args, json).await,
        Command::Radios => radios(&client, json).await,
        Command::Radio(args) => radio(&client, args, json).await,
        Command::Preview(args) => preview(&client, args, json).await,
        Command::Stream(args) => stream(&client, args, json).await,
        Command::Account => account(json).await,
        Command::Link { url } => link(&client, &url, json).await,
    }
}

fn emit<T: Serialize>(json: bool, value: &T, human: impl FnOnce()) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        human();
    }
    Ok(())
}

async fn search(client: &DeezerClient, args: SearchArgs, json: bool) -> Result<()> {
    match args.kind {
        SearchKind::Track => {
            let page = client
                .search_tracks(&args.query, args.limit, args.index)
                .await?;
            emit(json, &page, || render::tracks(&page, args.index as usize))
        }
        SearchKind::Album => {
            let page = client
                .search_albums(&args.query, args.limit, args.index)
                .await?;
            emit(json, &page, || render::albums(&page))
        }
        SearchKind::Artist => {
            let page = client
                .search_artists(&args.query, args.limit, args.index)
                .await?;
            emit(json, &page, || render::artists(&page))
        }
        SearchKind::Playlist => {
            let page = client
                .search_playlists(&args.query, args.limit, args.index)
                .await?;
            emit(json, &page, || render::playlists(&page))
        }
    }
}

async fn show_track(client: &DeezerClient, id: u64, json: bool) -> Result<()> {
    let track = client.track(id).await?;
    emit(json, &track, || render::track(&track))
}

async fn show_album(client: &DeezerClient, id: u64, json: bool) -> Result<()> {
    let mut album = client.album(id).await?;
    if album.tracks.is_none() {
        album.tracks = Some(client.album_tracks(id, 2_000, 0).await?);
    }
    emit(json, &album, || render::album(&album))
}

async fn show_playlist(client: &DeezerClient, id: u64, json: bool) -> Result<()> {
    let mut playlist = client.playlist(id).await?;
    if playlist.tracks.is_none() {
        playlist.tracks = Some(client.playlist_tracks(id, 2_000, 0).await?);
    }
    emit(json, &playlist, || render::playlist(&playlist))
}

async fn show_artist(client: &DeezerClient, args: ArtistArgs, json: bool) -> Result<()> {
    let artist = client.artist(args.id).await?;

    // With no section selected explicitly, show the top tracks as an overview.
    let show_top = args.top || (!args.albums && !args.related);
    let top = if show_top {
        Some(client.artist_top(args.id, args.limit).await?)
    } else {
        None
    };
    let albums = if args.albums {
        let mut page = client.artist_albums(args.id, args.limit, 0).await?;
        // The /artist/{id}/albums endpoint omits the nested artist object.
        for album in &mut page.data {
            if album.artist.is_none() {
                album.artist = Some(Artist {
                    id: artist.id,
                    name: artist.name.clone(),
                    ..Artist::default()
                });
            }
        }
        Some(page)
    } else {
        None
    };
    let related = if args.related {
        Some(client.artist_related(args.id, args.limit).await?)
    } else {
        None
    };

    if json {
        let mut doc = serde_json::json!({ "artist": artist });
        if let Some(page) = &top {
            doc["top_tracks"] = serde_json::to_value(page)?;
        }
        if let Some(page) = &albums {
            doc["albums"] = serde_json::to_value(page)?;
        }
        if let Some(page) = &related {
            doc["related_artists"] = serde_json::to_value(page)?;
        }
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(());
    }

    render::artist(&artist);
    if let Some(page) = &top {
        render::section("Top tracks");
        render::tracks(page, 0);
    }
    if let Some(page) = &albums {
        render::section("Albums");
        render::albums(page);
    }
    if let Some(page) = &related {
        render::section("Related artists");
        render::artists(page);
    }
    Ok(())
}

async fn chart(client: &DeezerClient, args: ChartArgs, json: bool) -> Result<()> {
    match args.kind {
        ChartKind::All => {
            let (tracks, albums, artists, playlists) = tokio::try_join!(
                client.chart_tracks(args.limit, 0),
                client.chart_albums(args.limit, 0),
                client.chart_artists(args.limit, 0),
                client.chart_playlists(args.limit, 0),
            )?;
            if json {
                let doc = serde_json::json!({
                    "tracks": tracks,
                    "albums": albums,
                    "artists": artists,
                    "playlists": playlists,
                });
                println!("{}", serde_json::to_string_pretty(&doc)?);
            } else {
                render::section("Top tracks");
                render::tracks(&tracks, 0);
                render::section("Top albums");
                render::albums(&albums);
                render::section("Top artists");
                render::artists(&artists);
                render::section("Top playlists");
                render::playlists(&playlists);
            }
            Ok(())
        }
        ChartKind::Tracks => {
            let page = client.chart_tracks(args.limit, 0).await?;
            emit(json, &page, || render::tracks(&page, 0))
        }
        ChartKind::Albums => {
            let page = client.chart_albums(args.limit, 0).await?;
            emit(json, &page, || render::albums(&page))
        }
        ChartKind::Artists => {
            let page = client.chart_artists(args.limit, 0).await?;
            emit(json, &page, || render::artists(&page))
        }
        ChartKind::Playlists => {
            let page = client.chart_playlists(args.limit, 0).await?;
            emit(json, &page, || render::playlists(&page))
        }
    }
}

async fn genres(client: &DeezerClient, json: bool) -> Result<()> {
    let page = client.genres().await?;
    emit(json, &page, || render::genres(&page))
}

async fn genre(client: &DeezerClient, args: GenreArgs, json: bool) -> Result<()> {
    let genre = client.genre(args.id).await?;
    let mut artists = client.genre_artists(args.id, args.limit).await?;
    // Deezer's /genre/{id}/artists ignores `limit` and returns the full list;
    // enforce the requested count locally.
    let wanted = args.limit as usize;
    if artists.data.len() > wanted {
        artists.data.truncate(wanted);
        artists.total = Some(wanted as u64);
    }

    if json {
        let doc = serde_json::json!({ "genre": genre, "artists": artists });
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(());
    }

    render::genre(&genre);
    render::section("Artists");
    render::artists(&artists);
    Ok(())
}

async fn radios(client: &DeezerClient, json: bool) -> Result<()> {
    let page = client.radios().await?;
    emit(json, &page, || render::radios(&page))
}

async fn radio(client: &DeezerClient, args: RadioArgs, json: bool) -> Result<()> {
    let station = client.radio(args.id).await?;
    let tracks = client.radio_tracks(args.id, args.limit).await?;

    if json {
        let doc = serde_json::json!({ "radio": station, "tracks": tracks });
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(());
    }

    render::radio(&station);
    render::section("Tracks");
    render::tracks(&tracks, 0);
    Ok(())
}

async fn preview(client: &DeezerClient, args: PreviewArgs, json: bool) -> Result<()> {
    let track = client.track(args.id).await?;
    let Some(preview_url) = track.preview.clone() else {
        bail!("no preview available for track {}", args.id);
    };

    if args.url {
        println!("{preview_url}");
        return Ok(());
    }

    let artist = track
        .artist
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "Unknown artist".to_string());

    let bytes = client
        .fetch_bytes(&preview_url)
        .await
        .context("failed to download the preview")?;

    let path = args.output.unwrap_or_else(|| {
        let name = sanitize_filename(&format!("{artist} - {}", track.title));
        PathBuf::from(format!("{name}.mp3"))
    });

    std::fs::write(&path, &bytes)
        .with_context(|| format!("failed to write {}", path.display()))?;

    if json {
        let doc = serde_json::json!({
            "track": track,
            "preview_url": preview_url,
            "file": path,
            "bytes": bytes.len(),
        });
        println!("{}", serde_json::to_string_pretty(&doc)?);
    } else {
        println!(
            "Downloaded \"{}\" — {} ({} KB) to {}",
            track.title,
            artist,
            bytes.len() / 1024,
            path.display()
        );
    }
    Ok(())
}

async fn link(client: &DeezerClient, url: &str, json: bool) -> Result<()> {
    match parse_deezer_url(url)? {
        Resource::Track(id) => show_track(client, id, json).await,
        Resource::Album(id) => show_album(client, id, json).await,
        Resource::Artist(id) => {
            let args = ArtistArgs {
                id,
                top: false,
                albums: false,
                related: false,
                limit: 10,
            };
            show_artist(client, args, json).await
        }
        Resource::Playlist(id) => show_playlist(client, id, json).await,
    }
}

async fn stream(client: &DeezerClient, args: StreamArgs, json: bool) -> Result<()> {
    let arl = std::env::var("DEEZER_ARL")
        .context("set DEEZER_ARL to your Deezer ARL cookie")?;
    let session = DeezerSession::login(&arl).await?;
    let user = session.user();
    let format = match args.format {
        StreamFormatArg::Auto => session.best_format(),
        StreamFormatArg::Mp3_128 => StreamFormat::Mp3_128,
        StreamFormatArg::Mp3_320 => {
            if user.as_ref().map_or(false, |user| user.can_hq) {
                StreamFormat::Mp3_320
            } else {
                StreamFormat::Mp3_128
            }
        }
    };

    let track = client.track(args.id).await.ok();
    let bytes = session.fetch_full_track(args.id, format).await?;
    let path = args
        .output
        .unwrap_or_else(|| PathBuf::from(format!("{}.mp3", args.id)));
    std::fs::write(&path, &bytes)
        .with_context(|| format!("failed to write {}", path.display()))?;

    if json {
        let doc = serde_json::json!({
            "track_id": args.id,
            "title": track.as_ref().map(|track| track.title.clone()),
            "artist": track.as_ref().and_then(|track| track.artist.as_ref()).map(|artist| artist.name.clone()),
            "format": format.as_str(),
            "file": path,
            "bytes": bytes.len(),
            "user": user.as_ref().map(|user| user.name.clone()),
        });
        println!("{}", serde_json::to_string_pretty(&doc)?);
    } else {
        let title = track
            .as_ref()
            .map(|track| track.title.as_str())
            .unwrap_or("track");
        let artist = track
            .as_ref()
            .and_then(|track| track.artist.as_ref())
            .map(|artist| artist.name.as_str())
            .unwrap_or("unknown artist");
        println!(
            "Saved {} — {} ({}, {} bytes) to {}",
            title,
            artist,
            format.label(),
            bytes.len(),
            path.display()
        );
    }
    Ok(())
}

async fn account(json: bool) -> Result<()> {
    let arl = std::env::var("DEEZER_ARL")
        .context("set DEEZER_ARL to your Deezer ARL cookie")?;
    let session = DeezerSession::login(&arl).await?;
    let user = session
        .user()
        .context("Deezer returned no account profile")?;
    if json {
        let doc = serde_json::json!({
            "id": user.id,
            "name": user.name,
            "country": user.country,
            "can_hq": user.can_hq,
            "can_lossless": user.can_lossless,
            "best_format": session.best_format().as_str(),
        });
        println!("{}", serde_json::to_string_pretty(&doc)?);
    } else {
        println!("Account:   {} (id {})", user.name, user.id);
        println!("Country:   {}", user.country);
        println!("HQ:        {}", if user.can_hq { "yes" } else { "no" });
        println!(
            "Lossless:  {}",
            if user.can_lossless { "yes" } else { "no" }
        );
        println!("Streaming: {}", session.best_format().label());
    }
    Ok(())
}
