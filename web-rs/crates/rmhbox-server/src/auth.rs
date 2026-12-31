//! `auth.ts` with `server/shared/{session-auth,discord-activity-auth,protocol}.ts`: who a handshake is.
//!
//! Two credentials and no other: a Better Auth session token (`auth.token`), or a Discord Activity access token
//! (`auth.discordToken`) that was issued to our Activity application and has not expired.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::db::{Db, LinkedRow, SessionRow};
use crate::hub::Identity;
use crate::limit::Limiter;
use crate::log;

/// A revoked session is honoured for at most this.
pub const AUTH_CACHE_TTL_MS: u64 = 60_000;
const AUTH_CACHE_MAX: usize = 10_000;
const DENIED_PER_WINDOW: u32 = 300;
const DENIED_WINDOW_MS: u64 = 60_000;
const DISCORD_TIMEOUT: Duration = Duration::from_secs(5);
/// The version of the events the site's pages know (`PROTOCOL_VERSION`); a test holds it to the TypeScript.
pub const PROTOCOL_VERSION: &str = "9e476e3a182eb810";

/// Entries good until their own end and for no longer than the TTL.
pub struct Cache<T> {
    map: HashMap<String, (T, u64, u64)>,
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self { map: HashMap::new() }
    }
}

impl<T: Clone> Cache<T> {
    pub fn get(&self, key: &str, now: u64) -> Option<T> {
        let (value, ends, at) = self.map.get(key)?;
        (now.saturating_sub(*at) < AUTH_CACHE_TTL_MS && *ends > now).then(|| value.clone())
    }
    pub fn set(&mut self, key: &str, value: T, ends: u64, now: u64) {
        if self.map.len() >= AUTH_CACHE_MAX {
            self.map.retain(|_, (_, ends, at)| now.saturating_sub(*at) < AUTH_CACHE_TTL_MS && *ends > now);
            if self.map.len() >= AUTH_CACHE_MAX {
                let oldest = self.map.iter().min_by_key(|(_, v)| v.2).map(|(k, _)| k.clone());
                oldest.map(|k| self.map.remove(&k));
            }
        }
        self.map.insert(key.to_owned(), (value, ends, now));
    }
}

/// What a session lookup found.
#[derive(Debug, PartialEq)]
pub enum Session {
    Ok,
    Expired,
    Banned,
}

/// The verdict on a session row, as the TypeScript judges it after the query.
pub fn judge(row: &SessionRow, now: u64) -> Session {
    if row.expires_at <= now {
        Session::Expired
    } else if row.banned_until.is_some_and(|b| b > now) {
        Session::Banned
    } else {
        Session::Ok
    }
}

#[derive(Clone, Debug)]
pub struct DiscordIdentity {
    pub discord_id: String,
    pub user_id: Option<String>,
    pub banned: bool,
    pub name: String,
    pub avatar_url: Option<String>,
    pub expires_at: u64,
}

/// The `connect_error` message a refused handshake gets.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Refused {
    Required,
    Failed,
    Expired,
    Unavailable,
    Outdated,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refused::Required => "AUTH_REQUIRED",
            Refused::Failed => "AUTH_FAILED",
            Refused::Expired => "SESSION_EXPIRED",
            Refused::Unavailable => "SERVICE_UNAVAILABLE",
            Refused::Outdated => "protocol-outdated",
        })
    }
}

/// `checkProtocol` with `SOCKET_PROTOCOL_STRICT`: Some is what the page sent, when it is to be turned away.
pub fn outdated(auth: &Value, strict: bool) -> Option<String> {
    let declared = auth.get("protocol").and_then(Value::as_str).unwrap_or_default();
    match declared {
        PROTOCOL_VERSION => None,
        "" if !strict => None,
        other => Some(other.to_owned()),
    }
}

/// A value that could be a Discord token: anything else is refused with no call.
pub fn plausible_token(token: &str) -> bool {
    let body = token.trim_end_matches('=');
    !body.is_empty() && token.len() <= 128 && body.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~+/-".contains(&b))
}

/// The address a verification is counted against: an IPv6 /64 is one.
pub fn rate_limit_address(ip: &str) -> String {
    let text = ip.trim();
    match text.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.to_string(),
        Ok(IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
            }
        },
        Err(_) => text.to_owned(),
    }
}

/// `handshakeIp`: what the proxies in front say, else the peer.
pub fn handshake_ip(header: impl Fn(&str) -> Option<String>, peer: Option<String>) -> String {
    if let Some(cf) = header("cf-connecting-ip").map(|v| v.trim().to_owned()).filter(|v| !v.is_empty()) {
        return cf;
    }
    let forwarded = header("x-forwarded-for").unwrap_or_default();
    let last = forwarded.split(',').map(str::trim).rfind(|p| !p.is_empty()).map(str::to_owned);
    last.or(peer).unwrap_or_else(|| "unknown".into())
}

fn avatar_url(id: &str, avatar: Option<&str>, discriminator: &str) -> String {
    if let Some(avatar) = avatar.filter(|a| !a.is_empty()) {
        return format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=128");
    }
    let index = if discriminator == "0" || discriminator.is_empty() {
        (id.parse::<u64>().unwrap_or(0) >> 22) % 6
    } else {
        discriminator.parse::<u64>().unwrap_or(0) % 5
    };
    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

/// `Date.parse` of an ISO time with an offset, in milliseconds.
pub fn parse_iso(text: &str) -> Option<u64> {
    let (date, time) = text.split_once('T')?;
    let mut date = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (date.next()??, date.next()??, date.next()??);
    let (time, offset) = match time.strip_suffix('Z') {
        Some(time) => (time, 0),
        None => {
            let at = time.rfind(['+', '-'])?;
            let (h, min) = time[at + 1..].split_once(':')?;
            let minutes = h.parse::<i64>().ok()? * 60 + min.parse::<i64>().ok()?;
            (&time[..at], if &time[at..=at] == "+" { minutes } else { -minutes })
        }
    };
    let mut time = time.split(':');
    let (h, min) = (time.next()?.parse::<i64>().ok()?, time.next()?.parse::<i64>().ok()?);
    let seconds: f64 = time.next().unwrap_or("0").parse().ok()?;
    // Howard Hinnant's days-from-civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let ms = (days * 86_400 + h * 3600 + (min - offset) * 60) * 1000 + (seconds * 1000.0) as i64;
    u64::try_from(ms).ok()
}

/// What `/oauth2/@me` answered, held to our application. None: refused.
pub fn read_me(body: &Value, app_id: &str, now: u64) -> Option<DiscordIdentity> {
    // With no application id there is nothing to bind the token to.
    if app_id.is_empty() || body["application"]["id"].as_str() != Some(app_id) {
        return None;
    }
    let expires_at = parse_iso(body["expires"].as_str()?).filter(|e| *e > now)?;
    let user = &body["user"];
    let id = user["id"].as_str().filter(|id| !id.is_empty())?;
    let name = [user["global_name"].as_str(), user["username"].as_str()]
        .into_iter()
        .flatten()
        .find(|n| !n.is_empty())
        .unwrap_or("Guest");
    let discriminator = user["discriminator"].as_str().unwrap_or("0");
    Some(DiscordIdentity {
        discord_id: id.to_owned(),
        user_id: None,
        banned: false,
        name: name.to_owned(),
        avatar_url: Some(avatar_url(id, user["avatar"].as_str(), discriminator)),
        expires_at,
    })
}

/// The linked site account's say over a Discord identity.
pub fn link(mut who: DiscordIdentity, row: Option<LinkedRow>, now: u64) -> DiscordIdentity {
    let Some(row) = row else { return who };
    if row.banned_until.is_some_and(|b| b > now) {
        // Never the site identity, and no transient one either.
        who.banned = true;
        return who;
    }
    who.user_id = Some(row.user_id);
    who.name = row.name.filter(|n| !n.is_empty()).unwrap_or(who.name);
    who.avatar_url = row.image.filter(|i| !i.is_empty()).or(who.avatar_url);
    who
}

/// What an open socket is re-checked against.
#[derive(Clone, Debug)]
pub enum Watch {
    Session(String),
    DiscordLink { discord_id: String, user_id: String },
}

#[derive(Default)]
struct State {
    sessions: Cache<SessionRow>,
    accepted: Cache<DiscordIdentity>,
    denied: Cache<()>,
    limiter: Limiter,
    closed_until: u64,
    denied_count: (u32, u64),
}

pub struct Auth {
    db: Option<Arc<Db>>,
    app_id: String,
    http: reqwest::Client,
    api: String,
    state: Mutex<State>,
    /// One call at a time for one token.
    flights: tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The plane whose refusal count the web tier shares.
    redis: Option<redis::aio::MultiplexedConnection>,
}

impl Auth {
    pub fn new(db: Option<Arc<Db>>, app_id: String, redis: Option<redis::aio::MultiplexedConnection>) -> Self {
        let http = reqwest::Client::builder().timeout(DISCORD_TIMEOUT).build().unwrap_or_default();
        Self {
            db,
            app_id,
            http,
            api: "https://discord.com/api/v10".into(),
            state: Mutex::default(),
            flights: Default::default(),
            redis,
        }
    }

    /// Another Discord than the real one (tests).
    pub fn with_api(mut self, api: String) -> Self {
        self.api = api;
        self
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Who the handshake's `auth` is; `ip` is what a Discord verification is counted against.
    pub async fn identify(&self, auth: &Value, ip: &str) -> Result<(Identity, Watch), Refused> {
        let text = |key: &str| auth.get(key).and_then(Value::as_str).filter(|v| !v.is_empty());
        if let Some(token) = text("discordToken") {
            let who = self.discord(token, ip).await?;
            // With no linked account the Discord identity itself; no row of `user` stands behind it.
            let user_id = who.user_id.clone().unwrap_or_else(|| format!("discord:{}", who.discord_id));
            let watch = Watch::DiscordLink {
                discord_id: who.discord_id.clone(),
                user_id: who.user_id.clone().unwrap_or_default(),
            };
            let instance = text("instanceId")
                .filter(|i| i.len() <= 128 && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
            let identity = Identity {
                user_id,
                user_name: who.name,
                avatar_url: who.avatar_url,
                discord_id: Some(who.discord_id),
                instance_id: instance.map(str::to_owned),
            };
            return Ok((identity, watch));
        }
        let Some(token) = text("token") else { return Err(Refused::Required) };
        let now = log::now_ms();
        let cached = self.state().sessions.get(token, now);
        let row = match cached {
            Some(row) => row,
            None => {
                let db = self.db.as_ref().ok_or(Refused::Failed)?;
                let found = db.session(token).await.map_err(|e| {
                    log::error("auth_validation_error", json!({ "error": e.to_string() }));
                    Refused::Failed
                })?;
                let row = found.ok_or(Refused::Failed)?;
                match judge(&row, now) {
                    Session::Expired => return Err(Refused::Expired),
                    // Not cached: a lifted ban takes effect on the next connect.
                    Session::Banned => return Err(Refused::Failed),
                    Session::Ok => self.state().sessions.set(token, row.clone(), row.expires_at, now),
                }
                row
            }
        };
        let identity = Identity {
            user_id: row.user_id,
            user_name: row.name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Player".into()),
            avatar_url: row.image.filter(|i| !i.is_empty()),
            discord_id: None,
            instance_id: None,
        };
        Ok((identity, Watch::Session(token.to_owned())))
    }

    async fn discord(&self, token: &str, ip: &str) -> Result<DiscordIdentity, Refused> {
        if !plausible_token(token) {
            return Err(Refused::Failed);
        }
        // Never the bearer itself as a key.
        let key: String = Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        let flight = self.flights.lock().await.entry(key.clone()).or_default().clone();
        let result = {
            let _turn = flight.lock().await;
            self.discord_one(token, &key, ip).await
        };
        let mut flights = self.flights.lock().await;
        if Arc::strong_count(&flight) <= 2 {
            flights.remove(&key);
        }
        result
    }

    async fn discord_one(&self, token: &str, key: &str, ip: &str) -> Result<DiscordIdentity, Refused> {
        let now = log::now_ms();
        {
            let mut state = self.state();
            if let Some(who) = state.accepted.get(key, now) {
                return Ok(who);
            }
            if state.denied.get(key, now).is_some() {
                return Err(Refused::Failed);
            }
            // The site's budget of refused calls is spent: none until the window ends.
            if now < state.closed_until {
                return Err(Refused::Unavailable);
            }
            let address = rate_limit_address(ip);
            if !state.limiter.check(&address, "discord:verify", 30, 60_000, now) {
                log::warn("discord_verify_rate_limited", json!({ "ip": address }));
                return Err(Refused::Unavailable);
            }
        }
        let transient = |why: String| {
            log::error("auth_validation_error", json!({ "error": format!("discord_verify_failed: {why}") }));
            Refused::Unavailable
        };
        let response = self
            .http
            .get(format!("{}/oauth2/@me", self.api))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| transient(e.to_string()))?;
        let status = response.status().as_u16();
        // Rate limited or Discord down: not remembered as a bad token.
        if status == 429 || status >= 500 {
            return Err(transient(status.to_string()));
        }
        let who = if response.status().is_success() && !self.app_id.is_empty() {
            let body: Value = response.json().await.map_err(|e| transient(e.to_string()))?;
            read_me(&body, &self.app_id, now)
        } else {
            None
        };
        let Some(who) = who else {
            self.state().denied.set(key, (), u64::MAX, now);
            self.record_denied(now).await;
            return Err(Refused::Failed);
        };
        let db = self.db.as_ref().ok_or_else(|| transient("DATABASE_URL is not configured".into()))?;
        let row = db.linked(&who.discord_id).await.map_err(|e| transient(e.to_string()))?;
        let who = link(who, row, now);
        if who.banned {
            return Err(Refused::Failed);
        }
        self.state().accepted.set(key, who.clone(), who.expires_at, now);
        Ok(who)
    }

    /// `recordDiscordVerifyDenied`: the web tier's counter, so that together they stay under Discord's own limit.
    async fn record_denied(&self, now: u64) {
        let mut reset = None;
        if let Some(redis) = &self.redis {
            let mut conn = redis.clone();
            let script = "local n = redis.call('INCR', KEYS[1]) \
                          if n == 1 then redis.call('PEXPIRE', KEYS[1], ARGV[1]) end \
                          return { n, redis.call('PTTL', KEYS[1]) }";
            let counted: Result<(u32, i64), _> = redis::cmd("EVAL")
                .arg(script)
                .arg(1)
                .arg("rl:discord-activity-verify-denied:all")
                .arg(DENIED_WINDOW_MS)
                .query_async(&mut conn)
                .await;
            if let Ok((count, ttl)) = counted {
                let left = if ttl > 0 { ttl as u64 } else { DENIED_WINDOW_MS };
                reset = Some((count, now + left));
            }
        }
        let mut state = self.state();
        let (count, until) = reset.unwrap_or_else(|| {
            if now >= state.denied_count.1 {
                state.denied_count = (0, now + DENIED_WINDOW_MS);
            }
            state.denied_count.0 += 1;
            state.denied_count
        });
        if count > DENIED_PER_WINDOW {
            state.closed_until = state.closed_until.max(until);
            log::warn("discord_verify_budget_spent", Value::Null);
        }
    }

    /// Whether an open socket's credential has been taken back. A read that fails says nothing.
    pub async fn revoked(&self, watch: &Watch) -> Option<&'static str> {
        let db = self.db.as_ref()?;
        let now = log::now_ms();
        match watch {
            Watch::Session(token) => {
                if let Some(row) = self.state().sessions.get(token, now) {
                    return (judge(&row, now) != Session::Ok).then_some("expired");
                }
                match db.session(token).await.ok()? {
                    None => Some("not_found"),
                    Some(row) => match judge(&row, now) {
                        Session::Ok => {
                            self.state().sessions.set(token, row.clone(), row.expires_at, now);
                            None
                        }
                        Session::Expired => Some("expired"),
                        Session::Banned => Some("banned"),
                    },
                }
            }
            Watch::DiscordLink { discord_id, user_id } => {
                if user_id.is_empty() {
                    return None;
                }
                let row = db.linked(discord_id).await.ok()?;
                match row {
                    Some(row) if row.user_id == *user_id => {
                        row.banned_until.is_some_and(|b| b > now).then_some("banned")
                    }
                    _ => Some("unlinked"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me(app: &str, expires: &str) -> Value {
        json!({ "application": { "id": app }, "expires": expires,
            "user": { "id": "175928847299117063", "username": "u", "global_name": "Name", "avatar": null,
                "discriminator": "0" } })
    }

    #[test]
    fn a_discord_token_is_held_to_our_application_and_its_end() {
        let now = 1_700_000_000_000;
        let fine = read_me(&me("app", "2030-01-01T00:00:00.000000+00:00"), "app", now).map(|w| w.name);
        assert_eq!(fine.as_deref(), Some("Name"));
        assert!(read_me(&me("other", "2030-01-01T00:00:00+00:00"), "app", now).is_none());
        assert!(read_me(&me("app", "2001-01-01T00:00:00+00:00"), "app", now).is_none());
        assert!(read_me(&me("app", "2030-01-01T00:00:00+00:00"), "", now).is_none());
        assert_eq!(parse_iso("2023-11-14T22:13:20.000Z"), Some(1_700_000_000_000));
        assert_eq!(parse_iso("2023-11-15T00:13:20+02:00"), Some(1_700_000_000_000));
    }

    #[test]
    fn a_linked_account_is_the_member_and_a_banned_one_nobody() {
        let now = 10;
        let who = read_me(&me("app", "2030-01-01T00:00:00Z"), "app", now).unwrap_or_else(|| unreachable!());
        let row =
            |banned| LinkedRow { user_id: "u1".into(), name: Some("Site".into()), image: None, banned_until: banned };
        let linked = link(who.clone(), Some(row(None)), now);
        assert_eq!((linked.user_id.as_deref(), linked.name.as_str(), linked.banned), (Some("u1"), "Site", false));
        let banned = link(who.clone(), Some(row(Some(11))), now);
        assert_eq!((banned.user_id, banned.banned), (None, true));
        assert_eq!(link(who, None, now).user_id, None);
    }

    #[test]
    fn sessions_end_and_bans_bite() {
        let row = |expires, banned| SessionRow {
            user_id: "u".into(),
            name: None,
            image: None,
            expires_at: expires,
            banned_until: banned,
        };
        assert_eq!(judge(&row(10, None), 10), Session::Expired);
        assert_eq!(judge(&row(11, Some(12)), 10), Session::Banned);
        assert_eq!(judge(&row(11, Some(9)), 10), Session::Ok);
    }

    #[test]
    fn shapes_and_addresses() {
        assert!(plausible_token("abcDEF.123-_~+/=="));
        for bad in ["", "=", "a b", "a=b", &"a".repeat(129)] {
            assert!(!plausible_token(bad), "{bad}");
        }
        assert_eq!(rate_limit_address("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::/64");
        assert_eq!(rate_limit_address("::ffff:1.2.3.4"), "1.2.3.4");
        let header = |name: &str| (name == "x-forwarded-for").then(|| "9.9.9.9, 1.1.1.1".to_owned());
        assert_eq!(handshake_ip(header, None), "1.1.1.1");
        assert_eq!(outdated(&json!({}), false), None);
        assert_eq!(outdated(&json!({}), true), Some(String::new()));
        assert_eq!(outdated(&json!({ "protocol": "old" }), false), Some("old".into()));
    }

    #[tokio::test]
    async fn with_no_credential_or_database_nobody_gets_in() {
        let auth = Auth::new(None, String::new(), None);
        assert_eq!(auth.identify(&json!({}), "x").await.err(), Some(Refused::Required));
        assert_eq!(auth.identify(&json!({ "token": "t" }), "x").await.err(), Some(Refused::Failed));
        assert_eq!(auth.identify(&json!({ "discordToken": "a b" }), "x").await.err(), Some(Refused::Failed));
    }
}
