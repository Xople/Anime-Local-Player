use rusqlite::{params, OptionalExtension};
use tauri::{AppHandle, State};

use crate::commands::settings;
use crate::db;
use crate::mpv::controller::PlaybackSessions;

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayVideoRequest {
    pub video_id: i64,
    pub file_path: String,
    pub player_mode: Option<String>,
    pub start_position: Option<f64>,
    pub mpv_path: Option<String>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayVideoResponse {
    pub session_id: Option<String>,
    pub ipc_path: Option<String>,
    pub tracking_supported: bool,
    pub player_label: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub session_id: String,
    pub time_pos: Option<f64>,
    pub duration: Option<f64>,
    pub paused: Option<bool>,
    pub is_running: bool,
}

#[tauri::command]
pub fn play_video(
    state: State<'_, PlaybackSessions>,
    request: PlayVideoRequest,
) -> Result<PlayVideoResponse, String> {
    state.play_video(request)
}

#[tauri::command]
pub fn get_playback_state(
    state: State<'_, PlaybackSessions>,
    session_id: String,
) -> Result<PlaybackState, String> {
    state.get_playback_state(session_id)
}

#[tauri::command]
pub fn stop_playback(state: State<'_, PlaybackSessions>, session_id: String) -> Result<(), String> {
    state.stop_playback(session_id)
}

#[tauri::command]
pub fn save_progress(
    app: AppHandle,
    video_id: i64,
    position: f64,
    duration: f64,
) -> Result<(), String> {
    if position < 0.0 || duration < 0.0 {
        return Err("Progress values cannot be negative.".to_string());
    }

    let connection = db::connect(&app)?;
    let exists = connection
        .query_row(
            "SELECT 1 FROM videos WHERE id = ?1",
            params![video_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|error| format!("Unable to validate video progress target: {error}"))?
        .is_some();

    if !exists {
        return Err("Video tidak ditemukan di library.".to_string());
    }

    let app_settings = settings::load_app_settings(&connection)?;
    let watched_percent = calculate_watched_percent(position, duration);
    let is_finished = should_mark_finished(
        position,
        duration,
        app_settings.finish_threshold_percent,
        app_settings.finish_remaining_seconds,
    );

    connection
        .execute(
            "
            INSERT INTO watch_progress (
              video_id,
              last_position,
              duration,
              watched_percent,
              is_finished,
              play_count,
              last_watched_at,
              updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            ON CONFLICT(video_id) DO UPDATE SET
              last_position = excluded.last_position,
              duration = excluded.duration,
              watched_percent = excluded.watched_percent,
              is_finished = excluded.is_finished,
              play_count = CASE
                WHEN watch_progress.play_count < 1 THEN 1
                ELSE watch_progress.play_count
              END,
              last_watched_at = CURRENT_TIMESTAMP,
              updated_at = CURRENT_TIMESTAMP
            ",
            params![
                video_id,
                position,
                duration,
                watched_percent,
                if is_finished { 1 } else { 0 },
            ],
        )
        .map(|_| ())
        .map_err(|error| format!("Unable to save watch progress: {error}"))
}

#[tauri::command]
pub fn reset_progress(app: AppHandle, video_id: i64) -> Result<(), String> {
    let connection = db::connect(&app)?;
    connection
        .execute(
            "
            INSERT INTO watch_progress (
              video_id,
              last_position,
              duration,
              watched_percent,
              is_finished,
              play_count,
              updated_at
            )
            VALUES (?1, 0, 0, 0, 0, 0, CURRENT_TIMESTAMP)
            ON CONFLICT(video_id) DO UPDATE SET
              last_position = 0,
              duration = 0,
              watched_percent = 0,
              is_finished = 0,
              updated_at = CURRENT_TIMESTAMP
            ",
            params![video_id],
        )
        .map(|_| ())
        .map_err(|error| format!("Unable to reset watch progress: {error}"))
}

#[tauri::command]
pub fn mark_finished(app: AppHandle, video_id: i64) -> Result<(), String> {
    let connection = db::connect(&app)?;
    connection
        .execute(
            "
            INSERT INTO watch_progress (
              video_id,
              last_position,
              duration,
              watched_percent,
              is_finished,
              play_count,
              last_watched_at,
              updated_at
            )
            VALUES (?1, 0, 0, 100, 1, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            ON CONFLICT(video_id) DO UPDATE SET
              watched_percent = 100,
              is_finished = 1,
              last_watched_at = CURRENT_TIMESTAMP,
              updated_at = CURRENT_TIMESTAMP
            ",
            params![video_id],
        )
        .map(|_| ())
        .map_err(|error| format!("Unable to mark video as finished: {error}"))
}

fn calculate_watched_percent(position: f64, duration: f64) -> f64 {
    if duration <= 0.0 {
        return 0.0;
    }

    ((position / duration) * 100.0).round().clamp(0.0, 100.0)
}

fn should_mark_finished(
    position: f64,
    duration: f64,
    threshold_percent: f64,
    remaining_seconds: f64,
) -> bool {
    if duration <= 0.0 {
        return false;
    }

    let percent = (position / duration) * 100.0;
    let remaining = duration - position;

    percent >= threshold_percent || remaining <= remaining_seconds
}
