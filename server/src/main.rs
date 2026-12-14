mod guest;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        DefaultBodyLimit, Path, State,
    },
    http::StatusCode,
    middleware,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use guest::Offer;
use serde::Deserialize;
use serde_json::json;
use std::{collections::HashMap, env, error::Error, net::Ipv4Addr, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot, Mutex},
    time::{interval, timeout, Instant},
};
use uuid::Uuid;

type Rooms = Arc<Mutex<HashMap<String, mpsc::Sender<Request>>>>;
struct Request {
    offer: Offer,
    answer: oneshot::Sender<String>,
}

#[derive(Deserialize)]
struct Answer {
    id: String,
    sdp: String,
}

const MAX_ROOMS: usize = 128;
const MAX_WAITING: usize = 8;
const IO_TIMEOUT: Duration = Duration::from_secs(10);

async fn page(State(rooms): State<Rooms>, Path(id): Path<String>) -> Response {
    if rooms.lock().await.contains_key(&id) {
        Html(guest::PAGE).into_response()
    } else {
        (
            StatusCode::GONE,
            Html(include_str!("../public/closed.html")),
        )
            .into_response()
    }
}

async fn join(
    State(rooms): State<Rooms>,
    Path(id): Path<String>,
    Json(offer): Json<Offer>,
) -> Result<String, StatusCode> {
    if !offer.valid() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (answer, receipt) = oneshot::channel();
    let sender = rooms
        .lock()
        .await
        .get(&id)
        .cloned()
        .ok_or(StatusCode::GONE)?;
    sender
        .try_send(Request { offer, answer })
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    match timeout(Duration::from_secs(30), receipt).await {
        Ok(Ok(sdp)) if sdp.is_empty() => Err(StatusCode::CONFLICT),
        Ok(Ok(sdp)) => Ok(sdp),
        Ok(Err(_)) => Err(StatusCode::SERVICE_UNAVAILABLE),
        Err(_) => Err(StatusCode::GATEWAY_TIMEOUT),
    }
}

async fn host(State(rooms): State<Rooms>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(65536)
        .max_frame_size(65536)
        .on_upgrade(move |mut socket| async move {
            let Ok(Some(Ok(Message::Text(secret)))) = timeout(IO_TIMEOUT, socket.recv()).await
            else {
                return;
            };
            if secret.len() != 32 || !secret.bytes().all(|b| b.is_ascii_hexdigit()) {
                return;
            }
            let id = guest::room_id(&secret);
            let (sender, incoming) = mpsc::channel(MAX_WAITING);
            {
                let mut active = rooms.lock().await;
                if active.len() >= MAX_ROOMS || active.contains_key(&id) {
                    return;
                }
                active.insert(id.clone(), sender);
            }
            relay(&mut socket, &id, incoming).await;
            rooms.lock().await.remove(&id);
        })
}

async fn relay(socket: &mut WebSocket, room: &str, mut incoming: mpsc::Receiver<Request>) {
    let mut pending: HashMap<String, oneshot::Sender<String>> = HashMap::new();
    let mut tick = interval(Duration::from_secs(15));
    let mut last_seen = Instant::now();
    let mut outgoing = Message::Text(json!({"room":room}).to_string().into());
    loop {
        if !matches!(timeout(IO_TIMEOUT, socket.send(outgoing)).await, Ok(Ok(()))) {
            return;
        }
        outgoing = loop {
            tokio::select! {
                _ = tick.tick() => {
                    if last_seen.elapsed() > Duration::from_secs(45) { return }
                    pending.retain(|_, tx| !tx.is_closed());
                    break Message::Ping(Default::default());
                }
                message = socket.recv() => {
                    match message {
                        Some(Ok(Message::Text(data))) => {
                            let Ok(answer) = serde_json::from_str::<Answer>(&data) else { return };
                            if let Some(tx) = pending.remove(&answer.id) {
                                let _ = tx.send(answer.sdp);
                            }
                        }
                        Some(Ok(Message::Pong(_) | Message::Ping(_))) => {}
                        _ => return,
                    }
                    last_seen = Instant::now();
                }
                req = incoming.recv() => {
                    let Some(req) = req else { return };
                    pending.retain(|_, tx| !tx.is_closed());
                    if req.answer.is_closed() || pending.len() >= MAX_WAITING { continue }
                    let id = Uuid::new_v4().simple().to_string();
                    let data = json!({"id":id, "offer":req.offer});
                    pending.insert(id, req.answer);
                    break Message::Text(data.to_string().into());
                }
            }
        };
    }
}

fn app() -> Router {
    let guests = guest::assets()
        .route("/join", get(page))
        .route("/offer", post(join))
        .layer(DefaultBodyLimit::max(65536))
        .layer(middleware::from_fn(guest::headers));
    Router::new()
        .route("/health", get(async || "ok"))
        .route("/host", get(host))
        .nest("/{id}", guests)
        .with_state(Rooms::default())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let port = env::var("PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse::<u16>()?;
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    println!("Xish Play listening on {}", listener.local_addr()?);
    axum::serve(listener, app()).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
