//! Human-readable rendering of Deezer models (tables and detail cards).

use comfy_table::{Cell, Table};
use deenozor::models::{Album, Artist, Genre, Page, Playlist, Radio, Track};
use deenozor::util::{clip, format_duration, format_number};

/// Print a section heading with an underline.
pub fn section(title: &str) {
    println!();
    println!("{title}");
    println!("{}", "─".repeat(title.chars().count().max(3)));
}

fn details(heading: &str, rows: &[(&str, String)]) {
    println!();
    println!("{heading}");
    let width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0);
    for (label, value) in rows {
        let padded = format!("{label}:");
        println!("  {padded:<width$}  {value}", width = width + 1);
    }
}

fn summary(shown: usize, total: Option<u64>, plural: &str) {
    match total {
        Some(total) if total as usize > shown => {
            println!("Showing {shown} of {} {plural}.", format_number(total))
        }
        _ => println!("{shown} {plural}."),
    }
}

fn artist_name(track: &Track) -> String {
    track
        .artist
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "Unknown artist".to_string())
}

fn album_title(track: &Track) -> String {
    track
        .album
        .as_ref()
        .map(|a| a.title.clone())
        .unwrap_or_default()
}

fn track_table(tracks: &[Track], start: usize) -> Table {
    let mut table = Table::new();
    table.set_header(vec!["#", "Title", "Artist", "Album", "Time", "ID"]);
    for (offset, track) in tracks.iter().enumerate() {
        table.add_row(vec![
            Cell::new(start + offset + 1),
            Cell::new(clip(&track.title, 48)),
            Cell::new(clip(&artist_name(track), 24)),
            Cell::new(clip(&album_title(track), 28)),
            Cell::new(
                track
                    .duration
                    .map(format_duration)
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::new(track.id),
        ]);
    }
    table
}

/// Render a page of tracks as a table.
pub fn tracks(page: &Page<Track>, start: usize) {
    if page.is_empty() {
        println!("No tracks found.");
        return;
    }
    println!("{table}", table = track_table(&page.data, start));
    summary(page.len(), page.total, "tracks");
}

/// Render a page of albums as a table.
pub fn albums(page: &Page<Album>) {
    if page.is_empty() {
        println!("No albums found.");
        return;
    }
    let mut table = Table::new();
    table.set_header(vec!["#", "Album", "Artist", "Tracks", "Year", "ID"]);
    for (index, album) in page.data.iter().enumerate() {
        let artist = album
            .artist
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let year = album
            .release_date
            .as_deref()
            .and_then(|date| date.get(..4))
            .unwrap_or("-");
        table.add_row(vec![
            Cell::new(index + 1),
            Cell::new(clip(&album.title, 40)),
            Cell::new(clip(&artist, 24)),
            Cell::new(
                album
                    .nb_tracks
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::new(year),
            Cell::new(album.id),
        ]);
    }
    println!("{table}");
    summary(page.len(), page.total, "albums");
}

/// Render a page of artists as a table.
pub fn artists(page: &Page<Artist>) {
    if page.is_empty() {
        println!("No artists found.");
        return;
    }
    let mut table = Table::new();
    table.set_header(vec!["#", "Artist", "Albums", "Fans", "ID"]);
    for (index, artist) in page.data.iter().enumerate() {
        table.add_row(vec![
            Cell::new(index + 1),
            Cell::new(clip(&artist.name, 40)),
            Cell::new(
                artist
                    .nb_album
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::new(
                artist
                    .nb_fan
                    .map(format_number)
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::new(artist.id),
        ]);
    }
    println!("{table}");
    summary(page.len(), page.total, "artists");
}

/// Render a page of playlists as a table.
pub fn playlists(page: &Page<Playlist>) {
    if page.is_empty() {
        println!("No playlists found.");
        return;
    }
    let mut table = Table::new();
    table.set_header(vec!["#", "Playlist", "Creator", "Tracks", "Fans", "ID"]);
    for (index, playlist) in page.data.iter().enumerate() {
        let creator = playlist
            .creator
            .as_ref()
            .map(|c| c.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "-".to_string());
        table.add_row(vec![
            Cell::new(index + 1),
            Cell::new(clip(&playlist.title, 36)),
            Cell::new(clip(&creator, 24)),
            Cell::new(
                playlist
                    .nb_tracks
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::new(
                playlist
                    .fans
                    .map(format_number)
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::new(playlist.id),
        ]);
    }
    println!("{table}");
    summary(page.len(), page.total, "playlists");
}

/// Render a page of genres as a table.
pub fn genres(page: &Page<Genre>) {
    if page.is_empty() {
        println!("No genres found.");
        return;
    }
    let mut table = Table::new();
    table.set_header(vec!["ID", "Genre"]);
    for genre in &page.data {
        table.add_row(vec![Cell::new(genre.id), Cell::new(&genre.name)]);
    }
    println!("{table}");
    summary(page.len(), page.total, "genres");
}

/// Render a page of radio stations as a table.
pub fn radios(page: &Page<Radio>) {
    if page.is_empty() {
        println!("No radio stations found.");
        return;
    }
    let mut table = Table::new();
    table.set_header(vec!["ID", "Radio", "Description"]);
    for radio in &page.data {
        table.add_row(vec![
            Cell::new(radio.id),
            Cell::new(clip(&radio.title, 36)),
            Cell::new(clip(radio.description.as_deref().unwrap_or(""), 60)),
        ]);
    }
    println!("{table}");
    summary(page.len(), page.total, "radio stations");
}

/// Render a single track as a detail card.
pub fn track(track: &Track) {
    let mut rows: Vec<(&str, String)> = vec![("ID", track.id.to_string())];

    if let Some(artist) = &track.artist {
        rows.push(("Artist", format!("{} (id {})", artist.name, artist.id)));
    }
    if let Some(album) = &track.album {
        rows.push(("Album", format!("{} (id {})", album.title, album.id)));
    }
    if let Some(duration) = track.duration {
        rows.push(("Duration", format_duration(duration)));
    }
    if let Some(position) = track.track_position {
        let value = match track.disk_number {
            Some(disk) => format!("disc {disk}, track {position}"),
            None => format!("track {position}"),
        };
        rows.push(("Position", value));
    }
    if let Some(rank) = track.rank {
        rows.push(("Rank", format_number(rank)));
    }
    if let Some(explicit) = track.explicit_lyrics {
        rows.push(("Explicit", yes_no(explicit)));
    }
    if let Some(isrc) = &track.isrc {
        rows.push(("ISRC", isrc.clone()));
    }
    if let Some(bpm) = track.bpm {
        if bpm > 0.0 {
            rows.push(("BPM", format!("{bpm:.1}")));
        }
    }
    if let Some(contributors) = &track.contributors {
        if !contributors.is_empty() {
            let names = contributors
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            rows.push(("Contributors", clip(&names, 80)));
        }
    }
    if let Some(preview) = &track.preview {
        rows.push(("Preview", preview.clone()));
    }
    if let Some(link) = &track.link {
        rows.push(("Link", link.clone()));
    }

    details(&format!("Track: {}", track.title), &rows);
}

/// Render an album as a detail card, followed by its tracklist if present.
pub fn album(album: &Album) {
    let mut rows: Vec<(&str, String)> = vec![("ID", album.id.to_string())];

    if let Some(artist) = &album.artist {
        rows.push(("Artist", format!("{} (id {})", artist.name, artist.id)));
    }
    if let Some(date) = &album.release_date {
        rows.push(("Released", date.clone()));
    }
    if let Some(kind) = &album.record_type {
        rows.push(("Type", kind.clone()));
    }
    let count = album
        .nb_tracks
        .or_else(|| album.tracks.as_ref().map(|p| p.data.len() as u64));
    if let Some(count) = count {
        rows.push(("Tracks", count.to_string()));
    }
    if let Some(duration) = album.duration {
        rows.push(("Duration", format_duration(duration)));
    }
    if let Some(label) = &album.label {
        rows.push(("Label", label.clone()));
    }
    let genres = album
        .genres
        .as_ref()
        .filter(|page| !page.data.is_empty())
        .map(|page| {
            page.data
                .iter()
                .map(|genre| genre.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .or_else(|| album.genre_id.map(|id| format!("genre {id}")));
    if let Some(genres) = genres {
        rows.push(("Genres", genres));
    }
    if let Some(fans) = album.fans {
        rows.push(("Fans", format_number(fans)));
    }
    if let Some(upc) = &album.upc {
        rows.push(("UPC", upc.clone()));
    }
    if let Some(explicit) = album.explicit_lyrics {
        rows.push(("Explicit", yes_no(explicit)));
    }
    if let Some(link) = &album.link {
        rows.push(("Link", link.clone()));
    }

    details(&format!("Album: {}", album.title), &rows);

    if let Some(tracks) = &album.tracks {
        if !tracks.is_empty() {
            section("Tracklist");
            let start = tracks
                .data
                .first()
                .and_then(|t| t.track_position)
                .map(|pos| (pos as usize).saturating_sub(1))
                .unwrap_or(0);
            println!("{}", track_table(&tracks.data, start));
        }
    }
}

/// Render an artist as a detail card.
pub fn artist(artist: &Artist) {
    let mut rows: Vec<(&str, String)> = vec![("ID", artist.id.to_string())];

    if let Some(albums) = artist.nb_album {
        rows.push(("Albums", albums.to_string()));
    }
    if let Some(fans) = artist.nb_fan {
        rows.push(("Fans", format_number(fans)));
    }
    if let Some(radio) = artist.radio {
        rows.push(("Radio", yes_no(radio)));
    }
    if let Some(link) = &artist.link {
        rows.push(("Link", link.clone()));
    }

    details(&format!("Artist: {}", artist.name), &rows);
}

/// Render a playlist as a detail card, followed by its tracks if present.
pub fn playlist(playlist: &Playlist) {
    let mut rows: Vec<(&str, String)> = vec![("ID", playlist.id.to_string())];

    if let Some(creator) = &playlist.creator {
        rows.push(("Creator", format!("{} (id {})", creator.name, creator.id)));
    }
    if let Some(description) = &playlist.description {
        if !description.is_empty() {
            rows.push(("Description", clip(description, 100)));
        }
    }
    if let Some(count) = playlist.nb_tracks {
        rows.push(("Tracks", count.to_string()));
    }
    if let Some(duration) = playlist.duration {
        rows.push(("Duration", format_duration(duration)));
    }
    if let Some(fans) = playlist.fans {
        rows.push(("Fans", format_number(fans)));
    }
    if let Some(public) = playlist.public {
        rows.push(("Public", yes_no(public)));
    }
    if let Some(collaborative) = playlist.collaborative {
        if collaborative {
            rows.push(("Collaborative", "yes".to_string()));
        }
    }
    if let Some(created) = &playlist.creation_date {
        rows.push(("Created", created.clone()));
    }
    if let Some(link) = &playlist.link {
        rows.push(("Link", link.clone()));
    }

    details(&format!("Playlist: {}", playlist.title), &rows);

    if let Some(tracks) = &playlist.tracks {
        if !tracks.is_empty() {
            section("Tracks");
            println!("{}", track_table(&tracks.data, 0));
        }
    }
}

/// Render a genre as a detail card.
pub fn genre(genre: &Genre) {
    let rows: Vec<(&str, String)> = vec![("ID", genre.id.to_string())];
    details(&format!("Genre: {}", genre.name), &rows);
}

/// Render a radio station as a detail card.
pub fn radio(radio: &Radio) {
    let mut rows: Vec<(&str, String)> = vec![("ID", radio.id.to_string())];
    if let Some(description) = &radio.description {
        if !description.is_empty() {
            rows.push(("Description", clip(description, 100)));
        }
    }
    if let Some(link) = &radio.share {
        rows.push(("Link", link.clone()));
    }
    details(&format!("Radio: {}", radio.title), &rows);
}

fn yes_no(value: bool) -> String {
    if value {
        "yes".to_string()
    } else {
        "no".to_string()
    }
}
