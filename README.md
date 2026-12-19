# Xish Play

Local-first desktop watch library for movies, series, and personal videos stored on your
computer. The app uses Tauri v2, Vue 3, TypeScript, Pinia, SQLite, Rust
commands, and external player playback.

Watch history is kept for imported files. URL sessions are temporary. The optional filler lookup runs in
the background after import or rescan. The app leaves original media files on disk.

## Features

- Import a local folder with a native folder picker.
- Choose a category for each source during import or rescan. Use **+ New category…**
  to create a label, or **Uncategorized** to clear it. The category applies to all
  subfolders. **Rescan all** lets you review every source in one dialog.
- Select a category above the featured title in Library to update the banner,
  counts, and collection. Scroll horizontally or use the arrows to see more.
  The selection follows you to Folders and works with search. Choose
  **All categories** to see everything again.
- Recursively scan `.mp4`, `.mkv`, `.avi`, `.mov`, `.webm`, `.m4v`, `.flv`, and
  `.wmv` files.
- Store folders, videos, settings, watch progress, and generated thumbnails in
  local SQLite app data.
- Browse movies, series, and personal videos in a dark catalog with a featured title,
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
- Browse Folders by category, open a folder, or search all videos. In progress shows unfinished videos.
- Bookmark films and series in My List. Bookmarks are stored on this device.
- The desktop interface uses a dark theme and the Xish rabbit play icon.
- Track the active mpv session with a now-playing bar and stop control.
- Suggest the next episode in the same series in season and episode order.
  Settings can skip episodes already labeled as filler.
- Open Folders, select a source, and choose Relink Folder to reconnect a
  relocated collection. Pick the folder with the same files and relative
  subfolders to preserve their watch progress.

## Watch Solo and Watch Party

Choose **Watch Solo** or **Watch Party** in the main navigation. Both pages
offer **Local**, **Video URL**, **Netflix** and **DRM**. Local videos use
your configured desktop player in solo mode. Use the search field and the
eight-second preview to pick an episode. When you leave an embedded video
or an active room, Xish Play asks before disconnecting.

## Stream a video URL

Choose **Video URL** on either watch page. Paste a Vjobaio embed, Sixma or Serverhoss share link, public YouTube video link or direct media link from a trusted source. For a party,
choose a connection and optionally enter a room title before creating the invite.

- Vjobaio `https://vjobaio.com/e/…` pages are detected automatically.
  For other trusted HTTPS player pages, select **Find video on page**.
  Xish Play opens a temporary private webview and looks for a public HLS playlist,
  MP4 or WebM through JW Player, HTML video sources, page metadata and HLS requests.
  The site can run scripts in that webview. Popups and downloads are blocked.
  The webview closes after detection. The video must play without browser cookies
  and allow cross-origin requests. Login, DRM, nested embeds and click-to-load
  players may prevent detection. For pages with multiple videos, use a link
  to the individual player.
- Sixma and Serverhoss support public `/d/...` and `/e/...` links that serve MP4 video.
  The host resolves the temporary media link each time playback starts.
  If it expires, reopen the original share link. Guests receive the WebRTC feed.
- YouTube playback requires a current `yt-dlp` and Deno on the desktop host's PATH.
  Restart Xish Play after installing them. Paste a `youtu.be`, watch, Shorts, or embed link.
  The host streams one recording at up to 1080p (H.264 and AAC) through a temporary
  loopback DASH endpoint. Guests only receive the WebRTC feed. Playlist selection,
  live broadcasts, and videos requiring sign-in are unsupported. No browser cookies
  or yt-dlp configuration are loaded.
- HTTPS MP4 links on `cdn.acezimg.com` play inside a temporary WebView2 session.
  The built-in player receives audio and video over a local WebRTC connection.
  Use the timeline below the video to seek. Closing playback closes the session.
  Interactive sign-in and verification prompts are not supported.
- Use direct HTTP(S) MP4 or WebM files with codecs supported by WebView2.
  Seeking depends on the source server accepting byte ranges. A temporary
  loopback endpoint reads just the selected file and follows same-origin
  redirects. For a redirect to another site, paste the final video URL.
- HLS playlists ending in `.m3u8` play via hls.js. Use HTTPS and a source that
  allows cross-origin access to its playlist and segments. Live streams
  may limit seeking.
- Use the separate **DRM** tab for protected video. Regular streaming expects a media link. The player
  does not save the URL in the library or write local viewing progress.
  The host sends the selected room title and the WebRTC feed to guests.
  The source URL is not included in the invitation.

## Protected playback on Windows

Choose **Watch Solo → Netflix** or **Watch Solo → DRM**. Protected media stays separate from
media sharing, download routes and local watch history.

- **Netflix** opens the official site in a separate Xish Play window. Leave
  the field blank or enter a Netflix title or watch link. Sign in directly
  at Netflix. The provider window uses a separate WebView2 profile, and
  sign-in may persist. Sign out on the site when using a shared PC.
  Only the main window can run Xish Play commands. Netflix may restrict
  playback in embedded browsers even if the device supports DRM.
- **Widevine** and **PlayReady** use the installed WebView2 runtime and
  [Shaka Player](https://shaka-project.github.io/shaka-player/docs/api/tutorial-drm-config.html).
  Paste an authorized HTTPS DASH manifest or an HLS playlist ending in
  `.m3u8`, plus its matching HTTPS license URL. Both the stream and license
  service must permit cross-origin access. Custom sign-in flows, extra
  authorization headers and offline licenses are outside this mode.
- **Use test links** fills public development examples from the
  [Shaka demo catalog](https://github.com/shaka-project/shaka-player/blob/main/demo/common/assets.js)
  and [Microsoft PlayReady](https://learn.microsoft.com/en-us/playready/advanced/testcontent/playready-2x-test-content).
  Select **Play protected video** to contact those services. Detection checks
  key system availability. A usable license, codec and compatible display are
  still required for each title.

### Share a window in a Netflix sync room (experimental, Windows 0.6.13+)

1. Choose **Watch Party → Netflix → Create party**. Open Netflix, sign in
   and start the episode before sharing. You can invite guests before or
   during the broadcast. Give each guest a fresh link or QR code.
2. Inside **Sync room**, the host can select **Share window**. Choose
   a single window and check the private preview and audio indicator.
   Windows or Netflix can block video or sound. If the preview is black,
   cancel and keep using synchronized playback with individual access.
3. Select **Start sharing**. All approved browser guests, including those
   joining later, can see the window. Only share content you have permission
   to show. Keep private information and invitations out of view. The
   microphone is never requested. Turn subtitles on in the source window.
4. **Stop sharing** or close the selected window to end the broadcast.
   Chat, playback controls, room membership and unused invitations remain
   active. **End party** disconnects everyone and stops capture.

With host version 0.6.15+, capture targets up to 1080p at 60 fps. The
sender prioritizes motion and can reduce detail as the connection gets
slower or more guests join. Each browser guest still uses host upload bandwidth.

If window audio is missing, select **Use Netflix audio** in the preview or
during sharing. This uses Windows application loopback for Xish Play’s
separate Netflix player. It works only for Netflix opened through Xish Play,
and sends that player's sound even if you picked a different window.
Check for **Netflix audio detected** during playback. Windows, the device
or protected content can still prevent sound. Guests tap **Nyalakan suara**
to unmute on their phones. Stopping the share stops audio capture too.

### Browser guest sessions (0.6.14+)

After approval, reloading the same invitation in the same tab reconnects
automatically with the name and permissions held by the host. The browser
stores a separate rotating rejoin key in session storage. The original
invitation stays single-use. If storage is blocked or the tab is closed,
ask for a fresh invitation. Offline guests keep their seats until the host
removes them or ends the room. Explicitly leaving clears the browser key.

### Protected Watch Party · Sync room (experimental, Windows 0.6.9+)

Open **Watch Party** and choose **Netflix** or **DRM**. Desktop viewers
need Xish Play 0.6.9 or later and independent access to the same video.
A phone browser can join as a companion for chat, reactions and playback
controls. Video appears only during an explicit window share. A Netflix episode link opens
the official site or app using the phone owner's own access. Playback in
the external phone app is independent of the room.

1. For Netflix, select **Create party** or **Join with code** before opening
   Netflix. Sign in separately and play the same episode. Guests can click
   **Open host’s episode on Netflix** once the host starts watching.
   Only standard video controls on a Netflix watch page are supported.
   Ads, different edits, unavailable titles or site restrictions can prevent sync.
2. For Widevine or PlayReady, each person starts the same licensed video
   first, then creates or joins a party next to the player. The manifest
   origin and path must match. Query parameters can differ.
3. The host shares a single-use link or QR with one person. Desktop guests
   can paste the link or a matching **XISH** code into **Join with code**.
   Each request needs host approval. Leave the Watch Party page open.
   The host can allow or revoke playback controls for each guest.
   Use **End party** or **Leave party** to stop sync.

Railway exchanges connection information. The WebRTC data channel carries
chat, reactions, controls, timing and a Netflix episode ID or a per-room hash of the manifest path and
origin. Desktop sync uses only this data channel. An explicit window share
sends the window image and available audio directly to browser guests.
Peers may see each other's IP addresses. Direct connections can fail on
restricted networks. Protected live streams are unsupported. Sync is approximate and can drift during buffering.

## Watch Party (preview)

1. Choose **Watch Party → Local** to browse all videos. You can also start
   from **Folders** or a film or series in **Library**.
   Folders uses the current source and filters and skips missing files.
   Search by title, series, or episode and check the thumbnail. Choose
   **Preview · 8s** for a silent local clip made with FFmpeg. Previewing
   keeps watch progress unchanged and does not create a room.
2. Choose **Internet · Railway** for a public invitation or **Local** for a
   private network. Each link or QR admits one request. Share it privately.
3. Guests open the link in a browser and tap **Gabung**. The host has
   45 seconds to approve or decline. After either decision or timeout,
   use the fresh link for the next person. **Replace invite** revokes
   an unused link. See browser guest sessions above for refresh behavior.
4. Guests tap **Nyalakan suara** to enable audio. Approved guests can
   play, pause, jump ten seconds and seek together on supported videos.
   The host can toggle **Control** individually or remove a guest.
   Volume, subtitles and fullscreen are local to each device.
5. Messages and reactions go directly to the host and are forwarded
   to connected guests. Each device keeps up to 80 messages in memory.
   **End party** disconnects everyone and invalidates all room links.

The Rust backend uses Axum and Tokio. The guest listener serves the invitation
and exchanges WebRTC connection details. Only the desktop player gets a separate
loopback URL for the selected video. Guests receive the live player feed with
some network delay. The room does not expose library, download or history APIs.
Each of up to four guests uses a separate connection and host upload bandwidth.
WebRTC peers can learn each other's IP addresses. Some networks block direct
connections. There is no TURN relay. Local invitations use HTTP on the chosen subnet.

Internet mode opens an outbound secure WebSocket to the Railway service after
the player loads. The QR code appears once the server confirms the room.
Online guests submit their name, single-use ticket and WebRTC connection details via HTTPS. Media, subtitles, and
playback updates travel directly between peers. Cloudflare STUN is used for
address discovery only. No tunnel, port forwarding, or connector download
is required. A new invitation is issued when a host reconnects. End party disconnects viewers and closes the invitation.

Hosting requires WebView support for video capture and
WebRTC. Use FFmpeg for MKV, embedded text subtitles and compatibility mode.

The installer and window now use Xish Play. The existing application identifier,
database and preference keys are retained for upgrades from Local Watch Library.

### Railway service

The Rust/Axum service in `server/` serves the guest page and relays WebRTC offers
and answers. It has no desktop library access. The host sends a random private
key in its first WebSocket message. Only the derived room ID is shared with
guests. Treat the entire invitation URL as private. The service keeps room
state in memory, so use one replica. Public room creation has no login.
The service caps active rooms at 128 and expires unanswered offers after 30 s.

Run `cargo run --locked --manifest-path server/Cargo.toml` to check it locally
on port 8080 or set `PORT` to override the port. Railway builds from `/server`
on `main` with the watch path `/server/**` and health check path `/health`.

## Watch on phone

For fullscreen subtitles on the phone player or as a Watch Party guest,
enable subtitles and tap **Layar penuh** below the video. Xish Play requests
hidden browser navigation or uses native video fullscreen on iPhone. Exit
with the system player controls or **Kembali**. If the browser disallows
fullscreen, the player fills the visible page and browser bars may remain.

1. Connect the PC and phone to the same private IPv4 network. The PC can use Ethernet.
2. Open **Watch on phone**, choose the network, and select **Start sharing**.
   If Windows asks, allow Xish Play on your private network.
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

## Build requirements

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

- Local solo playback opens in a separate player. Local Watch Party uses the embedded player.
- Series grouping uses local names and folder structure. Common names like
  `S02E03`, `Episode 3`, and `Series - 03` work best, especially in separate
  series and season folders.
- Progress tracking depends on mpv IPC being available after playback starts.
  VLC and Windows Media Player launch videos, but they do not currently report
  live progress back to the app.
