//! Provider login and playback remain on the official site in a separate webview.
use tauri::{
    webview::NewWindowResponse, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder,
};

pub const PROVIDER_WINDOW: &str = "netflix";

fn official(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && matches!(url.host_str(), Some("www.netflix.com" | "netflix.com"))
        && url.username().is_empty()
        && url.password().is_none()
}

// Accept a title link, never an arbitrary redirect or a login token from a pasted URL.
fn destination(raw: &str) -> Result<Url, String> {
    let mut home = Url::parse("https://www.netflix.com/").unwrap();
    if raw.trim().is_empty() {
        return Ok(home);
    }
    let invalid = "Enter a Netflix title or watch link, or leave it blank to open Netflix.";
    let parsed = Url::parse(raw.trim()).map_err(|_| invalid)?;
    if !official(&parsed) {
        return Err(invalid.into());
    }
    let path: Vec<_> = parsed.path().trim_matches('/').split('/').collect();
    match path.as_slice() {
        [""] | ["browse"] | ["login"] => home.set_path(parsed.path()),
        [kind @ ("watch" | "title"), id] | [_, kind @ ("watch" | "title"), id]
            if !id.is_empty() && id.len() <= 16 && id.bytes().all(|c| c.is_ascii_digit()) =>
        {
            home.set_path(&format!("/{kind}/{id}"));
        }
        _ => return Err(invalid.into()),
    }
    Ok(home)
}

#[tauri::command]
pub async fn open_netflix(app: AppHandle, link: String) -> Result<(), String> {
    let url = destination(&link)?;
    if let Some(window) = app.get_webview_window(PROVIDER_WINDOW) {
        if !link.trim().is_empty() {
            window
                .navigate(url)
                .map_err(|_| "Could not open this title.")?;
        }
        let _ = window.unminimize();
        return window
            .set_focus()
            .map_err(|_| "Could not focus Netflix.".into());
    }
    let profile = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Profile unavailable.")?
        .join("netflix");
    WebviewWindowBuilder::new(&app, PROVIDER_WINDOW, WebviewUrl::External(url))
        .title("Netflix · www.netflix.com — Xish Play")
        .inner_size(1152., 720.)
        .min_inner_size(720., 480.)
        .data_directory(profile)
        .on_navigation(official)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .devtools(false)
        .build()
        .map_err(|_| "Could not open Netflix in Xish Play. Check your WebView2 installation.")?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Playback {
    episode: String,
    time: f64,
    duration: f64,
    paused: bool,
    rate: f64,
}

impl Playback {
    fn valid(&self) -> bool {
        !self.episode.is_empty()
            && self.episode.len() <= 16
            && self.episode.bytes().all(|c| c.is_ascii_digit())
            && (0.0..=86400.0).contains(&self.duration)
            && self.duration > 0.0
            && (0.0..=self.duration + 1.0).contains(&self.time)
            && (0.25..=4.0).contains(&self.rate)
    }
}

// Only the main application can initiate a sample or a transport update.
// Never give the remote window IPC access or evaluate peer-supplied code.
#[tauri::command]
pub async fn netflix_playback(
    app: AppHandle,
    target: Option<Playback>,
) -> Result<Option<Playback>, String> {
    let window = app
        .get_webview_window(PROVIDER_WINDOW)
        .ok_or("Open Netflix to continue.")?;
    let url = window.url().map_err(|_| "Netflix is unavailable.")?;
    if !official(&url) || !url.path().starts_with("/watch/") {
        return Ok(None);
    }
    if target.as_ref().is_some_and(|state| !state.valid()) {
        return Err("Invalid playback state.".into());
    }
    let script = format!(
        "({})({})",
        include_str!("netflix_playback.js"),
        serde_json::to_string(&target).map_err(|_| "Invalid playback state.")?
    );
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    window
        .eval_with_callback(script, move |value| {
            let _ = tx.try_send(value);
        })
        .map_err(|_| "Cannot reach the Netflix player.")?;
    let raw = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
        .await
        .map_err(|_| "Netflix is not responding.")?
        .ok_or("Netflix window closed.")?;
    Ok(serde_json::from_str::<Playback>(&raw)
        .ok()
        .filter(|state| state.valid()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_bounded_title_playback() {
        let mut value = Playback {
            episode: "123".into(),
            time: 5.,
            duration: 90.,
            paused: false,
            rate: 1.,
        };
        assert!(value.valid());
        value.time = -1.;
        assert!(!value.valid());
        value.time = 4.;
        value.episode = "not-a-title".into();
        assert!(!value.valid());
    }

    #[test]
    fn provider_entry_points_are_canonical() {
        assert_eq!(
            destination("").unwrap().as_str(),
            "https://www.netflix.com/"
        );
        assert_eq!(
            destination("https://www.netflix.com/id-en/title/123?track=x#extra")
                .unwrap()
                .as_str(),
            "https://www.netflix.com/title/123"
        );
        assert_eq!(
            destination("https://netflix.com/watch/123").unwrap().path(),
            "/watch/123"
        );
        for url in [
            "file:///test",
            "https://example.com/",
            "http://www.netflix.com/",
            "https://netflix.com.example.org/",
            "https://netflix.com:123/watch/12",
            "https://user@www.netflix.com/",
            "https://netflix.com/redirect",
            "https://netflix.com/watch/abc",
        ] {
            assert!(destination(url).is_err(), "{url}");
        }
    }
}
