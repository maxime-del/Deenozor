//! Application state and the async bridge to the Deezer client.
//!
//! All network work runs on a Tokio runtime. Results come back over a channel
//! as [`Msg`] values; the UI thread drains them each frame and repaints when a
//! task finishes. Generation counters drop stale responses when the user
//! searches or clicks faster than the network answers.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use deenozor::models::{Album, Artist, Page, Playlist, Track};
use deenozor::util::sanitize_filename;
use deenozor::DeezerClient;
use eframe::egui;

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

/// UI intents produced during a frame, applied after the panels are drawn.
pub enum Action {
    Search,
    Select(ResourceRef),
    OpenLink(String),
    Preview {
        track_id: u64,
        filename: String,
        play: bool,
    },
}

/// Messages sent from Tokio tasks back to the UI thread.
enum Msg {
    Search {
        generation: u64,
        result: Result<Results, String>,
    },
    Detail {
        generation: u64,
        result: Result<Detail, String>,
    },
    Preview {
        play: bool,
        result: Result<PathBuf, String>,
    },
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
    pending_initial_search: bool,

    search_generation: u64,
    detail_generation: u64,
}

impl DeenozorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_style(&cc.egui_ctx);

        let (sender, receiver) = mpsc::channel();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to start the async runtime");
        let client = DeezerClient::new().expect("failed to create the Deezer client");

        let initial_query = std::env::args()
            .skip(1)
            .filter(|arg| !arg.starts_with("--"))
            .collect::<Vec<_>>()
            .join(" ");
        let pending_initial_search = !initial_query.trim().is_empty();

        Self {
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
            pending_initial_search,
            search_generation: 0,
            detail_generation: 0,
        }
    }

    pub(crate) fn handle(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Search => self.start_search(ctx),
            Action::Select(resource) => self.start_detail(ctx, resource),
            Action::OpenLink(url) => {
                if let Err(error) = open::that(url) {
                    self.status = format!("Could not open link: {error}");
                }
            }
            Action::Preview {
                track_id,
                filename,
                play,
            } => self.start_preview(ctx, track_id, filename, play),
        }
    }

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

    fn start_preview(&mut self, ctx: &egui::Context, track_id: u64, filename: String, play: bool) {
        self.busy += 1;
        self.status = if play {
            "Downloading preview…".to_string()
        } else {
            "Saving preview…".to_string()
        };

        let sender = self.sender.clone();
        let client = self.client.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = run_preview(&client, track_id, &filename, play).await;
            let _ = sender.send(Msg::Preview { play, result });
            ctx.request_repaint();
        });
    }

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
                Msg::Preview { play, result } => match result {
                    Ok(path) => {
                        if play {
                            match open::that(&path) {
                                Ok(()) => {
                                    self.status = format!("Playing preview: {}", path.display())
                                }
                                Err(error) => {
                                    self.status = format!("Could not open preview: {error}")
                                }
                            }
                        } else {
                            self.status = format!("Saved preview to {}", path.display());
                        }
                    }
                    Err(error) => self.status = error,
                },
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

        let mut action: Option<Action> = None;

        egui::TopBottomPanel::top("search_bar").show(ctx, |ui| {
            self.search_panel(ui, &mut action);
        });
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            self.status_bar(ui);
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

        if let Some(action) = action {
            self.handle(action, ctx);
        }

        if self.busy > 0 {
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

async fn run_preview(
    client: &DeezerClient,
    track_id: u64,
    filename: &str,
    play: bool,
) -> Result<PathBuf, String> {
    let track = client.track(track_id).await.map_err(as_string)?;
    let url = track
        .preview
        .clone()
        .ok_or_else(|| format!("No public preview for \"{}\".", track.title))?;
    let bytes = client.fetch_bytes(&url).await.map_err(as_string)?;

    let directory = if play {
        std::env::temp_dir().join("deenozor")
    } else {
        dirs::download_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("Deenozor")
    };
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create {}: {error}", directory.display()))?;

    let base = if play {
        format!("{filename} [{}]", track.id)
    } else {
        filename.to_string()
    };
    let path = directory.join(format!("{}.mp3", sanitize_filename(&base)));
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
