//! Each desktop session can read one fixed media URL. No guest-facing routes.
mod sixma;
mod youtube;
use super::{guest, serve};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware,
    response::Response,
    routing::get,
    Router,
};
use reqwest::{redirect::Policy, Client, Url};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::{
    net::TcpListener,
    sync::{oneshot, Mutex},
    task::JoinHandle,
};
use tower_http::cors::CorsLayer;
use uuid::Uuid;

#[derive(Default)]
pub struct Stream(Mutex<Option<(oneshot::Sender<()>, JoinHandle<()>)>>);

#[derive(Clone)]
struct Source {
    url: Url,
    client: Client,
    audio: bool,
    player_origin: Option<&'static str>,
}

fn parse_url(raw: &str) -> Result<Url, &'static str> {
    let url = Url::parse(raw).map_err(|_| "Invalid video address.")?;
    if raw.len() > 8192
        || !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Use a direct HTTP or HTTPS video link without embedded credentials.");
    }
    Ok(url)
}

impl Source {
    fn new(raw: &str) -> Result<Self, String> {
        let url = parse_url(raw)?;
        let origin = url.origin();
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(25))
            .referer(false)
            .redirect(Policy::custom(move |attempt| {
                if attempt.previous().len() < 5
                    && attempt.url().origin() == origin
                    && parse_url(attempt.url().as_str()).is_ok()
                {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()
            .map_err(|_| "Could not initialize the stream.")?;
        Ok(Self {
            url,
            client,
            audio: false,
            player_origin: None,
        })
    }
}

async fn video(State(source): State<Source>, request: Request) -> Result<Response, StatusCode> {
    // Forward only the playback range, never cookies, origin, referrer or auth.
    let mut upstream = source
        .client
        .request(request.method().clone(), source.url)
        .header(header::ACCEPT_ENCODING, "identity");
    if let Some(origin) = source.player_origin {
        upstream = upstream.header(header::REFERER, origin);
    }
    if let Some(range) = request.headers().get(header::RANGE) {
        if !range.as_bytes().starts_with(b"bytes=") || range.as_bytes().contains(&b',') {
            return Err(StatusCode::RANGE_NOT_SATISFIABLE);
        }
        upstream = upstream.header(header::RANGE, range);
    }
    let result = upstream.send().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
    if !matches!(
        result.status(),
        StatusCode::OK | StatusCode::PARTIAL_CONTENT
    ) {
        return Err(if result.status().is_client_error() {
            result.status()
        } else {
            StatusCode::BAD_GATEWAY
        });
    }
    let mime = result
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("application/octet-stream")
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let mime = match mime.as_str() {
        "audio/mp4" | "application/octet-stream" if source.audio => "audio/mp4",
        "video/mp4" | "video/webm" | "video/ogg" | "video/quicktime" => mime.as_str(),
        "video/x-m4v" => "video/mp4",
        "application/octet-stream" | "binary/octet-stream" => {
            if result.url().path().to_ascii_lowercase().ends_with(".webm") {
                "video/webm"
            } else {
                "video/mp4"
            }
        }
        _ => return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
    };
    let mut response = Response::builder()
        .status(result.status())
        .header(header::CONTENT_TYPE, mime);
    for key in [
        header::ACCEPT_RANGES,
        header::CONTENT_RANGE,
        header::CONTENT_LENGTH,
    ] {
        if let Some(value) = result.headers().get(&key) {
            response = response.header(key, value);
        }
    }
    // Pipe the response with backpressure. A seek drops the old upstream body.
    response
        .body(Body::new(reqwest::Body::from(result)))
        .map_err(|_| StatusCode::BAD_GATEWAY)
}

fn routes(source: Source, path: &str, origin: HeaderValue) -> Router {
    Router::new()
        .route(path, get(video))
        .with_state(source)
        .layer(middleware::from_fn(guest::headers))
        .layer(cors(origin))
}

fn cors(origin: HeaderValue) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(origin)
        .allow_headers([header::RANGE])
        .expose_headers([header::CONTENT_RANGE, header::ACCEPT_RANGES])
}

#[tauri::command]
pub async fn start_stream(
    app: AppHandle,
    state: tauri::State<'_, Stream>,
    url: String,
) -> Result<String, String> {
    let parsed = parse_url(&url)?;
    let youtube_id = youtube::video_id(&parsed)?;
    let origin = app
        .get_webview_window("main")
        .ok_or("Window closed.")?
        .url()
        .map_err(|_| "Cannot read player origin.")?
        .origin()
        .ascii_serialization();
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| "Cannot open the local player.")?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let path = format!("/{}/stream", Uuid::new_v4().simple());
    let origin = HeaderValue::from_str(&origin).map_err(|e| e.to_string())?;
    let (router, path) = if let Some(id) = youtube_id {
        (
            youtube::playback(&id, &path, origin).await?,
            format!("{path}/video.mpd"),
        )
    } else if matches!(parsed.host_str(), Some("sixma.cloud" | "www.sixma.cloud"))
        && parsed.path().starts_with("/d/")
    {
        (routes(sixma::resolve(&parsed).await?, &path, origin), path)
    } else {
        (routes(Source::new(&url)?, &path, origin), path)
    };
    let (stop, rx) = oneshot::channel();
    let mut active = state.0.lock().await;
    if active.is_some() {
        return Err("Close the current stream first.".into());
    }
    *active = Some((stop, tokio::spawn(serve(listener, None, router, rx))));
    Ok(format!("http://{addr}{path}"))
}

#[tauri::command]
pub async fn stop_stream(state: tauri::State<'_, Stream>) -> Result<(), String> {
    if let Some((stop, worker)) = state.0.lock().await.take() {
        let _ = stop.send(());
        let _ = worker.await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_direct_links() {
        for input in [
            "file:///test",
            "javascript:void(0)",
            "ftp://test",
            "https://user:pass@example.org/",
            "bad",
        ] {
            assert!(parse_url(input).is_err());
        }
        assert!(parse_url("https://example.org/play?id=123&sig=456").is_ok());
    }

    #[tokio::test]
    async fn relay_is_fixed_and_passes_only_media_headers() {
        let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", socket.local_addr().unwrap());
        let origin = Router::new()
            .route("/page", get(async || axum::response::Html("not a video")))
            .route(
                "/video",
                get(async |req: Request| {
                    assert_eq!(req.uri().query(), Some("sig=abc"));
                    assert_eq!(req.headers()[header::RANGE], "bytes=2-4");
                    assert!(!req.headers().contains_key(header::COOKIE));
                    (
                        StatusCode::PARTIAL_CONTENT,
                        [
                            (header::CONTENT_TYPE, "video/mp4"),
                            (header::CONTENT_RANGE, "bytes 2-4/8"),
                            (header::SET_COOKIE, "id=secret"),
                        ],
                        "234",
                    )
                }),
            );
        let (_tx, rx) = oneshot::channel();
        let task = tokio::spawn(serve(socket, None, origin, rx));
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = format!("http://{}", proxy.local_addr().unwrap());
        let headers = HeaderValue::from_static("http://localhost");
        let router = routes(
            Source::new(&format!("{base}/video?sig=abc")).unwrap(),
            "/test",
            headers.clone(),
        )
        .merge(routes(
            Source::new(&format!("{base}/page")).unwrap(),
            "/html",
            headers,
        ));
        let (stop, rx) = oneshot::channel();
        let worker = tokio::spawn(serve(proxy, None, router, rx));
        let res = Client::new()
            .get(format!("{addr}/test?url=ignored"))
            .header(header::COOKIE, "secret")
            .header(header::RANGE, "bytes=2-4")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(res.headers()[header::CONTENT_RANGE], "bytes 2-4/8");
        assert!(!res.headers().contains_key(header::SET_COOKIE));
        assert_eq!(res.text().await.unwrap(), "234");
        assert_eq!(
            reqwest::get(format!("{addr}/html")).await.unwrap().status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        assert_eq!(
            reqwest::get(format!("{addr}/other"))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        stop.send(()).unwrap();
        worker.await.unwrap();
        assert!(reqwest::get(format!("{addr}/test")).await.is_err());
        task.abort();
    }
}
