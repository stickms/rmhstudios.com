//! What the site hands to machines rather than readers: `.well-known`, the RSS feeds and the sitemaps (docs/web-rs.md).
//!
//! `rmh-web` asks `Shares::answer` for each `GET`. `None` leaves the request to Node, which is also what happens to a
//! feed or a file there is none of, and to every failure.
//!
//! `WEB_RS_SHARES=0` leaves all of it to Node. `WEB_RS_SHARES_OFF` names the kinds that stay Node's, with commas
//! between them: `well-known`, `rss`, `sitemap`.

pub mod feeds;
pub mod sitemap;
pub mod xml;

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use http::{HeaderMap, HeaderValue, Response, StatusCode, header};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;

/// What the Vite build knows (`scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, Deserialize)]
pub struct Build {
    /// The `pages` section's `<url>` elements, outside an election's window.
    pub pages: Vec<String>,
    pub elections: Elections,
    /// The games with an updates page, and their titles.
    pub games: HashMap<String, String>,
}

/// `/elections` is promoted around Election Day.
#[derive(Clone, Default, Deserialize)]
pub struct Elections {
    /// From and until, in milliseconds.
    pub windows: Vec<(i64, i64)>,
    /// What stands in `pages` in a window, by its place there.
    pub open: Vec<(usize, String)>,
}

impl Build {
    /// The pages as a server started at `now` lists them (`STATIC_ROUTES` is made once, when Node starts).
    fn pages_at(mut self, now: At) -> Vec<String> {
        if self.elections.windows.iter().any(|(from, until)| (*from..*until).contains(&now.0)) {
            for (at, entry) in self.elections.open {
                if let Some(page) = self.pages.get_mut(at) {
                    *page = entry;
                }
            }
        }
        self.pages
    }
}

/// The reads that may be a moment behind go to `read`, as `dbRead` does.
pub struct Databases {
    pub db: Db,
    pub read: Db,
}

#[derive(Default)]
struct On {
    well_known: bool,
    rss: bool,
    sitemap: bool,
}

impl On {
    fn read(all: Option<&str>, off: Option<&str>) -> On {
        if all == Some("0") {
            return On::default();
        }
        let off: Vec<&str> = off.unwrap_or_default().split(',').map(str::trim).collect();
        let on = |kind: &str| !off.contains(&kind);
        On { well_known: on("well-known"), rss: on("rss"), sitemap: on("sitemap") }
    }
}

/// An answer that is kept for a while: its gzip and, for a sitemap, the validator of it.
#[derive(Clone)]
struct Kept {
    body: Bytes,
    tag: String,
}

/// One loader for all who ask for a key at once, and what it found for `ttl`.
#[derive(Default)]
struct Store(Mutex<HashMap<String, Slot>>);

/// What was found for a key, and when. Locked while it is being loaded.
type Slot = Arc<tokio::sync::Mutex<Option<(Instant, Kept)>>>;

/// `MAX_ENTRIES_CACHED`.
const MOST_KEPT: usize = 64;

impl Store {
    async fn get(&self, key: &str, ttl: Duration, load: impl Future<Output = Option<Kept>>) -> Option<Kept> {
        let slot = {
            let mut slots = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            // The oldest that nobody is loading goes, so that many addresses cannot push out all of it.
            if slots.len() >= MOST_KEPT && !slots.contains_key(key) {
                let idle = slots.iter().filter_map(|(key, slot)| {
                    let at = slot.try_lock().ok()?.as_ref().map(|(at, _)| *at);
                    Some((at, key.clone()))
                });
                if let Some((_, oldest)) = idle.min() {
                    slots.remove(&oldest);
                }
            }
            slots.entry(key.to_owned()).or_default().clone()
        };
        let mut slot = slot.lock().await;
        if let Some((at, kept)) = &*slot
            && at.elapsed() < ttl
        {
            return Some(kept.clone());
        }
        let kept = load.await?;
        *slot = Some((Instant::now(), kept.clone()));
        Some(kept)
    }
}

pub struct Shares {
    on: On,
    data: Option<Databases>,
    build: Option<(Vec<String>, HashMap<String, String>)>,
    env: fn(&str) -> Option<String>,
    store: Store,
}

const MINUTE: Duration = Duration::from_secs(60);

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

impl Shares {
    /// Without `data` there are no feeds or sitemaps here, and without `build` no sitemaps or updates feeds.
    pub fn open(build: Option<Build>, data: Option<Databases>) -> Shares {
        let on = On::read(variable("WEB_RS_SHARES").as_deref(), variable("WEB_RS_SHARES_OFF").as_deref());
        let build = build.map(|mut build| {
            let games = std::mem::take(&mut build.games);
            (build.pages_at(At::now()), games)
        });
        Shares { on, data, build, env: variable, store: Store::default() }
    }

    /// The answer to a `GET` of `path`, without the headers every answer of the site carries. None for what is Node's.
    pub async fn answer(&self, path: &str, reader: &HeaderMap) -> Option<Response<Bytes>> {
        if let Some(name) = path.strip_prefix("/.well-known/") {
            return self.on.well_known.then(|| self.well_known(name)).flatten();
        }
        if path == "/sitemap.xml" || path.starts_with("/sitemaps/") {
            return if self.on.sitemap { self.sitemap(path, reader).await } else { None };
        }
        if path.ends_with("/rss.xml") && self.on.rss {
            return self.feed(path).await;
        }
        None
    }

    fn well_known(&self, name: &str) -> Option<Response<Bytes>> {
        let set = |name: &str| (self.env)(name).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty());
        let text = |value: &str| serde_json::to_string(value).ok();
        let body = match name {
            "apple-app-site-association" => format!(
                r#"{{"applinks":{{"apps":[],"details":[{{"appID":{},"paths":["/u/*","/blog/*","/news/*"]}}]}}}}"#,
                text(&set("IOS_APP_ID")?)?
            ),
            "assetlinks.json" => {
                let package = set("ANDROID_PACKAGE_NAME")?;
                let prints = set("ANDROID_SHA256_FINGERPRINTS")?;
                let prints: Vec<&str> = prints.split(',').map(str::trim).filter(|print| !print.is_empty()).collect();
                if prints.is_empty() {
                    return None;
                }
                format!(
                    r#"[{{"relation":["delegate_permission/common.handle_all_urls"],"target":{{"namespace":"android_app","package_name":{},"sha256_cert_fingerprints":{}}}}}]"#,
                    text(&package)?,
                    serde_json::to_string(&prints).ok()?
                )
            }
            _ => return None,
        };
        answer(Bytes::from(body), "application/json", "public, max-age=3600")
    }

    async fn feed(&self, path: &str) -> Option<Response<Bytes>> {
        const SHORT: &str = "public, max-age=600, stale-while-revalidate=3600";
        const LONG: &str = "public, max-age=3600, stale-while-revalidate=86400";
        const TYPE: &str = "application/rss+xml; charset=utf-8";
        let data = self.data.as_ref()?;
        let of = path.strip_prefix('/')?.strip_suffix("/rss.xml")?;
        let parts: Vec<&str> = of.split('/').collect();
        let now = At::now();
        let (found, cache) = match parts[..] {
            ["blog"] => {
                let load = async {
                    let channel = told("/blog/rss.xml", feeds::blog(&data.db, now).await)??;
                    Some(Kept { body: xml::rss(&channel).into(), tag: String::new() })
                };
                let kept = self.store.get("blog", 5 * MINUTE, load).await?;
                return answer(kept.body, TYPE, LONG);
            }
            ["news"] => (feeds::news(&data.read).await, LONG),
            ["news", "stories", slug] => (feeds::story(&data.db, slug).await, LONG),
            // An address with `#` or `@` before the name comes percent-encoded or not at all: Node reads those.
            ["tag", tag] => (feeds::tag(&data.db, tag).await, SHORT),
            ["u", handle] => (feeds::user(&data.db, handle).await, SHORT),
            ["c", slug] => (feeds::community(&data.db, slug, now).await, SHORT),
            ["builds", slug] => (feeds::build(&data.db, slug, now).await, SHORT),
            ["games", game, "updates"] => {
                let title = self.build.as_ref()?.1.get(game)?;
                (feeds::updates(&data.db, game, title).await, SHORT)
            }
            _ => return None,
        };
        answer(xml::rss(&told(path, found)??).into(), TYPE, cache)
    }

    async fn sitemap(&self, path: &str, reader: &HeaderMap) -> Option<Response<Bytes>> {
        const TYPE: &str = "application/xml; charset=utf-8";
        let data = self.data.as_ref()?;
        let pages = &self.build.as_ref()?.0;
        let now = At::now();
        if path == "/sitemap.xml" {
            let load = async {
                let paths = told(path, sitemap::index(&data.db, pages.len(), now).await)?;
                Some(Kept { body: xml::index(&paths, At::now()).into(), tag: String::new() })
            };
            let kept = self.store.get("index", 10 * MINUTE, load).await?;
            return answer(kept.body, TYPE, "public, max-age=3600, stale-while-revalidate=86400");
        }
        let (section, chunk) = sitemap::chunk_of(path.strip_prefix("/sitemaps/")?)?;
        let load = async {
            let entries = told(path, sitemap::entries(&data.db, section, chunk, pages, now).await)?;
            let whole = format!("{}{}{}", xml::URLSET_OPEN, entries.join("\n"), xml::URLSET_CLOSE);
            let mut gzip = GzEncoder::new(Vec::new(), Compression::new(6));
            gzip.write_all(whole.as_bytes()).ok()?;
            let gzip = gzip.finish().ok()?;
            Some(Kept { tag: URL_SAFE_NO_PAD.encode(Sha1::digest(&gzip)), body: gzip.into() })
        };
        let kept = self.store.get(&format!("{section}:{chunk}"), 10 * MINUTE, load).await?;
        chunk_answer(&kept, reader)
    }
}

/// A failure is told to the log, and the request left to Node.
fn told<T>(path: &str, found: Result<T, Fail>) -> Option<T> {
    found.map_err(|why| eprintln!("[shares] {path} is left to Node: {why:?}")).ok()
}

fn answer(body: Bytes, kind: &'static str, cache: &'static str) -> Option<Response<Bytes>> {
    let mut response = Response::new(body);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    Some(response)
}

/// `\bgzip\b`.
fn takes_gzip(reader: &HeaderMap) -> bool {
    let asked = reader.get(header::ACCEPT_ENCODING).and_then(|value| value.to_str().ok()).unwrap_or_default();
    asked.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|word| word.eq_ignore_ascii_case("gzip"))
}

/// `ifNoneMatchMatches`: compared without regard to `W/`.
fn matches(asked: &str, tag: &str) -> bool {
    let opaque = |tag: &str| tag.trim().trim_start_matches("W/").to_owned();
    asked.trim() == "*" || asked.split(',').any(|one| opaque(one) == opaque(tag))
}

/// `respondSitemap`.
fn chunk_answer(kept: &Kept, reader: &HeaderMap) -> Option<Response<Bytes>> {
    let gzip = takes_gzip(reader);
    let tag = format!("\"{}{}\"", kept.tag, if gzip { "" } else { "-id" });
    let asked = reader.get(header::IF_NONE_MATCH).and_then(|value| value.to_str().ok());
    let fresh = asked.is_some_and(|asked| matches(asked, &tag));
    let body = if fresh {
        Bytes::new()
    } else if gzip {
        kept.body.clone()
    } else {
        let mut whole = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&kept.body[..]), &mut whole).ok()?;
        whole.into()
    };
    let cache = "public, max-age=3600, s-maxage=3600, stale-while-revalidate=86400";
    let mut response = answer(body, "application/xml; charset=utf-8", cache)?;
    let headers = response.headers_mut();
    headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    headers.insert(header::ETAG, HeaderValue::from_str(&tag).ok()?);
    if fresh {
        *response.status_mut() = StatusCode::NOT_MODIFIED;
    } else if gzip {
        response.headers_mut().insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    Some(response)
}

#[cfg(test)]
mod tests;
