# Local Watch Library

Local-first desktop watch library for anime and film files stored on your
computer. The app uses Tauri v2, Vue 3, TypeScript, Pinia, SQLite, Rust
commands, and external `mpv` playback.

It does not download, stream, scrape metadata, or modify the original video
files.

## MVP Features

- Import a local folder with a native folder picker.
- Recursively scan `.mp4`, `.mkv`, `.avi`, `.mov`, `.webm`, `.m4v`, `.flv`, and
  `.wmv` files.
- Store folders, videos, settings, and watch progress in local SQLite app data.
- Search and filter videos by New, Watching, Finished, and Missing status.
- Launch videos with system `mpv` or a custom `mpv` executable path.
- Resume playback with `--start=<seconds>` when auto-resume is enabled.
- Poll mpv IPC for `time-pos`, `duration`, and pause state.
- Save progress and auto-mark Finished based on the configured threshold.
- Show unfinished videos on Continue Watching.

## Requirements

- Node.js and npm
- Rust toolchain with Cargo
- `mpv` installed and available from `PATH`, or configured in Settings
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

## mpv Setup

By default the app runs `mpv` from `PATH`. If that fails, open Settings, switch
to custom mode, choose the `mpv` executable, and use Test mpv.

Windows example:

```txt
C:\Program Files\mpv\mpv.exe
```

Linux example:

```txt
/usr/bin/mpv
```

## Known Limitations

- Playback opens in a separate mpv window.
- No thumbnails or online metadata.
- No advanced anime filename parser yet.
- Progress tracking depends on mpv IPC being available after playback starts.
