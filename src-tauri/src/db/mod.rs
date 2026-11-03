pub mod migrations;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use rusqlite::{params, Connection};
use tauri::{AppHandle, Manager};

use self::migrations::{
    CREATE_FOLDERS_TABLE, CREATE_SETTINGS_TABLE, CREATE_VIDEOS_TABLE, CREATE_WATCH_PROGRESS_TABLE,
    DATABASE_NAME, DEFAULT_SETTINGS,
};

pub fn database_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join(DATABASE_NAME))
}

pub fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .or_else(|_| fallback_data_dir())
        .map_err(|error| format!("Unable to resolve app data directory: {error}"))?;

    fs::create_dir_all(&app_data_dir)
        .map_err(|error| format!("Unable to create app data directory: {error}"))?;

    Ok(app_data_dir)
}

pub fn connect(app: &AppHandle) -> Result<Connection, String> {
    let path = database_path(app)?;
    let connection =
        Connection::open(path).map_err(|error| format!("Unable to open database: {error}"))?;

    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(|error| format!("Unable to configure database lock timeout: {error}"))?;

    run_migrations(&connection)?;
    Ok(connection)
}

pub fn run_migrations(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            ",
        )
        .map_err(|error| format!("Unable to configure database: {error}"))?;

    connection
        .execute_batch(CREATE_FOLDERS_TABLE)
        .map_err(|error| format!("Unable to create folders table: {error}"))?;
    connection
        .execute_batch(CREATE_VIDEOS_TABLE)
        .map_err(|error| format!("Unable to create videos table: {error}"))?;
    ensure_videos_thumbnail_column(connection)?;
    connection
        .execute_batch(CREATE_WATCH_PROGRESS_TABLE)
        .map_err(|error| format!("Unable to create watch progress table: {error}"))?;
    connection
        .execute_batch(CREATE_SETTINGS_TABLE)
        .map_err(|error| format!("Unable to create settings table: {error}"))?;
    connection
        .execute_batch(
            "
            CREATE INDEX IF NOT EXISTS idx_videos_folder_id ON videos(folder_id);
            CREATE INDEX IF NOT EXISTS idx_videos_active_missing ON videos(folder_id, is_missing);
            CREATE INDEX IF NOT EXISTS idx_videos_title_sort ON videos(title COLLATE NOCASE);
            ",
        )
        .map_err(|error| format!("Unable to create library indexes: {error}"))?;

    for (key, value) in DEFAULT_SETTINGS {
        connection
            .execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .map_err(|error| format!("Unable to insert default setting {key}: {error}"))?;
    }

    Ok(())
}

fn ensure_videos_thumbnail_column(connection: &Connection) -> Result<(), String> {
    let has_column = {
        let mut statement = connection
            .prepare("PRAGMA table_info(videos)")
            .map_err(|error| format!("Unable to inspect videos table: {error}"))?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|error| format!("Unable to read videos table columns: {error}"))?;

        let mut found = false;
        for column in columns {
            if column.map_err(|error| format!("Unable to map videos table column: {error}"))?
                == "thumbnail_path"
            {
                found = true;
                break;
            }
        }

        found
    };

    if !has_column {
        connection
            .execute("ALTER TABLE videos ADD COLUMN thumbnail_path TEXT", [])
            .map_err(|error| format!("Unable to add thumbnail_path column: {error}"))?;
    }

    Ok(())
}

fn fallback_data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .ok_or_else(|| "Unable to resolve OS data directory.".to_string())?;

    Ok(base.join("Local Watch Library"))
}
