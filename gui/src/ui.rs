//! Widgets: search, results, detail cards, tracklists, player and login.

use std::time::Duration;

use deenozor::models::{Album, Artist, Playlist, Track};
use deenozor::util::{clip, format_duration, format_number};
use eframe::egui;

use crate::app::{Action, DeenozorApp, Detail, Kind, PlaybackState, ResourceRef, Results};

impl DeenozorApp {
    pub(crate) fn search_panel(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("DEENOZOR").size(20.0).strong());
            ui.add_space(10.0);

            let field_width = (ui.available_width() - 470.0).max(150.0);
            let response = ui.add_sized(
                [field_width, 28.0],
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search tracks, albums, artists, playlists…"),
            );
            let submitted =
                response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            egui::ComboBox::from_id_salt("search_kind")
                .selected_text(self.kind.label())
                .width(104.0)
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

            match self.user() {
                Some(user) => {
                    ui.label(
                        egui::RichText::new(clip(&user.name, 18))
                            .weak()
                            .size(12.0),
                    );
                    let tier = if user.can_lossless {
                        "HiFi"
                    } else if user.can_hq {
                        "HQ"
                    } else {
                        "128"
                    };
                    ui.label(egui::RichText::new(tier).weak().size(11.0));
                    if ui.button("Sign out").clicked() {
                        *action = Some(Action::Logout);
                    }
                }
                None => {
                    let label = if self.login_busy {
                        "Signing in…"
                    } else {
                        "Sign in"
                    };
                    if ui
                        .add_enabled(!self.login_busy, egui::Button::new(label))
                        .clicked()
                    {
                        *action = Some(Action::OpenLogin);
                    }
                }
            }
        });
        ui.add_space(6.0);
    }

    pub(crate) fn login_window(
        &mut self,
        ctx: &egui::Context,
        action: &mut Option<Action>,
    ) {
        if !self.login_open {
            return;
        }
        let mut open = self.login_open;
        egui::Window::new("Sign in to Deezer")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label(
                    "Paste your Deezer ARL cookie. It is stored locally and sent only to deezer.com.",
                );
                ui.label(
                    egui::RichText::new(
                        "Deezer web > DevTools > Application > Cookies > arl. Paste the value.",
                    )
                    .weak()
                    .size(11.0),
                );
                ui.add_space(8.0);

                let response = ui.add_sized(
                    [440.0, 26.0],
                    egui::TextEdit::singleline(&mut self.login_arl)
                        .password(true)
                        .hint_text("ARL value"),
                );
                let entered =
                    response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ready = !self.login_busy && !self.login_arl.trim().is_empty();
                    if ui
                        .add_enabled(ready, egui::Button::new("Sign in"))
                        .clicked()
                        || (ready && entered)
                    {
                        *action = Some(Action::SubmitLogin);
                    }
                    if self.login_busy {
                        ui.spinner();
                        ui.label("Checking with Deezer…");
                    }
                });

                if let Some(error) = &self.login_error {
                    ui.add_space(6.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(220, 95, 95),
                        egui::RichText::new(error).size(11.0),
                    );
                }
            });
        self.login_open = open;
    }

    pub(crate) fn status_bar(&self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if self.busy > 0 {
                ui.spinner();
            }
            ui.label(egui::RichText::new(self.status.as_str()).weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mode = if self.user().is_some() {
                    "Deezer · full tracks"
                } else {
                    "Deezer · 30s previews"
                };
                ui.label(egui::RichText::new(mode).weak().size(11.0));
            });
        });
        ui.add_space(4.0);
    }

    pub(crate) fn player_panel(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let total_width = ui.available_width();
        let now_playing = self.now_playing().cloned();
        let state = self.playback_state();
        let duration = self.playback_duration();
        let position = self.playback_position();
        let full = self.playing_full();
        let mut volume = self.volume();

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let left_width = (total_width * 0.31).max(210.0);
            let center_width = (total_width * 0.45).max(300.0);

            ui.allocate_ui_with_layout(
                egui::vec2(left_width, 70.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| match &now_playing {
                    Some(track) => {
                        cover(ui, track_cover(track), 54.0);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(track.title.as_str()).strong());
                            ui.label(egui::RichText::new(artist_of(track)).weak().size(12.0));
                            let badge = if full { "FULL" } else { "PREVIEW" };
                            let color = if full {
                                egui::Color32::from_rgb(120, 220, 150)
                            } else {
                                egui::Color32::from_rgb(120, 190, 255)
                            };
                            ui.label(
                                egui::RichText::new(badge)
                                    .weak()
                                    .size(10.0)
                                    .color(color),
                            );
                        });
                    }
                    None => {
                        cover(ui, None, 54.0);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Nothing playing").weak());
                            ui.label(
                                egui::RichText::new("Press play on a track.")
                                    .weak()
                                    .size(11.0),
                            );
                        });
                    }
                },
            );

            ui.allocate_ui_with_layout(
                egui::vec2(center_width, 70.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    let enabled = now_playing.is_some();
                    ui.horizontal(|ui| {
                        let pad = ((ui.available_width() - 158.0) / 2.0).max(0.0);
                        ui.add_space(pad);
                        if ui
                            .add_enabled(enabled, egui::Button::new("|<"))
                            .clicked()
                        {
                            *action = Some(Action::PreviousTrack);
                        }
                        let label = if state == PlaybackState::Playing {
                            "Pause"
                        } else {
                            "Play"
                        };
                        if ui
                            .add_sized([58.0, 28.0], egui::Button::new(label))
                            .clicked()
                        {
                            *action = Some(Action::TogglePlay);
                        }
                        if ui
                            .add_enabled(enabled, egui::Button::new(">|"))
                            .clicked()
                        {
                            *action = Some(Action::NextTrack);
                        }
                    });

                    let duration_secs = duration.as_secs_f32().max(0.1);
                    let position_secs = position.as_secs_f32().clamp(0.0, duration_secs);
                    let progress_width = ui.available_width().min(360.0);
                    let (response, rect) =
                        progress_bar(ui, position_secs / duration_secs, progress_width);
                    if response.clicked() || response.dragged() {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            let fraction =
                                ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                            self.seek_to(Duration::from_secs_f32(fraction * duration_secs));
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format_duration(position_secs as u64))
                                .weak()
                                .size(10.0),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format_duration(duration_secs as u64))
                                .weak()
                                .size(10.0),
                        );
                    });
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized(
                        [110.0, 18.0],
                        egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false),
                    )
                    .changed()
                {
                    self.set_volume(volume);
                }
                ui.label(egui::RichText::new("Vol").weak().size(11.0));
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
                        ui.label(
                            egui::RichText::new("Search Deezer above.")
                                .weak()
                                .size(12.0),
                        );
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
                        ui.horizontal(|ui| {
                            if play_button(ui) {
                                *action = Some(Action::PlayQueue {
                                    tracks: page.data.clone(),
                                    index,
                                });
                            }
                            let response = ui
                                .selectable_label(selected, text.as_str())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if response.double_clicked() {
                                *action = Some(Action::PlayQueue {
                                    tracks: page.data.clone(),
                                    index,
                                });
                            } else if response.clicked() {
                                *action = Some(Action::Select(ResourceRef::Track(track.id)));
                            }
                        });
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
                                        "Results and tracklists are clickable. Sign in for full tracks.",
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

fn play_button(ui: &mut egui::Ui) -> bool {
    ui.add_sized([28.0, 22.0], egui::Button::new("▶"))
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

fn track_cover(track: &Track) -> Option<&str> {
    track
        .album
        .as_ref()
        .and_then(|album| album.cover_medium.as_deref())
        .or_else(|| {
            track
                .album
                .as_ref()
                .and_then(|album| album.cover_small.as_deref())
        })
}

fn album_cover(album: &Album) -> Option<&str> {
    album
        .cover_medium
        .as_deref()
        .or(album.cover_small.as_deref())
        .or(album.cover.as_deref())
}

fn artist_cover(artist: &Artist) -> Option<&str> {
    artist
        .picture_medium
        .as_deref()
        .or(artist.picture_small.as_deref())
        .or(artist.picture.as_deref())
}

fn playlist_cover(playlist: &Playlist) -> Option<&str> {
    playlist
        .picture_medium
        .as_deref()
        .or(playlist.picture_small.as_deref())
        .or(playlist.picture.as_deref())
}

fn cover(ui: &mut egui::Ui, url: Option<&str>, size: f32) {
    let size = egui::vec2(size, size);
    match url {
        Some(url) => {
            ui.add(egui::Image::new(url).fit_to_exact_size(size));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(
                rect,
                egui::CornerRadius::same(6),
                egui::Color32::from_rgb(35, 37, 47),
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "♪",
                egui::FontId::proportional(size.y * 0.35),
                egui::Color32::from_gray(120),
            );
        }
    }
}

fn progress_bar(
    ui: &mut egui::Ui,
    fraction: f32,
    width: f32,
) -> (egui::Response, egui::Rect) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::click_and_drag());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(4),
        egui::Color32::from_rgb(48, 50, 60),
    );
    let fill_width = rect.width() * fraction.clamp(0.0, 1.0);
    let fill = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.left() + fill_width, rect.bottom()),
    );
    painter.rect_filled(
        fill,
        egui::CornerRadius::same(4),
        egui::Color32::from_rgb(120, 190, 255),
    );
    (response, rect)
}

fn detail_header(
    ui: &mut egui::Ui,
    cover_url: Option<&str>,
    body: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal_top(|ui| {
        cover(ui, cover_url, 140.0);
        ui.add_space(12.0);
        ui.vertical(body);
    });
}

fn track_detail(ui: &mut egui::Ui, track: &Track, action: &mut Option<Action>) {
    detail_header(ui, track_cover(track), |ui| {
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
            if ui.button("Play").clicked() {
                *action = Some(Action::PlayQueue {
                    tracks: vec![track.clone()],
                    index: 0,
                });
            }
            if track.preview.is_some() {
                if ui.button("Save preview").clicked() {
                    *action = Some(Action::SavePreview {
                        track_id: track.id,
                        filename: preview_filename(track),
                    });
                }
            } else {
                ui.label(egui::RichText::new("No public preview.").weak());
            }
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "Signed in: Play streams the full track natively. Signed out: 30-second preview. Save writes to Downloads/Deenozor.",
            )
            .weak()
            .size(11.0),
        );
    });
}

fn album_detail(ui: &mut egui::Ui, album: &Album, action: &mut Option<Action>) {
    detail_header(ui, album_cover(album), |ui| {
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
                field(ui, "Album ID", &album.id.to_string());
            });

        ui.add_space(12.0);
        if let Some(tracks) = &album.tracks {
            if !tracks.data.is_empty() && ui.button("Play all").clicked() {
                *action = Some(Action::PlayQueue {
                    tracks: tracks.data.clone(),
                    index: 0,
                });
            }
        }
    });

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
    detail_header(ui, artist_cover(artist), |ui| {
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
        if !top.is_empty() && ui.button("Play top tracks").clicked() {
            *action = Some(Action::PlayQueue {
                tracks: top.to_vec(),
                index: 0,
            });
        }
    });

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
    detail_header(ui, playlist_cover(playlist), |ui| {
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
        if let Some(tracks) = &playlist.tracks {
            if !tracks.data.is_empty() && ui.button("Play all").clicked() {
                *action = Some(Action::PlayQueue {
                    tracks: tracks.data.clone(),
                    index: 0,
                });
            }
        }
    });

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
        ui.horizontal(|ui| {
            if play_button(ui) {
                *action = Some(Action::PlayQueue {
                    tracks: tracks.to_vec(),
                    index,
                });
            }
            let response = ui
                .selectable_label(false, text.as_str())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.double_clicked() {
                *action = Some(Action::PlayQueue {
                    tracks: tracks.to_vec(),
                    index,
                });
            } else if response.clicked() {
                *action = Some(Action::Select(ResourceRef::Track(track.id)));
            }
        });
    }
}

fn result_count(results: &Results) -> usize {
    results.len()
}
