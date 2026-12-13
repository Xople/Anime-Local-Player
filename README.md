# Local Watch Library

Local-first desktop watch library for anime and film files stored on your
computer. The app uses Tauri v2, Vue 3, TypeScript, Pinia, SQLite, Rust
commands, and external player playback.

Playback and watch history use local files. The optional filler lookup runs in
the background after import or rescan. The app leaves original media files on disk.

## MVP Features

- Import a local folder with a native folder picker.
- Recursively scan `.mp4`, `.mkv`, `.avi`, `.mov`, `.webm`, `.m4v`, `.flv`, and
  `.wmv` files.
- Store folders, videos, settings, watch progress, and generated thumbnails in
  local SQLite app data.
- Browse anime and films in a light or dark catalog with a featured title,
  searchable series, and season-by-season episode lists. Add a `poster.jpg`,
  `poster.jpeg`, `poster.png`, or `poster.webp` next to a series' season folders
  to use it as local artwork.
- Search and filter videos by New, Watching, Finished, and Missing status.
- Launch videos with system `mpv`, a custom `mpv` executable path, VLC, or
  Windows Media Player.
- Resume playback with `--start=<seconds>` for mpv or `--start-time=<seconds>`
  for VLC when auto-resume is enabled.
- Poll mpv IPC for `time-pos`, `duration`, and pause state.
- Save mpv progress every 15 seconds by default, record the last sampled
  position when playback stops, and auto-mark Finished.
- Show unfinished videos on Continue Watching.
- Track the active mpv session with a now-playing bar and stop control.
- Suggest the next episode in the same series in season and episode order.
  Settings can skip episodes already labeled as filler.
- Open Folders, select a source, and choose Relink Folder to reconnect a
  relocated collection. Pick the folder with the same files and relative
  subfolders to preserve their watch progress.

## Watch on phone

1. Connect the PC and phone to the same private IPv4 network. The PC can use Ethernet.
2. Open **Watch on phone**, choose the network, and select **Start sharing**.
   If Windows asks, allow Local Watch Library on your private network.
3. Scan the QR with the phone camera. Keep the desktop app running while you watch.
   Use **Stop sharing** in the same dialog to close the session and invalidate the link.

Anyone on the selected subnet with the current link can stream or download the shared titles and
save progress over local HTTP. Use a trusted network. Restart sharing to include
newly imported titles or changes to the Skip Filler setting.

Tap the download icon beside an episode or **Download** below the player to
save the original file with its embedded audio and subtitle tracks. Keep sharing
active until the download finishes. Even in compatibility mode an MKV downloads
as MKV, so offline playback requires a player that supports the original format.

MP4 with H.264 and AAC works directly on typical phone browsers. For MKV and other
containers, install FFmpeg on the PC and make it available on PATH. The app prepares
a temporary MP4 for seeking. **Mode kompatibel** re-encodes unsupported video to
H.264 at up to 720p and can take a few minutes. The phone player automatically
loads embedded text subtitles through FFmpeg. When ffprobe is available, it
prefers full dialogue and Indonesian tracks. Otherwise it tries the first
subtitle stream. Tap **Subtitle aktif** to turn subtitles off for the session.
Image-based subtitles and separate subtitle files are unsupported.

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
- Series grouping uses local names and folder structure. Common names like
  `S02E03`, `Episode 3`, and `Series - 03` work best, especially in separate
  series and season folders.
- Progress tracking depends on mpv IPC being available after playback starts.
  VLC and Windows Media Player launch videos, but they do not currently report
  live progress back to the app.
