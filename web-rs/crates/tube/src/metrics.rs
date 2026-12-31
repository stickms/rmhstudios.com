//! `GET /internal/metrics`, in the shape the admin performance page reads (`lib/perf/process-metrics.ts`). What only a
//! Node process has is zero or empty.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

#[derive(Default)]
pub struct Counters {
    counts: Mutex<HashMap<String, u64>>,
}

impl Counters {
    pub fn count(&self, name: &str) {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        // Names a client chooses must not grow without end.
        if counts.len() < 100 || counts.contains_key(name) {
            *counts.entry(name.to_owned()).or_default() += 1;
        }
    }

    /// `ws.in.<the event's prefix>`.
    pub fn inbound(&self, event: &str) {
        let prefix = event.split(':').next().unwrap_or("");
        let tame = (1..=24).contains(&prefix.len())
            && event.len() <= 64
            && prefix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        self.count(&format!("ws.in.{}", if tame { prefix } else { "_unknown" }));
    }

    fn all(&self) -> HashMap<String, u64> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

pub fn snapshot(counters: &Counters, connected: usize, rooms: usize, pool: [usize; 4], uptime: u64) -> Value {
    let now = crate::js::now();
    let quiet = json!({ "p50": 0, "p90": 0, "p99": 0, "max": 0, "mean": 0 });
    let none = json!({ "l1_hit": 0, "l2_hit": 0, "miss": 0, "stale": 0 });
    let resident = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|text| text.split(' ').nth(1)?.parse::<u64>().ok())
        .unwrap_or(0)
        * 4096;
    json!({
        "schema": 1, "generatedAt": now, "service": "rmhtube", "pid": std::process::id(),
        "hostname": std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim(),
        "nodeVersion": "rust", "startedAt": now - uptime as i64 * 1000, "uptimeSec": uptime, "clusterWorkerId": null,
        "cpu": { "percent": 0, "userPercent": 0, "systemPercent": 0, "lastMinutePercent": null, "userMsTotal": 0, "systemMsTotal": 0 },
        "memory": {
            "rss": resident, "heapUsed": 0, "heapTotal": 0, "external": 0, "arrayBuffers": 0, "heapLimit": 0,
            "mallocedMemory": 0, "detachedContexts": 0, "heapSpaces": [],
        },
        "eventLoop": { "current": quiet, "lastMinute": null, "eluRecent": 0, "eluLastMinute": null },
        "gc": { "total": { "count": 0, "pauseMs": 0, "byKind": {} }, "lastMinute": null },
        "handles": {}, "os": { "loadavg": [0, 0, 0], "cpus": 0, "totalmem": 0, "freemem": 0 }, "cgroup": null,
        "requests": {
            "count": 0, "s2xx": 0, "s3xx": 0, "s4xx": 0, "s5xx": 0, "s429": 0, "sumMs": 0, "avgMs": 0,
            "p50": 0, "p95": 0, "p99": 0, "maxMs": 0, "queries": 0, "buckets": [],
        },
        "routes": [], "timeseries": [],
        "db": {
            "totals": { "count": 0, "errors": 0, "totalMs": 0, "avgMs": 0, "slow": 0 },
            "ops": [], "slowQueries": [], "slowThresholdMs": 250,
        },
        "cache": { "total": none, "namespaces": {} },
        "counters": counters.all(),
        "gauges": {
            "ws.connected": connected, "ws.rooms": rooms,
            "db.pool.total": pool[0], "db.pool.idle": pool[1], "db.pool.waiting": pool[2], "db.pool.max": pool[3],
        },
        "timings": {}, "errors": [],
    })
}
