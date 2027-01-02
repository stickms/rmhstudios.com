//! What /api/admin/perf answers, and the headline figures worked out from it (`lib/perf/derive.ts`, `histogram.ts`).

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct Overview {
    pub processes: Vec<Process>,
    pub cluster: Cluster,
    #[serde(default)]
    pub hubs: Vec<Hub>,
    pub redis: Redis,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Hub {
    Down { service: String, error: String },
    Up(Box<Process>),
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Redis {
    pub enabled: bool,
    pub distinct: bool,
    pub cache: Option<Plane>,
    pub state: Option<Plane>,
}

#[derive(Deserialize)]
pub(super) struct Plane {
    pub ping: Option<f64>,
    pub info: Option<BTreeMap<String, Value>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Requests {
    pub count: f64,
    pub s4xx: f64,
    pub s5xx: f64,
    pub s429: f64,
    pub p95: f64,
    pub max_ms: f64,
    pub buckets: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RouteRow {
    pub route: String,
    pub method: String,
    pub count: f64,
    pub errors5xx: f64,
    pub errors4xx: f64,
    pub avg_ms: f64,
    pub p95: f64,
    pub p99: f64,
    pub max_ms: f64,
    pub sum_ms: f64,
    pub avg_queries: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Minute {
    pub requests: f64,
    pub s4xx: f64,
    pub s5xx: f64,
    pub p95: f64,
    pub event_loop_p99: f64,
    pub cpu: f64,
    pub heap_used: f64,
    pub db_queries: f64,
    pub db_ms: f64,
    pub lat: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Totals {
    pub count: f64,
    pub errors: f64,
    pub avg_ms: f64,
    pub slow: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Op {
    pub op: String,
    pub count: f64,
    pub errors: f64,
    pub avg_ms: f64,
    pub p95: f64,
    pub max_ms: f64,
    pub total_ms: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Slow {
    pub op: String,
    pub ms: f64,
    pub route: String,
    pub at: f64,
    pub service: Option<String>,
    pub pid: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Db {
    pub totals: Totals,
    pub ops: Vec<Op>,
    pub slow_queries: Vec<Slow>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Memory {
    pub rss: f64,
    pub heap_used: f64,
    pub heap_limit: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Cgroup {
    pub version: u8,
    pub memory_max: Option<f64>,
    pub memory_current: Option<f64>,
    pub memory_anon: Option<f64>,
    pub memory_file: Option<f64>,
    pub oom: Option<f64>,
    pub oom_kill: Option<f64>,
    pub cpu_cores: Option<f64>,
    pub nr_periods: Option<f64>,
    pub nr_throttled: Option<f64>,
    pub throttled_usec: Option<f64>,
    pub throttled_pct_last_minute: Option<f64>,
    pub cpu_cores_used_last_minute: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct CacheTotal {
    pub l1_hit: f64,
    pub l2_hit: f64,
    pub miss: f64,
    pub stale: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Cache {
    pub total: CacheTotal,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Cpu {
    pub percent: f64,
}

#[derive(Deserialize)]
pub(super) struct Cluster {
    #[serde(default)]
    pub processes: u64,
    pub requests: Requests,
    #[serde(default)]
    pub routes: Vec<RouteRow>,
    #[serde(default)]
    pub timeseries: Vec<Minute>,
    #[serde(default)]
    pub db: Db,
    #[serde(default)]
    pub cache: Cache,
    #[serde(default)]
    pub gauges: BTreeMap<String, Option<f64>>,
    #[serde(default)]
    pub memory: Memory,
    #[serde(default)]
    pub cpu: Cpu,
    pub cgroup: Option<Cgroup>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Loop {
    pub p99: f64,
    pub max: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct EventLoop {
    pub current: Loop,
    pub elu_recent: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Gc {
    pub count: f64,
    pub pause_ms: f64,
    pub by_kind: BTreeMap<String, GcKind>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct GcKind {
    pub count: f64,
    pub pause_ms: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct GcBoth {
    pub total: Gc,
    pub last_minute: Option<Gc>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Os {
    pub loadavg: Vec<f64>,
    pub cpus: f64,
    pub totalmem: f64,
    pub freemem: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Error {
    pub at: f64,
    pub route: String,
    pub status: u16,
    pub message: String,
    #[serde(rename = "traceId")]
    pub trace_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Process {
    pub service: String,
    pub pid: u64,
    pub hostname: String,
    pub uptime_sec: f64,
    pub cluster_worker_id: Option<Value>,
    pub cpu: Cpu,
    pub memory: Memory,
    pub event_loop: EventLoop,
    pub gc: GcBoth,
    pub handles: BTreeMap<String, f64>,
    pub gauges: BTreeMap<String, Option<f64>>,
    pub counters: BTreeMap<String, f64>,
    pub os: Os,
    pub cgroup: Option<Cgroup>,
    pub requests: Requests,
    pub errors: Vec<Error>,
}

pub(super) fn snapshots(o: &Overview) -> Vec<&Process> {
    let up = o.hubs.iter().filter_map(|h| match h {
        Hub::Up(p) => Some(&**p),
        Hub::Down { .. } => None,
    });
    o.processes.iter().chain(up).collect()
}

// ── The headline figures ──

const BOUNDS: [f64; 14] =
    [1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10_000.0, 30_000.0];
const RECENT: usize = 5;

pub(super) const P95_MS: (f64, f64) = (1000.0, 2500.0);
pub(super) const ERROR_PCT: (f64, f64) = (1.0, 5.0);
pub(super) const LOOP_MS: (f64, f64) = (100.0, 500.0);
pub(super) const ELU: (f64, f64) = (0.8, 0.95);
pub(super) const THROTTLED: (f64, f64) = (10.0, 30.0);
pub(super) const HEAP_PCT: (f64, f64) = (80.0, 92.0);
pub(super) const CGROUP_PCT: (f64, f64) = (85.0, 95.0);
pub(super) const CPU_QUOTA: (f64, f64) = (80.0, 95.0);
pub(super) const WAITING: (f64, f64) = (0.0, 5.0);
pub(super) const DB_MS: (f64, f64) = (50.0, 200.0);

fn percentile(counts: &[f64], max: f64, p: f64) -> Option<f64> {
    let total: f64 = counts.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let rank = p / 100.0 * total;
    let mut before = 0.0;
    for (i, c) in counts.iter().enumerate().filter(|(_, c)| **c > 0.0) {
        if before + c >= rank {
            let lo = if i == 0 { 0.0 } else { BOUNDS.get(i - 1).copied().unwrap_or(30_000.0) };
            let hi = BOUNDS.get(i).copied().unwrap_or_else(|| max.max(lo));
            let cap = if max > 0.0 { max } else { f64::INFINITY };
            return Some((lo + (hi - lo) * ((rank - before) / c).clamp(0.0, 1.0)).min(cap));
        }
        before += c;
    }
    Some(max)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub(super) struct Figures {
    pub req_per_min: Option<f64>,
    pub error5: Option<f64>,
    pub error4: Option<f64>,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub loop_p99: Option<f64>,
    pub elu: Option<f64>,
    pub cpu: Option<f64>,
    pub heap: Option<f64>,
    pub cgroup_mem: Option<f64>,
    pub db_avg: Option<f64>,
    pub cache_hit: Option<f64>,
    /// How many of the last minutes the recent figures are of; 0 is since boot.
    pub window: usize,
}

pub(super) fn figures(o: &Overview) -> Figures {
    let c = &o.cluster;
    let recent = &c.timeseries[c.timeseries.len().saturating_sub(RECENT)..];
    let sum = |of: fn(&Minute) -> f64| recent.iter().map(of).sum::<f64>();
    let mut merged = vec![0.0; BOUNDS.len() + 1];
    for minute in recent {
        for (at, n) in merged.iter_mut().zip(&minute.lat) {
            *at += n;
        }
    }
    let fresh = merged.iter().sum::<f64>() > 0.0;
    let (lat, max) = if fresh { (merged, 0.0) } else { (c.requests.buckets.clone(), c.requests.max_ms) };
    let (five, four, of) = if fresh {
        (sum(|m| m.s5xx), sum(|m| m.s4xx), sum(|m| m.requests))
    } else {
        (c.requests.s5xx, c.requests.s4xx, c.requests.count)
    };
    let pct = |n: f64| (of > 0.0).then(|| round1(n / of * 100.0));
    let snaps = snapshots(o);
    let worst = |of: fn(&Process) -> f64| snaps.iter().map(|s| of(s)).reduce(f64::max);
    let (queries, db_ms) = (sum(|m| m.db_queries), sum(|m| m.db_ms));
    let db_avg =
        if queries > 0.0 { Some(db_ms / queries) } else { (c.db.totals.count > 0.0).then_some(c.db.totals.avg_ms) };
    let hits = c.cache.total.l1_hit + c.cache.total.l2_hit + c.cache.total.stale;
    let lookups = hits + c.cache.total.miss;
    let at = |p: f64| percentile(&lat, max, p).map(round1);
    Figures {
        req_per_min: recent.last().map(|m| m.requests),
        error5: pct(five),
        error4: pct(four),
        p50: at(50.0),
        p95: at(95.0),
        p99: at(99.0),
        loop_p99: worst(|s| s.event_loop.current.p99),
        elu: worst(|s| s.event_loop.elu_recent),
        cpu: (c.processes > 0).then_some(c.cpu.percent),
        heap: (c.memory.heap_limit > 0.0).then_some(c.memory.heap_used / c.memory.heap_limit * 100.0),
        cgroup_mem: c.cgroup.as_ref().and_then(|g| match (g.memory_current, g.memory_max) {
            (Some(now), Some(max)) if max > 0.0 => Some(now / max * 100.0),
            _ => None,
        }),
        db_avg: db_avg.map(|v| (v * 100.0).round() / 100.0),
        cache_hit: (lookups > 0.0).then(|| round1(hits / lookups * 100.0)),
        window: if fresh { recent.len() } else { 0 },
    }
}
