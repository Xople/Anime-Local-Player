use rusqlite::{params, Connection, OptionalExtension};
use tauri::AppHandle;

use crate::db;
use crate::mpv::controller::test_mpv_binary;

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub player_mode: String,
    pub custom_mpv_path: String,
    pub auto_resume: bool,
    pub finish_threshold_percent: f64,
    pub finish_remaining_seconds: f64,
    pub progress_save_interval_seconds: f64,
    pub skip_filler: bool,
    pub online_filler: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            player_mode: "system".to_string(),
            custom_mpv_path: String::new(),
            auto_resume: true,
            finish_threshold_percent: 90.0,
            finish_remaining_seconds: 120.0,
            progress_save_interval_seconds: 15.0,
            skip_filler: false,
            online_filler: false,
        }
    }
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<AppSettings, String> {
    let connection = db::connect(&app)?;
    load_app_settings(&connection)
}

#[tauri::command]
pub fn update_settings(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    if !is_valid_player_mode(&settings.player_mode) {
        return Err(
            "Player mode must be system, custom, vlc, or windows-media-player.".to_string(),
        );
    }

    if !(1.0..=100.0).contains(&settings.finish_threshold_percent) {
        return Err("Finished threshold percent must be between 1 and 100.".to_string());
    }

    if settings.finish_remaining_seconds < 1.0 {
        return Err("Finished remaining seconds must be at least 1.".to_string());
    }

    if !(5.0..=60.0).contains(&settings.progress_save_interval_seconds) {
        return Err("Progress save interval must be between 5 and 60 seconds.".to_string());
    }

    let mut connection = db::connect(&app)?;
    let transaction = connection
        .transaction()
        .map_err(|error| error.to_string())?;

    save_setting(&transaction, "player_mode", &settings.player_mode)?;
    save_setting(&transaction, "custom_mpv_path", &settings.custom_mpv_path)?;
    save_setting(
        &transaction,
        "auto_resume",
        if settings.auto_resume {
            "true"
        } else {
            "false"
        },
    )?;
    save_setting(
        &transaction,
        "finish_threshold_percent",
        &settings.finish_threshold_percent.to_string(),
    )?;
    save_setting(
        &transaction,
        "finish_remaining_seconds",
        &settings.finish_remaining_seconds.to_string(),
    )?;
    save_setting(
        &transaction,
        "progress_save_interval_seconds",
        &settings.progress_save_interval_seconds.to_string(),
    )?;
    save_setting(
        &transaction,
        "skip_filler",
        &settings.skip_filler.to_string(),
    )?;
    save_setting(
        &transaction,
        "online_filler",
        &settings.online_filler.to_string(),
    )?;

    transaction.commit().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn pick_mpv_executable() -> Result<Option<String>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("Select mpv executable")
        .pick_file()
        .map(|path| path.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn test_mpv(mpv_path: Option<String>) -> Result<String, String> {
    test_mpv_binary(mpv_path)
}

pub(crate) fn load_app_settings(connection: &Connection) -> Result<AppSettings, String> {
    let defaults = AppSettings::default();
    let player_mode = load_setting(connection, "player_mode", &defaults.player_mode)?;
    let save_interval = parse_number_setting(
        &load_setting(connection, "progress_save_interval_seconds", "15")?,
        defaults.progress_save_interval_seconds,
    );

    Ok(AppSettings {
        player_mode: if is_valid_player_mode(&player_mode) {
            player_mode
        } else {
            defaults.player_mode
        },
        custom_mpv_path: load_setting(connection, "custom_mpv_path", &defaults.custom_mpv_path)?,
        auto_resume: parse_bool_setting(
            &load_setting(connection, "auto_resume", "true")?,
            defaults.auto_resume,
        ),
        finish_threshold_percent: parse_number_setting(
            &load_setting(connection, "finish_threshold_percent", "90")?,
            defaults.finish_threshold_percent,
        ),
        finish_remaining_seconds: parse_number_setting(
            &load_setting(connection, "finish_remaining_seconds", "120")?,
            defaults.finish_remaining_seconds,
        ),
        progress_save_interval_seconds: if (5.0..=60.0).contains(&save_interval) {
            save_interval
        } else {
            defaults.progress_save_interval_seconds
        },
        skip_filler: parse_bool_setting(&load_setting(connection, "skip_filler", "false")?, false),
        online_filler: parse_bool_setting(
            &load_setting(connection, "online_filler", "false")?,
            false,
        ),
    })
}

fn load_setting(connection: &Connection, key: &str, fallback: &str) -> Result<String, String> {
    connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map(|value| value.unwrap_or_else(|| fallback.to_string()))
        .map_err(|error| format!("Unable to load setting {key}: {error}"))
}

fn save_setting(connection: &Connection, key: &str, value: &str) -> Result<(), String> {
    connection
        .execute(
            "
            INSERT INTO settings (key, value, updated_at)
            VALUES (?1, ?2, CURRENT_TIMESTAMP)
            ON CONFLICT(key) DO UPDATE SET
              value = excluded.value,
              updated_at = CURRENT_TIMESTAMP
            ",
            params![key, value],
        )
        .map(|_| ())
        .map_err(|error| format!("Unable to save setting {key}: {error}"))
}

fn is_valid_player_mode(value: &str) -> bool {
    matches!(value, "system" | "custom" | "vlc" | "windows-media-player")
}

fn parse_bool_setting(value: &str, fallback: bool) -> bool {
    match value.trim().to_lowercase().as_str() {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => fallback,
    }
}

fn parse_number_setting(value: &str, fallback: f64) -> f64 {
    value.trim().parse::<f64>().unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_checkpoint_interval_uses_the_new_default() {
        let connection = Connection::open_in_memory().unwrap();
        db::run_migrations(&connection).unwrap();
        save_setting(&connection, "progress_save_interval_seconds", "900").unwrap();
        assert_eq!(
            load_app_settings(&connection)
                .unwrap()
                .progress_save_interval_seconds,
            15.0
        );
        save_setting(&connection, "progress_save_interval_seconds", "25").unwrap();
        assert_eq!(
            load_app_settings(&connection)
                .unwrap()
                .progress_save_interval_seconds,
            25.0
        );
    }
}
