//! The routes (dashboard.go), the static files (embed.go), gzip (compress.go) and the response cache (cache.go).

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::write::GzEncoder;
use http::HeaderMap;
use http_body_util::BodyExt;
use site_svc::web::{Reply, clean_path, not_found, query_get, redirect, unescape};

use crate::Service;
use crate::api::{self, Admin};
use crate::text::t;

/// A request, as much of it as any route reads.
#[derive(Default, Clone)]
pub struct Req {
    pub method: String,
    /// The path as sent, percent escapes and all.
    pub path: String,
    pub query: String,
    pub headers: HeaderMap,
    /// Read for the admin API only, to its limit.
    pub body: Vec<u8>,
    pub body_cut: bool,
}

impl Req {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
    }

    fn accepts_gzip(&self) -> bool {
        self.header("accept-encoding").contains("gzip")
    }

    fn uri(&self) -> String {
        if self.query.is_empty() { self.path.clone() } else { format!("{}?{}", self.path, self.query) }
    }
}

pub fn html(code: u16, doc: String) -> Reply {
    Reply::new(code).with("content-type", "text/html; charset=utf-8").with("cache-control", "no-store").body(doc)
}

/// `?dir=rtl|ltr`, for testing the mirrored page.
fn with_dir(doc: String, query: &str) -> String {
    let dir = query_get(query, "dir");
    if dir != "rtl" && dir != "ltr" {
        return doc;
    }
    doc.replacen("<html lang=\"en\" data-status=", &format!("<html lang=\"en\" dir=\"{dir}\" data-status="), 1)
}

fn page(code: u16, doc: String, req: &Req) -> Reply {
    html(code, with_dir(doc, &req.query))
}

fn static_file(req: &Req, file: &str) -> Reply {
    let Some(asset) = [&*crate::assets::FONT_ASSET, &*crate::assets::SCRIPT_ASSET]
        .into_iter()
        .find(|a| a.path.strip_prefix("/_/") == Some(file))
    else {
        return not_found();
    };
    let mut reply = Reply::new(200)
        .with("content-type", asset.content_type)
        .with("cache-control", "public, max-age=31536000, immutable")
        .with("etag", &asset.etag)
        .with("content-length", &asset.body.len().to_string());
    if req.header("if-none-match") == asset.etag {
        reply.status = 304;
        return reply;
    }
    reply.body(asset.body.clone())
}

fn root(s: &Service, req: &Req, decoded: &str) -> Reply {
    if decoded == "/" || decoded == "/index.html" {
        return page(200, crate::home::render(&s.view(crate::now())), req);
    }
    // A script that asked the API for something that is not there gets the plain 404.
    if decoded.starts_with("/api/") {
        return not_found();
    }
    let v = s.view(crate::now());
    page(404, crate::station::render_missing(&v, t("page.404"), t("page.404"), t("page.404.d"), ""), req)
}

fn status_json(s: &Service) -> Reply {
    #[derive(serde::Serialize)]
    struct Body {
        status: crate::model::Status,
        #[serde(rename = "checkedAt")]
        checked_at: String,
        services: Vec<crate::model::ServiceStatus>,
    }
    let services = s.prober.snapshot();
    let status = crate::view::overall_status(&services);
    let code = if status == crate::model::Status::Down { 503 } else { 200 };
    let checked_at = crate::view::latest_checked_at(&services);
    Reply::new(code)
        .with("content-type", "application/json")
        .with("cache-control", "no-store")
        .body(crate::gofmt::indent(&Body { status, checked_at, services }))
}

fn health(s: &Service) -> Reply {
    #[derive(serde::Serialize)]
    struct Body {
        status: &'static str,
        uptime: f64,
    }
    let mut body = crate::gofmt::marshal(&Body { status: "ok", uptime: (crate::now() - s.started_at) as f64 / 1000.0 });
    body.push(b'\n');
    Reply::new(200).with("content-type", "application/json").body(body)
}

fn admin_route(s: &Service, req: &Req, which: Admin, id: &str) -> Reply {
    let token = req.headers.get("authorization").map_or(&[][..], |v| v.as_bytes());
    match api::authorise(&s.cfg.admin_token, token) {
        Ok(()) => api::admin(s, which, id, &req.body, req.body_cut),
        Err(refused) => refused,
    }
}

fn service_page(s: &Service, req: &Req, slug: &str) -> Reply {
    let v = s.view(crate::now());
    match v.service(slug).filter(|x| x.slug == slug) {
        Some(x) => page(200, crate::station::render_service(&v, x), req),
        None => {
            let list: String = v
                .services
                .iter()
                .map(|o| {
                    format!(
                        "<li><a href=\"/services/{}\" dir=\"auto\">{}</a></li>",
                        crate::gofmt::esc(&o.slug),
                        crate::gofmt::esc(&o.name)
                    )
                })
                .collect();
            let doc = crate::station::render_missing(
                &v,
                t("station.nosvc.t"),
                t("station.nosvc"),
                t("station.nosvc.d"),
                &format!("<ul>{list}</ul>"),
            );
            page(404, doc, req)
        }
    }
}

fn incident_page(s: &Service, req: &Req, id: &str) -> Reply {
    let v = s.view(crate::now());
    match s.store.incident(id) {
        Some(inc) => page(200, crate::pages::render_incident(&v, &inc), req),
        None => {
            let doc =
                crate::station::render_missing(&v, t("inc.missing.title"), t("inc.missing"), t("inc.missing.d"), "");
            page(404, doc, req)
        }
    }
}

/// The public reads, which also answer `OPTIONS`.
fn public_read(s: &Service, req: &Req, parts: &[&str]) -> Option<Reply> {
    let view = || s.view(crate::now());
    let q = req.query.as_str();
    let options = req.method == "OPTIONS";
    macro_rules! route {
        ($reply:expr) => {
            Some(if options { api::preflight() } else { $reply })
        };
    }
    match parts {
        ["api", "dashboard"] => route!(api::dashboard(view(), q)),
        ["api", "services"] => route!(api::services(view())),
        ["api", "services", slug] if !slug.is_empty() => route!(api::service(&view(), slug)),
        ["api", "uptime"] => route!(api::uptime(&view())),
        ["api", "history"] => route!(api::history(&view(), q)),
        ["api", "history.csv"] => route!(api::history_csv(&view(), q)),
        ["api", "incidents"] => route!(api::incidents(s, q)),
        ["api", "incidents", id] if !id.is_empty() => route!(api::incident(s, id)),
        ["api", "maintenance"] => route!(api::maintenance(s)),
        ["api", "announcements"] => route!(api::announcements(s)),
        ["api", "v2", doc] if !doc.is_empty() => route!(api::v2(s, &view(), doc)),
        ["api", "v2", kind, doc] if !kind.is_empty() && !doc.is_empty() => {
            route!(api::v2_sub(s, &view(), kind, doc))
        }
        ["metrics"] => route!(api::metrics(&view())),
        ["badge.svg"] => route!(api::badge(&view(), "", q)),
        ["badge", file] if !file.is_empty() => route!(api::badge(&view(), file, q)),
        ["feed.rss"] => route!(api::rss(s)),
        ["feed.atom"] => route!(api::atom(s)),
        ["maintenance.ics"] => route!(api::ics(s)),
        ["history"] => route!({
            let v = view();
            let doc = crate::pages::render_history(
                &v,
                &query_get(q, "component"),
                &s.store.incidents(),
                &s.store.maintenances(),
            );
            page(200, doc, req)
        }),
        ["incidents", id] if !id.is_empty() => route!(incident_page(s, req, id)),
        ["report"] => route!({
            let v = view();
            page(200, crate::pages::render_report(&v, &query_get(q, "month"), &s.store.incidents()), req)
        }),
        ["embed"] => route!(api::embed(s, &view())),
        ["embed.js"] => route!(api::embed_js()),
        ["manifest.webmanifest"] => route!(api::manifest(s)),
        ["robots.txt"] => route!(api::robots()),
        _ => None,
    }
}

/// The router, without the cache and gzip around it.
pub fn route(s: &Service, req: &Req) -> Reply {
    let cleaned = clean_path(&req.path);
    if cleaned != req.path && req.method != "CONNECT" {
        let location = if req.query.is_empty() { cleaned } else { format!("{cleaned}?{}", req.query) };
        return redirect(307, &req.method, &location);
    }
    let owned: Vec<String> =
        req.path.split('/').skip(1).map(|p| unescape(p, false).unwrap_or_else(|| p.to_string())).collect();
    let parts: Vec<&str> = owned.iter().map(String::as_str).collect();
    let method = req.method.as_str();
    let get = method == "GET" || method == "HEAD";
    match parts.as_slice() {
        ["_", file] if get && !file.is_empty() => return static_file(req, file),
        ["services", slug] if get && !slug.is_empty() => return service_page(s, req, slug),
        ["api", "status"] => return status_json(s),
        ["api", "slo"] => {
            let report = s.prober.slo(s.cfg.slo, crate::now());
            return Reply::new(200)
                .with("content-type", "application/json")
                .with("cache-control", "no-store")
                .body(crate::gofmt::indent(&report));
        }
        ["health"] => return health(s),
        _ => {}
    }
    if (get || method == "OPTIONS")
        && let Some(reply) = public_read(s, req, &parts)
    {
        return reply;
    }
    let admin = match (method, parts.as_slice()) {
        ("POST", ["api", "admin", "incidents"]) => Some((Admin::CreateIncident, "")),
        ("POST", ["api", "admin", "incidents", id, "updates"]) => Some((Admin::IncidentUpdate, *id)),
        ("PATCH", ["api", "admin", "incidents", id]) => Some((Admin::PatchIncident, *id)),
        ("DELETE", ["api", "admin", "incidents", id]) => Some((Admin::DeleteIncident, *id)),
        ("POST", ["api", "admin", "maintenance"]) => Some((Admin::CreateMaintenance, "")),
        ("PATCH", ["api", "admin", "maintenance", id]) => Some((Admin::PatchMaintenance, *id)),
        ("POST", ["api", "admin", "maintenance", id, "cancel"]) => Some((Admin::CancelMaintenance, *id)),
        ("DELETE", ["api", "admin", "maintenance", id]) => Some((Admin::DeleteMaintenance, *id)),
        ("GET" | "HEAD", ["api", "admin", "announcements"]) => Some((Admin::ListAnnouncements, "")),
        ("POST", ["api", "admin", "announcements"]) => Some((Admin::CreateAnnouncement, "")),
        ("DELETE", ["api", "admin", "announcements", id]) => Some((Admin::DeleteAnnouncement, *id)),
        ("POST", ["api", "admin", "test-webhook"]) => Some((Admin::TestWebhook, "")),
        _ => None,
    };
    if let Some((which, id)) = admin
        && (!id.is_empty() || !parts.contains(&""))
    {
        return admin_route(s, req, which, id);
    }
    root(s, req, &unescape(&req.path, false).unwrap_or_else(|| req.path.clone()))
}

fn gzipped(req: &Req, mut reply: Reply) -> Reply {
    if !req.accepts_gzip() || req.method == "HEAD" {
        return reply;
    }
    let content_type = reply.header("content-type");
    let skip = !reply.header("content-encoding").is_empty()
        || reply.status == 204
        || reply.status == 304
        || content_type.starts_with("font/")
        || content_type.starts_with("image/avif");
    if !skip {
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        if gz.write_all(&reply.body).is_ok()
            && let Ok(body) = gz.finish()
        {
            reply.headers.remove("content-length");
            reply.set("content-encoding", "gzip");
            reply.body = body.into();
        }
    }
    reply.headers.append("vary", http::HeaderValue::from_static("Accept-Encoding"));
    reply
}

const MAX_CACHED: usize = 64;
const MAX_CACHED_BODY: usize = 4 << 20;

struct Entry {
    reply: Reply,
    version: u64,
    expires: Instant,
}

#[derive(Default)]
struct Cached {
    entries: HashMap<String, Entry>,
    flying: HashMap<String, Arc<OnceLock<Option<Reply>>>>,
}

/// Public GETs are reused for a moment, and never across a probe cycle or a write.
pub struct Cache {
    pub ttl: Duration,
    inner: Mutex<Cached>,
    pub hits: std::sync::atomic::AtomicU64,
    pub misses: std::sync::atomic::AtomicU64,
}

impl Cache {
    pub fn new(ttl: Duration) -> Cache {
        Cache { ttl, inner: Mutex::default(), hits: 0.into(), misses: 0.into() }
    }

    fn inner(&self) -> std::sync::MutexGuard<'_, Cached> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn cacheable(req: &Req) -> bool {
        let path = unescape(&req.path, false).unwrap_or_default();
        req.method == "GET" && path != "/health" && !path.starts_with("/api/admin")
    }

    pub fn serve(&self, version: u64, req: &Req, next: impl Fn() -> Reply) -> Reply {
        use std::sync::atomic::Ordering::Relaxed;
        if !Self::cacheable(req) {
            return next();
        }
        let mut key = req.uri();
        if req.accepts_gzip() {
            key = format!("gz|{key}");
        }
        let now = Instant::now();
        let (flight, leader) = {
            let mut inner = self.inner();
            if let Some(e) = inner.entries.get(&key)
                && e.version == version
                && now < e.expires
            {
                self.hits.fetch_add(1, Relaxed);
                return e.reply.clone();
            }
            match inner.flying.get(&key) {
                Some(f) => (f.clone(), false),
                None => {
                    let f = Arc::new(OnceLock::new());
                    inner.flying.insert(key.clone(), f.clone());
                    (f, true)
                }
            }
        };
        if !leader {
            return match flight.wait() {
                Some(reply) => {
                    self.hits.fetch_add(1, Relaxed);
                    reply.clone()
                }
                None => next(),
            };
        }
        self.misses.fetch_add(1, Relaxed);
        // Released whatever happens, so that a panic leaves nobody waiting.
        struct Release<'a>(&'a Cache, &'a str, &'a OnceLock<Option<Reply>>);
        impl Drop for Release<'_> {
            fn drop(&mut self) {
                self.0.inner().flying.remove(self.1);
                let _ = self.2.set(None);
            }
        }
        let release = Release(self, &key, &flight);
        let reply = next();
        if reply.status == 200 && reply.body.len() <= MAX_CACHED_BODY {
            let mut inner = self.inner();
            if !inner.entries.contains_key(&key) && inner.entries.len() >= MAX_CACHED {
                inner.entries.retain(|_, e| now < e.expires);
            }
            if inner.entries.contains_key(&key) || inner.entries.len() < MAX_CACHED {
                inner.entries.insert(key.clone(), Entry { reply: reply.clone(), version, expires: now + self.ttl });
            }
            drop(inner);
            let _ = flight.set(Some(reply.clone()));
        }
        drop(release);
        reply
    }
}

/// The whole handler: cache, then gzip, then the routes.
pub fn handle(s: &Service, req: &Req) -> Reply {
    let answer = || gzipped(req, route(s, req));
    match &s.cache {
        Some(cache) => cache.serve(s.state_version(), req, answer),
        None => answer(),
    }
}

/// The listener's handler: the body is read for the admin API alone, the page is drawn off the async threads.
pub fn handler(s: Arc<Service>) -> site_svc::web::Handler {
    Arc::new(move |request: http::Request<hyper::body::Incoming>| {
        let s = s.clone();
        Box::pin(async move {
            let (head, mut body) = request.into_parts();
            let mut req = Req {
                method: head.method.as_str().to_string(),
                path: head.uri.path().to_string(),
                query: head.uri.query().unwrap_or("").to_string(),
                headers: head.headers,
                ..Default::default()
            };
            let writes = matches!(req.method.as_str(), "POST" | "PATCH");
            if writes && req.path.starts_with("/api/admin/") && !s.cfg.admin_token.is_empty() {
                let token = req.headers.get("authorization").map_or(&[][..], |v| v.as_bytes());
                if api::authorise(&s.cfg.admin_token, token).is_ok() {
                    while req.body.len() <= api::MAX_ADMIN_BODY {
                        let Some(Ok(frame)) = body.frame().await else { break };
                        if let Some(data) = frame.data_ref() {
                            req.body.extend_from_slice(data);
                        }
                    }
                    req.body_cut = req.body.len() > api::MAX_ADMIN_BODY;
                    req.body.truncate(api::MAX_ADMIN_BODY);
                }
            }
            let reply = tokio::task::spawn_blocking(move || handle(&s, &req)).await.unwrap_or_else(|_| Reply::new(500));
            reply.into_response()
        })
    })
}
