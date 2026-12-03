//! All widget code: search bar, result list, detail cards and tracklists.

use deenozor::models::{Album, Artist, Playlist, Track};
use deenozor::util::{format_duration, format_number};
use eframe::egui;

use crate::app::{Action, DeenozorApp, Detail, Kind, ResourceRef, Results};

impl DeenozorApp {
    pub(crate) fn search_panel(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("DEENOZOR").size(20.0).strong());
            ui.add_space(10.0);

            let field_width = (ui.available_width() - 270.0).max(160.0);
            let response = ui.add_sized(
                [field_width, 28.0],
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search tracks, albums, artists, playlists…"),
            );
            let submitted =
                response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            egui::ComboBox::from_id_salt("search_kind")
                .selected_text(self.kind.label())
                .width(110.0)
                .show_ui(ui, |ui| {
                    for kind in Kind::ALL {
                        ui.selectable_value(&mut self.kind, kind, kind.label());
                    }
                });

            let can_search = !self.query.trim().is_empty();
            let clicked = ui
                .add_enabled(can_search, egui::Button::new("Search"))
                .clicked();
            if clicked || (can_search && submitted) {
                *action = Some(Action::Search);
            }
        });
        ui.add_space(6.0);
    }

    pub(crate) fn status_bar(&self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if self.busy > 0 {
                ui.spinner();
            }
            ui.label(egui::RichText::new(self.status.as_str()).weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("public Deezer API · previews are 30s")
                        .weak()
                        .size(11.0),
                );
            });
        });
        ui.add_space(4.0);
    }

    pub(crate) fn results_panel(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Results").strong());
            if self.busy > 0 {
                ui.spinner();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {}",
                        self.kind.label(),
                        result_count(&self.results)
                    ))
                    .weak(),
                );
            });
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match &self.results {
                Results::Empty => {
                    ui.add_space(28.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("No results yet.").weak());
                        ui.label(egui::RichText::new("Search Deezer above.").weak().size(12.0));
                    });
                }
                Results::Tracks(page) => {
                    for (index, track) in page.data.iter().enumerate() {
                        let selected = self.selected == Some(ResourceRef::Track(track.id));
                        let text = format!(
                            "{:>2}. {}\n{} · {} · {}",
                            index + 1,
                            track.title,
                            artist_of(track),
                            album_of(track),
                            track
                                .duration
                                .map(format_duration)
                                .unwrap_or_else(|| "--:--".to_string())
                        );
                        if result_row(ui, selected, text) {
                            *action = Some(Action::Select(ResourceRef::Track(track.id)));
                        }
                    }
                }
                Results::Albums(page) => {
                    for (index, album) in page.data.iter().enumerate() {
                        let selected = self.selected == Some(ResourceRef::Album(album.id));
                        let text = format!(
                            "{:>2}. {}\n{} · {} · {}",
                            index + 1,
                            album.title,
                            album
                                .artist
                                .as_ref()
                                .map(|a| a.name.as_str())
                                .unwrap_or("Unknown artist"),
                            album
                                .release_date
                                .as_deref()
                                .and_then(|date| date.get(..4))
                                .unwrap_or("----"),
                            album
                                .nb_tracks
                                .map(|n| format!("{n} tracks"))
                                .unwrap_or_else(|| "album".to_string())
                        );
                        if result_row(ui, selected, text) {
                            *action = Some(Action::Select(ResourceRef::Album(album.id)));
                        }
                    }
                }
                Results::Artists(page) => {
                    for (index, artist) in page.data.iter().enumerate() {
                        let selected = self.selected == Some(ResourceRef::Artist(artist.id));
                        let text = format!(
                            "{:>2}. {}\n{} albums · {} fans",
                            index + 1,
                            artist.name,
                            artist
                                .nb_album
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            artist
                                .nb_fan
                                .map(format_number)
                                .unwrap_or_else(|| "-".to_string())
                        );
                        if result_row(ui, selected, text) {
                            *action = Some(Action::Select(ResourceRef::Artist(artist.id)));
                        }
                    }
                }
                Results::Playlists(page) => {
                    for (index, playlist) in page.data.iter().enumerate() {
                        let selected = self.selected == Some(ResourceRef::Playlist(playlist.id));
                        let text = format!(
                            "{:>2}. {}\n{} · {} tracks",
                            index + 1,
                            playlist.title,
                            playlist
                                .creator
                                .as_ref()
                                .map(|creator| creator.name.as_str())
                                .unwrap_or("-"),
                            playlist
                                .nb_tracks
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "-".to_string())
                        );
                        if result_row(ui, selected, text) {
                            *action = Some(Action::Select(ResourceRef::Playlist(playlist.id)));
                        }
                    }
                }
            });
    }

    pub(crate) fn detail_panel(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(10.0);
                match &self.detail {
                    Detail::None => {
                        if self.busy > 0 {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Loading…");
                            });
                        } else {
                            ui.add_space(48.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("Pick something to inspect.")
                                        .size(18.0),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Results and tracklists are clickable.",
                                    )
                                    .weak(),
                                );
                            });
                        }
                    }
                    Detail::Track(track) => track_detail(ui, track, action),
                    Detail::Album(album) => album_detail(ui, album, action),
                    Detail::Artist { artist, top } => artist_detail(ui, artist, top, action),
                    Detail::Playlist(playlist) => playlist_detail(ui, playlist, action),
                }
            });
    }
}

fn result_row(ui: &mut egui::Ui, selected: bool, text: String) -> bool {
    ui.selectable_label(selected, text.as_str())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn field(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.label(egui::RichText::new(label).weak());
    ui.label(value);
    ui.end_row();
}

fn artist_of(track: &Track) -> &str {
    track
        .artist
        .as_ref()
        .map(|artist| artist.name.as_str())
        .unwrap_or("Unknown artist")
}

fn album_of(track: &Track) -> &str {
    track
        .album
        .as_ref()
        .map(|album| album.title.as_str())
        .unwrap_or("—")
}

fn preview_filename(track: &Track) -> String {
    format!("{} - {}", artist_of(track), track.title)
}

fn track_list(
    ui: &mut egui::Ui,
    tracks: &[Track],
    number_by_position: bool,
    action: &mut Option<Action>,
) {
    for (index, track) in tracks.iter().enumerate() {
        let number = if number_by_position {
            track.track_position.unwrap_or((index + 1) as u32)
        } else {
            (index + 1) as u32
        };
        let text = format!(
            "{:>2}. {}\n{} · {}",
            number,
            track.title,
            artist_of(track),
            track
                .duration
                .map(format_duration)
                .unwrap_or_else(|| "--:--".to_string())
        );
        if result_row(ui, false, text) {
            *action = Some(Action::Select(ResourceRef::Track(track.id)));
        }
    }
}

fn open_button(ui: &mut egui::Ui, link: &Option<String>, action: &mut Option<Action>) {
    if let Some(link) = link {
        if ui.button("Open on Deezer").clicked() {
            *action = Some(Action::OpenLink(link.clone()));
        }
    }
}

fn track_detail(ui: &mut egui::Ui, track: &Track, action: &mut Option<Action>) {
    ui.label(egui::RichText::new(track.title.as_str()).size(24.0).strong());
    if let Some(artist) = &track.artist {
        ui.label(egui::RichText::new(artist.name.as_str()).size(16.0).weak());
    }
    ui.add_space(10.0);

    egui::Grid::new("track_meta")
        .num_columns(2)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            if let Some(album) = &track.album {
                field(ui, "Album", album.title.as_str());
            }
            if let Some(duration) = track.duration {
                field(ui, "Duration", &format_duration(duration));
            }
            if let Some(position) = track.track_position {
                let value = match track.disk_number {
                    Some(disk) => format!("disc {disk}, track {position}"),
                    None => format!("track {position}"),
                };
                field(ui, "Position", &value);
            }
            if let Some(rank) = track.rank {
                field(ui, "Rank", &format_number(rank));
            }
            if let Some(explicit) = track.explicit_lyrics {
                field(ui, "Explicit", if explicit { "yes" } else { "no" });
            }
            if let Some(isrc) = &track.isrc {
                field(ui, "ISRC", isrc.as_str());
            }
            if let Some(bpm) = track.bpm {
                if bpm > 0.0 {
                    field(ui, "BPM", &format!("{bpm:.1}"));
                }
            }
            field(ui, "Track ID", &track.id.to_string());
        });

    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        open_button(ui, &track.link, action);
        if track.preview.is_some() {
            let filename = preview_filename(track);
            if ui.button("Play preview").clicked() {
                *action = Some(Action::Preview {
                    track_id: track.id,
                    filename: filename.clone(),
                    play: true,
                });
            }
            if ui.button("Save preview").clicked() {
                *action = Some(Action::Preview {
                    track_id: track.id,
                    filename,
                    play: false,
                });
            }
        } else {
            ui.label(egui::RichText::new("No public preview.").weak());
        }
    });
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("Play uses your default audio player. Save writes to Downloads/Deenozor.")
            .weak()
            .size(12.0),
    );
}

fn album_detail(ui: &mut egui::Ui, album: &Album, action: &mut Option<Action>) {
    ui.label(egui::RichText::new(album.title.as_str()).size(24.0).strong());
    if let Some(artist) = &album.artist {
        ui.label(egui::RichText::new(artist.name.as_str()).size(16.0).weak());
    }
    ui.add_space(10.0);

    egui::Grid::new("album_meta")
        .num_columns(2)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            if let Some(date) = &album.release_date {
                field(ui, "Released", date.as_str());
            }
            if let Some(kind) = &album.record_type {
                field(ui, "Type", kind.as_str());
            }
            if let Some(tracks) = album.nb_tracks {
                field(ui, "Tracks", &tracks.to_string());
            }
            if let Some(duration) = album.duration {
                field(ui, "Duration", &format_duration(duration));
            }
            if let Some(label) = &album.label {
                field(ui, "Label", label.as_str());
            }
            if let Some(genres) = &album.genres {
                if !genres.data.is_empty() {
                    let names = genres
                        .data
                        .iter()
                        .map(|genre| genre.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    field(ui, "Genres", &names);
                }
            }
            if let Some(fans) = album.fans {
                field(ui, "Fans", &format_number(fans));
            }
            if let Some(upc) = &album.upc {
                field(ui, "UPC", upc.as_str());
            }
            field(ui, "Album ID", &album.id.to_string());
        });

    ui.add_space(12.0);
    open_button(ui, &album.link, action);

    if let Some(tracks) = &album.tracks {
        if !tracks.data.is_empty() {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Tracklist").strong());
            ui.add_space(4.0);
            track_list(ui, &tracks.data, true, action);
        }
    }
}

fn artist_detail(
    ui: &mut egui::Ui,
    artist: &Artist,
    top: &[Track],
    action: &mut Option<Action>,
) {
    ui.label(egui::RichText::new(artist.name.as_str()).size(24.0).strong());
    ui.add_space(10.0);

    egui::Grid::new("artist_meta")
        .num_columns(2)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            if let Some(albums) = artist.nb_album {
                field(ui, "Albums", &albums.to_string());
            }
            if let Some(fans) = artist.nb_fan {
                field(ui, "Fans", &format_number(fans));
            }
            if let Some(radio) = artist.radio {
                field(ui, "Radio", if radio { "yes" } else { "no" });
            }
            field(ui, "Artist ID", &artist.id.to_string());
        });

    ui.add_space(12.0);
    open_button(ui, &artist.link, action);

    if !top.is_empty() {
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Top tracks").strong());
        ui.add_space(4.0);
        track_list(ui, top, false, action);
    }
}

fn playlist_detail(ui: &mut egui::Ui, playlist: &Playlist, action: &mut Option<Action>) {
    ui.label(
        egui::RichText::new(playlist.title.as_str())
            .size(24.0)
            .strong(),
    );
    if let Some(creator) = &playlist.creator {
        ui.label(egui::RichText::new(creator.name.as_str()).size(16.0).weak());
    }
    ui.add_space(10.0);

    egui::Grid::new("playlist_meta")
        .num_columns(2)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            if let Some(tracks) = playlist.nb_tracks {
                field(ui, "Tracks", &tracks.to_string());
            }
            if let Some(duration) = playlist.duration {
                field(ui, "Duration", &format_duration(duration));
            }
            if let Some(fans) = playlist.fans {
                field(ui, "Fans", &format_number(fans));
            }
            if let Some(public) = playlist.public {
                field(ui, "Public", if public { "yes" } else { "no" });
            }
            if let Some(created) = &playlist.creation_date {
                field(ui, "Created", created.as_str());
            }
            field(ui, "Playlist ID", &playlist.id.to_string());
        });

    if let Some(description) = &playlist.description {
        if !description.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(description.as_str()).weak());
        }
    }

    ui.add_space(12.0);
    open_button(ui, &playlist.link, action);

    if let Some(tracks) = &playlist.tracks {
        if !tracks.data.is_empty() {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Tracks").strong());
            ui.add_space(4.0);
            track_list(ui, &tracks.data, false, action);
        }
    }
}

fn result_count(results: &Results) -> usize {
    results.len()
}
