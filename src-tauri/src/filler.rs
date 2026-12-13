use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use regex::Regex;
use reqwest::Client;

const ANIME_FILLER_LIST_BASE: &str = "https://www.animefillerlist.com";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
const SHOWS_CACHE_TTL: Duration = Duration::from_secs(600);

#[derive(Debug, Clone)]
pub struct FillerVideoInput {
    pub file_path: String,
    pub file_name: String,
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FillerMatch {
    pub episode_number: Option<i64>,
    pub is_filler: bool,
    pub filler_type: Option<String>,
    pub matched_show: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowEntry {
    pub slug: String,
    pub name: String,
    pub normalized_names: Vec<String>,
    pub is_supplemental: bool,
}

#[derive(Debug, Clone)]
pub struct EpisodeGuideEntry {
    pub number: i64,
    pub filler_type: String,
}

#[derive(Debug, Clone, Default)]
pub struct ShowEpisodeGuide {
    pub by_number: HashMap<i64, EpisodeGuideEntry>,
    pub by_title: HashMap<String, EpisodeGuideEntry>,
}

struct CachedShowsIndex {
    fetched_at: Instant,
    shows: Vec<ShowEntry>,
}

static SHOWS_CACHE: OnceLock<Mutex<Option<CachedShowsIndex>>> = OnceLock::new();

pub async fn resolve_filler_flags(
    folder_root: &str,
    folder_name: &str,
    videos: &[FillerVideoInput],
) -> HashMap<String, FillerMatch> {
    let mut results: HashMap<String, FillerMatch> = videos
        .iter()
        .map(|video| {
            let episode_number = extract_episode_number(&video.file_name);
            (
                video.file_path.clone(),
                FillerMatch {
                    episode_number,
                    is_filler: false,
                    filler_type: None,
                    matched_show: false,
                },
            )
        })
        .collect();

    if videos.is_empty() {
        return results;
    }

    let Ok(client) = build_http_client() else {
        return results;
    };

    let shows_index = fetch_shows_index(&client).await.unwrap_or_default();
    let mut guide_cache: HashMap<String, Option<ShowEpisodeGuide>> = HashMap::new();

    if let Some(slug) = resolve_show_slug_with_fallback(&client, &shows_index, folder_name, &mut guide_cache).await {
        if let Some(guide) = get_or_fetch_guide(&client, &slug, &mut guide_cache).await {
            let is_supplemental = is_supplemental_name(&slug) || is_supplemental_name(folder_name);
            for video in videos {
                let matched = match_video_to_guide(video, &guide, is_supplemental);
                results.insert(video.file_path.clone(), matched);
            }
            return results;
        }
    }

    // Folder name itself was not an anime title (e.g. "Anime" or "Downloads").
    // Try resolving per-video using relative subfolder names or filename title prefixes.
    let root_path = Path::new(folder_root);
    let mut candidate_slug_cache: HashMap<String, Option<String>> = HashMap::new();

    for video in videos {
        let candidates = extract_video_anime_candidates(root_path, video);
        let mut resolved_slug: Option<String> = None;

        for candidate in candidates {
            let key = normalize_text(&candidate);
            if key.is_empty() {
                continue;
            }

            if let Some(cached) = candidate_slug_cache.get(&key) {
                if cached.is_some() {
                    resolved_slug = cached.clone();
                    break;
                }
                continue;
            }

            let found = if !shows_index.is_empty() {
                match_show_from_index(&shows_index, &candidate).map(|entry| entry.slug.clone())
            } else {
                resolve_show_slug_with_fallback(&client, &shows_index, &candidate, &mut guide_cache).await
            };

            candidate_slug_cache.insert(key, found.clone());
            if found.is_some() {
                resolved_slug = found;
                break;
            }
        }

        if let Some(slug) = resolved_slug {
            if let Some(guide) = get_or_fetch_guide(&client, &slug, &mut guide_cache).await {
                let is_supplemental = is_supplemental_name(&slug);
                let matched = match_video_to_guide(video, &guide, is_supplemental);
                results.insert(video.file_path.clone(), matched);
            }
        }
    }

    results
}

fn build_http_client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(12))
        .build()
}

async fn fetch_shows_index(client: &Client) -> Result<Vec<ShowEntry>, String> {
    let cache = SHOWS_CACHE.get_or_init(|| Mutex::new(None));

    if let Ok(guard) = cache.lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.fetched_at.elapsed() < SHOWS_CACHE_TTL && !entry.shows.is_empty() {
                return Ok(entry.shows.clone());
            }
        }
    }

    let url = format!("{ANIME_FILLER_LIST_BASE}/shows");
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("Failed to fetch AnimeFillerList shows index: {error}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "AnimeFillerList shows index returned HTTP {}",
            response.status()
        ));
    }

    let html = response
        .text()
        .await
        .map_err(|error| format!("Failed to read AnimeFillerList shows index body: {error}"))?;

    let shows = parse_shows_index_html(&html);
    if !shows.is_empty() {
        if let Ok(mut guard) = cache.lock() {
            *guard = Some(CachedShowsIndex {
                fetched_at: Instant::now(),
                shows: shows.clone(),
            });
        }
    }

    Ok(shows)
}

async fn resolve_show_slug_with_fallback(
    client: &Client,
    shows_index: &[ShowEntry],
    raw_title: &str,
    guide_cache: &mut HashMap<String, Option<ShowEpisodeGuide>>,
) -> Option<String> {
    if let Some(entry) = match_show_from_index(shows_index, raw_title) {
        return Some(entry.slug.clone());
    }

    let cleaned = clean_anime_title(raw_title);
    let slug = to_slug(&cleaned);
    if slug.len() < 3 || is_generic_folder_name(&cleaned) {
        return None;
    }

    // Fallback: probe direct URL https://www.animefillerlist.com/shows/<slug>
    if get_or_fetch_guide(client, &slug, guide_cache).await.is_some() {
        return Some(slug);
    }

    None
}

async fn get_or_fetch_guide(
    client: &Client,
    slug: &str,
    cache: &mut HashMap<String, Option<ShowEpisodeGuide>>,
) -> Option<ShowEpisodeGuide> {
    if let Some(cached) = cache.get(slug) {
        return cached.clone();
    }

    let fetched = fetch_show_episode_guide(client, slug).await.ok();
    cache.insert(slug.to_string(), fetched.clone());
    fetched
}

async fn fetch_show_episode_guide(
    client: &Client,
    slug: &str,
) -> Result<ShowEpisodeGuide, String> {
    let url = format!("{ANIME_FILLER_LIST_BASE}/shows/{slug}");
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("Failed to fetch {url}: {error}"))?;

    if !response.status().is_success() {
        return Err(format!("AnimeFillerList returned HTTP {} for {url}", response.status()));
    }

    let html = response
        .text()
        .await
        .map_err(|error| format!("Failed to read response body for {url}: {error}"))?;

    let guide = parse_episode_list_html(&html);
    if guide.by_number.is_empty() {
        return Err(format!("No episodes found on {url}"));
    }

    Ok(guide)
}

pub fn parse_shows_index_html(html: &str) -> Vec<ShowEntry> {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    let regex = LINK_RE.get_or_init(|| {
        Regex::new(r#"<li><a\s+href="/shows/([^"/?#]+)"[^>]*>([^<]+)</a></li>"#)
            .expect("shows link regex should compile")
    });

    let mut seen = HashSet::new();
    let mut entries = Vec::new();

    for captures in regex.captures_iter(html) {
        let slug = captures[1].trim().to_string();
        let raw_name = decode_html_entities(captures[2].trim());
        if slug.is_empty() || raw_name.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }

        let normalized_names = build_show_normalized_names(&raw_name, &slug);
        let is_supplemental = is_supplemental_name(&raw_name);

        entries.push(ShowEntry {
            slug,
            name: raw_name,
            normalized_names,
            is_supplemental,
        });
    }

    entries
}

pub fn parse_episode_list_html(html: &str) -> ShowEpisodeGuide {
    static ROW_RE: OnceLock<Regex> = OnceLock::new();
    static NUM_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static TYPE_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();

    let row_re = ROW_RE.get_or_init(|| {
        Regex::new(r#"(?s)<tr\b[^>]*>(.*?)</tr>"#).expect("row regex should compile")
    });
    let num_re = NUM_RE.get_or_init(|| {
        Regex::new(r#"(?s)<td\s+class="Number"[^>]*>(.*?)</td>"#)
            .expect("number cell regex should compile")
    });
    let title_re = TITLE_RE.get_or_init(|| {
        Regex::new(r#"(?s)<td\s+class="Title"[^>]*>(.*?)</td>"#)
            .expect("title cell regex should compile")
    });
    let type_re = TYPE_RE.get_or_init(|| {
        Regex::new(r#"(?s)<td\s+class="Type"[^>]*>(.*?)</td>"#)
            .expect("type cell regex should compile")
    });
    let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").expect("tag regex should compile"));

    let mut guide = ShowEpisodeGuide::default();

    for row_cap in row_re.captures_iter(html) {
        let row_html = &row_cap[1];
        let Some(num_cap) = num_re.captures(row_html) else {
            continue;
        };
        let Some(type_cap) = type_re.captures(row_html) else {
            continue;
        };

        let raw_num = tag_re.replace_all(&num_cap[1], "");
        let Ok(number) = raw_num.trim().parse::<i64>() else {
            continue;
        };

        let raw_type = decode_html_entities(tag_re.replace_all(&type_cap[1], "").trim());
        let Some(filler_type) = normalize_filler_type(&raw_type) else {
            continue;
        };

        let raw_title = title_re
            .captures(row_html)
            .map(|cap| decode_html_entities(tag_re.replace_all(&cap[1], "").trim()))
            .unwrap_or_default();
        let normalized_title = normalize_text(&raw_title);

        let entry = EpisodeGuideEntry {
            number,
            filler_type,
        };

        guide.by_number.insert(number, entry.clone());
        if normalized_title.len() >= 6 {
            guide.by_title.entry(normalized_title).or_insert(entry);
        }
    }

    guide
}

pub fn match_show_from_index<'a>(
    shows: &'a [ShowEntry],
    raw_query: &str,
) -> Option<&'a ShowEntry> {
    let cleaned = clean_anime_title(raw_query);
    let normalized_query = normalize_text(&cleaned);
    if normalized_query.len() < 2 || is_generic_folder_name(&normalized_query) {
        return None;
    }

    let canonical_query = apply_known_aliases(&normalized_query);
    let query_wants_supplemental = is_supplemental_name(raw_query);
    let query_tokens: Vec<&str> = canonical_query.split_whitespace().collect();

    let mut best_match: Option<(i32, &'a ShowEntry)> = None;

    for show in shows {
        let mut score: i32 = 0;

        for candidate_name in &show.normalized_names {
            if candidate_name.is_empty() {
                continue;
            }

            if *candidate_name == canonical_query || *candidate_name == normalized_query {
                score = score.max(1000);
                continue;
            }

            let candidate_tokens: Vec<&str> = candidate_name.split_whitespace().collect();

            // Allow whole-word prefix match when the show name has >= 2 words
            // (e.g. "detective conan remastered" -> "detective conan").
            // Prefer longer matching show names so "naruto shippuden ..." beats "naruto".
            if candidate_tokens.len() >= 2
                && query_tokens.len() > candidate_tokens.len()
                && query_tokens.starts_with(&candidate_tokens)
            {
                let prefix_score = 700 + (candidate_tokens.len() as i32 * 25);
                score = score.max(prefix_score);
                continue;
            }

            // Allow query as exact whole-word prefix of a longer show title when query has >= 2 words
            // and covers at least 75% of the show name's tokens (e.g. "boruto naruto next generations").
            if query_tokens.len() >= 2
                && candidate_tokens.len() > query_tokens.len()
                && candidate_tokens.starts_with(&query_tokens)
                && (query_tokens.len() * 4 >= candidate_tokens.len() * 3)
            {
                let score_val = 650 + (query_tokens.len() as i32 * 15);
                score = score.max(score_val);
            }
        }

        if score == 0 {
            continue;
        }

        if show.is_supplemental && !query_wants_supplemental {
            score -= 250;
        }

        if show.name.to_lowercase().contains("(definitive)")
            && !raw_query.to_lowercase().contains("definitive")
        {
            score -= 50;
        }

        if best_match
            .map(|(best_score, _)| score > best_score)
            .unwrap_or(true)
        {
            best_match = Some((score, show));
        }
    }

    best_match
        .filter(|(score, _)| *score >= 600)
        .map(|(_, entry)| entry)
}

fn match_video_to_guide(
    video: &FillerVideoInput,
    guide: &ShowEpisodeGuide,
    allow_supplemental: bool,
) -> FillerMatch {
    if !allow_supplemental && is_non_episode_extra(&video.file_name) {
        return FillerMatch {
            episode_number: None,
            is_filler: false,
            filler_type: None,
            matched_show: true,
        };
    }

    let episode_number = extract_episode_number(&video.file_name);

    if let Some(ep_num) = episode_number {
        if let Some(entry) = guide.by_number.get(&ep_num) {
            return FillerMatch {
                episode_number: Some(ep_num),
                is_filler: entry.filler_type == "filler",
                filler_type: Some(entry.filler_type.clone()),
                matched_show: true,
            };
        }
    }

    // Fallback: check if the video title contains a known episode title from the guide
    let normalized_video_title = normalize_text(&video.title);
    if normalized_video_title.len() >= 8 {
        if let Some(entry) = guide.by_title.get(&normalized_video_title) {
            return FillerMatch {
                episode_number: Some(entry.number),
                is_filler: entry.filler_type == "filler",
                filler_type: Some(entry.filler_type.clone()),
                matched_show: true,
            };
        }

        for (ep_title, entry) in &guide.by_title {
            if ep_title.len() >= 12 && normalized_video_title.contains(ep_title.as_str()) {
                return FillerMatch {
                    episode_number: Some(entry.number),
                    is_filler: entry.filler_type == "filler",
                    filler_type: Some(entry.filler_type.clone()),
                    matched_show: true,
                };
            }
        }
    }

    FillerMatch {
        episode_number,
        is_filler: false,
        filler_type: None,
        matched_show: true,
    }
}

pub fn extract_episode_number(file_name: &str) -> Option<i64> {
    let stem = Path::new(file_name)
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.to_string());

    let sanitized = strip_technical_tokens(&stem);

    // 1. Explicit SxxExx pattern (e.g. S01E06, S1E123)
    static SXXEXX_RE: OnceLock<Regex> = OnceLock::new();
    let sxxexx_re = SXXEXX_RE.get_or_init(|| {
        Regex::new(r"(?i)\bS\d{1,2}\s*E(\d{1,4})(?:v\d+)?\b").expect("sxxexx regex should compile")
    });
    if let Some(cap) = sxxexx_re.captures(&sanitized) {
        if let Some(num) = parse_valid_episode_number(&cap[1]) {
            return Some(num);
        }
    }

    // 2. Explicit "Episode 123", "Episode-123", "Ep. 123", "Ep123", "E123"
    static EXPLICIT_EP_RE: OnceLock<Regex> = OnceLock::new();
    let explicit_ep_re = EXPLICIT_EP_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\b(?:episode|eps?|ep)[\s.\-_]*|\bE)(\d{1,4})(?:v\d+)?\b")
            .expect("explicit ep regex should compile")
    });
    if let Some(cap) = explicit_ep_re.captures(&sanitized) {
        if let Some(num) = parse_valid_episode_number(&cap[1]) {
            return Some(num);
        }
    }

    // 3. Fansub standard: " - 006", " - 1024", " - 06v2", " - 011-012", "#06"
    static DASH_EP_RE: OnceLock<Regex> = OnceLock::new();
    let dash_ep_re = DASH_EP_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\s[-–—]\s+|#)(\d{1,4})(?:v\d+)?(?:\s|$|[-–—])")
            .expect("dash ep regex should compile")
    });
    if let Some(cap) = dash_ep_re.captures(&sanitized) {
        if let Some(num) = parse_valid_episode_number(&cap[1]) {
            return Some(num);
        }
    }

    // 3b. Number directly before title dash: "Detective Conan 006 - 24 Hours"
    static BEFORE_DASH_EP_RE: OnceLock<Regex> = OnceLock::new();
    let before_dash_ep_re = BEFORE_DASH_EP_RE.get_or_init(|| {
        Regex::new(r"(?i)\b(\d{1,4})(?:v\d+)?\s+[-–—]\s+")
            .expect("before dash ep regex should compile")
    });
    if let Some(cap) = before_dash_ep_re.captures(&sanitized) {
        if let Some(num) = parse_valid_episode_number(&cap[1]) {
            if !(1950..=2035).contains(&num) {
                return Some(num);
            }
        }
    }

    // 4. Leading episode number: "006", "06 - Valentine Murder Case", "1050.mp4"
    static LEADING_EP_RE: OnceLock<Regex> = OnceLock::new();
    let leading_ep_re = LEADING_EP_RE.get_or_init(|| {
        Regex::new(r"(?i)^\s*(\d{1,4})(?:v\d+)?(?:\s|$|[-–—])")
            .expect("leading ep regex should compile")
    });
    if let Some(cap) = leading_ep_re.captures(&sanitized) {
        if let Some(num) = parse_valid_episode_number(&cap[1]) {
            return Some(num);
        }
    }

    // 5. Fallback: last standalone non-year, non-season number in the sanitized stem
    // e.g. "Detective Conan 006" or "Detective Conan 1024 Sub Indo"
    static SEASON_PART_RE: OnceLock<Regex> = OnceLock::new();
    let season_part_re = SEASON_PART_RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:season|part|cour|vol(?:ume)?|batch|disc|cd)\s*\d+\b")
            .expect("season/part regex should compile")
    });
    let without_seasons = season_part_re.replace_all(&sanitized, " ");

    static STANDALONE_NUM_RE: OnceLock<Regex> = OnceLock::new();
    let standalone_num_re = STANDALONE_NUM_RE.get_or_init(|| {
        Regex::new(r"(?i)\b(\d{1,4})(?:v\d+)?\b").expect("standalone num regex should compile")
    });

    let mut fallback_candidates = Vec::new();
    for cap in standalone_num_re.captures_iter(&without_seasons) {
        if let Some(num) = parse_valid_episode_number(&cap[1]) {
            if !(1950..=2035).contains(&num) {
                fallback_candidates.push(num);
            }
        }
    }

    fallback_candidates.last().copied()
}

fn parse_valid_episode_number(raw: &str) -> Option<i64> {
    let parsed = raw.parse::<i64>().ok()?;
    if parsed > 0 && parsed <= 5000 {
        Some(parsed)
    } else {
        None
    }
}

fn strip_technical_tokens(input: &str) -> String {
    static BRACKET_RE: OnceLock<Regex> = OnceLock::new();
    static PAREN_TECH_RE: OnceLock<Regex> = OnceLock::new();
    static TECH_TOKEN_RE: OnceLock<Regex> = OnceLock::new();

    let bracket_re = BRACKET_RE.get_or_init(|| {
        Regex::new(r"\[[^\]]*\]").expect("bracket regex should compile")
    });
    let paren_tech_re = PAREN_TECH_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\((?:[^)]*(?:1080p|720p|480p|576p|2160p|4k|x264|x265|h\.?264|h\.?265|hevc|av1|10bit|8bit|aac|flac|opus|webrip|web-dl|bdrip|bluray|bd|dvd|sub|dub|dual|multi|remaster|uncensored)[^)]*|\s*(?:19|20)\d{2}\s*)\)",
        )
        .expect("paren tech regex should compile")
    });
    let tech_token_re = TECH_TOKEN_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:1920x1080|1280x720|3840x2160|2160p|1080p|720p|576p|480p|360p|4k|x264|x265|h\.?264|h\.?265|hevc|av1|10bit|8bit|hi10p?|aac\d*(?:\.\d)?|ac3|eac3|dts|flac|opus|mp3|5\.1|2\.0|7\.1|ddp\d(?:\.\d)?|web-?dl|webrip|bdrip|blu-?ray|dvdrip|hdtv)\b",
        )
        .expect("tech token regex should compile")
    });

    let no_brackets = bracket_re.replace_all(input, " ");
    let no_paren_tech = paren_tech_re.replace_all(&no_brackets, " ");
    let spaced = no_paren_tech.replace(['_', '.'], " ");
    let no_tech = tech_token_re.replace_all(&spaced, " ");

    no_tech.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_video_anime_candidates(root_path: &Path, video: &FillerVideoInput) -> Vec<String> {
    let mut candidates = Vec::new();
    let video_path = Path::new(&video.file_path);

    // 1. Subfolder names between root_path and the video file
    if let Ok(relative) = video_path.strip_prefix(root_path) {
        if let Some(parent) = relative.parent() {
            for component in parent.components() {
                let name = component.as_os_str().to_string_lossy().to_string();
                let cleaned = clean_anime_title(&name);
                if !cleaned.is_empty() && !is_generic_folder_name(&cleaned) {
                    candidates.push(cleaned);
                }
            }
        }
    }

    // 2. Prefix from filename before episode marker
    if let Some(prefix) = extract_title_prefix_from_filename(&video.file_name) {
        let cleaned = clean_anime_title(&prefix);
        if !cleaned.is_empty() && !is_generic_folder_name(&cleaned) {
            candidates.push(cleaned);
        }
    }

    candidates
}

fn extract_title_prefix_from_filename(file_name: &str) -> Option<String> {
    let stem = Path::new(file_name)
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.to_string());
    let sanitized = strip_technical_tokens(&stem);

    static SPLIT_EP_RE: OnceLock<Regex> = OnceLock::new();
    let split_ep_re = SPLIT_EP_RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:\s[-–—]\s*\d{1,4}\b|\bS\d{1,2}\s*E\d{1,4}\b|\b(?:episode|eps?|ep)\s*\.?\s*\d{1,4}\b|\bE\d{1,4}\b|#\d{1,4}\b)",
        )
        .expect("split ep regex should compile")
    });

    let prefix = if let Some(mat) = split_ep_re.find(&sanitized) {
        sanitized[..mat.start()].trim()
    } else {
        // Strip trailing standalone episode number
        static TRAILING_NUM_RE: OnceLock<Regex> = OnceLock::new();
        let trailing_num_re = TRAILING_NUM_RE.get_or_init(|| {
            Regex::new(r"(?i)\s+\d{1,4}(?:v\d+)?(?:\s+.*)?$")
                .expect("trailing num regex should compile")
        });
        let trimmed = trailing_num_re.replace(&sanitized, "");
        return Some(trimmed.trim().to_string()).filter(|value| value.len() >= 3);
    };

    if prefix.len() >= 3 {
        Some(prefix.to_string())
    } else {
        None
    }
}

pub fn clean_anime_title(raw: &str) -> String {
    static BRACKET_RE: OnceLock<Regex> = OnceLock::new();
    static YEAR_PAREN_RE: OnceLock<Regex> = OnceLock::new();
    static SUFFIX_RE: OnceLock<Regex> = OnceLock::new();

    let bracket_re = BRACKET_RE.get_or_init(|| {
        Regex::new(r"\[[^\]]*\]|\{[^}]*\}").expect("bracket regex should compile")
    });
    let year_paren_re = YEAR_PAREN_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\(\s*(?:(?:19|20)\d{2}(?:\s*-\s*(?:(?:19|20)\d{2}|ongoing|present))?|tv|bd|bluray|dvd|sub|dub|sub\s*indo|eng\s*sub|batch|complete|1080p|720p|480p|uncensored|remastered)\s*\)",
        )
        .expect("year paren regex should compile")
    });
    let suffix_re = SUFFIX_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:sub\s*indo|eng\s*sub|dual\s*audio|multi\s*sub|batch|complete|ongoing|1080p|720p|480p|2160p|4k|bdrip|bluray|blu-?ray|web-?dl|webrip|x264|x265|hevc|10bit|8bit|remastered|uncensored|episodes?\s*\d+\s*[-–—]\s*\d+|\d{1,4}\s*[-–—]\s*\d{1,4}|season\s*\d+|s\d{1,2})\b",
        )
        .expect("suffix regex should compile")
    });

    let without_brackets = bracket_re.replace_all(raw, " ");
    let without_year_parens = year_paren_re.replace_all(&without_brackets, " ");
    let spaced = without_year_parens.replace(['_', '.'], " ");
    let without_suffixes = suffix_re.replace_all(&spaced, " ");

    without_suffixes
        .trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, '-' | '–' | '—' | ':' | '|'))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn build_show_normalized_names(display_name: &str, slug: &str) -> Vec<String> {
    let mut names = Vec::new();
    let full = normalize_text(display_name);
    if !full.is_empty() {
        names.push(full);
    }

    if let Some(open_idx) = display_name.find('(') {
        let main_part = normalize_text(&display_name[..open_idx]);
        if !main_part.is_empty() && !names.contains(&main_part) {
            names.push(main_part);
        }

        if let Some(close_idx) = display_name[open_idx + 1..].find(')') {
            let alias = normalize_text(&display_name[open_idx + 1..open_idx + 1 + close_idx]);
            if !alias.is_empty()
                && alias != "definitive"
                && !names.contains(&alias)
            {
                names.push(alias);
            }
        }
    }

    let slug_words = normalize_text(&slug.replace('-', " "));
    if !slug_words.is_empty() && !names.contains(&slug_words) {
        names.push(slug_words);
    }

    names
}

fn apply_known_aliases(normalized: &str) -> String {
    match normalized {
        "case closed" | "meitantei conan" => "detective conan".to_string(),
        "shingeki no kyojin" => "attack on titan".to_string(),
        "boku no hero academia" => "my hero academia".to_string(),
        "kimetsu no yaiba" => "demon slayer".to_string(),
        "naruto shippuuden" => "naruto shippuden".to_string(),
        "hagane no renkinjutsushi" => "fullmetal alchemist".to_string(),
        "hagane no renkinjutsushi brotherhood" => "fullmetal alchemist brotherhood".to_string(),
        "ansatsu kyoushitsu" => "assassination classroom".to_string(),
        "nanatsu no taizai" => "the seven deadly sins".to_string(),
        "shokugeki no souma" | "shokugeki no soma" => "food wars".to_string(),
        "kuroko no basuke" => "kurokos basketball".to_string(),
        "yakusoku no neverland" => "the promised neverland".to_string(),
        "tensei shitara slime datta ken" => "that time i got reincarnated as a slime".to_string(),
        "tate no yuusha no nariagari" => "the rising of the shield hero".to_string(),
        "kaguya sama love is war" => "kaguya sama love is war".to_string(),
        _ => normalized.to_string(),
    }
}

fn normalize_text(input: &str) -> String {
    let decoded = decode_html_entities(input).to_lowercase();
    let replaced = decoded.replace('&', " and ").replace(['\'', '’'], "");
    let mut out = String::with_capacity(replaced.len());
    let mut prev_space = true;

    for ch in replaced.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }

    out.trim().to_string()
}

fn to_slug(input: &str) -> String {
    normalize_text(input).replace(' ', "-")
}

fn normalize_filler_type(raw: &str) -> Option<String> {
    let lower = raw.trim().to_lowercase();
    if lower == "filler" {
        Some("filler".to_string())
    } else if lower.contains("mixed") {
        Some("mixed".to_string())
    } else if lower.contains("manga") {
        Some("manga_canon".to_string())
    } else if lower.contains("anime") && lower.contains("canon") {
        Some("anime_canon".to_string())
    } else if lower.contains("canon") {
        Some("manga_canon".to_string())
    } else {
        None
    }
}

fn is_supplemental_name(raw: &str) -> bool {
    let lower = raw.to_lowercase();
    let tokens: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();

    tokens
        .iter()
        .any(|token| matches!(*token, "film" | "films" | "movie" | "movies" | "ova" | "ovas" | "special" | "specials"))
}

fn is_non_episode_extra(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    static EXTRA_RE: OnceLock<Regex> = OnceLock::new();
    let extra_re = EXTRA_RE.get_or_init(|| {
        Regex::new(r"\b(?:movie|film|ova|oad|ncop|nced|opening|ending|trailer|preview|pv|cm|menu|creditless)\b")
            .expect("extra regex should compile")
    });

    extra_re.is_match(&lower)
}

fn is_generic_folder_name(cleaned: &str) -> bool {
    let lower = normalize_text(cleaned);
    if lower.is_empty() {
        return true;
    }

    if matches!(
        lower.as_str(),
        "anime"
            | "animes"
            | "video"
            | "videos"
            | "movie"
            | "movies"
            | "film"
            | "films"
            | "downloads"
            | "download"
            | "media"
            | "library"
            | "series"
            | "shows"
            | "tv"
            | "tv shows"
            | "episodes"
            | "eps"
            | "batch"
            | "ovas"
            | "ova"
            | "specials"
            | "special"
            | "extras"
            | "extra"
            | "bonus"
            | "new folder"
            | "completed"
            | "watching"
            | "sub"
            | "dub"
            | "raw"
    ) {
        return true;
    }

    static GENERIC_SUB_RE: OnceLock<Regex> = OnceLock::new();
    let generic_sub_re = GENERIC_SUB_RE.get_or_init(|| {
        Regex::new(r"^(?:season|s|part|cour|arc|vol|volume|disc|cd|ep|eps|episodes)\s*\d+(?:\s+\d+)?$")
            .expect("generic subfolder regex should compile")
    });

    generic_sub_re.is_match(&lower)
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_episode_list_table_rows() {
        let html = r#"
        <table class="EpisodeList">
        <tbody>
          <tr class="manga_canon odd" id="eps-1"><td class="Number">1</td><td class="Title"><a href="/shows/detective-conan/roller-coaster">The Roller Coaster Murder Case</a></td><td class="Type"><span>Manga Canon</span></td><td class="Date">1996-01-08</td></tr>
          <tr class="filler even" id="eps-6"><td class="Number">6</td><td class="Title"><a href="/shows/detective-conan/valentine">Valentine Murder Case</a></td><td class="Type"><span>Filler</span></td><td class="Date">1996-02-12</td></tr>
          <tr class="mixed_canon/filler odd" id="eps-7"><td class="Number">7</td><td class="Title"><a href="/shows/naruto/test">Company President&#039;s Daughter</a></td><td class="Type"><span>Mixed Canon/Filler</span></td><td class="Date">1996-02-19</td></tr>
          <tr class="anime_canon even" id="eps-8"><td class="Number">8</td><td class="Title"><a href="/shows/boruto/test">Anime Original Arc</a></td><td class="Type"><span>Anime Canon</span></td><td class="Date">1996-02-26</td></tr>
        </tbody>
        </table>
        "#;

        let guide = parse_episode_list_html(html);
        assert_eq!(guide.by_number.len(), 4);
        assert_eq!(guide.by_number[&1].filler_type, "manga_canon");
        assert_eq!(guide.by_number[&6].filler_type, "filler");
        assert_eq!(guide.by_number[&7].filler_type, "mixed");
        assert!(guide.by_title.contains_key("company presidents daughter"));
        assert_eq!(guide.by_number[&8].filler_type, "anime_canon");
    }

    #[test]
    fn parses_shows_index_and_matches_titles_safely() {
        let html = r#"
        <ul>
          <li><a href="/shows/detective-conan">Detective Conan</a></li>
          <li><a href="/shows/attack-titan">Attack on Titan (Shingeki no Kyojin)</a></li>
          <li><a href="/shows/naruto">Naruto</a></li>
          <li><a href="/shows/naruto-shippuden">Naruto Shippuden</a></li>
          <li><a href="/shows/bleach">BLEACH</a></li>
          <li><a href="/shows/bleach-films">Bleach Films</a></li>
          <li><a href="/shows/another">Another</a></li>
        </ul>
        "#;

        let shows = parse_shows_index_html(html);
        assert_eq!(
            match_show_from_index(&shows, "Detective Conan (1996) [1080p]").map(|s| s.slug.as_str()),
            Some("detective-conan")
        );
        assert_eq!(
            match_show_from_index(&shows, "Case Closed").map(|s| s.slug.as_str()),
            Some("detective-conan")
        );
        assert_eq!(
            match_show_from_index(&shows, "Detective_Conan_Sub_Indo_001-1000").map(|s| s.slug.as_str()),
            Some("detective-conan")
        );
        assert_eq!(
            match_show_from_index(&shows, "Shingeki no Kyojin").map(|s| s.slug.as_str()),
            Some("attack-titan")
        );
        assert_eq!(
            match_show_from_index(&shows, "Naruto Shippuden [Batch]").map(|s| s.slug.as_str()),
            Some("naruto-shippuden")
        );
        assert_eq!(
            match_show_from_index(&shows, "Bleach").map(|s| s.slug.as_str()),
            Some("bleach")
        );
        assert_eq!(match_show_from_index(&shows, "Another Folder"), None);
        assert_eq!(match_show_from_index(&shows, "Downloads"), None);
    }

    #[test]
    fn extracts_episode_numbers_from_common_anime_filenames() {
        assert_eq!(
            extract_episode_number("[SubsPlease] Detective Conan - 006 (1080p) [F3A1B2C3].mkv"),
            Some(6)
        );
        assert_eq!(
            extract_episode_number("[AnimeIndo] Detective Conan - 1024 [720p].mp4"),
            Some(1024)
        );
        assert_eq!(
            extract_episode_number("Detective Conan - 06v2 (1080p x265 10bit).mkv"),
            Some(6)
        );
        assert_eq!(
            extract_episode_number("Detective.Conan.S01E06.1080p.WEBRip.x264.mkv"),
            Some(6)
        );
        assert_eq!(
            extract_episode_number("Detective Conan Episode 6 - Valentine Murder Case.mp4"),
            Some(6)
        );
        assert_eq!(
            extract_episode_number("Detective Conan Ep. 123.mkv"),
            Some(123)
        );
        assert_eq!(
            extract_episode_number("Detective Conan (1996) - 006 [1080p].mkv"),
            Some(6)
        );
        assert_eq!(extract_episode_number("006 - Valentine Murder Case.mkv"), Some(6));
        assert_eq!(extract_episode_number("006.mkv"), Some(6));
        assert_eq!(extract_episode_number("Detective Conan 006.mp4"), Some(6));
        assert_eq!(extract_episode_number("86 Eighty-Six - 05 [1080p].mkv"), Some(5));
        assert_eq!(extract_episode_number("Mob Psycho 100 - 03.mkv"), Some(3));
    }

    #[test]
    fn ignores_movies_and_openings_for_tv_episode_matching() {
        let html = r#"
        <table class="EpisodeList"><tbody>
          <tr class="filler even" id="eps-6"><td class="Number">6</td><td class="Title"><a href="/shows/detective-conan/valentine">Valentine Murder Case</a></td><td class="Type"><span>Filler</span></td></tr>
        </tbody></table>
        "#;
        let guide = parse_episode_list_html(html);

        let movie = FillerVideoInput {
            file_path: "D:/Anime/Detective Conan/Detective Conan Movie 06.mkv".to_string(),
            file_name: "Detective Conan Movie 06.mkv".to_string(),
            title: "Detective Conan Movie 06".to_string(),
        };
        let ep6 = FillerVideoInput {
            file_path: "D:/Anime/Detective Conan/[SubsPlease] Detective Conan - 006 (1080p).mkv".to_string(),
            file_name: "[SubsPlease] Detective Conan - 006 (1080p).mkv".to_string(),
            title: "[SubsPlease] Detective Conan - 006 (1080p)".to_string(),
        };

        let movie_match = match_video_to_guide(&movie, &guide, false);
        assert!(!movie_match.is_filler);
        assert_eq!(movie_match.filler_type, None);

        let ep6_match = match_video_to_guide(&ep6, &guide, false);
        assert!(ep6_match.is_filler);
        assert_eq!(ep6_match.episode_number, Some(6));
        assert_eq!(ep6_match.filler_type.as_deref(), Some("filler"));
    }

    #[test]
    #[ignore = "hits live animefillerlist.com"]
    fn live_resolves_detective_conan_filler_flags() {
        let inputs = vec![
            FillerVideoInput {
                file_path: "D:/Anime/Detective Conan/[SubsPlease] Detective Conan - 001 (1080p).mkv"
                    .to_string(),
                file_name: "[SubsPlease] Detective Conan - 001 (1080p).mkv".to_string(),
                title: "[SubsPlease] Detective Conan - 001 (1080p)".to_string(),
            },
            FillerVideoInput {
                file_path: "D:/Anime/Detective Conan/[SubsPlease] Detective Conan - 006 (1080p).mkv"
                    .to_string(),
                file_name: "[SubsPlease] Detective Conan - 006 (1080p).mkv".to_string(),
                title: "[SubsPlease] Detective Conan - 006 (1080p)".to_string(),
            },
        ];

        let results = tauri::async_runtime::block_on(resolve_filler_flags(
            "D:/Anime/Detective Conan",
            "Detective Conan",
            &inputs,
        ));

        let ep1 = &results[&inputs[0].file_path];
        assert!(ep1.matched_show);
        assert!(!ep1.is_filler);
        assert_eq!(ep1.episode_number, Some(1));
        assert_eq!(ep1.filler_type.as_deref(), Some("manga_canon"));

        let ep6 = &results[&inputs[1].file_path];
        assert!(ep6.matched_show);
        assert!(ep6.is_filler);
        assert_eq!(ep6.episode_number, Some(6));
        assert_eq!(ep6.filler_type.as_deref(), Some("filler"));
    }
}
