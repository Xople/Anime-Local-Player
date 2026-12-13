use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::mpv::controller::resolve_mpv_binary;
use crate::process;

pub fn thumbnail_dir(app_data_dir: &Path) -> Result<PathBuf, String> {
    let path = app_data_dir.join("thumbnails");
    fs::create_dir_all(&path)
        .map_err(|error| format!("Unable to create thumbnails directory: {error}"))?;
    Ok(path)
}

pub fn generate_video_thumbnail(
    video_path: &str,
    output_path: &Path,
    mpv_path: Option<&str>,
) -> Result<Option<String>, String> {
    if output_path.is_file() && file_has_content(output_path) {
        return Ok(Some(path_to_string(output_path)));
    }

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Unable to create thumbnail output directory: {error}"))?;
    }

    let _ = fs::remove_file(output_path);

    if generate_with_ffmpeg(video_path, output_path)?
        || generate_with_mpv(video_path, output_path, mpv_path)?
    {
        return Ok(Some(path_to_string(output_path)));
    }

    Ok(None)
}

fn generate_with_ffmpeg(video_path: &str, output_path: &Path) -> Result<bool, String> {
    let mut command = Command::new("ffmpeg");
    process::configure_hidden(&mut command);

    let status = command
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-ss")
        .arg("00:00:08")
        .arg("-i")
        .arg(video_path)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg("scale=480:-1")
        .arg(output_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    match status {
        Ok(status) if status.success() && file_has_content(output_path) => Ok(true),
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Unable to run ffmpeg thumbnail generator: {error}")),
    }
}

fn generate_with_mpv(
    video_path: &str,
    output_path: &Path,
    mpv_path: Option<&str>,
) -> Result<bool, String> {
    let binary = resolve_mpv_binary(mpv_path)?;
    let temp_dir = output_path.with_extension("tmp");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir)
        .map_err(|error| format!("Unable to create temporary thumbnail directory: {error}"))?;

    let mut command = Command::new(&binary);
    process::configure_hidden(&mut command);

    let status = command
        .arg(video_path)
        .arg("--start=8")
        .arg("--frames=1")
        .arg("--no-audio")
        .arg("--vo=image")
        .arg("--vo-image-format=jpg")
        .arg(format!("--vo-image-outdir={}", temp_dir.to_string_lossy()))
        .arg("--really-quiet")
        .arg("--no-terminal")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let success = match status {
        Ok(status) => status.success(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(format!("Unable to run mpv thumbnail generator: {error}"));
        }
    };

    if !success {
        let _ = fs::remove_dir_all(&temp_dir);
        return Ok(false);
    }

    let generated = fs::read_dir(&temp_dir)
        .map_err(|error| format!("Unable to read generated thumbnail directory: {error}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| {
                    matches!(extension.to_lowercase().as_str(), "jpg" | "jpeg" | "png")
                })
                .unwrap_or(false)
        });

    let Some(generated) = generated else {
        let _ = fs::remove_dir_all(&temp_dir);
        return Ok(false);
    };

    fs::rename(&generated, output_path)
        .or_else(|_| fs::copy(&generated, output_path).map(|_| ()))
        .map_err(|error| format!("Unable to save generated thumbnail: {error}"))?;
    let _ = fs::remove_dir_all(&temp_dir);

    Ok(file_has_content(output_path))
}

fn file_has_content(path: &Path) -> bool {
    path.metadata()
        .map(|metadata| metadata.is_file() && metadata.len() > 0)
        .unwrap_or(false)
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
