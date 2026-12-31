//! What the admin performance page reads (`lib/perf/process-metrics.ts`): requests, queries, cache hits and errors of
//! this process, written to Redis every ten seconds beside those of the Node workers. Numbers only, all bounded.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::js::At;
use crate::redis::Redis;

const BOUNDS: [f64; 14] =
    [1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10_000.0, 30_000.0];
const SLOW_MS: f64 = 250.0;
const RING: usize = 50;
const MINUTES: usize = 60;

#[derive(Clone, Default)]
struct Times {
    counts: [u64; BOUNDS.len() + 1],
    count: u64,
    sum: f64,
    max: f64,
}

impl Times {
    fn add(&mut self, ms: f64) {
        self.counts[BOUNDS.iter().position(|bound| ms <= *bound).unwrap_or(BOUNDS.len())] += 1;
        self.count += 1;
        self.sum += ms;
        self.max = self.max.max(ms);
    }

    fn at(&self, percent: f64) -> f64 {
        let rank = percent / 100.0 * self.count as f64;
        let mut before = 0.0;
        for (i, count) in self.counts.iter().enumerate().filter(|(_, count)| **count > 0) {
            let count = *count as f64;
            if before + count >= rank {
                let low = if i == 0 { 0.0 } else { BOUNDS[i - 1] };
                let high = BOUNDS.get(i).copied().unwrap_or(self.max.max(low));
                return (low + (high - low) * ((rank - before) / count).clamp(0.0, 1.0)).min(self.max);
            }
            before += count;
        }
        self.max
    }

    fn mean(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.sum / self.count as f64 }
    }
}

#[derive(Default)]
struct Route {
    times: Times,
    s4xx: u64,
    s5xx: u64,
    queries: u64,
}

#[derive(Default)]
struct Minute {
    times: Times,
    s4xx: u64,
    s5xx: u64,
    queries: u64,
    query_ms: f64,
    slow: u64,
}

#[derive(Default)]
struct All {
    times: Times,
    /// By the first digit of the status.
    statuses: [u64; 6],
    limited: u64,
    routes: HashMap<(&'static str, &'static str), Route>,
    ops: HashMap<&'static str, (Times, u64)>,
    slow_queries: VecDeque<Value>,
    slow: u64,
    errors: VecDeque<Value>,
    cache: HashMap<String, [u64; 4]>,
    minute: Minute,
    minutes: VecDeque<Value>,
}

static ALL: LazyLock<Mutex<All>> = LazyLock::new(Mutex::default);
static STARTED: LazyLock<(At, Instant)> = LazyLock::new(|| (At::now(), Instant::now()));

fn all() -> MutexGuard<'static, All> {
    ALL.lock().unwrap_or_else(PoisonError::into_inner)
}

tokio::task_local! {
    /// The queries of the request that is being answered.
    static QUERIES: Cell<u64>;
    static ROUTE: &'static str;
}

/// Runs `work` as the answer to one request, counting what it asks the database.
pub async fn counted<T>(route: &'static str, work: impl Future<Output = T>) -> (T, u64) {
    let work = async { (work.await, QUERIES.with(Cell::get)) };
    QUERIES.scope(Cell::new(0), ROUTE.scope(route, work)).await
}

pub fn request(method: &'static str, route: &'static str, status: u16, took: Duration, queries: u64) {
    let ms = took.as_secs_f64() * 1000.0;
    let mut all = all();
    all.times.add(ms);
    let class = usize::from(status / 100).min(5);
    all.statuses[class] += 1;
    all.limited += u64::from(status == 429);
    let row = all.routes.entry((method, route)).or_default();
    row.times.add(ms);
    row.queries += queries;
    row.s4xx += u64::from(class == 4);
    row.s5xx += u64::from(class == 5);
    all.minute.times.add(ms);
    all.minute.s4xx += u64::from(class == 4);
    all.minute.s5xx += u64::from(class == 5);
}

pub fn query(name: &'static str, took: Duration, ok: bool) {
    let _ = QUERIES.try_with(|count| count.set(count.get() + 1));
    let ms = took.as_secs_f64() * 1000.0;
    let mut all = all();
    let op = all.ops.entry(name).or_default();
    op.0.add(ms);
    op.1 += u64::from(!ok);
    all.minute.queries += 1;
    all.minute.query_ms += ms;
    if ms >= SLOW_MS {
        all.slow += 1;
        all.minute.slow += 1;
        let route = ROUTE.try_with(|route| *route).unwrap_or_default();
        push(
            &mut all.slow_queries,
            json!({ "op": name, "ms": (ms * 10.0).round() / 10.0, "route": route, "at": At::now().0 }),
            RING,
        );
    }
}

/// `kind` is `l1_hit`, `l2_hit`, `miss` or `stale`. A key counts under its part before the first colon.
pub fn cache(kind: &str, key: &str) {
    let at = match kind {
        "l1_hit" => 0,
        "l2_hit" => 1,
        "miss" => 2,
        _ => 3,
    };
    let space = key.split(':').next().unwrap_or("_");
    let mut all = all();
    let space = if all.cache.len() < 100 || all.cache.contains_key(space) { space } else { "_other" };
    match all.cache.get_mut(space) {
        Some(row) => row[at] += 1,
        None => {
            let mut row = [0; 4];
            row[at] = 1;
            all.cache.insert(space.to_owned(), row);
        }
    }
}

/// A fault, for the page's list and for the log. The reader is never told.
pub fn error(route: &str, why: &str, trace: Option<&str>) {
    eprintln!("[api] {route} failed: {why}");
    let why: String = why.chars().take(300).collect();
    let entry = json!({ "at": At::now().0, "route": route, "status": 500, "message": why, "traceId": trace });
    push(&mut all().errors, entry, RING);
}

fn push(ring: &mut VecDeque<Value>, entry: Value, most: usize) {
    if ring.len() == most {
        ring.pop_front();
    }
    ring.push_back(entry);
}

fn newest(ring: &VecDeque<Value>) -> Vec<&Value> {
    ring.iter().rev().collect()
}

/// Bytes this process holds in memory.
fn resident() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm").ok();
    pages.and_then(|text| text.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0) * 4096
}

fn roll(all: &mut All, minute: i64) {
    let m = std::mem::take(&mut all.minute);
    let average = if m.queries == 0 { 0.0 } else { m.query_ms / m.queries as f64 };
    let entry = json!({
        "t": minute, "requests": m.times.count, "s4xx": m.s4xx, "s5xx": m.s5xx,
        "p50": m.times.at(50.0), "p95": m.times.at(95.0),
        "eventLoopP99": 0, "elu": 0, "cpu": 0, "rss": resident(), "heapUsed": 0,
        "dbQueries": m.queries, "dbMs": m.query_ms, "dbAvgMs": average, "slowQueries": m.slow, "lat": m.times.counts,
    });
    push(&mut all.minutes, entry, MINUTES);
}

/// A `ProcessSnapshot`. What only a Node process has is 0 or empty.
pub fn snapshot(pool: [usize; 4]) -> Value {
    let all = all();
    let kinds = |row: [u64; 4]| json!({ "l1_hit": row[0], "l2_hit": row[1], "miss": row[2], "stale": row[3] });
    let mut routes: Vec<_> = all.routes.iter().collect();
    routes.sort_by(|a, b| b.1.times.sum.total_cmp(&a.1.times.sum));
    let routes: Vec<_> = routes
        .into_iter()
        .map(|((method, route), row)| {
            let (times, per) = (&row.times, row.times.count.max(1) as f64);
            json!({
                "route": route, "method": method, "count": times.count, "errors5xx": row.s5xx, "errors4xx": row.s4xx,
                "avgMs": times.mean(), "p50": times.at(50.0), "p95": times.at(95.0), "p99": times.at(99.0),
                "maxMs": times.max, "sumMs": times.sum, "queries": row.queries,
                "avgQueries": row.queries as f64 / per, "buckets": times.counts,
            })
        })
        .collect();
    let ops: Vec<_> = all
        .ops
        .iter()
        .map(|(op, (times, errors))| {
            json!({
                "op": op, "count": times.count, "errors": errors, "avgMs": times.mean(), "p95": times.at(95.0),
                "maxMs": times.max, "totalMs": times.sum, "buckets": times.counts,
            })
        })
        .collect();
    let (count, errors, ms) = all
        .ops
        .values()
        .fold((0, 0, 0.0), |sum, (times, errors)| (sum.0 + times.count, sum.1 + errors, sum.2 + times.sum));
    let total = all.cache.values().fold([0; 4], |sum: [u64; 4], row| std::array::from_fn(|i| sum[i] + row[i]));
    let spaces: serde_json::Map<_, _> = all.cache.iter().map(|(name, row)| (name.clone(), kinds(*row))).collect();
    let quiet = json!({ "p50": 0, "p90": 0, "p99": 0, "max": 0, "mean": 0 });
    json!({
        "schema": 1, "generatedAt": At::now().0, "service": "web-rs", "pid": std::process::id(), "hostname": hostname(),
        "nodeVersion": "rust", "startedAt": STARTED.0.0, "uptimeSec": STARTED.1.elapsed().as_secs(),
        "clusterWorkerId": null,
        "cpu": { "percent": 0, "userPercent": 0, "systemPercent": 0, "lastMinutePercent": null, "userMsTotal": 0, "systemMsTotal": 0 },
        "memory": {
            "rss": resident(), "heapUsed": 0, "heapTotal": 0, "external": 0, "arrayBuffers": 0, "heapLimit": 0,
            "mallocedMemory": 0, "detachedContexts": 0, "heapSpaces": [],
        },
        "eventLoop": { "current": quiet, "lastMinute": null, "eluRecent": 0, "eluLastMinute": null },
        "gc": { "total": { "count": 0, "pauseMs": 0, "byKind": {} }, "lastMinute": null },
        "handles": {}, "os": { "loadavg": [0, 0, 0], "cpus": 0, "totalmem": 0, "freemem": 0 }, "cgroup": null,
        "requests": {
            "count": all.times.count, "s2xx": all.statuses[2], "s3xx": all.statuses[3], "s4xx": all.statuses[4],
            "s5xx": all.statuses[5], "s429": all.limited, "sumMs": all.times.sum, "avgMs": all.times.mean(),
            "p50": all.times.at(50.0), "p95": all.times.at(95.0), "p99": all.times.at(99.0), "maxMs": all.times.max,
            "queries": count, "buckets": all.times.counts,
        },
        "routes": routes, "timeseries": all.minutes,
        "db": {
            "totals": { "count": count, "errors": errors, "totalMs": ms, "avgMs": ms / count.max(1) as f64, "slow": all.slow },
            "ops": ops, "slowQueries": newest(&all.slow_queries), "slowThresholdMs": SLOW_MS,
        },
        "cache": { "total": kinds(total), "namespaces": spaces },
        "counters": { "ratelimit.rejected": all.limited },
        "gauges": { "db.pool.total": pool[0], "db.pool.idle": pool[1], "db.pool.waiting": pool[2], "db.pool.max": pool[3] },
        "timings": {}, "errors": newest(&all.errors),
    })
}

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|name| name.trim().to_owned()).unwrap_or_default()
}

/// Closes a minute at each minute's end, and publishes every ten seconds while there is a Redis.
pub async fn publish(redis: Option<std::sync::Arc<Redis>>, pool: impl Fn() -> [usize; 4] + Send) {
    LazyLock::force(&STARTED);
    let key = format!("perf:proc:web-rs:{}:{}", hostname(), std::process::id());
    let mut minute = At::now().0 / 60_000;
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let now = At::now().0 / 60_000;
        if now != minute {
            roll(&mut all(), minute * 60_000);
            minute = now;
        }
        if let Some(redis) = &redis {
            let snapshot = snapshot(pool());
            redis.set(&key, snapshot.to_string().as_bytes(), Duration::from_secs(30)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percentile_is_read_as_node_reads_it() {
        let mut times = Times::default();
        for ms in [0.5, 3.0, 3.0, 40.0] {
            times.add(ms);
        }
        assert_eq!((times.at(25.0), times.at(75.0), times.at(100.0)), (1.0, 5.0, 40.0));
    }

    #[tokio::test]
    async fn a_requests_queries_are_its_own() {
        let ((), count) = counted("/x", async {
            query("t.one", Duration::from_millis(1), true);
            query("t.one", Duration::from_millis(300), false);
        })
        .await;
        assert_eq!(count, 2);
        let seen = snapshot([1, 1, 0, 10]);
        assert_eq!(seen["db"]["slowQueries"][0]["route"], "/x");
    }
}
