use super::{parse_url, Source};
use regex::Regex;
use reqwest::{header, Client, Url};
use std::time::Duration;

const SIXMA: &str = "https://sixma.cloud/";
const SERVERHOSS: &str = "https://serverhoss.com/";
const UNAVAILABLE: &str = "Could not load this video. Check the share link and try again.";
const INVALID: &str = "Paste a /d/ or /e/ video link.";

fn site(url: &Url) -> Option<&'static str> {
    match url.host_str()? {
        "sixma.cloud" | "www.sixma.cloud" => Some(SIXMA),
        "serverhoss.com" | "www.serverhoss.com" => Some(SERVERHOSS),
        _ => None,
    }
}

pub(super) fn is_share(url: &Url) -> bool {
    site(url).is_some() && (url.path().starts_with("/d/") || url.path().starts_with("/e/"))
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
    Url::parse(site(url).ok_or(INVALID)?)
        .and_then(|base| base.join(path))
        .map_err(|_| INVALID)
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

fn extract(base: &Url, html: &str, pattern: &str) -> Result<Url, &'static str> {
    let caps = Regex::new(pattern)
        .unwrap()
        .captures(html)
        .ok_or(UNAVAILABLE)?;
    let raw = caps[1].replace("&amp;", "&").replace(r"\u0026", "&");
    let url = base.join(&raw).map_err(|_| UNAVAILABLE)?;
    let url = parse_url(url.as_str()).map_err(|_| UNAVAILABLE)?;
    if url.scheme() != "https" || url.port().is_some() {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

fn frame(base: &Url, html: &str) -> Result<Url, &'static str> {
    let url = extract(
        base,
        html,
        r#"\b(?:var|let|const)\s+SRC\s*=\s*['"](/[^'"]+)['"]"#,
    )?;
    if url.origin() != base.origin() {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

fn player(base: &Url, html: &str) -> Result<Url, &'static str> {
    let url = extract(base, html, r#"\bplayerPath\s*=\s*['"]([^'"]+)['"]"#)?;
    if url.origin() != base.origin() || url.path() != "/stream.php" {
        return Err(UNAVAILABLE);
    }
    Ok(url)
}

fn media(base: &Url, html: &str) -> Result<Url, &'static str> {
    let url = extract(
        base,
        html,
        r#"(?i)<source\b[^>]*?\ssrc\s*=\s*['"]([^'"]+)['"]"#,
    )?;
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
    let embed = frame(&link, &page(&client, &link, None).await?)?;
    let stream = player(&link, &page(&client, &embed, Some(&link)).await?)?;
    let mp4 = media(&link, &page(&client, &stream, Some(&embed)).await?)?;
    let mut source = Source::new(mp4.as_str()).map_err(|_| UNAVAILABLE)?;
    // A cross-origin media request carries the player origin only, never its query.
    source.player_origin = site(&link);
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
            frame(&url, "var SRC = '/ip129jk?id=123';").unwrap().query(),
            Some("id=123")
        );
        assert_eq!(
            player(
                &url,
                r#"const playerPath = "https://sixma.cloud/stream.php?id=1\u0026t=2";"#
            )
            .unwrap()
            .query(),
            Some("id=1&t=2")
        );
        assert_eq!(
            media(
                &url,
                r#"<source src="https://mp4-11.overfetch.video/s/example" type="video/mp4">"#
            )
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
    fn resolves_both_share_routes_without_crossing_sites() {
        for route in ["d", "e"] {
            let input = parse_url(&format!(
                "https://serverhoss.com/{route}/example12345?ref=extra"
            ))
            .unwrap();
            let link = share(&input).unwrap();
            assert_eq!(link.as_str(), format!("{SERVERHOSS}{route}/example12345"));
            let embed = frame(&link, "var SRC = '/frame?id=1'").unwrap();
            assert_eq!(embed.origin(), link.origin());
            assert!(player(&link, "playerPath='https://serverhoss.com/stream.php?id=1'").is_ok());
            assert!(player(&link, "playerPath='https://sixma.cloud/stream.php?id=1'").is_err());
            assert!(frame(&link, "var SRC = '//sixma.cloud/frame'").is_err());
        }
        assert!(!is_share(
            &parse_url("https://serverhoss.com.example.org/e/123").unwrap()
        ));
    }

    #[test]
    fn rejects_untrusted_frames_and_sources() {
        let url = parse_url(SIXMA).unwrap();
        assert!(frame(&url, "var SRC = '//example.org/other'").is_err());
        assert!(player(
            &url,
            "playerPath='https://sixma.cloud.example.org/stream.php'"
        )
        .is_err());
        for src in [
            "http://127.0.0.1/s/file",
            "https://cdn.overfetch.video.evil.org/s/file",
            "https://user@cdn.overfetch.video/s/file",
            "https://cdn.overfetch.video:9090/s/file",
        ] {
            assert!(media(&url, &format!("<source src='{src}'>")).is_err());
        }
    }
}
