//! Rate limits (`lib/rate-limit.server.ts`). Both servers count under the same key in Redis, so a client has one budget
//! however its requests are split between them. Without Redis each process counts for itself, as Node's do.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use http::{HeaderName, header};

use crate::js::At;
use crate::redis::Redis;
use crate::reply::Reply;

/// How many requests, in how long, counted under which name.
#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub most: f64,
    pub window: Duration,
    pub name: &'static str,
    /// Counted for a member and not for their address, when there is a member.
    pub by_member: bool,
    pub message: &'static str,
    /// `most` is the number itself, whatever `RATE_LIMIT_MULTIPLIER` says.
    pub exact: bool,
}

impl Limit {
    const fn a_minute(name: &'static str, most: f64) -> Limit {
        Limit::new(name, most, 60_000)
    }

    /// A budget of its own (`{ limit, windowMs, prefix }`).
    pub const fn new(name: &'static str, most: f64, window_ms: u64) -> Limit {
        let window = Duration::from_millis(window_ms);
        Limit { most, window, name, by_member: false, message: "Too many requests", exact: false }
    }

    /// `scope: 'user'`.
    pub const fn by_member(self) -> Limit {
        Limit { by_member: true, ..self }
    }

    /// `applyMultiplier: false`: for what somebody could guess or run up a bill with. **Never leave it out** where Node
    /// has it: the limit would be four times as wide.
    pub const fn exact(self) -> Limit {
        Limit { exact: true, ..self }
    }

    pub const fn saying(self, message: &'static str) -> Limit {
        Limit { message, ..self }
    }
}

/// `RATE_LIMIT_POLICIES`.
pub const READ: Limit = Limit::a_minute("read", 120.0);
pub const WRITE: Limit = Limit::a_minute("write", 30.0);
pub const AI: Limit = Limit::a_minute("ai", 20.0);
pub const UPLOAD: Limit = Limit::a_minute("upload", 10.0);
pub const AUTH: Limit = Limit::a_minute("auth", 10.0);

/// The 429, with when to come back.
fn refusal(limit: &Limit, most: i64, left: i64) -> Reply {
    let up = |ms: i64| (ms as f64 / 1000.0).ceil().to_string();
    Reply::error(429, limit.message)
        .header(header::RETRY_AFTER, &up(left))
        .header(HeaderName::from_static("x-ratelimit-limit"), &most.to_string())
        .header(HeaderName::from_static("x-ratelimit-remaining"), "0")
        .header(HeaderName::from_static("x-ratelimit-reset"), &up(At::now().0 + left))
}

/// What `spend` found. `reset` is in seconds since 1970, as `X-RateLimit-Reset` says it.
#[derive(Clone, Copy, Debug)]
pub struct Spent {
    pub allowed: bool,
    pub retry_after: i64,
    pub limit: i64,
    pub remaining: i64,
    pub reset: i64,
}

const MOST_KEPT: usize = 10_000;

pub struct Limiter {
    redis: Option<Arc<Redis>>,
    /// Every limit times this (`RATE_LIMIT_MULTIPLIER`).
    generosity: f64,
    own: Mutex<HashMap<String, (i64, i64)>>,
}

impl Limiter {
    pub fn new(redis: Option<Arc<Redis>>, multiplier: Option<&str>) -> Limiter {
        let asked = multiplier.map_or(f64::NAN, crate::js::number);
        let generosity = if asked.is_finite() && asked > 0.0 { asked.clamp(1.0, 20.0) } else { 4.0 };
        Limiter { redis, generosity, own: Mutex::default() }
    }

    /// Counts one request of `who`. The refusal, if it is one too many.
    pub async fn check(&self, limit: &Limit, who: &str) -> Option<Reply> {
        let generosity = if limit.exact { 1.0 } else { self.generosity };
        let most = (limit.most * generosity).ceil() as i64;
        let window = limit.window.as_millis() as i64;
        let key = format!("{}:{who}", limit.name);
        let (count, left) = self.count(&key, limit.window).await;
        if count <= most {
            return None;
        }
        let left = if left > 0 { left } else { window };
        Some(refusal(limit, most, left))
    }

    /// `rateLimit` alone (`withRateLimit` inside a handler): Node counts it in the process, so Rust does too and
    /// Redis holds nothing of it. The refusal, if it is one too many.
    pub fn check_here(&self, limit: &Limit, who: &str) -> Option<Reply> {
        let generosity = if limit.exact { 1.0 } else { self.generosity };
        let most = (limit.most * generosity).ceil() as i64;
        let (count, left) = self.own(&format!("here:{}:{who}", limit.name), limit.window);
        (count > most).then(|| refusal(limit, most, left))
    }

    /// `redisRateLimit`, or the process's own `rateLimit` without Redis: the developer API's limiter. Unlike `check`,
    /// what Redis counts is never multiplied; only the process's own count is, and only for `generous`.
    pub async fn spend(&self, key: &str, most: f64, window: Duration, generous: bool) -> Spent {
        let shared = match &self.redis {
            Some(redis) => redis.count(&format!("rl:{key}"), window).await,
            None => None,
        };
        let (most, (count, left)) = match shared {
            Some((count, left)) => {
                let left = if left > 0 { left } else { window.as_millis() as i64 };
                (most.ceil() as i64, (count, left))
            }
            None => {
                let generosity = if generous { self.generosity } else { 1.0 };
                ((most * generosity).ceil() as i64, self.own(key, window))
            }
        };
        let up = |ms: i64| (ms as f64 / 1000.0).ceil() as i64;
        let allowed = count <= most;
        Spent {
            allowed,
            retry_after: if allowed { 0 } else { up(left) },
            limit: most,
            remaining: (most - count).max(0),
            reset: up(At::now().0 + left),
        }
    }

    async fn count(&self, key: &str, window: Duration) -> (i64, i64) {
        if let Some(redis) = &self.redis
            && let Some(counted) = redis.count(&format!("rl:{key}"), window).await
        {
            return counted;
        }
        self.own(key, window)
    }

    fn own(&self, key: &str, window: Duration) -> (i64, i64) {
        let now = At::now().0;
        let mut own = self.own.lock().unwrap_or_else(PoisonError::into_inner);
        if !own.contains_key(key) && own.len() >= MOST_KEPT {
            own.retain(|_, (_, until)| *until >= now);
            if own.len() >= MOST_KEPT {
                // The ones that end soonest make room, a twentieth at a time.
                let mut ends: Vec<i64> = own.values().map(|(_, until)| *until).collect();
                let (_, last, _) = ends.select_nth_unstable(MOST_KEPT / 20);
                let last = *last;
                own.retain(|_, (_, until)| *until > last);
            }
        }
        let entry = own.entry(key.to_owned()).or_insert((0, 0));
        if entry.1 < now {
            *entry = (0, now + window.as_millis() as i64);
        }
        entry.0 += 1;
        (entry.0, entry.1 - now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_too_many_is_refused_and_told_when_to_come_back() {
        let limiter = Limiter::new(None, Some("1"));
        let limit = Limit::new("t", 2.0, 60_000).saying("Slow down");
        assert!(limiter.check(&limit, "a").await.is_none() && limiter.check(&limit, "a").await.is_none());
        let refused = limiter.check(&limit, "a").await.unwrap();
        assert_eq!((refused.status.as_u16(), &refused.body[..]), (429, &br#"{"error":"Slow down"}"#[..]));
        assert_eq!(
            (refused.headers["retry-after"].as_bytes(), refused.headers["x-ratelimit-limit"].as_bytes()),
            (&b"60"[..], &b"2"[..])
        );
        assert!(limiter.check(&limit, "b").await.is_none());
    }

    #[tokio::test]
    async fn an_exact_limit_is_not_multiplied() {
        let limiter = Limiter::new(None, None);
        for (name, exact, allowed) in [("wide", false, 12), ("exact", true, 3)] {
            let limit = Limit { exact, ..Limit::new(name, 3.0, 60_000) };
            assert!(Limit::new(name, 3.0, 60_000).exact().exact);
            for n in 0..allowed {
                assert!(limiter.check(&limit, "a").await.is_none(), "{name}: {n}");
            }
            assert!(limiter.check(&limit, "a").await.is_some(), "{name}");
        }
    }

    #[test]
    fn the_multiplier_is_read_as_node_reads_it() {
        let of = |asked| Limiter::new(None, asked).generosity;
        assert_eq!(
            [None, Some(""), Some("x"), Some("0"), Some("0.5"), Some("2"), Some("99")].map(of),
            [4.0, 4.0, 4.0, 4.0, 1.0, 2.0, 20.0]
        );
    }

    #[tokio::test]
    async fn the_counters_do_not_grow_without_end() {
        let limiter = Limiter::new(None, None);
        for i in 0..MOST_KEPT + 10 {
            limiter.count(&i.to_string(), Duration::from_secs(60)).await;
        }
        assert!(limiter.own.lock().unwrap().len() <= MOST_KEPT);
    }
}
