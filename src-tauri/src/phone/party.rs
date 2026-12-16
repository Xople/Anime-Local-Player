//! Only the player on this PC can request media. Online guests negotiate
//! WebRTC through Railway and never reach a desktop HTTP listener.
use super::{guest, media, serve, Library};
use guest::{headers, Offer};

const RAILWAY: &str = "https://watch-party-production-47acce26.up.railway.app";

use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderValue, Method, StatusCode},
    middleware,
    response::Html,
    routing::{get, post},
    Json, Router,
};
use qrcode::{render::svg, QrCode};
use serde::Serialize;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tauri::AppHandle;
use tokio::{
    net::TcpListener,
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
    local: String,
    secret: Option<String>,
}

struct Pending {
    offer: Option<Offer>,
    reply: oneshot::Sender<String>,
}

#[tauri::command]
pub fn party_qr(link: String) -> Result<String, String> {
    if link.len() > 512 {
        return Err("Invalid invite.".into());
    }
    Ok(QrCode::new(link.as_bytes())
        .map_err(|_| "Invalid invite.")?
        .render::<svg::Color>()
        .min_dimensions(320, 320)
        .build())
}

// Signalling only. These rooms never create a local media server.
#[tauri::command]
pub fn sync_room() -> Invitation {
    let secret = Uuid::new_v4().simple().to_string();
    let id = guest::room_id(&secret);
    Invitation {
        url: format!("{RAILWAY}/{id}/join"),
        local: String::new(),
        secret: Some(secret),
    }
}

fn valid_sync(room: &str, sdp: &str) -> bool {
    let mut sections = sdp.lines().filter(|line| line.starts_with("m="));
    room.len() == 32
        && room
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        && sdp.len() <= 60000
        && sdp.starts_with("v=0")
        && sections
            .next()
            .is_some_and(|line| line.starts_with("m=application "))
        && sections.next().is_none()
}

#[tauri::command]
pub async fn join_sync(
    room: String,
    ticket: String,
    name: String,
    sdp: String,
) -> Result<String, String> {
    if !valid_sync(&room, &sdp) {
        return Err("Invalid party code or connection.".into());
    }
    let offer = Offer {
        name,
        ticket: Some(ticket),
        sdp,
    };
    if !offer.valid() {
        return Err("Invalid invitation.".into());
    }
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(65))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Cannot start the connection.")?
        .post(format!("{RAILWAY}/{room}/offer"))
        .header("Content-Type", "application/json")
        .body(serde_json::to_string(&offer).map_err(|_| "Invalid connection.")?)
        .send()
        .await
        .map_err(|_| "Cannot reach Railway. Check your connection.")?;
    match response.status() {
        StatusCode::OK => {
            let answer = response
                .text()
                .await
                .map_err(|_| "No reply from the host.")?;
            if valid_sync(&room, &answer) {
                Ok(answer)
            } else {
                Err("Choose a protected Watch Party room.".into())
            }
        }
        StatusCode::CONFLICT => {
            Err("Invite used, expired, or declined. Ask the host for a new one.".into())
        }
        StatusCode::GONE => Err("Room closed. Check the code with the host.".into()),
        _ => Err("Host unavailable. Try again.".into()),
    }
}

#[test]
fn sync_is_data_only() {
    let room = guest::room_id("test");
    let sdp = "v=0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n";
    assert!(valid_sync(&room, sdp));
    assert!(!valid_sync("../offer", sdp));
    assert!(!valid_sync(&room, &format!("{sdp}m=video 9")));
    assert!(!valid_sync(&room, "v=0\r\nm=audio 9"));
}

type Queue = Arc<Mutex<HashMap<String, Pending>>>;

async fn join(State(queue): State<Queue>, Json(offer): Json<Offer>) -> Result<String, StatusCode> {
    if !offer.valid() {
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
    let result = timeout(Duration::from_secs(60), rx).await;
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

fn guest_router(token: &str, queue: Queue) -> Router {
    let guest = guest::assets()
        .route("/join", get(async || Html(guest::PAGE)))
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

async fn room(
    app: AppHandle,
    video_id: Option<i64>,
    network: Option<super::Network>,
    ready: oneshot::Sender<Result<Invitation, String>>,
    mut stop: oneshot::Receiver<()>,
) {
    let start = async {
        let library = Arc::new(Library {
            app: app.clone(),
            shows: vec![],
            ids: video_id.into_iter().collect(),
            conversion: Mutex::new(None),
        });
        // A URL party shares only the captured player. No library ID is authorized.
        if let Some(id) = video_id {
            media::resolve(&library, id, false)
                .await
                .map_err(|_| "This file is unavailable.")?;
        }
        let host = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| e.to_string())?;
        let host_port = host.local_addr().map_err(|e| e.to_string())?.port();
        let host_key = Uuid::new_v4().simple().to_string();
        let queue = Queue::default();
        let (url, secret, guest) = if let Some(net) = network {
            let listener = TcpListener::bind((net.ip, 0))
                .await
                .map_err(|e| e.to_string())?;
            let address = listener.local_addr().map_err(|e| e.to_string())?;
            let key = Uuid::new_v4().simple().to_string();
            let public = guest_router(&key, queue.clone());
            (
                format!("http://{address}/{key}/join"),
                None,
                Some((listener, net, public)),
            )
        } else {
            let secret = Uuid::new_v4().simple().to_string();
            let id = guest::room_id(&secret);
            (format!("{RAILWAY}/{id}/join"), Some(secret), None)
        };
        let local = format!("http://127.0.0.1:{host_port}/{host_key}");
        use tauri::Manager;
        let origin = app
            .get_webview_window("main")
            .ok_or("Window closed.")?
            .url()
            .map_err(|e| e.to_string())?
            .origin()
            .ascii_serialization();
        let private = host_router(
            &host_key,
            library,
            queue,
            HeaderValue::from_str(&origin).map_err(|e| e.to_string())?,
        );
        Ok::<_, String>((Invitation { url, local, secret }, host, private, guest))
    };
    let result = tokio::select! { _ = &mut stop => return, result = start => result };
    let (invite, host, private, guest) = match result {
        Ok(parts) => parts,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    if ready.send(Ok(invite)).is_err() {
        return;
    }
    if let Some((listener, network, public)) = guest {
        let (_keep, guest_stop) = oneshot::channel();
        tokio::select! {
            _ = serve(host, None, private, stop) => {},
            _ = serve(listener, Some(network), public, guest_stop) => {},
        }
    } else {
        serve(host, None, private, stop).await;
    }
}

#[tauri::command]
pub async fn start_party(
    app: AppHandle,
    state: tauri::State<'_, Party>,
    video_id: Option<i64>,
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
                ticket: None,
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
