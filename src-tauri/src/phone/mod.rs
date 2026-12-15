#[path = "../../../server/src/guest.rs"]
mod guest;
pub(crate) mod media;
pub mod party;
pub mod stream;

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use if_addrs::{IfAddr, IfOperStatus};
use qrcode::{render::svg, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Mutex};
use tokio::task::{JoinHandle, JoinSet};
use uuid::Uuid;

use crate::commands::{playback, scanner, settings};

#[derive(Clone, Serialize)]
pub struct Network {
    name: String,
    ip: Ipv4Addr,
    #[serde(skip)]
    mask: Ipv4Addr,
}

impl Network {
    fn includes(&self, peer: IpAddr) -> bool {
        let IpAddr::V4(peer) = peer else { return false };
        let mask = u32::from(self.mask);
        peer.is_private() && mask != 0 && (u32::from(peer) & mask) == (u32::from(self.ip) & mask)
    }
}

#[tauri::command]
pub fn phone_networks() -> Result<Vec<Network>, String> {
    let interfaces = if_addrs::get_if_addrs().map_err(|error| error.to_string())?;
    let mut networks = Vec::new();
    for interface in interfaces {
        if let IfAddr::V4(addr) = interface.addr {
            if addr.ip.is_private()
                && interface.oper_status != IfOperStatus::Down
                && !addr.netmask.is_unspecified()
            {
                networks.push(Network {
                    name: interface.name,
                    ip: addr.ip,
                    mask: addr.netmask,
                });
            }
        }
    }
    networks.sort_by_key(|network| {
        let name = network.name.to_lowercase();
        name.contains("virtual") || name.contains("vpn") || name.contains("vethernet")
    });
    Ok(networks)
}

#[derive(Deserialize)]
pub struct Show {
    title: String,
    episodes: Vec<Episode>,
}

#[derive(Deserialize)]
pub struct Episode {
    id: i64,
    label: String,
    next: Option<i64>,
}

struct Library {
    app: AppHandle,
    shows: Vec<Show>,
    ids: HashSet<i64>,
    conversion: Mutex<Option<media::Conversion>>,
}

#[derive(Clone, Serialize)]
pub struct Invitation {
    url: String,
    svg: String,
    ip: Ipv4Addr,
}

struct Session {
    invitation: Invitation,
    stop: oneshot::Sender<()>,
    server: JoinHandle<()>,
}

#[derive(Default)]
pub struct Sharing(Mutex<Option<Session>>);

#[tauri::command]
pub async fn phone_status(state: tauri::State<'_, Sharing>) -> Result<Option<Invitation>, String> {
    let session = state.0.lock().await;
    Ok(session
        .as_ref()
        .filter(|session| !session.server.is_finished())
        .map(|session| session.invitation.clone()))
}

#[tauri::command]
pub async fn start_phone(
    app: AppHandle,
    state: tauri::State<'_, Sharing>,
    ip: Ipv4Addr,
    shows: Vec<Show>,
) -> Result<Invitation, String> {
    let mut session = state.0.lock().await;
    if let Some(current) = session
        .as_ref()
        .filter(|session| !session.server.is_finished())
    {
        return Ok(current.invitation.clone());
    }
    let network = phone_networks()?
        .into_iter()
        .find(|network| network.ip == ip)
        .ok_or("Connect to a private network and select its address.")?;
    let ids: HashSet<_> = shows
        .iter()
        .flat_map(|show| show.episodes.iter().map(|ep| ep.id))
        .collect();
    if ids.is_empty() {
        return Err("Import a folder with playable videos first.".into());
    }
    let listener = TcpListener::bind((ip, 0))
        .await
        .map_err(|error| format!("Could not start sharing on this network. {error}"))?;
    let host = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .to_string();
    let token = Uuid::new_v4().simple().to_string();
    let url = format!("http://{host}/{token}/watch");
    let svg = QrCode::new(url.as_bytes())
        .map_err(|error| error.to_string())?
        .render::<svg::Color>()
        .min_dimensions(300, 300)
        .build();
    let invitation = Invitation { ip, url, svg };
    let library = Arc::new(Library {
        app,
        shows,
        ids,
        conversion: Mutex::new(None),
    });
    let routes = guest::fullscreen_assets()
        .route("/watch", get(async || Html(include_str!("watch.html"))))
        .route(
            "/watch.js",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("watch.js"),
                )
            }),
        )
        .route(
            "/watch.css",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("watch.css"),
                )
            }),
        )
        .route("/mark.png", get(mark))
        .route("/library", get(catalog))
        .route("/video/{id}", get(media::video))
        .route("/download/{id}", get(media::download))
        .route("/frame/{id}", get(media::thumbnail))
        .route("/subtitles/{id}", get(media::subtitles))
        .route("/prepare/{id}", post(media::prepare))
        .route("/converted/{id}", get(media::converted))
        .route("/progress/{id}", post(progress))
        .layer(DefaultBodyLimit::max(1024))
        .with_state(library);
    let router = Router::new()
        .nest(&format!("/{token}"), routes)
        .layer(middleware::from_fn_with_state(host, local_headers));
    let (stop, shutdown) = oneshot::channel();
    let server = tokio::spawn(serve(listener, Some(network), router, shutdown));
    *session = Some(Session {
        invitation: invitation.clone(),
        stop,
        server,
    });
    Ok(invitation)
}

#[tauri::command]
pub async fn stop_phone(state: tauri::State<'_, Sharing>) -> Result<(), String> {
    let mut session = state.0.lock().await;
    if let Some(active) = session.take() {
        let _ = active.stop.send(());
        let _ = active.server.await;
    }
    Ok(())
}

async fn serve(
    listener: TcpListener,
    network: Option<Network>,
    router: Router,
    mut shutdown: oneshot::Receiver<()>,
) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = &mut shutdown => {
                drop(listener);
                connections.shutdown().await;
                return;
            }
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            accepted = listener.accept() => {
                let Ok((socket, peer)) = accepted else {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    continue;
                };
                let allowed = network.as_ref().map_or_else(|| peer.ip().is_loopback(), |net| net.includes(peer.ip()));
                if !allowed || connections.len() >= 48 {
                    continue;
                }
                let service = TowerToHyperService::new(router.clone());
                connections.spawn(async move {
                    let _ = http1::Builder::new().timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(20))
                        .serve_connection(TokioIo::new(socket), service).await;
                });
            }
        }
    }
}

async fn local_headers(State(host): State<String>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        != Some(host.as_str())
        || headers
            .get(header::ORIGIN)
            .is_some_and(|value| value != format!("http://{host}").as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'; object-src 'none'"));
    response
}

async fn mark() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/png")],
        include_bytes!("../../icons/128x128.png").as_slice(),
    )
}

async fn catalog(State(library): State<Arc<Library>>) -> Result<Json<Value>, StatusCode> {
    let videos: HashMap<_, _> = scanner::get_videos(library.app.clone())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .into_iter()
        .filter(|video| !video.is_missing)
        .map(|video| (video.id, video))
        .collect();
    let settings = settings::get_settings(library.app.clone())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut shows = Vec::new();
    for show in &library.shows {
        let episodes: Vec<_> = show
            .episodes
            .iter()
            .filter_map(|ep| {
                let video = videos.get(&ep.id)?;
                Some(json!({
                    "id": ep.id, "label": ep.label, "next": ep.next,
                    "title": video.title, "ext": video.extension, "size": video.file_size,
                    "frame": video.thumbnail_path.is_some(), "filler": video.is_filler,
                    "position": video.last_position, "duration": video.duration,
                    "finished": video.is_finished, "watched": video.last_watched_at
                }))
            })
            .collect();
        if !episodes.is_empty() {
            shows.push(json!({ "title": show.title, "episodes": episodes }));
        }
    }
    Ok(Json(
        json!({"shows": shows, "interval": settings.progress_save_interval_seconds,
        "autoResume": settings.auto_resume}),
    ))
}

#[derive(Deserialize)]
struct Checkpoint {
    position: f64,
    duration: f64,
}

async fn progress(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    Json(checkpoint): Json<Checkpoint>,
) -> Result<Json<Value>, StatusCode> {
    if !library.ids.contains(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    if checkpoint.position <= 0.0
        || checkpoint.position > checkpoint.duration
        || checkpoint.duration > 604800.0
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let app = library.app.clone();
    let saved = tokio::task::spawn_blocking(move || {
        playback::save_progress(app, id, checkpoint.position, checkpoint.duration)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = library.app.emit(
        "phone-progress",
        json!({ "videoId": id, "progress": saved }),
    );
    Ok(Json(json!(saved)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_selected_private_network_can_connect() {
        let network = Network {
            name: "LAN".into(),
            ip: Ipv4Addr::new(192, 168, 12, 2),
            mask: Ipv4Addr::new(255, 255, 255, 128),
        };
        assert!(network.includes("192.168.12.100".parse().unwrap()));
        for address in [
            "192.168.12.129",
            "10.0.0.2",
            "127.0.0.1",
            "203.0.113.12",
            "::1",
        ] {
            assert!(!network.includes(address.parse().unwrap()));
        }
    }
}
