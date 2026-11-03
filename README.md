# Local Watch Library

Local-first desktop watch library for anime and film files stored on your
computer. The app uses Tauri v2, Vue 3, TypeScript, Pinia, SQLite, Rust
commands, and external player playback.

It does not download, stream, scrape metadata, or modify the original video
files.

## MVP Features

- Import a local folder with a native folder picker.
- Recursively scan `.mp4`, `.mkv`, `.avi`, `.mov`, `.webm`, `.m4v`, `.flv`, and
  `.wmv` files.
- Store folders, videos, settings, watch progress, and generated thumbnails in
  local SQLite app data.
- Browse titles in a dark, media-first catalog with a featured hero, search,
  and status filters.
- Search and filter videos by New, Watching, Finished, and Missing status.
- Launch videos with system `mpv`, a custom `mpv` executable path, VLC, or
  Windows Media Player.
- Resume playback with `--start=<seconds>` for mpv or `--start-time=<seconds>`
  for VLC when auto-resume is enabled.
- Poll mpv IPC for `time-pos`, `duration`, and pause state.
- Save progress and auto-mark Finished based on the configured threshold.
- Show unfinished videos on Continue Watching.
- Track the active mpv session with a now-playing bar and stop control.
- Suggest the next episode in the same folder or library sequence.

## Requirements

- Node.js and npm
- Rust toolchain with Cargo
- `mpv`, VLC, or Windows Media Player installed, depending on the selected
  player mode
- FFmpeg or mpv for generated video thumbnails
- Windows: Visual Studio Build Tools with MSVC and Windows SDK
- Linux: system dependencies required by Tauri v2

## Development

Install dependencies:

```bash
npm install
```

Run the Tauri desktop app:

```bash
npm run tauri dev
```

Build frontend assets:

```bash
npm run build
```

Check Rust/Tauri code:

```bash
cd src-tauri
cargo check
```

## Player Setup

By default the app runs `mpv` from `PATH`. If that fails, open Settings, switch
to custom mode, choose the `mpv` executable, and use Test mpv.

VLC is detected from the usual Windows install locations first, then falls back
to `vlc` from `PATH`. Windows Media Player uses `wmplayer.exe`.

Windows example:

```txt
C:\Program Files\mpv\mpv.exe
```

Linux example:

```txt
/usr/bin/mpv
```

## Known Limitations

- Playback opens in a separate external player window.
- No online metadata.
- No advanced anime filename parser yet.
- Progress tracking depends on mpv IPC being available after playback starts.
  VLC and Windows Media Player launch videos, but they do not currently report
  live progress back to the app.
