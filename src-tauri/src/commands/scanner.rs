use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter};

use crate::commands::settings;
use crate::db;
use crate::filler::{self, FillerVideoInput};
use crate::thumbnails;

pub const SUPPORTED_VIDEO_EXTENSIONS: &[&str] =
    &["mp4", "mkv", "avi", "mov", "webm", "m4v", "flv", "wmv"];

static THUMBNAIL_WORKER: Mutex<()> = Mutex::new(());

enum ScanTarget {
    Import,
    Rescan {
        folder_id: i64,
        previous_path: String,
    },
    Relink {
        folder_id: i64,
        previous_path: String,
    },
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedVideoFile {
    pub file_path: String,
    pub file_name: String,
    pub title: String,
    pub extension: String,
    pub file_size: u64,
    pub episode_number: Option<i64>,
    pub is_filler: bool,
    pub filler_type: Option<String>,
    #[serde(skip)]
    pub filler_matched: bool,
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
    pub category: String,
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
    pub episode_number: Option<i64>,
    pub is_filler: bool,
    pub filler_type: Option<String>,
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

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportProgress {
    phase: String,
    percent: Option<f64>,
    message: String,
    folder_name: Option<String>,
    video_count: Option<usize>,
    processed: Option<usize>,
    total: Option<usize>,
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
    spawn_blocking(move || scan_folder_path(&folder_path, None))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn import_folder(
    app: AppHandle,
    folder_path: String,
    category: Option<String>,
) -> Result<ImportFolderResult, String> {
    spawn_blocking(move || {
        let scan_result = scan_folder_path(&folder_path, Some(&app))?;
        finalize_folder_import(app, scan_result, ScanTarget::Import, category)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn rescan_folder(
    app: AppHandle,
    folder_id: i64,
    category: Option<String>,
) -> Result<ImportFolderResult, String> {
    spawn_blocking(move || {
        let previous_path = load_folder_path(&db::connect(&app)?, folder_id)?;
        let scan_result = scan_folder_path(&previous_path, Some(&app))?;
        finalize_folder_import(
            app,
            scan_result,
            ScanTarget::Rescan {
                folder_id,
                previous_path,
            },
            category,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn relink_folder(
    app: AppHandle,
    folder_id: i64,
    folder_path: String,
) -> Result<ImportFolderResult, String> {
    spawn_blocking(move || {
        let previous_path = load_folder_path(&db::connect(&app)?, folder_id)?;
        let scan_result = scan_folder_path(&folder_path, Some(&app))?;
        finalize_folder_import(
            app,
            scan_result,
            ScanTarget::Relink {
                folder_id,
                previous_path,
            },
            None,
        )
    })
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

pub(super) fn load_folder_path(connection: &Connection, folder_id: i64) -> Result<String, String> {
    connection
        .query_row(
            "SELECT path FROM folders WHERE id = ?1",
            [folder_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("Unable to load folder: {error}"))?
        .ok_or_else(|| "Folder was removed from the library.".to_string())
}

fn spawn_filler_lookup(app: AppHandle, folder_id: i64, scan: ScanFolderResult) {
    tauri::async_runtime::spawn(async move {
        let inputs: Vec<_> = scan
            .videos
            .iter()
            .map(|video| FillerVideoInput {
                file_path: video.file_path.clone(),
                file_name: video.file_name.clone(),
                title: video.title.clone(),
            })
            .collect();
        let matches =
            filler::resolve_filler_flags(&scan.folder_path, &scan.folder_name, &inputs).await;
        match spawn_blocking(move || apply_filler_matches(&app, folder_id, &scan, &matches)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => eprintln!("Unable to update filler labels: {error}"),
            Err(error) => eprintln!("Filler label task failed: {error}"),
        }
    });
}

fn apply_filler_matches(
    app: &AppHandle,
    folder_id: i64,
    scan: &ScanFolderResult,
    matches: &HashMap<String, filler::FillerMatch>,
) -> Result<(), String> {
    if !matches.values().any(|matched| matched.matched_show) {
        return Ok(());
    }
    let mut connection = db::connect(app)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    if !settings::load_app_settings(&transaction)?.online_filler {
        return Ok(());
    }
    let mut changed = 0;
    {
        let mut update = transaction
            .prepare_cached(
                "UPDATE videos SET is_filler = ?1, filler_type = ?2
             WHERE folder_id = ?3 AND file_path = ?4 AND file_size = ?5 AND is_missing = 0
               AND (is_filler != ?1 OR filler_type IS NOT ?2)",
            )
            .map_err(|error| error.to_string())?;
        for video in &scan.videos {
            if let Some(matched) = matches
                .get(&video.file_path)
                .filter(|item| item.matched_show)
            {
                changed += update
                    .execute(params![
                        i64::from(matched.is_filler),
                        matched.filler_type,
                        folder_id,
                        video.file_path,
                        video.file_size,
                    ])
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    transaction.commit().map_err(|error| error.to_string())?;
    if changed > 0 {
        let _ = app.emit("library-filler-updated", folder_id);
    }
    Ok(())
}

fn finalize_folder_import(
    app: AppHandle,
    scan_result: ScanFolderResult,
    target: ScanTarget,
    category: Option<String>,
) -> Result<ImportFolderResult, String> {
    emit_import_progress(
        Some(&app),
        ImportProgress {
            phase: "database".to_string(),
            percent: Some(20.0),
            message: format!("Saving {} titles...", scan_result.videos.len()),
            folder_name: Some(scan_result.folder_name.clone()),
            video_count: Some(scan_result.videos.len()),
            processed: Some(0),
            total: Some(scan_result.videos.len()),
            done: false,
        },
    );
    let mut connection = db::connect(&app)?;
    let folder_id = persist_scan_result(
        &mut connection,
        &scan_result,
        Some(&app),
        target,
        category.as_deref(),
    )?;
    let result = ImportFolderResult {
        folder_id,
        folder_path: scan_result.folder_path.clone(),
        folder_name: scan_result.folder_name.clone(),
        video_count: scan_result.videos.len(),
    };
    spawn_thumbnail_generation(app.clone(), folder_id);
    if result.video_count > 0
        && settings::load_app_settings(&connection)
            .unwrap_or_default()
            .online_filler
    {
        spawn_filler_lookup(app, folder_id, scan_result);
    }
    Ok(result)
}

fn get_folders_blocking(app: &AppHandle) -> Result<Vec<LibraryFolder>, String> {
    let connection = db::connect(app)?;
    let mut statement = connection
        .prepare_cached(
            "
            SELECT id, path, name, is_active, last_scanned_at, created_at, updated_at, category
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
                category: row.get(7)?,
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
              videos.episode_number,
              COALESCE(videos.is_filler, 0),
              videos.filler_type,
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
            let is_filler = row.get::<_, i64>(9)? == 1;
            let is_missing = row.get::<_, i64>(11)? == 1;
            let watched_percent = row.get::<_, f64>(14)?;
            let is_finished = row.get::<_, i64>(15)? == 1;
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
                episode_number: row.get(8)?,
                is_filler,
                filler_type: row.get(10)?,
                is_missing,
                last_position: row.get(12)?,
                duration: row.get(13)?,
                watched_percent,
                is_finished,
                last_watched_at: row.get(16)?,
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

fn scan_folder_path(
    folder_path: &str,
    app: Option<&AppHandle>,
) -> Result<ScanFolderResult, String> {
    let root = fs::canonicalize(folder_path).map_err(|error| {
        format!("Folder tidak bisa dibaca atau tidak ditemukan ({folder_path}): {error}")
    })?;

    if !root.is_dir() {
        return Err("Path yang dipilih bukan folder.".to_string());
    }

    let folder_name = folder_name(&root);

    emit_import_progress(
        app,
        ImportProgress {
            phase: "scanning".to_string(),
            percent: None,
            message: format!("Scanning {}...", folder_name),
            folder_name: Some(folder_name.clone()),
            video_count: None,
            processed: Some(0),
            total: None,
            done: false,
        },
    );

    let mut videos = Vec::new();
    scan_directory(&root, &mut videos, app, &folder_name)?;
    videos.sort_by_cached_key(|video| video.file_path.to_lowercase());

    Ok(ScanFolderResult {
        folder_path: path_to_string(&root),
        folder_name,
        videos,
    })
}

fn scan_directory(
    root: &Path,
    videos: &mut Vec<ScannedVideoFile>,
    app: Option<&AppHandle>,
    folder_name: &str,
) -> Result<(), String> {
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
                episode_number: filler::extract_episode_number(&file_name),
                file_name,
                title: cleanup_title(&entry_path),
                extension,
                file_size: metadata.len(),
                is_filler: false,
                filler_type: None,
                filler_matched: false,
            });

            if videos.len() % 500 == 0 {
                emit_import_progress(
                    app,
                    ImportProgress {
                        phase: "scanning".to_string(),
                        percent: None,
                        message: format!(
                            "Scanning {}... {} files found",
                            folder_name,
                            videos.len()
                        ),
                        folder_name: Some(folder_name.to_string()),
                        video_count: Some(videos.len()),
                        processed: Some(videos.len()),
                        total: None,
                        done: false,
                    },
                );
            }
        }
    }

    Ok(())
}

fn persist_scan_result(
    connection: &mut Connection,
    scan_result: &ScanFolderResult,
    app: Option<&AppHandle>,
    target: ScanTarget,
    category: Option<&str>,
) -> Result<i64, String> {
    let category = category.map(str::trim);
    if category.is_some_and(|name| name.chars().count() > 40 || name.chars().any(char::is_control))
    {
        return Err("Use a category of up to 40 characters.".into());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Unable to start folder transaction: {error}"))?;
    let relinking = matches!(&target, ScanTarget::Relink { .. });

    let folder_id = match target {
        ScanTarget::Import => transaction
            .query_row(
                "INSERT INTO folders (path, name, last_scanned_at, updated_at)
             VALUES (?1, ?2, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
             ON CONFLICT(path) DO UPDATE SET
               name = excluded.name, is_active = 1,
               last_scanned_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
             RETURNING id",
                params![scan_result.folder_path, scan_result.folder_name],
                |row| row.get(0),
            )
            .map_err(|error| format!("Unable to save folder: {error}"))?,
        ScanTarget::Rescan {
            folder_id,
            previous_path,
        }
        | ScanTarget::Relink {
            folder_id,
            previous_path,
        } => {
            if load_folder_path(&transaction, folder_id)? != previous_path {
                return Err("Folder location changed during the scan. Try again.".to_string());
            }
            if scan_result.folder_path != previous_path {
                if !relinking {
                    return Err(
                        "Folder location changed. Use Relink Folder to connect it again."
                            .to_string(),
                    );
                }
                remap_video_paths(&transaction, folder_id, &previous_path, scan_result)?;
            }
            transaction
                .execute(
                    "UPDATE folders SET path = ?1, name = ?2, is_active = 1,
                 last_scanned_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?3",
                    params![scan_result.folder_path, scan_result.folder_name, folder_id],
                )
                .map_err(|error| format!("Unable to update folder location: {error}"))?;
            folder_id
        }
    };

    // Omit to preserve the label on relink or reimport. An empty string clears it.
    if let Some(name) = category {
        transaction
            .execute(
                "UPDATE folders SET category = ?1 WHERE id = ?2",
                params![name, folder_id],
            )
            .map_err(|e| format!("Unable to save category: {e}"))?;
    }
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
                  episode_number,
                  is_filler,
                  filler_type,
                  is_missing,
                  updated_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, CURRENT_TIMESTAMP)
                ON CONFLICT(file_path) DO UPDATE SET
                  folder_id = excluded.folder_id,
                  file_name = excluded.file_name,
                  title = excluded.title,
                  extension = excluded.extension,
                  file_size = excluded.file_size,
                  episode_number = COALESCE(excluded.episode_number, videos.episode_number),
                  is_filler = CASE WHEN ?10 = 1 THEN excluded.is_filler ELSE videos.is_filler END,
                  filler_type = CASE WHEN ?10 = 1 THEN excluded.filler_type ELSE videos.filler_type END,
                  is_missing = 0,
                  updated_at = CURRENT_TIMESTAMP
                WHERE ?11 = 0 OR videos.folder_id = excluded.folder_id
                ",
            )
            .map_err(|error| format!("Unable to prepare video insert: {error}"))?;

        let total = scan_result.videos.len();

        for (index, video) in scan_result.videos.iter().enumerate() {
            let changed = statement
                .execute(params![
                    folder_id,
                    video.file_path,
                    video.file_name,
                    video.title,
                    video.extension,
                    video.file_size as i64,
                    video.episode_number,
                    if video.is_filler { 1_i64 } else { 0_i64 },
                    video.filler_type,
                    i64::from(video.filler_matched),
                    i64::from(relinking),
                ])
                .map_err(|error| format!("Unable to save video {}: {error}", video.file_name))?;
            if changed == 0 {
                return Err("The new location overlaps an imported folder.".to_string());
            }

            let processed = index + 1;

            if processed % 500 == 0 || processed == total {
                emit_import_progress(
                    app,
                    ImportProgress {
                        phase: "database".to_string(),
                        percent: Some(progress_between(20.0, 100.0, processed, total)),
                        message: format!("Saving titles... {} of {}", processed, total),
                        folder_name: Some(scan_result.folder_name.clone()),
                        video_count: Some(total),
                        processed: Some(processed),
                        total: Some(total),
                        done: false,
                    },
                );
            }
        }
    }

    transaction
        .commit()
        .map_err(|error| format!("Unable to commit folder scan: {error}"))?;

    Ok(folder_id)
}

fn remap_video_paths(
    transaction: &Transaction<'_>,
    folder_id: i64,
    previous_path: &str,
    scan: &ScanFolderResult,
) -> Result<(), String> {
    if transaction
        .query_row(
            "SELECT 1 FROM folders WHERE path = ?1 AND id != ?2",
            params![scan.folder_path, folder_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err(
            "This location is already imported. Choose the relocated source folder.".to_string(),
        );
    }

    let mut read = transaction
        .prepare("SELECT id, file_path, file_size FROM videos WHERE folder_id = ?1")
        .map_err(|error| error.to_string())?;
    let previous = read
        .query_map([folder_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let scanned_sizes: HashMap<_, _> = scan
        .videos
        .iter()
        .map(|video| (video.file_path.as_str(), video.file_size))
        .collect();
    let mut matched_file = false;
    let mut remapped = Vec::with_capacity(previous.len());
    for (id, file_path, file_size) in previous {
        let relative = Path::new(&file_path)
            .strip_prefix(previous_path)
            .map_err(|_| format!("Cannot locate {file_path} relative to its previous folder."))?;
        let new_path = path_to_string(&Path::new(&scan.folder_path).join(relative));
        matched_file |=
            scanned_sizes.get(new_path.as_str()) == u64::try_from(file_size).ok().as_ref();
        remapped.push((id, new_path));
    }
    if !remapped.is_empty() && !matched_file {
        return Err("No existing video matched at this location. Select the folder with the same files and subfolders.".to_string());
    }

    let mut update = transaction
        .prepare("UPDATE videos SET file_path = ?1 WHERE id = ?2")
        .map_err(|error| error.to_string())?;
    for (id, new_path) in remapped {
        update.execute(params![new_path, id]).map_err(|error| {
            format!("Unable to reconnect {new_path}. Check for an overlapping source. {error}")
        })?;
    }
    Ok(())
}

fn collect_pending_thumbnails(
    connection: &Connection,
    folder_id: i64,
) -> Result<Vec<PendingThumbnail>, String> {
    let mut statement = connection
        .prepare_cached("SELECT id, file_path, thumbnail_path FROM videos WHERE folder_id = ?1 AND is_missing = 0")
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

fn spawn_thumbnail_generation(app: AppHandle, folder_id: i64) {
    let _ = spawn_blocking(move || {
        let Ok(_worker) = THUMBNAIL_WORKER.lock() else {
            return;
        };
        let connection = match db::connect(&app) {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("Unable to open database for thumbnails: {error}");
                return;
            }
        };
        let pending = match collect_pending_thumbnails(&connection, folder_id) {
            Ok(pending) => pending,
            Err(error) => {
                eprintln!("Unable to find pending thumbnails: {error}");
                return;
            }
        };
        let total = pending.len();
        let mut generated = 0;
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
            "UPDATE videos SET thumbnail_path = ?1 WHERE id = ?2 AND file_path = ?3 AND is_missing = 0",
        ) {
            Ok(statement) => statement,
            Err(error) => {
                eprintln!("Unable to prepare thumbnail update: {error}");
                return;
            }
        };

        for (index, video) in pending.into_iter().enumerate() {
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
                    match update_statement.execute(params![
                        thumbnail_path,
                        video.id,
                        video.file_path
                    ]) {
                        Ok(1) => {
                            generated += 1;
                            if generated % 8 == 0 {
                                let _ = app.emit(
                                    "library-thumbnails-updated",
                                    ThumbnailProgress {
                                        folder_id,
                                        updated: index + 1,
                                        total,
                                        generated,
                                        done: false,
                                    },
                                );
                            }
                        }
                        Ok(_) => {}
                        Err(error) => {
                            eprintln!("Unable to save thumbnail for {}: {error}", video.id)
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => eprintln!("Unable to generate thumbnail for {}: {error}", video.id),
            }
        }

        if generated > 0 {
            let _ = app.emit(
                "library-thumbnails-updated",
                ThumbnailProgress {
                    folder_id,
                    updated: total,
                    total,
                    generated,
                    done: true,
                },
            );
        }
    });
}

fn emit_import_progress(app: Option<&AppHandle>, progress: ImportProgress) {
    if let Some(app) = app {
        let _ = app.emit("library-import-progress", progress);
    }
}

fn progress_between(start: f64, end: f64, processed: usize, total: usize) -> f64 {
    if total == 0 {
        return end;
    }

    start + ((end - start) * (processed as f64 / total as f64))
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

        let result = scan_folder_path(&root.to_string_lossy(), None).expect("scan should succeed");

        assert_eq!(result.videos.len(), 250);
        assert!(result.videos.iter().all(|video| video.extension == "mkv"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn category_follows_the_folder_across_scans() {
        let root = tempfile::tempdir().unwrap();
        let scan = scan_folder_path(&root.path().to_string_lossy(), None).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        crate::db::run_migrations(&db).unwrap();
        let folder_id =
            persist_scan_result(&mut db, &scan, None, ScanTarget::Import, Some(" Anime ")).unwrap();
        let target = || ScanTarget::Rescan {
            folder_id,
            previous_path: scan.folder_path.clone(),
        };
        let read = |db: &Connection| {
            db.query_row(
                "SELECT category FROM folders WHERE id=?1",
                [folder_id],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
        };
        assert_eq!(read(&db), "Anime");
        persist_scan_result(&mut db, &scan, None, target(), Some("Concerts")).unwrap();
        persist_scan_result(&mut db, &scan, None, ScanTarget::Import, None).unwrap();
        assert!(
            persist_scan_result(&mut db, &scan, None, target(), Some(&"x".repeat(41))).is_err()
        );
        assert_eq!(read(&db), "Concerts");
        persist_scan_result(&mut db, &scan, None, target(), Some("")).unwrap();
        assert_eq!(read(&db), "");
    }

    #[test]
    fn persist_scan_result_uses_one_transaction_and_reports_pending_thumbnails() {
        let root = create_temp_dir("persist");
        fs::create_dir_all(&root).expect("scan root should exist");

        for index in 0..20 {
            fs::write(root.join(format!("title-{index:02}.mp4")), "test video")
                .expect("video file should be created");
        }

        let scan_result =
            scan_folder_path(&root.to_string_lossy(), None).expect("scan should succeed");
        let mut connection = Connection::open_in_memory().expect("in-memory database should open");
        db::run_migrations(&mut connection).expect("migrations should run");

        let folder_id = persist_scan_result(
            &mut connection,
            &scan_result,
            None,
            ScanTarget::Import,
            None,
        )
        .expect("scan result should persist");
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

    #[test]
    fn persist_scan_result_saves_and_preserves_filler_flags_when_offline() {
        let root = create_temp_dir("filler-persist");
        fs::create_dir_all(&root).expect("scan root should exist");
        fs::write(root.join("Detective Conan - 006.mkv"), "test video")
            .expect("video file should be created");

        let mut scan_result =
            scan_folder_path(&root.to_string_lossy(), None).expect("scan should succeed");
        scan_result.videos[0].episode_number = Some(6);
        scan_result.videos[0].is_filler = true;
        scan_result.videos[0].filler_type = Some("filler".to_string());
        scan_result.videos[0].filler_matched = true;

        let mut connection = Connection::open_in_memory().expect("in-memory database should open");
        db::run_migrations(&mut connection).expect("migrations should run");

        persist_scan_result(
            &mut connection,
            &scan_result,
            None,
            ScanTarget::Import,
            None,
        )
        .expect("initial scan should persist");

        // Simulate offline rescan where filler_matched is false
        scan_result.videos[0].is_filler = false;
        scan_result.videos[0].filler_type = None;
        scan_result.videos[0].filler_matched = false;

        persist_scan_result(
            &mut connection,
            &scan_result,
            None,
            ScanTarget::Import,
            None,
        )
        .expect("offline rescan should persist");

        let (ep_num, is_filler, filler_type): (Option<i64>, i64, Option<String>) = connection
            .query_row(
                "SELECT episode_number, is_filler, filler_type FROM videos LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("filler columns should be readable");

        assert_eq!(ep_num, Some(6));
        assert_eq!(is_filler, 1);
        assert_eq!(filler_type.as_deref(), Some("filler"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn relink_keeps_video_ids_and_progress_and_rejects_unrelated_folders() {
        let root = create_temp_dir("relink");
        let previous = root.join("original");
        let moved = root.join("moved");
        let unrelated = root.join("unrelated");
        fs::create_dir_all(previous.join("Season 1")).unwrap();
        fs::create_dir_all(&unrelated).unwrap();
        fs::write(previous.join("Season 1/01.mkv"), "same file").unwrap();
        fs::write(previous.join("Season 1/02.mkv"), "temporarily missing").unwrap();
        fs::write(unrelated.join("Season 1 - 01.mkv"), "another file").unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        db::run_migrations(&db).unwrap();
        let initial = scan_folder_path(&path_to_string(&previous), None).unwrap();
        let folder_id =
            persist_scan_result(&mut db, &initial, None, ScanTarget::Import, Some("Movies"))
                .unwrap();
        let video_id: i64 = db
            .query_row(
                "SELECT id FROM videos WHERE episode_number = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        db.execute(
            "INSERT INTO watch_progress (video_id, last_position) VALUES (?1, 300)",
            [video_id],
        )
        .unwrap();

        let wrong = scan_folder_path(&path_to_string(&unrelated), None).unwrap();
        let target = || ScanTarget::Relink {
            folder_id,
            previous_path: initial.folder_path.clone(),
        };
        assert!(persist_scan_result(&mut db, &wrong, None, target(), None).is_err());
        assert_eq!(
            load_folder_path(&db, folder_id).unwrap(),
            initial.folder_path
        );

        fs::rename(&previous, &moved).unwrap();
        fs::remove_file(moved.join("Season 1/02.mkv")).unwrap();
        let scan = scan_folder_path(&path_to_string(&moved), None).unwrap();
        assert_eq!(
            persist_scan_result(&mut db, &scan, None, target(), None).unwrap(),
            folder_id
        );
        assert_eq!(
            db.query_row(
                "SELECT category FROM folders WHERE id=?1",
                [folder_id],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "Movies"
        );
        let (file_path, position): (String, f64) = db.query_row(
            "SELECT file_path, last_position FROM videos JOIN watch_progress ON videos.id = video_id WHERE videos.id = ?1",
            [video_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).unwrap();
        assert_eq!(file_path, scan.videos[0].file_path);
        assert_eq!(position, 300.0);
        let missing: i64 = db
            .query_row(
                "SELECT is_missing FROM videos WHERE episode_number = 2",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(missing, 1);
        let _ = fs::remove_dir_all(root);
    }
}
