//! Sign-in: `/api/auth/*`, which Node gives to Better Auth (`lib/auth.ts`, `app/routes/api/auth/$.ts`).
//!
//! These are not endpoints of `crate::endpoint`: Better Auth checks in an order of its own and says refusals in words of
//! its own, and both are kept here. The order is in one place, `answer`: rate limit, the body, the origin and where the
//! browser would be sent, the recent sign-in for what changes how somebody signs in, then the handler; the security log
//! after it. A path that is not listed here is Node's, and so is one that is not yet compared (`Route::ready`).
//!
//! Cookies, hashes, tokens and rows are Better Auth's to the byte, so a session or a link made by one server works on
//! the other, both ways.

pub mod effects;
pub mod hooks;
pub mod origin;
pub mod secrets;
pub mod session;
pub mod verification;
pub mod wire;

mod account;
mod deletion;
mod merge;
mod passkeys;
mod passwords;
pub(crate) mod provider;
mod sessions;
mod social;
mod two_factor;
mod webauthn;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use bytes::{Bytes, BytesMut};
use http::{HeaderMap, HeaderName, HeaderValue, Method, header};
use http_body::Body;
use http_body_util::BodyExt;

use crate::App;
use crate::client_ip::header as read_header;
use crate::js::{self, At, Json};
use crate::reply::Reply;
pub use wire::{Cx, Request, Run, Running, Stop};

/// The template of every path here, as `paths.txt` has it.
pub const TEMPLATE: &str = "/api/auth/$";
const BASE: &str = "/api/auth";

/// What sign-in needs from the environment.
pub struct Config {
    /// `BETTER_AUTH_SECRET`.
    pub secret: String,
    /// What the hashes of addresses are keyed with.
    pub ip_secret: String,
    /// The site's cookies are for https alone.
    pub secure: bool,
    pub production: bool,
    /// The origin of `BETTER_AUTH_URL`, without a slash at its end.
    pub site: String,
    /// `trustedOrigins`: where a browser may be sent, and whose pages may post.
    pub trusted: Vec<String>,
    /// `RESEND_API_KEY` is set: an address must be confirmed, and mail really goes out.
    pub email: bool,
    pub discord: Option<(String, String)>,
    pub github: Option<(String, String)>,
    pub steam_key: Option<String>,
    pub turnstile: Option<String>,
    pub passkey_rp_id: Option<String>,
    pub passkey_origins: Vec<String>,
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

impl Config {
    /// Or why sign-in cannot be done here as Node does it.
    pub fn from_environment(secret: &str, site: &str) -> Result<Config, String> {
        if set("BETTER_AUTH_RATE_LIMIT_DB").as_deref() == Some("1") {
            return Err("BETTER_AUTH_RATE_LIMIT_DB is set, and Rust counts in memory".to_owned());
        }
        let site = url::Url::parse(site).map_err(|_| "BETTER_AUTH_URL is no address".to_owned())?;
        let secure = site.scheme() == "https";
        let site = site.origin().ascii_serialization();
        let mut trusted =
            vec![site.clone(), "https://rmhstudios.com".to_owned(), "https://www.rmhstudios.com".to_owned()];
        for more in set("BETTER_AUTH_TRUSTED_ORIGINS").iter().flat_map(|list| list.split(',')) {
            if more.contains('*') || more.contains('?') {
                return Err("BETTER_AUTH_TRUSTED_ORIGINS has a pattern, and Rust compares whole origins".to_owned());
            }
            if !more.is_empty() {
                trusted.push(more.to_owned());
            }
        }
        let pair = |id: &str, secret: &str| Some((set(id)?, set(secret)?));
        let trimmed = |name: &str| set(name).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty());
        Ok(Config {
            secret: secret.to_owned(),
            ip_secret: set("IP_HASH_SECRET").unwrap_or_else(|| secret.to_owned()),
            secure,
            production: std::env::var("NODE_ENV").is_ok_and(|env| env == "production"),
            site,
            trusted,
            email: set("RESEND_API_KEY").is_some(),
            discord: pair("DISCORD_CLIENT_ID", "DISCORD_CLIENT_SECRET"),
            github: pair("GITHUB_CLIENT_ID", "GITHUB_CLIENT_SECRET"),
            steam_key: set("STEAM_API_KEY"),
            turnstile: trimmed("TURNSTILE_SITE_KEY").and(trimmed("TURNSTILE_SECRET_KEY")),
            passkey_rp_id: set("PASSKEY_RP_ID"),
            passkey_origins: set("PASSKEY_ORIGIN")
                .map(|list| list.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
        })
    }

    /// `ctx.context.baseURL`.
    pub fn base(&self) -> String {
        format!("{}{BASE}", self.site)
    }
}

/// One path and what answers it.
pub struct Route {
    pub method: Method,
    /// Behind `/api/auth`, a part that varies as `:name`.
    pub path: &'static str,
    run: Run,
    /// Compared with Node's. Until then it is Node's, unless `WEB_RS_AUTH_UNPROVEN=1` asks for it, which is how it is
    /// compared.
    ready: bool,
    /// Takes a form as well as JSON (`allowedMediaTypes`).
    form: bool,
    /// Sends mail, so it is Node's where mail really goes out and Rust has nothing to send it with.
    sends: bool,
    /// Takes a form and nothing else.
    form_only: bool,
}

impl Route {
    pub fn new(method: Method, path: &'static str, run: Run) -> Route {
        Route { method, path, run, ready: false, form: false, sends: false, form_only: false }
    }

    pub fn ready(self) -> Route {
        Route { ready: true, ..self }
    }

    pub fn form(self) -> Route {
        Route { form: true, ..self }
    }

    pub fn only_form(self) -> Route {
        Route { form_only: true, ..self }
    }

    pub fn sends(self) -> Route {
        Route { sends: true, ..self }
    }

    /// The path with its parts, if this route is of it.
    fn takes(&self, path: &str) -> Option<Vec<(&'static str, String)>> {
        let mut params = Vec::new();
        let mut given = path.split('/');
        for part in self.path.split('/') {
            let text = given.next()?;
            match part.strip_prefix(':') {
                Some(name) if !text.is_empty() => params.push((name, text.to_owned())),
                None if part == text => {}
                _ => return None,
            }
        }
        given.next().is_none().then_some(params)
    }
}

/// `route!(GET, "/get-session", get_session)`: an `async fn(&mut Cx) -> Result<Reply, Stop>` under a path.
macro_rules! route {
    ($method:ident, $path:expr, $handler:path) => {{
        fn run(cx: &mut $crate::auth::Cx) -> $crate::auth::Running<'_> {
            Box::pin($handler(cx))
        }
        $crate::auth::Route::new(http::Method::$method, $path, run)
    }};
}
pub(crate) use route;

/// Every path Rust has. A line for each file that has routes.
fn all() -> Vec<Route> {
    [
        account::routes(),
        merge::routes(),
        passkeys::routes(),
        passwords::routes(),
        provider::routes(),
        sessions::routes(),
        social::routes(),
        two_factor::routes(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub struct Router {
    routes: Vec<Route>,
    counts: Mutex<HashMap<String, Count>>,
}

struct Count {
    count: u32,
    last: i64,
    until: i64,
}

impl Router {
    /// The paths this server answers: those compared with Node, without those `off` names. `names` gets every name of
    /// `off` that is one of these, so that the rest of the API does not take it for a mistake.
    pub fn new(config: &Config, off: &str, names: &mut Vec<String>) -> Router {
        let unproven = set("WEB_RS_AUTH_UNPROVEN").as_deref() == Some("1");
        let mut routes = all();
        routes.retain(|route| {
            (route.ready || unproven)
                && !(route.sends && config.email)
                && social::ours(config, route.path)
                // Turnstile asks Cloudflare, which Rust cannot yet.
                && !(config.turnstile.is_some() && matches!(route.path, "/sign-up/email" | "/request-password-reset"))
        });
        for name in off.split(',').map(str::trim).filter(|name| !name.is_empty()) {
            let (method, path) =
                name.split_once(char::is_whitespace).map_or((None, name), |(method, path)| (Some(method), path.trim()));
            let Some(path) = path.strip_prefix(BASE) else { continue };
            let known = |route: &Route| {
                route.path == path && method.is_none_or(|method| method.eq_ignore_ascii_case(route.method.as_str()))
            };
            // `/api/auth/$` is all of them.
            if path == "/$" {
                routes.clear();
                names.push(name.to_owned());
            } else if all().iter().any(known) {
                routes.retain(|route| !known(route));
                names.push(name.to_owned());
            }
        }
        Router { routes, counts: Mutex::default() }
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    fn find(&self, method: &Method, path: &str) -> Option<(&Route, Vec<(&'static str, String)>)> {
        self.routes.iter().filter(|route| route.method == *method).find_map(|route| Some((route, route.takes(path)?)))
    }

    /// Whether a request for `path` (all of it, with `/api/auth`) is Rust's.
    pub fn takes(&self, method: &Method, path: &str) -> bool {
        path.strip_prefix(BASE).is_some_and(|path| self.find(method, path).is_some())
    }

    /// `decideConsume`: how long to wait, when this request is one too many.
    fn too_many(&self, key: &str, window: i64, most: u32) -> Option<i64> {
        let now = At::now().0;
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        if counts.len() > 100_000 {
            counts.retain(|_, count| now < count.until);
            if counts.len() > 100_000 {
                counts.clear();
            }
        }
        let next = match counts.get(key).filter(|count| now < count.until) {
            Some(count) if now - count.last < window * 1000 => {
                if count.count >= most {
                    return Some((count.last + window * 1000 - now + 999).div_euclid(1000));
                }
                count.count + 1
            }
            _ => 1,
        };
        counts.insert(key.to_owned(), Count { count: next, last: now, until: now + window * 1000 });
        None
    }
}

/// `resolveRateLimitConfig`: how many in how many seconds. None for a path without a limit.
fn limit_of(path: &str) -> Option<(i64, u32)> {
    // `customRules` of `lib/auth.ts`, which have the last word.
    match path {
        "/get-session" => return None,
        "/sign-in/email" | "/sign-up/email" | "/reset-password" => return Some((60, 10)),
        "/request-password-reset" | "/send-verification-email" | "/email-otp/send-verification-otp" => {
            return Some((300, 3));
        }
        "/email-otp/verify-email" => return Some((300, 10)),
        "/change-email" => return Some((300, 5)),
        "/link-social" | "/unlink-account" => return Some((60, 10)),
        "/change-password" => return Some((60, 5)),
        _ if path.starts_with("/two-factor/") => return Some((60, 10)),
        _ => {}
    }
    // The plugins' rules.
    if path.starts_with("/account-merge/") && !path.ends_with("/eligibility") {
        return Some((60, 10));
    }
    match path {
        "/oauth2/token" => return Some((60, 20)),
        "/oauth2/authorize" | "/oauth2/revoke" => return Some((60, 30)),
        "/oauth2/introspect" => return Some((60, 100)),
        "/oauth2/userinfo" => return Some((60, 60)),
        _ => {}
    }
    // Better Auth's own.
    if ["/sign-in", "/sign-up", "/change-password", "/change-email"].iter().any(|start| path.starts_with(start)) {
        return Some((10, 3));
    }
    if path.starts_with("/forget-password") {
        return Some((60, 3));
    }
    Some((60, 200))
}

/// Endpoints that change how an account signs in need a session of the last ten minutes (`NEEDS_RECENT_SIGN_IN`).
const NEEDS_RECENT: [&str; 7] = [
    "/link-social",
    "/unlink-account",
    "/change-email",
    "/link/steam",
    "/account-merge/start",
    "/passkey/generate-register-options",
    "/passkey/verify-registration",
];
pub const RECENT_MS: i64 = 10 * 60 * 1000;

const MOST_BODY: usize = 1_000_000;

async fn read_body<B: Body<Data = Bytes> + Send>(body: B) -> Option<Bytes> {
    let whole = async {
        let mut body = std::pin::pin!(body);
        let mut whole = BytesMut::new();
        while let Some(frame) = body.frame().await {
            let Ok(data) = frame.ok()?.into_data() else { continue };
            if whole.len() + data.len() > MOST_BODY {
                return None;
            }
            whole.extend_from_slice(&data);
        }
        Some(whole.freeze())
    };
    tokio::time::timeout(std::time::Duration::from_secs(60), whole).await.ok()?
}

/// `getBody`: what the router makes of a body.
fn parse_body(headers: &HeaderMap, bytes: &[u8], form: bool, form_only: bool) -> Result<Option<Json>, Stop> {
    let content = read_header(headers, "content-type").unwrap_or_default();
    let lower = content.to_ascii_lowercase();
    let media = lower.split(';').next().unwrap_or_default().trim();
    let is_form = media == "application/x-www-form-urlencoded";
    let allowed = (media == "application/json" && !form_only) || ((form || form_only) && is_form);
    if !allowed {
        let types = match () {
            () if form_only => "application/x-www-form-urlencoded",
            () if form => "application/x-www-form-urlencoded, application/json",
            () => "application/json",
        };
        if lower.is_empty() {
            if bytes.is_empty() {
                return Ok(None);
            }
            let text = format!("Content-Type is required. Allowed types: {types}");
            return Err(wire::refused(415, "UNSUPPORTED_MEDIA_TYPE", &text));
        }
        let text = format!("Content-Type \"{content}\" is not allowed. Allowed types: {types}");
        return Err(wire::refused(415, "UNSUPPORTED_MEDIA_TYPE", &text));
    }
    if is_form {
        let mut fields: Vec<(String, Json)> = Vec::new();
        for (name, value) in url::form_urlencoded::parse(bytes) {
            let value = Json::parse(&js::stringify(value.as_ref()).unwrap_or_default()).unwrap_or(Json::Null);
            match fields.iter_mut().find(|(known, _)| *known == name) {
                Some(field) => field.1 = value,
                None => fields.push((name.into_owned(), value)),
            }
        }
        return Ok(Some(Json::Object(fields)));
    }
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes));
    match Json::parse(text.as_bytes()) {
        Some(body) => Ok(Some(body)),
        None => Err(wire::refused(400, "BAD_REQUEST", "Invalid JSON in request body")),
    }
}

/// One request. `path`: all of it. The answer has the headers of `app/routes/api/auth/$.ts`.
pub async fn answer<B>(
    app: Arc<App>,
    router: &Router,
    method: Method,
    path: &str,
    query: &str,
    headers: Arc<HeaderMap>,
    body: B,
) -> Reply
where
    B: Body<Data = Bytes> + Send,
{
    let label = format!("{method} {path}");
    let broke = |why: &str| {
        crate::metrics::error(&label, why, None);
        // Node's has no body and so names no type.
        let mut reply = wire::bare(500, Bytes::new());
        reply.headers.remove(header::CONTENT_TYPE);
        reply
    };
    let mut body = std::pin::pin!(body);
    let result = run(app.clone(), router, method, path, query, headers.clone(), body.as_mut()).await;
    crate::endpoint::discard(&mut body).await;
    let mut reply = match result {
        Ok(reply) => reply,
        Err(Stop::Said(reply)) => *reply,
        Err(Stop::Broke(fail)) => broke(&format!("{fail:?}")),
    };
    if !reply.headers.contains_key(header::CACHE_CONTROL) {
        reply.headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    }
    const CORS: [&str; 2] = ["https://rmhstudios.com", "https://www.rmhstudios.com"];
    if let Some(origin) = read_header(&headers, "origin").filter(|origin| CORS.contains(&origin.as_str())) {
        for (name, value) in [
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.as_str()),
            (header::ACCESS_CONTROL_ALLOW_CREDENTIALS, "true"),
            (header::ACCESS_CONTROL_ALLOW_METHODS, "GET, POST, OPTIONS"),
            (header::ACCESS_CONTROL_ALLOW_HEADERS, "Content-Type, Authorization"),
        ] {
            reply = reply.header(name, value);
        }
    }
    reply
}

async fn run<B>(
    app: Arc<App>,
    router: &Router,
    method: Method,
    path: &str,
    query: &str,
    headers: Arc<HeaderMap>,
    body: B,
) -> Result<Reply, Stop>
where
    B: Body<Data = Bytes> + Send,
{
    let path = path.strip_prefix(BASE).unwrap_or(path);
    let Some((route, params)) = router.find(&method, path) else { return Ok(wire::bare(404, Bytes::new())) };

    let ip = session::client_ip(read_header(&headers, "x-forwarded-for").as_deref())
        .or_else(|| (!app.auth.production).then(|| "127.0.0.1".to_owned()));
    if let Some((window, most)) = limit_of(path) {
        let key = format!("{}|{path}", ip.as_deref().unwrap_or("no-trusted-ip"));
        if let Some(wait) = router.too_many(&key, window, most) {
            let text = r#"{"message":"Too many requests. Please try again later."}"#;
            let reply = wire::bare(429, Bytes::from_static(text.as_bytes()));
            return Ok(reply.header(HeaderName::from_static("x-retry-after"), &wait.to_string()));
        }
    }

    let mut raw = Bytes::new();
    let body = if method == Method::GET {
        None
    } else {
        let Some(bytes) = read_body(body).await else { return Ok(wire::bare(413, Bytes::new())) };
        let parsed = parse_body(&headers, &bytes, route.form, route.form_only)?;
        raw = bytes;
        parsed
    };
    let request = Request {
        method: method.clone(),
        path: path.to_owned(),
        params,
        query: js::search_params(query),
        headers,
        body,
    };
    if method != Method::GET {
        origin::check(&app.auth, &request)?;
    }

    let mut cx = Cx::new(app, request);
    cx.raw = raw;
    let done = handle(&mut cx, route).await;
    let mut reply = match done {
        Ok(reply) => reply,
        Err(Stop::Said(reply)) => *reply,
        // What was written to the browser before it broke is not sent: Node's answers a bare 500.
        Err(broke) => return Err(broke),
    };
    for (name, value) in &cx.headers {
        if let Ok(value) = HeaderValue::from_str(value) {
            reply.headers.insert(name.clone(), value);
        }
    }
    cx.jar.write(&mut reply.headers);
    Ok(reply)
}

/// The hooks before and behind a handler.
async fn handle(cx: &mut Cx, route: &Route) -> Result<Reply, Stop> {
    let actor = hooks::actor(cx).await;
    if cx.request.path == "/change-email" {
        account::refuse_placeholder(&cx.request)?;
    }
    if NEEDS_RECENT.contains(&cx.request.path.as_str()) {
        // The row and not the copy in the cookie: a session that was ended must not pass. Without one the handler
        // answers 401 itself.
        if let Some(signed) = session::current(cx, true).await?
            && At::now().0 - signed.session.created_at.0 > RECENT_MS
        {
            // Thrown by the hook: its own order of the two fields, and no cookie goes with it.
            cx.jar = wire::Jar::default();
            let body = br#"{"code":"SESSION_NOT_FRESH","message":"Sign in again to change how you sign in."}"#;
            return Err(Stop::Said(Box::new(wire::bare(403, Bytes::from_static(body)))));
        }
    }
    // The OAuth provider's hooks, behind the site's own as in Node.
    // A refusal of a hook takes no cookie with it.
    provider::before(cx).inspect_err(|_| cx.jar = wire::Jar::default())?;
    let done = (route.run)(cx).await;
    if let Some(actor) = actor
        && done.as_ref().is_ok_and(|reply| reply.status.as_u16() < 400)
    {
        hooks::succeeded(cx, actor);
    }
    provider::after(cx, done).await
}
