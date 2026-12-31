//! Discord Activity identity (`server/shared/{discord-activity-auth,discord-instance}.ts`): a token is verified
//! against Discord for our application, and a guest of an Activity is checked against the instance they name.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use site_api::js::At;
use site_api::limit::{Limit, Limiter};
use site_api::redis::Redis;
use tokio::sync::OnceCell;

use crate::log;
use crate::store::Store;

const API: &str = "https://discord.com/api/v10";

/// Discord's API, or the stand-in a test names in `DISCORD_API_BASE_TEST`. Never that in production: it is sent the
/// bot's token and believed about who people are.
fn api_base(test: Option<String>, node_env: Option<&str>) -> String {
    test.filter(|url| !url.is_empty() && node_env != Some("production")).unwrap_or_else(|| API.to_owned())
}
const CACHE_MS: i64 = 60_000;
const MEMBERS_MS: i64 = 30_000;
const REFRESH_MS: i64 = 5_000;
const CACHE_MOST: usize = 10_000;
const PER_ADDRESS: Limit = Limit::new("discord:verify", 30.0, 60_000).exact();
/// `recordDiscordVerifyDenied`: counted under the name every process of the site counts it under.
const DENIED: Limit = Limit::new("discord-activity-verify-denied", 300.0, 60_000).exact();
const LOOKUPS: Limit = Limit::new("instance:lookup", 20.0, 60_000).exact();

#[derive(Clone)]
pub struct Identity {
    pub discord_id: String,
    /// The linked site account.
    pub user_id: Option<String>,
    banned: bool,
    pub name: String,
    pub avatar: String,
    expires_at: i64,
}

#[derive(PartialEq)]
pub enum Check {
    Allowed,
    Refused,
}

/// A map whose entries lapse.
struct Kept<V>(Mutex<HashMap<String, (V, i64)>>);

impl<V: Clone> Kept<V> {
    fn new() -> Self {
        Kept(Mutex::default())
    }

    fn get(&self, key: &str) -> Option<V> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(key).filter(|(_, until)| *until > At::now().0).map(|(value, _)| value.clone())
    }

    fn set(&self, key: &str, value: V, until: i64) {
        let now = At::now().0;
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if map.len() >= CACHE_MOST {
            map.retain(|_, (_, until)| *until > now);
            if map.len() >= CACHE_MOST {
                map.clear();
            }
        }
        map.insert(key.to_owned(), (value, until));
    }
}

/// Callers asking for one key while it is being asked share the answer.
struct Flights<V>(Mutex<HashMap<String, Arc<OnceCell<V>>>>);

impl<V: Clone> Flights<V> {
    async fn run(&self, key: &str, work: impl Future<Output = V>) -> V {
        let cell = self.0.lock().unwrap_or_else(PoisonError::into_inner).entry(key.to_owned()).or_default().clone();
        let value = cell.get_or_init(|| work).await.clone();
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if map.get(key).is_some_and(|held| Arc::ptr_eq(held, &cell)) {
            map.remove(key);
        }
        value
    }
}

#[derive(Clone)]
enum Lookup {
    Users(Vec<String>),
    Unknown,
    Transient,
}

pub struct Discord {
    api: String,
    app_id: String,
    bot_token: String,
    http: reqwest::Client,
    store: Store,
    accepted: Kept<Identity>,
    denied: Kept<()>,
    limit_logged: Kept<()>,
    limiter: Limiter,
    shared: Limiter,
    closed_until: Mutex<i64>,
    verifying: Flights<Result<Option<Identity>, String>>,
    /// An instance's members and when they were asked for.
    members: Kept<(Vec<String>, i64)>,
    unknown: Kept<()>,
    looking: Flights<Lookup>,
}

/// `plausibleDiscordToken`.
fn plausible(token: &str) -> bool {
    let body = token.trim_end_matches('=');
    !body.is_empty() && token.len() <= 128 && body.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~+/-".contains(&b))
}

fn avatar_url(id: &str, avatar: Option<&str>, discriminator: &str) -> Option<String> {
    if let Some(avatar) = avatar.filter(|a| !a.is_empty()) {
        return Some(format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=128"));
    }
    let index = if discriminator == "0" || discriminator.is_empty() {
        (id.parse::<u64>().ok()? >> 22) % 6
    } else {
        discriminator.parse::<u64>().ok()? % 5
    };
    Some(format!("https://cdn.discordapp.com/embed/avatars/{index}.png"))
}

impl Discord {
    pub fn new(app_id: &str, bot_token: &str, redis_url: Option<&str>, store: Store) -> Discord {
        let redis = redis_url.and_then(|url| Redis::open(url, None).ok()).map(Arc::new);
        if let Some(redis) = &redis {
            redis.start();
        }
        if app_id.is_empty() || bot_token.is_empty() {
            log::warn(
                "vibe_room_instance_check_disabled",
                json!({ "message": "DISCORD_ACTIVITY_CLIENT_ID or DISCORD_ACTIVITY_BOT_TOKEN is not set: Discord sockets may join any vibe room instance" }),
            );
        }
        Discord {
            api: api_base(std::env::var("DISCORD_API_BASE_TEST").ok(), std::env::var("NODE_ENV").ok().as_deref()),
            app_id: app_id.to_owned(),
            bot_token: bot_token.to_owned(),
            http: reqwest::Client::builder().timeout(Duration::from_secs(5)).build().unwrap_or_default(),
            store,
            accepted: Kept::new(),
            denied: Kept::new(),
            limit_logged: Kept::new(),
            limiter: Limiter::new(None, None),
            shared: Limiter::new(redis, None),
            closed_until: Mutex::new(0),
            verifying: Flights(Mutex::default()),
            members: Kept::new(),
            unknown: Kept::new(),
            looking: Flights(Mutex::default()),
        }
    }

    /// Who the token is, or nobody: refused, over a budget, banned, or Discord could not say.
    pub async fn sign_in(&self, address: &str, token: &str) -> Option<Identity> {
        if !plausible(token) {
            return None;
        }
        let key: String = Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if let Some(identity) = self.accepted.get(&key) {
            return Some(identity);
        }
        if self.denied.get(&key).is_some()
            || At::now().0 < *self.closed_until.lock().unwrap_or_else(PoisonError::into_inner)
        {
            return None;
        }
        let ip = site_api::client_ip::limited(address);
        if self.limiter.check(&PER_ADDRESS, &ip).await.is_some() {
            if self.limit_logged.get(&ip).is_none() {
                self.limit_logged.set(&ip, (), At::now().0 + CACHE_MS);
                log::warn("discord_verify_rate_limited", json!({ "ip": ip }));
            }
            return None;
        }
        let identity = match self.verifying.run(&key, self.verify(token)).await {
            Ok(identity) => identity,
            Err(error) => {
                log::warn("soft_auth_error", json!({ "error": error }));
                return None;
            }
        };
        let Some(identity) = identity else {
            self.denied.set(&key, (), At::now().0 + CACHE_MS);
            if self.shared.check(&DENIED, "all").await.is_some() {
                *self.closed_until.lock().unwrap_or_else(PoisonError::into_inner) = At::now().0 + CACHE_MS;
            }
            return None;
        };
        if identity.banned {
            return None;
        }
        self.accepted.set(&key, identity.clone(), identity.expires_at.min(At::now().0 + CACHE_MS));
        Some(identity)
    }

    /// `verifyDiscordActivityToken`: none for a refused token, an error for what says nothing about it.
    async fn verify(&self, token: &str) -> Result<Option<Identity>, String> {
        if self.app_id.is_empty() {
            return Ok(None);
        }
        let answer = self.http.get(format!("{}/oauth2/@me", self.api)).bearer_auth(token).send().await;
        let answer = answer.map_err(|e| e.without_url().to_string())?;
        let status = answer.status();
        if status.as_u16() == 429 || status.is_server_error() {
            return Err(format!("discord_verify_{}", status.as_u16()));
        }
        if !status.is_success() {
            return Ok(None);
        }
        let info: Value = answer.json().await.map_err(|e| e.without_url().to_string())?;
        if info["application"]["id"].as_str() != Some(&self.app_id) {
            return Ok(None);
        }
        let Some(expires_at) = info["expires"].as_str().and_then(At::parse).map(|at| at.0) else { return Ok(None) };
        let user = &info["user"];
        let Some(id) = user["id"].as_str().filter(|id| !id.is_empty()) else { return Ok(None) };
        if expires_at <= At::now().0 {
            return Ok(None);
        }
        let text = |key: &str| user[key].as_str().filter(|t| !t.is_empty());
        let name = text("global_name").or_else(|| text("username")).unwrap_or("Guest").to_owned();
        let discriminator = user["discriminator"].as_str().unwrap_or("0");
        let avatar = avatar_url(id, text("avatar"), discriminator).ok_or("discord_user_id")?;
        let mut identity =
            Identity { discord_id: id.to_owned(), user_id: None, banned: false, name, avatar, expires_at };
        if let Some(account) = self.store.discord_account(id).await.map_err(|e| format!("{e:?}"))? {
            if account.banned_until.is_some_and(|until| until.0 > At::now().0) {
                identity.banned = true;
            } else {
                identity.user_id = Some(account.user_id);
                if let Some(name) = account.name.filter(|n| !n.is_empty()) {
                    identity.name = name;
                }
                if let Some(image) = account.image.filter(|i| !i.is_empty()) {
                    identity.avatar = image;
                }
            }
        }
        Ok(Some(identity))
    }

    /// `checkDiscordLink`: false once the account is no longer that Discord user's, or is banned.
    pub async fn still_linked(&self, discord_id: &str, user_id: &str) -> bool {
        match self.store.discord_account(discord_id).await {
            Ok(Some(row)) => row.user_id == user_id && row.banned_until.is_none_or(|until| until.0 <= At::now().0),
            Ok(None) => false,
            Err(error) => {
                log::warn("discord_link_check_failed", json!({ "error": format!("{error:?}") }));
                true
            }
        }
    }

    /// Whether this Discord user may join the Activity instance. Discord not answering lets them.
    pub async fn instance(&self, discord_id: &str, instance: &str) -> Check {
        if self.app_id.is_empty() || self.bot_token.is_empty() {
            return Check::Allowed;
        }
        if self.unknown.get(instance).is_some() {
            return Check::Refused;
        }
        if let Some((users, at)) = self.members.get(instance) {
            if users.iter().any(|u| u == discord_id) {
                return Check::Allowed;
            }
            if At::now().0 - at < REFRESH_MS {
                return Check::Refused;
            }
        }
        if self.limiter.check(&LOOKUPS, discord_id).await.is_some() {
            return Check::Refused;
        }
        match self.looking.run(instance, self.lookup(instance)).await {
            Lookup::Transient => Check::Allowed,
            Lookup::Unknown => {
                self.unknown.set(instance, (), At::now().0 + CACHE_MS);
                Check::Refused
            }
            Lookup::Users(users) => {
                let among = users.iter().any(|u| u == discord_id);
                self.members.set(instance, (users, At::now().0), At::now().0 + MEMBERS_MS);
                if among { Check::Allowed } else { Check::Refused }
            }
        }
    }

    /// The instance's id is held to `INSTANCE_ID` by the caller, so it needs no encoding.
    async fn lookup(&self, instance: &str) -> Lookup {
        let url = format!("{}/applications/{}/activity-instances/{instance}", self.api, self.app_id);
        let request = self.http.get(url).header("authorization", format!("Bot {}", self.bot_token));
        let Ok(answer) = request.send().await else { return Lookup::Transient };
        let status = answer.status().as_u16();
        match status {
            404 => Lookup::Unknown,
            401 | 403 => {
                log::warn("vibe_room_instance_lookup_rejected", json!({ "status": status }));
                Lookup::Transient
            }
            429 | 500.. => Lookup::Transient,
            200..300 => match answer.json::<Value>().await {
                Ok(body) => body["users"].as_array().map_or(Lookup::Transient, |users| {
                    Lookup::Users(users.iter().filter_map(|u| u.as_str().map(str::to_owned)).collect())
                }),
                Err(_) => Lookup::Transient,
            },
            _ => Lookup::Unknown,
        }
    }
}

/// `handshakeIp`, without the peer: behind the Node hub that is the Node hub.
pub fn address(header: impl Fn(&str) -> Option<String>) -> String {
    let cf = header("cf-connecting-ip").map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    cf.or_else(|| header("x-forwarded-for")?.split(',').map(str::trim).rfind(|p| !p.is_empty()).map(str::to_owned))
        .unwrap_or_else(|| "unknown".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_is_never_asked_in_production() {
        let test = || Some("http://127.0.0.1:1".to_owned());
        assert_eq!(api_base(test(), None), "http://127.0.0.1:1");
        assert_eq!(api_base(test(), Some("production")), API);
        assert_eq!(api_base(Some(String::new()), None), API);
        assert_eq!(api_base(None, None), API);
    }

    #[test]
    fn only_what_could_be_a_token_is_asked_about() {
        assert!(plausible("abc.DEF-1_~+/=="));
        for no in ["", "=", "a b", "a=b", &"a".repeat(129)] {
            assert!(!plausible(no), "{no}");
        }
    }

    #[test]
    fn discords_times_and_pictures_are_read() {
        assert!(At::parse("2021-01-23T02:19:45.373000+00:00").is_some());
        assert_eq!(
            avatar_url("80351110224678912", None, "0").unwrap(),
            "https://cdn.discordapp.com/embed/avatars/5.png"
        );
        assert_eq!(address(|n| (n == "x-forwarded-for").then(|| "1.1.1.1, 2.2.2.2".into())), "2.2.2.2");
    }
}
