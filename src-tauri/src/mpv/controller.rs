use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use crate::commands::playback::{PlayVideoRequest, PlayVideoResponse, PlaybackState};
use crate::mpv::ipc;

#[derive(Default)]
pub struct PlaybackSessions {
    sessions: Mutex<HashMap<String, PlaybackSession>>,
}

struct PlaybackSession {
    child: Child,
    ipc_path: String,
}

pub fn test_mpv_binary(mpv_path: Option<String>) -> Result<String, String> {
    let binary = resolve_mpv_binary(mpv_path.as_deref())?;
    let output = Command::new(&binary)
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

        let binary = resolve_mpv_binary(request.mpv_path.as_deref())?;
        let session_id = ipc::generate_session_id(request.video_id);
        let ipc_path = ipc::ipc_path(&session_id);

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
                    ipc_path: ipc_path.clone(),
                },
            );

        Ok(PlayVideoResponse {
            session_id,
            ipc_path,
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
            sessions.remove(&session_id);
            return Ok(PlaybackState {
                session_id,
                time_pos: None,
                duration: None,
                paused: None,
                is_running: false,
            });
        }

        let time_pos = get_f64_property(&session.ipc_path, "time-pos")
            .ok()
            .flatten();
        let duration = get_f64_property(&session.ipc_path, "duration")
            .ok()
            .flatten();
        let paused = get_bool_property(&session.ipc_path, "pause").ok().flatten();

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

        let _ = ipc::quit(&session.ipc_path);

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
