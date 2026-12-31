//! The way RMH Research asks OpenAlex: `lib/rmh-research/scholar/net` (`http.server.ts`, `pace.server.ts`,
//! `health.server.ts`, `budget.server.ts`, `budget-policy.ts`). Both servers ask at once, so the pace, the rest after
//! failures and the day's credits are counted in Redis under Node's keys, by Node's scripts.
//!
//! This is OpenAlex's way in; the other indexes are asked through `research_sources.rs`.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::{Request, header};
use http_body_util::Full;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::outbound;

pub const BASE: &str = "https://api.openalex.org";
const USER_AGENT: &str = "rmhstudios-research/1.0 (+https://rmhstudios.com/rmh-research)";
const TIMEOUT: Duration = Duration::from_millis(8_000);
/// How long a page waits for a pacing slot.
pub const PAGE_WAIT: u64 = 2_000;
const MOST_BODY: usize = 32 << 20;

fn now() -> i64 {
    At::now().0
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

// ── failures ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Budget,
    RateLimit,
    Busy,
    Cooling,
    Down,
    Timeout,
    BadRequest,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Budget => "budget",
            Kind::RateLimit => "rate-limit",
            Kind::Busy => "busy",
            Kind::Cooling => "cooling",
            Kind::Down => "down",
            Kind::Timeout => "timeout",
            Kind::BadRequest => "bad-request",
        }
    }

    const ALL: [Kind; 7] =
        [Kind::Budget, Kind::RateLimit, Kind::Busy, Kind::Cooling, Kind::Down, Kind::Timeout, Kind::BadRequest];
}

/// `SourceError`. It goes through the cache as a `Fail`, so that all who wait for one load hear what became of it.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceError {
    pub kind: Kind,
    /// 0 when no request was sent or no answer came.
    pub status: u16,
    /// When asking again is worth it.
    pub until: Option<i64>,
    /// The index that did not answer.
    pub source: &'static str,
}

const MARK: &str = "research source error";
const SOURCES: [&str; 8] = ["openalex", "crossref", "datacite", "arxiv", "pubmed", "opencitations", "ror", "wikidata"];

impl SourceError {
    pub(crate) fn new(kind: Kind, status: u16, until: Option<i64>) -> SourceError {
        SourceError { kind, status, until, source: "openalex" }
    }

    pub(crate) fn of_source(self, source: &'static str) -> SourceError {
        SourceError { source, ..self }
    }

    pub fn of(fail: &Fail) -> Option<SourceError> {
        let Fail::Broke(broke) = fail else { return None };
        let mut parts = broke.why.strip_prefix(MARK)?.split_whitespace();
        let source = parts.next()?;
        let source = SOURCES.into_iter().find(|known| *known == source)?;
        let name = parts.next()?;
        let kind = Kind::ALL.into_iter().find(|kind| kind.name() == name)?;
        let status = parts.next()?.parse().ok()?;
        let until = parts.next().and_then(|until| until.parse().ok());
        Some(SourceError { kind, status, until, source })
    }
}

impl From<SourceError> for Fail {
    fn from(error: SourceError) -> Fail {
        let until = error.until.map(|until| until.to_string()).unwrap_or_default();
        Fail::broke(format_args!("{MARK} {} {} {} {until}", error.source, error.kind.name(), error.status))
    }
}

// ── Redis, on the side that is not forgotten ──────────────────────────────

async fn ask<T: redis::FromRedisValue>(app: &App, command: &redis::Cmd) -> Option<T> {
    app.redis.as_ref()?.state_ask(command).await
}

async fn get(app: &App, key: &str) -> Option<String> {
    ask::<Option<String>>(app, redis::cmd("GET").arg(key)).await?
}

async fn set(app: &App, key: &str, value: &str, ms: i64) {
    ask::<()>(app, redis::cmd("SET").arg(key).arg(value).arg("PX").arg(ms)).await;
}

async fn incr(app: &App, key: &str, by: i64, ms: i64) -> Option<i64> {
    app.redis.as_ref()?.incr_by(key, by, Duration::from_millis(ms.max(0) as u64)).await
}

/// `PACE_SLOT_LUA`.
pub(crate) const PACE_SLOT: &str = "
local t = redis.call('TIME')
local now = tonumber(t[1]) * 1000 + math.floor(tonumber(t[2]) / 1000)
local stored = tonumber(redis.call('GET', KEYS[1]) or '0')
local slot = math.max(now, stored)
local wait = slot - now
if wait > tonumber(ARGV[2]) then return -1 end
local gap = tonumber(ARGV[1])
redis.call('SET', KEYS[1], tostring(slot + gap), 'PX', gap + wait + 1000)
return wait
";

/// `MIN_TTL_LUA`.
const MIN_TTL: &str = "
local v = tonumber(ARGV[1])
local cur = redis.call('GET', KEYS[1])
if not cur then
  redis.call('SET', KEYS[1], ARGV[1], 'PX', tonumber(ARGV[2]))
  return v
end
if v < tonumber(cur) then
  redis.call('SET', KEYS[1], ARGV[1], 'KEEPTTL')
  return v
end
return tonumber(cur)
";

/// `RESERVE_LUA`.
const RESERVE: &str = "
local price = tonumber(ARGV[1])
local spent = tonumber(redis.call('GET', KEYS[1]) or '0')
local lane = tonumber(redis.call('GET', KEYS[2]) or '0')
local hour = tonumber(redis.call('GET', KEYS[3]) or '0')
local spentMax = tonumber(ARGV[2])
local laneMax = tonumber(ARGV[3])
local hourMax = tonumber(ARGV[4])
if spentMax >= 0 and spent > spentMax then return -1 end
if laneMax >= 0 and lane + price > laneMax then return -2 end
if hourMax >= 0 and hour + price > hourMax then return -3 end
for i, k in ipairs(KEYS) do
  local n = redis.call('INCRBY', k, price)
  if n == price then
    local ttl = ARGV[5]
    if i == 3 then ttl = ARGV[6] end
    redis.call('PEXPIRE', k, tonumber(ttl))
  end
end
return 1
";

// ── pace ──────────────────────────────────────────────────────────────────

/// The slot after the last one, for a process without Redis.
static NEXT_SLOT: Mutex<i64> = Mutex::new(0);

async fn take_slot(app: &App, has_key: bool, max_wait: u64) -> Result<(), SourceError> {
    let gap: i64 = if has_key { 40 } else { 120 };
    let max_wait = max_wait as i64;
    let mut command = redis::cmd("EVAL");
    command.arg(PACE_SLOT).arg(1).arg("rr:pace:openalex").arg(gap).arg(max_wait);
    let wait = match ask::<i64>(app, &command).await {
        Some(wait) => wait,
        None => {
            let mut next = lock(&NEXT_SLOT);
            let now = now();
            let slot = now.max(*next);
            if slot - now > max_wait {
                -1
            } else {
                *next = slot + gap;
                slot - now
            }
        }
    };
    if wait < 0 {
        return Err(SourceError::new(Kind::Busy, 0, Some(now() + 120)));
    }
    tokio::time::sleep(Duration::from_millis(wait as u64)).await;
    Ok(())
}

// ── health ────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Health {
    fails: Vec<i64>,
    cool_until: i64,
    ok_written: i64,
    cool_read: i64,
}

static HEALTH: LazyLock<Mutex<HashMap<&'static str, Health>>> = LazyLock::new(Default::default);
const WEEK: i64 = 7 * 24 * 3_600_000;

pub(crate) async fn resting_until(app: &App, source: &'static str) -> Option<i64> {
    let at = now();
    let read = {
        let mut all = lock(&HEALTH);
        let health = all.entry(source).or_default();
        let read = at - health.cool_read >= 1000;
        if read {
            health.cool_read = at;
        }
        read
    };
    if read && let Some(remote) = get(app, &format!("rr:src:{source}:cool")).await {
        let remote = js::number(&remote);
        if remote.is_finite() {
            let mut all = lock(&HEALTH);
            let health = all.entry(source).or_default();
            health.cool_until = health.cool_until.max(remote as i64);
        }
    }
    Some(lock(&HEALTH).entry(source).or_default().cool_until).filter(|until| *until > at)
}

pub(crate) async fn record_ok(app: &App, source: &'static str) {
    let at = now();
    {
        let mut all = lock(&HEALTH);
        let health = all.entry(source).or_default();
        if at - health.ok_written < 10_000 {
            return;
        }
        health.ok_written = at;
    }
    set(app, &format!("rr:src:{source}:ok"), &at.to_string(), WEEK).await;
}

async fn rest(app: &App, source: &'static str, ms: i64) {
    let until = {
        let mut all = lock(&HEALTH);
        let health = all.entry(source).or_default();
        health.cool_until = health.cool_until.max(now() + ms);
        health.cool_until
    };
    set(app, &format!("rr:src:{source}:cool"), &until.to_string(), ms).await;
}

pub(crate) async fn record_failure(app: &App, source: &'static str, kind: Kind, retry_after: Option<i64>) {
    if matches!(kind, Kind::BadRequest | Kind::Budget | Kind::Busy | Kind::Cooling) {
        return;
    }
    let at = now();
    let failed = format!(r#"{{"at":{at},"kind":"{}"}}"#, kind.name());
    set(app, &format!("rr:src:{source}:fail"), &failed, WEEK).await;
    if kind == Kind::RateLimit
        && let Some(ms) = retry_after.filter(|ms| *ms > 0)
    {
        return rest(app, source, ms.min(10 * 60_000)).await;
    }
    let here = {
        let mut all = lock(&HEALTH);
        let health = all.entry(source).or_default();
        health.fails.retain(|t| at - t < 60_000);
        health.fails.push(at);
        health.fails.len() as i64
    };
    if incr(app, &format!("rr:src:{source}:fails"), 1, 60_000).await.unwrap_or(here) >= 3 {
        lock(&HEALTH).entry(source).or_default().fails.clear();
        rest(app, source, 60_000).await;
    }
}

// ── the day's credits ─────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lane {
    Free,
    Page,
    Enrich,
    Search,
    Job,
    Cosci,
}

const LANES: [Lane; 6] = [Lane::Free, Lane::Page, Lane::Enrich, Lane::Search, Lane::Job, Lane::Cosci];

impl Lane {
    fn name(self) -> &'static str {
        ["free", "page", "enrich", "search", "job", "cosci"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Out {
    until: f64,
    scope: Scope,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Paid,
    All,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    day: String,
    limit: f64,
    spent: f64,
    low: Option<f64>,
    lane: [f64; 6],
    search_hour: f64,
    enrich_hour: f64,
    job_free: f64,
    out: Option<Out>,
}

const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;
const KEEP_MS: i64 = 48 * HOUR_MS;
const HOUR_KEEP_MS: i64 = 2 * HOUR_MS;

fn day_key(at: i64) -> String {
    let days = at.div_euclid(DAY_MS);
    // Days since 1970 as a date (Howard Hinnant's `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}")
}

fn hour_of(at: i64) -> String {
    format!("{:02}", at.rem_euclid(DAY_MS) / HOUR_MS)
}

fn next_midnight(at: i64) -> i64 {
    at.div_euclid(DAY_MS) * DAY_MS + DAY_MS
}

fn next_hour(at: i64) -> i64 {
    at.div_euclid(HOUR_MS) * HOUR_MS + HOUR_MS
}

impl Snapshot {
    fn empty(at: i64) -> Snapshot {
        Snapshot {
            day: day_key(at),
            limit: 1000.0,
            spent: 0.0,
            low: None,
            lane: [0.0; 6],
            search_hour: 0.0,
            enrich_hour: 0.0,
            job_free: 0.0,
            out: None,
        }
    }

    fn share(&self) -> f64 {
        let remaining = (self.limit - self.spent).min(self.low.unwrap_or(self.limit)).max(0.0);
        if self.limit > 0.0 { remaining / self.limit } else { 0.0 }
    }

    fn out_at(&self, at: i64) -> Option<Out> {
        self.out.filter(|out| out.until > at as f64)
    }

    /// `admit`: whether `lane` may spend `price` now, and if not, until when.
    fn admit(&self, lane: Lane, price: f64, at: i64) -> Result<(), i64> {
        if let Some(out) = self.out_at(at)
            && (price > 0.0 || out.scope == Scope::All)
        {
            return Err(out.until as i64);
        }
        let midnight = next_midnight(at);
        let (share, limit) = (self.share(), self.limit);
        let spent = self.lane[lane as usize];
        let floor = |least: f64| if share >= least { Ok(()) } else { Err(midnight) };
        let cap = |total: f64, most: f64, until: i64| if total + price > most * limit { Err(until) } else { Ok(()) };
        match lane {
            Lane::Free => Ok(()),
            Lane::Page => floor(0.05),
            Lane::Enrich => {
                floor(0.1)?;
                cap(spent, 0.35, midnight)?;
                cap(self.enrich_hour, 0.06, next_hour(at))
            }
            Lane::Search => {
                floor(0.5)?;
                cap(spent, 0.2, midnight)?;
                cap(self.search_hour, 0.05, next_hour(at))
            }
            Lane::Job if price <= 0.0 => {
                if self.job_free < 20_000.0 {
                    Ok(())
                } else {
                    Err(midnight)
                }
            }
            Lane::Job => {
                floor(0.25)?;
                cap(spent, 0.2, midnight)
            }
            Lane::Cosci => {
                floor(0.2)?;
                cap(spent, 0.2, midnight)
            }
        }
    }

    fn charge(&mut self, lane: Lane, by: f64, this_hour: bool) {
        self.spent = (self.spent + by).max(0.0);
        self.lane[lane as usize] = (self.lane[lane as usize] + by).max(0.0);
        if this_hour && lane == Lane::Search {
            self.search_hour = (self.search_hour + by).max(0.0);
        }
        if this_hour && lane == Lane::Enrich {
            self.enrich_hour = (self.enrich_hour + by).max(0.0);
        }
    }
}

/// `reserveLimits`: -1 for no bound, as the script takes it.
fn reserve_limits(lane: Lane, limit: f64) -> [f64; 3] {
    let (floor, day, hour) = match lane {
        Lane::Free => return [-1.0; 3],
        Lane::Page => (0.05, -1.0, -1.0),
        Lane::Enrich => (0.1, 0.35, 0.06),
        Lane::Search => (0.5, 0.2, 0.05),
        Lane::Job => (0.25, 0.2, -1.0),
        Lane::Cosci => (0.2, 0.2, -1.0),
    };
    let bound = |share: f64| if share < 0.0 { -1.0 } else { (share * limit).max(0.0) };
    [(limit * (1.0 - floor)).max(0.0), bound(day), bound(hour)]
}

/// This process's own figures: all there is without Redis, and the two seconds' copy with it.
struct Budget {
    local: Snapshot,
    hour: String,
    cached: Option<(Snapshot, i64)>,
    /// What a kind that is meant to be free now costs, and when that was read: single, autocomplete.
    prices: [Option<(Option<f64>, i64)>; 2],
}

static BUDGET: LazyLock<Mutex<Budget>> = LazyLock::new(|| {
    let at = now();
    Mutex::new(Budget { local: Snapshot::empty(at), hour: hour_of(at), cached: None, prices: [None; 2] })
});

impl Budget {
    fn roll(&mut self, at: i64) {
        if self.local.day != day_key(at) {
            let (limit, out) = (self.local.limit, self.local.out_at(at));
            self.local = Snapshot { limit, out, ..Snapshot::empty(at) };
        }
        let hour = hour_of(at);
        if hour != self.hour {
            self.hour = hour;
            self.local.search_hour = 0.0;
            self.local.enrich_hour = 0.0;
        }
    }

    fn apply(&mut self, change: impl Fn(&mut Snapshot)) {
        change(&mut self.local);
        if let Some((cached, _)) = &mut self.cached {
            change(cached);
        }
    }
}

fn number(raw: Option<&Vec<u8>>) -> Option<f64> {
    let number = js::number(std::str::from_utf8(raw?).ok()?);
    number.is_finite().then_some(number)
}

fn read_out(raw: &[u8]) -> Option<Out> {
    serde_json::from_slice(raw).ok()
}

pub async fn snapshot(app: &App) -> Snapshot {
    let at = now();
    let (day, hour) = {
        let mut budget = lock(&BUDGET);
        budget.roll(at);
        if let Some((cached, read)) = &budget.cached
            && at - read < 2_000
            && cached.day == budget.local.day
        {
            return cached.clone();
        }
        (budget.local.day.clone(), hour_of(at))
    };
    let base = format!("rr:oa:b:{day}");
    let mut keys = vec![format!("{base}:spent")];
    keys.extend(LANES.iter().map(|lane| format!("{base}:lane:{}", lane.name())));
    keys.extend([format!("{base}:{hour}:search"), format!("{base}:low"), format!("{base}:limit")]);
    keys.extend([format!("{base}:jobfree"), "rr:oa:b:out".to_owned(), format!("{base}:{hour}:enrich")]);
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let raw = match &app.redis {
        Some(redis) => redis.state_get_many(&keys).await,
        None => None,
    };
    let mut budget = lock(&BUDGET);
    let snapshot = match raw {
        None => budget.local.clone(),
        Some(raw) => {
            let figure = |at: usize| number(raw[at].as_ref());
            let out = raw[11].as_deref().and_then(read_out).filter(|out| out.until > at as f64);
            Snapshot {
                day,
                spent: figure(0).unwrap_or(0.0),
                lane: std::array::from_fn(|i| figure(1 + i).unwrap_or(0.0)),
                search_hour: figure(7).unwrap_or(0.0),
                low: figure(8),
                limit: figure(9).unwrap_or(budget.local.limit),
                job_free: figure(10).unwrap_or(0.0),
                out: out.or_else(|| budget.local.out_at(at)),
                enrich_hour: figure(12).unwrap_or(0.0),
            }
        }
    };
    budget.cached = Some((snapshot.clone(), at));
    snapshot
}

/// `budgetLevel`'s `until`: when the day is as usual again, or nothing while it is.
pub async fn budget_until(app: &App) -> Option<i64> {
    let at = now();
    let snapshot = snapshot(app).await;
    match snapshot.out_at(at) {
        Some(out) => Some(out.until as i64),
        // "normal" is half of the day or more.
        None if snapshot.share() >= 0.5 => None,
        None => Some(next_midnight(at) + 60_000),
    }
}

struct Reservation {
    lane: Lane,
    price: f64,
    day: String,
    hour: String,
    settled: bool,
    /// Added on Redis by the script.
    shared: bool,
}

fn closed(until: i64) -> SourceError {
    SourceError::new(Kind::Budget, 0, Some(until))
}

async fn adjust(app: &App, lane: Lane, day: &str, hour: &str, by: f64, remote: f64) {
    if by != 0.0 {
        let mut budget = lock(&BUDGET);
        if day == budget.local.day {
            let this_hour = hour == budget.hour;
            budget.apply(|s| s.charge(lane, by, this_hour));
        }
    }
    let remote = remote as i64;
    if remote == 0 {
        return;
    }
    let base = format!("rr:oa:b:{day}");
    let (spent, of_lane, of_hour) =
        (format!("{base}:spent"), format!("{base}:lane:{}", lane.name()), format!("{base}:{hour}:{}", lane.name()));
    tokio::join!(
        incr(app, &spent, remote, KEEP_MS),
        incr(app, &of_lane, remote, KEEP_MS),
        incr(app, &of_hour, remote, HOUR_KEEP_MS),
    );
}

async fn reserve(app: &App, lane: Lane, price: f64) -> Result<Reservation, SourceError> {
    let snapshot = snapshot(app).await;
    let at = now();
    let (day, hour) = {
        let mut budget = lock(&BUDGET);
        budget.roll(at);
        (budget.local.day.clone(), hour_of(at))
    };
    snapshot.admit(lane, price, at).map_err(closed)?;
    let price = price.max(0.0);
    let mut held = Reservation { lane, price, day, hour, settled: price <= 0.0, shared: false };
    if price <= 0.0 {
        return Ok(held);
    }
    let [spent_max, lane_max, hour_max] = reserve_limits(lane, snapshot.limit);
    let base = format!("rr:oa:b:{}", held.day);
    let mut command = redis::cmd("EVAL");
    command.arg(RESERVE).arg(3).arg(format!("{base}:spent")).arg(format!("{base}:lane:{}", lane.name()));
    command.arg(format!("{base}:{}:{}", held.hour, lane.name()));
    command.arg(price as i64).arg(spent_max).arg(lane_max).arg(hour_max).arg(KEEP_MS).arg(HOUR_KEEP_MS);
    let shared = ask::<i64>(app, &command).await;
    if let Some(code) = shared.filter(|code| *code < 0) {
        return Err(closed(if code == -3 { next_hour(at) } else { next_midnight(at) }));
    }
    held.shared = shared == Some(1);
    let mut budget = lock(&BUDGET);
    if !held.shared {
        // No Redis: look again at this process's figures and take the price in one step.
        let figures = budget.cached.as_ref().map_or(&budget.local, |(cached, _)| cached);
        figures.admit(lane, price, now()).map_err(closed)?;
    }
    budget.apply(|s| s.charge(lane, price, true));
    Ok(held)
}

/// Gives back what a request that was never answered had reserved.
async fn release(app: &App, held: &mut Reservation) {
    if held.settled {
        return;
    }
    held.settled = true;
    let remote = if held.shared { -held.price } else { 0.0 };
    adjust(app, held.lane, &held.day, &held.hour, -held.price, remote).await;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asked {
    Single,
    Autocomplete,
    List,
    Group,
}

impl Asked {
    fn name(self) -> &'static str {
        ["single", "autocomplete", "list", "group"][self as usize]
    }

    fn price(self) -> f64 {
        if self.free() { 0.0 } else { 1.0 }
    }

    fn free(self) -> bool {
        matches!(self, Asked::Single | Asked::Autocomplete)
    }
}

async fn repriced(app: &App, kind: Asked) -> Option<f64> {
    let slot = kind as usize;
    let at = now();
    let seen = lock(&BUDGET).prices[slot];
    if let Some((price, read)) = seen
        && at - read < 60_000
    {
        return price;
    }
    let price = match get(app, &format!("rr:oa:price:{}", kind.name())).await.map(|raw| js::number(&raw)) {
        Some(remote) if remote.is_finite() => Some(remote).filter(|price| *price > 0.0),
        _ => seen.and_then(|(price, _)| price),
    };
    lock(&BUDGET).prices[slot] = Some((price, at));
    price
}

/// What the rate-limit headers of an answer said.
#[derive(Default)]
struct Rates {
    limit: Option<f64>,
    remaining: Option<f64>,
    used: Option<f64>,
    required: Option<f64>,
    reset: Option<f64>,
    retry_after: Option<f64>,
}

impl Rates {
    fn read(headers: &http::HeaderMap) -> Rates {
        let of = |name: &str| {
            let raw = headers.get(name)?.to_str().ok()?;
            let number = js::number(raw);
            (!js::trim(raw).is_empty() && number.is_finite()).then_some(number)
        };
        Rates {
            limit: of("x-ratelimit-limit"),
            remaining: of("x-ratelimit-remaining"),
            used: of("x-ratelimit-credits-used"),
            required: of("x-ratelimit-credits-required"),
            reset: of("x-ratelimit-reset"),
            retry_after: of("retry-after"),
        }
    }
}

const REFUSALS: [&str; 5] =
    ["daily_budget", "requests_per_second", "broad_boolean_query", "wide_or_filter", "semantic_search"];

/// `classifyOpenAlex429`.
fn refusal(body: &str) -> &'static str {
    #[derive(Deserialize)]
    struct Body {
        reason: Option<String>,
    }
    let said = serde_json::from_str::<Body>(body).ok().and_then(|body| body.reason);
    REFUSALS
        .into_iter()
        .find(|reason| said.as_deref() == Some(*reason))
        .or_else(|| REFUSALS.into_iter().find(|reason| body.contains(reason)))
        .unwrap_or("unknown")
}

fn is_budget_refusal(status: u16, rates: &Rates, body: &str) -> bool {
    status == 429
        && (refusal(body) == "daily_budget" || (rates.remaining == Some(0.0) && rates.required.unwrap_or(0.0) > 0.0))
}

/// `noteOpenAlexResponse`.
async fn note(app: &App, kind: Asked, status: u16, rates: &Rates, body: &str, held: &mut Reservation) {
    let lane = held.lane;
    let at = now();
    let (day, hour) = {
        let mut budget = lock(&BUDGET);
        budget.roll(at);
        (budget.local.day.clone(), hour_of(at))
    };
    if let Some(limit) = rates.limit.filter(|limit| *limit > 0.0) {
        lock(&BUDGET).apply(|s| s.limit = limit);
        set(app, &format!("rr:oa:b:{day}:limit"), &limit.to_string(), KEEP_MS).await;
    }
    if let Some(remaining) = rates.remaining {
        lock(&BUDGET).apply(|s| s.low = Some(s.low.map_or(remaining, |low| low.min(remaining))));
        let mut command = redis::cmd("EVAL");
        command.arg(MIN_TTL).arg(1).arg(format!("rr:oa:b:{day}:low")).arg(remaining).arg(KEEP_MS);
        ask::<redis::Value>(app, &command).await;
    }
    // The first answer settles the reservation; a retry's is counted in full.
    let settling = !held.settled;
    held.settled = true;
    let ok = (200..300).contains(&status);
    let used = rates.used.unwrap_or(if ok { held.price } else { 0.0 });
    if settling {
        let by = used - held.price;
        adjust(app, lane, &held.day, &held.hour, by, if held.shared { by } else { used }).await;
    }
    if is_budget_refusal(status, rates, body) {
        let reset = match rates.reset.filter(|reset| *reset >= 0.0) {
            Some(seconds) => at + (seconds * 1000.0) as i64,
            None => next_midnight(at),
        };
        let out =
            Out { until: (reset + 60_000) as f64, scope: if lane == Lane::Free { Scope::All } else { Scope::Paid } };
        // A refusal of a free call closes everything; a later paid one must not open the free lane again.
        let stored = match out.scope {
            Scope::Paid => get(app, "rr:oa:b:out").await.and_then(|raw| read_out(raw.as_bytes())),
            Scope::All => None,
        };
        let kept = {
            let mut budget = lock(&BUDGET);
            budget.apply(|s| {
                let prior =
                    [s.out, stored].into_iter().flatten().find(|o| o.until > at as f64 && o.scope == Scope::All);
                s.out = Some(match prior {
                    Some(prior) => Out { until: prior.until.max(out.until), scope: Scope::All },
                    None => out,
                });
            });
            budget.local.out.unwrap_or(out)
        };
        if let Ok(json) = js::stringify(&kept) {
            let left = (kept.until as i64 - at).max(1000);
            set(app, "rr:oa:b:out", &String::from_utf8_lossy(&json), left).await;
        }
        eprintln!("[api] rmh-research: openalex daily budget used ({} {})", lane.name(), kind.name());
        return;
    }
    if !settling && used > 0.0 {
        adjust(app, lane, &day, &hour, used, used).await;
    }
    // A free kind that now costs credits is admitted as a paid one from here on, until a free answer says otherwise.
    if ok
        && kind.free()
        && let Some(charged) = rates.used
    {
        let slot = kind as usize;
        let seen = lock(&BUDGET).prices[slot].and_then(|(price, _)| price);
        let now_costs = Some(charged).filter(|charged| *charged > 0.0);
        if now_costs.is_some() || seen.is_some() {
            lock(&BUDGET).prices[slot] = Some((now_costs, at));
            let key = format!("rr:oa:price:{}", kind.name());
            set(app, &key, &now_costs.unwrap_or(0.0).to_string(), DAY_MS).await;
        }
    }
}

// ── the request ───────────────────────────────────────────────────────────

pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) headers: http::HeaderMap,
    pub(crate) body: String,
}

/// One request and its whole body. `fetch` follows redirects (a merged record has one); here only on the same host.
pub(crate) async fn fetch_once(url: &url::Url) -> Result<Answer, Kind> {
    fetch_within(url, TIMEOUT, "application/json", None).await
}

/// The same for an index with a time and a kind of answer of its own (`research_sources.rs`).
/// `form` is a POST of a form.
pub(crate) async fn fetch_within(
    url: &url::Url,
    time: Duration,
    accept: &'static str,
    form: Option<&str>,
) -> Result<Answer, Kind> {
    let whole = async {
        let mut url = url.clone();
        for _ in 0..=5 {
            let mut request = Request::get(url.as_str());
            if form.is_some() {
                request = Request::post(url.as_str()).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
            }
            let request = request
                .header(header::USER_AGENT, USER_AGENT)
                .header(header::ACCEPT, accept)
                .body(Full::new(Bytes::from(form.unwrap_or_default().to_owned())))
                .map_err(|_| Kind::Down)?;
            let response = outbound::send(request, time).await.map_err(|_| Kind::Down)?;
            let (head, body) = response.into_parts();
            if matches!(head.status.as_u16(), 301 | 302 | 303 | 307 | 308)
                && let Some(to) = head.headers.get(header::LOCATION).and_then(|to| to.to_str().ok())
            {
                let next = url.join(to).map_err(|_| Kind::Down)?;
                if next.origin() != url.origin() {
                    return Err(Kind::Down);
                }
                url = next;
                continue;
            }
            let body = outbound::read(body, MOST_BODY, time).await.map_err(|_| Kind::Down)?;
            let body = String::from_utf8_lossy(&body).into_owned();
            return Ok(Answer { status: head.status.as_u16(), headers: head.headers, body });
        }
        Err(Kind::Down)
    };
    tokio::time::timeout(time, whole).await.unwrap_or(Err(Kind::Timeout))
}

/// `sourceFetch` for OpenAlex: the body of a 2xx, None for a 404.
async fn source_fetch(
    app: &App,
    url: &url::Url,
    kind: Asked,
    max_wait: u64,
    has_key: bool,
    held: &mut Reservation,
) -> Result<Option<String>, SourceError> {
    if let Some(until) = resting_until(app, "openalex").await {
        return Err(SourceError::new(Kind::Cooling, 0, Some(until)));
    }
    let retries = 1;
    let mut attempt = 0;
    loop {
        take_slot(app, has_key, max_wait).await?;
        let answer = match fetch_once(url).await {
            Ok(answer) => answer,
            Err(failed) => {
                record_failure(app, "openalex", failed, None).await;
                if failed == Kind::Down && attempt < retries {
                    tokio::time::sleep(Duration::from_millis(400 << attempt)).await;
                    attempt += 1;
                    continue;
                }
                return Err(SourceError::new(failed, 0, None));
            }
        };
        let Answer { status, headers, body } = answer;
        let rates = Rates::read(&headers);
        note(app, kind, status, &rates, &body, held).await;
        match status {
            200..300 => {
                record_ok(app, "openalex").await;
                return Ok(Some(body));
            }
            404 => return Ok(None),
            429 => {
                if is_budget_refusal(status, &rates, &body) {
                    return Err(SourceError::new(Kind::Budget, status, None));
                }
                if matches!(refusal(&body), "wide_or_filter" | "broad_boolean_query" | "semantic_search") {
                    return Err(SourceError::new(Kind::BadRequest, status, None));
                }
                let after = rates.retry_after.filter(|after| *after >= 0.0).map(|after| (after * 1000.0) as i64);
                if attempt < retries
                    && let Some(after) = after.filter(|after| *after <= 2_000)
                {
                    tokio::time::sleep(Duration::from_millis(after.max(250) as u64)).await;
                    attempt += 1;
                    continue;
                }
                record_failure(app, "openalex", Kind::RateLimit, after).await;
                return Err(SourceError::new(Kind::RateLimit, status, Some(now() + after.unwrap_or(5_000))));
            }
            500.. => {
                record_failure(app, "openalex", Kind::Down, None).await;
                if attempt < retries {
                    tokio::time::sleep(Duration::from_millis(400 << attempt)).await;
                    attempt += 1;
                    continue;
                }
                return Err(SourceError::new(Kind::Down, status, None));
            }
            _ => return Err(SourceError::new(Kind::BadRequest, status, None)),
        }
    }
}

/// The address `oaGet` asks, or a refusal of a path that would not arrive as written.
pub(crate) fn address(
    base: &str,
    path: &str,
    params: &[(&str, String)],
    key: Option<&str>,
) -> Result<url::Url, SourceError> {
    let refused = || SourceError::new(Kind::BadRequest, 0, None);
    let base = url::Url::parse(base).map_err(|_| refused())?;
    let mut url = base.join(path).map_err(|_| refused())?;
    if url.origin() != base.origin() || url.path() != path || url.query().is_some() || url.fragment().is_some() {
        return Err(refused());
    }
    let mut params = params.iter().filter(|(_, value)| !value.is_empty()).peekable();
    if params.peek().is_some() || key.is_some() {
        let mut query = url.query_pairs_mut();
        for (name, value) in params {
            query.append_pair(name, value);
        }
        if let Some(key) = key {
            query.append_pair("api_key", key);
        }
    }
    Ok(url)
}

/// `oaGet`: a path through the credit gate. None for a 404.
pub async fn oa_get<T: serde::de::DeserializeOwned>(
    app: &App,
    path: &str,
    params: &[(&str, String)],
    lane: Lane,
    kind: Asked,
    max_wait: u64,
) -> Result<Option<T>, SourceError> {
    oa_get_from(app, BASE, path, params, lane, kind, max_wait).await
}

async fn oa_get_from<T: serde::de::DeserializeOwned>(
    app: &App,
    base: &str,
    path: &str,
    params: &[(&str, String)],
    lane: Lane,
    kind: Asked,
    max_wait: u64,
) -> Result<Option<T>, SourceError> {
    let key = std::env::var("OPENALEX_API_KEY").ok().filter(|key| !key.is_empty());
    let url = address(base, path, params, key.as_deref())?;
    let again = if kind.free() { repriced(app, kind).await } else { None };
    let price = again.unwrap_or(kind.price());
    let lane = if again.is_some() && lane == Lane::Free { Lane::Enrich } else { lane };
    let mut held = reserve(app, lane, price).await?;
    match source_fetch(app, &url, kind, max_wait, key.is_some(), &mut held).await {
        Ok(Some(body)) => serde_json::from_str(&body).map(Some).map_err(|_| SourceError::new(Kind::Down, 200, None)),
        Ok(None) => Ok(None),
        Err(error) => {
            // A request that timed out may still have been charged, so its reservation stands.
            if !(error.kind == Kind::Timeout && error.status == 0) {
                release(app, &mut held).await;
            }
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_arrives_as_written_or_not_at_all() {
        for path in ["//elsewhere.test/x", "/works/../authors", "/works?x=1", "/works#x"] {
            assert!(address(BASE, path, &[], None).is_err(), "{path}");
        }
        let url = address(BASE, "/works", &[("q", "a b&c".into()), ("none", String::new())], Some("k")).unwrap();
        assert_eq!(url.as_str(), "https://api.openalex.org/works?q=a+b%26c&api_key=k");
    }

    #[test]
    fn a_source_error_comes_back_out_of_a_fail() {
        for error in [SourceError::new(Kind::Budget, 429, Some(5)), SourceError::new(Kind::RateLimit, 0, None)] {
            assert_eq!(SourceError::of(&error.clone().into()), Some(error));
        }
        assert_eq!(SourceError::of(&Fail::broke("db")), None);
    }

    #[test]
    fn the_gate_keeps_nodes_floors() {
        let at = 1_800_000_000_000;
        let mut day = Snapshot::empty(at);
        assert!(day.admit(Lane::Page, 1.0, at).is_ok());
        day.spent = 951.0;
        assert!(day.admit(Lane::Page, 1.0, at).is_err());
        assert!(day.admit(Lane::Free, 0.0, at).is_ok());
        day.out = Some(Out { until: (at + 10) as f64, scope: Scope::All });
        assert_eq!(day.admit(Lane::Free, 0.0, at), Err(at + 10));
        assert_eq!(reserve_limits(Lane::Page, 1000.0), [950.0, -1.0, -1.0]);
        assert_eq!(day_key(0), "19700101");
        assert_eq!(day_key(at), "20270115");
    }

    #[test]
    fn a_refusal_for_the_day_is_told_apart() {
        let none = Rates::default();
        assert!(is_budget_refusal(429, &none, r#"{"reason":"daily_budget"}"#));
        assert!(!is_budget_refusal(429, &none, "requests_per_second"));
        assert!(is_budget_refusal(429, &Rates { remaining: Some(0.0), required: Some(1.0), ..none }, ""));
    }

    /// A stand-in for OpenAlex on this machine.
    #[tokio::test]
    async fn asks_and_reads_the_answer_of_a_local_stand_in() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let answers = [
                "301 Moved\r\nlocation: /works/W2",
                "200 OK",
                "404 Not Found",
                "302 Found\r\nlocation: http://elsewhere.test/",
                "302 Found\r\nlocation: http://elsewhere.test/",
            ];
            for head in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut read = [0; 2048];
                let _ = socket.read(&mut read).await;
                let answer = format!("HTTP/1.1 {head}\r\ncontent-length: 7\r\nconnection: close\r\n\r\n{{\"a\":1}}");
                let _ = socket.write_all(answer.as_bytes()).await;
            }
        });
        let url = url::Url::parse(&format!("{base}/works/W1")).unwrap();
        assert_eq!(fetch_once(&url).await.ok().map(|a| (a.status, a.body)), Some((200, "{\"a\":1}".into())));
        assert_eq!(fetch_once(&url).await.ok().map(|a| a.status), Some(404));
        // A redirect to another host is not followed.
        assert!(matches!(fetch_once(&url).await, Err(Kind::Down)));
    }
}
