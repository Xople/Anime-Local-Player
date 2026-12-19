//! Inspect public players in a short-lived, unprivileged webview. No page script
//! or browser credentials are passed to the main window or the media relay.
use std::time::Duration;
use tauri::{
    webview::NewWindowResponse, AppHandle, Manager, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const PREFIX: &str = "video-page-";
const NO_MEDIA: &str = "No compatible video found. Try a public player link or a direct media URL.";

fn public_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    let domain = url.domain()?.trim_end_matches('.');
    if raw.len() > 8192
        || url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !domain.contains('.')
        || domain.ends_with(".localhost")
        || domain.ends_with(".local")
    {
        return None;
    }
    Some(url)
}

fn media_url(raw: &str) -> Option<Url> {
    let url = public_url(raw)?;
    let path = url.path().to_ascii_lowercase();
    [".m3u8", ".mp4", ".webm"]
        .iter()
        .any(|ext| path.ends_with(ext))
        .then_some(url)
}

async fn inspect(window: &WebviewWindow, offer: Option<&str>) -> Result<String, &'static str> {
    let script = if let Some(sdp) = offer {
        format!(
            "{}({})",
            include_str!("browser_playback.js"),
            serde_json::to_string(sdp).map_err(|_| NO_MEDIA)?
        )
    } else {
        include_str!("video_page.js").to_owned()
    };
    loop {
        sleep(Duration::from_millis(350)).await;
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        window
            .eval_with_callback(script.clone(), move |value| {
                let _ = tx.try_send(value);
            })
            .map_err(|_| NO_MEDIA)?;
        let raw = rx.recv().await.ok_or(NO_MEDIA)?;
        if let Ok(address) = serde_json::from_str::<String>(&raw) {
            if offer.is_some() {
                if address.len() <= 65536 && address.starts_with("v=0") {
                    return Ok(address);
                }
                return Err(NO_MEDIA);
            }
            if let Some(url) = media_url(&address) {
                return Ok(url.to_string());
            }
        }
    }
}

fn label(id: &str) -> Result<String, &'static str> {
    let id = Uuid::parse_str(id).map_err(|_| "Invalid video session.")?;
    Ok(format!("{PREFIX}{id}"))
}

#[tauri::command]
pub async fn find_page_video(
    app: AppHandle,
    url: String,
    id: String,
    offer: Option<String>,
) -> Result<String, String> {
    let page = public_url(&url).ok_or("Use a public HTTPS video page.")?;
    if let Some(sdp) = &offer {
        if page.host_str() != Some("cdn.acezimg.com")
            || !page.path().to_ascii_lowercase().ends_with(".mp4")
            || sdp.len() > 65536
            || !sdp.starts_with("v=0")
        {
            return Err("Invalid browser playback request.".into());
        }
    }
    let origin = page.origin();
    // WebView2 can terminate the shared browser process when an InPrivate
    // controller uses the main profile. Give each page its own temporary profile.
    let profile = tempfile::Builder::new()
        .prefix("xish-page-")
        .tempdir()
        .map_err(|_| "Could not create a temporary video profile.")?;
    let window = WebviewWindowBuilder::new(&app, label(&id)?, WebviewUrl::External(page))
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .data_directory(profile.path().to_owned())
        // A page may autoplay before its media URL is detected.
        .additional_browser_args("--mute-audio")
        .devtools(false)
        .on_navigation(move |next| next.origin() == origin)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .build()
        .map_err(|_| "Could not open the video page. Check WebView2.")?;
    let (closed, wait_closed) = tokio::sync::oneshot::channel();
    let closed = std::sync::Mutex::new(Some(closed));
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            if let Some(tx) = closed.lock().unwrap().take() {
                let _ = tx.send(());
            }
        }
    });
    tauri::async_runtime::spawn(async move {
        let _ = wait_closed.await;
        sleep(Duration::from_secs(4)).await;
        drop(profile);
    });
    let result = timeout(Duration::from_secs(20), inspect(&window, offer.as_deref()))
        .await
        .unwrap_or(Err(NO_MEDIA));
    if offer.is_none() || result.is_err() {
        let _ = window.destroy();
    }
    result.map_err(String::from)
}

#[tauri::command]
pub async fn cancel_page_video(app: AppHandle, id: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(&label(&id)?) {
        let _ = window.destroy();
    }
    Ok(())
}

pub fn close_all(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = window.destroy();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_results_are_limited_to_https_media() {
        for bad in [
            "file:///tmp/file.mp4",
            "https://127.0.0.1/x.mp4",
            "https://tauri.localhost/x.mp4",
            "https://a:b@cdn.example.org/movie.webm",
            "https://cdn.example.org/video.html?file=a.mp4",
            "https://[::1]/a.m3u8",
            "https://cdn.example.org:9443/master.m3u8",
        ] {
            assert!(media_url(bad).is_none(), "{bad}");
        }
        assert!(media_url("https://cdn.example.org/v/master.m3u8?token=abc").is_some());
        assert!(media_url("https://cdn.example.org/v/movie.MP4").is_some());
    }
}
