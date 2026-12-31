//! `withDeveloperApi` (`lib/api/with-developer-api.server.ts`, `developer-auth.server.ts`): what stands before every
//! route of `/api/v1`. In this order, which is Node's and must stay it: a gate for each address before any key is
//! looked at; the key, its owner's plan and their ban, on every request; the key's own addresses; its limit for a
//! minute and its quota for a day; the scope; the size of the body; a test key, which never reaches a handler; an
//! `Idempotency-Key`; the handler. What a key uses is added up and written now and then (`usage.server.ts`).

use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use futures_util::FutureExt;
use http::{HeaderMap, HeaderName, Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::App;
use crate::client_ip::{client_ip, header};
use crate::endpoint::{BODY_PATIENCE, Ctx, Endpoint, Query, RawBody, Unread, decode, endpoint, read_body};
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;

const KEY_PREFIX: &str = "rmh_live_";
const TEST_KEY_PREFIX: &str = "rmh_test_";
const SUSPENDED: &str = "This API key was suspended by RMH Studios. Its owner can see why on the developer keys page.";
const WINDOW: Duration = Duration::from_secs(60);
/// `DEFAULT_JSON_LIMIT`.
const MOST_BODY: usize = 1_000_000;
/// The most that is written at once, and how long a count may wait.
const MOST_WAITING: usize = 500;
const WAITS: Duration = Duration::from_secs(15);

/// What the build knows of the TypeScript catalogues (`developer` in `scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    /// `lib/api/registry.ts`, for test keys.
    pub endpoints: Vec<Documented>,
    /// `buildOpenApiDocument()`, as `GET /api/v1/openapi.json` writes it.
    pub openapi: String,
    pub explicit_scopes: Vec<String>,
    pub minute_limits: HashMap<String, f64>,
    pub error_types: HashMap<String, String>,
    pub error_statuses: HashMap<String, u16>,
    /// `listCatalogGames`.
    pub games: Vec<Json>,
    /// The ids `isTrackableTitle` takes, what `gameTitleOf` calls each, and which game's each achievement group is.
    pub trackable: Vec<String>,
    pub game_titles: HashMap<String, String>,
    pub achievement_groups: Vec<(String, String)>,
    /// Every scope there is, those a key gets without asking, and the events a webhook may listen for.
    pub all_scopes: Vec<String>,
    pub default_scopes: Vec<String>,
    pub webhook_events: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Documented {
    pub method: String,
    pub path: String,
    pub operation_id: String,
    pub status: Option<u16>,
    #[serde(default)]
    pub paginated: Option<bool>,
    #[serde(default)]
    pub example: Option<Json>,
}

impl Catalog {
    fn status(&self, code: &str) -> u16 {
        self.error_statuses.get(code).copied().unwrap_or(500)
    }

    /// `errorBody`.
    fn refusal<'a>(&'a self, code: &'a str, message: &'a str, request_id: &'a str) -> Refusal<'a> {
        let kind = self.error_types.get(code).map_or("api_error", String::as_str);
        Refusal { error: Said { kind, code, message, request_id } }
    }

    /// `hasScope`.
    pub fn has_scope(&self, granted: &[String], required: &str) -> bool {
        let has = |scope: &str| granted.iter().any(|known| known == scope);
        if has(required) {
            return true;
        }
        if self.explicit_scopes.iter().any(|scope| scope == required) {
            return false;
        }
        let action = required.split(':').next().unwrap_or_default();
        has("*") || has(&format!("{action}:*"))
    }
}

#[derive(Serialize)]
struct Refusal<'a> {
    error: Said<'a>,
}

#[derive(Serialize)]
struct Said<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    code: &'a str,
    message: &'a str,
    request_id: &'a str,
}

/// What a route asks of the wrapper (`ApiHandlerOptions`).
#[derive(Clone, Copy, Debug)]
pub struct Options {
    scope: Option<&'static str>,
    idempotent: bool,
    cost: i64,
    most_body: usize,
}

/// A route that asks no scope.
pub const UNSCOPED: Options = Options { scope: None, idempotent: false, cost: 1, most_body: MOST_BODY };

/// `{ scope }`.
pub const fn scope(name: &'static str) -> Options {
    Options { scope: Some(name), ..UNSCOPED }
}

impl Options {
    /// `idempotent`.
    pub const fn idempotent(self) -> Options {
        Options { idempotent: true, ..self }
    }

    /// `cost`: how much of the day's quota one request takes.
    pub const fn cost(self, units: i64) -> Options {
        Options { cost: if units < 1 { 1 } else { units }, ..self }
    }

    /// `maxBodyBytes`.
    pub const fn most_body(self, bytes: usize) -> Options {
        Options { most_body: bytes, ..self }
    }
}

/// The headers of one answer besides what it says: its id, CORS and what is left of the limits.
#[derive(Clone)]
struct Responder {
    app: Arc<App>,
    request_id: String,
    rate: Vec<(&'static str, String)>,
}

pub(crate) const CORS: [(&str, &str); 5] = [
    ("access-control-allow-origin", "*"),
    ("access-control-allow-methods", "GET, POST, PATCH, DELETE, OPTIONS"),
    ("access-control-allow-headers", "Authorization, Content-Type, X-API-Key, Idempotency-Key"),
    (
        "access-control-expose-headers",
        "X-Request-Id, X-RateLimit-Limit, X-RateLimit-Remaining, X-RateLimit-Reset, Retry-After",
    ),
    ("access-control-max-age", "86400"),
];

fn with(mut reply: Reply, name: &'static str, value: &str) -> Reply {
    reply = reply.header(HeaderName::from_static(name), value);
    reply
}

impl Responder {
    fn dress(&self, mut reply: Reply) -> Reply {
        reply = with(reply, "x-request-id", &self.request_id);
        for (name, value) in CORS {
            reply = with(reply, name, value);
        }
        for (name, value) in &self.rate {
            reply = with(reply, name, value);
        }
        reply
    }

    fn text(&self, status: u16, body: Bytes) -> Reply {
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let reply = Reply { stream: None, status, headers: HeaderMap::new(), body };
        self.dress(reply.header(header::CONTENT_TYPE, "application/json"))
    }

    fn json<T: Serialize + ?Sized>(&self, status: u16, value: &T) -> Result<Reply, Fail> {
        Ok(self.text(status, js::stringify(value)?.into()))
    }

    fn error(&self, code: &str, message: &str, status: Option<u16>) -> Reply {
        let catalog = &self.app.build.developer;
        let body = js::stringify(&catalog.refusal(code, message, &self.request_id)).unwrap_or_default();
        self.text(status.unwrap_or_else(|| catalog.status(code)), body.into())
    }

    fn empty(&self) -> Reply {
        self.dress(Reply {
            stream: None,
            status: StatusCode::NO_CONTENT,
            headers: HeaderMap::new(),
            body: Bytes::new(),
        })
    }
}

/// What a handler of `/api/v1` has at hand (`ApiContext`). It is reached only by a live key that has passed every
/// check, the scope of its route included.
pub struct Dev {
    pub ctx: Ctx,
    pub user_id: String,
    pub tier: Tier,
    pub key_id: String,
    pub scopes: Vec<String>,
    /// The body as it came. Empty for a `GET`.
    pub body: Bytes,
    say: Responder,
}

impl std::ops::Deref for Dev {
    type Target = App;
    fn deref(&self) -> &App {
        &self.ctx.app
    }
}

impl Dev {
    pub fn request_id(&self) -> &str {
        &self.say.request_id
    }

    /// `json(data)`.
    pub fn json<T: Serialize + ?Sized>(&self, value: &T) -> Result<Reply, Fail> {
        self.say.json(200, value)
    }

    /// `json(data, status)`.
    pub fn json_as<T: Serialize + ?Sized>(&self, status: u16, value: &T) -> Result<Reply, Fail> {
        self.say.json(status, value)
    }

    /// `error(code, message)`, with the status the code has.
    pub fn error(&self, code: &str, message: &str) -> Reply {
        self.say.error(code, message, None)
    }

    /// `error(code, message, status)`.
    pub fn error_as(&self, code: &str, message: &str, status: u16) -> Reply {
        self.say.error(code, message, Some(status))
    }

    /// `noContent()`.
    pub fn no_content(&self) -> Reply {
        self.say.empty()
    }

    /// `await request.json().catch(() => null)`.
    pub fn read_json(&self) -> Json {
        Json::parse(decode(&self.body).as_bytes()).unwrap_or(Json::Null)
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.build.developer.has_scope(&self.scopes, scope)
    }

    pub fn param(&self, name: &str) -> &str {
        self.ctx.param(name)
    }

    /// `new URL(request.url).searchParams`.
    pub fn query(&self) -> &Query {
        &self.ctx.query
    }

    pub fn header(&self, name: &str) -> Option<String> {
        self.ctx.header(name)
    }
}

/// A route of `/api/v1`: `withDeveloperApi(request, run, options)`.
pub fn v1<F>(
    method: Method,
    path: &'static str,
    options: Options,
    run: impl Fn(Dev) -> F + Send + Sync + 'static,
) -> Endpoint
where
    F: Future<Output = Result<Reply, Fail>> + Send + 'static,
{
    let run = Arc::new(run);
    endpoint(method, path, move |ctx: Ctx, (): ()| guarded(ctx, options, run.clone())).reads_itself()
}

pub(crate) async fn guarded<F>(
    mut ctx: Ctx,
    options: Options,
    run: Arc<impl Fn(Dev) -> F + Send + Sync + 'static>,
) -> Result<Reply, Fail>
where
    F: Future<Output = Result<Reply, Fail>> + Send + 'static,
{
    let app = ctx.app.clone();
    let mut say =
        Responder { app: app.clone(), request_id: format!("req_{}", crate::id::hex::<12>()), rate: Vec::new() };
    let ip = client_ip(&ctx.headers, app.trusted_hops);

    // 1. Before any key is looked at, so that a flood of wrong ones does not reach the database.
    let gate = app.limiter.spend(&format!("dev-api-ip:{}", address::limited(&ip)), 300.0, WINDOW, true).await;
    if !gate.allowed {
        let reply = say.error("rate_limited", "Too many requests from this address.", Some(429));
        return Ok(reply.header(header::RETRY_AFTER, &gate.retry_after.to_string()));
    }

    // 2. Who.
    let key = match authenticate(&app, &ctx.headers).await? {
        Ok(key) => key,
        Err((status, code, message)) => return Ok(say.error(code, message, Some(status))),
    };

    // 2b. From where.
    if !key.allowed_cidrs.is_empty() && !address::allowed(&ip, &key.allowed_cidrs) {
        record_refusal(&app, &key.id, &ip);
        return Ok(say.error("ip_not_allowed", "This API key cannot be used from this address.", Some(403)));
    }
    touch(&app, &key.id);

    // 3. How often: the tier's, the owner's own or an admin's cap, whichever is lowest.
    let catalog = &app.build.developer;
    let tier = tier_name(key.tier);
    let mut most = catalog.minute_limits.get(tier).copied().unwrap_or(120.0);
    for own in [key.limit, key.admin_limit].into_iter().flatten() {
        if own >= 1 {
            most = most.min(f64::from(own));
        }
    }
    let generous = key.limit.is_none() && key.admin_limit.is_none();
    let minute = app.limiter.spend(&format!("dev-api:apikey:{}", key.id), most, WINDOW, generous).await;
    say.rate = vec![
        ("x-ratelimit-limit", minute.limit.to_string()),
        ("x-ratelimit-remaining", minute.remaining.to_string()),
        ("x-ratelimit-reset", minute.reset.to_string()),
    ];
    if !minute.allowed {
        let reply = say.error("rate_limited", "Too many requests. Slow down.", Some(429));
        return Ok(reply.header(header::RETRY_AFTER, &minute.retry_after.to_string()));
    }

    // 3b. How much in a day.
    let cost = options.cost;
    let daily_most = daily_limit(tier);
    let now = At::now();
    let midnight = (now.0.div_euclid(DAY) + 1) * DAY;
    let day_key = format!("devapi:daily:{}:{}", key.id, compact_day(now));
    let used = match &app.redis {
        Some(redis) => redis.add(&day_key, cost, Duration::from_secs(26 * 60 * 60)).await,
        None => None,
    };
    if let Some(used) = used {
        say.rate.extend([
            ("x-ratelimit-daily-limit", number(daily_most)),
            ("x-ratelimit-daily-remaining", number((daily_most - used as f64).max(0.0))),
            ("x-ratelimit-daily-reset", ((midnight + 999) / 1000).to_string()),
        ]);
        if used as f64 > daily_most {
            let retry = ((midnight - At::now().0 + 999) / 1000).max(1);
            let message = format!(
                "Daily quota of {} request units for this API key is exhausted. It resets at 00:00 UTC.",
                number(daily_most)
            );
            let reply = say.error("quota_exceeded", &message, Some(429));
            return Ok(reply.header(header::RETRY_AFTER, &retry.to_string()));
        }
    }

    // 4. What the key may do.
    if let Some(scope) = options.scope
        && !catalog.has_scope(&key.scopes, scope)
    {
        record(&app, &key.id, cost, 403);
        let message = format!("This endpoint requires the \"{scope}\" scope, which this key does not have.");
        return Ok(with(say.error("insufficient_scope", &message, Some(403)), "x-accepted-scope", scope));
    }

    // 4a. How long the body is.
    let mut body = Bytes::new();
    if ctx.method != Method::GET && ctx.method != Method::HEAD {
        let cap = options.most_body;
        let declared = ctx.header("content-length").map_or(0.0, |length| js::number(&length));
        let read = match (
            declared.is_finite() && declared > cap as f64,
            ctx.body.get_mut().unwrap_or_else(PoisonError::into_inner).take(),
        ) {
            (true, _) => Err(Unread::TooLong),
            (false, Some(unread)) => read_body::<RawBody>(unread, cap, BODY_PATIENCE).await,
            (false, None) => Ok(Bytes::new()),
        };
        match read {
            Ok(read) => body = read,
            Err(Unread::TooLong) => {
                record(&app, &key.id, cost, 413);
                let message = format!("Request body is larger than {cap} bytes.");
                return Ok(say.error("payload_too_large", &message, Some(413)));
            }
            // An upload that broke off reads as none.
            Err(Unread::TooSlow) => {
                record(&app, &key.id, cost, 408);
                return Ok(Reply::error(408, "Request Timeout"));
            }
            Err(Unread::Broken) => {}
        }
    }

    let path = pathname(&ctx.path);

    // 4b. A test key is answered from the documentation and never reaches a handler.
    if key.test_mode {
        let sent = Some(decode(&body)).filter(|text| !text.is_empty()).and_then(|text| Json::parse(text.as_bytes()));
        let sandbox = sandbox(catalog, ctx.method.as_str(), &path, sent.as_ref());
        record(&app, &key.id, cost, sandbox.as_ref().map_or(404, |(status, _)| *status));
        let Some((status, answer)) = sandbox else {
            return Ok(say.error("not_found", "No such endpoint.", Some(404)));
        };
        let reply = match answer {
            None => say.empty(),
            Some(answer) => say.json(status, &answer)?,
        };
        return Ok(with(reply, "x-rmh-test-mode", "true"));
    }

    // 5. Whether it was done before.
    let again = if options.idempotent {
        ctx.header("idempotency-key").map(|key| js::trim(&key).to_owned()).filter(|key| !key.is_empty())
    } else {
        None
    };
    let mut hash = String::new();
    if let Some(again) = &again {
        if js::len(again) > 255 {
            return Ok(say.error("invalid_request", "Idempotency-Key must be at most 255 characters.", Some(400)));
        }
        hash = sha256(&format!("{}:{path}:{}", ctx.method, decode(&body)));
        let sql = r#"select "requestHash", "statusCode", "responseBody" from api_idempotency_key
            where "keyId" = $1 and idempotency = $2"#;
        // Node goes on without it when the look fails.
        if let Ok(Some(row)) = app.db.one("apiIdempotencyKey.find", sql, &[&key.id, again]).await {
            let known: &str = row.try_get(0)?;
            if known != hash {
                let message = "This Idempotency-Key was already used with a different request body.";
                return Ok(say.error("idempotency_conflict", message, Some(409)));
            }
            let status = u16::try_from(row.try_get::<_, i32>(1)?).unwrap_or(500);
            let stored: String = row.try_get(2)?;
            let body = if status == 204 { Bytes::new() } else { Bytes::from(stored) };
            return Ok(with(say.text(status, body), "idempotency-replayed", "true"));
        }
    }

    // 6. The work.
    let method = ctx.method.clone();
    let dev = Dev {
        user_id: key.user_id,
        tier: key.tier,
        key_id: key.id.clone(),
        scopes: key.scopes,
        body,
        say: say.clone(),
        ctx,
    };
    let work: Pin<Box<F>> = Box::pin(run(dev));
    let done = std::panic::AssertUnwindSafe(work).catch_unwind().await;
    let reply = match done.unwrap_or_else(|_| Err(Fail::broke("it panicked"))) {
        Ok(reply) => reply,
        Err(Fail::Refused(reply)) => *reply,
        Err(failed) => {
            let why = match &failed {
                Fail::Broke(broke) => broke.why.as_str(),
                _ => "it gave up",
            };
            eprintln!("[dev-api] handler error (req {}): {why}", say.request_id);
            record(&app, &key.id, cost, 500);
            return Ok(say.error("internal_error", "Something went wrong handling the request.", Some(500)));
        }
    };
    record(&app, &key.id, cost, reply.status.as_u16());

    // 7. A good answer is kept for a retry.
    if let Some(again) = &again
        && reply.status.is_success()
    {
        remember(&app, &key.id, again, method.as_str(), &path, &hash, &reply).await;
    }
    Ok(reply)
}

/// A live key and what it may do (`ApiAuthSuccess`).
struct Key {
    user_id: String,
    tier: Tier,
    id: String,
    scopes: Vec<String>,
    test_mode: bool,
    allowed_cidrs: Vec<String>,
    limit: Option<i32>,
    admin_limit: Option<i32>,
}

/// `extractKey`.
fn presented(headers: &HeaderMap) -> Option<String> {
    let trimmed = |text: &str| js::trim(text).to_owned();
    if let Some(auth) = header(headers, "authorization")
        && auth.get(..7).is_some_and(|start| start.eq_ignore_ascii_case("bearer "))
    {
        return Some(trimmed(&auth[7..]));
    }
    header(headers, "x-api-key").filter(|key| !key.is_empty()).map(|key| trimmed(&key))
}

pub fn hash_key(key: &str) -> String {
    sha256(key)
}

fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

type Refused = (u16, &'static str, &'static str);

/// `authenticateApiKey`: asked anew on every request, so that a lapsed plan, a ban, a revoked or a suspended key
/// stops at once.
async fn authenticate(app: &App, headers: &HeaderMap) -> Result<Result<Key, Refused>, Fail> {
    const INVALID: Refused = (401, "invalid_key", "API key is invalid or has been revoked.");
    let Some(key) = presented(headers).filter(|key| !key.is_empty()) else {
        return Ok(Err((401, "missing_key", "Provide an API key via the Authorization: Bearer header.")));
    };
    if !key.starts_with(KEY_PREFIX) && !key.starts_with(TEST_KEY_PREFIX) {
        return Ok(Err((401, "invalid_key", "Malformed API key.")));
    }
    let sql = r#"select k.id, k."userId", k."revokedAt", k."expiresAt", k.scopes, k."testMode",
            coalesce(k."allowedCidrs", '{}'), k."rateLimitPerMinute", k."suspendedAt", k."adminRateLimitPerMinute",
            u.id, u."banReason", u."bannedUntil"
        from developer_api_key k left join "user" u on u.id = k."userId" where k."hashedKey" = $1"#;
    let Some(row) = app.db.one("developerApiKey.byHash", sql, &[&hash_key(&key)]).await? else {
        return Ok(Err(INVALID));
    };
    if row.try_get::<_, Option<At>>(2)?.is_some() {
        return Ok(Err(INVALID));
    }
    if row.try_get::<_, Option<At>>(3)?.is_some_and(|until| until <= At::now()) {
        return Ok(Err((401, "key_expired", "This API key has expired. Create a new one.")));
    }
    // After revoked and expired, so a revoked key still reads as invalid.
    if row.try_get::<_, Option<At>>(8)?.is_some() {
        return Ok(Err((403, "key_suspended", SUSPENDED)));
    }
    // A key that outlived its erased owner is none (`isDeletedAccount`).
    let owner: Option<&str> = row.try_get(10)?;
    let ban_reason: Option<&str> = row.try_get(11)?;
    if ban_reason == Some("account_deleted") || owner == Some("deleted-user") {
        return Ok(Err(INVALID));
    }
    let user_id: String = row.try_get(1)?;
    let tier = entitle::tier(app, &user_id).await?;
    if tier < Tier::Starter {
        let message = "The developer API requires an active Pro subscription or higher.";
        return Ok(Err((403, "subscription_required", message)));
    }
    if row.try_get::<_, Option<At>>(12)?.is_some_and(|until| until > At::now()) {
        return Ok(Err((403, "account_suspended", "This account is suspended.")));
    }
    Ok(Ok(Key {
        user_id,
        tier,
        id: row.try_get(0)?,
        scopes: row.try_get(4)?,
        test_mode: row.try_get(5)?,
        allowed_cidrs: row.try_get(6)?,
        limit: row.try_get(7)?,
        admin_limit: row.try_get(9)?,
    }))
}

fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Free => "free",
        Tier::Starter => "starter",
        Tier::Pro => "pro",
        Tier::Enterprise => "enterprise",
    }
}

/// `DAILY_LIMITS`, which the environment may move.
fn daily_limit(tier: &str) -> f64 {
    let (name, usual) = match tier {
        "pro" => ("DEV_API_DAILY_PRO", 200_000.0),
        "enterprise" => ("DEV_API_DAILY_ENTERPRISE", 200_000.0),
        _ => ("DEV_API_DAILY_STARTER", 20_000.0),
    };
    let set = std::env::var(name).ok().map_or(f64::NAN, |set| js::number(&set));
    if set.is_nan() || set == 0.0 { usual } else { set }
}

/// `String(n)`.
fn number(n: f64) -> String {
    if n.is_finite() { ryu_js::Buffer::new().format_finite(n).to_owned() } else { "Infinity".to_owned() }
}

/// `YYYY-MM-DD`.
fn day(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// `utcDayKey`, `YYYYMMDD`.
fn compact_day(at: At) -> String {
    day(at).replace('-', "")
}

/// `new URL(request.url).pathname` of a path that `paths::find` took.
pub(crate) fn pathname(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte <= 0x20 || byte >= 0x7f || b"\"#<>?`{}^".contains(&byte) {
            out.push_str(&format!("%{byte:02X}"));
        } else {
            out.push(char::from(byte));
        }
    }
    out
}

fn touch(app: &Arc<App>, key_id: &str) {
    let (app, id) = (app.clone(), key_id.to_owned());
    tokio::spawn(async move {
        let sql = r#"update developer_api_key set "lastUsedAt" = $2 where id = $1"#;
        let _ = app.db.all("developerApiKey.touch", sql, &[&id, &At::now()]).await;
    });
}

/// `recordKeyRefusal`: how often an address the key does not allow tried it, with the address masked.
fn record_refusal(app: &Arc<App>, key_id: &str, ip: &str) {
    let (app, id, prefix) = (app.clone(), key_id.to_owned(), address::masked(ip));
    tokio::spawn(async move {
        let sql = r#"insert into api_key_refusal_daily ("keyId", day, count, "lastPrefix") values ($1, $2, 1, $3)
            on conflict ("keyId", day) do update set count = api_key_refusal_daily.count + 1,
            "lastPrefix" = coalesce($3, api_key_refusal_daily."lastPrefix")"#;
        if let Err(why) = app.db.all("apiKeyRefusalDaily.upsert", sql, &[&id, &day(At::now()), &prefix]).await {
            eprintln!("[dev-api] refusal count failed: {why:?}");
        }
    });
}

#[derive(Default)]
struct Counts {
    requests: i32,
    units: i32,
    client_errors: i32,
    server_errors: i32,
}

/// The counts by key and day, and whether a write of them is planned.
type Waiting = (HashMap<(String, String), Counts>, bool);

/// What keys have used and is not in `api_usage_daily` yet, by key and day. Counted in memory, so that a busy key
/// costs a write now and then and not one for each request. A report, not the quota, which Redis counts.
#[derive(Default)]
pub struct Usage {
    waiting: Mutex<Waiting>,
}

/// `recordUsage`.
fn record(app: &Arc<App>, key_id: &str, units: i64, status: u16) {
    let mut waiting = app.usage.waiting.lock().unwrap_or_else(PoisonError::into_inner);
    let (buffer, scheduled) = &mut *waiting;
    let entry = buffer.entry((key_id.to_owned(), compact_day(At::now()))).or_default();
    entry.requests += 1;
    entry.units = entry.units.saturating_add(i32::try_from(units).unwrap_or(i32::MAX));
    if status >= 500 {
        entry.server_errors += 1;
    } else if status >= 400 {
        entry.client_errors += 1;
    }
    if buffer.len() >= MOST_WAITING {
        tokio::spawn(flush(app.clone()));
    } else if !*scheduled {
        *scheduled = true;
        let app = app.clone();
        tokio::spawn(async move {
            tokio::time::sleep(WAITS).await;
            flush(app).await;
        });
    }
}

/// `flushUsage`: each key on its own, so that one that fails does not lose the others.
pub async fn flush(app: Arc<App>) {
    let pending = {
        let mut waiting = app.usage.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.1 = false;
        std::mem::take(&mut waiting.0)
    };
    let writes = pending.into_iter().map(|((key_id, day), counts)| {
        let app = app.clone();
        async move {
            let sql = r#"insert into api_usage_daily
                (id, "keyId", day, requests, units, "clientErrors", "serverErrors", "updatedAt")
                values ($1, $2, $3, $4, $5, $6, $7, $8)
                on conflict ("keyId", day) do update set requests = api_usage_daily.requests + $4,
                units = api_usage_daily.units + $5, "clientErrors" = api_usage_daily."clientErrors" + $6,
                "serverErrors" = api_usage_daily."serverErrors" + $7, "updatedAt" = $8"#;
            let args: [&dyn crate::db::Arg; 8] = [
                &crate::id::cuid(),
                &key_id,
                &day,
                &counts.requests,
                &counts.units,
                &counts.client_errors,
                &counts.server_errors,
                &At::now(),
            ];
            if let Err(why) = app.db.all("apiUsageDaily.upsert", sql, &args).await {
                eprintln!("[dev-api] usage flush failed: {why:?}");
            }
        }
    });
    futures_util::future::join_all(writes).await;
}

/// Keeps a good answer under its `Idempotency-Key`, and drops what is older than a day.
async fn remember(app: &Arc<App>, key_id: &str, again: &str, method: &str, path: &str, hash: &str, reply: &Reply) {
    let sql = r#"insert into api_idempotency_key
        (id, "keyId", idempotency, method, path, "requestHash", "statusCode", "responseBody")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let body = String::from_utf8_lossy(&reply.body);
    let args: [&dyn crate::db::Arg; 8] = [
        &crate::id::cuid(),
        &key_id,
        &again,
        &method,
        &js::head(path, 255),
        &hash,
        &i32::from(reply.status.as_u16()),
        &&*body,
    ];
    match app.db.all("apiIdempotencyKey.create", sql, &args).await {
        Ok(_) => {
            let app = app.clone();
            tokio::spawn(async move {
                let sql = r#"delete from api_idempotency_key where "createdAt" < $1"#;
                let _ = app.db.all("apiIdempotencyKey.sweep", sql, &[&At::now().plus(-DAY)]).await;
            });
        }
        // Another request with the same key stored its answer first.
        Err(why) if why.is_unique_violation() => {}
        Err(why) => eprintln!("[dev-api] idempotency store failed: {why:?}"),
    }
}

/// `findEndpoint`: each `{name}` of a documented path stands for one part of the address.
fn documented<'a>(catalog: &'a Catalog, method: &str, path: &str) -> Option<&'a Documented> {
    let path = path.strip_suffix('/').unwrap_or(path);
    catalog.endpoints.iter().find(|known| {
        let mut parts = path.split('/');
        known.method == method
            && known.path.split('/').all(|part| {
                parts.next().is_some_and(|given| if part.starts_with('{') { !given.is_empty() } else { part == given })
            })
            && parts.next().is_none()
    })
}

/// `sandboxResponse`: the documented example for a read, an acknowledgement that changes nothing for a write. The
/// status, and the body if it has one.
fn sandbox(catalog: &Catalog, method: &str, path: &str, sent: Option<&Json>) -> Option<(u16, Option<Json>)> {
    let endpoint = documented(catalog, method, path)?;
    let text = |text: &str| Json::String(text.to_owned());
    let refused = |code: &str, message: &str| {
        let body = js::stringify(&catalog.refusal(code, message, "test")).unwrap_or_default();
        Some((catalog.status(code), Json::parse(&body)))
    };
    let operation = endpoint.operation_id.as_str();
    if operation == "confirmTournamentMatchResult" && path.split('/').nth(6) == Some("match_test_final") {
        return refused("confirm_on_site", "Confirm this result on the site: it decides the prizes.");
    }
    let sent = sent.and_then(Json::as_object).unwrap_or_default();
    if matches!(operation, "createMyScheduled" | "updateMyScheduled") {
        let field = |name: &str| sent.iter().find(|(known, _)| known == name).map(|(_, value)| value);
        let why = if field("capsule") == Some(&Json::Bool(true)) {
            Some("Time capsules are created on the site, not through the API.")
        } else {
            field("scheduledAt").and_then(Json::as_str).and_then(schedule_bounds)
        };
        if let Some(why) = why {
            return refused("invalid_request", why);
        }
    }
    if endpoint.method == "GET" {
        let empty = || {
            Json::Object(if endpoint.paginated == Some(true) {
                vec![("data".to_owned(), Json::Array(Vec::new())), ("nextCursor".to_owned(), Json::Null)]
            } else {
                Vec::new()
            })
        };
        return Some((200, Some(endpoint.example.clone().unwrap_or_else(empty))));
    }
    let status = endpoint.status.unwrap_or(200);
    if status == 204 {
        return Some((status, None));
    }
    // `{ ...example, ...body, id, livemode, sandbox }`.
    let mut fields = endpoint.example.as_ref().and_then(Json::as_object).unwrap_or_default().to_vec();
    fields.extend_from_slice(sent);
    fields.push(("id".to_owned(), text(&format!("test_{}", crate::id::hex::<8>()))));
    fields.push(("livemode".to_owned(), Json::Bool(false)));
    fields.push(("sandbox".to_owned(), Json::Bool(true)));
    Some((status, Some(Json::object(fields))))
}

/// `scheduleBoundsError`.
fn schedule_bounds(at: &str) -> Option<&'static str> {
    let now = At::now().0;
    match At::parse(at) {
        None => Some("scheduledAt must be an ISO 8601 date and time."),
        Some(at) if at.0 < now + 2 * 60_000 => Some("scheduledAt must be at least 2 minutes from now."),
        Some(at) if at.0 > now + 365 * DAY => Some("scheduledAt must be at most 365 days from now."),
        Some(_) => None,
    }
}

/// The address a key may be used from and the address a limit counts (`lib/api/ip-allowlist.ts`). Read as strictly
/// as there: the cost of a mistake is a key that is open to the world.
pub(crate) mod address {
    use super::{Ipv4Addr, Ipv6Addr};

    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Address {
        v6: bool,
        value: u128,
    }

    fn v4(text: &str) -> Option<u32> {
        let mut parts = text.split('.');
        let mut value = 0;
        for _ in 0..4 {
            let part = parts.next()?;
            let plain = !part.is_empty() && part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit());
            if !plain || (part.len() > 1 && part.starts_with('0')) {
                return None;
            }
            value = value << 8 | u32::from(part.parse::<u8>().ok()?);
        }
        parts.next().is_none().then_some(value)
    }

    fn v6(text: &str) -> Option<u128> {
        let plain = text.bytes().all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'.');
        if !plain || !text.contains(':') {
            return None;
        }
        let halves: Vec<&str> = text.split("::").collect();
        if halves.len() > 2 {
            return None;
        }
        let groups = |half: &str| -> Option<Vec<u16>> {
            if half.is_empty() {
                return Some(Vec::new());
            }
            let pieces: Vec<&str> = half.split(':').collect();
            let mut out = Vec::new();
            for (i, piece) in pieces.iter().enumerate() {
                if piece.contains('.') {
                    if i + 1 != pieces.len() {
                        return None;
                    }
                    let four = v4(piece)?;
                    out.extend([(four >> 16) as u16, four as u16]);
                } else {
                    let hex = (1..=4).contains(&piece.len()) && piece.bytes().all(|b| b.is_ascii_hexdigit());
                    out.push(u16::from_str_radix(piece, 16).ok().filter(|_| hex)?);
                }
            }
            Some(out)
        };
        let head = groups(halves[0])?;
        let all = match halves.get(1) {
            Some(tail) => {
                let tail = groups(tail)?;
                if head.len() + tail.len() >= 8 || halves[0].contains('.') {
                    return None;
                }
                let zeros = vec![0; 8 - head.len() - tail.len()];
                [head, zeros, tail].concat()
            }
            None if head.len() == 8 => head,
            None => return None,
        };
        Some(all.into_iter().fold(0, |value, group| value << 16 | u128::from(group)))
    }

    /// An address, one of IPv4 inside IPv6 as the IPv4 it is.
    fn parse(text: &str) -> Option<Address> {
        if let Some(value) = v4(text) {
            return Some(Address { v6: false, value: value.into() });
        }
        let value = v6(text)?;
        Some(match value >> 32 {
            0xffff => Address { v6: false, value: value & 0xffff_ffff },
            _ => Address { v6: true, value },
        })
    }

    fn network(value: u128, v6: bool, prefix: u32) -> u128 {
        let host = if v6 { 128 } else { 32 } - prefix;
        value.checked_shr(host).map_or(0, |net| net << host)
    }

    /// Why `parseCidr` does not take an entry.
    pub enum Wrong {
        Invalid,
        Open,
        Prefix(u32, u32),
    }

    /// `parseAllowlistLines`: the entries as they are stored, trimmed and each network once, or the first thing
    /// wrong, as the key's form says it.
    pub fn list(lines: &[&str]) -> Result<Vec<String>, String> {
        let mut entries = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for line in lines {
            let text = crate::js::trim(line);
            if text.is_empty() {
                continue;
            }
            let (net, prefix) = parse_range(text).map_err(|wrong| match wrong {
                Wrong::Invalid => format!("\"{text}\" is not an IPv4 or IPv6 address or range."),
                Wrong::Open => {
                    "A range covering every address is not a restriction; leave the list empty instead.".to_owned()
                }
                Wrong::Prefix(least, most) => format!("Prefix length must be between /{least} and /{most}."),
            })?;
            if !seen.insert((net.v6, net.value, prefix)) {
                continue;
            }
            if entries.len() >= 20 {
                return Err("At most 20 addresses are allowed.".to_owned());
            }
            entries.push(text.to_owned());
        }
        Ok(entries)
    }

    fn range(entry: &str) -> Option<(Address, u32)> {
        parse_range(entry).ok()
    }

    /// `parseCidr`: the network and the length of its prefix.
    fn parse_range(entry: &str) -> Result<(Address, u32), Wrong> {
        let text = crate::js::trim(entry);
        let (address, prefix) = text.split_once('/').map_or((text, None), |(a, p)| (a, Some(p)));
        if let Some(prefix) = prefix
            && !((1..=3).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(Wrong::Invalid);
        }
        let (mut is_v6, mut value) = match v4(address) {
            Some(value) => (false, u128::from(value)),
            None => (true, v6(address).ok_or(Wrong::Invalid)?),
        };
        let mut prefix = match prefix {
            Some(prefix) => prefix.parse::<u32>().map_err(|_| Wrong::Invalid)?,
            None => {
                if is_v6 {
                    128
                } else {
                    32
                }
            }
        };
        if is_v6 && value >> 32 == 0xffff && prefix >= 96 {
            (is_v6, value, prefix) = (false, value & 0xffff_ffff, prefix - 96);
        }
        if prefix == 0 {
            return Err(Wrong::Open);
        }
        let (least, most) = if is_v6 { (16, 128) } else { (8, 32) };
        if !(least..=most).contains(&prefix) {
            return Err(Wrong::Prefix(least, most));
        }
        Ok((Address { v6: is_v6, value: network(value, is_v6, prefix) }, prefix))
    }

    /// `ipAllowed` for a list that is not empty: an address or an entry that does not parse never matches.
    pub fn allowed(ip: &str, entries: &[String]) -> bool {
        let Some(address) = parse(crate::js::trim(ip)) else { return false };
        entries
            .iter()
            .filter_map(|entry| range(entry))
            .any(|(net, prefix)| net.v6 == address.v6 && network(address.value, address.v6, prefix) == net.value)
    }

    /// `rateLimitAddress`: IPv6 by its /64.
    pub fn limited(ip: &str) -> String {
        let text = crate::js::trim(ip);
        match parse(text) {
            None => text.to_owned(),
            Some(Address { v6: false, value }) => Ipv4Addr::from(value as u32).to_string(),
            Some(Address { value, .. }) => {
                let [a, b, c, d, ..] = Ipv6Addr::from(value).segments();
                format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
            }
        }
    }

    /// `maskAddress`: without its identifying tail, or nothing for what is no address.
    pub fn masked(ip: &str) -> Option<String> {
        let address = parse(crate::js::trim(ip))?;
        Some(if address.v6 {
            let [a, b, c, ..] = Ipv6Addr::from(address.value).segments();
            format!("{a:x}:{b:x}:{c:x}::x")
        } else {
            let [a, b, c, _] = Ipv4Addr::from(address.value as u32).octets();
            format!("{a}.{b}.{c}.x")
        })
    }
}

/// `GET /api/v1/openapi.json`: no key is asked and nothing counted.
pub fn openapi() -> Endpoint {
    let read = async |ctx: Ctx, (): ()| {
        let body = Bytes::from(ctx.app.build.developer.openapi.clone());
        let mut reply = Reply { stream: None, status: StatusCode::OK, headers: HeaderMap::new(), body }
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CACHE_CONTROL, "public, max-age=3600");
        for (name, value) in CORS {
            reply = with(reply, name, value);
        }
        Ok::<_, Fail>(reply)
    };
    endpoint(Method::GET, "/api/v1/openapi.json", read).reads_itself()
}

/// The `OPTIONS` of every path of `/api/v1` that one of these answers (`apiOptions`): what a browser asks before it
/// sends a key from another site. It says the same of every route, and asks and counts nothing.
pub fn preflights(endpoints: &[Endpoint]) -> Vec<Endpoint> {
    let paths: std::collections::BTreeSet<&'static str> =
        endpoints.iter().map(|known| known.path).filter(|path| path.starts_with("/api/v1/")).collect();
    let preflight = async |_: Ctx, (): ()| {
        let mut reply =
            Reply { stream: None, status: StatusCode::NO_CONTENT, headers: HeaderMap::new(), body: Bytes::new() };
        for (name, value) in CORS {
            reply = with(reply, name, value);
        }
        Ok::<_, Fail>(reply)
    };
    paths.into_iter().map(|path| endpoint(Method::OPTIONS, path, preflight).reads_itself()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lib/api/__tests__/key-ip-allowlist.test.ts`.
    #[test]
    fn a_key_is_used_only_from_where_it_allows() {
        let list = |entries: &[&str]| entries.iter().map(|e| (*e).to_owned()).collect::<Vec<_>>();
        let yes = [
            ("203.0.113.9", "203.0.113.9"),
            ("203.0.113.9", "203.0.113.0/24"),
            ("::ffff:203.0.113.9", "203.0.113.9"),
            ("203.0.113.9", "::ffff:203.0.113.0/120"),
            ("2001:db8::1", "2001:db8::/32"),
            ("10.1.2.3", " 10.9.9.9/8 "),
        ];
        for (ip, entry) in yes {
            assert!(address::allowed(ip, &list(&[entry])), "{ip} {entry}");
        }
        let no = [
            ("203.0.114.9", "203.0.113.0/24"),
            ("203.0.113.9", "0.0.0.0/0"),
            ("203.0.113.9", "203.0.113.9/7"),
            ("203.0.113.9", "203.0.113.09"),
            ("2001:db8::1", "203.0.113.9"),
            ("unknown", "203.0.113.9"),
            ("2001:db8::1", "::/0"),
            ("fe80::1%eth0", "fe80::/16"),
            ("1::2::3", "1::/16"),
        ];
        for (ip, entry) in no {
            assert!(!address::allowed(ip, &list(&[entry])), "{ip} {entry}");
        }
        assert_eq!(address::masked("2001:db8:1:2:3:4:5:6").as_deref(), Some("2001:db8:1::x"));
        assert_eq!(address::masked("::ffff:203.0.113.9").as_deref(), Some("203.0.113.x"));
        assert_eq!(address::masked("x"), None);
        assert_eq!(address::limited("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::/64");
    }

    #[test]
    fn a_wildcard_grants_no_explicit_scope() {
        let catalog = Catalog { explicit_scopes: vec!["manage:moderation".into()], ..Catalog::default() };
        let has = |granted: &[&str], required| {
            catalog.has_scope(&granted.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(), required)
        };
        assert!(has(&["*"], "read:posts") && has(&["read:*"], "read:posts") && has(&["read:posts"], "read:posts"));
        assert!(!has(&["read:*"], "write:posts") && !has(&[], "read:posts"));
        assert!(!has(&["*"], "manage:moderation") && !has(&["manage:*"], "manage:moderation"));
        assert!(has(&["manage:moderation"], "manage:moderation"));
    }

    #[test]
    fn a_key_is_read_from_either_header() {
        let of = |pairs: &[(&'static str, &'static str)]| {
            let headers =
                pairs.iter().map(|(k, v)| (HeaderName::from_static(k), v.parse().unwrap())).collect::<HeaderMap>();
            presented(&headers)
        };
        assert_eq!(of(&[("authorization", "BeArEr  rmh_live_x ")]).as_deref(), Some("rmh_live_x"));
        assert_eq!(of(&[("authorization", "Basic x"), ("x-api-key", "k")]).as_deref(), Some("k"));
        assert_eq!(of(&[("x-api-key", "")]), None);
    }
}
