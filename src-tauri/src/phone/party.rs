//! The public tunnel only handles WebRTC negotiation. Files and host controls
//! live on a different loopback listener with an independent random capability.
use super::{mark, media, serve, Library};
use crate::{db, process};
use axum::{
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, Response},
    routing::{get, post},
    Json, Router,
};
use qrcode::{render::svg, QrCode};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, process::Stdio, sync::Arc, time::Duration};
use tauri::AppHandle;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpListener,
    process::{Child, Command},
    sync::{oneshot, Mutex},
    time::timeout,
};
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Default)]
pub struct Party(Mutex<Option<Session>>);

struct Session {
    stop: oneshot::Sender<()>,
    worker: tokio::task::JoinHandle<()>,
}

#[derive(Serialize)]
pub struct Invitation {
    url: String,
    svg: String,
    local: String,
}

#[derive(Deserialize, Serialize)]
struct Offer {
    sdp: String,
    name: String,
}

struct Pending {
    offer: Option<Offer>,
    reply: oneshot::Sender<String>,
}

type Queue = Arc<Mutex<HashMap<String, Pending>>>;

async fn join(State(queue): State<Queue>, Json(offer): Json<Offer>) -> Result<String, StatusCode> {
    if !offer.sdp.starts_with("v=0") || offer.name.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let id = Uuid::new_v4().simple().to_string();
    let (reply, rx) = oneshot::channel();
    {
        let mut pending = queue.lock().await;
        pending.retain(|_, p| !p.reply.is_closed());
        if pending.len() >= 8 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        pending.insert(
            id.clone(),
            Pending {
                offer: Some(offer),
                reply,
            },
        );
    }
    let result = timeout(Duration::from_secs(30), rx).await;
    queue.lock().await.remove(&id);
    match result {
        Ok(Ok(sdp)) if !sdp.is_empty() => Ok(sdp),
        Ok(_) => Err(StatusCode::CONFLICT),
        Err(_) => Err(StatusCode::GATEWAY_TIMEOUT),
    }
}

async fn next(State(queue): State<Queue>) -> Json<Option<(String, Offer)>> {
    let mut pending = queue.lock().await;
    pending.retain(|_, p| !p.reply.is_closed());
    Json(
        pending
            .iter_mut()
            .find_map(|(id, p)| p.offer.take().map(|o| (id.clone(), o))),
    )
}

async fn answer(State(queue): State<Queue>, Path(id): Path<String>, sdp: String) -> StatusCode {
    match queue.lock().await.remove(&id) {
        Some(p) if !p.reply.is_closed() => {
            let _ = p.reply.send(sdp);
            StatusCode::NO_CONTENT
        }
        _ => StatusCode::GONE,
    }
}

async fn headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'self'; media-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'none'"));
    res
}

fn guest_router(token: &str, queue: Queue) -> Router {
    let guest = Router::new()
        .route("/join", get(async || Html(include_str!("party.html"))))
        .route("/mark.png", get(mark))
        .route(
            "/party.js",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("party.js"),
                )
            }),
        )
        .route(
            "/party.css",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("party.css"),
                )
            }),
        )
        .route("/offer", post(join))
        .layer(DefaultBodyLimit::max(65536))
        .with_state(queue);
    Router::new()
        .nest(&format!("/{token}"), guest)
        .layer(middleware::from_fn(headers))
}

fn host_router(token: &str, library: Arc<Library>, queue: Queue, origin: HeaderValue) -> Router {
    let host = Router::new()
        .route("/video/{id}", get(media::video))
        .route("/converted/{id}", get(media::converted))
        .route("/prepare/{id}", post(media::prepare))
        .route("/subtitles/{id}", get(media::subtitles))
        .with_state(library)
        .route("/next", get(next))
        .route("/answer/{id}", post(answer))
        .layer(DefaultBodyLimit::max(65536))
        .with_state(queue);
    Router::new()
        .nest(&format!("/{token}"), host)
        .layer(middleware::from_fn(headers))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::GET, Method::POST, Method::HEAD])
                .allow_headers(Any),
        )
}

#[cfg(all(windows, target_arch = "x86_64"))]
async fn connector(app: &AppHandle) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    const SHA256: &str = "d0e5ea55d46d0d28e5b55029f5a960b08751594634eb75e43652aeeb0082bcba";
    const URL: &str = "https://github.com/cloudflare/cloudflared/releases/download/2026.12.0/cloudflared-windows-amd64.exe";
    let dir = db::app_data_dir(app)?.join("tools");
    let exe = dir.join("cloudflared-2026.12.0.exe");
    let valid = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes)) == SHA256;
    if std::fs::read(&exe).is_ok_and(|bytes| valid(&bytes)) {
        return Ok(exe);
    }
    let download = async { reqwest::get(URL).await?.error_for_status()?.bytes().await };
    let bytes = timeout(Duration::from_secs(150), download)
        .await
        .map_err(|_| "Cloudflare download timed out. Please try again.")?
        .map_err(|_| {
            "Could not download cloudflared from GitHub. Check your internet connection."
        })?;
    if !valid(&bytes) {
        return Err("Cloudflare connector verification failed.".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    file.persist(&exe).map_err(|e| e.to_string())?;
    Ok(exe)
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
async fn connector(_: &AppHandle) -> Result<PathBuf, String> {
    Ok("cloudflared".into())
}

async fn tunnel(app: &AppHandle, port: u16) -> Result<(Child, String), String> {
    let mut command = std::process::Command::new(connector(app).await?);
    process::configure_hidden(&mut command);
    command
        .args([
            "tunnel",
            "--no-autoupdate",
            "--url",
            &format!("http://127.0.0.1:{port}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = Command::from(command)
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Could not start cloudflared. {e}"))?;
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    let pattern = regex::Regex::new(r"https://[a-z0-9-]+\.trycloudflare\.com\b").unwrap();
    let wait = async {
        let mut address = None;
        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("status 429") {
                return Err("Cloudflare is limiting new tunnels (429). Try again later or use a local network.");
            }
            if address.is_none() {
                address = pattern.find(&line).map(|found| found.as_str().to_owned());
            }
            // cloudflared prints the URL before it has connected to the edge.
            if line.contains("Registered tunnel connection") {
                if let Some(url) = address.take() {
                    return Ok(url);
                }
            }
        }
        Err("Could not open a Quick Tunnel. Check your connection or cloudflared configuration.")
    };
    let url = timeout(Duration::from_secs(60), wait)
        .await
        .map_err(|_| "Cloudflare took too long to open a tunnel.")??;
    tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
    Ok((child, url))
}

async fn room(
    app: AppHandle,
    video_id: i64,
    network: Option<super::Network>,
    ready: oneshot::Sender<Result<Invitation, String>>,
    mut stop: oneshot::Receiver<()>,
) {
    let start = async {
        let library = Arc::new(Library {
            app: app.clone(),
            shows: vec![],
            ids: [video_id].into(),
            conversion: Mutex::new(None),
        });
        media::resolve(&library, video_id, false)
            .await
            .map_err(|_| "This file is unavailable.")?;
        let host = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| e.to_string())?;
        let ip = network
            .as_ref()
            .map(|net| net.ip)
            .unwrap_or(std::net::Ipv4Addr::LOCALHOST);
        let guest = TcpListener::bind((ip, 0))
            .await
            .map_err(|e| e.to_string())?;
        let guest_port = guest.local_addr().map_err(|e| e.to_string())?.port();
        let host_port = host.local_addr().map_err(|e| e.to_string())?.port();
        let guest_key = Uuid::new_v4().simple().to_string();
        let host_key = Uuid::new_v4().simple().to_string();
        let (child, base) = if network.is_some() {
            (None, format!("http://{ip}:{guest_port}"))
        } else {
            let (child, base) = tunnel(&app, guest_port).await?;
            (Some(child), base)
        };
        let url = format!("{base}/{guest_key}/join");
        let svg = QrCode::new(url.as_bytes())
            .map_err(|e| e.to_string())?
            .render::<svg::Color>()
            .min_dimensions(320, 320)
            .build();
        let local = format!("http://127.0.0.1:{host_port}/{host_key}");
        let queue = Queue::default();
        use tauri::Manager;
        let origin = app
            .get_webview_window("main")
            .ok_or("Window closed.")?
            .url()
            .map_err(|e| e.to_string())?
            .origin()
            .ascii_serialization();
        let public = guest_router(&guest_key, queue.clone());
        let private = host_router(
            &host_key,
            library,
            queue,
            HeaderValue::from_str(&origin).map_err(|e| e.to_string())?,
        );
        Ok::<_, String>((
            child,
            Invitation { url, svg, local },
            host,
            private,
            guest,
            public,
        ))
    };
    let result = tokio::select! { _ = &mut stop => return, result = start => result };
    let (mut child, invite, host, private, guest, public) = match result {
        Ok(parts) => parts,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    if ready.send(Ok(invite)).is_err() {
        return;
    }
    let (_keep, host_stop) = oneshot::channel();
    let (_keep_guest, guest_stop) = oneshot::channel();
    tokio::select! {
        _ = &mut stop => {},
        _ = async { if let Some(process) = child.as_mut() { let _ = process.wait().await; } }, if child.is_some() => {},
        _ = serve(host,None,private,host_stop) => {},
        _ = serve(guest,network,public,guest_stop) => {},
    }
    if let Some(mut process) = child {
        let _ = process.kill().await;
    }
}

#[tauri::command]
pub async fn start_party(
    app: AppHandle,
    state: tauri::State<'_, Party>,
    video_id: i64,
    ip: Option<std::net::Ipv4Addr>,
) -> Result<Invitation, String> {
    let network = if let Some(ip) = ip {
        Some(
            super::phone_networks()?
                .into_iter()
                .find(|net| net.ip == ip)
                .ok_or("Please select an active private network.")?,
        )
    } else {
        None
    };
    let (tx, rx) = oneshot::channel();
    let (ready, invitation) = oneshot::channel();
    {
        let mut active = state.0.lock().await;
        if active.as_ref().is_some_and(|s| !s.worker.is_finished()) {
            return Err("End the current party first.".into());
        }
        let worker = tokio::spawn(room(app, video_id, network, ready, rx));
        *active = Some(Session { stop: tx, worker });
    }
    invitation.await.map_err(|_| "Party cancelled.")?
}

#[tauri::command]
pub async fn stop_party(state: tauri::State<'_, Party>) -> Result<(), String> {
    if let Some(session) = state.0.lock().await.take() {
        let _ = session.stop.send(());
        let _ = session.worker.await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn guest_can_only_exchange_one_offer_and_answer() {
        let queue = Queue::default();
        let state = State(queue.clone());
        let request = tokio::spawn(join(
            state.clone(),
            Json(Offer {
                name: "Guest".into(),
                sdp: "v=0\r\n".into(),
            }),
        ));
        tokio::task::yield_now().await;
        let (id, _) = next(state.clone()).await.0.unwrap();
        assert!(next(state.clone()).await.0.is_none());
        assert_eq!(
            answer(state.clone(), Path(id.clone()), "ok".into()).await,
            StatusCode::NO_CONTENT
        );
        assert_eq!(request.await.unwrap().unwrap(), "ok");
        assert_eq!(
            answer(state, Path(id), "again".into()).await,
            StatusCode::GONE
        );
    }

    #[tokio::test]
    async fn invitation_does_not_publish_media() {
        let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", socket.local_addr().unwrap());
        let (tx, rx) = oneshot::channel();
        let worker = tokio::spawn(serve(
            socket,
            None,
            guest_router("test", Queue::default()),
            rx,
        ));
        for path in [
            "/join",
            "/test/video/1",
            "/test/next",
            "/test/library",
            "/test/download/1",
            "/test/subtitles/1",
        ] {
            assert_eq!(
                reqwest::get(format!("{base}{path}"))
                    .await
                    .unwrap()
                    .status(),
                StatusCode::NOT_FOUND
            );
        }
        assert!(reqwest::get(format!("{base}/test/join"))
            .await
            .unwrap()
            .status()
            .is_success());
        tx.send(()).unwrap();
        worker.await.unwrap();
    }
}
