use std::path::{Path as FilePath, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::Deserialize;
use tempfile::TempDir;
use tokio::process::Command;
use tower_http::services::ServeFile;

use super::Library;
use crate::{db, process};

pub(super) struct Conversion {
    id: i64,
    source: PathBuf,
    encoded: bool,
    directory: TempDir,
}

impl Conversion {
    fn path(&self) -> PathBuf {
        self.directory.path().join("phone.mp4")
    }
}

pub(super) async fn resolve(
    library: &Library,
    id: i64,
    frame: bool,
) -> Result<PathBuf, StatusCode> {
    if !library.ids.contains(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    resolve_file(library.app.clone(), id, frame).await
}

async fn resolve_file(app: tauri::AppHandle, id: i64, frame: bool) -> Result<PathBuf, StatusCode> {
    tokio::task::spawn_blocking(move || {
        let connection = db::connect(&app).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let (file, folder, thumbnail): (String, String, Option<String>) = connection
            .query_row(
                "SELECT v.file_path, f.path, v.thumbnail_path FROM videos v JOIN folders f
             ON f.id = v.folder_id WHERE v.id = ?1 AND v.is_missing = 0 AND f.is_active = 1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;
        let (file, root) = if frame {
            let cache = db::app_data_dir(&app).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            (
                thumbnail.ok_or(StatusCode::NOT_FOUND)?,
                cache.join("thumbnails"),
            )
        } else {
            (file, PathBuf::from(folder))
        };
        let root = root.canonicalize().map_err(|_| StatusCode::NOT_FOUND)?;
        let path = FilePath::new(&file)
            .canonicalize()
            .map_err(|_| StatusCode::NOT_FOUND)?;
        if !path.starts_with(root) || !path.is_file() {
            return Err(StatusCode::NOT_FOUND);
        }
        Ok(path)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

async fn stream(path: &FilePath, request: Request) -> Result<Response, StatusCode> {
    let mut response = ServeFile::new(path)
        .try_call(request)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?
        .map(Body::new);
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("m4v"))
    {
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("video/mp4"),
        );
    }
    Ok(response)
}

pub(super) async fn video(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    request: Request,
) -> Result<Response, StatusCode> {
    stream(&resolve(&library, id, false).await?, request).await
}

fn attachment(path: &FilePath) -> Result<HeaderValue, StatusCode> {
    let name = path
        .file_name()
        .ok_or(StatusCode::NOT_FOUND)?
        .to_string_lossy();
    // Older clients need an ASCII filename. Preserve Unicode via RFC 6266 filename*.
    let fallback: String = name
        .chars()
        .map(|c| match c {
            ' '..='~' if !matches!(c, '"' | '\\' | '/' | '%') => c,
            _ => '_',
        })
        .collect();
    let encoded = utf8_percent_encode(&name, NON_ALPHANUMERIC);
    HeaderValue::from_str(&format!(
        "attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}"
    ))
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub(super) async fn download(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    request: Request,
) -> Result<Response, StatusCode> {
    let source = resolve(&library, id, false).await?;
    let mut response = stream(&source, request).await?;
    if response.status().is_success() {
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_DISPOSITION, attachment(&source)?);
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        );
    }
    Ok(response)
}

pub(super) async fn thumbnail(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    request: Request,
) -> Result<Response, StatusCode> {
    stream(&resolve(&library, id, true).await?, request).await
}

fn ffmpeg(source: &FilePath) -> Command {
    let mut command = std::process::Command::new("ffmpeg");
    process::configure_hidden(&mut command);
    command
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(source)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let mut command = Command::from(command);
    command.kill_on_drop(true);
    command
}

// Return a short, silent clip to the desktop only. Previewing never opens a
// listener, creates a room, changes playback progress, or writes a video file.
#[tauri::command]
pub async fn preview_episode(
    app: tauri::AppHandle,
    video_id: i64,
) -> Result<tauri::ipc::Response, String> {
    static PREVIEWS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let _permit = PREVIEWS
        .try_acquire()
        .map_err(|_| "Another preview is loading. Try again in a moment.")?;
    let source = resolve_file(app, video_id, false)
        .await
        .map_err(|_| "This video is unavailable.")?;
    let mut command = ffmpeg(&source);
    command.args([
        "-map",
        "0:V:0",
        "-an",
        "-sn",
        "-dn",
        "-map_metadata",
        "-1",
        "-t",
        "8",
        "-vf",
        "fps=20,scale=640:360:force_original_aspect_ratio=decrease:force_divisible_by=2",
        "-c:v",
        "libx264",
        "-threads",
        "2",
        "-preset",
        "veryfast",
        "-crf",
        "25",
        "-pix_fmt",
        "yuv420p",
        "-g",
        "40",
        "-movflags",
        "frag_keyframe+empty_moov+default_base_moof",
        "-fs",
        "3000000",
        "-f",
        "mp4",
        "pipe:1",
    ]);
    let clip = tokio::time::timeout(Duration::from_secs(20), command.output())
        .await
        .map_err(|_| "Preview timed out. You can still start a party.")?
        .map_err(|_| "Install FFmpeg to play video previews.")?;
    if !clip.status.success() || clip.stdout.is_empty() {
        return Err("Could not preview this video.".into());
    }
    Ok(tauri::ipc::Response::new(clip.stdout))
}

#[derive(Deserialize)]
pub(super) struct Prepare {
    encode: bool,
}

// Retain a single seekable MP4 per sharing session. Remuxing avoids re-encoding H.264.
pub(super) async fn prepare(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    Json(options): Json<Prepare>,
) -> Result<StatusCode, StatusCode> {
    let source = resolve(&library, id, false).await?;
    let mut cache = library
        .conversion
        .try_lock()
        .map_err(|_| StatusCode::CONFLICT)?;
    if cache.as_ref().is_some_and(|item| {
        item.id == id && item.source == source && (item.encoded || !options.encode)
    }) {
        return Ok(StatusCode::NO_CONTENT);
    }
    let conversion = Conversion {
        id,
        source,
        encoded: options.encode,
        directory: tempfile::Builder::new()
            .prefix("localwatch-phone-")
            .tempdir()
            .map_err(|_| StatusCode::INSUFFICIENT_STORAGE)?,
    };
    let mut command = ffmpeg(&conversion.source);
    command.args([
        "-map", "0:v:0", "-map", "0:a:0?", "-sn", "-c:a", "aac", "-ac", "2",
    ]);
    if options.encode {
        command.args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-vf",
            "scale=-2:trunc(min(720\\,ih)/2)*2",
            "-pix_fmt",
            "yuv420p",
        ]);
    } else {
        command.args(["-c:v", "copy"]);
    }
    let status = command
        .args(["-movflags", "+faststart"])
        .arg(conversion.path())
        .stdout(Stdio::null())
        .status()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !status.success() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    *cache = Some(conversion);
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn converted(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    request: Request,
) -> Result<Response, StatusCode> {
    let source = resolve(&library, id, false).await?;
    let cache = library.conversion.lock().await;
    let item = cache
        .as_ref()
        .filter(|item| item.id == id && item.source == source)
        .ok_or(StatusCode::NOT_FOUND)?;
    stream(&item.path(), request).await
}

// FFprobe preserves the original casing of Matroska tags, including LANGUAGE.
fn preferred_subtitle(streams: &[serde_json::Value]) -> Option<usize> {
    streams
        .iter()
        .enumerate()
        .filter(|(_, stream)| {
            !matches!(
                stream["codec_name"].as_str(),
                Some("hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub")
            )
        })
        .min_by_key(|(_, stream)| {
            let indonesian = stream["tags"].as_object().is_some_and(|tags| {
                tags.iter().any(|(name, value)| {
                    name.eq_ignore_ascii_case("language")
                        && matches!(
                            value
                                .as_str()
                                .unwrap_or_default()
                                .to_ascii_lowercase()
                                .as_str(),
                            "id" | "ind" | "id-id"
                        )
                })
            });
            let disposition = &stream["disposition"];
            (
                disposition["forced"] == 1,
                !indonesian,
                disposition["default"] != 1,
            )
        })
        .map(|(index, _)| index)
}

async fn subtitle_index(source: &FilePath) -> Result<usize, StatusCode> {
    let mut probe = std::process::Command::new("ffprobe");
    process::configure_hidden(&mut probe);
    probe
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-select_streams",
            "s",
            "-show_entries",
            "stream=codec_name:stream_tags=language:stream_disposition=default,forced",
            "-of",
            "json",
            "-i",
        ])
        .arg(source)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let mut probe = Command::from(probe);
    probe.kill_on_drop(true);
    // Keep playback working on PCs with only the ffmpeg executable.
    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(8), probe.output()).await else {
        return Ok(0);
    };
    if !output.status.success() {
        return Ok(0);
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    match metadata["streams"].as_array() {
        Some(streams) => preferred_subtitle(streams).ok_or(StatusCode::NOT_FOUND),
        None => Ok(0),
    }
}

pub(super) async fn subtitles(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
) -> Result<Response, StatusCode> {
    let source = resolve(&library, id, false).await?;
    let mut command = ffmpeg(&source);
    let index = subtitle_index(&source).await?;
    command.args([
        "-map",
        &format!("0:s:{index}"),
        "-f",
        "webvtt",
        "-fs",
        "4194304",
        "pipe:1",
    ]);
    let output = tokio::time::timeout(Duration::from_secs(45), command.output())
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !output.status.success()
        || !output.stdout.starts_with(b"WEBVTT")
        || !output.stdout.windows(5).any(|bytes| bytes == b" --> ")
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok((
        [(header::CONTENT_TYPE, "text/vtt; charset=utf-8")],
        output.stdout,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_use_only_the_filename_and_encode_unicode() {
        let value = attachment(FilePath::new("private/春 01.mkv")).unwrap();
        assert_eq!(
            value,
            "attachment; filename=\"_ 01.mkv\"; filename*=UTF-8''%E6%98%A5%2001%2Emkv"
        );
        let unusual = attachment(FilePath::new("A\"%\r\n.mp4")).unwrap();
        assert!(unusual
            .to_str()
            .unwrap()
            .starts_with("attachment; filename=\"A____.mp4\";"));
    }

    #[test]
    fn picks_full_indonesian_subtitles_by_original_subtitle_index() {
        use serde_json::json;
        let streams = [
            json!({"codec_name":"hdmv_pgs_subtitle","tags":{"language":"ind"}}),
            json!({"codec_name":"subrip","disposition":{"default":1},"tags":{"language":"eng"}}),
            json!({"codec_name":"ass","disposition":{"forced":1},"tags":{"language":"id"}}),
            json!({"codec_name":"ass","tags":{"LANGUAGE":"ind"}}),
        ];
        assert_eq!(preferred_subtitle(&streams), Some(3));
        assert_eq!(preferred_subtitle(&streams[..3]), Some(1));
        assert_eq!(preferred_subtitle(&streams[..1]), None);
        assert_eq!(preferred_subtitle(&[]), None);
    }

    #[tokio::test]
    async fn seeking_returns_only_requested_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("video.mp4");
        std::fs::write(&path, b"0123456789").unwrap();
        let request = Request::builder()
            .header(header::RANGE, "bytes=3-6")
            .body(Body::empty())
            .unwrap();
        let response = stream(&path, request).await.unwrap();
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 3-6/10");
        assert_eq!(
            axum::body::to_bytes(response.into_body(), 10)
                .await
                .unwrap(),
            "3456"
        );
    }
}
