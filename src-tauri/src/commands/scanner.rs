use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use tauri::AppHandle;

use crate::commands::settings;
use crate::db;
use crate::thumbnails;

pub const SUPPORTED_VIDEO_EXTENSIONS: &[&str] =
    &["mp4", "mkv", "avi", "mov", "webm", "m4v", "flv", "wmv"];

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedVideoFile {
    pub file_path: String,
    pub file_name: String,
    pub title: String,
    pub extension: String,
    pub file_size: u64,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFolderResult {
    pub folder_path: String,
    pub folder_name: String,
    pub videos: Vec<ScannedVideoFile>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFolderResult {
    pub folder_id: i64,
    pub folder_path: String,
    pub folder_name: String,
    pub video_count: usize,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFolder {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub is_active: bool,
    pub last_scanned_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoItem {
    pub id: i64,
    pub folder_id: i64,
    pub file_path: String,
    pub file_name: String,
    pub title: String,
    pub extension: String,
    pub file_size: i64,
    pub thumbnail_path: Option<String>,
    pub is_missing: bool,
    pub last_position: f64,
    pub duration: f64,
    pub watched_percent: f64,
    pub is_finished: bool,
    pub last_watched_at: Option<String>,
    pub status: String,
}

#[tauri::command]
pub fn initialize_database(app: AppHandle) -> Result<(), String> {
    db::connect(&app).map(|_| ())
}

#[tauri::command]
pub fn pick_folder() -> Result<Option<String>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("Import watch folder")
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn scan_folder(folder_path: String) -> Result<ScanFolderResult, String> {
    scan_folder_path(&folder_path)
}

#[tauri::command]
pub fn import_folder(app: AppHandle, folder_path: String) -> Result<ImportFolderResult, String> {
    let scan_result = scan_folder_path(&folder_path)?;
    let connection = db::connect(&app)?;
    let app_data_dir = db::app_data_dir(&app)?;
    let thumbnail_dir = thumbnails::thumbnail_dir(&app_data_dir)?;
    let app_settings = settings::load_app_settings(&connection)?;
    let mpv_path = thumbnail_mpv_path(&app_settings);
    let folder_id = persist_scan_result(&connection, &scan_result, &thumbnail_dir, mpv_path)?;

    Ok(ImportFolderResult {
        folder_id,
        folder_path: scan_result.folder_path,
        folder_name: scan_result.folder_name,
        video_count: scan_result.videos.len(),
    })
}

#[tauri::command]
pub fn rescan_folder(app: AppHandle, folder_id: i64) -> Result<ImportFolderResult, String> {
    let connection = db::connect(&app)?;
    let folder_path = connection
        .query_row(
            "SELECT path FROM folders WHERE id = ?1",
            params![folder_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Unable to load folder: {error}"))?
        .ok_or_else(|| "Folder tidak ditemukan di library.".to_string())?;

    let scan_result = scan_folder_path(&folder_path)?;
    let app_data_dir = db::app_data_dir(&app)?;
    let thumbnail_dir = thumbnails::thumbnail_dir(&app_data_dir)?;
    let app_settings = settings::load_app_settings(&connection)?;
    let mpv_path = thumbnail_mpv_path(&app_settings);
    let persisted_folder_id =
        persist_scan_result(&connection, &scan_result, &thumbnail_dir, mpv_path)?;

    Ok(ImportFolderResult {
        folder_id: persisted_folder_id,
        folder_path: scan_result.folder_path,
        folder_name: scan_result.folder_name,
        video_count: scan_result.videos.len(),
    })
}

#[tauri::command]
pub fn get_folders(app: AppHandle) -> Result<Vec<LibraryFolder>, String> {
    let connection = db::connect(&app)?;
    let mut statement = connection
        .prepare(
            "
            SELECT id, path, name, is_active, last_scanned_at, created_at, updated_at
            FROM folders
            ORDER BY name COLLATE NOCASE ASC
            ",
        )
        .map_err(|error| format!("Unable to load folders: {error}"))?;

    let folders = statement
        .query_map([], |row| {
            Ok(LibraryFolder {
                id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                is_active: row.get::<_, i64>(3)? == 1,
                last_scanned_at: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })
        .map_err(|error| format!("Unable to read folders: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Unable to map folders: {error}"))?;

    Ok(folders)
}

#[tauri::command]
pub fn get_videos(app: AppHandle) -> Result<Vec<VideoItem>, String> {
    let connection = db::connect(&app)?;
    let mut statement = connection
        .prepare(
            "
            SELECT
              videos.id,
              videos.folder_id,
              videos.file_path,
              videos.file_name,
              videos.title,
              videos.extension,
              COALESCE(videos.file_size, 0),
              videos.thumbnail_path,
              videos.is_missing,
              COALESCE(watch_progress.last_position, 0),
              COALESCE(watch_progress.duration, 0),
              COALESCE(watch_progress.watched_percent, 0),
              COALESCE(watch_progress.is_finished, 0),
              watch_progress.last_watched_at
            FROM videos
            LEFT JOIN watch_progress ON watch_progress.video_id = videos.id
            INNER JOIN folders ON folders.id = videos.folder_id
            WHERE folders.is_active = 1
            ORDER BY videos.title COLLATE NOCASE ASC
            ",
        )
        .map_err(|error| format!("Unable to load videos: {error}"))?;

    let videos = statement
        .query_map([], |row| {
            let is_missing = row.get::<_, i64>(8)? == 1;
            let watched_percent = row.get::<_, f64>(11)?;
            let is_finished = row.get::<_, i64>(12)? == 1;
            let status = if is_missing {
                "missing"
            } else if is_finished {
                "finished"
            } else if watched_percent > 0.0 {
                "watching"
            } else {
                "new"
            };

            Ok(VideoItem {
                id: row.get(0)?,
                folder_id: row.get(1)?,
                file_path: row.get(2)?,
                file_name: row.get(3)?,
                title: row.get(4)?,
                extension: row.get(5)?,
                file_size: row.get(6)?,
                thumbnail_path: row.get(7)?,
                is_missing,
                last_position: row.get(9)?,
                duration: row.get(10)?,
                watched_percent,
                is_finished,
                last_watched_at: row.get(13)?,
                status: status.to_string(),
            })
        })
        .map_err(|error| format!("Unable to read videos: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Unable to map videos: {error}"))?;

    Ok(videos)
}

#[tauri::command]
pub fn remove_folder(app: AppHandle, folder_id: i64) -> Result<(), String> {
    let connection = db::connect(&app)?;
    connection
        .execute("DELETE FROM folders WHERE id = ?1", params![folder_id])
        .map(|_| ())
        .map_err(|error| format!("Unable to remove folder from library: {error}"))
}

fn scan_folder_path(folder_path: &str) -> Result<ScanFolderResult, String> {
    let root = fs::canonicalize(folder_path).map_err(|error| {
        format!("Folder tidak bisa dibaca atau tidak ditemukan ({folder_path}): {error}")
    })?;

    if !root.is_dir() {
        return Err("Path yang dipilih bukan folder.".to_string());
    }

    let mut videos = Vec::new();
    scan_directory(&root, &mut videos)?;
    videos.sort_by(|left, right| {
        left.file_path
            .to_lowercase()
            .cmp(&right.file_path.to_lowercase())
    });

    Ok(ScanFolderResult {
        folder_path: path_to_string(&root),
        folder_name: folder_name(&root),
        videos,
    })
}

fn scan_directory(path: &Path, videos: &mut Vec<ScannedVideoFile>) -> Result<(), String> {
    let entries = fs::read_dir(path)
        .map_err(|error| format!("Folder tidak bisa dibaca ({}): {error}", path.display()))?;

    for entry in entries {
        let entry = entry.map_err(|error| format!("Unable to read directory entry: {error}"))?;
        let entry_path = entry.path();

        if should_skip_path(&entry_path) {
            continue;
        }

        if entry_path.is_dir() {
            scan_directory(&entry_path, videos)?;
            continue;
        }

        if !entry_path.is_file() {
            continue;
        }

        let Some(extension) = normalized_extension(&entry_path) else {
            continue;
        };

        if !SUPPORTED_VIDEO_EXTENSIONS.contains(&extension.as_str()) {
            continue;
        }

        let metadata = entry
            .metadata()
            .map_err(|error| format!("Unable to read file metadata: {error}"))?;
        let file_name = entry_path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();

        videos.push(ScannedVideoFile {
            file_path: path_to_string(&entry_path),
            file_name,
            title: cleanup_title(&entry_path),
            extension,
            file_size: metadata.len(),
        });
    }

    Ok(())
}

fn persist_scan_result(
    connection: &Connection,
    scan_result: &ScanFolderResult,
    thumbnail_dir: &Path,
    mpv_path: Option<&str>,
) -> Result<i64, String> {
    connection
        .execute(
            "
            INSERT INTO folders (path, name, is_active, last_scanned_at, updated_at)
            VALUES (?1, ?2, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            ON CONFLICT(path) DO UPDATE SET
              name = excluded.name,
              is_active = 1,
              last_scanned_at = CURRENT_TIMESTAMP,
              updated_at = CURRENT_TIMESTAMP
            ",
            params![scan_result.folder_path, scan_result.folder_name],
        )
        .map_err(|error| format!("Unable to save folder: {error}"))?;

    let folder_id = connection
        .query_row(
            "SELECT id FROM folders WHERE path = ?1",
            params![scan_result.folder_path],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("Unable to resolve saved folder: {error}"))?;

    connection
        .execute(
            "UPDATE videos SET is_missing = 1, updated_at = CURRENT_TIMESTAMP WHERE folder_id = ?1",
            params![folder_id],
        )
        .map_err(|error| format!("Unable to prepare folder rescan: {error}"))?;

    let mut seen_paths = HashSet::new();
    for video in &scan_result.videos {
        seen_paths.insert(video.file_path.clone());
        connection
            .execute(
                "
                INSERT INTO videos (
                  folder_id,
                  file_path,
                  file_name,
                  title,
                  extension,
                  file_size,
                  is_missing,
                  updated_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, CURRENT_TIMESTAMP)
                ON CONFLICT(file_path) DO UPDATE SET
                  folder_id = excluded.folder_id,
                  file_name = excluded.file_name,
                  title = excluded.title,
                  extension = excluded.extension,
                  file_size = excluded.file_size,
                  is_missing = 0,
                  updated_at = CURRENT_TIMESTAMP
                ",
                params![
                    folder_id,
                    video.file_path,
                    video.file_name,
                    video.title,
                    video.extension,
                    video.file_size as i64,
                ],
            )
            .map_err(|error| format!("Unable to save video {}: {error}", video.file_name))?;

        let video_id = connection
            .query_row(
                "SELECT id FROM videos WHERE file_path = ?1",
                params![video.file_path],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|error| {
                format!("Unable to resolve saved video {}: {error}", video.file_name)
            })?;

        let existing_thumbnail = connection
            .query_row(
                "SELECT thumbnail_path FROM videos WHERE id = ?1",
                params![video_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(|error| format!("Unable to load existing thumbnail: {error}"))?
            .flatten();

        let has_existing_thumbnail = existing_thumbnail
            .as_deref()
            .map(|path| Path::new(path).is_file())
            .unwrap_or(false);

        if !has_existing_thumbnail {
            let output_path = thumbnail_dir.join(format!("video-{video_id}.jpg"));
            if let Some(thumbnail_path) =
                thumbnails::generate_video_thumbnail(&video.file_path, &output_path, mpv_path)
                    .ok()
                    .flatten()
            {
                connection
                    .execute(
                        "UPDATE videos SET thumbnail_path = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                        params![thumbnail_path, video_id],
                    )
                    .map_err(|error| {
                        format!("Unable to save thumbnail path for {}: {error}", video.file_name)
                    })?;
            }
        }
    }

    if seen_paths.is_empty() {
        return Ok(folder_id);
    }

    Ok(folder_id)
}

fn thumbnail_mpv_path(settings: &settings::AppSettings) -> Option<&str> {
    if settings.player_mode == "custom" && !settings.custom_mpv_path.trim().is_empty() {
        return Some(settings.custom_mpv_path.trim());
    }

    None
}

fn should_skip_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.starts_with('.'))
        .unwrap_or(false)
}

fn normalized_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|value| value.trim_start_matches('.').to_lowercase())
}

fn cleanup_title(path: &Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().replace(['_', '.'], " "))
        .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Untitled video".to_string())
}

fn folder_name(path: &PathBuf) -> String {
    path.file_name()
        .map(|value| value.to_string_lossy().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn path_to_string(path: &Path) -> String {
    let raw = path.to_string_lossy().to_string();

    #[cfg(windows)]
    {
        if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{stripped}");
        }

        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return stripped.to_string();
        }
    }

    raw
}
