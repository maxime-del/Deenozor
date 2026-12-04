//! Application state, native Deezer session and playback queue.
//!
//! Search/browse metadata comes from the public API. When an ARL session is
//! present, pressing play fetches the full encrypted stream, decrypts it in the
//! worker and hands PCM-ready MP3 bytes to rodio. Without a session it falls
//! back to the public 30-second preview.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use deenozor::models::{Album, Artist, Page, Playlist, Track};
use deenozor::util::sanitize_filename;
use deenozor::{DeezerClient, DeezerSession, StreamFormat, UserProfile};
use eframe::egui;

use crate::audio::AudioEngine;
use crate::settings::Settings;

/// What kind of resource the search box queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Track,
    Album,
    Artist,
    Playlist,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Track, Kind::Album, Kind::Artist, Kind::Playlist];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Track => "Tracks",
            Kind::Album => "Albums",
            Kind::Artist => "Artists",
            Kind::Playlist => "Playlists",
        }
    }
}

/// A Deezer resource the UI can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceRef {
    Track(u64),
    Album(u64),
    Artist(u64),
    Playlist(u64),
}

/// The current search result page.
#[derive(Debug)]
pub enum Results {
    Empty,
    Tracks(Page<Track>),
    Albums(Page<Album>),
    Artists(Page<Artist>),
    Playlists(Page<Playlist>),
}

impl Results {
    pub fn len(&self) -> usize {
        match self {
            Results::Empty => 0,
            Results::Tracks(page) => page.len(),
            Results::Albums(page) => page.len(),
            Results::Artists(page) => page.len(),
            Results::Playlists(page) => page.len(),
        }
    }
}

/// The detail view shown in the right-hand pane.
#[derive(Debug)]
pub enum Detail {
    None,
    Track(Track),
    Album(Album),
    Artist { artist: Artist, top: Vec<Track> },
    Playlist(Playlist),
}

/// State of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Idle,
    Loading,
    Playing,
    Paused,
    Error,
}

/// UI intents produced during a frame, applied after the panels are drawn.
pub enum Action {
    Search,
    Select(ResourceRef),
    SavePreview {
        track_id: u64,
        filename: String,
    },
    PlayQueue {
        tracks: Vec<Track>,
        index: usize,
    },
    TogglePlay,
    NextTrack,
    PreviousTrack,
    OpenLogin,
    SubmitLogin,
    Logout,
}

enum Msg {
    Search {
        generation: u64,
        result: Result<Results, String>,
    },
    Detail {
        generation: u64,
        result: Result<Detail, String>,
    },
    SavePreview {
        result: Result<PathBuf, String>,
    },
    AudioReady {
        generation: u64,
        result: Result<AudioPayload, String>,
    },
    Login {
        result: Result<DeezerSession, String>,
        arl: String,
    },
}

struct AudioPayload {
    bytes: Vec<u8>,
    full: bool,
    warning: Option<String>,
    duration_hint: Option<Duration>,
}

pub struct DeenozorApp {
    client: DeezerClient,
    runtime: tokio::runtime::Runtime,
    sender: Sender<Msg>,
    receiver: Receiver<Msg>,

    pub(crate) query: String,
    pub(crate) kind: Kind,
    pub(crate) results: Results,
    pub(crate) selected: Option<ResourceRef>,
    pub(crate) detail: Detail,
    pub(crate) status: String,
    pub(crate) busy: u32,

    pub(crate) login_open: bool,
    pub(crate) login_arl: String,
    pub(crate) login_busy: bool,
    pub(crate) login_error: Option<String>,
    session: Option<DeezerSession>,
    settings: Settings,

    audio: AudioEngine,
    now_playing: Option<Track>,
    playing_full: bool,
    playback_state: PlaybackState,
    playback_duration: Duration,
    volume: f32,
    queue: Vec<Track>,
    queue_index: usize,

    pending_initial_search: bool,
    search_generation: u64,
    detail_generation: u64,
    play_generation: u64,
}

impl DeenozorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let (sender, receiver) = mpsc::channel();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to start the async runtime");
        let client = DeezerClient::new().expect("failed to create the Deezer client");
        let mut audio = AudioEngine::new();
        audio.set_volume(0.8);

        let initial_query = std::env::args()
            .skip(1)
            .filter(|arg| !arg.starts_with("--"))
            .collect::<Vec<_>>()
            .join(" ");
        let pending_initial_search = !initial_query.trim().is_empty();

        let mut app = Self {
            client,
            runtime,
            sender,
            receiver,
            query: initial_query,
            kind: Kind::Track,
            results: Results::Empty,
            selected: None,
            detail: Detail::None,
            status: "Search Deezer to get started — press Enter.".to_string(),
            busy: 0,
            login_open: false,
            login_arl: String::new(),
            login_busy: false,
            login_error: None,
            session: None,
            settings: Settings::load(),
            audio,
            now_playing: None,
            playing_full: false,
            playback_state: PlaybackState::Idle,
            playback_duration: Duration::from_secs(30),
            volume: 0.8,
            queue: Vec::new(),
            queue_index: 0,
            pending_initial_search,
            search_generation: 0,
            detail_generation: 0,
            play_generation: 0,
        };

        if let Some(arl) = app.settings.arl.clone() {
            app.start_login(&cc.egui_ctx, arl);
        }
        app
    }

    pub(crate) fn handle(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Search => self.start_search(ctx),
            Action::Select(resource) => self.start_detail(ctx, resource),
            Action::SavePreview {
                track_id,
                filename,
            } => self.start_save_preview(ctx, track_id, filename),
            Action::PlayQueue { tracks, index } => self.play_queue(ctx, tracks, index),
            Action::TogglePlay => self.toggle_playback(ctx),
            Action::NextTrack => self.next_track(ctx),
            Action::PreviousTrack => self.previous_track(ctx),
            Action::OpenLogin => {
                self.login_open = true;
                self.login_error = None;
                self.login_arl.clear();
            }
            Action::SubmitLogin => {
                let arl = self.login_arl.clone();
                self.start_login(ctx, arl);
            }
            Action::Logout => {
                self.session = None;
                self.playing_full = false;
                self.settings.arl = None;
                if let Err(error) = self.settings.save() {
                    self.status = error;
                } else {
                    self.status = "Signed out — previews only.".to_string();
                }
                self.login_open = false;
                self.login_error = None;
                self.login_arl.clear();
            }
        }
    }

    // ------------------------------------------------------------------
    // Account
    // ------------------------------------------------------------------

    fn start_login(&mut self, ctx: &egui::Context, arl: String) {
        let arl = arl.trim().to_string();
        if arl.is_empty() {
            self.login_error = Some("ARL empty.".to_string());
            return;
        }
        self.login_busy = true;
        self.login_error = None;
        self.busy += 1;
        self.status = "Signing in to Deezer…".to_string();

        let sender = self.sender.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = DeezerSession::login(&arl).await.map_err(as_string);
            let _ = sender.send(Msg::Login { result, arl });
            ctx.request_repaint();
        });
    }

    pub(crate) fn user(&self) -> Option<UserProfile> {
        self.session.as_ref().and_then(|session| session.user())
    }

    pub(crate) fn playing_full(&self) -> bool {
        self.playing_full
    }

    // ------------------------------------------------------------------
    // Search and detail loading
    // ------------------------------------------------------------------

    fn start_search(&mut self, ctx: &egui::Context) {
        let query = self.query.trim().to_string();
        if query.is_empty() {
            self.status = "Type something to search for.".to_string();
            return;
        }

        self.search_generation += 1;
        self.detail_generation += 1;
        let generation = self.search_generation;
        let kind = self.kind;

        self.results = Results::Empty;
        self.selected = None;
        self.detail = Detail::None;
        self.busy += 1;
        self.status = format!("Searching {} for \"{query}\"…", kind.label().to_lowercase());

        let sender = self.sender.clone();
        let client = self.client.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = run_search(&client, &query, kind).await;
            let _ = sender.send(Msg::Search { generation, result });
            ctx.request_repaint();
        });
    }

    fn start_detail(&mut self, ctx: &egui::Context, resource: ResourceRef) {
        self.detail_generation += 1;
        let generation = self.detail_generation;

        self.selected = Some(resource);
        self.detail = Detail::None;
        self.busy += 1;
        self.status = "Loading…".to_string();

        let sender = self.sender.clone();
        let client = self.client.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = run_detail(&client, resource).await;
            let _ = sender.send(Msg::Detail { generation, result });
            ctx.request_repaint();
        });
    }

    fn start_save_preview(&mut self, ctx: &egui::Context, track_id: u64, filename: String) {
        self.busy += 1;
        self.status = "Saving preview…".to_string();

        let sender = self.sender.clone();
        let client = self.client.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = run_save_preview(&client, track_id, &filename).await;
            let _ = sender.send(Msg::SavePreview { result });
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------------
    // Playback
    // ------------------------------------------------------------------

    fn play_queue(&mut self, ctx: &egui::Context, tracks: Vec<Track>, index: usize) {
        if tracks.is_empty() {
            return;
        }
        self.queue = tracks;
        self.queue_index = index.min(self.queue.len() - 1);
        self.start_current(ctx);
    }

    fn start_current(&mut self, ctx: &egui::Context) {
        let Some(track) = self.queue.get(self.queue_index).cloned() else {
            return;
        };

        self.audio.stop();
        self.now_playing = Some(track.clone());
        self.play_generation += 1;
        let generation = self.play_generation;
        self.playback_state = PlaybackState::Loading;
        self.playback_duration = track
            .duration
            .map(Duration::from_secs)
            .filter(|duration| !duration.is_zero())
            .unwrap_or_else(|| Duration::from_secs(30));
        self.busy += 1;

        let session = self.session.clone();
        let full_requested = session.is_some();
        self.status = if full_requested {
            format!("Loading full track: {}", track.title)
        } else {
            format!("Loading preview: {}", track.title)
        };

        let client = self.client.clone();
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        let preview = track.preview.clone();
        let track_id = track.id;
        let duration_hint = track
            .duration
            .map(Duration::from_secs)
            .filter(|duration| !duration.is_zero());
        let format = session
            .as_ref()
            .map(|session| session.best_format())
            .unwrap_or(StreamFormat::Mp3_128);

        self.runtime.spawn(async move {
            let mut warning = None;
            if let Some(session) = session {
                match session.fetch_full_track(track_id, format).await {
                    Ok(bytes) => {
                        let _ = sender.send(Msg::AudioReady {
                            generation,
                            result: Ok(AudioPayload {
                                bytes,
                                full: true,
                                warning: None,
                                duration_hint,
                            }),
                        });
                        ctx.request_repaint();
                        return;
                    }
                    Err(error) => warning = Some(error.to_string()),
                }
            }

            let result = match preview {
                Some(url) => match client.fetch_bytes(&url).await {
                    Ok(bytes) => Ok(AudioPayload {
                        bytes,
                        full: false,
                        warning,
                        duration_hint: None,
                    }),
                    Err(error) => Err(match warning {
                        Some(warning) => {
                            format!("{warning}; preview also failed: {error}")
                        }
                        None => error.to_string(),
                    }),
                },
                None => Err(warning
                    .unwrap_or_else(|| "No full stream or public preview.".to_string())),
            };
            let _ = sender.send(Msg::AudioReady { generation, result });
            ctx.request_repaint();
        });
    }

    fn toggle_playback(&mut self, ctx: &egui::Context) {
        match self.playback_state {
            PlaybackState::Playing => {
                self.audio.pause();
                self.playback_state = PlaybackState::Paused;
            }
            PlaybackState::Paused => {
                if self.audio.is_finished() {
                    self.start_current(ctx);
                } else {
                    self.audio.resume();
                    self.playback_state = PlaybackState::Playing;
                }
            }
            PlaybackState::Idle | PlaybackState::Error => {
                if self.now_playing.is_some() {
                    if self.queue.is_empty() {
                        if let Some(track) = self.now_playing.clone() {
                            self.queue = vec![track];
                            self.queue_index = 0;
                        }
                    }
                    self.start_current(ctx);
                }
            }
            PlaybackState::Loading => {}
        }
    }

    fn next_track(&mut self, ctx: &egui::Context) {
        if self.queue_index + 1 < self.queue.len() {
            self.queue_index += 1;
            self.start_current(ctx);
        } else {
            self.audio.stop();
            self.playback_state = PlaybackState::Idle;
            self.status = "Queue finished.".to_string();
        }
    }

    fn previous_track(&mut self, ctx: &egui::Context) {
        if self.audio.position() > Duration::from_secs(3) {
            self.audio.seek(Duration::ZERO);
            if self.playback_state == PlaybackState::Paused {
                self.audio.resume();
                self.playback_state = PlaybackState::Playing;
            }
        } else if self.queue_index > 0 {
            self.queue_index -= 1;
            self.start_current(ctx);
        } else {
            self.audio.seek(Duration::ZERO);
            if self.playback_state == PlaybackState::Paused {
                self.audio.resume();
                self.playback_state = PlaybackState::Playing;
            }
        }
    }

    pub(crate) fn now_playing(&self) -> Option<&Track> {
        self.now_playing.as_ref()
    }

    pub(crate) fn playback_state(&self) -> PlaybackState {
        self.playback_state
    }

    pub(crate) fn playback_duration(&self) -> Duration {
        self.playback_duration
    }

    pub(crate) fn playback_position(&self) -> Duration {
        self.audio.position()
    }

    pub(crate) fn volume(&self) -> f32 {
        self.volume
    }

    pub(crate) fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        self.audio.set_volume(self.volume);
    }

    pub(crate) fn seek_to(&mut self, position: Duration) {
        if matches!(
            self.playback_state,
            PlaybackState::Playing | PlaybackState::Paused
        ) {
            self.audio.seek(position);
        }
    }

    // ------------------------------------------------------------------
    // Message pump
    // ------------------------------------------------------------------

    fn poll_messages(&mut self) {
        while let Ok(message) = self.receiver.try_recv() {
            self.busy = self.busy.saturating_sub(1);

            match message {
                Msg::Search { generation, result } => {
                    if generation != self.search_generation {
                        continue;
                    }
                    match result {
                        Ok(results) => {
                            self.status = describe_results(&results);
                            self.results = results;
                        }
                        Err(error) => {
                            self.results = Results::Empty;
                            self.status = error;
                        }
                    }
                }
                Msg::Detail { generation, result } => {
                    if generation != self.detail_generation {
                        continue;
                    }
                    match result {
                        Ok(detail) => {
                            self.status = describe_detail(&detail);
                            self.detail = detail;
                        }
                        Err(error) => self.status = error,
                    }
                }
                Msg::SavePreview { result } => match result {
                    Ok(path) => self.status = format!("Saved preview to {}", path.display()),
                    Err(error) => self.status = error,
                },
                Msg::Login { result, arl } => {
                    self.login_busy = false;
                    match result {
                        Ok(session) => {
                            let name = session
                                .user()
                                .map(|user| user.name)
                                .unwrap_or_else(|| "Deezer user".to_string());
                            self.session = Some(session);
                            self.settings.arl = Some(arl);
                            if let Err(error) = self.settings.save() {
                                self.status = error;
                            } else {
                                self.status = format!("Signed in as {name}. Full tracks enabled.");
                            }
                            self.login_open = false;
                            self.login_error = None;
                            self.login_arl.clear();
                        }
                        Err(error) => {
                            self.login_error = Some(error.clone());
                            self.login_open = true;
                            self.status = error;
                        }
                    }
                }
                Msg::AudioReady { generation, result } => {
                    if generation != self.play_generation {
                        continue;
                    }
                    match result {
                        Ok(payload) => match self.audio.play(payload.bytes, payload.duration_hint) {
                            Ok(duration) => {
                                self.playback_duration = duration;
                                self.playback_state = PlaybackState::Playing;
                                self.playing_full = payload.full;
                                let title = self
                                    .now_playing
                                    .as_ref()
                                    .map(|track| track.title.as_str())
                                    .unwrap_or("track");
                                let mode = if payload.full { "full track" } else { "preview" };
                                let note = payload
                                    .warning
                                    .map(|warning| format!(" — {warning}"))
                                    .unwrap_or_default();
                                self.status = format!("Playing {mode}: {title}{note}");
                            }
                            Err(error) => {
                                self.playback_state = PlaybackState::Error;
                                self.status = error;
                            }
                        },
                        Err(error) => {
                            self.playback_state = PlaybackState::Error;
                            self.status = error;
                        }
                    }
                }
            }
        }
    }
}

impl eframe::App for DeenozorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages();

        if self.pending_initial_search {
            self.pending_initial_search = false;
            self.start_search(ctx);
        }

        if self.playback_state == PlaybackState::Playing && self.audio.is_finished() {
            self.next_track(ctx);
        }

        let mut action: Option<Action> = None;

        egui::TopBottomPanel::top("search_bar").show(ctx, |ui| {
            self.search_panel(ui, &mut action);
        });
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            self.status_bar(ui);
        });
        egui::TopBottomPanel::bottom("player_bar")
            .exact_height(88.0)
            .show(ctx, |ui| {
                self.player_panel(ui, &mut action);
            });
        egui::SidePanel::left("results_panel")
            .resizable(true)
            .default_width(430.0)
            .show(ctx, |ui| {
                self.results_panel(ui, &mut action);
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            self.detail_panel(ui, &mut action);
        });
        self.login_window(ctx, &mut action);

        if let Some(action) = action {
            self.handle(action, ctx);
        }

        if self.busy > 0 || self.playback_state == PlaybackState::Playing {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

fn install_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(16, 18, 24);
    visuals.window_fill = egui::Color32::from_rgb(22, 24, 31);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style(style);
}

async fn run_search(client: &DeezerClient, query: &str, kind: Kind) -> Result<Results, String> {
    match kind {
        Kind::Track => client
            .search_tracks(query, 30, 0)
            .await
            .map(Results::Tracks)
            .map_err(as_string),
        Kind::Album => client
            .search_albums(query, 30, 0)
            .await
            .map(Results::Albums)
            .map_err(as_string),
        Kind::Artist => client
            .search_artists(query, 30, 0)
            .await
            .map(Results::Artists)
            .map_err(as_string),
        Kind::Playlist => client
            .search_playlists(query, 30, 0)
            .await
            .map(Results::Playlists)
            .map_err(as_string),
    }
}

async fn run_detail(client: &DeezerClient, resource: ResourceRef) -> Result<Detail, String> {
    match resource {
        ResourceRef::Track(id) => client.track(id).await.map(Detail::Track).map_err(as_string),
        ResourceRef::Album(id) => {
            let mut album = client.album(id).await.map_err(as_string)?;
            if album.tracks.is_none() {
                album.tracks = Some(
                    client
                        .album_tracks(id, 2_000, 0)
                        .await
                        .map_err(as_string)?,
                );
            }
            Ok(Detail::Album(album))
        }
        ResourceRef::Artist(id) => {
            let artist = client.artist(id).await.map_err(as_string)?;
            let top = client.artist_top(id, 20).await.map_err(as_string)?;
            Ok(Detail::Artist {
                artist,
                top: top.data,
            })
        }
        ResourceRef::Playlist(id) => {
            let mut playlist = client.playlist(id).await.map_err(as_string)?;
            if playlist.tracks.is_none() {
                playlist.tracks = Some(
                    client
                        .playlist_tracks(id, 2_000, 0)
                        .await
                        .map_err(as_string)?,
                );
            }
            Ok(Detail::Playlist(playlist))
        }
    }
}

async fn run_save_preview(
    client: &DeezerClient,
    track_id: u64,
    filename: &str,
) -> Result<PathBuf, String> {
    let track = client.track(track_id).await.map_err(as_string)?;
    let url = track
        .preview
        .clone()
        .ok_or_else(|| format!("No public preview for \"{}\".", track.title))?;
    let bytes = client.fetch_bytes(&url).await.map_err(as_string)?;

    let directory = dirs::download_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Deenozor");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create {}: {error}", directory.display()))?;

    let path = directory.join(format!("{}.mp3", sanitize_filename(filename)));
    std::fs::write(&path, bytes)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    Ok(path)
}

fn describe_results(results: &Results) -> String {
    match results {
        Results::Empty => "No results.".to_string(),
        Results::Tracks(page) => describe_page("track", page.len(), page.total),
        Results::Albums(page) => describe_page("album", page.len(), page.total),
        Results::Artists(page) => describe_page("artist", page.len(), page.total),
        Results::Playlists(page) => describe_page("playlist", page.len(), page.total),
    }
}

fn describe_page(noun: &str, shown: usize, total: Option<u64>) -> String {
    match total {
        Some(total) if total as usize > shown => format!("Showing {shown} of {total} {noun}s."),
        _ => format!("{shown} {noun}s."),
    }
}

fn describe_detail(detail: &Detail) -> String {
    match detail {
        Detail::None => "Nothing selected.".to_string(),
        Detail::Track(track) => format!("Track: {}", track.title),
        Detail::Album(album) => format!("Album: {}", album.title),
        Detail::Artist { artist, .. } => format!("Artist: {}", artist.name),
        Detail::Playlist(playlist) => format!("Playlist: {}", playlist.title),
    }
}

fn as_string(error: deenozor::Error) -> String {
    error.to_string()
}
