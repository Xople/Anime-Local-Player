use super::{parse_url, routes, Source};
use axum::{
    http::{header, HeaderValue},
    routing::get,
    Router,
};
use reqwest::{StatusCode, Url};
use serde::Deserialize;
use std::{process::Stdio, time::Duration};
use tokio::{process::Command, time::timeout};

const BAD_LINK: &str = "Paste a YouTube video link, not a channel or playlist.";
const UNAVAILABLE: &str =
    "YouTube video unavailable. Use a public recording or update yt-dlp and Deno.";

pub(super) fn video_id(url: &Url) -> Result<Option<String>, &'static str> {
    let mut parts = url.path_segments().ok_or(BAD_LINK)?;
    let first = parts.next().unwrap_or_default();
    let id = match url.host_str() {
        Some("youtu.be" | "www.youtu.be") => Some(first.to_owned()),
        Some(
            "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "www.youtube-nocookie.com"
            | "youtube-nocookie.com",
        ) => match first {
            "watch" => url
                .query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, v)| v.into_owned()),
            "shorts" | "embed" | "live" => parts.next().map(str::to_owned),
            _ => None,
        },
        _ => return Ok(None),
    };
    id.filter(|id| {
        id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    })
    .map(Some)
    .ok_or(BAD_LINK)
}

#[derive(Deserialize)]
struct Recording {
    duration: f64,
    requested_formats: [Track; 2],
}

#[derive(Deserialize)]
struct Track {
    url: String,
    vcodec: String,
    acodec: String,
    tbr: f64,
}

async fn resolve(id: &str) -> Result<Recording, &'static str> {
    // Never pass arbitrary URLs, playlist parameters, cookies or user config to the extractor.
    let mut cmd = std::process::Command::new("yt-dlp");
    crate::process::configure_hidden(&mut cmd);
    cmd.args([
        "--ignore-config",
        "--no-playlist",
        "--no-cache-dir",
        "--no-warnings",
        "--socket-timeout",
        "8",
        "--retries",
        "1",
        "--dump-single-json",
        "-f",
        "bv[height<=1080][vcodec^=avc1][protocol=https]+ba[ext=m4a][protocol=https]",
        "--",
    ])
    .arg(format!("https://www.youtube.com/watch?v={id}"))
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    let output = Command::from(cmd)
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|_| "Install yt-dlp and Deno on PATH, then restart Xish Play.")?;
    if !output.status.success() {
        return Err(UNAVAILABLE);
    }
    serde_json::from_slice(&output.stdout).map_err(|_| UNAVAILABLE)
}

// Fragmented MP4 starts with initialization boxes followed by a segment index.
// Read the actual box boundaries instead of assuming a fixed offset per format.
fn index_range(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut start = 0;
    while let Some(header) = bytes.get(start..start + 8) {
        let size = u32::from_be_bytes(header[..4].try_into().ok()?) as usize;
        if size < 8 {
            return None;
        }
        let end = start.checked_add(size)?;
        if &header[4..] == b"sidx" && start > 0 {
            return Some((start, end - 1));
        }
        if end > bytes.len() {
            break;
        }
        start = end;
    }
    None
}

async fn prepare(track: Track, kind: &str) -> Result<(Source, String), &'static str> {
    let url = parse_url(&track.url)?;
    let codec = if kind == "audio" {
        track.acodec
    } else {
        track.vcodec
    };
    if url.scheme() != "https"
        || !url
            .host_str()
            .is_some_and(|host| host.ends_with(".googlevideo.com"))
        || !codec
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.')
    {
        return Err(UNAVAILABLE);
    }
    let mut source = Source::new(&track.url).map_err(|_| UNAVAILABLE)?;
    source.audio = kind == "audio";
    let mut response = source
        .client
        .get(url)
        .header(header::RANGE, "bytes=0-65535")
        .send()
        .await
        .map_err(|_| UNAVAILABLE)?;
    if response.status() != StatusCode::PARTIAL_CONTENT {
        return Err(UNAVAILABLE);
    }
    let mut bytes = Vec::new();
    while bytes.len() < 65536 {
        let Some(chunk) = response.chunk().await.map_err(|_| UNAVAILABLE)? else {
            break;
        };
        bytes.extend_from_slice(&chunk);
        if index_range(&bytes).is_some() {
            break;
        }
    }
    let (start, end) = index_range(&bytes).ok_or(UNAVAILABLE)?;
    let init = start - 1;
    let bandwidth = (track.tbr * 1000.0) as u64;
    let xml = format!(
        r#"<AdaptationSet contentType="{kind}" mimeType="{kind}/mp4">
      <Representation id="{kind}" codecs="{codec}" bandwidth="{bandwidth}">
        <BaseURL>{kind}</BaseURL>
        <SegmentBase indexRange="{start}-{end}"><Initialization range="0-{init}"/></SegmentBase>
      </Representation></AdaptationSet>"#
    );
    Ok((source, xml))
}

pub(super) async fn playback(id: &str, path: &str, origin: HeaderValue) -> Result<Router, String> {
    let (duration, (video, video_xml), (audio, audio_xml)) =
        timeout(Duration::from_secs(28), async {
            let Recording {
                duration,
                requested_formats: [video, audio],
            } = resolve(id).await?;
            if !duration.is_finite() || duration <= 0.0 {
                return Err(UNAVAILABLE);
            }
            let (v, a) = tokio::try_join!(prepare(video, "video"), prepare(audio, "audio"))?;
            Ok((duration, v, a))
        })
        .await
        .map_err(|_| "YouTube timed out. Try again.")??;
    let manifest = format!(
        r#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static"
      profiles="urn:mpeg:dash:profile:isoff-on-demand:2011" minBufferTime="PT2S"
      mediaPresentationDuration="PT{duration}S"><Period>{video_xml}{audio_xml}</Period></MPD>"#
    );
    let mpd = Router::new()
        .route(
            &format!("{path}/video.mpd"),
            get(async move || ([(header::CONTENT_TYPE, "application/dash+xml")], manifest)),
        )
        .layer(super::cors(origin.clone()));
    Ok(mpd
        .merge(routes(video, &format!("{path}/video"), origin.clone()))
        .merge(routes(audio, &format!("{path}/audio"), origin)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_extracts_a_video_id_from_known_hosts() {
        for url in [
            "https://youtu.be/S7LmaNJZlP4?si=abcd",
            "https://www.youtube.com/watch?list=abc&v=S7LmaNJZlP4",
            "https://m.youtube.com/shorts/S7LmaNJZlP4",
            "https://www.youtube-nocookie.com/embed/S7LmaNJZlP4",
        ] {
            assert_eq!(
                video_id(&parse_url(url).unwrap()).unwrap().as_deref(),
                Some("S7LmaNJZlP4")
            );
        }
        assert_eq!(
            video_id(&parse_url("https://youtube.com.example.com/watch?v=S7LmaNJZlP4").unwrap()),
            Ok(None)
        );
        assert!(video_id(&parse_url("https://youtube.com/watch?v=invalid").unwrap()).is_err());
    }

    #[test]
    fn finds_segment_index_and_rejects_invalid_boxes() {
        assert_eq!(index_range(b"\0\0\0\x08ftyp\0\0\0\x20sidx"), Some((8, 39)));
        assert_eq!(index_range(b"\0\0\0\0ftyp"), None);
        assert_eq!(index_range(b"\0\0\0\x20moov"), None);
    }
}
