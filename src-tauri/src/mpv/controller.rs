use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use crate::commands::playback::{PlayVideoRequest, PlayVideoResponse, PlaybackState};
use crate::mpv::ipc;
use crate::process;

#[derive(Default)]
pub struct PlaybackSessions {
    sessions: Mutex<HashMap<String, PlaybackSession>>,
}

struct PlaybackSession {
    child: Child,
    ipc_path: Option<String>,
    last_time_pos: Option<f64>,
    last_duration: Option<f64>,
    last_paused: Option<bool>,
}

#[derive(Debug, Clone, Copy)]
enum PlayerMode {
    MpvSystem,
    MpvCustom,
    Vlc,
    WindowsMediaPlayer,
}

impl PlayerMode {
    fn from_request(value: Option<&str>) -> Result<Self, String> {
        match value.unwrap_or("system") {
            "system" => Ok(Self::MpvSystem),
            "custom" => Ok(Self::MpvCustom),
            "vlc" => Ok(Self::Vlc),
            "windows-media-player" => Ok(Self::WindowsMediaPlayer),
            _ => {
                Err("Player mode harus system, custom, vlc, atau windows-media-player.".to_string())
            }
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::MpvSystem | Self::MpvCustom => "mpv",
            Self::Vlc => "VLC",
            Self::WindowsMediaPlayer => "Windows Media Player",
        }
    }

    fn supports_tracking(self) -> bool {
        matches!(self, Self::MpvSystem | Self::MpvCustom)
    }
}

pub fn test_mpv_binary(mpv_path: Option<String>) -> Result<String, String> {
    let binary = resolve_mpv_binary(mpv_path.as_deref())?;
    let mut command = Command::new(&binary);
    process::configure_hidden(&mut command);

    let output = command
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| {
            format!("mpv tidak ditemukan atau tidak bisa dijalankan ({binary}): {error}")
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("mpv returned a non-zero status: {}", output.status)
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout
        .lines()
        .next()
        .unwrap_or("mpv is available")
        .to_string())
}

impl PlaybackSessions {
    pub fn play_video(&self, request: PlayVideoRequest) -> Result<PlayVideoResponse, String> {
        if !Path::new(&request.file_path).is_file() {
            return Err(
                "File video tidak ditemukan. Kemungkinan file sudah dipindahkan atau dihapus."
                    .to_string(),
            );
        }

        let player_mode = PlayerMode::from_request(request.player_mode.as_deref())?;

        if !player_mode.supports_tracking() {
            return self.play_external_video(&request, player_mode);
        }

        let binary = match player_mode {
            PlayerMode::MpvCustom => resolve_mpv_binary(request.mpv_path.as_deref())?,
            _ => resolve_mpv_binary(None)?,
        };
        let session_id = ipc::generate_session_id(request.video_id);
        let ipc_path = ipc::ipc_path(&session_id);

        self.stop_all_sessions()?;

        let mut command = Command::new(&binary);
        command
            .arg(&request.file_path)
            .arg(format!("--input-ipc-server={ipc_path}"))
            .arg("--force-window=yes")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        if request.start_position.unwrap_or_default() > 0.0 {
            command.arg(format!(
                "--start={:.3}",
                request.start_position.unwrap_or_default()
            ));
        }

        let child = command.spawn().map_err(|error| {
            format!(
                "mpv tidak ditemukan atau tidak bisa dijalankan ({binary}). Install mpv, tambahkan ke PATH, atau pilih custom mpv path di Settings. Detail: {error}"
            )
        })?;

        let mut child = child;

        thread::sleep(Duration::from_millis(250));
        if let Some(status) = child
            .try_wait()
            .map_err(|error| format!("Unable to check mpv process status: {error}"))?
        {
            return Err(format!(
                "mpv berhasil dipanggil tapi langsung tertutup dengan status {status}. Cek apakah file video masih valid dan path mpv benar."
            ));
        }

        self.sessions
            .lock()
            .map_err(|_| "Playback session lock is poisoned.".to_string())?
            .insert(
                session_id.clone(),
                PlaybackSession {
                    child,
                    ipc_path: Some(ipc_path.clone()),
                    last_time_pos: None,
                    last_duration: None,
                    last_paused: None,
                },
            );

        Ok(PlayVideoResponse {
            session_id: Some(session_id),
            ipc_path: Some(ipc_path),
            tracking_supported: true,
            player_label: player_mode.label().to_string(),
        })
    }

    pub fn get_playback_state(&self, session_id: String) -> Result<PlaybackState, String> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Playback session lock is poisoned.".to_string())?;

        let Some(session) = sessions.get_mut(&session_id) else {
            return Ok(PlaybackState {
                session_id,
                time_pos: None,
                duration: None,
                paused: None,
                is_running: false,
            });
        };

        if session
            .child
            .try_wait()
            .map_err(|error| format!("Unable to check mpv process status: {error}"))?
            .is_some()
        {
            let session = sessions.remove(&session_id).expect("session exists");
            return Ok(PlaybackState {
                session_id,
                time_pos: session.last_time_pos,
                duration: session.last_duration,
                paused: session.last_paused,
                is_running: false,
            });
        }

        let time_pos = session
            .ipc_path
            .as_deref()
            .and_then(|ipc_path| get_f64_property(ipc_path, "time-pos").ok().flatten());
        let duration = session
            .ipc_path
            .as_deref()
            .and_then(|ipc_path| get_f64_property(ipc_path, "duration").ok().flatten());
        let paused = session
            .ipc_path
            .as_deref()
            .and_then(|ipc_path| get_bool_property(ipc_path, "pause").ok().flatten());

        if time_pos.is_some() {
            session.last_time_pos = time_pos;
        }

        if duration.is_some() {
            session.last_duration = duration;
        }

        if paused.is_some() {
            session.last_paused = paused;
        }

        Ok(PlaybackState {
            session_id,
            time_pos,
            duration,
            paused,
            is_running: true,
        })
    }

    pub fn stop_playback(&self, session_id: String) -> Result<(), String> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Playback session lock is poisoned.".to_string())?;

        let Some(mut session) = sessions.remove(&session_id) else {
            return Ok(());
        };

        if let Some(ipc_path) = session.ipc_path.as_deref() {
            let _ = ipc::quit(ipc_path);
        }

        if session
            .child
            .try_wait()
            .map_err(|error| format!("Unable to check mpv process status: {error}"))?
            .is_none()
        {
            session
                .child
                .kill()
                .map_err(|error| format!("Unable to terminate mpv process: {error}"))?;
        }

        Ok(())
    }

    fn play_external_video(
        &self,
        request: &PlayVideoRequest,
        player_mode: PlayerMode,
    ) -> Result<PlayVideoResponse, String> {
        let binary = match player_mode {
            PlayerMode::Vlc => resolve_vlc_binary(),
            PlayerMode::WindowsMediaPlayer => resolve_windows_media_player_binary(),
            _ => unreachable!("mpv playback is handled by PlaybackSessions"),
        }?;

        let session_id = ipc::generate_session_id(request.video_id);

        self.stop_all_sessions()?;

        let mut command = Command::new(&binary);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        match player_mode {
            PlayerMode::Vlc => {
                if request.start_position.unwrap_or_default() > 0.0 {
                    command.arg(format!(
                        "--start-time={:.3}",
                        request.start_position.unwrap_or_default()
                    ));
                }
                command.arg(&request.file_path);
            }
            PlayerMode::WindowsMediaPlayer => {
                command.arg("/play").arg(&request.file_path);
            }
            _ => unreachable!("mpv playback is handled by PlaybackSessions"),
        }

        let mut child = command.spawn().map_err(|error| {
            format!(
                "{} tidak ditemukan atau tidak bisa dijalankan ({binary}). Detail: {error}",
                player_mode.label()
            )
        })?;

        thread::sleep(Duration::from_millis(250));
        if let Some(status) = child.try_wait().map_err(|error| {
            format!(
                "Unable to check {} process status: {error}",
                player_mode.label()
            )
        })? {
            if !status.success() {
                return Err(format!(
                    "{} berhasil dipanggil tapi langsung tertutup dengan status {status}. Cek apakah file video masih valid dan player terinstall.",
                    player_mode.label()
                ));
            }

            return Ok(PlayVideoResponse {
                session_id: None,
                ipc_path: None,
                tracking_supported: false,
                player_label: player_mode.label().to_string(),
            });
        }

        self.sessions
            .lock()
            .map_err(|_| "Playback session lock is poisoned.".to_string())?
            .insert(
                session_id.clone(),
                PlaybackSession {
                    child,
                    ipc_path: None,
                    last_time_pos: None,
                    last_duration: None,
                    last_paused: None,
                },
            );

        Ok(PlayVideoResponse {
            session_id: Some(session_id),
            ipc_path: None,
            tracking_supported: false,
            player_label: player_mode.label().to_string(),
        })
    }

    fn stop_all_sessions(&self) -> Result<(), String> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Playback session lock is poisoned.".to_string())?;

        for (_, mut session) in sessions.drain() {
            if let Some(ipc_path) = session.ipc_path.as_deref() {
                let _ = ipc::quit(ipc_path);
            }

            if session
                .child
                .try_wait()
                .map_err(|error| format!("Unable to check player process status: {error}"))?
                .is_none()
            {
                session
                    .child
                    .kill()
                    .map_err(|error| format!("Unable to terminate player process: {error}"))?;
            }
        }

        Ok(())
    }
}

pub(crate) fn resolve_mpv_binary(mpv_path: Option<&str>) -> Result<String, String> {
    let candidate = mpv_path.unwrap_or_default().trim();

    if candidate.is_empty() {
        return Ok(default_mpv_binary());
    }

    if !Path::new(candidate).is_file() {
        return Err("Custom mpv path tidak valid atau file tidak ditemukan.".to_string());
    }

    Ok(candidate.to_string())
}

fn resolve_vlc_binary() -> Result<String, String> {
    for &candidate in default_vlc_candidates() {
        if Path::new(candidate).is_file() {
            return Ok(candidate.to_string());
        }
    }

    Ok("vlc".to_string())
}

fn resolve_windows_media_player_binary() -> Result<String, String> {
    #[cfg(windows)]
    {
        for candidate in [
            r"C:\Program Files\Windows Media Player\wmplayer.exe",
            r"C:\Program Files (x86)\Windows Media Player\wmplayer.exe",
        ] {
            if Path::new(candidate).is_file() {
                return Ok(candidate.to_string());
            }
        }

        Ok("wmplayer.exe".to_string())
    }

    #[cfg(not(windows))]
    {
        Err("Windows Media Player hanya tersedia di Windows.".to_string())
    }
}

#[cfg(windows)]
fn default_vlc_candidates() -> &'static [&'static str] {
    &[
        r"C:\Program Files\VideoLAN\VLC\vlc.exe",
        r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe",
    ]
}

#[cfg(target_os = "macos")]
fn default_vlc_candidates() -> &'static [&'static str] {
    &["/Applications/VLC.app/Contents/MacOS/VLC"]
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn default_vlc_candidates() -> &'static [&'static str] {
    &["/usr/bin/vlc", "/usr/local/bin/vlc"]
}

#[cfg(windows)]
fn default_mpv_binary() -> String {
    for candidate in [
        r"C:\Program Files\mpv\mpv.exe",
        r"C:\Program Files (x86)\mpv\mpv.exe",
    ] {
        if Path::new(candidate).is_file() {
            return candidate.to_string();
        }
    }

    "mpv.exe".to_string()
}

#[cfg(not(windows))]
fn default_mpv_binary() -> String {
    "mpv".to_string()
}

fn get_f64_property(ipc_path: &str, property: &str) -> Result<Option<f64>, String> {
    Ok(ipc::get_property(ipc_path, property)?.and_then(|value| value.as_f64()))
}

fn get_bool_property(ipc_path: &str, property: &str) -> Result<Option<bool>, String> {
    Ok(ipc::get_property(ipc_path, property)?.and_then(|value| value.as_bool()))
}
