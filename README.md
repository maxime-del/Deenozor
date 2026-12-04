# Deenozor

A Deezer client for the terminal and the desktop, written in Rust.

Deenozor talks to the public [Deezer API](https://developers.deezer.com/api)
(no authentication needed) and gives you search, tracks, albums, artists,
playlists, charts, genres, radio stations and 30-second previews — as clean
terminal tables, raw JSON, or a native desktop window.

It is also a small, typed async library (`deenozor::DeezerClient`) you can use
from your own Rust programs. The CLI and the GUI share that same client.

![Deenozor desktop client](docs/screenshot.png)

## Desktop app (Windows)

A native [egui](https://github.com/emilk/egui)/eframe window — no browser, no
webview, no installer required. One `.exe`.

What it does:

- Search tracks, albums, artists and playlists from a single search bar.
- Click a result to inspect it; click any track in an album, playlist or top
  tracks list to drill into that track.
- Play previews **inside the app** with a persistent Deezer-style player bar:
  cover art, play/pause, seek, volume, previous/next and automatic queue
  advance. Clicking Play on a list queues the whole list from that track.
- **Sign in and play full songs inside the app** through Deezer's official
  player. On Windows the login/player is an embedded WebView2; the app sees the
  navigation back to `deezer.com`, marks you signed in, and **Play full**
  deep-links tracks, albums, artists and playlists into it. Deezer's own player
  decodes the full tracks; the app never touches the DRM.
- Save previews to `Downloads\Deenozor`.
- Launch already searching: `deenozor-gui.exe "daft punk"`.

### Playback and full tracks

**Preview player (native).** The bottom bar plays Deezer's public 30-second
preview URLs: album art, title and artist, play/pause, a draggable progress
bar, volume, previous/next, and automatic advance through the queue. Play
buttons appear on search results and every tracklist; **Play all** queues an
album, playlist or artist top tracks.

**Full songs (official player).** Click **Sign in** in the top bar. Deezer's
official login/player opens as an embedded WebView2 inside the app window.
After you sign in, navigating back to `www.deezer.com` is detected and the top
bar shows **signed in**. Use **Play full** on any track, album, artist or
playlist to deep-link it into that embedded player. Full tracks are decoded by
Deezer's licensed player, so your account and subscription work exactly as on
deezer.com. Cookies persist in `%LOCALAPPDATA%\Deenozor\webview2`, so you only
sign in once.

Windows 10/11 ships the WebView2 runtime through Edge. If WebView2 cannot be
created, the app falls back to a chrome-less Edge/Chrome window (and the
**External** button in the full-player bar does the same on demand). On other
platforms the external Chromium window is the default. The native egui window
stays the browser/queue/preview surface; the embedded player is the full-song
surface.

### Build on Windows

From a PowerShell prompt in the repository root:

```powershell
.\build-windows.ps1
```

If PowerShell blocks scripts, run:

```powershell
powershell -ExecutionPolicy Bypass -File .\build-windows.ps1
```

This produces:

```text
target\release\deenozor-gui.exe   desktop client
target\release\deenozor.exe       command-line client
```

Or call Cargo directly:

```powershell
cargo build --release -p deenozor-gui
.\target\release\deenozor-gui.exe
```

`build-windows.ps1` builds both clients. Release builds are windowed on Windows
(no console flash).

### Download the built app

[**Download the latest release →**](https://github.com/maxime-del/Deenozor/releases/latest)

Every `v*` tag — and every manual run of the [Release workflow](.github/workflows/release.yml)
— publishes a GitHub Release containing:

- `deenozor-windows-x64-vX.zip` — both `.exe` files, README and LICENSE
- `deenozor-gui.exe` and `deenozor.exe` on their own
- `SHA256SUMS.txt`

Download the zip, extract it anywhere, and run `deenozor-gui.exe`. No Rust, no
installer. The portable `builds` zip also bundles `WebView2Loader.dll` next to
the executable; keep them in the same folder. If Windows SmartScreen warns
about the unsigned binary, choose **More info → Run anyway**.

Regular pushes and pull requests run the [Windows build](.github/workflows/windows.yml)
workflow and upload the same `.exe` files as short-lived Actions artifacts.

If the Releases page is not available, the same portable zip is also kept on
the [`builds` branch](https://github.com/maxime-del/Deenozor/tree/builds).

### Run on Linux or macOS (development)

The same GUI runs anywhere eframe does:

```bash
cargo run -p deenozor-gui -- "daft punk"
```

On Linux you need the usual X11/OpenGL runtime libraries. Windows is the target
platform; Linux/macOS is handy for development.

> The GUI requires Rust 1.88+ (eframe 0.33). The CLI and library require
> Rust 1.74+.

## CLI install

```bash
git clone git@github.com:maxime-del/Deenozor.git
cd Deenozor
cargo install --path .
```

Or run it straight from the source tree:

```bash
cargo run -- search "daft punk"
```

## Command-line usage

### Search

```bash
deenozor search "daft punk"                   # tracks (default)
deenozor search "daft punk" -t artist         # artists
deenozor search "discovery" -t album          # albums
deenozor search "chill" -t playlist           # playlists
deenozor search "daft punk" -n 50             # 50 results
deenozor search "daft punk" -n 20 --index 20  # next page
```

### Look things up

```bash
deenozor track 3135556
deenozor album 302127
deenozor artist 27                            # details + top tracks
deenozor artist 27 --albums --related         # add albums and related artists
deenozor artist 27 --albums --limit 25
deenozor playlist 908622995
```

### Charts, genres, radio

```bash
deenozor chart                               # top tracks/albums/artists/playlists
deenozor chart -k tracks -n 20
deenozor genres
deenozor genre 132                           # genre + its artists
deenozor radios
deenozor radio 38305
```

### Resolve a Deezer link

Paste any deezer.com URL — the language prefix, query string and fragment are
handled:

```bash
deenozor link "https://www.deezer.com/fr/track/3135556?utm_source=share"
```

### Previews

Every track has a public 30-second MP3 preview. Download it or just print the
URL:

```bash
deenozor preview 3135556                     # writes "<artist> - <title>.mp3"
deenozor preview 3135556 -o hook.mp3
deenozor preview 3135556 --url
```

> Full-track playback is not included: Deezer streams are DRM-protected and
> require a user session and decryption. Previews are the public, unencrypted
> part of the catalogue.

### JSON output

Every CLI browsing command accepts `--json` for scripting:

```bash
deenozor --json search "daft punk" -n 3 | jq '.data[].title'
deenozor --json album 302127 | jq '.tracks.data | length'
```

## Library

```rust
use deenozor::DeezerClient;

#[tokio::main]
async fn main() -> deenozor::Result<()> {
    let deezer = DeezerClient::new()?;

    let results = deezer.search_tracks("daft punk", 10, 0).await?;
    for track in &results.data {
        let artist = track.artist.as_ref().map(|a| a.name.as_str()).unwrap_or("?");
        let minutes = track.duration.unwrap_or(0) / 60;
        println!("{minutes}:{:02}  {} — {}", track.duration.unwrap_or(0) % 60, track.title, artist);
    }

    let chart = deezer.chart().await?;
    if let Some(tracks) = chart.tracks {
        println!("chart has {} entries", tracks.data.len());
    }

    Ok(())
}
```

Available methods include `search_tracks`, `search_albums`, `search_artists`,
`search_playlists`, `track`, `album`, `album_tracks`, `artist`, `artist_top`,
`artist_albums`, `artist_related`, `playlist`, `playlist_tracks`, `chart`,
`chart_tracks`, `chart_albums`, `chart_artists`, `chart_playlists`, `genres`,
`genre`, `genre_artists`, `radios`, `radio`, `radio_tracks`, `preview` and
`fetch_bytes`.

## Project layout

```text
src/                      library and CLI (deenozor)
gui/                      desktop client (deenozor-gui)
docs/screenshot.png       screenshot used above
assets/WebView2Loader.dll bundled with the portable Windows zip
build-windows.ps1         one-command Windows build
.github/workflows/        Windows CI and tagged GitHub releases
```

## Design notes

- **Typed, tolerant models.** Deezer omits fields depending on the endpoint, so
  non-essential fields are `Option` and unknown fields are ignored. Tests cover
  search pages, charts, playlists, album genres and missing fields.
- **API errors are values.** Deezer returns many errors with HTTP 200 and an
  `{"error": {...}}` body; `decode_body` surfaces those as `Error::Api`.
- **Paging.** Search accepts `--limit` (1–100) and `--index`; pages expose
  `total` and `next`.
- **No auth, no state.** The client is a thin, cloneable wrapper around
  `reqwest` with rustls, a 20-second timeout and a descriptive user agent.
- **GUI threading.** All network work runs on a Tokio runtime; results return
  to the UI thread over a channel. Generation counters drop stale responses when
  you search or click faster than the network answers, so the window never
  blocks.

## Development

```bash
cargo test
cargo check -p deenozor-gui
cargo build --release
cargo build --release -p deenozor-gui
cargo run -p deenozor-gui -- "daft punk"
```

## License

MIT
