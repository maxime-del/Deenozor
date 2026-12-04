# Deenozor — Windows builds

Portable Windows x64 build. No installer, no Rust, no WebView, no Electron.

## Download

**`deenozor-windows-x64-v0.4.1.zip`**

Extract it anywhere and run:

- `deenozor-gui.exe` — desktop client
- `deenozor.exe` — command-line client

## Full playback

1. Click **Sign in** in the top bar.
2. Paste your Deezer ARL cookie
   (`Deezer web > DevTools > Application > Cookies > arl`).
3. Press Play on any track.

The app authenticates the ARL against `auth.deezer.com`, gets a Pipe GraphQL
JWT, requests the track media token, resolves the stream through
`media.deezer.com`, decrypts every third 2048-byte chunk with Blowfish-CBC in
Rust, and plays it through rodio. MP3 320 on HQ accounts, MP3 128 otherwise.
Without a session, Play falls back to the public 30-second preview.

The ARL is stored at `%APPDATA%\Deenozor\settings.json` and sent only to
`deezer.com`. **Sign out** removes it.

The CLI uses `DEEZER_ARL`:

```powershell
$env:DEEZER_ARL = '...'
.\deenozor.exe account
.\deenozor.exe stream 3135556 -o track.mp3
```

## What is in the app

- Search tracks, albums, artists, playlists.
- Album/artist/playlist detail with cover art and tracklists.
- Native player: queue, seek, volume, previous/next, auto-advance.
- Full-track playback with a signed-in Deezer account.
- Preview playback without an account.
- Save 30-second previews.

The zip also contains the full README, LICENSE, SHA-256 checksums and build info.

This branch is force-updated by release builds. Tagged versions are also
published on the repository's **Releases** page.
