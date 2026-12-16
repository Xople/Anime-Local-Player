use super::*;
use axum::{
    body::{to_bytes, Body},
    http::Request,
};
use futures_util::{SinkExt, StreamExt};
use std::future::IntoFuture;
use tokio_tungstenite::{
    connect_async, tungstenite::Message as Frame, MaybeTlsStream, WebSocketStream,
};
use tower::ServiceExt;

async fn status(app: &Router, path: &str) -> StatusCode {
    app.clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn only_signaling_is_available() {
    let service = app();
    assert_eq!(status(&service, "/health").await, StatusCode::OK);
    assert_eq!(status(&service, "/inactive/join").await, StatusCode::GONE);
    for path in [
        "/library",
        "/video/1",
        "/inactive/next",
        "/inactive/download/1",
        "/inactive/subtitles/1",
    ] {
        assert_eq!(status(&service, path).await, StatusCode::NOT_FOUND);
    }
}

async fn read(
    ws: &mut WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
) -> serde_json::Value {
    loop {
        let frame = timeout(Duration::from_secs(2), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Frame::Text(text) = frame {
            return serde_json::from_str(&text).unwrap();
        }
    }
}

#[tokio::test]
async fn concurrent_offers_are_isolated_and_invitation_expires() {
    let service = app();
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/host", socket.local_addr().unwrap());
    let worker = tokio::spawn(axum::serve(socket, service.clone()).into_future());
    let (mut ws, _) = connect_async(url).await.unwrap();
    let secret = Uuid::new_v4().simple().to_string();
    ws.send(Frame::Text(secret.clone().into())).await.unwrap();
    let id = guest::room_id(&secret);
    assert_eq!(read(&mut ws).await["room"], id);
    assert_eq!(
        status(&service, &format!("/{secret}/join")).await,
        StatusCode::GONE
    );
    let path = format!("/{id}/join");
    assert_eq!(status(&service, &path).await, StatusCode::OK);
    let submit = |name: &str| {
        let body = json!({"name":name,"sdp":"v=0\r\n","ticket":"0123456789abcdef0123456789abcdef"})
            .to_string();
        let req = Request::post(format!("/{id}/offer"))
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap();
        tokio::spawn(service.clone().oneshot(req))
    };
    let a = submit("a");
    let b = submit("b");
    let first = read(&mut ws).await;
    let second = read(&mut ws).await;
    assert_eq!(first["offer"]["ticket"], "0123456789abcdef0123456789abcdef");
    for msg in [second, first] {
        let reply = json!({"id":msg["id"],"sdp":msg["offer"]["name"]});
        ws.send(Frame::Text(reply.to_string().into()))
            .await
            .unwrap();
    }
    for (task, expected) in [(a, "a"), (b, "b")] {
        let response = timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(to_bytes(response.into_body(), 32).await.unwrap(), expected);
    }
    ws.close(None).await.unwrap();
    timeout(Duration::from_secs(2), async {
        while status(&service, &path).await != StatusCode::GONE {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    worker.abort();
}

#[test]
fn malformed_tickets_are_rejected() {
    for value in ["", "a", "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"] {
        assert!(!Offer {
            name: "Guest".into(),
            sdp: "v=0".into(),
            ticket: Some(value.into())
        }
        .valid());
    }
}
