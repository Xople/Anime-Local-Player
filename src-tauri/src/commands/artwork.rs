use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path};
use std::sync::Mutex;

use tauri::async_runtime::spawn_blocking;
use tauri::AppHandle;

use crate::{db, thumbnails};

use super::scanner::load_folder_path;

const MAX_POSTER_SIZE: u64 = 16 * 1024 * 1024;
static POSTER_CACHE: Mutex<()> = Mutex::new(());

#[tauri::command]
pub async fn get_series_poster(
    app: AppHandle,
    folder_id: i64,
    directory: String,
) -> Result<Option<String>, String> {
    spawn_blocking(move || {
        let root = load_folder_path(&db::connect(&app)?, folder_id)?;
        let cache = thumbnails::thumbnail_dir(&db::app_data_dir(&app)?)?.join("posters");
        cache_poster(Path::new(&root), Path::new(&directory), &cache)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn cache_poster(root: &Path, relative: &Path, cache: &Path) -> Result<Option<String>, String> {
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("Poster location must be inside the imported folder.".to_string());
    }
    let Ok(root) = root.canonicalize() else {
        return Ok(None);
    };
    let Ok(directory) = root.join(relative).canonicalize() else {
        return Ok(None);
    };
    if !directory.starts_with(&root) {
        return Ok(None);
    }
    for (filename, extension) in [
        ("poster.jpg", "jpg"),
        ("poster.jpeg", "jpeg"),
        ("poster.png", "png"),
        ("poster.webp", "webp"),
    ] {
        let source = directory.join(filename);
        let Ok(metadata) = source.symlink_metadata() else {
            continue;
        };
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_POSTER_SIZE {
            continue;
        }
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        metadata.len().hash(&mut hash);
        metadata.modified().ok().hash(&mut hash);
        let destination = cache.join(format!("{:016x}.{extension}", hash.finish()));
        let _cache = POSTER_CACHE.lock().map_err(|error| error.to_string())?;
        if !destination.is_file() {
            fs::create_dir_all(cache).map_err(|error| error.to_string())?;
            let temporary = destination.with_extension("tmp");
            let copied =
                fs::copy(&source, &temporary).and_then(|_| fs::rename(&temporary, &destination));
            if let Err(error) = copied {
                let _ = fs::remove_file(temporary);
                return Err(format!("Unable to cache poster: {error}"));
            }
        }
        return Ok(Some(destination.to_string_lossy().into_owned()));
    }
    Ok(None)
}
