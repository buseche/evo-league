//! Index of football-logos.cc teams built from its image sitemap (one gzip file, ~140 KB, one
//! request): page URL, 700px asset URL and display name per team. There is no search API, so
//! this is the whole catalogue; it is cached in memory and refreshed once a day.
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use super::fetch::{FetchError, Fetcher};
use super::matching::normalize;
use super::url::AllowedUrl;

pub const SITEMAP_URL: &str = "https://football-logos.cc/image-sitemap.xml.gz";
const MAX_GZ_BYTES: usize = 5 * 1024 * 1024;
const MAX_XML_BYTES: u64 = 24 * 1024 * 1024;
const TTL: Duration = Duration::from_secs(24 * 3600);
/// A failed refresh is not retried for this long, so a down site is not hammered per request.
const FAILURE_BACKOFF: Duration = Duration::from_secs(60);
/// Pages that are leagues or competitions, not teams.
const NON_TEAM_WORDS: &[&str] = &["league", "division", "cup", "championship", "trophy"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Club,
    National,
}

#[derive(Debug, Clone)]
pub struct IndexEntry {
    pub name: String,
    pub kind: EntryKind,
    pub source_url: String,
    pub asset_url: String,
    pub tokens: Vec<String>,
}

#[derive(Debug, Default)]
pub struct TeamIndex {
    pub entries: Vec<IndexEntry>,
    by_page: HashMap<String, usize>,
}

impl TeamIndex {
    pub fn from_entries(entries: Vec<IndexEntry>) -> Self {
        let by_page = entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.source_url.clone(), i))
            .collect();
        Self { entries, by_page }
    }

    pub fn find_by_page(&self, page_url: &str) -> Option<&IndexEntry> {
        self.by_page.get(page_url).map(|i| &self.entries[*i])
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn tag<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&format!("</{name}>"))? + start;
    Some(block[start..end].trim())
}

/// The plain logo is the 700px image without a `--variant` suffix (white, unofficial, ...).
fn plain_logo(block: &str) -> Option<(&str, &str)> {
    for image in block.split("<image:image>").skip(1) {
        let loc = tag(image, "image:loc")?;
        let file = loc.rsplit('/').next().unwrap_or("");
        if loc.contains("/700x700/") && !file.contains("--") {
            return Some((loc, tag(image, "image:title").unwrap_or("")));
        }
    }
    None
}

fn entry_of(block: &str) -> Option<IndexEntry> {
    let page = AllowedUrl::parse(tag(block, "loc")?).ok()?;
    let mut segments = page
        .as_str()
        .strip_prefix("https://football-logos.cc/")?
        .split('/');
    let (country, slug, rest) = (segments.next()?, segments.next()?, segments.next());
    // Exactly /{country}/{slug}/ ; deeper paths are logo-history pages, `tournaments` is not a country.
    if country.is_empty() || slug.is_empty() || rest != Some("") || segments.next().is_some() {
        return None;
    }
    if country == "tournaments" {
        return None;
    }
    let (asset, title) = plain_logo(block)?;
    let asset = AllowedUrl::parse(asset).ok().filter(AllowedUrl::is_asset)?;
    let title = decode_entities(title);
    let name = title
        .strip_suffix(" Logo")
        .unwrap_or(&title)
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }
    let kind = if slug.ends_with("-national-team") {
        EntryKind::National
    } else {
        EntryKind::Club
    };
    let tokens = normalize(&name, kind == EntryKind::National);
    if kind == EntryKind::Club && tokens.iter().any(|t| NON_TEAM_WORDS.contains(&t.as_str())) {
        return None;
    }
    Some(IndexEntry {
        name,
        kind,
        source_url: page.as_str().to_string(),
        asset_url: asset.as_str().to_string(),
        tokens,
    })
}

pub fn parse_image_sitemap(xml: &str) -> TeamIndex {
    let entries = xml
        .split("<url>")
        .skip(1)
        .filter_map(|b| b.split("</url>").next())
        .filter_map(entry_of)
        .collect();
    TeamIndex::from_entries(entries)
}

pub fn gunzip_capped(gz: &[u8]) -> Result<String, IndexError> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(gz)
        .take(MAX_XML_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|_| IndexError::Malformed)?;
    if out.len() as u64 > MAX_XML_BYTES {
        return Err(IndexError::Malformed);
    }
    String::from_utf8(out).map_err(|_| IndexError::Malformed)
}

#[derive(Debug, PartialEq, Eq)]
pub enum IndexError {
    Unavailable,
    Malformed,
}

impl From<FetchError> for IndexError {
    fn from(_: FetchError) -> Self {
        Self::Unavailable
    }
}

struct Slot {
    index: Option<(Instant, Arc<TeamIndex>)>,
    failed_at: Option<Instant>,
}

pub struct IndexCache {
    slot: Mutex<Slot>,
    ttl: Duration,
}

impl IndexCache {
    pub fn new() -> Self {
        Self::with_ttl(TTL)
    }

    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            slot: Mutex::new(Slot {
                index: None,
                failed_at: None,
            }),
            ttl,
        }
    }

    /// The mutex is held across the download on purpose: concurrent admins wait for one fetch
    /// instead of each hitting the site. A stale index is served if the refresh fails.
    pub async fn get(&self, fetcher: &dyn Fetcher) -> Result<Arc<TeamIndex>, IndexError> {
        let mut slot = self.slot.lock().await;
        if let Some((at, idx)) = &slot.index {
            if at.elapsed() < self.ttl {
                return Ok(idx.clone());
            }
        }
        let recently_failed = slot
            .failed_at
            .is_some_and(|t| t.elapsed() < FAILURE_BACKOFF);
        if !recently_failed {
            match Self::download(fetcher).await {
                Ok(idx) => {
                    let idx = Arc::new(idx);
                    slot.index = Some((Instant::now(), idx.clone()));
                    slot.failed_at = None;
                    return Ok(idx);
                }
                Err(e) => {
                    tracing::warn!(error = ?e, "refreshing the emblem index failed");
                    slot.failed_at = Some(Instant::now());
                }
            }
        }
        slot.index
            .as_ref()
            .map(|(_, idx)| idx.clone())
            .ok_or(IndexError::Unavailable)
    }

    async fn download(fetcher: &dyn Fetcher) -> Result<TeamIndex, IndexError> {
        let url = AllowedUrl::parse(SITEMAP_URL).map_err(|_| IndexError::Malformed)?;
        let gz = fetcher.get(&url, MAX_GZ_BYTES).await?;
        let xml = gunzip_capped(&gz)?;
        let idx = parse_image_sitemap(&xml);
        if idx.entries.is_empty() {
            return Err(IndexError::Malformed);
        }
        Ok(idx)
    }
}

impl Default for IndexCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
pub mod test_support {
    use std::io::Write;

    pub const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
  <url>
    <loc>https://football-logos.cc/tournaments/uefa-champions-league/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/tournaments/700x700/uefa-champions-league.c16cec3d.png</image:loc><image:title>UEFA Champions League Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/spain/real-madrid/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/spain/700x700/real-madrid--white.1111aaaa.png</image:loc><image:title>Real Madrid white Logo</image:title></image:image>
    <image:image><image:loc>https://assets.football-logos.cc/logos/spain/700x700/real-madrid.81d3d699.png</image:loc><image:title>Real Madrid Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/spain/atletico-madrid/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/spain/700x700/atletico-madrid.2bb560a3.png</image:loc><image:title>Atletico Madrid Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/spain/real-madrid/logo-history/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/spain/1500x1500/real-madrid--1902-1908.a5aec5a3.png</image:loc><image:title>Real Madrid historical logo (1902-1908)</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/spain/laliga/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/spain/700x700/laliga.aaaaaaaa.png</image:loc><image:title>LaLiga Division Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/argentina/argentina-national-team/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/argentina/700x700/argentina-national-team.83b3320e.png</image:loc><image:title>Argentina National Team Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/argentina/river-plate/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/argentina/700x700/river-plate.cccccccc.png</image:loc><image:title>Estudiantes &amp; Co&apos;s Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://evil.com/spain/fake/</loc>
    <image:image><image:loc>https://evil.com/logos/spain/700x700/fake.dddddddd.png</image:loc><image:title>Fake Logo</image:title></image:image>
  </url>
  <url>
    <loc>https://football-logos.cc/fifa/</loc>
    <image:image><image:loc>https://assets.football-logos.cc/logos/fifa/700x700/fifa.f4b95618.png</image:loc><image:title>FIFA Logo</image:title></image:image>
  </url>
</urlset>"#;

    pub fn gzip(s: &str) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(s.as_bytes()).unwrap();
        e.finish().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{gzip, SAMPLE};
    use super::*;
    use crate::emblems::fetch::test_support::StubTransport;
    use crate::emblems::fetch::SafeFetcher;

    #[test]
    fn parses_team_pages_only() {
        let idx = parse_image_sitemap(SAMPLE);
        let names: Vec<&str> = idx.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Real Madrid",
                "Atletico Madrid",
                "Argentina National Team",
                "Estudiantes & Co's"
            ]
        );
    }

    #[test]
    fn picks_the_plain_700px_logo_and_classifies_kind() {
        let idx = parse_image_sitemap(SAMPLE);
        let rm = idx
            .find_by_page("https://football-logos.cc/spain/real-madrid/")
            .unwrap();
        assert!(rm.asset_url.ends_with("/real-madrid.81d3d699.png"));
        assert_eq!(rm.kind, EntryKind::Club);
        let ar = idx
            .find_by_page("https://football-logos.cc/argentina/argentina-national-team/")
            .unwrap();
        assert_eq!(ar.kind, EntryKind::National);
        assert_eq!(ar.tokens, ["argentina"]);
        assert!(idx.find_by_page("https://evil.com/spain/fake/").is_none());
    }

    #[test]
    fn gunzip_rejects_garbage() {
        assert!(gunzip_capped(b"not gzip").is_err());
        assert_eq!(gunzip_capped(&gzip("abc")).unwrap(), "abc");
    }

    fn cache_fetcher(body: &[u8]) -> SafeFetcher<StubTransport> {
        SafeFetcher::new(StubTransport::default().ok(SITEMAP_URL, body))
    }

    #[tokio::test]
    async fn cache_downloads_once_within_the_ttl() {
        let f = cache_fetcher(&gzip(SAMPLE));
        let cache = IndexCache::new();
        assert_eq!(cache.get(&f).await.unwrap().entries.len(), 4);
        assert_eq!(cache.get(&f).await.unwrap().entries.len(), 4);
        assert_eq!(f.calls(), 1);
    }

    #[tokio::test]
    async fn expired_cache_refreshes_and_falls_back_to_the_stale_copy_on_failure() {
        let f = cache_fetcher(&gzip(SAMPLE));
        let cache = IndexCache::with_ttl(Duration::ZERO);
        cache.get(&f).await.unwrap();
        cache.get(&f).await.unwrap();
        assert_eq!(f.calls(), 2);
        let broken = cache_fetcher(b"junk");
        assert_eq!(cache.get(&broken).await.unwrap().entries.len(), 4);
    }

    #[tokio::test]
    async fn a_failed_first_download_is_unavailable_and_backs_off() {
        let broken = cache_fetcher(b"junk");
        let cache = IndexCache::new();
        assert!(cache.get(&broken).await.is_err());
        assert!(cache.get(&broken).await.is_err());
        assert_eq!(broken.calls(), 1);
    }
}
