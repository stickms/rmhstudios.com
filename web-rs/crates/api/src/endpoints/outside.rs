//! Endpoints that ask somebody else: link previews (`/api/unfurl`, `/api/oembed`, with the dead links of
//! `lib/posts-plus/link-rescue.server.ts`), the image proxy, the Spotify search and Discord's code exchange.
//!
//! An address a member gave is asked only through `safe_fetch`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, Request, header};
use http_body_util::Full;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use url::Url;

use crate::App;
use crate::cache::{Keep, Lru};
use crate::discord::{self, ExchangeError, Flights};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::outbound;
use crate::picture::{self, Format, Want};
use crate::reply::Reply;
use crate::safe_fetch::{self, Fetched, Options, Refused};
use crate::unfurl::{self, Meta};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/unfurl", preview).for_whom(Who::Anybody).limit(Limit::new("unfurl", 30.0, 60_000)),
        endpoint(Method::GET, "/api/oembed", oembed)
            .for_whom(Who::Unasked)
            .limit(Limit::new("oembed", 120.0, 60_000).saying("Rate limited")),
        endpoint(Method::GET, "/api/image-proxy", image_proxy).for_whom(Who::Unasked).limit(Limit::new(
            "image-proxy",
            60.0,
            60_000,
        )),
        endpoint(Method::GET, "/api/spotify/search", spotify_search).limit(Limit::new("spotify-search", 30.0, 60_000)),
        endpoint(Method::POST, "/api/discord/token", discord_token).for_whom(Who::Unasked).limit(Limit::new(
            "discord-token",
            10.0,
            60_000,
        )),
    ]
}

fn headers(of: &[(header::HeaderName, &'static str)]) -> HeaderMap {
    of.iter().map(|(name, value)| (name.clone(), HeaderValue::from_static(value))).collect()
}

fn kept_by_all(reply: Reply, control: &str) -> Reply {
    reply.header(header::CACHE_CONTROL, control)
}

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

/* ── /api/unfurl ─────────────────────────────────────────────────────────── */

struct Link(String);

impl Input for Link {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("url", 1..=2048)?.map(|url| Link(url.to_owned())).ok_or(Invalid::Query)
    }
}

async fn preview(ctx: Ctx, Link(url): Link) -> Result<Reply, Fail> {
    match unfurl::unfurl(&ctx.app, &url).await {
        Err(unfurl::Failed::Disallowed) => Ok(Reply::error(400, "Disallowed URL")),
        Err(unfurl::Failed::Broke(why)) => Err(Fail::broke(why)),
        Ok(None) => Ok(Reply::error(404, "No preview available")),
        Ok(Some(found)) => Ok(kept_by_all(Reply::json(&found)?, "public, max-age=86400, stale-while-revalidate=86400")),
    }
}

/* ── /api/oembed ─────────────────────────────────────────────────────────── */

const DAY_CONTROL: &str = "public, max-age=86400, stale-while-revalidate=86400";
/// Only the head of a document is wanted.
const HEAD_BYTES: usize = 512 * 1024;
const OEMBED_BYTES: usize = 64 * 1024;
const TENOR_BYTES: usize = 256 * 1024;
const BOT: &str = "Mozilla/5.0 (compatible; RmhBot/1.0)";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
    /// The site's icon: the card's picture when the page has none.
    icon: Option<String>,
    site_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Archived {
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
    icon: Option<String>,
    site_name: String,
    archived_url: String,
    archived_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gif {
    gif_url: String,
    video_url: Option<String>,
}

async fn oembed(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let kind = query.first("type").filter(|t| !t.is_empty()).unwrap_or("tenor");
    let Some(url) = query.first("url").filter(|url| !url.is_empty()) else {
        return Ok(Reply::error(400, "Missing url parameter"));
    };
    if js::len(url) > 2048 {
        return Ok(Reply::error(400, "URL too long"));
    }
    let Ok(parsed) = Url::parse(url) else { return Ok(Reply::error(400, "Invalid URL")) };
    match kind {
        "tenor" => tenor(url).await,
        // Whatever breaks here, Node answers 502.
        "og" => match open_graph(&ctx.app, url, parsed).await {
            Err(Fail::Broke(broke)) => {
                eprintln!("[oembed] {}", broke.why);
                Ok(Reply::error(502, "Fetch failed"))
            }
            done => done,
        },
        _ => Ok(Reply::error(400, "Invalid type parameter")),
    }
}

async fn tenor(url: &str) -> Result<Reply, Fail> {
    let options = Options {
        headers: headers(&[(header::USER_AGENT, BOT)]),
        allowed_hosts: Some(&["tenor.com"]),
        ..Options::default()
    };
    let page = match safe_fetch::fetch(url, options).await {
        Ok(page) => page,
        Err(Refused::Ssrf(_)) => return Ok(Reply::error(400, "Disallowed URL")),
        Err(_) => return Ok(Reply::error(502, "Fetch failed")),
    };
    if !page.status.is_success() {
        return Ok(Reply::error(502, "Failed to fetch page"));
    }
    let Ok(html) = unfurl::read_capped(page, TENOR_BYTES).await else { return Ok(Reply::error(502, "Fetch failed")) };
    let Some(gif_url) = tag_content(&html, "og:image") else { return Ok(Reply::error(404, "No media found")) };
    let found = Gif { gif_url, video_url: tag_content(&html, "og:video") };
    Ok(kept_by_all(Reply::json(&found)?, DAY_CONTROL))
}

/// The two expressions Node reads a Tenor page with: `<meta\s[^>]*property="P"\s[^>]*content="([^"]+)"`, and else
/// `<meta\s[^>]*content="([^"]+)"[^>]*property="P"`.
fn tag_content(html: &str, property: &str) -> Option<String> {
    let property = format!("property=\"{property}\"");
    const CONTENT: &str = "content=\"";
    // The value of `content="` at `at`, and where it ends.
    let value = |at: usize| {
        let from = at + CONTENT.len();
        let end = from + html[from..].find('"')?;
        (end > from).then(|| (&html[from..end], end + 1))
    };
    // The inside of every `<meta …`, up to its first `>`. A later one before that `>` offers nothing more.
    let segments = || {
        let mut done = 0;
        html.match_indices("<meta").filter_map(move |(at, open)| {
            let from = at + open.len();
            let space = html[from..].chars().next().filter(|c| js::is_space(*c))?;
            let from = from + space.len_utf8();
            if at < done {
                return None;
            }
            done = html[from..].find('>').map_or(html.len(), |gt| from + gt);
            Some((from, done))
        })
    };
    let first = segments().find_map(|(from, to)| {
        let inside = &html[from..to];
        // A value may run past the `>`, so it is read from the whole page.
        let (start, found) =
            inside.rmatch_indices(CONTENT).find_map(|(at, _)| Some((from + at, value(from + at)?.0)))?;
        inside
            .match_indices(&property)
            .any(|(at, _)| {
                let after = from + at + property.len();
                html[after..].chars().next().is_some_and(|c| js::is_space(c) && after + c.len_utf8() <= start)
            })
            .then(|| found.to_owned())
    });
    first.or_else(|| {
        segments().find_map(|(from, to)| {
            html[from..to].rmatch_indices(CONTENT).find_map(|(at, _)| {
                let (found, end) = value(from + at)?;
                let rest = &html[end..];
                let rest = &rest[..rest.find('>').unwrap_or(rest.len())];
                rest.contains(&property).then(|| found.to_owned())
            })
        })
    })
}

fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The card of a link that has been dead for two checks: its snapshot.
async fn archived(app: &App, url: &str) -> Result<Option<Archived>, Fail> {
    let Some(canonical) = unfurl::canonicalize_url(url) else { return Ok(None) };
    let sql = r#"select status, title, description, "siteName", "archiveUrl", "archiveTimestamp"
        from link_check where "urlKey" = $1 limit 1"#;
    let Some(row) = app.db.one("linkCheck.archived", sql, &[&sha256(&canonical)]).await? else { return Ok(None) };
    let status: String = row.try_get(0)?;
    let archive_url: Option<String> = row.try_get(4)?;
    let Some(archived_url) = archive_url.filter(|u| status == "archived" && !u.is_empty()) else { return Ok(None) };
    let site_name: Option<String> = row.try_get(3)?;
    let host = || Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
    Ok(Some(Archived {
        title: row.try_get(1)?,
        description: row.try_get(2)?,
        image: None,
        icon: unfurl::proxied_image_url(unfurl::site_icon_url("", url).as_deref(), None),
        site_name: site_name.filter(|s| !s.is_empty()).unwrap_or_else(host),
        archived_url,
        archived_at: row.try_get(5)?,
    }))
}

/// `value.slice(0, most)`, or nothing for an empty one. The half of a character reaches the database as U+FFFD.
fn clip(value: Option<&str>, most: usize) -> Option<String> {
    let value = value.filter(|v| !v.is_empty())?;
    let mut kept = js::head(value, most).to_owned();
    if kept.len() < value.len() && js::len(&kept) < most {
        kept.push('\u{fffd}');
    }
    Some(kept)
}

/// Remembers that a card showed this link, so that the weekly check watches it. Once an hour for each link and process.
/// A failure never breaks the preview.
async fn note_link_seen(
    app: Arc<App>,
    url: String,
    title: Option<String>,
    description: Option<String>,
    site: Option<String>,
) {
    static SEEN: LazyLock<Mutex<Lru>> = LazyLock::new(|| Mutex::new(Lru::new(5000, 4 << 20)));
    let Some(url) = unfurl::canonicalize_url(&url).filter(|url| js::len(url) <= 2048) else { return };
    let key = sha256(&url);
    {
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.get(&key).is_some() {
            return;
        }
        seen.set(&key, Arc::new(()), Duration::from_secs(3600), 1);
    }
    let (title, description, site) =
        (clip(title.as_deref(), 300), clip(description.as_deref(), 500), clip(site.as_deref(), 120));
    let write = async {
        let now = At::now();
        // Healthy rows keep their snapshot fresh; any other state keeps the last good one.
        let fresh = r#"update link_check set "lastSeenAt" = $2, title = $3, description = $4, "siteName" = $5
            where "urlKey" = $1 and status = 'ok' returning 1"#;
        if !app.db.all("linkCheck.fresh", fresh, &[&key, &now, &title, &description, &site]).await?.is_empty() {
            return Ok(());
        }
        let seen = r#"update link_check set "lastSeenAt" = $2 where "urlKey" = $1 returning 1"#;
        if !app.db.all("linkCheck.seen", seen, &[&key, &now]).await?.is_empty() {
            return Ok(());
        }
        let new = r#"insert into link_check ("urlKey", url, title, description, "siteName", "nextCheckAt")
            values ($1, $2, $3, $4, $5, $6) on conflict do nothing"#;
        let next = now.plus(7 * 24 * 60 * 60 * 1000);
        app.db.all("linkCheck.new", new, &[&key, &url, &title, &description, &site, &next]).await?;
        Ok::<(), Fail>(())
    };
    if let Err(fail) = write.await {
        eprintln!("[link-rescue] noteLinkSeen failed: {fail:?}");
    }
}

/// An oEmbed endpoint's title and picture. Failures are quiet: this is a fallback.
async fn fetch_oembed(endpoint: &str) -> Option<Meta> {
    let options = Options {
        headers: headers(&[(header::USER_AGENT, BOT), (header::ACCEPT, "application/json")]),
        timeout: Duration::from_secs(4),
        ..Options::default()
    };
    let answer = safe_fetch::fetch(endpoint, options).await.ok().filter(|answer| answer.status.is_success())?;
    let body = unfurl::read_capped(answer, OEMBED_BYTES).await.ok()?;
    Some(unfurl::meta_from_oembed(&Json::parse(body.as_bytes())?))
}

/// A page's card. None when it says nothing.
async fn card(app: Arc<App>, url: &str) -> Result<Option<Card>, Fail> {
    let options = Options {
        headers: headers(&[
            (header::USER_AGENT, BOT),
            (header::ACCEPT, "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8"),
        ]),
        ..Options::default()
    };
    let page = safe_fetch::fetch(url, options).await.map_err(|why| match why {
        Refused::Ssrf(_) => refused(400, "Disallowed URL"),
        _ => refused(502, "Fetch failed"),
    })?;
    let head = if page.status.is_success() {
        unfurl::read_capped(page, HEAD_BYTES).await.map_err(|_| refused(502, "Fetch failed"))?
    } else {
        String::new()
    };
    let mut meta = if head.is_empty() { Meta::default() } else { unfurl::parse_open_graph(&head) };
    // A bot wall's own title is no title.
    meta.title = meta.title.filter(|title| !unfurl::is_wall_title(title));
    if meta.title.is_none() {
        let declared = (!head.is_empty()).then(|| unfurl::oembed_endpoint(&head, url)).flatten();
        let found = match declared.or_else(|| unfurl::known_oembed_endpoint(url)) {
            Some(endpoint) => fetch_oembed(&endpoint).await,
            None => None,
        };
        if let Some(found) = found {
            meta = Meta {
                title: found.title,
                description: meta.description.or(found.description),
                image: meta.image.or(found.image),
                site_name: meta.site_name.or(found.site_name),
            };
        }
    }
    if meta.title.is_none() && meta.description.is_none() {
        // Nothing at all and the page refused us: a failure, never kept.
        return match head.is_empty() {
            true => Err(refused(502, "Failed to fetch page")),
            false => Ok(None),
        };
    }
    let site_name = meta.site_name.filter(|s| !s.is_empty());
    tokio::spawn(note_link_seen(app, url.to_owned(), meta.title.clone(), meta.description.clone(), site_name.clone()));
    let host = || Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
    Ok(Some(Card {
        title: meta.title,
        description: meta.description,
        image: unfurl::proxied_image_url(meta.image.as_deref(), Some(url)),
        icon: unfurl::proxied_image_url(unfurl::site_icon_url(&head, url).as_deref(), None),
        site_name: site_name.unwrap_or_else(|| unfurl::without_www(&host()).to_owned()),
    }))
}

async fn open_graph(app: &Arc<App>, url: &str, mut parsed: Url) -> Result<Reply, Fail> {
    if let Some(found) = archived(app, url).await? {
        return Ok(kept_by_all(Reply::json(&found)?, "public, max-age=3600, stale-while-revalidate=3600"));
    }
    parsed.set_fragment(None);
    let key = format!("oembed:og3:{}", sha256(parsed.as_str()));
    let found = app.cache.maybe(&key, Keep::ms(86_400_000), || card(app.clone(), url)).await?;
    let Some(found) = found else { return Ok(Reply::error(404, "No metadata found")) };
    Ok(kept_by_all(Reply::json(&*found)?, DAY_CONTROL))
}

/* ── /api/image-proxy ────────────────────────────────────────────────────── */

const MOST_UPSTREAM: usize = 10 * 1024 * 1024;
/// The whole fetch, headers and body.
const UPSTREAM_PATIENCE: Duration = Duration::from_secs(10);
/// Fetches at once, and how many may wait: a slow upstream holds up only other proxy fetches.
const FETCHES: usize = 8;
const WAITING: usize = 64;

/// The widths a picture may be asked in (`lib/images/variant-params.ts`).
const WIDTHS: [u32; 27] = [
    16, 24, 32, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 480, 512, 640, 768, 800, 960, 1024, 1280,
    1600, 1920, 2048,
];

/// `snapDimension`: up to the next width of the ladder.
fn snap_dimension(raw: Option<&str>) -> Option<u32> {
    let n = js::parse_int(raw?).filter(|n| n.is_finite() && *n > 0.0)?;
    WIDTHS.iter().copied().find(|width| f64::from(*width) >= n.min(2048.0)).or(Some(2048))
}

/// `snapQuality`: 5 to 100 in fives, else 80.
fn snap_quality(raw: Option<&str>) -> u8 {
    let n = raw.and_then(js::parse_int).filter(|n| n.is_finite());
    n.map_or(80, |n| ((n.clamp(1.0, 100.0) / 5.0 + 0.5).floor() * 5.0).clamp(5.0, 100.0) as u8)
}

/// What `?f=` or `Accept` ask for, as Node names it.
fn format_of(f: Option<&str>, accept: Option<&str>) -> &'static str {
    match f.map(str::to_ascii_lowercase).as_deref() {
        Some("webp") => "webp",
        Some("avif") => "avif",
        Some("jpeg" | "jpg") => "jpeg",
        Some("png") => "png",
        _ => match accept.filter(|a| !a.is_empty()) {
            None => "webp",
            Some(a) if a.contains("image/avif") => "avif",
            Some(a) if a.contains("image/webp") => "webp",
            Some(_) => "jpeg",
        },
    }
}

#[derive(Clone)]
struct Variant {
    data: Bytes,
    content_type: &'static str,
}

struct Variants {
    kept: Mutex<Lru>,
    flights: Flights<Result<Variant, Fail>>,
    turns: Semaphore,
    inside: AtomicUsize,
}

static VARIANTS: LazyLock<Variants> = LazyLock::new(|| Variants {
    kept: Mutex::new(Lru::new(100_000, 64 << 20)),
    flights: Flights(Mutex::default()),
    turns: Semaphore::new(FETCHES),
    inside: AtomicUsize::new(0),
});

/// A place among those that fetch or wait, given back when dropped.
struct Place<'a>(&'a AtomicUsize);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn busy() -> Fail {
    let reply = Reply::error(503, "Image service busy, retry shortly")
        .header(header::RETRY_AFTER, "2")
        .header(header::CACHE_CONTROL, "no-store");
    reply.into()
}

/// The upstream picture's bytes.
async fn load(app: &Arc<App>, src: &str) -> Result<Bytes, Fail> {
    let options = Options {
        headers: headers(&[(header::USER_AGENT, "RMHStudios-ImageProxy/1.0"), (header::ACCEPT_ENCODING, "identity")]),
        timeout: UPSTREAM_PATIENCE,
        ..Options::default()
    };
    let upstream: Fetched = match safe_fetch::fetch(src, options).await {
        Ok(upstream) => upstream,
        Err(Refused::Ssrf(_)) => return Err(refused(400, "Disallowed image URL")),
        Err(error) => return Err(Fail::broke(error)),
    };
    let failed = || refused(502, "Failed to fetch upstream image");
    if !upstream.status.is_success() {
        // A Discord avatar whose hash has changed: fetched anew in the background.
        if let Some(member) = discord_avatar(src) {
            tokio::spawn(refresh_avatar(app.clone(), src.to_owned(), member.to_owned()));
        }
        return Err(failed());
    }
    if !upstream.header("content-type").unwrap_or_default().starts_with("image/") {
        return Err(refused(400, "URL does not point to an image"));
    }
    match upstream.bytes(MOST_UPSTREAM).await {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) => Err(refused(413, "Image too large")),
        Err(_) => Err(failed()),
    }
}

async fn encode(app: &Arc<App>, src: &str, want: Want) -> Result<Variant, Fail> {
    let variants = &*VARIANTS;
    let ahead = variants.inside.fetch_add(1, Ordering::SeqCst);
    let _place = Place(&variants.inside);
    if ahead >= FETCHES + WAITING {
        return Err(busy());
    }
    let _turn = variants.turns.acquire().await.map_err(Fail::broke)?;
    let bytes = load(app, src).await?;
    // What this cannot read and sharp may (SVG, AVIF, TIFF) is Node's. Nothing has been written.
    if picture::dimensions(&bytes).is_none() {
        return Err(Fail::Node);
    }
    let picture = picture::optimize(bytes, want).await.map_err(|why| Fail::broke(why.0))?;
    Ok(Variant { data: picture.data, content_type: picture.content_type })
}

async fn image_proxy(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let Some(src) = query.first("url").filter(|src| !src.is_empty()) else {
        return Ok(Reply::error(400, "Invalid or missing url parameter"));
    };
    let width = snap_dimension(query.first("w"));
    let height = snap_dimension(query.first("h"));
    let quality = snap_quality(query.first("q"));
    let format = format_of(query.first("f"), ctx.header("accept").as_deref());
    let side = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    let key = format!("proxy|{src}|w={}|h={}|q={quality}|f={format}", side(width), side(height));
    let variants = &*VARIANTS;
    let kept = variants.kept.lock().unwrap_or_else(PoisonError::into_inner).get(&key);
    let (variant, hit) = match kept.and_then(|kept| kept.downcast_ref::<Variant>().cloned()) {
        Some(variant) => (variant, true),
        None => {
            // AVIF is not written; WebP is, and is said to be.
            let written = match format {
                "jpeg" => Format::Jpeg,
                "png" => Format::Png,
                _ => Format::Webp,
            };
            let want = Want { width, height, quality, format: written, ..Want::default() };
            let made = async {
                let variant = encode(&ctx.app, src, want).await?;
                let bytes = variant.data.len() + variant.content_type.len() + 64;
                let kept = Arc::new(variant.clone());
                let hour = Duration::from_secs(3600);
                variants.kept.lock().unwrap_or_else(PoisonError::into_inner).set(&key, kept, hour, bytes);
                Ok(variant)
            };
            (variants.flights.run(&key, made).await?, false)
        }
    };
    let mut reply = Reply::empty(200)
        .header(header::CONTENT_TYPE, variant.content_type)
        .header(header::CACHE_CONTROL, "public, max-age=2592000, stale-while-revalidate=2592000")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::VARY, "Accept")
        .header(header::HeaderName::from_static("x-image-proxy-cache"), if hit { "HIT" } else { "MISS" });
    reply.body = variant.data;
    Ok(reply)
}

/// The Discord user of a `cdn.discordapp.com/avatars/{user}/{hash}` address.
fn discord_avatar(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (member, hash) = rest.strip_prefix("cdn.discordapp.com/avatars/")?.split_once('/')?;
    let named = !member.is_empty() && member.bytes().all(|b| b.is_ascii_digit());
    (named && !hash.is_empty() && !hash.starts_with(['/', '?', '#'])).then_some(member)
}

/// Fetches the avatar a member has now and stores it, when the stored one is the broken one. Once an hour for each
/// Discord user. Best effort.
async fn refresh_avatar(app: Arc<App>, broken: String, member: String) {
    static TRIED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);
    const COOLDOWN: Duration = Duration::from_secs(3600);
    let set = |name: &str| std::env::var(name).ok();
    let token = set("DISCORD_BOT_TOKEN").or_else(|| set("DISCORD_ACTIVITY_BOT_TOKEN"));
    let Some(token) = token.filter(|token| !token.is_empty()) else { return };
    {
        let mut tried = TRIED.lock().unwrap_or_else(PoisonError::into_inner);
        if tried.get(&member).is_some_and(|at| at.elapsed() < COOLDOWN) {
            return;
        }
        if tried.len() >= 5000 {
            tried.retain(|_, at| at.elapsed() < COOLDOWN);
        }
        tried.insert(member.clone(), Instant::now());
    }
    let done = async {
        let sql = r#"select "userId" from account where "providerId" = 'discord' and "accountId" = $1 limit 1"#;
        let Some(account) = app.db.one("account.discord", sql, &[&member]).await? else { return Ok(()) };
        let id: String = account.try_get(0)?;
        let Some(user) = app.db.one("user.image", r#"select image from "user" where id = $1"#, &[&id]).await? else {
            return Ok(());
        };
        // Only the stored avatar that is broken: not one that was changed since.
        if user.try_get::<_, Option<String>>(0)?.as_deref() != Some(broken.as_str()) {
            return Ok(());
        }
        let request = Request::get(format!("https://discord.com/api/v10/users/{member}"))
            .header(header::AUTHORIZATION, format!("Bot {token}"))
            .body(Full::default())
            .map_err(Fail::broke)?;
        let patience = Duration::from_secs(10);
        let response = outbound::send(request, patience).await?;
        if !response.status().is_success() {
            return Ok(());
        }
        let body = outbound::read(response.into_body(), 1 << 20, patience).await?;
        let Some(found) = Json::parse(&body) else { return Ok(()) };
        let hash = found.get("avatar").and_then(Json::as_str).filter(|hash| !hash.is_empty());
        let image = hash.map(|hash| {
            let kind = if hash.starts_with("a_") { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/avatars/{member}/{hash}.{kind}")
        });
        if image.as_deref() == Some(broken.as_str()) {
            return Ok(());
        }
        let update = r#"update "user" set image = $2, "updatedAt" = $3 where id = $1"#;
        app.db.all("user.avatar", update, &[&id, &image, &At::now()]).await?;
        Ok::<(), Fail>(())
    };
    // Never let a failure affect the request that began it.
    let _: Result<(), Fail> = done.await;
}

/* ── /api/spotify/search ─────────────────────────────────────────────────── */

const SPOTIFY_PATIENCE: Duration = Duration::from_secs(30);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Track {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<Json>,
    artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview_url: Option<Json>,
    album_art: Json,
}

#[derive(Serialize)]
struct Tracks {
    tracks: Vec<Track>,
}

/// One of Spotify's tracks as ours. None where Node's mapping would throw.
fn track(of: &Json) -> Option<Track> {
    let artists: Vec<&str> = of
        .get("artists")?
        .as_array()?
        .iter()
        .map(|artist| artist.get("name").and_then(Json::as_str).unwrap_or_default())
        .collect();
    let images = of.get("album")?.get("images")?.as_array()?;
    let url = |image: Option<&Json>| image.and_then(|i| i.get("url")).filter(|url| !url.is_null()).cloned();
    let medium = images.iter().find(|image| image.get("width").and_then(Json::as_f64) == Some(300.0));
    Some(Track {
        id: of.get("id").cloned(),
        title: of.get("name").cloned(),
        artist: artists.join(", "),
        preview_url: of.get("preview_url").cloned(),
        album_art: url(medium).or_else(|| url(images.first())).unwrap_or(Json::Null),
    })
}

/// Where Spotify is. A test points it at this machine.
struct Spotify {
    accounts: String,
    api: String,
    token: Mutex<Option<(String, i64)>>,
}

impl Spotify {
    async fn send(request: Request<Full<Bytes>>) -> Result<(http::StatusCode, Bytes), Fail> {
        let response = outbound::send(request, SPOTIFY_PATIENCE).await?;
        let status = response.status();
        Ok((status, outbound::read(response.into_body(), 4 << 20, SPOTIFY_PATIENCE).await?))
    }

    async fn token(&self, id: &str, secret: &str) -> Result<String, Fail> {
        let kept = self.token.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some((token, until)) = kept
            && At::now().0 < until
        {
            return Ok(token);
        }
        let basic = base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}"));
        let request = Request::post(format!("{}/api/token", self.accounts))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::AUTHORIZATION, format!("Basic {basic}"))
            .body(Full::new(Bytes::from_static(b"grant_type=client_credentials")))
            .map_err(Fail::broke)?;
        let (status, body) = Self::send(request).await?;
        let found = Json::parse(&body).filter(|_| status.is_success());
        let found = found.ok_or_else(|| Fail::broke("Failed to get Spotify token"))?;
        let token = found.get("access_token").and_then(Json::as_str).unwrap_or("undefined").to_owned();
        if let Some(seconds) = found.get("expires_in").and_then(Json::as_f64) {
            let until = At::now().0 + ((seconds - 60.0) * 1000.0) as i64;
            *self.token.lock().unwrap_or_else(PoisonError::into_inner) = Some((token.clone(), until));
        }
        Ok(token)
    }

    async fn search(&self, id: &str, secret: &str, q: &str) -> Result<Reply, Fail> {
        let token = self.token(id, secret).await?;
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("q", q)
            .append_pair("type", "track")
            .append_pair("limit", "10")
            .append_pair("market", "US")
            .finish();
        let request = Request::get(format!("{}/v1/search?{query}", self.api))
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Full::default())
            .map_err(Fail::broke)?;
        let (status, body) = Self::send(request).await?;
        if !status.is_success() {
            let said = String::from_utf8_lossy(&body);
            eprintln!("Spotify search error: {} {}", status.as_u16(), js::head(&said, 500));
            return Ok(Reply::error(502, "Search failed"));
        }
        let odd = || Fail::broke("Spotify answered otherwise");
        let data = Json::parse(&body).ok_or_else(odd)?;
        let items = data.get("tracks").and_then(|tracks| tracks.get("items")).filter(|items| !items.is_null());
        let items = match items {
            Some(items) => items.as_array().ok_or_else(odd)?,
            None => &[],
        };
        Reply::json(&Tracks { tracks: items.iter().map(track).collect::<Option<_>>().ok_or_else(odd)? })
    }
}

async fn spotify_search(_: Ctx, query: Query) -> Result<Reply, Fail> {
    static SPOTIFY: LazyLock<Spotify> = LazyLock::new(|| Spotify {
        accounts: "https://accounts.spotify.com".into(),
        api: "https://api.spotify.com".into(),
        token: Mutex::default(),
    });
    let q = query.first("q").map(js::trim).unwrap_or_default();
    if q.is_empty() {
        return Reply::json(&Tracks { tracks: Vec::new() });
    }
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (Some(id), Some(secret)) = (set("SPOTIFY_CLIENT_ID"), set("SPOTIFY_CLIENT_SECRET")) else {
        return Err(Fail::broke("Spotify credentials not configured"));
    };
    SPOTIFY.search(&id, &secret, q).await
}

/* ── /api/discord/token ──────────────────────────────────────────────────── */

struct Code(String);

impl Input for Code {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let code = valid::object(given.body).and_then(|body| body.must("code", valid::text(1..=usize::MAX)));
        match code {
            Ok(code) => Ok(Code(code.to_owned())),
            Err(_) => Err(Invalid::Saying(Box::new(Reply::error(400, "Missing code")))),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Token {
    #[serde(rename = "access_token", skip_serializing_if = "Option::is_none")]
    access_token: Option<Json>,
    linked_user_id: Option<String>,
}

async fn discord_token(ctx: Ctx, Code(code): Code) -> Result<Reply, Fail> {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (Some(id), Some(secret)) = (set("DISCORD_ACTIVITY_CLIENT_ID"), set("DISCORD_ACTIVITY_CLIENT_SECRET")) else {
        return Ok(Reply::error(500, "Server misconfigured"));
    };
    let broke = |why: &str| {
        eprintln!("Discord token endpoint error: {why}");
        Ok(Reply::error(500, "Internal Server Error"))
    };
    let exchanged = match discord::exchange_code(&id, &secret, &code).await {
        Ok(exchanged) => exchanged,
        Err(ExchangeError::Refused) => return Ok(Reply::error(502, "Token exchange failed")),
        Err(ExchangeError::Broke(why)) => return broke(why),
    };
    let mut linked_user_id = None;
    // Without an id no account is looked for.
    if let Some(discord_id) = &exchanged.discord_id {
        let sql = r#"select "userId" from account where "providerId" = 'discord' and "accountId" = $1 limit 1"#;
        let found = ctx.db.one("account.discord", sql, &[discord_id]).await;
        match found.and_then(|row| Ok(row.map(|row| row.try_get(0)).transpose()?)) {
            Ok(found) => linked_user_id = found,
            Err(fail) => return broke(&format!("{fail:?}")),
        }
    }
    Reply::json(&Token { access_token: exchanged.access_token, linked_user_id })
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn a_picture_is_asked_in_the_sizes_of_the_ladder() {
        let widths = ["", "x", "0", "-5", "1", "33", "33px", "2047", "99999"].map(|w| snap_dimension(Some(w)));
        assert_eq!(widths, [None, None, None, None, Some(16), Some(48), Some(48), Some(2048), Some(2048)]);
        let qualities = [None, Some(""), Some("x"), Some("0"), Some("52"), Some("53"), Some("900")].map(snap_quality);
        assert_eq!(qualities, [80, 80, 80, 5, 50, 55, 100]);
        assert_eq!(format_of(Some("JPG"), Some("image/avif")), "jpeg");
        assert_eq!(format_of(Some("x"), Some("image/avif,image/webp")), "avif");
        assert_eq!(format_of(None, Some("text/html")), "jpeg");
        assert_eq!(format_of(None, None), "webp");
        assert_eq!(discord_avatar("https://cdn.discordapp.com/avatars/12/ab.png"), Some("12"));
        assert_eq!(discord_avatar("https://cdn.discordapp.com.evil.test/avatars/12/ab.png"), None);
        assert_eq!(discord_avatar("https://cdn.discordapp.com/avatars/12/?x"), None);
    }

    #[test]
    fn a_tenor_page_is_read_as_node_reads_it() {
        let of = |html: &str| tag_content(html, "og:image");
        assert_eq!(of(r#"<meta class="x" property="og:image" content="a.gif">"#).as_deref(), Some("a.gif"));
        assert_eq!(of(r#"<meta name="a" content="b.gif" property="og:image">"#).as_deref(), Some("b.gif"));
        // The first expression wins wherever it matches.
        let both = r#"<meta x content="late" property="og:image"><meta x property="og:image" content="first">"#;
        assert_eq!(of(both).as_deref(), Some("first"));
        assert_eq!(of(r#"<meta x property="og:image" content="">"#), None);
        assert_eq!(of(r#"<meta x property="og:image"> content="a""#), None);
        assert_eq!(of(&"<meta ".repeat(40_000)), None);
    }

    #[tokio::test]
    async fn spotify_is_asked_with_a_token_that_is_kept() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let tokens = Arc::new(AtomicUsize::new(0));
        let count = tokens.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut asked = vec![0; 8192];
                let n = stream.read(&mut asked).await.unwrap_or(0);
                let asked = String::from_utf8_lossy(&asked[..n]).into_owned();
                let body = if asked.starts_with("POST /api/token") {
                    count.fetch_add(1, Ordering::SeqCst);
                    r#"{"access_token":"t","expires_in":3600}"#
                } else if asked.starts_with("GET /v1/search?q=a+b&type=track&limit=10&market=US") {
                    r#"{"tracks":{"items":[{"id":"1","name":"N","preview_url":null,"artists":[{"name":"A"},{"name":"B"}],"album":{"images":[{"url":"big","width":640},{"url":"mid","width":300}]}}]}}"#
                } else {
                    "{}"
                };
                let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(format!("{head}{body}").as_bytes()).await;
            }
        });
        let spotify = Spotify { accounts: base.clone(), api: base, token: Mutex::default() };
        let reply = spotify.search("i", "s", "a b").await.unwrap();
        assert_eq!(
            &reply.body[..],
            br#"{"tracks":[{"id":"1","title":"N","artist":"A, B","previewUrl":null,"albumArt":"mid"}]}"#
        );
        assert_eq!(&spotify.search("i", "s", "none").await.unwrap().body[..], br#"{"tracks":[]}"#);
        assert_eq!(tokens.load(Ordering::SeqCst), 1);
    }
}
