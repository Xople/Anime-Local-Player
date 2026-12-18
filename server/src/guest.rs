//! Shared by the LAN listener and the Railway service.
use axum::{
    extract::Request,
    http::{header, HeaderValue},
    middleware::Next,
    response::Response,
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Deserialize, Serialize)]
pub struct Offer {
    pub sdp: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
}

impl Offer {
    pub fn valid(&self) -> bool {
        self.sdp.starts_with("v=0")
            && self.name.len() <= 128
            && self.sdp.len() <= 60000
            && self
                .ticket
                .as_ref()
                .is_none_or(|t| t.len() == 32 && t.bytes().all(|c| c.is_ascii_hexdigit()))
    }
}

// Only this digest is shared with guests. The host can re-register after
// a network change without putting its private key in URLs or access logs.
pub fn room_id(secret: &str) -> String {
    format!("{:x}", Sha256::digest(secret.as_bytes()))[..32].to_owned()
}

pub const PAGE: &str = include_str!("../public/party.html");

pub fn fullscreen_assets<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route(
            "/fullscreen.js",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../public/fullscreen.js"),
                )
            }),
        )
        .route(
            "/fullscreen.css",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../public/fullscreen.css"),
                )
            }),
        )
}

pub fn assets<S: Clone + Send + Sync + 'static>() -> Router<S> {
    fullscreen_assets()
        .route(
            "/mark.png",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "image/png")],
                    include_bytes!("../public/mark.png").as_slice(),
                )
            }),
        )
        .route(
            "/voice.js",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../public/voice.js"),
                )
            }),
        )
        .route(
            "/party.js",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../public/party.js"),
                )
            }),
        )
        .route(
            "/party.css",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../public/party.css"),
                )
            }),
        )
}

pub async fn headers(req: Request, next: Next) -> Response {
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
