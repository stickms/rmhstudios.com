//! Discord Activities over HTTP: who a token belongs to (`lib/discord/verify-activity-token.server.ts` with its
//! budget, `verify-budget.server.ts`), where an instance runs and who is in it (`activity-instance.server.ts`), and the
//! exchange of an authorization code (`lib/api/routes/discord.token.server.ts`).
//!
//! Discord counts the refusals it gives each address and blocks the address past a number, which would stop all of the
//! site's Discord traffic. So a token that cannot be one is not asked about, unseen tokens are limited per address, and
//! refusals are counted across every process.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, Request, StatusCode, header};
use http_body_util::Full;
use sha2::{Digest, Sha256};
use tokio::sync::OnceCell;

use crate::cache::Lru;
use crate::client_ip;
use crate::js::{self, At, Json};
use crate::limit::{Limit, Limiter};
use crate::outbound;

const API: &str = "https://discord.com/api";
const PATIENCE: Duration = Duration::from_secs(5);
const MOST_BYTES: usize = 1 << 20;

/// A bearer request. None when Discord could not be asked or its answer not read.
async fn ask(url: &str, authorization: &str) -> Option<(StatusCode, Option<Json>)> {
    let request = Request::get(url).header(header::AUTHORIZATION, authorization).body(Full::default()).ok()?;
    read(outbound::send(request, PATIENCE).await.ok()?, PATIENCE).await
}

/// The status and the body as JSON. None when the body broke off.
async fn read(
    response: http::Response<hyper::body::Incoming>,
    patience: Duration,
) -> Option<(StatusCode, Option<Json>)> {
    let status = response.status();
    let body = outbound::read(response.into_body(), MOST_BYTES, patience).await.ok()?;
    Some((status, Json::parse(&body)))
}

/// Bounded, timed, in this process only: a verdict on a bearer token never goes to Redis.
struct Kept<T>(Mutex<Lru>, std::marker::PhantomData<T>);

impl<T: Clone + Send + Sync + 'static> Kept<T> {
    fn new() -> Kept<T> {
        Kept(Mutex::new(Lru::new(1000, 4 << 20)), std::marker::PhantomData)
    }

    fn get(&self, key: &str) -> Option<T> {
        let found = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key)?;
        found.downcast_ref::<T>().cloned()
    }

    fn set(&self, key: &str, value: T, ttl: Duration) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).set(key, Arc::new(value), ttl, 256);
    }
}

/// Concurrent callers of one key share one call (`createSingleFlight`).
pub(crate) struct Flights<T>(pub(crate) Mutex<HashMap<String, Arc<OnceCell<T>>>>);

impl<T: Clone> Flights<T> {
    pub(crate) async fn run(&self, key: &str, call: impl Future<Output = T>) -> T {
        let cell = self.0.lock().unwrap_or_else(PoisonError::into_inner).entry(key.to_owned()).or_default().clone();
        let value = cell.get_or_init(|| call).await.clone();
        let mut flights = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if flights.get(key).is_some_and(|now| Arc::ptr_eq(now, &cell)) {
            flights.remove(key);
        }
        value
    }
}

/* ── A token ─────────────────────────────────────────────────────────────── */

/// A verified token is trusted for at most this long, and never past its own expiry.
const CACHE_MS: i64 = 5 * 60 * 1000;
/// A token Discord refused is not asked about again for this long.
const DENIED_TTL: Duration = Duration::from_secs(60);
/// Unseen tokens per client address per minute, across every process.
const VERIFY_PER_ADDRESS: Limit = Limit::new("discord-activity-verify", 30.0, 60_000).exact();
/// Refused verifications across every process per window.
const DENIED_PER_WINDOW: Limit = Limit::new("discord-activity-verify-denied", 300.0, 60_000).exact();

#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub discord_id: String,
    /// `global_name`, else `username`.
    pub username: Option<String>,
    /// Epoch ms at which the Discord token itself stops being valid.
    pub expires_at: i64,
}

#[derive(Clone)]
enum Verdict {
    Ok(Identity),
    /// Discord refused it: safe to remember.
    Denied,
    /// Says nothing about the token, so never remembered.
    Transient,
}

struct Verifier {
    cache: Kept<Identity>,
    denied: Kept<()>,
    limit_logged: Kept<()>,
    flights: Flights<Verdict>,
    /// The end of the window in which the shared refusal count went over the cap.
    closed_until: AtomicI64,
    logged_closed: AtomicI64,
}

impl Verifier {
    fn new() -> Verifier {
        Verifier {
            cache: Kept::new(),
            denied: Kept::new(),
            limit_logged: Kept::new(),
            flights: Flights(Mutex::default()),
            closed_until: AtomicI64::new(0),
            logged_closed: AtomicI64::new(0),
        }
    }

    async fn verify(&self, limiter: &Limiter, base: &str, app_id: &str, token: &str, ip: &str) -> Option<Identity> {
        if app_id.is_empty() || !plausible_token(token) {
            return None;
        }
        let key: String = Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if let Some(hit) = self.cache.get(&key) {
            return Some(hit);
        }
        if self.denied.get(&key).is_some() || At::now().0 < self.closed_until.load(Ordering::Relaxed) {
            return None;
        }
        let address = client_ip::limited(ip);
        if limiter.check(&VERIFY_PER_ADDRESS, &address).await.is_some() {
            if self.limit_logged.get(&address).is_none() {
                self.limit_logged.set(&address, (), VERIFY_PER_ADDRESS.window);
                eprintln!("[discord-activity] token verification rate limit hit for {address}");
            }
            return None;
        }
        match self.flights.run(&key, lookup(base, token, app_id)).await {
            Verdict::Ok(identity) => {
                let ms = (identity.expires_at - At::now().0).clamp(0, CACHE_MS);
                self.cache.set(&key, identity.clone(), Duration::from_millis(ms as u64));
                Some(identity)
            }
            Verdict::Denied => {
                self.denied.set(&key, (), DENIED_TTL);
                self.record_denied(limiter).await;
                None
            }
            Verdict::Transient => None,
        }
    }

    /// Counts one token Discord refused. Over the cap, unseen tokens are not asked about until the window ends.
    async fn record_denied(&self, limiter: &Limiter) {
        let Some(over) = limiter.check(&DENIED_PER_WINDOW, "all").await else { return };
        let seconds = over.headers.get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()?.parse::<i64>().ok());
        let window = DENIED_PER_WINDOW.window.as_millis() as i64;
        let now = At::now().0;
        self.closed_until.fetch_max(now + seconds.map_or(window, |s| s * 1000), Ordering::Relaxed);
        if now - self.logged_closed.load(Ordering::Relaxed) >= window {
            self.logged_closed.store(now, Ordering::Relaxed);
            eprintln!(
                "[discord-activity] more than {} refused tokens in a minute; new Activity tokens are not verified until the window ends",
                DENIED_PER_WINDOW.most
            );
        }
    }
}

/// False for a value that cannot be a Discord access token, so it is refused without asking.
pub fn plausible_token(token: &str) -> bool {
    let body = token.trim_end_matches('=');
    token.len() <= 128 && !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~+/-".contains(&b))
}

async fn lookup(base: &str, token: &str, app_id: &str) -> Verdict {
    // `/oauth2/@me` and not `/users/@me`: the answer names the application the token was issued for.
    let Some((status, body)) = ask(&format!("{base}/v10/oauth2/@me"), &format!("Bearer {token}")).await else {
        return Verdict::Transient;
    };
    if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
        return Verdict::Transient;
    }
    if !status.is_success() {
        return Verdict::Denied;
    }
    let Some(info) = body else { return Verdict::Transient };
    let of = |object: &str, name: &str| info.get(object).and_then(|o| o.get(name)).and_then(Json::as_str);
    if of("application", "id") != Some(app_id) {
        return Verdict::Denied;
    }
    let expires = info.get("expires").and_then(Json::as_str).and_then(At::parse);
    let Some(expires) = expires.filter(|at| at.0 > At::now().0) else { return Verdict::Denied };
    let Some(id) = of("user", "id").filter(|id| !id.is_empty()) else { return Verdict::Denied };
    let name = of("user", "global_name").filter(|n| !n.is_empty()).or_else(|| of("user", "username"));
    Verdict::Ok(Identity {
        discord_id: id.to_owned(),
        username: name.filter(|n| !n.is_empty()).map(str::to_owned),
        expires_at: expires.0,
    })
}

/// The Discord identity behind a valid Activity token for our application, else None (`verifyDiscordActivityToken`).
/// `ip` is the caller's address.
pub async fn verify_activity_token(limiter: &Limiter, token: &str, ip: &str) -> Option<Identity> {
    static VERIFIER: LazyLock<Verifier> = LazyLock::new(Verifier::new);
    let app_id = std::env::var("DISCORD_ACTIVITY_CLIENT_ID").ok()?;
    VERIFIER.verify(limiter, API, &app_id, token, ip).await
}

/// The token of `Authorization: Bearer <token>` (`bearerToken`).
pub fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let value = client_ip::header(headers, "authorization")?;
    let rest = value.get(..6).filter(|scheme| scheme.eq_ignore_ascii_case("bearer")).and(value.get(6..))?;
    let token = rest.trim_start_matches(js::is_space);
    (token.len() < rest.len() && !token.is_empty() && !token.contains(js::is_space)).then(|| token.to_owned())
}

/* ── An Activity instance ────────────────────────────────────────────────── */

const MEMBERS_TTL: Duration = Duration::from_secs(30);
const UNKNOWN_TTL: Duration = Duration::from_secs(60);
/// A user missing from a kept list may have just joined: asked again, but not more often than this.
const REFRESH_AFTER_MS: i64 = 5_000;
/// Instance lookups per Discord user per minute, counted in this process as Node counts them.
const LOOKUPS_PER_USER: Limit = Limit::new("discord-activity-instance", 20.0, 60_000).exact();

#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub channel_id: String,
    /// None for an instance in a DM or group DM.
    pub guild_id: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Where {
    Ok(Location),
    /// No application id or bot token.
    Unconfigured,
    Refused,
    /// Discord could not answer.
    Unavailable,
}

#[derive(Clone)]
struct Instance {
    users: Arc<[String]>,
    location: Location,
    at: i64,
}

#[derive(Clone)]
enum Lookup {
    Found(Instance),
    Unknown,
    Transient,
}

struct Instances {
    found: Kept<Instance>,
    unknown: Kept<()>,
    flights: Flights<Lookup>,
    budget: Limiter,
}

impl Instances {
    fn new() -> Instances {
        Instances {
            found: Kept::new(),
            unknown: Kept::new(),
            flights: Flights(Mutex::default()),
            budget: Limiter::new(None, None),
        }
    }

    async fn resolve(&self, base: &str, app_id: &str, bot: &str, user: &str, instance: Option<&str>) -> Where {
        if app_id.is_empty() || bot.is_empty() {
            return Where::Unconfigured;
        }
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
        let Some(id) = instance.filter(|id| (1..=128).contains(&id.len()) && id.bytes().all(word)) else {
            return Where::Refused;
        };
        if self.unknown.get(id).is_some() {
            return Where::Refused;
        }
        if let Some(kept) = self.found.get(id) {
            if kept.users.iter().any(|u| u == user) {
                return Where::Ok(kept.location);
            }
            if At::now().0 - kept.at < REFRESH_AFTER_MS {
                return Where::Refused;
            }
        }
        if self.budget.check(&LOOKUPS_PER_USER, user).await.is_some() {
            return Where::Refused;
        }
        let url = format!("{base}/v10/applications/{}/activity-instances/{id}", js::encode_component(app_id));
        match self.flights.run(id, instance_lookup(&url, bot)).await {
            Lookup::Transient => Where::Unavailable,
            Lookup::Unknown => {
                self.unknown.set(id, (), UNKNOWN_TTL);
                Where::Refused
            }
            Lookup::Found(found) => {
                self.found.set(id, found.clone(), MEMBERS_TTL);
                match found.users.iter().any(|u| u == user) {
                    true => Where::Ok(found.location),
                    false => Where::Refused,
                }
            }
        }
    }
}

async fn instance_lookup(url: &str, bot: &str) -> Lookup {
    let Some((status, body)) = ask(url, &format!("Bot {bot}")).await else { return Lookup::Transient };
    match status.as_u16() {
        404 => return Lookup::Unknown,
        // Our own bot token or its permissions: the operator's matter, not the caller's.
        401 | 403 => {
            eprintln!("[discord-activity] instance lookup rejected our bot token ({})", status.as_u16());
            return Lookup::Transient;
        }
        429 | 500.. => return Lookup::Transient,
        _ if !status.is_success() => return Lookup::Unknown,
        _ => {}
    }
    let Some(body) = body else { return Lookup::Transient };
    let of = |name: &str| body.get("location").and_then(|l| l.get(name)).and_then(Json::as_str);
    let channel = of("channel_id").filter(|c| !c.is_empty());
    let (Some(users), Some(channel)) = (body.get("users").and_then(Json::as_array), channel) else {
        return Lookup::Transient;
    };
    Lookup::Found(Instance {
        users: users.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
        location: Location {
            channel_id: channel.to_owned(),
            guild_id: of("guild_id").filter(|g| !g.is_empty()).map(str::to_owned),
        },
        at: At::now().0,
    })
}

/// Where the instance runs, if the verified Discord user `discord_id` is in it (`resolveActivityLocation`).
pub async fn resolve_activity_location(discord_id: &str, instance_id: Option<&str>) -> Where {
    static INSTANCES: LazyLock<Instances> = LazyLock::new(Instances::new);
    let set = |name: &str| std::env::var(name).ok();
    let app_id = set("DISCORD_ACTIVITY_CLIENT_ID").unwrap_or_default();
    // `??`: an empty one does not fall through.
    let bot = set("DISCORD_ACTIVITY_BOT_TOKEN").or_else(|| set("DISCORD_BOT_TOKEN")).unwrap_or_default();
    INSTANCES.resolve(API, &app_id, &bot, discord_id, instance_id).await
}

/* ── The code exchange ───────────────────────────────────────────────────── */

pub struct Exchanged {
    /// As Discord gave it. None leaves it out of the answer.
    pub access_token: Option<Json>,
    /// Who the token belongs to, when Discord said.
    pub discord_id: Option<String>,
}

pub enum ExchangeError {
    /// Discord refused the code.
    Refused,
    Broke(&'static str),
}

/// Longer than Node's own limit on headers never is; Node sets none here.
const EXCHANGE_PATIENCE: Duration = Duration::from_secs(30);

pub async fn exchange_code(client_id: &str, client_secret: &str, code: &str) -> Result<Exchanged, ExchangeError> {
    exchange_at(API, client_id, client_secret, code).await
}

async fn exchange_at(base: &str, client_id: &str, client_secret: &str, code: &str) -> Result<Exchanged, ExchangeError> {
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", client_id)
        .append_pair("client_secret", client_secret)
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", code)
        .finish();
    let unasked = ExchangeError::Broke("Discord could not be asked");
    let request = Request::post(format!("{base}/oauth2/token"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Full::new(Bytes::from(form)))
        .map_err(|_| ExchangeError::Broke("no request"))?;
    let Ok(response) = outbound::send(request, EXCHANGE_PATIENCE).await else { return Err(unasked) };
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let body = outbound::read(response.into_body(), MOST_BYTES, EXCHANGE_PATIENCE).await;
        let body = body.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        eprintln!("Discord token exchange failed: {status} {}", js::head(&body, 500));
        return Err(ExchangeError::Refused);
    }
    let Some((_, Some(tokens))) = read(response, EXCHANGE_PATIENCE).await else { return Err(unasked) };
    let access_token = tokens.get("access_token").cloned();
    let token = access_token.as_ref().and_then(Json::as_str).unwrap_or("undefined");
    let user = Request::get(format!("{base}/v10/users/@me"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Full::default())
        .map_err(|_| ExchangeError::Broke("no request"))?;
    let Ok(response) = outbound::send(user, EXCHANGE_PATIENCE).await else {
        return Err(ExchangeError::Broke("Discord could not be asked"));
    };
    let discord_id = if response.status().is_success() {
        let Some((_, Some(user))) = read(response, EXCHANGE_PATIENCE).await else {
            return Err(ExchangeError::Broke("Discord's user could not be read"));
        };
        user.get("id").and_then(Json::as_str).map(str::to_owned)
    } else {
        None
    };
    Ok(Exchanged { access_token, discord_id })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// Discord on this machine, and how often it was asked.
    async fn fake(reply: fn(&str) -> (u16, &'static str)) -> (String, Arc<AtomicUsize>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = vec![0; 8192];
                let n = stream.read(&mut request).await.unwrap_or(0);
                count.fetch_add(1, Ordering::SeqCst);
                let (status, body) = reply(&String::from_utf8_lossy(&request[..n]));
                let head =
                    format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(format!("{head}{body}").as_bytes()).await;
            }
        });
        (base, asked)
    }

    #[test]
    fn what_cannot_be_a_token_is_not_asked_about() {
        for token in ["abc", "a.b_c~d+e/f-g==", &"a".repeat(128)] {
            assert!(plausible_token(token), "{token}");
        }
        for token in ["", "=", "a b", "a=b", "é", &"a".repeat(129)] {
            assert!(!plausible_token(token), "{token}");
        }
        let of = |value: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::AUTHORIZATION, value.parse().unwrap());
            bearer_token(&headers)
        };
        assert_eq!(of("bearer  abc").as_deref(), Some("abc"));
        for value in ["Bearerabc", "Bearer a b", "Bearer ", "Basic abc"] {
            assert_eq!(of(value), None, "{value}");
        }
    }

    #[tokio::test]
    async fn a_token_is_ours_or_it_is_remembered_as_refused() {
        let (base, asked) = fake(|request| {
            if request.contains("Bearer good") {
                (200, r#"{"application":{"id":"app"},"expires":"2999-01-01T00:00:00.000000+00:00","user":{"id":"7","username":"u","global_name":""}}"#)
            } else if request.contains("Bearer other") {
                (200, r#"{"application":{"id":"theirs"},"expires":"2999-01-01T00:00:00Z","user":{"id":"7"}}"#)
            } else if request.contains("Bearer down") {
                (503, "")
            } else {
                (401, "{}")
            }
        })
        .await;
        let (verifier, limiter) = (Verifier::new(), Limiter::new(None, None));
        let ask = |token: &'static str| verifier.verify(&limiter, &base, "app", token, "203.0.113.9");
        let good = ask("good").await.unwrap();
        assert_eq!((good.discord_id.as_str(), good.username.as_deref()), ("7", Some("u")));
        assert_eq!(ask("good").await, Some(good));
        for token in ["other", "other", "bad", "bad", "down", "down"] {
            assert_eq!(ask(token).await, None, "{token}");
        }
        // Good once, each refused one once, and a failure every time.
        assert_eq!(asked.load(Ordering::SeqCst), 5);
    }

    #[tokio::test]
    async fn unseen_tokens_are_limited_by_address_and_refusals_by_everybody() {
        let (base, asked) = fake(|_| (401, "{}")).await;
        let (verifier, limiter) = (Verifier::new(), Limiter::new(None, None));
        for n in 0..40 {
            verifier.verify(&limiter, &base, "app", &format!("t{n}"), "2001:db8::1").await;
        }
        assert_eq!(asked.load(Ordering::SeqCst), 30);
        // The 301st refusal closes it.
        for n in 0..300 {
            verifier.verify(&limiter, &base, "app", &format!("u{n}"), &format!("198.51.{}.{}", n / 200, n % 200)).await;
        }
        assert_eq!(asked.load(Ordering::SeqCst), 301);
    }

    #[tokio::test]
    async fn an_instance_is_looked_up_once_and_only_its_members_are_told() {
        let (base, asked) = fake(|request| {
            if request.contains("/activity-instances/i-1 ") {
                (200, r#"{"users":["7",3],"location":{"channel_id":"c","guild_id":""}}"#)
            } else if request.contains("/activity-instances/down ") {
                (401, "{}")
            } else {
                (404, "{}")
            }
        })
        .await;
        let instances = Instances::new();
        let ask = |user: &'static str, id: &'static str| instances.resolve(&base, "app", "bot", user, Some(id));
        let there = Where::Ok(Location { channel_id: "c".into(), guild_id: None });
        assert_eq!(ask("7", "i-1").await, there);
        assert_eq!(ask("7", "i-1").await, there);
        assert_eq!(ask("8", "i-1").await, Where::Refused);
        assert_eq!(ask("7", "gone").await, Where::Refused);
        assert_eq!(ask("7", "gone").await, Where::Refused);
        assert_eq!(ask("7", "down").await, Where::Unavailable);
        assert_eq!(ask("7", "../x").await, Where::Refused);
        assert_eq!(asked.load(Ordering::SeqCst), 3);
        assert_eq!(instances.resolve(&base, "", "bot", "7", Some("i-1")).await, Where::Unconfigured);
    }

    #[tokio::test]
    async fn a_code_is_exchanged() {
        let (base, _) = fake(|request| {
            if request.starts_with("GET /v10/users/@me") {
                (200, r#"{"id":"7"}"#)
            } else if request.contains("code=good") && request.contains("grant_type=authorization_code") {
                (200, r#"{"access_token":"at"}"#)
            } else {
                (400, "{}")
            }
        })
        .await;
        let done = exchange_at(&base, "id", "secret", "good").await.ok().unwrap();
        assert_eq!((done.access_token.unwrap().as_str(), done.discord_id.as_deref()), (Some("at"), Some("7")));
        assert!(matches!(exchange_at(&base, "id", "secret", "bad").await, Err(ExchangeError::Refused)));
    }
}
