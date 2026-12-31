//! One endpoint: what it is called, who may ask, how often, and what it does. `defineHandler` and `implement`
//! (`lib/api/handler.server.ts`) in Rust. The order of the checks is theirs and is in one place, `answer`: whoever
//! writes an endpoint says what it needs and cannot leave a check out.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use bytes::{Bytes, BytesMut};
use futures_util::FutureExt;
use http::{HeaderMap, HeaderName, Method, StatusCode, header};
use http_body::Body;
use http_body_util::BodyExt;
use sha1::{Digest, Sha1};

use crate::App;
use crate::cache::Lru;
use crate::client_ip::{client_ip, header, limited};
use crate::entitle::{self, Feature};
use crate::fail::Fail;
use crate::idempotency::{self, Claim};
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::paths::Params;
use crate::reply::{Answer, Reply};
use crate::session::{self, Known, User};

/// Who may ask (`auth`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// Signed in, else 401. What an endpoint is unless it says otherwise.
    Member,
    /// 401 for nobody, 403 for a member who is no admin.
    Admin,
    /// Anybody, and the endpoint is told who.
    Anybody,
    /// Anybody, and nobody looks who.
    Unasked,
}

/// How long an answer may be kept, and by whom (`CacheSpec`). Seconds.
#[derive(Clone, Copy, Debug)]
pub struct Cached {
    /// The same for every reader, so that Cloudflare may give one's answer to the next.
    pub public: bool,
    pub max_age: u32,
    pub shared_max_age: Option<u32>,
    pub stale: Option<u32>,
    pub vary: &'static [&'static str],
}

/// `CACHE_POLICY` (`lib/api/cache-policies.ts`).
pub const LEADERBOARD: Cached = Cached::public(30).shared(60).stale(300);
pub const LIVE_LIST: Cached = Cached::public(15).shared(30).stale(60);
pub const DERIVED_CONTENT: Cached = Cached::public(300).shared(3600).stale(86_400);
pub const ARCHIVE: Cached = Cached::public(300).shared(900).stale(3600);

impl Cached {
    pub const fn private(max_age: u32) -> Cached {
        Cached { public: false, max_age, shared_max_age: None, stale: None, vary: &[] }
    }

    pub const fn public(max_age: u32) -> Cached {
        Cached { public: true, ..Cached::private(max_age) }
    }

    pub const fn shared(self, seconds: u32) -> Cached {
        Cached { shared_max_age: Some(seconds), ..self }
    }

    pub const fn stale(self, seconds: u32) -> Cached {
        Cached { stale: Some(seconds), ..self }
    }

    pub const fn vary(self, names: &'static [&'static str]) -> Cached {
        Cached { vary: names, ..self }
    }

    fn headers(&self) -> [(HeaderName, String); 2] {
        let mut control = format!("{}, max-age={}", if self.public { "public" } else { "private" }, self.max_age);
        if let Some(seconds) = self.shared_max_age.filter(|_| self.public) {
            control.push_str(&format!(", s-maxage={seconds}"));
        }
        if let Some(seconds) = self.stale {
            control.push_str(&format!(", stale-while-revalidate={seconds}"));
        }
        let mut vary = vec!["Accept-Encoding"];
        vary.extend((!self.public).then_some("Cookie"));
        vary.extend(self.vary);
        [(header::CACHE_CONTROL, control), (header::VARY, vary.join(", "))]
    }
}

/// The part of the address behind `?`.
#[derive(Clone, Debug, Default)]
pub struct Query(Vec<(String, String)>);

impl Query {
    /// `url.searchParams.get(name)`: the first of several.
    pub fn first(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }

    /// `.strict()` on a `query` schema: nothing but these.
    pub fn only(&self, names: &[&str]) -> Result<(), Invalid> {
        if self.0.iter().all(|(known, _)| names.contains(&known.as_str())) { Ok(()) } else { Err(Invalid::Query) }
    }

    /// What a `query` schema sees, the last of several.
    pub fn last(&self, name: &str) -> Option<&str> {
        self.0.iter().rev().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }

    /// The names that are there, for a `.strict()` schema.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }
}

/// What came with a request, for `Input::read`.
pub struct Given<'a> {
    /// The body, or `Null` when there is none or it is no JSON, which a schema then refuses.
    pub body: &'a Json,
    pub query: &'a Query,
    /// The body's bytes, for an input with `RAW`, and what the sender says they are.
    pub raw: &'a Bytes,
    pub content_type: &'a str,
}

/// Why it was not taken. The reader is told no more than Node tells them.
pub enum Invalid {
    Body,
    Query,
    /// `verboseValidationErrors`, or `invalid`.
    Saying(Box<Reply>),
}

/// What an endpoint takes, checked before it runs (`body` and `query`).
pub trait Input: Sized + Send + 'static {
    /// Reads the body, which costs memory, so say it only where there is one.
    const BODY: bool = false;
    /// Takes the bytes (`Given::raw`) and not JSON.
    const RAW: bool = false;
    fn read(given: Given<'_>) -> Result<Self, Invalid>;
}

impl Input for () {
    fn read(_: Given<'_>) -> Result<Self, Invalid> {
        Ok(())
    }
}

/// The query unread, for an endpoint that takes any.
impl Input for Query {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(given.query.clone())
    }
}

/// The body as JSON, unchecked. `null` when there is none.
impl Input for Json {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(given.body.clone())
    }
}

/// What an endpoint has at hand while it answers.
pub struct Ctx {
    pub app: Arc<App>,
    pub params: Params,
    pub headers: Arc<HeaderMap>,
    pub known: Option<Known>,
    /// The method as it was asked: a `HEAD` that a `GET` answers is still a `HEAD`.
    pub method: Method,
    /// The path as it was sent.
    pub path: String,
    /// What follows `?`.
    pub query: Query,
    /// The body unread, for an endpoint that reads it itself (`reads_itself`).
    pub body: Mutex<Option<RawBody>>,
}

/// A body that nobody has read. An error says only that it broke off.
pub type RawBody = Pin<Box<dyn Body<Data = Bytes, Error = ()> + Send>>;

impl std::ops::Deref for Ctx {
    type Target = App;
    fn deref(&self) -> &App {
        &self.app
    }
}

impl Ctx {
    /// The reader, on an endpoint for members. Should the endpoint be anybody's after all, nobody is refused here.
    pub fn me(&self) -> Result<&User, Fail> {
        self.member().ok_or_else(|| Reply::error(401, "Unauthorized").into())
    }

    pub fn member(&self) -> Option<&User> {
        self.known.as_ref().map(|known| &known.user)
    }

    pub fn is_admin(&self) -> bool {
        self.member().is_some_and(|user| user.is_admin)
    }

    /// A part of the path that varies, by its name in the template.
    pub fn param(&self, name: &str) -> &str {
        self.params.iter().find(|(known, _)| *known == name).map_or("", |(_, value)| value)
    }

    pub fn header(&self, name: &str) -> Option<String> {
        header(&self.headers, name)
    }

    pub fn cookie(&self) -> String {
        self.header("cookie").unwrap_or_default()
    }

    pub fn ip(&self) -> String {
        client_ip(&self.headers, self.app.trusted_hops)
    }
}

type Work = Pin<Box<dyn Future<Output = Result<Reply, Fail>> + Send>>;
type Prepare = Box<dyn Fn(Ctx, Given<'_>) -> Result<Work, Invalid> + Send + Sync>;

pub struct Endpoint {
    pub method: Method,
    /// Its template in the site's own spelling, `/api/things/$id`.
    pub path: &'static str,
    who: Who,
    limit: Option<Limit>,
    unlimited_admin: bool,
    banned_too: bool,
    feature: Option<Feature>,
    has_body: bool,
    raw_body: bool,
    members_body: bool,
    empty_body: bool,
    own_body: bool,
    most_body: Option<usize>,
    idempotent: bool,
    cached: Option<Cached>,
    etag: Option<bool>,
    micro: bool,
    raw: bool,
    prepare: Prepare,
}

/// `DEFAULT_JSON_LIMIT`.
const MOST_BODY: usize = 1_000_000;
const MOST_ETAG: usize = 256 * 1024;

/// An endpoint for members, unless it is told otherwise. `run` gets what `I` read.
pub fn endpoint<I, F, R>(
    method: Method,
    path: &'static str,
    run: impl Fn(Ctx, I) -> F + Send + Sync + 'static,
) -> Endpoint
where
    I: Input,
    F: Future<Output = Result<R, Fail>> + Send + 'static,
    R: Answer,
{
    let prepare: Prepare = Box::new(move |ctx, given| {
        let run = run(ctx, I::read(given)?);
        Ok(Box::pin(async { run.await?.reply() }))
    });
    Endpoint {
        method,
        path,
        who: Who::Member,
        limit: None,
        unlimited_admin: false,
        banned_too: false,
        feature: None,
        has_body: I::BODY,
        raw_body: I::RAW,
        members_body: false,
        empty_body: false,
        own_body: false,
        most_body: None,
        idempotent: false,
        cached: None,
        etag: None,
        micro: true,
        raw: false,
        prepare,
    }
}

impl Endpoint {
    /// `auth`.
    pub fn for_whom(self, who: Who) -> Self {
        Endpoint { who, ..self }
    }

    /// `rateLimit`.
    pub fn limit(self, limit: Limit) -> Self {
        Endpoint { limit: Some(limit), ..self }
    }

    /// `rateLimitExemptAdmin`.
    pub fn admins_unlimited(self) -> Self {
        Endpoint { unlimited_admin: true, ..self }
    }

    /// `allowBanned`: what a banned member still needs, an appeal or leaving.
    pub fn banned_too(self) -> Self {
        Endpoint { banned_too: true, ..self }
    }

    /// `feature`.
    pub fn feature(self, feature: Feature) -> Self {
        Endpoint { feature: Some(feature), ..self }
    }

    /// `allowEmptyBody`.
    pub fn empty_body(self) -> Self {
        Endpoint { empty_body: true, ..self }
    }

    /// No `body` schema, and the handler calls `request.json()` itself: to that a byte order mark is no JSON.
    pub fn own_body(self) -> Self {
        Endpoint { own_body: true, ..self }
    }

    /// `maxBodyBytes`.
    pub fn most_body(self, bytes: usize) -> Self {
        Endpoint { most_body: Some(bytes), ..self }
    }

    /// Nothing is read from whoever is not signed in: for an endpoint that takes anybody, refuses a stranger in its own
    /// words and may be sent many megabytes.
    pub fn body_for_members(self) -> Self {
        Endpoint { members_body: true, ..self }
    }

    /// `idempotent`.
    pub fn idempotent(self) -> Self {
        Endpoint { idempotent: true, ..self }
    }

    /// `cache`.
    pub fn cached(self, cached: Cached) -> Self {
        Endpoint { cached: Some(cached), ..self }
    }

    /// `etag`, which an endpoint with `cached` has anyway.
    pub fn etag(self, on: bool) -> Self {
        Endpoint { etag: Some(on), ..self }
    }

    /// `microCache: false`.
    pub fn not_micro(self) -> Self {
        Endpoint { micro: false, ..self }
    }

    /// A route that is no `defineHandler` in Node: it asks who is there, counts, reads its body and says who may keep
    /// the answer by itself. Nothing of that is done for it, so it is only for what has a wrapper of its own that does
    /// (`developer.rs`).
    pub fn reads_itself(self) -> Self {
        Endpoint { who: Who::Unasked, raw: true, ..self }
    }

    /// What is wrong with how it is declared. A server with such an endpoint does not start its API.
    pub fn mistake(&self) -> Option<String> {
        let wrong = |why: &str| Some(format!("{} {}: {why}", self.method, self.path));
        if !crate::paths::exists(self.path) {
            return wrong("the site has no such endpoint (`pnpm api:routes`)");
        }
        if self.cached.is_some_and(|cached| cached.public) {
            if matches!(self.who, Who::Member | Who::Admin) {
                return wrong("a public answer would show one member's to the next");
            }
            if self.feature.is_some() {
                return wrong("what a plan opens is never public");
            }
        }
        if self.feature.is_some() && self.who == Who::Unasked {
            return wrong("a plan is somebody's, and nobody is asked who they are");
        }
        if self.idempotent && matches!(self.method, Method::GET | Method::HEAD) {
            return wrong("a read is not done twice");
        }
        None
    }

    fn wants_etag(&self) -> bool {
        self.etag.unwrap_or(self.cached.is_some())
    }

    /// How long its answers may be given again from memory. Zero for one that depends on anything but its address.
    fn micro_ttl(&self, app: &App) -> Duration {
        let Some(cached) = self.cached.filter(|cached| {
            cached.public
                && cached.vary.is_empty()
                && self.who == Who::Unasked
                && self.feature.is_none()
                && !self.idempotent
                && self.micro
                && app.micro.most > 0
        }) else {
            return Duration::ZERO;
        };
        Duration::from_secs(cached.shared_max_age.unwrap_or(0).min(30).into())
    }
}

/// One request, as far as `answer` cares.
pub struct Asked<B> {
    pub method: Method,
    pub path: String,
    pub query: String,
    pub params: Params,
    pub headers: Arc<HeaderMap>,
    pub body: B,
    /// A page of ours asks (`Api::inside`), which is the only one that can say so. The rate limit alone heeds it.
    pub inner: bool,
}

fn is_read(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// A write that carries the session cookie and that a browser sent from a page of another origin
/// (`lib/api/cross-site.ts`).
pub(crate) fn is_cross_site(app: &App, method: &Method, headers: &HeaderMap, cookie: &str) -> bool {
    if is_read(method) || !session::may_be_known(cookie) {
        return false;
    }
    let origin = header(headers, "origin").filter(|origin| !origin.is_empty());
    let trusted = |origin: Option<&str>| {
        origin.filter(|origin| *origin != "null").is_some_and(|origin| {
            app.origins.iter().any(|known| known == origin)
                // The address it was sent to, which behind the proxy is http to both servers.
                || header(headers, "host").is_some_and(|host| origin == format!("http://{host}"))
        })
    };
    match header(headers, "sec-fetch-site").map(|site| js::trim(&site).to_ascii_lowercase()).as_deref() {
        Some("same-origin" | "none") => false,
        Some(site) if !site.is_empty() => !trusted(origin.as_deref()),
        _ => origin.is_some() && !trusted(origin.as_deref()),
    }
}

/// How long a body may take to come. Without an end, a few slow senders would hold a connection each for good.
pub(crate) const BODY_PATIENCE: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq)]
pub(crate) enum Unread {
    TooLong,
    TooSlow,
    /// It broke off.
    Broken,
}

/// Reads a body up to `most` bytes.
pub(crate) async fn read_body<B>(body: B, most: usize, patience: Duration) -> Result<Bytes, Unread>
where
    B: Body<Data = Bytes> + Send,
{
    tokio::time::timeout(patience, whole_body(body, most)).await.unwrap_or(Err(Unread::TooSlow))
}

async fn whole_body<B>(body: B, most: usize) -> Result<Bytes, Unread>
where
    B: Body<Data = Bytes> + Send,
{
    let mut body = std::pin::pin!(body);
    let mut whole = BytesMut::new();
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.map_err(|_| Unread::Broken)?.into_data() else { continue };
        if whole.len() + data.len() > most {
            return Err(Unread::TooLong);
        }
        whole.extend_from_slice(&data);
    }
    Ok(whole.freeze())
}

fn declared_length(headers: &HeaderMap) -> f64 {
    header(headers, "content-length").map_or(0.0, |length| js::number(&length))
}

/// Hyper may close the connection while the client is still writing an ignored or refused body.
/// Discard a small remainder without buffering it. Never wait indefinitely for a slow upload.
pub(crate) async fn discard<B: Body<Data = Bytes> + Unpin>(body: &mut B) {
    const LIMIT: usize = 2 * MOST_BODY;
    if body.is_end_stream() || body.size_hint().lower() > LIMIT as u64 {
        return;
    }
    let drain = async {
        let mut left = LIMIT;
        while let Some(Ok(frame)) = body.frame().await {
            if let Some(data) = frame.data_ref() {
                let Some(rest) = left.checked_sub(data.len()) else { break };
                left = rest;
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(1), drain).await;
}

/// The answer to one request, every check first.
/// None when the endpoint left it to Node (`Fail::Node`).
pub async fn answer<B>(app: Arc<App>, endpoint: &Endpoint, asked: Asked<B>) -> Option<Reply>
where
    B: Body<Data = Bytes> + Send + 'static,
{
    let label = format!("{} {}", endpoint.method, endpoint.path);
    let broke = |why: &str| {
        crate::metrics::error(&label, why, None);
        Some(Reply::error(500, "Internal Server Error"))
    };
    let Asked { method, path, query, params, headers, body, inner } = asked;
    let result = if endpoint.raw {
        // Its wrapper reads the body itself and nobody is left to drain what it does not read.
        let unread: RawBody = Box::pin(body.map_err(|_| ()));
        let request =
            Asked { method, path, query, params, headers, body: http_body_util::Empty::<Bytes>::new(), inner };
        checked(app, endpoint, request, Some(unread)).await
    } else {
        let mut body = std::pin::pin!(body);
        let request = Asked { method, path, query, params, headers, body: body.as_mut(), inner };
        let result = checked(app, endpoint, request, None).await;
        discard(&mut body).await;
        result
    };
    match result {
        Ok(reply) => Some(reply),
        Err(Fail::Refused(reply) | Fail::Thrown(reply)) => Some(*reply),
        Err(Fail::Broke(fail)) => broke(&fail.why),
        Err(Fail::Node) if endpoint.method == Method::GET => None,
        Err(Fail::Node) => broke("a write was left to Node"),
    }
}

async fn checked<B>(app: Arc<App>, endpoint: &Endpoint, asked: Asked<B>, unread: Option<RawBody>) -> Result<Reply, Fail>
where
    B: Body<Data = Bytes> + Send,
{
    let Asked { method, path, query, params, headers, body, inner } = asked;
    let cookie = header(&headers, "cookie").unwrap_or_default();
    let too_large = || Reply::error(413, "Request body too large");

    // 0. A write another site had the browser send.
    let cross_site = endpoint.who != Who::Unasked && is_cross_site(&app, &method, &headers, &cookie);
    if cross_site && endpoint.who != Who::Anybody {
        return Ok(Reply::error(403, "Forbidden"));
    }

    // 1. Who it is. An endpoint that takes anybody goes on when that cannot be found out; every other one stops.
    let known = if endpoint.who == Who::Unasked || cross_site {
        None
    } else {
        match session::of(&app, &cookie, is_read(&method)).await {
            Err(_) if endpoint.who == Who::Anybody => None,
            known => known?,
        }
    };
    let user = known.as_ref().map(|known| &known.user);
    let is_admin = user.is_some_and(|user| user.is_admin);
    match (endpoint.who, user) {
        (Who::Member | Who::Admin, None) => return Ok(Reply::error(401, "Unauthorized")),
        (Who::Admin, Some(_)) if !is_admin => return Ok(Reply::error(403, "Forbidden")),
        _ => {}
    }

    // 1a. A banned member reads and does not write.
    if let Some(user) = user
        && !endpoint.banned_too
        && !is_admin
        && !is_read(&method)
        && user.banned_until.is_some_and(|until| until > At::now())
    {
        return Ok(Reply::code(403, "ACCOUNT_SUSPENDED", "Your account is suspended"));
    }

    // 1b. What their plan has.
    if let Some(feature) = endpoint.feature {
        let Some(user) = user else { return Ok(Reply::error(401, "Unauthorized")) };
        if entitle::tier(&app, &user.id).await? < feature.least {
            return feature.refusal();
        }
    }

    // 2. How often.
    if let Some(limit) = &endpoint.limit
        && !inner
        && !(endpoint.unlimited_admin && is_admin)
    {
        let who = match user.filter(|_| limit.by_member) {
            Some(user) => format!("u:{}", user.id),
            None => limited(&client_ip(&headers, app.trusted_hops)),
        };
        if let Some(refused) = app.limiter.check(limit, &who).await {
            return Ok(refused);
        }
    }

    // 3. What it was given.
    if endpoint.most_body.is_some_and(|most| declared_length(&headers) > most as f64) {
        return Ok(too_large());
    }
    let member = user.map(|user| user.id.clone());
    let keyed = member.as_ref().filter(|_| endpoint.idempotent);
    let mut raw = Bytes::new();
    let not_theirs_to_send = endpoint.members_body && member.is_none();
    let text = if (endpoint.has_body && !not_theirs_to_send) || keyed.is_some() {
        let most = endpoint.most_body.unwrap_or(MOST_BODY);
        if declared_length(&headers) > most as f64 {
            return Ok(too_large());
        }
        // A file of many megabytes over a slow line takes longer than a form does.
        let patience = if most > 10 * MOST_BODY { BODY_PATIENCE * 10 } else { BODY_PATIENCE };
        match read_body(body, most, patience).await {
            // Only a key has a use for a form's bytes as text.
            Ok(body) if endpoint.raw_body && keyed.is_none() => {
                raw = body;
                String::new()
            }
            Ok(body) if endpoint.own_body => String::from_utf8_lossy(&body).into_owned(),
            Ok(body) => {
                let text = decode(&body);
                raw = body;
                text
            }
            Err(Unread::TooLong) => return Ok(too_large()),
            Err(Unread::TooSlow) => return Ok(Reply::error(408, "Request Timeout")),
            Err(Unread::Broken) => String::new(),
        }
    } else {
        String::new()
    };
    let json = if endpoint.has_body && !endpoint.raw_body {
        let empty = || if endpoint.empty_body { Json::Object(Vec::new()) } else { Json::Null };
        Json::parse(text.as_bytes()).unwrap_or_else(empty)
    } else {
        Json::Null
    };
    let search = Query(js::search_params(&query));
    let ctx = Ctx {
        app: app.clone(),
        params,
        headers: headers.clone(),
        known,
        method: method.clone(),
        path: path.clone(),
        query: search.clone(),
        body: Mutex::new(unread),
    };
    let content_type = header(&headers, "content-type").unwrap_or_default();
    let given = Given { body: &json, query: &search, raw: &raw, content_type: &content_type };
    let work = match (endpoint.prepare)(ctx, given) {
        Ok(work) => work,
        Err(Invalid::Body) => return Ok(Reply::error(400, "Invalid input")),
        Err(Invalid::Query) => return Ok(Reply::error(400, "Invalid query")),
        Err(Invalid::Saying(reply)) => return Ok(*reply),
    };

    // 3b. Whether it was done before.
    let key = header(&headers, "idempotency-key").map(|key| js::trim(&key).to_owned()).filter(|key| !key.is_empty());
    let key = keyed.zip(key.as_deref());
    if let Some((member, key)) = key {
        match idempotency::claim(&app, member, key, method.as_str(), &path, &idempotency::hash(&text)).await {
            Claim::Ours => {}
            Claim::TooLong => return Ok(Reply::error(400, "Idempotency-Key is too long")),
            Claim::Other => {
                return Ok(Reply::error(409, "This Idempotency-Key was already used with a different request"));
            }
            Claim::Running => {
                let reply = Reply::error(409, "This request is already being processed");
                return Ok(reply.header(header::RETRY_AFTER, "1"));
            }
            Claim::Again { status, body } => {
                let status = u16::try_from(status).ok().and_then(|status| StatusCode::from_u16(status).ok());
                let reply = Reply {
                    status: status.unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                    headers: HeaderMap::new(),
                    body: body.into(),
                    stream: None,
                };
                return Ok(reply
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(HeaderName::from_static("idempotency-replayed"), "true"));
            }
        }
    }

    // 4. The work itself.
    let ttl = if method == Method::GET { endpoint.micro_ttl(&app) } else { Duration::ZERO };
    // A panic is a failure like any other here, so that a key that was claimed is given back.
    let work: Work = Box::pin(async {
        let done = std::panic::AssertUnwindSafe(work).catch_unwind().await;
        done.unwrap_or_else(|_| Err(Fail::broke("it panicked")))
    });
    let done = if ttl.is_zero() { work.await } else { app.micro.get(&path, &search, ttl, work).await };
    let mut reply = match done {
        Ok(reply) => reply,
        // A refusal is an answer, and is kept for a retry like one.
        Err(Fail::Refused(reply)) => *reply,
        Err(failed) => {
            if let Some((member, key)) = key {
                idempotency::release(&app, member, key).await;
            }
            return Err(failed);
        }
    };
    if let Some((member, key)) = key {
        idempotency::record(&app, member, key, reply.status.as_u16(), &reply.body).await;
    }

    // 5. Who may keep the answer. A read that may hold a member's data and says nothing about it is nobody's to keep.
    if endpoint.raw || !matches!(method, Method::GET | Method::HEAD) {
        return Ok(reply);
    }
    let mut control: Vec<(HeaderName, String)> = Vec::new();
    if let Some(cached) = endpoint.cached {
        control = cached.headers().into();
    } else if (endpoint.who != Who::Unasked || session::may_be_known(&cookie))
        && !reply.headers.contains_key(header::CACHE_CONTROL)
    {
        let value = if endpoint.wants_etag() { "private, no-cache" } else { "private, no-store" };
        control = vec![(header::CACHE_CONTROL, value.to_owned()), (header::VARY, vary_with_cookie(&reply.headers))];
        for (name, value) in &control {
            reply = reply.header(name.clone(), value);
        }
    }
    if !reply.status.is_success() {
        return Ok(reply);
    }
    if endpoint.wants_etag()
        && reply.status == StatusCode::OK
        && !reply.body.is_empty()
        && reply.body.len() <= MOST_ETAG
        && !reply.headers.contains_key(header::CONTENT_ENCODING)
    {
        let tag = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha1::digest(&reply.body));
        let tag = format!("W/\"{tag}\"");
        if header(&headers, "if-none-match").is_some_and(|known| matches(&known, &tag)) {
            reply =
                Reply { status: StatusCode::NOT_MODIFIED, headers: HeaderMap::new(), body: Bytes::new(), stream: None };
        }
        reply = reply.header(header::ETAG, &tag);
    }
    for (name, value) in &control {
        reply = reply.header(name.clone(), value);
    }
    Ok(reply)
}

/// `new TextDecoder().decode(body)`.
pub(crate) fn decode(body: &[u8]) -> String {
    String::from_utf8_lossy(body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(body)).into_owned()
}

fn vary_with_cookie(headers: &HeaderMap) -> String {
    match header(headers, "vary").filter(|vary| !vary.is_empty()) {
        None => "Cookie".to_owned(),
        Some(vary)
            if vary.split(',').any(|name| matches!(js::trim(name).to_ascii_lowercase().as_str(), "cookie" | "*")) =>
        {
            vary
        }
        Some(vary) => format!("{vary}, Cookie"),
    }
}

/// Whether `If-None-Match` names `tag`, weakly compared.
fn matches(known: &str, tag: &str) -> bool {
    fn bare(tag: &str) -> &str {
        let tag = js::trim(tag);
        tag.strip_prefix("W/").unwrap_or(tag)
    }
    js::trim(known) == "*" || known.split(',').any(|known| bare(known) == bare(tag))
}

type Shared = tokio::sync::OnceCell<Option<Reply>>;

/// Whole answers to `GET`s that are the same for everybody, for up to half a minute (`lib/api/response-cache.server.ts`).
pub struct Micro {
    kept: Mutex<Lru>,
    flights: Mutex<HashMap<String, Arc<Shared>>>,
    most: usize,
}

impl Micro {
    pub fn new(most: Option<&str>) -> Micro {
        let asked = most.filter(|most| !most.is_empty()).map_or(f64::NAN, js::number);
        let most = if asked.is_finite() && asked >= 0.0 { asked.min(10_000.0) as usize } else { 500 };
        Micro { kept: Mutex::new(Lru::new(most, 16 << 20)), flights: Mutex::default(), most }
    }

    /// The address with its query in one order. None for one no real client sends, which would only push others out.
    fn key(path: &str, query: &Query) -> Option<String> {
        if query.0.len() > 8 {
            return None;
        }
        let mut pairs = query.0.clone();
        pairs.sort();
        // A `?`, which no path holds, so that no path looks like another one with a query.
        let mut key = format!("{path}?");
        for (name, value) in &pairs {
            // With their lengths, no two queries make one key.
            key.push_str(&format!("&{}:{name}{}:{value}", name.len(), value.len()));
        }
        (key.len() <= 300).then_some(key)
    }

    async fn get(&self, path: &str, query: &Query, ttl: Duration, work: Work) -> Result<Reply, Fail> {
        let Some(key) = Self::key(path, query) else { return work.await };
        let lock = |of: &Mutex<Lru>, key: &str| {
            of.lock().unwrap_or_else(PoisonError::into_inner).get(key).and_then(|kept| kept.downcast::<Reply>().ok())
        };
        if let Some(kept) = lock(&self.kept, &key) {
            return Ok((*kept).clone());
        }
        let flight = {
            let mut flights = self.flights.lock().unwrap_or_else(PoisonError::into_inner);
            flights.entry(key.clone()).or_default().clone()
        };
        // Whoever comes first does the work and gets its answer whatever it is. The others get it if it may be kept,
        // and else do their own.
        let mut work = Some(work);
        let mut own = None;
        let shared = flight
            .get_or_init(async || {
                let done = match work.take() {
                    Some(work) => work.await,
                    None => Err(Fail::broke("done twice")),
                };
                let keep = done.as_ref().ok().filter(|reply| Self::may_keep(reply)).cloned();
                own = Some(done);
                keep
            })
            .await
            .clone();
        {
            let mut flights = self.flights.lock().unwrap_or_else(PoisonError::into_inner);
            if flights.get(&key).is_some_and(|now| Arc::ptr_eq(now, &flight)) {
                flights.remove(&key);
            }
        }
        match (own, shared, work) {
            (Some(done), kept, _) => {
                if let Some(kept) = kept {
                    let bytes = kept.body.len() + 512;
                    self.kept.lock().unwrap_or_else(PoisonError::into_inner).set(&key, Arc::new(kept), ttl, bytes);
                }
                done
            }
            (None, Some(kept), _) => Ok(kept),
            (None, None, Some(work)) => work.await,
            (None, None, None) => Err(Fail::broke("done by nobody")),
        }
    }

    fn may_keep(reply: &Reply) -> bool {
        reply.status == StatusCode::OK
            && reply.body.len() <= 64 * 1024
            && reply.stream.is_none()
            && !reply.headers.contains_key(header::SET_COOKIE)
            && !reply.headers.contains_key(header::CONTENT_ENCODING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_never_taken_for_another_with_a_query() {
        let query = |pairs: &[(&str, &str)]| Query(pairs.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect());
        let asked = Micro::key("/api/x", &query(&[("a", "1")])).unwrap();
        for path in ["/api/x&1:a1:1", "/api/x&1:a1:1&"] {
            assert_ne!(Micro::key(path, &query(&[])).unwrap(), asked);
        }
        assert_eq!(
            Micro::key("/api/x", &query(&[("b", ""), ("a", "1")])),
            Micro::key("/api/x", &query(&[("a", "1"), ("b", "")]))
        );
    }
}
