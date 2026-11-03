use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter};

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

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ThumbnailProgress {
    folder_id: i64,
    updated: usize,
    total: usize,
    generated: usize,
    done: bool,
}

struct PendingThumbnail {
    id: i64,
    file_path: String,
    existing_thumbnail_path: Option<String>,
}

#[tauri::command]
pub async fn initialize_database(app: AppHandle) -> Result<(), String> {
    spawn_blocking(move || db::connect(&app).map(|_| ()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn pick_folder() -> Result<Option<String>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("Import watch folder")
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn scan_folder(folder_path: String) -> Result<ScanFolderResult, String> {
    spawn_blocking(move || scan_folder_path(&folder_path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn import_folder(
    app: AppHandle,
    folder_path: String,
) -> Result<ImportFolderResult, String> {
    spawn_blocking(move || import_folder_blocking(app, folder_path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn rescan_folder(app: AppHandle, folder_id: i64) -> Result<ImportFolderResult, String> {
    spawn_blocking(move || rescan_folder_blocking(app, folder_id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_folders(app: AppHandle) -> Result<Vec<LibraryFolder>, String> {
    spawn_blocking(move || get_folders_blocking(&app))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_videos(app: AppHandle) -> Result<Vec<VideoItem>, String> {
    spawn_blocking(move || get_videos_blocking(&app))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn remove_folder(app: AppHandle, folder_id: i64) -> Result<(), String> {
    spawn_blocking(move || remove_folder_blocking(&app, folder_id))
        .await
        .map_err(|error| error.to_string())?
}

fn import_folder_blocking(
    app: AppHandle,
    folder_path: String,
) -> Result<ImportFolderResult, String> {
    let scan_result = scan_folder_path(&folder_path)?;
    let mut connection = db::connect(&app)?;
    let folder_id = persist_scan_result(&mut connection, &scan_result)?;
    let pending_thumbnails = collect_pending_thumbnails(&connection, folder_id)?;

    spawn_thumbnail_generation(app, folder_id, pending_thumbnails);

    Ok(ImportFolderResult {
        folder_id,
        folder_path: scan_result.folder_path,
        folder_name: scan_result.folder_name,
        video_count: scan_result.videos.len(),
    })
}

fn rescan_folder_blocking(app: AppHandle, folder_id: i64) -> Result<ImportFolderResult, String> {
    let mut connection = db::connect(&app)?;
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
    let persisted_folder_id = persist_scan_result(&mut connection, &scan_result)?;
    let pending_thumbnails = collect_pending_thumbnails(&connection, persisted_folder_id)?;

    spawn_thumbnail_generation(app, persisted_folder_id, pending_thumbnails);

    Ok(ImportFolderResult {
        folder_id: persisted_folder_id,
        folder_path: scan_result.folder_path,
        folder_name: scan_result.folder_name,
        video_count: scan_result.videos.len(),
    })
}

fn get_folders_blocking(app: &AppHandle) -> Result<Vec<LibraryFolder>, String> {
    let connection = db::connect(app)?;
    let mut statement = connection
        .prepare_cached(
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

fn get_videos_blocking(app: &AppHandle) -> Result<Vec<VideoItem>, String> {
    let connection = db::connect(app)?;
    let mut statement = connection
        .prepare_cached(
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

fn remove_folder_blocking(app: &AppHandle, folder_id: i64) -> Result<(), String> {
    let connection = db::connect(app)?;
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
    videos.sort_by_cached_key(|video| video.file_path.to_lowercase());

    Ok(ScanFolderResult {
        folder_path: path_to_string(&root),
        folder_name: folder_name(&root),
        videos,
    })
}

fn scan_directory(root: &Path, videos: &mut Vec<ScannedVideoFile>) -> Result<(), String> {
    let mut directories = vec![root.to_path_buf()];

    while let Some(path) = directories.pop() {
        let entries = fs::read_dir(&path)
            .map_err(|error| format!("Folder tidak bisa dibaca ({}): {error}", path.display()))?;

        for entry in entries {
            let entry =
                entry.map_err(|error| format!("Unable to read directory entry: {error}"))?;
            let entry_path = entry.path();

            if should_skip_path(&entry_path) {
                continue;
            }

            let file_type = entry
                .file_type()
                .map_err(|error| format!("Unable to read file type: {error}"))?;
            let is_directory = if file_type.is_symlink() {
                entry_path.is_dir()
            } else {
                file_type.is_dir()
            };

            if is_directory {
                directories.push(entry_path);
                continue;
            }

            let is_file = if file_type.is_symlink() {
                entry_path.is_file()
            } else {
                file_type.is_file()
            };

            if !is_file {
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
    }

    Ok(())
}

fn persist_scan_result(
    connection: &mut Connection,
    scan_result: &ScanFolderResult,
) -> Result<i64, String> {
    let transaction = connection
        .transaction()
        .map_err(|error| format!("Unable to start folder transaction: {error}"))?;

    transaction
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

    let folder_id = transaction
        .query_row(
            "SELECT id FROM folders WHERE path = ?1",
            params![scan_result.folder_path],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("Unable to resolve saved folder: {error}"))?;

    transaction
        .execute(
            "UPDATE videos SET is_missing = 1, updated_at = CURRENT_TIMESTAMP WHERE folder_id = ?1",
            params![folder_id],
        )
        .map_err(|error| format!("Unable to prepare folder rescan: {error}"))?;

    {
        let mut statement = transaction
            .prepare_cached(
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
            )
            .map_err(|error| format!("Unable to prepare video insert: {error}"))?;

        for video in &scan_result.videos {
            statement
                .execute(params![
                    folder_id,
                    video.file_path,
                    video.file_name,
                    video.title,
                    video.extension,
                    video.file_size as i64,
                ])
                .map_err(|error| format!("Unable to save video {}: {error}", video.file_name))?;
        }
    }

    transaction
        .commit()
        .map_err(|error| format!("Unable to commit folder scan: {error}"))?;

    Ok(folder_id)
}

fn collect_pending_thumbnails(
    connection: &Connection,
    folder_id: i64,
) -> Result<Vec<PendingThumbnail>, String> {
    let mut statement = connection
        .prepare_cached("SELECT id, file_path, thumbnail_path FROM videos WHERE folder_id = ?1")
        .map_err(|error| format!("Unable to prepare thumbnail query: {error}"))?;

    let rows = statement
        .query_map(params![folder_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(|error| format!("Unable to read thumbnail state: {error}"))?;

    let mut pending = Vec::new();

    for row in rows {
        let (id, file_path, existing_thumbnail_path) =
            row.map_err(|error| format!("Unable to map thumbnail state: {error}"))?;

        pending.push(PendingThumbnail {
            id,
            file_path,
            existing_thumbnail_path,
        });
    }

    Ok(pending)
}

fn spawn_thumbnail_generation(app: AppHandle, folder_id: i64, pending: Vec<PendingThumbnail>) {
    if pending.is_empty() {
        return;
    }

    let _ = spawn_blocking(move || {
        let total = pending.len();
        let mut updated = 0;
        let mut generated = 0;

        let connection = match db::connect(&app) {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("Unable to open database for thumbnails: {error}");
                return;
            }
        };

        let app_data_dir = match db::app_data_dir(&app) {
            Ok(path) => path,
            Err(error) => {
                eprintln!("Unable to resolve app data for thumbnails: {error}");
                return;
            }
        };

        let thumbnail_dir = match thumbnails::thumbnail_dir(&app_data_dir) {
            Ok(path) => path,
            Err(error) => {
                eprintln!("Unable to prepare thumbnail directory: {error}");
                return;
            }
        };

        let app_settings = settings::load_app_settings(&connection).unwrap_or_default();
        let mpv_path = thumbnail_mpv_path(&app_settings);
        let mut update_statement = match connection.prepare_cached(
            "UPDATE videos SET thumbnail_path = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
        ) {
            Ok(statement) => statement,
            Err(error) => {
                eprintln!("Unable to prepare thumbnail update: {error}");
                return;
            }
        };

        for video in pending {
            updated += 1;

            if video
                .existing_thumbnail_path
                .as_deref()
                .map(|path| Path::new(path).is_file())
                .unwrap_or(false)
            {
                continue;
            }

            let output_path = thumbnail_dir.join(format!("video-{}.jpg", video.id));

            match thumbnails::generate_video_thumbnail(
                &video.file_path,
                &output_path,
                mpv_path.as_deref(),
            ) {
                Ok(Some(thumbnail_path)) => {
                    if update_statement
                        .execute(params![thumbnail_path, video.id])
                        .is_ok()
                    {
                        generated += 1;
                    }
                }
                Ok(None) => {}
                Err(error) => eprintln!("Unable to generate thumbnail for {}: {error}", video.id),
            }

            let done = updated == total;

            if generated > 0 && (generated % 5 == 0 || done) {
                let _ = app.emit(
                    "library-thumbnails-updated",
                    ThumbnailProgress {
                        folder_id,
                        updated,
                        total,
                        generated,
                        done,
                    },
                );
            }
        }
    });
}

fn thumbnail_mpv_path(settings: &settings::AppSettings) -> Option<String> {
    if settings.player_mode == "custom" && !settings.custom_mpv_path.trim().is_empty() {
        return Some(settings.custom_mpv_path.trim().to_string());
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

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after the unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("local-watch-{name}-{nanos}"));
        fs::create_dir_all(&path).expect("temporary directory should be created");
        path
    }

    #[test]
    fn scan_directory_filters_and_walks_without_recursion() {
        let root = create_temp_dir("scan");
        let nested = root.join("Season 1");
        let hidden = root.join(".hidden");

        fs::create_dir_all(&nested).expect("nested directory should be created");
        fs::create_dir_all(&hidden).expect("hidden directory should be created");

        for index in 0..250 {
            fs::write(nested.join(format!("episode-{index:03}.mkv")), "test video")
                .expect("video file should be created");
        }

        fs::write(root.join("cover.jpg"), "image").expect("image file should be created");
        fs::write(hidden.join("secret.mkv"), "hidden").expect("hidden video should be created");

        let result = scan_folder_path(&root.to_string_lossy()).expect("scan should succeed");

        assert_eq!(result.videos.len(), 250);
        assert!(result.videos.iter().all(|video| video.extension == "mkv"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn persist_scan_result_uses_one_transaction_and_reports_pending_thumbnails() {
        let root = create_temp_dir("persist");
        fs::create_dir_all(&root).expect("scan root should exist");

        for index in 0..20 {
            fs::write(root.join(format!("title-{index:02}.mp4")), "test video")
                .expect("video file should be created");
        }

        let scan_result = scan_folder_path(&root.to_string_lossy()).expect("scan should succeed");
        let mut connection = Connection::open_in_memory().expect("in-memory database should open");
        db::run_migrations(&mut connection).expect("migrations should run");

        let folder_id =
            persist_scan_result(&mut connection, &scan_result).expect("scan result should persist");
        let stored_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM videos WHERE folder_id = ?1",
                params![folder_id],
                |row| row.get(0),
            )
            .expect("video count should be readable");
        let pending = collect_pending_thumbnails(&connection, folder_id)
            .expect("pending thumbnails should read");

        assert_eq!(stored_count, 20);
        assert_eq!(pending.len(), 20);

        let _ = fs::remove_dir_all(root);
    }
}
