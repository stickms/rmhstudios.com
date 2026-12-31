//! Redis, which the site can do without (`lib/redis.server.ts`): a command on a lost connection fails at once and the
//! caller goes on as if it had none, while the connection is made again in the background.
//!
//! `REDIS_URL` holds what may be forgotten. `REDIS_STATE_URL`, where there is one, holds what may not: the counters of
//! the rate limits.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use redis::aio::MultiplexedConnection;
use redis::{AsyncConnectionConfig, Client, Cmd, FromRedisValue, Script};
use tokio::sync::Notify;

const CONNECT: Duration = Duration::from_secs(2);
/// A command that takes longer has failed. Redis answers in a fraction of a millisecond.
const ANSWER: Duration = Duration::from_secs(2);

/// One connection that is always being made again.
pub struct Link {
    client: Client,
    now: Mutex<Option<MultiplexedConnection>>,
    lost: Notify,
}

impl Link {
    /// The error never holds the address, which may hold a password.
    fn new(url: &str) -> Result<Arc<Link>, String> {
        if url.starts_with("rediss:") {
            return Err("asks for TLS, and Rust has none".to_owned());
        }
        let client = Client::open(url).map_err(|_| "is not an address")?;
        Ok(Arc::new(Link { client, now: Mutex::new(None), lost: Notify::new() }))
    }

    async fn keep(self: Arc<Self>) {
        let config =
            AsyncConnectionConfig::new().set_connection_timeout(Some(CONNECT)).set_response_timeout(Some(ANSWER));
        let mut tries = 0u32;
        loop {
            match self.client.get_multiplexed_async_connection_with_config(&config).await {
                Ok(connection) => {
                    if tries > 0 {
                        eprintln!("[api] redis is back");
                    }
                    tries = 0;
                    *self.now.lock().unwrap_or_else(PoisonError::into_inner) = Some(connection);
                    self.lost.notified().await;
                }
                Err(error) => {
                    tries += 1;
                    if tries == 1 {
                        eprintln!("[api] redis: {}", error.category());
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(u64::from(tries.max(1) * 200).min(2000))).await;
        }
    }

    fn connection(&self) -> Option<MultiplexedConnection> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// None when there is no connection or the command failed.
    async fn ask<T: FromRedisValue>(&self, command: &Cmd) -> Option<T> {
        let mut connection = self.connection()?;
        self.checked(command.query_async(&mut connection).await)
    }

    fn checked<T>(&self, answer: redis::RedisResult<T>) -> Option<T> {
        answer
            .map_err(|error| {
                if error.is_unrecoverable_error() || error.is_connection_dropped() || error.is_timeout() {
                    *self.now.lock().unwrap_or_else(PoisonError::into_inner) = None;
                    self.lost.notify_one();
                }
                eprintln!("[api] redis: {}", error.category());
            })
            .ok()
    }
}

pub struct Redis {
    cache: Arc<Link>,
    state: Arc<Link>,
    limit: Script,
}

/// `RATE_LIMIT_LUA` in `lib/redis.server.ts`, to the letter: both servers count in the same key.
const LIMIT: &str = "
local count = redis.call('INCR', KEYS[1])
if count == 1 then
  redis.call('PEXPIRE', KEYS[1], tonumber(ARGV[1]))
end
return {count, redis.call('PTTL', KEYS[1])}
";

/// `INCRBY_TTL_LUA` in `lib/redis.server.ts`.
const ADD: &str = "
local n = redis.call('INCRBY', KEYS[1], ARGV[1])
if n == tonumber(ARGV[1]) and tonumber(ARGV[2]) > 0 then
  redis.call('PEXPIRE', KEYS[1], tonumber(ARGV[2]))
end
return n
";

impl Redis {
    pub fn open(url: &str, state: Option<&str>) -> Result<Redis, String> {
        let cache = Link::new(url)?;
        let state = match state {
            Some(state) if state != url => Link::new(state)?,
            _ => cache.clone(),
        };
        Ok(Redis { cache, state, limit: Script::new(LIMIT) })
    }

    pub fn start(&self) {
        tokio::spawn(self.cache.clone().keep());
        if !Arc::ptr_eq(&self.cache, &self.state) {
            tokio::spawn(self.state.clone().keep());
        }
    }

    pub async fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.cache.ask::<Option<Vec<u8>>>(redis::cmd("GET").arg(key)).await?
    }

    /// One place for each key.
    pub async fn get_many(&self, keys: &[&str]) -> Vec<Option<Vec<u8>>> {
        if keys.is_empty() {
            return Vec::new();
        }
        let found = self.cache.ask::<Vec<Option<Vec<u8>>>>(redis::cmd("MGET").arg(keys)).await;
        found.filter(|found| found.len() == keys.len()).unwrap_or_else(|| vec![None; keys.len()])
    }

    /// `redisStateMGet`: one place for each key of the side that is not forgotten. None when Redis does not say.
    pub async fn state_get_many(&self, keys: &[&str]) -> Option<Vec<Option<Vec<u8>>>> {
        let found: Vec<Option<Vec<u8>>> = self.state.ask(redis::cmd("MGET").arg(keys)).await?;
        Some(found).filter(|found| found.len() == keys.len())
    }

    pub async fn set(&self, key: &str, value: &[u8], ttl: Duration) {
        let ms = ttl.as_millis() as u64;
        self.cache.ask::<()>(redis::cmd("SET").arg(key).arg(value).arg("PX").arg(ms)).await;
    }

    pub async fn delete(&self, key: &str) {
        self.cache.ask::<i64>(redis::cmd("DEL").arg(key)).await;
    }

    /// `redisIncrBy`, on the side that is not forgotten: what is new lives for `ttl`.
    pub async fn add(&self, key: &str, by: i64, ttl: Duration) -> Option<i64> {
        let mut connection = self.state.connection()?;
        let script = Script::new(ADD);
        let mut call = script.key(key);
        call.arg(by).arg(ttl.as_millis() as u64);
        self.state.checked(call.invoke_async(&mut connection).await)
    }

    pub async fn publish(&self, channel: &str, message: &[u8]) {
        self.cache.ask::<i64>(redis::cmd("PUBLISH").arg(channel).arg(message)).await;
    }

    /// `redisIncrBy`: adds on the side that is not forgotten, and sets the time on the first touch. None when Redis does
    /// not say.
    pub async fn incr_by(&self, key: &str, by: i64, ttl: Duration) -> Option<i64> {
        const INCR: &str = "
local n = redis.call('INCRBY', KEYS[1], ARGV[1])
if n == tonumber(ARGV[1]) and tonumber(ARGV[2]) > 0 then
  redis.call('PEXPIRE', KEYS[1], tonumber(ARGV[2]))
end
return n
";
        self.state.ask(redis::cmd("EVAL").arg(INCR).arg(1).arg(key).arg(by).arg(ttl.as_millis() as u64)).await
    }

    /// Whether Redis took the message.
    pub async fn sent(&self, channel: &str, message: &[u8]) -> bool {
        self.cache.ask::<i64>(redis::cmd("PUBLISH").arg(channel).arg(message)).await.is_some()
    }

    /// A connection of its own, to listen on.
    pub async fn pubsub(&self) -> Option<redis::aio::PubSub> {
        self.cache.client.get_async_pubsub().await.ok()
    }

    /// Which of `members` are in the set at `key`, on the side that is not forgotten.
    pub async fn are_members(&self, key: &str, members: &[&str]) -> Option<Vec<bool>> {
        if members.is_empty() {
            return Some(Vec::new());
        }
        self.state.ask(redis::cmd("SMISMEMBER").arg(key).arg(members)).await
    }

    /// `redisPresenceCount`: how many are in any of the sets at `keys`.
    pub async fn union_count(&self, keys: &[&str]) -> Option<usize> {
        let members = self.state.ask::<Vec<Vec<u8>>>(redis::cmd("SUNION").arg(keys)).await;
        members.map(|members| members.len())
    }

    /// `filterOnlineUsers([member])`: whether a member was here in these two minutes. None when Redis does not say.
    pub async fn is_online(&self, member: &str) -> Option<bool> {
        let minute = crate::js::At::now().0.div_euclid(60_000);
        for minute in [minute, minute - 1] {
            if self.are_members(&format!("presence:min:{minute}"), &[member]).await?.contains(&true) {
                return Some(true);
            }
        }
        Some(false)
    }

    /// Counts one more under `key`: how many there are now, and how long until they are forgotten.
    pub async fn count(&self, key: &str, window: Duration) -> Option<(i64, i64)> {
        let mut connection = self.state.connection()?;
        let mut call = self.limit.key(key);
        call.arg(window.as_millis() as u64);
        self.state.checked(call.invoke_async(&mut connection).await)
    }

    /// `redisGetDel`.
    pub async fn get_del(&self, key: &str) {
        self.state.ask::<Option<Vec<u8>>>(redis::cmd("GETDEL").arg(key)).await;
    }

    /// Hands every message on `channel` to `hear`, and calls `begun` each time it starts to listen: what was said while
    /// nobody listened is lost.
    pub async fn listen(&self, channel: &str, begun: impl Fn(), hear: impl Fn(&[u8])) {
        use futures_util::StreamExt;
        let mut wait = Duration::from_millis(200);
        loop {
            let heard = async {
                let mut link = tokio::time::timeout(CONNECT, self.cache.client.get_async_pubsub()).await.ok()?.ok()?;
                link.subscribe(channel).await.ok()?;
                begun();
                let mut messages = link.into_on_message();
                while let Some(message) = messages.next().await {
                    hear(message.get_payload_bytes());
                }
                Some(())
            };
            wait = if heard.await.is_some() { Duration::from_millis(200) } else { (wait * 2).min(CONNECT) };
            tokio::time::sleep(wait).await;
        }
    }
}
