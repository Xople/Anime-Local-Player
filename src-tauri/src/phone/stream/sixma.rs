use super::{parse_url, Source};
use regex::Regex;
use reqwest::{header, Client, Url};
use std::time::Duration;

const SITE: &str = "https://sixma.cloud/";
const UNAVAILABLE: &str = "Sixma could not load this video. Check the share link and try again.";
const INVALID: &str = "Paste a Sixma /d/ or /e/ video link.";

pub(super) fn is_share(url: &Url) -> bool {
    matches!(url.host_str(), Some("sixma.cloud" | "www.sixma.cloud"))
        && (url.path().starts_with("/d/") || url.path().starts_with("/e/"))
}

fn share(url: &Url) -> Result<Url, &'static str> {
    if !is_share(url) {
        return Err(INVALID);
    }
    let path = url.path().trim_matches('/');
    let (_, id) = path.split_once('/').ok_or(INVALID)?;
    if url.port().is_some()
        || id.is_empty()
        || id.len() > 80
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(INVALID);
    }
    Url::parse(&format!("{SITE}{path}")).map_err(|_| INVALID)
}

// Read only the two same-site player documents. No remote JavaScript runs in the app.
async fn page(client: &Client, url: &Url, parent: Option<&Url>) -> Result<String, &'static str> {
    let mut request = client.get(url.clone());
    if let Some(parent) = parent {
        request = request.header(header::REFERER, parent.as_str());
    }
    let mut res = request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| UNAVAILABLE)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| UNAVAILABLE)? {
        if bytes.len() + chunk.len() > 512 * 1024 {
            return Err(UNAVAILABLE);
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_| UNAVAILABLE)
}

fn extract(html: &str, pattern: &str) -> Result<Url, &'static str> {
    let caps = Regex::new(pattern)
        .unwrap()
        .captures(html)
        .ok_or(UNAVAILABLE)?;
    let raw = caps[1].replace("&amp;", "&").replace(r"\u0026", "&");
    let url = Url::parse(SITE)
        .unwrap()
        .join(&raw)
        .map_err(|_| UNAVAILABLE)?;
    let url = parse_url(url.as_str()).map_err(|_| UNAVAILABLE)?;
    if url.scheme() != "https" || url.port().is_some() {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

fn frame(html: &str) -> Result<Url, &'static str> {
    let url = extract(html, r#"\b(?:var|let|const)\s+SRC\s*=\s*['"](/[^'"]+)['"]"#)?;
    if url.host_str() != Some("sixma.cloud") {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

fn player(html: &str) -> Result<Url, &'static str> {
    let url = extract(html, r#"\bplayerPath\s*=\s*['"]([^'"]+)['"]"#)?;
    if url.host_str() != Some("sixma.cloud") || url.path() != "/stream.php" {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

fn media(html: &str) -> Result<Url, &'static str> {
    let url = extract(html, r#"(?i)<source\b[^>]*?\ssrc\s*=\s*['"]([^'"]+)['"]"#)?;
    if !url
        .host_str()
        .is_some_and(|host| host.ends_with(".overfetch.video"))
        || !url.path().starts_with("/s/")
    {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

pub(super) async fn resolve(url: &Url) -> Result<Source, &'static str> {
    let link = share(url)?;
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| UNAVAILABLE)?;
    let embed = frame(&page(&client, &link, None).await?)?;
    let stream = player(&page(&client, &embed, Some(&link)).await?)?;
    let mp4 = media(&page(&client, &stream, Some(&embed)).await?)?;
    let mut source = Source::new(mp4.as_str()).map_err(|_| UNAVAILABLE)?;
    // A cross-origin media request carries the player origin only, never its query.
    source.player_origin = Some(SITE);
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sixma_player_without_forwarding_url_parameters() {
        let url = parse_url("https://sixma.cloud/d/o6ookmj9k4fw/?x=extra").unwrap();
        assert_eq!(
            share(&url).unwrap().as_str(),
            "https://sixma.cloud/d/o6ookmj9k4fw"
        );
        assert_eq!(
            frame("var SRC = '/ip129jk?id=123';").unwrap().query(),
            Some("id=123")
        );
        assert_eq!(
            player(r#"const playerPath = "https://sixma.cloud/stream.php?id=1\u0026t=2";"#)
                .unwrap()
                .query(),
            Some("id=1&t=2")
        );
        assert_eq!(
            media(r#"<source src="https://mp4-11.overfetch.video/s/example" type="video/mp4">"#)
                .unwrap()
                .path(),
            "/s/example"
        );
    }

    #[test]
    fn recognizes_sixma_embed_links_and_preserves_the_player_path() {
        let url = parse_url("https://sixma.cloud/e/example12345/?ref=extra#player").unwrap();
        assert!(is_share(&url));
        assert_eq!(
            share(&url).unwrap().as_str(),
            "https://sixma.cloud/e/example12345"
        );
        for raw in [
            "https://sixma.cloud/e/",
            "https://sixma.cloud/e/id/other",
            "https://sixma.cloud/e/invalid%2Fid",
            "https://sixma.cloud.example.org/e/example12345",
        ] {
            assert!(share(&parse_url(raw).unwrap()).is_err());
        }
    }

    #[test]
    fn rejects_untrusted_frames_and_sources() {
        assert!(frame("var SRC = '//example.org/other'").is_err());
        assert!(player("playerPath='https://sixma.cloud.example.org/stream.php'").is_err());
        for src in [
            "http://127.0.0.1/s/file",
            "https://cdn.overfetch.video.evil.org/s/file",
            "https://user@cdn.overfetch.video/s/file",
            "https://cdn.overfetch.video:9090/s/file",
        ] {
            assert!(media(&format!("<source src='{src}'>")).is_err());
        }
    }
}
