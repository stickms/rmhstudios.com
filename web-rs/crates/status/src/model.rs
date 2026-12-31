//! The stored and served shapes. The JSON names, their order and what is left out when empty are go-services', so that
//! either service reads what the other wrote.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A field Go reads as its zero value when the file says `null` or nothing.
pub fn nz<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// A nil slice.
pub fn null_if_empty<S: Serializer, T: Serialize>(v: &[T], s: S) -> Result<S::Ok, S::Error> {
    if v.is_empty() { s.serialize_none() } else { s.collect_seq(v) }
}

pub fn zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Status {
    /// Go's empty string.
    #[default]
    Unset,
    Up,
    Degraded,
    Down,
    Unknown,
    Maintenance,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Unset => "",
            Status::Up => "up",
            Status::Degraded => "degraded",
            Status::Down => "down",
            Status::Unknown => "unknown",
            Status::Maintenance => "maintenance",
        }
    }
    pub fn is_unset(&self) -> bool {
        *self == Status::Unset
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(self.as_str())
    }
}

impl Serialize for Status {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Option::<String>::deserialize(d)?.as_deref() {
            None | Some("") => Status::Unset,
            Some("up") => Status::Up,
            Some("degraded") => Status::Degraded,
            Some("down") => Status::Down,
            Some("maintenance") => Status::Maintenance,
            Some(_) => Status::Unknown,
        })
    }
}

/// Upper edges (ms) of the latency histogram; the last bin is open.
pub const LATENCY_BOUNDS: [i64; 13] = [10, 25, 50, 100, 200, 300, 500, 750, 1000, 1500, 2500, 4000, 6000];

fn latency_bin(ms: i64) -> usize {
    LATENCY_BOUNDS.iter().position(|&b| ms <= b).unwrap_or(LATENCY_BOUNDS.len())
}

/// A time-boxed uptime counter.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Bucket {
    #[serde(deserialize_with = "nz")]
    pub t: i64,
    #[serde(deserialize_with = "nz")]
    pub up: i64,
    #[serde(deserialize_with = "nz")]
    pub degraded: i64,
    #[serde(deserialize_with = "nz")]
    pub down: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub maint: i64,
    #[serde(rename = "latN", deserialize_with = "nz", skip_serializing_if = "zero")]
    pub lat_n: i64,
    #[serde(rename = "latSum", deserialize_with = "nz", skip_serializing_if = "zero")]
    pub lat_sum: i64,
    #[serde(rename = "latMin", deserialize_with = "nz", skip_serializing_if = "zero")]
    pub lat_min: i64,
    #[serde(rename = "latMax", deserialize_with = "nz", skip_serializing_if = "zero")]
    pub lat_max: i64,
    #[serde(rename = "latHist", deserialize_with = "nz", skip_serializing_if = "Vec::is_empty")]
    pub lat_hist: Vec<i64>,
}

impl Bucket {
    /// Checks that count toward uptime.
    pub fn total(&self) -> i64 {
        self.up + self.degraded + self.down
    }

    pub fn failed(&self) -> i64 {
        self.degraded + self.down
    }

    fn full_hist(&mut self) {
        if self.lat_hist.len() != LATENCY_BOUNDS.len() + 1 {
            self.lat_hist.resize(LATENCY_BOUNDS.len() + 1, 0);
        }
    }

    pub fn add_latency(&mut self, ms: i64) {
        if self.lat_n == 0 || ms < self.lat_min {
            self.lat_min = ms;
        }
        if ms > self.lat_max {
            self.lat_max = ms;
        }
        self.lat_n += 1;
        self.lat_sum += ms;
        self.full_hist();
        self.lat_hist[latency_bin(ms)] += 1;
    }

    pub fn merge(&mut self, o: &Bucket) {
        self.up += o.up;
        self.degraded += o.degraded;
        self.down += o.down;
        self.maint += o.maint;
        if o.lat_n > 0 {
            if self.lat_n == 0 || o.lat_min < self.lat_min {
                self.lat_min = o.lat_min;
            }
            if o.lat_max > self.lat_max {
                self.lat_max = o.lat_max;
            }
            self.lat_n += o.lat_n;
            self.lat_sum += o.lat_sum;
            self.full_hist();
            for (mine, theirs) in self.lat_hist.iter_mut().zip(&o.lat_hist) {
                *mine += theirs;
            }
        }
    }
}

/// One raw probe result in the recent ring.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Sample {
    #[serde(deserialize_with = "nz")]
    pub t: i64,
    pub s: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub l: Option<i64>,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub c: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub e: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub d: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "std::ops::Not::not")]
    pub m: bool,
}

/// A service's running tallies.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Counters {
    #[serde(deserialize_with = "nz")]
    pub checks: i64,
    #[serde(deserialize_with = "nz")]
    pub codes: BTreeMap<String, i64>,
    #[serde(deserialize_with = "nz")]
    pub errors: BTreeMap<String, i64>,
    #[serde(deserialize_with = "nz")]
    pub blips: i64,
    #[serde(deserialize_with = "nz")]
    pub consec_up: i64,
    #[serde(deserialize_with = "nz")]
    pub consec_fail: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub fail_streak_start: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub up_streak_start: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub last_up_at: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub last_fail_at: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub last_fail_text: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub last_change_at: i64,
    #[serde(skip_serializing_if = "Status::is_unset")]
    pub last_status: Status,
    #[serde(deserialize_with = "nz", skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<i64>,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub first_seen_at: i64,
}

/// The per-service result of /api/status.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServiceStatus {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    pub status: Status,
    pub latency_ms: Option<i64>,
    pub detail: String,
    pub checked_at: String,
    pub uptime_pct: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Phases {
    pub dns: f64,
    pub connect: f64,
    pub tls: f64,
    pub ttfb: f64,
    pub total: f64,
    pub reused: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub family: String,
    #[serde(skip_serializing_if = "zero")]
    pub attempts: i64,
    #[serde(skip_serializing_if = "zero")]
    pub addrs: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TlsInfo {
    pub not_after: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub issuer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub version: String,
}

/// What a probe learned beyond the status.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProbeDetail {
    #[serde(skip_serializing_if = "zero")]
    pub code: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub proto: String,
    #[serde(skip_serializing_if = "zero")]
    pub bytes: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phases: Option<Phases>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tls: Option<TlsInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_ms: Option<i64>,
    pub kind: String,
    #[serde(skip_serializing_if = "zero")]
    pub at: i64,
}

pub mod cat {
    pub const TIMEOUT: &str = "timeout";
    pub const DNS: &str = "dns";
    pub const REFUSED: &str = "refused";
    pub const RESET: &str = "reset";
    pub const TLS: &str = "tls";
    pub const NETWORK: &str = "network";
    /// A timeout before the request was sent: the path to the front door, not the target.
    pub const STALL: &str = "connect_stall";
    pub const HTTP5XX: &str = "http_5xx";
    pub const HTTP4XX: &str = "http_4xx";
    pub const CONTENT: &str = "content";
    pub const SLOW: &str = "slow";
    pub const PROBE: &str = "probe_error";
    pub const NOT_READY: &str = "unknown";
}

pub fn category_label(c: &str) -> &str {
    match c {
        cat::TIMEOUT => "Timeout",
        cat::DNS => "DNS failure",
        cat::REFUSED => "Connection refused",
        cat::RESET => "Connection reset",
        cat::TLS => "TLS error",
        cat::NETWORK => "Network error",
        cat::STALL => "Connection stall",
        cat::HTTP5XX => "Server error (5xx)",
        cat::HTTP4XX => "Client error (4xx)",
        cat::CONTENT => "Unexpected content",
        cat::SLOW => "Over latency budget",
        cat::PROBE => "Probe error",
        cat::NOT_READY => "Not configured",
        c => c,
    }
}

/// The outcome of a probe that is not an HTTP GET.
pub struct ProbeResult {
    pub status: Status,
    pub latency_ms: Option<i64>,
    pub detail: String,
}

pub type CustomProbe =
    std::sync::Arc<dyn Fn() -> std::pin::Pin<Box<dyn Future<Output = ProbeResult> + Send>> + Send + Sync>;

/// A named endpoint to probe.
#[derive(Clone, Default)]
pub struct Target {
    pub name: String,
    pub url: String,
    pub description: String,
    pub group: String,
    /// The body must hold this.
    pub expect: String,
    /// The body must hold one of these.
    pub expect_any: Vec<String>,
    /// Over this many milliseconds a good answer is `degraded`; 0 is no budget.
    pub degraded_after: i64,
    pub fresh_conn: bool,
    pub probe: Option<CustomProbe>,
}

fn contains(hay: &[u8], needle: &str) -> bool {
    let needle = needle.as_bytes();
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

impl Target {
    pub fn expects(&self) -> bool {
        !self.expect.is_empty() || !self.expect_any.is_empty()
    }

    pub fn matches_body(&self, body: &[u8]) -> bool {
        if !self.expect.is_empty() && !contains(body, &self.expect) {
            return false;
        }
        self.expect_any.is_empty() || self.expect_any.iter().any(|w| contains(body, w))
    }
}
