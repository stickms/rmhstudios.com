//! The site's API in Rust (docs/rust-api.md): what an endpoint stands on, and the endpoints that have moved from Node.
//!
//! `rmh-web` hands every request under `/api/` to `Api::answer`. What `endpoints::all` does not list goes on to Node.

pub mod ai;
pub mod arcade_lists;
pub mod auth;
pub mod bus;
pub mod cache;
pub mod catalog;
pub mod chats;
pub mod client_ip;
pub mod coins;
pub mod compress;
pub mod cursor;
pub mod days;
pub mod db;
pub mod developer;
pub mod developer_input;
pub mod discord;
pub mod endpoint;
pub mod endpoints;
pub mod entitle;
pub mod explore_map;
pub mod fail;
pub mod fuzzy;
pub mod guard;
pub mod id;
pub mod idempotency;
pub mod js;
pub mod ledger;
pub mod limit;
pub mod llm;
pub mod mail;
pub mod media;
pub mod metrics;
pub mod multipart;
pub mod notify;
pub mod outbound;
pub mod paths;
pub mod people;
pub mod picture;
pub mod play_lists;
pub mod posts;
pub mod profile_modules;
pub mod progress;
pub mod push;
pub mod ranking;
pub mod redis;
pub mod reply;
pub mod restrictions;
pub mod safe_fetch;
pub mod scores;
pub mod session;
pub mod sniff;
pub mod steam;
pub mod storage;
pub mod stream;
pub mod time_cursor;
pub mod unfurl;
pub mod upsert;
pub mod valid;
pub mod video;
pub mod visible;
pub mod webhooks;
pub mod zod;
pub mod zone;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, header};
use http_body::Body;
use http_body_util::Empty;
use tokio_util::task::TaskTracker;

use endpoint::{Asked, Endpoint, Micro};
use paths::Params;
use reply::Reply;

/// What every endpoint works with.
pub struct App {
    /// Every write, and every read that must see what was just written.
    pub db: db::Db,
    /// Reads that may be a moment behind: the replica, where there is one (`dbRead`).
    pub read: db::Db,
    pub redis: Option<Arc<redis::Redis>>,
    /// The channels of the streams, shared with Node.
    pub bus: Arc<bus::Bus>,
    pub cache: Arc<cache::Cache>,
    /// Files (`storage::Storage`).
    pub storage: storage::Storage,
    pub limiter: limit::Limiter,
    pub build: Build,
    /// What the developer API's keys have used and is not written yet.
    pub usage: developer::Usage,
    keys: session::Keys,
    /// What sign-in needs from the environment.
    auth: auth::Config,
    /// The site's own origins, whose pages may write with a member's cookie.
    origins: Vec<String>,
    trusted_hops: usize,
    micro: Micro,
}

/// One of `PLAIN_CHARTS` (`lib/ops/series.ts`).
#[derive(Clone, serde::Deserialize)]
pub struct PlainChart {
    pub metric: String,
    pub title: String,
    pub unit: String,
}

/// What the Vite build knows and an endpoint needs (`scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    /// The `#rmh-prepaint` block of a reader who has chosen nothing.
    #[serde(skip)]
    pub prepaint: String,
    /// What Med Schools takes from its own files and lists.
    pub med: endpoints::med::Catalogue,
    /// How each item of the shop looks on who wears it, by its id.
    pub cosmetics: HashMap<String, js::Json>,
    /// The feed's cards of the games and the apps, in the order of the catalog.
    pub announcements: Announcements,
    /// The version of the pictures that posts are shared with.
    pub post_card: String,
    /// The Toolbox's tools, by their slugs.
    pub tools: Vec<String>,
    /// The keyboard shortcuts of the site, by their ids.
    pub shortcuts: Vec<String>,
    /// The same with the keys each has and where it is heard, to find two that meet.
    pub keymap: Vec<Shortcut>,
    /// The questions of the day for a day that none was written for.
    pub qotd_prompts: Vec<String>,
    /// The quests of a day, by their ids.
    pub daily_quests: Vec<String>,
    /// The games that heed a member's assists, in order.
    pub assisted_games: Vec<String>,
    /// The version of the pictures that stories are shared with.
    pub story_card: String,
    /// What the desk's mail and release notes are made with.
    pub mail: endpoints::admin_b_mail::Said,
    /// The games and businesses a post can be published under, as `/api/admin/publishing` lists them.
    pub publishing: js::Json,
    /// The businesses a Log can be from, the site's own first.
    pub businesses: Vec<String>,
    /// Every game, by its id.
    pub games: HashMap<String, Game>,
    /// What the site may say of a game or an app that is new, by its id.
    pub releases: HashMap<String, Release>,
    /// The games and the apps on Explore's map.
    pub map_games: Vec<Place>,
    pub map_apps: Vec<Place>,
    /// The first games and apps, as Explore's column lists them.
    pub official_builds: js::Json,
    /// What the games' own catalogues say.
    pub play: play_lists::PlayLists,
    /// The games whose saves the site keeps, in the order it lists them.
    pub saved_games: Vec<String>,
    /// What a score of each scored game may be, as the site lists them (`GAME_SCORE_RULES`).
    pub score_rules: Vec<js::Json>,
    pub arcade: arcade_lists::ArcadeLists,
    /// The first segments of the site's pages, as route views are counted by.
    pub known_routes: Vec<String>,
    /// The languages the site is served in.
    pub locales: Vec<String>,
    /// The apps that can be signed in to with an account, their names by their ids.
    pub oauth_apps: HashMap<String, String>,
    /// What can be achieved, in the order of the catalog.
    pub achievements: Vec<Achievement>,
    /// Where pictures are served from, or nothing where the site does it itself.
    pub cdn: String,
    /// The stylesheet and the Latin file of each typeface, by its id.
    pub faces: HashMap<String, Face>,
    /// The metric alarm rules of `lib/ops/alarm-rules.ts`.
    pub alarms: Vec<js::Json>,
    /// The charts without an alarm (`PLAIN_CHARTS` in `lib/ops/series.ts`).
    pub plain_charts: Vec<PlainChart>,
    /// `REPORT_ENTITY_TYPES`: the kinds of thing a report can be of.
    pub report_kinds: Vec<String>,
    /// Everything the shop sells.
    pub shop: catalog::Shop,
    pub themes: catalog::Themes,
    /// The games and apps, by their ids.
    pub titles: HashMap<String, catalog::Title>,
    /// The places that `Intl` knows by three letters.
    pub zones: HashMap<String, String>,
    /// `\p{Diacritic}`: the first and last character of each run, which a search does not look at.
    pub diacritics: Vec<(u32, u32)>,
    /// Every way a coin enters or leaves the economy, and how many of each shape.
    pub coin_flows: js::Json,
    pub supply_shape: js::Json,
    /// The games and apps a census counts: id, title, kind, href and whether playtime is tracked.
    pub census_catalogue: Vec<js::Json>,
    /// The English of the site's own notices, by their keys (`NOTICE_TEMPLATES`).
    pub notices: HashMap<String, String>,
    /// The quests, the arcade's challenges and the rules of scored games.
    pub progress: progress::Catalog,
    /// RMexcHange's instruments (`INSTRUMENTS`).
    #[serde(default)]
    pub exchange_instruments: Vec<endpoints::exchange::Instrument>,
    /// What the developer API's wrapper takes from the TypeScript catalogues.
    #[serde(default)]
    pub developer: developer::Catalog,
    /// What the datacenter sells, and how many of them a member may hold in a month.
    #[serde(default)]
    pub compute_packs: Vec<endpoints::datacenter::Pack>,
    #[serde(default)]
    pub most_compute_packs: i64,
}

#[derive(Clone, serde::Deserialize)]
pub struct Shortcut {
    pub id: String,
    pub keys: Vec<String>,
    pub scope: String,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Announcements {
    pub games: Vec<js::Json>,
    pub apps: Vec<js::Json>,
}

#[derive(Clone, serde::Deserialize)]
pub struct Face {
    pub sheet: String,
    pub latin: String,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub category: String,
    pub tier: String,
    pub coin_reward: f64,
    pub target: f64,
    #[serde(default)]
    pub secret: bool,
    pub group: Option<String>,
}

#[derive(Clone, serde::Deserialize)]
pub struct Game {
    pub title: String,
    pub href: String,
    pub image: Option<String>,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub is_game: bool,
    pub title: String,
    pub line: String,
    pub href: String,
    pub icon: Option<String>,
}

#[derive(Clone, serde::Deserialize)]
pub struct Place {
    pub key: String,
    pub title: String,
    pub href: String,
    pub image: Option<String>,
}

/// The headers every answer carries (`server/nitro/security-headers.ts`).
pub struct Security {
    pub enforced: String,
    pub report_only: String,
    pub reporting_endpoints: String,
}

/// A request's endpoint.
pub struct Found {
    template: &'static str,
    method: Method,
    params: Params,
}

pub struct Api {
    app: Arc<App>,
    /// The paths of `/api/auth` that are Rust's.
    auth: Arc<auth::Router>,
    endpoints: HashMap<(&'static str, Method), Endpoint>,
    security: Vec<(HeaderName, HeaderValue)>,
    /// The databases have answered once. Until then everything is Node's.
    ready: Arc<AtomicBool>,
}

/// Work that a request began and that goes on without it.
static WORK: LazyLock<TaskTracker> = LazyLock::new(TaskTracker::new);

/// Work that goes on beside an answer, such as a send to another site. A stop waits for it.
pub fn beside(work: impl Future<Output = ()> + Send + 'static) {
    WORK.spawn(work);
}

/// Waits until no such work is left. For a stop, once no request can come any more.
pub async fn settled() {
    WORK.close();
    WORK.wait().await;
}

/// Whether somebody wrote "no" in a switch, however they write it.
pub fn is_off(switch: &str) -> bool {
    std::env::var(switch).is_ok_and(|said| says_no(&said))
}

fn says_no(said: &str) -> bool {
    matches!(said.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no")
}

/// What `work` finds within `patience`, or None. `work` goes on to its end by itself, so what it finds is in the cache for
/// the next who asks and its connection is whole. **Never put a time limit on a query itself**: a query that is dropped
/// halfway is still running on its connection.
pub async fn in_time<T: Send + 'static>(
    patience: Duration,
    work: impl Future<Output = T> + Send + 'static,
) -> Option<T> {
    tokio::time::timeout(patience, WORK.spawn(work)).await.ok()?.ok()
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

impl App {
    /// An `App` for a process that answers no request (`rmh-jobs`): the same database, Redis, files and cache, and
    /// nothing that signs a member in. `BETTER_AUTH_SECRET` is what signs a link in a mail. Call it on the runtime.
    pub fn for_worker(db: db::Db, build: Build) -> Result<Arc<App>, String> {
        let redis = redis_from_env()?;
        let secret = set("BETTER_AUTH_SECRET").or_else(|| set("AUTH_SECRET")).unwrap_or_default();
        let site = set("BETTER_AUTH_URL");
        let read = replica(&db)?;
        let auth = auth::Config::from_environment(&secret, site.as_deref().unwrap_or("http://localhost:7005"))?;
        let app = Arc::new(App {
            cache: cache::Cache::new(redis.clone()),
            limiter: limit::Limiter::new(redis.clone(), std::env::var("RATE_LIMIT_MULTIPLIER").ok().as_deref()),
            keys: session::Keys::new(&secret, auth.secure),
            auth,
            origins: origins(&[site, set("SITE_URL")]),
            trusted_hops: 1,
            micro: Micro::new(None),
            usage: developer::Usage::default(),
            db,
            read,
            bus: bus::Bus::new(redis.clone()),
            redis,
            build,
            storage: storage::Storage::from_env(),
        });
        if let Some(redis) = &app.redis {
            redis.start();
        }
        app.cache.start();
        app.bus.start();
        Ok(app)
    }
}

fn redis_from_env() -> Result<Option<Arc<redis::Redis>>, String> {
    let Some(url) = set("REDIS_URL").or_else(|| set("REDIS_CONNECTION_STRING")) else { return Ok(None) };
    let redis = redis::Redis::open(&url, set("REDIS_STATE_URL").as_deref());
    Ok(Some(Arc::new(redis.map_err(|why| format!("REDIS_URL {why}"))?)))
}

/// The replica, where there is one, else the database itself.
fn replica(db: &db::Db) -> Result<db::Db, String> {
    Ok(match set("DATABASE_REPLICA_URL") {
        Some(url) => {
            db::Db::open(&url, "DATABASE_REPLICA_POOL_SIZE").map_err(|why| format!("DATABASE_REPLICA_URL {why}"))?
        }
        None => db.clone(),
    })
}

impl Api {
    /// The API as the environment says, or why there is none, which leaves all of it to Node:
    ///
    /// `WEB_RS_API=0` turns it off. `WEB_RS_API_OFF` names endpoints that stay Node's, with or without a method and with
    /// commas between them: `/api/viewer,POST /api/things/$id`. A name in it that nothing has turns all of it off.
    ///
    /// Whatever it cannot do exactly as Node does also turns it off: a database or a Redis that asks for TLS, no Redis
    /// address it can read (the two would count a client's requests apart), or no secret to check sessions with.
    pub fn open(build: Build, security: &Security) -> Result<Api, String> {
        Api::open_with(build, security, Vec::new())
    }

    /// `open`, with the endpoints of another crate beside the API's own.
    pub fn open_with(build: Build, security: &Security, more: Vec<Endpoint>) -> Result<Api, String> {
        if is_off("WEB_RS_API") {
            return Err("turned off (WEB_RS_API=0)".to_owned());
        }
        let missing = |name: &str| format!("{name} is not set");
        let secret = set("BETTER_AUTH_SECRET").or_else(|| set("AUTH_SECRET"));
        let secret = secret.ok_or_else(|| missing("BETTER_AUTH_SECRET"))?;
        // Node then signs with the first of a list and takes them all.
        if set("BETTER_AUTH_SECRETS").is_some() {
            return Err("BETTER_AUTH_SECRETS is set, and Rust checks one secret".to_owned());
        }
        let site = set("BETTER_AUTH_URL").ok_or_else(|| missing("BETTER_AUTH_URL"))?;
        let url = set("DATABASE_URL").ok_or_else(|| missing("DATABASE_URL"))?;
        let db = db::Db::open(&url, "DATABASE_POOL_SIZE").map_err(|why| format!("DATABASE_URL {why}"))?;
        let read = replica(&db)?;
        let redis = redis_from_env()?;
        let auth = auth::Config::from_environment(&secret, &site)?;
        let hops = set("TRUST_PROXY_HOPS").as_deref().map_or(Some(1.0), js::parse_int).unwrap_or(1.0);
        let app = App {
            cache: cache::Cache::new(redis.clone()),
            limiter: limit::Limiter::new(redis.clone(), std::env::var("RATE_LIMIT_MULTIPLIER").ok().as_deref()),
            keys: session::Keys::new(&secret, auth.secure),
            auth,
            origins: origins(&[Some(site), set("SITE_URL")]),
            trusted_hops: hops.max(1.0) as usize,
            micro: Micro::new(std::env::var("API_RESPONSE_CACHE_ENTRIES").ok().as_deref()),
            usage: developer::Usage::default(),
            db,
            read,
            bus: bus::Bus::new(redis.clone()),
            redis,
            build,
            storage: storage::Storage::from_env(),
        };
        let off = std::env::var("WEB_RS_API_OFF").unwrap_or_default();
        let mut of_auth = Vec::new();
        let router = auth::Router::new(&app.auth, &off, &mut of_auth);
        let rest: Vec<&str> =
            off.split(',').map(str::trim).filter(|name| !of_auth.iter().any(|of| of == name)).collect();
        let endpoints = switched(joined(endpoints::all(), more), &rest.join(","))?;
        let mut headers = vec![
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "strict-origin-when-cross-origin"),
            (HeaderName::from_static("x-permitted-cross-domain-policies"), "none"),
            (header::CONTENT_SECURITY_POLICY, &security.enforced),
            (header::CONTENT_SECURITY_POLICY_REPORT_ONLY, &security.report_only),
            (HeaderName::from_static("reporting-endpoints"), &security.reporting_endpoints),
        ];
        let security = headers
            .drain(..)
            .map(|(name, value)| Ok((name, HeaderValue::from_str(value).map_err(|e| e.to_string())?)))
            .collect::<Result<_, String>>()?;
        Ok(Api { app: Arc::new(app), auth: Arc::new(router), endpoints, security, ready: Arc::default() })
    }

    /// What runs beside the requests. Call it once, on the runtime.
    pub fn start(&self) {
        let app = &self.app;
        if let Some(redis) = &app.redis {
            redis.start();
        }
        app.cache.start();
        app.bus.start();
        tokio::spawn(app.db.clone().tidy());
        tokio::spawn(app.read.clone().tidy());
        let (db, read) = (app.db.clone(), app.read.clone());
        tokio::spawn(metrics::publish(app.redis.clone(), move || db.state(&read)));
        tokio::spawn(prove(app.clone(), self.ready.clone()));
    }

    /// What the endpoints work with, for what runs beside them and for tests.
    pub fn app(&self) -> &Arc<App> {
        &self.app
    }

    pub fn len(&self) -> usize {
        self.endpoints.len() + self.auth.len()
    }

    pub fn is_empty(&self) -> bool {
        self.endpoints.is_empty() && self.auth.is_empty()
    }

    /// Which of its endpoints a request is for. None when it is Node's.
    pub fn find(&self, method: &Method, path: &str) -> Option<Found> {
        if !self.ready.load(Ordering::Relaxed) {
            return None;
        }
        if self.auth.takes(method, path) {
            return Some(Found { template: auth::TEMPLATE, method: method.clone(), params: Params::default() });
        }
        let (template, params) = paths::find(path)?;
        let has = |method: &Method| self.endpoints.contains_key(&(template, method.clone()));
        // A `HEAD` is a `GET` without its body.
        let method = if *method == Method::HEAD && !has(method) { &Method::GET } else { method };
        has(method).then(|| Found { template, method: method.clone(), params })
    }

    /// The answer to a request, whole and with every header it is sent with. The request itself when its endpoint left it
    /// to Node, without its body: only a `GET` can be left.
    pub async fn answer<B>(
        self: &Arc<Self>,
        found: Found,
        request: Request<B>,
    ) -> Result<Response<Bytes>, Box<Request<()>>>
    where
        B: Body<Data = Bytes> + Send + 'static,
    {
        let started = Instant::now();
        let (mut parts, body) = request.into_parts();
        let trace = trace(&parts.headers);
        let https = client_ip::header(&parts.headers, "x-forwarded-proto")
            .is_some_and(|proto| proto.split(',').next().is_some_and(|proto| proto.trim() == "https"));
        let query = parts.uri.query().unwrap_or_default();
        let Some(reply) =
            self.run(found, parts.method.clone(), parts.uri.path(), query, parts.headers.clone(), body, false).await
        else {
            for name in [header::CONTENT_LENGTH, header::TRANSFER_ENCODING] {
                parts.headers.remove(name);
            }
            return Err(Request::from_parts(parts, ()).into());
        };
        let mut response = Response::new(reply.body);
        *response.status_mut() = reply.status;
        *response.headers_mut() = reply.headers;
        if let Some(stream) = reply.stream {
            response.extensions_mut().insert(stream);
        }
        let headers = response.headers_mut();
        if !headers.contains_key(header::CACHE_CONTROL) {
            let kept = if headers.contains_key(header::ETAG) { "private, no-cache" } else { "private, no-store" };
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(kept));
        }
        // A file that sandboxes itself carries its whole policy, and Node adds `nosniff` alone (`carriesFramePolicy`).
        let framed = headers
            .get(header::CONTENT_SECURITY_POLICY)
            .and_then(|policy| policy.to_str().ok())
            .is_some_and(|policy| policy.split(';').any(|part| part.split_whitespace().next() == Some("sandbox")));
        for (name, value) in &self.security {
            if !headers.contains_key(name) && (!framed || name == header::X_CONTENT_TYPE_OPTIONS) {
                headers.insert(name, value.clone());
            }
        }
        if https && !framed && !headers.contains_key(header::STRICT_TRANSPORT_SECURITY) {
            let year = HeaderValue::from_static("max-age=31536000; includeSubDomains");
            headers.insert(header::STRICT_TRANSPORT_SECURITY, year);
        }
        let took = started.elapsed().as_secs_f64() * 1000.0;
        if let Ok(timing) = HeaderValue::from_str(&format!("rust, trace;desc=\"{trace}\", total;dur={took:.1}")) {
            headers.append("server-timing", timing);
        }
        Ok(response)
    }

    /// The answer to a `GET` that a page of ours is drawn from, without HTTP. Every check is made as for a request from
    /// outside but one: it does not count against the reader's rate limit, for the page asks and not they, and Node's
    /// pages count nothing either. None when it is Node's to give.
    pub async fn inside(self: &Arc<Self>, address: &str, reader: &HeaderMap) -> Option<Reply> {
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        let found = self.find(&Method::GET, path)?;
        self.run(found, Method::GET, path, query, reader.clone(), Empty::<Bytes>::new(), true).await
    }

    /// Runs to its end even if the reader leaves: a write must not stop halfway.
    #[expect(clippy::too_many_arguments, reason = "the parts of one request, given once")]
    async fn run<B>(
        self: &Arc<Self>,
        Found { template, method: of, params }: Found,
        method: Method,
        path: &str,
        query: &str,
        headers: HeaderMap,
        body: B,
        inner: bool,
    ) -> Option<Reply>
    where
        B: Body<Data = Bytes> + Send + 'static,
    {
        let api = self.clone();
        let asked = Asked {
            method,
            path: path.to_owned(),
            query: query.to_owned(),
            params,
            headers: headers.into(),
            body,
            inner,
        };
        let name: &'static str = match of {
            Method::GET => "GET",
            Method::POST => "POST",
            Method::PUT => "PUT",
            Method::PATCH => "PATCH",
            Method::DELETE => "DELETE",
            _ => "OTHER",
        };
        if template == auth::TEMPLATE {
            let work = async move {
                let started = Instant::now();
                let Asked { method, path, query, headers, body, .. } = asked;
                let answered = auth::answer(api.app.clone(), &api.auth, method, &path, &query, headers, body);
                let (reply, queries) = metrics::counted(auth::TEMPLATE, answered).await;
                metrics::request(name, auth::TEMPLATE, reply.status.as_u16(), started.elapsed(), queries);
                Some(reply)
            };
            return match WORK.spawn(work).await {
                Ok(reply) => reply,
                Err(_) => {
                    metrics::error(&format!("{name} {path}"), "it panicked", None);
                    Some(Reply::error(500, "Internal Server Error"))
                }
            };
        }
        let work = async move {
            let started = Instant::now();
            let Some(endpoint) = api.endpoints.get(&(template, of)) else {
                return Some(Reply::error(500, "Internal Server Error"));
            };
            let (reply, queries) = metrics::counted(template, endpoint::answer(api.app.clone(), endpoint, asked)).await;
            if let Some(reply) = &reply {
                metrics::request(name, template, reply.status.as_u16(), started.elapsed(), queries);
            }
            reply
        };
        match WORK.spawn(work).await {
            Ok(reply) => reply,
            Err(_) => {
                metrics::error(&format!("{name} {template}"), "it panicked", None);
                Some(Reply::error(500, "Internal Server Error"))
            }
        }
    }
}

/// The API's own endpoints and those of another crate (`more`). One that both have is the API's own: two crates that
/// came to the same address by two ways must not take the whole API down.
fn joined(mut all: Vec<Endpoint>, more: Vec<Endpoint>) -> Vec<Endpoint> {
    for endpoint in more {
        if all.iter().any(|own| own.path == endpoint.path && own.method == endpoint.method) {
            eprintln!("[api] {} {} is the API's own too, which answers it", endpoint.method, endpoint.path);
        } else {
            all.push(endpoint);
        }
    }
    all
}

/// The endpoints without those that `off` names. An endpoint that is declared wrongly, or a name nothing has, is an
/// error: somebody who turns one off in a hurry must hear that they did not.
fn switched(all: Vec<Endpoint>, off: &str) -> Result<HashMap<(&'static str, Method), Endpoint>, String> {
    let mut endpoints = HashMap::new();
    for endpoint in all {
        if let Some(mistake) = endpoint.mistake() {
            return Err(mistake);
        }
        let name = (endpoint.path, endpoint.method.clone());
        if endpoints.insert(name, endpoint).is_some_and(|other| {
            eprintln!("[api] {} {} is there twice", other.method, other.path);
            true
        }) {
            return Err("an endpoint is there twice".to_owned());
        }
    }
    let there: Vec<(&'static str, Method)> = endpoints.keys().cloned().collect();
    for name in off.split(',').map(str::trim).filter(|name| !name.is_empty()) {
        let (method, path) =
            name.split_once(char::is_whitespace).map_or((None, name), |(method, path)| (Some(method), path.trim()));
        let is_named = |(known, of): &(&'static str, Method)| {
            *known == path && method.is_none_or(|method| method.eq_ignore_ascii_case(of.as_str()))
        };
        if !there.iter().any(is_named) {
            return Err(format!("WEB_RS_API_OFF names {name}, which Rust does not have"));
        }
        endpoints.retain(|name, _| !is_named(name));
    }
    Ok(endpoints)
}

/// Asks both databases something, again and again until they answer. Before that Rust would refuse what Node, which may
/// reach them where Rust cannot, answers.
async fn prove(app: Arc<App>, ready: Arc<AtomicBool>) {
    for tries in 0u32.. {
        let ask = |db: db::Db| async move { db.one("db.ready", "select 1", &[]).await };
        let (db, read) = tokio::join!(ask(app.db.clone()), ask(app.read.clone()));
        match db.and(read) {
            Ok(_) => break,
            Err(fail) if tries % 30 == 0 => eprintln!("[api] Node's until the database answers: {fail:?}"),
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_millis(u64::from(200 * (tries + 1)).min(2000))).await;
    }
    ready.store(true, Ordering::Relaxed);
    println!("[api] the database answers, and Rust with it");
}

fn origins(urls: &[Option<String>]) -> Vec<String> {
    let mut all = vec!["https://rmhstudios.com".to_owned(), "https://www.rmhstudios.com".to_owned()];
    for url in urls.iter().flatten().filter_map(|url| url.parse::<http::Uri>().ok()) {
        if let (Some(scheme), Some(host)) = (url.scheme_str(), url.host()) {
            let usual = matches!((scheme, url.port_u16()), (_, None) | ("https", Some(443)) | ("http", Some(80)));
            let port = url.port_u16().filter(|_| !usual).map(|port| format!(":{port}")).unwrap_or_default();
            all.push(format!("{scheme}://{}{port}", host.to_ascii_lowercase()));
        }
    }
    all
}

/// The trace a request belongs to: the one it names (`traceparent`), or a new one.
fn trace(headers: &HeaderMap) -> String {
    let hex = |text: &str, len: usize| {
        text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit()) && text.bytes().any(|b| b != b'0')
    };
    let named = client_ip::header(headers, "traceparent").and_then(|parent| {
        let parent = parent.trim().to_ascii_lowercase();
        let parts: Vec<&str> = parent.split('-').collect();
        match parts[..] {
            ["00", trace, span, flags] if hex(trace, 32) && hex(span, 16) && flags.len() == 2 => Some(trace.to_owned()),
            _ => None,
        }
    });
    named.unwrap_or_else(id::hex::<16>)
}

#[cfg(test)]
mod tests;
