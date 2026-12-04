# Deenozor

A Deezer client for the terminal and the desktop, written in Rust.

Search, albums, artists, playlists, charts and radio come from Deezer's public
API. With an ARL session, playback is native full-track playback: Deezer's
private web-player gateway provides the encrypted stream, Rust decrypts it, and
rodio plays it through the local audio device. No WebView, no Electron, no
embedded Chromium.

It is also a typed async library (`deenozor::DeezerClient` for public metadata,
`deenozor::DeezerSession` for account/full-stream access).

![Deenozor desktop client](docs/screenshot.png)

## Desktop app (Windows)

Native [egui](https://github.com/emilk/egui)/eframe window. One `.exe`.

What it does:

- Search tracks, albums, artists and playlists from a single search bar.
- Click a result to inspect it; click any track in an album, playlist or top
  tracks list to drill into that track.
- Persistent player bar: cover art, play/pause, draggable seek, volume,
  previous/next and automatic queue advance. **Play all** queues an album,
  playlist or artist top tracks.
- **Sign in with an ARL** and play full tracks natively through rodio.
- Without a session, Play uses the public 30-second previews.
- Save previews to `Downloads\Deenozor`.
- Launch already searching: `deenozor-gui.exe "daft punk"`.

### Sign in and native full playback

Click **Sign in** in the top bar and paste your Deezer ARL cookie.

Get it from the Deezer web player:

1. Open `https://www.deezer.com` in a browser and sign in.
2. DevTools → Application → Cookies → `https://www.deezer.com`.
3. Copy the `arl` value.
4. Paste it into Deenozor. The field is masked.

The ARL is stored locally at `%APPDATA%\Deenozor\settings.json` (`0600` on Unix)
and sent only to `deezer.com`. **Sign out** removes it.

Full playback flow:

1. ARL → `auth.deezer.com/login/arl` → short-lived JWT.
2. Pipe GraphQL `track(trackId)` → media token.
3. `deezer.getUserData` → license token and account format flags.
4. `media.deezer.com/v1/get_url` → encrypted stream URL.
5. Every third 2048-byte chunk is Blowfish-CBC decrypted (key from
   `md5(track_id)` XOR `g4el58wc0zvf9na1`, IV `00..07`, cipher reset per chunk).
6. rodio decodes the decrypted MP3 and plays it natively.

Format selection is automatic: MP3 320 for HQ accounts, MP3 128 otherwise. If a
full stream is refused (region, licence, expired ARL), the app falls back to the
public preview and shows the reason in the status bar.

![Sign in](docs/login.png)

### Build on Windows

From a PowerShell prompt in the repository root:

```powershell
.\build-windows.ps1
```

If PowerShell blocks scripts:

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

Release builds are windowed on Windows (no console flash).

### Download the built app

[**Download the latest release →**](https://github.com/maxime-del/Deenozor/releases/latest)

Every `v*` tag — and every manual run of the [Release workflow](.github/workflows/release.yml)
— publishes a GitHub Release containing:

- `deenozor-windows-x64-vX.zip` — both `.exe` files, README and LICENSE
- `deenozor-gui.exe` and `deenozor.exe` on their own
- `SHA256SUMS.txt`

Download the zip, extract it anywhere, and run `deenozor-gui.exe`. No Rust, no
installer, no runtime to install.

Regular pushes and pull requests run the [Windows build](.github/workflows/windows.yml)
workflow and upload the same `.exe` files as short-lived Actions artifacts.

If the Releases page is not available, the same portable zip is kept on the
[`builds` branch](https://github.com/maxime-del/Deenozor/tree/builds).

### Run on Linux or macOS (development)

The GUI runs anywhere eframe does:

```bash
cargo run -p deenozor-gui -- "daft punk"
```

Linux needs the usual X11/OpenGL runtime libraries. Audio playback is
Windows-only in this build; the Linux harness uses a silent clock backend so the
UI, queue and seek logic can be exercised.

> GUI: Rust 1.88+ (eframe 0.33). CLI/library: Rust 1.74+.

## CLI install

```bash
git clone git@github.com:maxime-del/Deenozor.git
cd Deenozor
cargo install --path .
```

Or run from the source tree:

```bash
cargo run -- search "daft punk"
```

## Command-line usage

### Search

```bash
deenozor search "daft punk"                   # tracks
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
deenozor artist 27 --albums --related
deenozor playlist 908622995
```

### Charts, genres, radio

```bash
deenozor chart
deenozor chart -k tracks -n 20
deenozor genres
deenozor genre 132
deenozor radios
deenozor radio 38305
```

### Resolve a Deezer link

```bash
deenozor link "https://www.deezer.com/fr/track/3135556?utm_source=share"
```

### Previews

```bash
deenozor preview 3135556                     # writes "<artist> - <title>.mp3"
deenozor preview 3135556 -o hook.mp3
deenozor preview 3135556 --url
```

### Account and full streams (ARL)

The CLI reads the ARL from `DEEZER_ARL`:

```bash
# bash
export DEEZER_ARL='...'

# PowerShell
$env:DEEZER_ARL = '...'

deenozor account
deenozor stream 3135556 -o track.mp3
deenozor stream 3135556 -o track-hq.mp3 --format mp3-320
```

`stream` runs the same native pipeline as the GUI: gateway login, track token,
media URL, Blowfish decryption, MP3 written to disk.

### JSON output

Every CLI browsing command accepts `--json`:

```bash
deenozor --json search "daft punk" -n 3 | jq '.data[].title'
deenozor --json album 302127 | jq '.tracks.data | length'
```

## Library

Public metadata:

```rust
use deenozor::DeezerClient;

#[tokio::main]
async fn main() -> deenozor::Result<()> {
    let deezer = DeezerClient::new()?;

    let results = deezer.search_tracks("daft punk", 10, 0).await?;
    for track in &results.data {
        let artist = track.artist.as_ref().map(|a| a.name.as_str()).unwrap_or("?");
        println!("{} — {}", track.title, artist);
    }

    let chart = deezer.chart().await?;
    if let Some(tracks) = chart.tracks {
        println!("chart has {} entries", tracks.data.len());
    }

    Ok(())
}
```

Account/full-stream session:

```rust
use deenozor::{DeezerSession, StreamFormat};

#[tokio::main]
async fn main() -> deenozor::Result<()> {
    let arl = std::env::var("DEEZER_ARL").expect("DEEZER_ARL");
    let session = DeezerSession::login(&arl).await?;
    let format = session.best_format(); // MP3_320 on HQ accounts, else MP3_128
    let bytes = session.fetch_full_track(3135556, format).await?;
    std::fs::write("track.mp3", bytes)?;
    Ok(())
}
```

`DeezerSession` exposes `user()`, `best_format()`, `refresh()`, `stream_url()`
and `fetch_full_track()`. `fetch_full_track` returns decrypted MP3 bytes ready
for any MP3 decoder.

## Project layout

```text
src/                      library and CLI (deenozor)
src/private.rs            ARL session, media URLs, Blowfish decrypt
gui/                      desktop client (deenozor-gui)
gui/src/settings.rs       local ARL settings
docs/screenshot.png       main window
docs/login.png            native ARL sign-in
build-windows.ps1         one-command Windows build
.github/workflows/        Windows CI and tagged GitHub releases
```

## Design notes

- **Two API surfaces.** Public `api.deezer.com` for search/metadata, no auth.
  Account/full playback uses `auth.deezer.com` (ARL → JWT), Pipe GraphQL (media
  token), legacy `deezer.getUserData` (license token) and `media.deezer.com`
  (stream URL).
- **Typed, tolerant models.** Deezer omits fields depending on the endpoint, so
  non-essential fields are `Option` and unknown fields are ignored.
- **Errors are values.** Deezer returns many errors with HTTP 200 and an
  `{"error": {...}}` body; `decode_body` surfaces those as `Error::Api`.
  Account/gateway failures use `Error::Private`.
- **Native playback.** No Chromium. rodio/cpal plays previews and full tracks;
  the player bar, queue, seek and auto-advance are the same code path.
- **Preview ID3 strip.** Deezer previews begin with a zero-length ID3v2.4 tag
  that rodio 0.21 rejects; it is stripped before decoding.
- **Async, non-blocking UI.** Network, login, full-stream fetch and decryption
  run on a Tokio runtime; results return to the UI thread over a channel, with
  generation counters to drop stale responses.
- **Local credential.** The ARL lives in the user's config directory, never in
  the repo or logs.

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
