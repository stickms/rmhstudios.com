//! `cached()` of `lib/cached.server.ts`: this process's memory, then Redis, then the loader, with one load for all who
//! ask at once. Both servers use the same keys while both run, so a value must have the same JSON on both sides: what
//! one of them stores the other reads, and what one of them drops the other drops (`cache:invalidate`).

use std::any::Any;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

use crate::fail::Fail;
use crate::redis::Redis;
use crate::{js, metrics};

const CHANNEL: &str = "cache:invalidate";
/// How long an absence is remembered: shorter than any value, since a missing row is likelier to come than a present
/// one to change.
pub const ABSENT: Duration = Duration::from_secs(10);
/// Signed-in feed pages have a store of their own, so that many readers cannot push out what everybody reads.
const FEED_PAGES: &str = "feed:v3:";

/// The key of how a member is shown beside what they write (`lib/user-display.server.ts`). Drop it when their name,
/// picture, handle, badge, cosmetics or quiet counts change.
pub fn display_key(member: &str) -> String {
    format!("{{user-display}}:{member}")
}

type Value = Arc<dyn Any + Send + Sync>;

struct Kept {
    value: Value,
    until: Instant,
    bytes: usize,
    /// Its place in the order of use.
    used: u64,
}

/// The least recently used goes first, past a number of entries or of bytes.
pub struct Lru {
    kept: HashMap<Arc<str>, Kept>,
    order: BTreeMap<u64, Arc<str>>,
    clock: u64,
    bytes: usize,
    most: usize,
    most_bytes: usize,
}

impl Lru {
    pub fn new(most: usize, most_bytes: usize) -> Lru {
        Lru { kept: HashMap::new(), order: BTreeMap::new(), clock: 0, bytes: 0, most, most_bytes }
    }

    pub fn get(&mut self, key: &str) -> Option<Value> {
        let kept = self.kept.get_mut(key)?;
        if Instant::now() >= kept.until {
            self.remove(key);
            return None;
        }
        self.clock += 1;
        if let Some(key) = self.order.remove(&kept.used) {
            self.order.insert(self.clock, key);
        }
        kept.used = self.clock;
        Some(kept.value.clone())
    }

    pub fn set(&mut self, key: &str, value: Value, ttl: Duration, bytes: usize) {
        self.remove(key);
        // What it costs beside the value itself: the key twice, and both maps' places.
        let bytes = bytes + key.len() + 160;
        if ttl.is_zero() || self.most == 0 || bytes > self.most_bytes {
            return;
        }
        self.clock += 1;
        let key: Arc<str> = key.into();
        self.order.insert(self.clock, key.clone());
        self.kept.insert(key, Kept { value, until: Instant::now() + ttl, bytes, used: self.clock });
        self.bytes += bytes;
        while self.kept.len() > self.most || self.bytes > self.most_bytes {
            let Some(oldest) = self.order.first_key_value().map(|(_, key)| key.clone()) else { break };
            self.remove(&oldest);
        }
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(kept) = self.kept.remove(key) {
            self.order.remove(&kept.used);
            self.bytes -= kept.bytes;
        }
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        let now = Instant::now();
        let gone: Vec<_> = self
            .kept
            .iter()
            .filter(|(key, kept)| now >= kept.until || !keep(key))
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            self.remove(&key);
        }
    }
}

type Loaded = Result<Value, Fail>;

/// One load that is under way, for all who ask for its key.
struct Flight {
    done: OnceCell<Loaded>,
    /// What it loads was changed meanwhile: its askers get it, and nobody after them.
    stale: AtomicBool,
    tags: &'static [&'static str],
}

#[derive(Default)]
struct Tags(HashMap<Cow<'static, str>, HashSet<Arc<str>>>);

pub struct Cache {
    main: Mutex<Lru>,
    feeds: Mutex<Lru>,
    flights: Mutex<HashMap<Arc<str>, Arc<Flight>>>,
    tags: Mutex<Tags>,
    redis: Option<Arc<Redis>>,
    /// Marks our own messages, which we need not hear.
    origin: String,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How a value is kept.
#[derive(Clone, Copy)]
pub struct Keep {
    pub ttl: Duration,
    /// In Redis too, where the other processes find it.
    pub shared: bool,
    /// Names that `drop_tag` drops it by. Such a value is never in Redis, which cannot delete by a tag.
    pub tags: &'static [&'static str],
}

impl Keep {
    pub const fn ms(ms: u64) -> Keep {
        Keep { ttl: Duration::from_millis(ms), shared: true, tags: &[] }
    }

    pub const fn here(self) -> Keep {
        Keep { shared: false, ..self }
    }

    pub const fn tagged(self, tags: &'static [&'static str]) -> Keep {
        Keep { shared: false, tags, ..self }
    }
}

/// A message on the channel, as Node writes it.
#[derive(Serialize, Deserialize, Default)]
struct Message<'a> {
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    key: Option<Cow<'a, str>>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    prefix: Option<Cow<'a, str>>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    tag: Option<Cow<'a, str>>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    origin: Option<Cow<'a, str>>,
}

/// An absence, as Node stores it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Absent {
    #[serde(rename = "__rmhCacheNegative__")]
    yes: bool,
}

/// A value or an absence, told apart in JSON as Node tells them apart.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Maybe<T> {
    Absent(Absent),
    Is(T),
}

/// A value that is used past its time while a new one is made (`cachedSWR`).
#[derive(Serialize, Deserialize)]
struct Aging<T> {
    v: T,
    #[serde(rename = "freshUntil")]
    fresh_until: f64,
}

impl Cache {
    pub fn new(redis: Option<Arc<Redis>>) -> Arc<Cache> {
        let origin = format!("rs{}{:x}", std::process::id(), js::At::now().0);
        Arc::new(Cache {
            main: Mutex::new(Lru::new(5000, 32 << 20)),
            feeds: Mutex::new(Lru::new(1000, 16 << 20)),
            flights: Mutex::default(),
            tags: Mutex::default(),
            redis,
            origin,
        })
    }

    pub fn start(self: &Arc<Self>) {
        let cache = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                for store in [&cache.main, &cache.feeds] {
                    lock(store).retain(|_| true);
                }
            }
        });
        if let Some(redis) = self.redis.clone() {
            let cache = self.clone();
            tokio::spawn(async move {
                // What was dropped while nobody listened is still here, so all of it goes.
                redis.listen(CHANNEL, || cache.forget(|_| false), |message| cache.hear(message)).await;
            });
        }
    }

    fn store(&self, key: &str) -> MutexGuard<'_, Lru> {
        lock(if key.starts_with(FEED_PAGES) { &self.feeds } else { &self.main })
    }

    /// Without Redis nobody tells this process what Node changed, so it keeps nothing.
    fn keeps(&self) -> bool {
        self.redis.is_some()
    }

    fn found<T: Send + Sync + 'static>(&self, key: &str) -> Option<Arc<T>> {
        if !self.keeps() {
            return None;
        }
        self.store(key).get(key)?.downcast::<T>().ok()
    }

    /// The value of `key`, loaded when nobody has it. A failure is not kept.
    pub async fn get<T, F>(self: &Arc<Self>, key: &str, keep: Keep, load: impl FnOnce() -> F) -> Result<Arc<T>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<T, Fail>>,
    {
        self.through(key, keep, |_| keep.ttl, load).await
    }

    /// The same for what may not be there. An absence is kept for ten seconds at most, and whoever makes the thing
    /// drops the key.
    pub async fn maybe<T, F>(
        self: &Arc<Self>,
        key: &str,
        keep: Keep,
        load: impl FnOnce() -> F,
    ) -> Result<Option<Arc<T>>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<Option<T>, Fail>>,
    {
        let ttl =
            |value: &Maybe<Arc<T>>| if matches!(value, Maybe::Absent(_)) { ABSENT.min(keep.ttl) } else { keep.ttl };
        let load = async || Ok(load().await?.map_or(Maybe::Absent(Absent { yes: true }), |v| Maybe::Is(Arc::new(v))));
        let found: Arc<Maybe<Arc<T>>> = self.through(key, keep, ttl, load).await?;
        Ok(match &*found {
            Maybe::Is(value) => Some(value.clone()),
            Maybe::Absent(_) => None,
        })
    }

    /// Several keys at once: this process's memory, one question to Redis for the rest, one load for the rest of that.
    /// `load` answers for every key it is given, None for what is not there.
    pub async fn many<T, F>(
        self: &Arc<Self>,
        keys: &[String],
        keep: Keep,
        load: impl FnOnce(Vec<String>) -> F,
    ) -> Result<HashMap<String, Arc<T>>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<HashMap<String, T>, Fail>>,
    {
        self.many_of(keys, keep, true, load).await
    }

    /// `cachedMany` with `absentIsUnknown`: a key the load says nothing of is not remembered as absent.
    pub async fn many_known<T, F>(
        self: &Arc<Self>,
        keys: &[String],
        keep: Keep,
        load: impl FnOnce(Vec<String>) -> F,
    ) -> Result<HashMap<String, Arc<T>>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<HashMap<String, T>, Fail>>,
    {
        self.many_of(keys, keep, false, load).await
    }

    async fn many_of<T, F>(
        self: &Arc<Self>,
        keys: &[String],
        keep: Keep,
        remember_absent: bool,
        load: impl FnOnce(Vec<String>) -> F,
    ) -> Result<HashMap<String, Arc<T>>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<HashMap<String, T>, Fail>>,
    {
        let mut found = HashMap::new();
        let mut take = |key: &str, value: &Maybe<Arc<T>>| {
            if let Maybe::Is(value) = value {
                found.insert(key.to_owned(), value.clone());
            }
        };
        let mut missing: Vec<&str> = Vec::new();
        let mut seen = HashSet::new();
        for key in keys.iter().filter(|key| seen.insert(key.as_str())) {
            match self.found::<Maybe<Arc<T>>>(key) {
                Some(value) => {
                    metrics::cache("l1_hit", key);
                    take(key, &value);
                }
                None => missing.push(key),
            }
        }
        if let Some(redis) = self.redis.as_ref().filter(|_| keep.shared && !missing.is_empty()) {
            let flights: Vec<_> = missing.iter().map(|key| self.begin(key, keep.tags)).collect();
            let shared = redis.get_many(&missing).await;
            let mut still = Vec::new();
            for ((key, raw), flight) in missing.iter().zip(shared).zip(flights) {
                let Some(value) = raw.and_then(|raw| Some((serde_json::from_slice(&raw).ok()?, raw.len()))) else {
                    still.push(*key);
                    continue;
                };
                let (value, bytes): (Maybe<Arc<T>>, usize) = value;
                metrics::cache("l2_hit", key);
                take(key, &value);
                if flight.first {
                    self.put_if_current(key, &flight, Arc::new(value), ttl_of(keep), bytes);
                }
            }
            missing = still;
        }
        if missing.is_empty() {
            return Ok(found);
        }
        for key in &missing {
            metrics::cache("miss", key);
        }
        let flights: Vec<_> = missing.iter().map(|key| self.begin(key, keep.tags)).collect();
        let mut loaded = load(missing.iter().map(|key| (*key).to_owned()).collect()).await?;
        let mut sharing = Vec::new();
        for (key, flight) in missing.iter().zip(&flights) {
            if !remember_absent && !loaded.contains_key(*key) {
                continue;
            }
            let value = loaded.remove(*key).map_or(Maybe::Absent(Absent { yes: true }), |v| Maybe::Is(Arc::new(v)));
            take(key, &value);
            let ttl = if matches!(value, Maybe::Absent(_)) { ABSENT.min(keep.ttl) } else { keep.ttl };
            let json = js::stringify(&value)?;
            if flight.first && self.put_if_current(key, flight, Arc::new(value), |_| ttl, json.len()) && keep.shared {
                sharing.push(self.share(key, flight, json, ttl));
            }
        }
        futures_util::future::join_all(sharing).await;
        Ok(found)
    }

    /// A value that is served past its time, at once, while a new one is made for the next to ask.
    pub async fn aging<T, F>(
        self: &Arc<Self>,
        key: &str,
        keep: Keep,
        stale: Duration,
        load: impl FnOnce() -> F + Send + 'static,
    ) -> Result<Arc<T>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<T, Fail>> + Send + 'static,
    {
        Ok(self.aging_or_new(key, keep, stale, load).await?.0)
    }

    /// The same, and whether this very call made the value: what may have changed since it was made need not be looked at.
    pub async fn aging_or_new<T, F>(
        self: &Arc<Self>,
        key: &str,
        keep: Keep,
        stale: Duration,
        load: impl FnOnce() -> F + Send + 'static,
    ) -> Result<(Arc<T>, bool), Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<T, Fail>> + Send + 'static,
    {
        let whole = Keep { ttl: keep.ttl + stale, ..keep };
        let fresh = keep.ttl.as_millis() as f64;
        let mut load = Some(load);
        let found: Arc<Aging<Arc<T>>> = self
            .through(
                key,
                whole,
                |_| whole.ttl,
                || {
                    let load = load.take();
                    async move {
                        let Some(load) = load else { return Err(Fail::broke("loaded twice")) };
                        Ok(Aging { v: Arc::new(load().await?), fresh_until: js::At::now().0 as f64 + fresh })
                    }
                },
            )
            .await?;
        let is_new = load.is_none();
        if js::At::now().0 as f64 >= found.fresh_until
            && let Some(load) = load
        {
            metrics::cache("stale", key);
            let (flight, first) = self.flight(&format!("{key}\0again"), keep.tags);
            if first {
                let (cache, key) = (self.clone(), key.to_owned());
                tokio::spawn(async move {
                    let again = format!("{key}\0again");
                    if let Ok(value) = load().await {
                        let value = Aging { v: Arc::new(value), fresh_until: js::At::now().0 as f64 + fresh };
                        if let Ok(json) = js::stringify(&value)
                            && cache.put_if_current(&key, &flight, Arc::new(value), |_| whole.ttl, json.len())
                            && whole.shared
                        {
                            cache.share(&key, &flight, json, whole.ttl).await;
                        }
                    }
                    cache.land(&again, &flight);
                });
            }
        }
        Ok((found.v.clone(), is_new))
    }

    /// The same with a time that depends on the value.
    pub async fn through<T, F>(
        self: &Arc<Self>,
        key: &str,
        keep: Keep,
        ttl: impl Fn(&T) -> Duration,
        load: impl FnOnce() -> F,
    ) -> Result<Arc<T>, Fail>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: Future<Output = Result<T, Fail>>,
    {
        if let Some(value) = self.found::<T>(key) {
            metrics::cache("l1_hit", key);
            return Ok(value);
        }
        let (flight, _) = self.flight(key, keep.tags);
        let loaded = flight.done.get_or_init(async || {
            if keep.shared
                && let Some(redis) = &self.redis
                && let Some(raw) = redis.get(key).await
                && let Ok(value) = serde_json::from_slice::<T>(&raw)
            {
                metrics::cache("l2_hit", key);
                let value = Arc::new(value);
                self.put_if_current(key, &flight, value.clone(), ttl, raw.len());
                return Ok(value as Value);
            }
            metrics::cache("miss", key);
            let value = Arc::new(load().await?);
            let ttl = ttl(&value);
            let json = js::stringify(&*value)?;
            if self.put_if_current(key, &flight, value.clone(), |_| ttl, json.len()) && keep.shared {
                self.share(key, &flight, json, ttl).await;
            }
            Ok(value as Value)
        });
        let loaded = loaded.await.clone();
        self.land(key, &flight);
        loaded?.downcast::<T>().map_err(|_| Fail::broke(format_args!("two kinds of value are kept under {key}")))
    }

    /// The load of `key` that is under way, or a new one, and whether it is new.
    fn flight(&self, key: &str, tags: &'static [&'static str]) -> (Arc<Flight>, bool) {
        let mut flights = lock(&self.flights);
        if let Some(flight) = flights.get(key) {
            return (flight.clone(), false);
        }
        let flight = Arc::new(Flight { done: OnceCell::new(), stale: AtomicBool::new(false), tags });
        flights.insert(key.into(), flight.clone());
        (flight, true)
    }

    /// Only to hear whether `key` is dropped meanwhile.
    fn begin(&self, key: &str, tags: &'static [&'static str]) -> Watch<'_> {
        let name = format!("{key}\0many");
        let (flight, first) = self.flight(&name, tags);
        Watch { cache: self, name, flight, first }
    }

    fn land(&self, key: &str, flight: &Arc<Flight>) {
        let mut flights = lock(&self.flights);
        if flights.get(key).is_some_and(|now| Arc::ptr_eq(now, flight)) {
            flights.remove(key);
        }
    }

    fn put_if_current<T: Send + Sync + 'static>(
        &self,
        key: &str,
        flight: &Flight,
        value: Arc<T>,
        ttl: impl Fn(&T) -> Duration,
        bytes: usize,
    ) -> bool {
        // Under both locks, so that a drop of the key or of a tag comes wholly before (and marks the flight) or wholly
        // after (and finds the key). Always the tags first, then the store.
        let mut tags = (!flight.tags.is_empty()).then(|| lock(&self.tags));
        let mut store = self.store(key);
        if flight.stale.load(Ordering::Acquire) {
            return false;
        }
        if self.keeps() {
            let ttl = ttl(&value);
            store.set(key, value, ttl, bytes);
            if let Some(tags) = &mut tags {
                for tag in flight.tags {
                    let keys = tags.0.entry((*tag).into()).or_default();
                    keys.insert(key.into());
                    if keys.len() > 2048 {
                        let here = key.starts_with(FEED_PAGES);
                        keys.retain(|key| key.starts_with(FEED_PAGES) != here || store.kept.contains_key(key));
                    }
                }
            }
        }
        true
    }

    /// Gives a value to the other processes. Before its flight lands: whoever drops the key meanwhile marks the flight,
    /// and what was written too late is taken away again.
    async fn share(&self, key: &str, flight: &Flight, json: Vec<u8>, ttl: Duration) {
        let Some(redis) = &self.redis else { return };
        // A time of nothing is `shouldCache` saying no.
        if ttl.is_zero() {
            return;
        }
        redis.set(key, &json, ttl).await;
        if flight.stale.load(Ordering::Acquire) {
            redis.delete(key).await;
        }
    }

    /// Drops all that `keep` does not want, and marks its loads.
    fn forget(&self, keep: impl Fn(&str) -> bool) {
        for (key, flight) in lock(&self.flights).extract_if(|key, _| !keep(key.split('\0').next().unwrap_or(key))) {
            drop(key);
            flight.stale.store(true, Ordering::Release);
        }
        for store in [&self.main, &self.feeds] {
            lock(store).retain(&keep);
        }
    }

    fn forget_key(&self, key: &str) {
        let mut flights = lock(&self.flights);
        for name in [key.to_owned(), format!("{key}\0many"), format!("{key}\0again")] {
            if let Some(flight) = flights.remove(name.as_str()) {
                flight.stale.store(true, Ordering::Release);
            }
        }
        drop(flights);
        self.store(key).remove(key);
    }

    fn forget_tag(&self, tag: &str) {
        for (_, flight) in lock(&self.flights).extract_if(|_, flight| flight.tags.contains(&tag)) {
            flight.stale.store(true, Ordering::Release);
        }
        for key in lock(&self.tags).0.remove(tag).unwrap_or_default() {
            self.forget_key(&key);
        }
    }

    fn hear(&self, message: &[u8]) {
        let Ok(message) = serde_json::from_slice::<Message>(message) else { return };
        if message.origin.as_deref() == Some(self.origin.as_str()) {
            return;
        }
        match (&*message.kind, message.key, message.prefix, message.tag) {
            ("key", Some(key), ..) => self.forget_key(&key),
            ("prefix", _, Some(prefix), _) => self.forget(|key| !key.starts_with(&*prefix)),
            ("tag", _, _, Some(tag)) => self.forget_tag(&tag),
            _ => {}
        }
    }

    async fn tell(&self, message: Message<'_>) {
        if let Some(redis) = &self.redis
            && let Ok(message) = js::stringify(&Message { origin: Some(self.origin.as_str().into()), ..message })
        {
            redis.publish(CHANNEL, &message).await;
        }
    }

    /// After a write that changed what `key` holds, here and in every other process. `invalidateCached`.
    pub async fn drop_key(&self, key: &str) {
        self.forget_key(key);
        if let Some(redis) = &self.redis {
            redis.delete(key).await;
        }
        self.tell(Message { kind: "key".into(), key: Some(key.into()), ..Message::default() }).await;
    }

    /// `invalidateCachedPrefix`: keys in Redis stay until their time is over.
    pub async fn drop_prefix(&self, prefix: &str) {
        self.forget(|key| !key.starts_with(prefix));
        self.tell(Message { kind: "prefix".into(), prefix: Some(prefix.into()), ..Message::default() }).await;
    }

    /// `invalidateTag`.
    pub async fn drop_tag(&self, tag: &str) {
        self.forget_tag(tag);
        self.tell(Message { kind: "tag".into(), tag: Some(tag.into()), ..Message::default() }).await;
    }
}

fn ttl_of<T>(keep: Keep) -> impl Fn(&Maybe<T>) -> Duration {
    move |value| if matches!(value, Maybe::Absent(_)) { ABSENT.min(keep.ttl) } else { keep.ttl }
}

struct Watch<'a> {
    cache: &'a Cache,
    name: String,
    flight: Arc<Flight>,
    /// Whoever came later may have read before a drop that the first one's flight was told of and theirs was not, so
    /// only the first keeps what it finds.
    first: bool,
}

impl std::ops::Deref for Watch<'_> {
    type Target = Flight;
    fn deref(&self) -> &Flight {
        &self.flight
    }
}

impl Drop for Watch<'_> {
    fn drop(&mut self) {
        if self.first {
            self.cache.land(&self.name, &self.flight);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_used_goes_first() {
        let mut lru = Lru::new(2, 10_000);
        let hour = Duration::from_secs(3600);
        for key in ["a", "b"] {
            lru.set(key, Arc::new(1), hour, 1);
        }
        assert!(lru.get("a").is_some());
        lru.set("c", Arc::new(1), hour, 1);
        assert!(lru.get("b").is_none() && lru.get("a").is_some() && lru.get("c").is_some());
        lru.set("big", Arc::new(1), hour, 20_000);
        lru.set("now", Arc::new(1), Duration::ZERO, 1);
        assert!(lru.get("big").is_none() && lru.get("now").is_none());
        lru.retain(|_| false);
        assert_eq!((lru.bytes, lru.order.len(), lru.kept.len()), (0, 0, 0));
    }

    #[test]
    fn an_absence_is_told_from_a_value_as_node_tells_it() {
        let read = |json: &str| serde_json::from_str::<Maybe<crate::js::Json>>(json).unwrap();
        assert!(matches!(read(r#"{"__rmhCacheNegative__":true}"#), Maybe::Absent(_)));
        assert!(matches!(read(r#"{"__rmhCacheNegative__":true,"id":1}"#), Maybe::Is(_)));
        let absent = Maybe::<i32>::Absent(Absent { yes: true });
        assert_eq!(js::stringify(&absent).unwrap(), br#"{"__rmhCacheNegative__":true}"#);
    }

    #[test]
    fn a_message_is_written_as_node_writes_it() {
        let message =
            Message { kind: "key".into(), key: Some("a".into()), origin: Some("x".into()), ..Message::default() };
        assert_eq!(js::stringify(&message).unwrap(), br#"{"type":"key","key":"a","origin":"x"}"#);
    }

    #[tokio::test]
    async fn all_who_ask_at_once_get_one_load() {
        let cache = Cache::new(None);
        let loads = std::sync::atomic::AtomicUsize::new(0);
        let ask = || {
            cache.get("k", Keep::ms(1000), async || {
                loads.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
                Ok(7)
            })
        };
        let (a, b) = tokio::join!(ask(), ask());
        assert_eq!((*a.unwrap(), *b.unwrap(), loads.load(Ordering::SeqCst)), (7, 7, 1));
        // Nobody would tell this process of a change, so it asks again.
        ask().await.unwrap();
        assert_eq!(loads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn what_was_changed_while_it_was_loaded_is_not_kept() {
        let redis = Arc::new(Redis::open("redis://127.0.0.1:1", None).unwrap());
        let cache = Cache::new(Some(redis));
        let first: Arc<i32> = cache
            .get("k", Keep::ms(60_000), async || {
                cache.hear(br#"{"type":"key","key":"k","origin":"node"}"#);
                Ok(1)
            })
            .await
            .unwrap();
        assert_eq!(*first, 1);
        assert_eq!(*cache.get("k", Keep::ms(60_000), async || Ok(2)).await.unwrap(), 2);
        assert_eq!(*cache.get("k", Keep::ms(60_000), async || Ok(3)).await.unwrap(), 2);
        cache.hear(br#"{"type":"prefix","prefix":"k"}"#);
        assert_eq!(*cache.get("k", Keep::ms(60_000), async || Ok(4)).await.unwrap(), 4);
        let tagged = Keep::ms(60_000).tagged(&["t"]);
        assert_eq!(*cache.get("u", tagged, async || Ok(5)).await.unwrap(), 5);
        cache.hear(br#"{"type":"tag","tag":"t"}"#);
        assert_eq!(*cache.get("u", tagged, async || Ok(6)).await.unwrap(), 6);
    }
    #[tokio::test]
    async fn of_two_loads_of_several_keys_only_the_first_is_kept_and_not_past_a_drop() {
        let redis = Arc::new(Redis::open("redis://127.0.0.1:1", None).unwrap());
        let cache = Cache::new(Some(redis));
        let keys = ["a".to_owned()];
        let keep = Keep::ms(60_000).here();
        let load = |value: i32, ms: u64| {
            let (cache, keys) = (cache.clone(), keys.clone());
            async move {
                let load = async |keys: Vec<String>| {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    Ok(keys.into_iter().map(|key| (key, value)).collect())
                };
                *cache.many::<i32, _>(&keys, keep, load).await.unwrap()["a"]
            }
        };
        let drop = async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            cache.hear(br#"{"type":"key","key":"a","origin":"node"}"#);
        };
        // The second begins with the first and ends before it. The drop comes between their ends.
        assert_eq!(tokio::join!(load(1, 40), load(2, 10), drop), (1, 2, ()));
        assert_eq!(load(3, 0).await, 3);
        assert_eq!(load(4, 0).await, 3);
    }
}
