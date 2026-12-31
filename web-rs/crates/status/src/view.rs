//! The one computed model of the page (view.go): every statistic the dashboard shows and every endpoint serves is
//! derived here, once.

use std::collections::HashMap;

use serde::{Serialize, Serializer};
use site_svc::gotime;

use crate::model::{
    Bucket, Counters, LATENCY_BOUNDS, ProbeDetail, Sample, ServiceStatus, Status, Target, null_if_empty,
};
use crate::prober::{DAY_MS, EPOCH, History, Prober, floor_to};
use crate::slo::{SloConfig, SloReport};
use crate::store::{Announcement, COMPLETED, IN_PROGRESS, Incident, Maintenance, SCHEDULED, Store, impact_rank};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeWindow {
    pub label: &'static str,
    /// up / (up + degraded + down): what the error budget is spent against.
    pub uptime_pct: Option<f64>,
    /// A degraded answer counted as available.
    pub availability_pct: Option<f64>,
    pub checks: i64,
    pub failed: i64,
    pub down: i64,
    pub downtime_sec: i64,
    pub partial: bool,
}

#[derive(Clone, Default, Serialize)]
pub struct LatencyStats {
    pub window: &'static str,
    pub samples: i64,
    pub avg: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub estimated: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceView {
    pub name: String,
    pub slug: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    pub status: Status,
    pub display: Status,
    pub in_maintenance: bool,
    pub latency_ms: Option<i64>,
    pub detail: String,
    pub checked_at: String,
    pub uptime_pct: Option<f64>,
    pub windows: Vec<UptimeWindow>,
    #[serde(rename = "latency1h")]
    pub latency_1h: LatencyStats,
    #[serde(rename = "latency24h")]
    pub latency_24h: LatencyStats,
    pub latency_trend_pct: Option<f64>,
    pub uptime_delta_pct: Option<f64>,
    pub apdex: Option<f64>,
    #[serde(rename = "apdexTMs")]
    pub apdex_t_ms: i64,
    #[serde(skip_serializing_if = "crate::model::zero")]
    pub budget_ms: i64,
    pub flapping: bool,
    #[serde(rename = "changes1h")]
    pub changes_1h: i64,
    pub mttr_sec: Option<i64>,
    pub mtbf_sec: Option<i64>,
    #[serde(rename = "incidents30d")]
    pub incidents_30d: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub open_incident: String,
    pub tls_days_left: Option<i64>,
    pub counters: Counters,
    pub probe: ProbeDetail,
    #[serde(serialize_with = "null_if_empty")]
    pub hourly: Vec<Bucket>,
    #[serde(serialize_with = "null_if_empty")]
    pub daily: Vec<Bucket>,
    #[serde(serialize_with = "null_if_empty")]
    pub recent: Vec<Sample>,
}

#[derive(Clone, Default, Serialize)]
pub struct GroupView {
    pub name: String,
    pub slug: String,
    pub display: Status,
    pub services: i64,
    pub healthy: i64,
    #[serde(rename = "uptime24h")]
    pub uptime_24h: Option<f64>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayRollup {
    pub t: i64,
    pub uptime_pct: Option<f64>,
    pub checks: i64,
    pub failed: i64,
    pub down: i64,
    pub incidents: i64,
}

#[derive(Clone, Default, Serialize)]
pub struct PlatformKpis {
    pub windows: Vec<UptimeWindow>,
    #[serde(rename = "avgLatency1h")]
    pub avg_latency_1h: Option<f64>,
    #[serde(rename = "p95Latency1h")]
    pub p95_latency_1h: Option<f64>,
    #[serde(rename = "checksTotal")]
    pub checks_total: i64,
    #[serde(rename = "checks24h")]
    pub checks_24h: i64,
    #[serde(rename = "incidents7d")]
    pub incidents_7d: i64,
    #[serde(rename = "incidents30d")]
    pub incidents_30d: i64,
    #[serde(rename = "openIncidents")]
    pub open_incidents: i64,
    #[serde(rename = "mttrSec")]
    pub mttr_sec: Option<i64>,
    #[serde(rename = "downtime30dSec")]
    pub downtime_30d_sec: i64,
    pub blips: i64,
    pub healthy: i64,
    pub total: i64,
    pub flapping: i64,
    #[serde(rename = "certsExpiring")]
    pub certs_expiring: i64,
    pub daily: Vec<DayRollup>,
}

/// The prober's account of itself.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfStats {
    pub started_at: String,
    pub uptime_sec: i64,
    pub cycles: i64,
    pub last_cycle_ms: f64,
    pub avg_cycle_ms: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_cycle_at: String,
    pub interval_sec: f64,
    pub timeout_sec: f64,
    pub targets: i64,
    /// The key is Go's; here it counts tasks.
    pub goroutines: i64,
    /// The key is Go's; here it is the resident set.
    #[serde(rename = "heapMB")]
    pub heap_mb: f64,
    pub go_version: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_save_at: String,
    #[serde(rename = "lastSaveError", skip_serializing_if = "String::is_empty")]
    pub last_save_err: String,
    pub persistence: bool,
    pub bucket_sec: f64,
    pub max_buckets: i64,
    pub max_days: i64,
    pub recent_cap: i64,
    #[serde(rename = "webhooks")]
    pub notifiers: i64,
    pub admin_enabled: bool,
}

fn iso_time<S: Serializer>(ms: &i64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&gotime::iso(*ms))
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(rename = "generatedAt", serialize_with = "iso_time")]
    pub now: i64,
    pub overall: Status,
    pub display: Status,
    pub indicator: String,
    pub headline: String,
    pub checked_at: String,
    #[serde(serialize_with = "null_if_empty")]
    pub services: Vec<ServiceView>,
    #[serde(serialize_with = "null_if_empty")]
    pub groups: Vec<GroupView>,
    pub kpis: PlatformKpis,
    pub slo: SloReport,
    #[serde(rename = "ongoingIncidents", serialize_with = "null_if_empty")]
    pub ongoing: Vec<Incident>,
    #[serde(rename = "recentIncidents", serialize_with = "null_if_empty")]
    pub incidents: Vec<Incident>,
    #[serde(serialize_with = "null_if_empty")]
    pub maintenance: Vec<Maintenance>,
    #[serde(serialize_with = "null_if_empty")]
    pub announcements: Vec<Announcement>,
    #[serde(rename = "self")]
    pub me: SelfStats,
    pub span: String,
    /// Times in milliseconds.
    #[serde(skip)]
    pub bucket: i64,
    #[serde(skip)]
    pub max_buckets: i64,
    #[serde(skip)]
    pub max_days: i64,
    #[serde(skip)]
    pub interval: i64,
}

impl View {
    pub fn service(&self, slug_or_name: &str) -> Option<&ServiceView> {
        self.services.iter().find(|s| s.slug == slug_or_name || s.name == slug_or_name)
    }
}

/// A service name as a part of an address.
pub fn slugify(name: &str) -> String {
    let lower = name.to_lowercase();
    let parts: Vec<&str> =
        lower.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() { "service".to_string() } else { parts.join("-") }
}

pub fn round1(f: f64) -> f64 {
    (f * 10.0).round() / 10.0
}

fn round2(f: f64) -> f64 {
    (f * 100.0).round() / 100.0
}

/// The verdict on the platform from the probes alone, as Node had it.
pub fn overall_status(snap: &[ServiceStatus]) -> Status {
    if snap.iter().any(|s| s.status == Status::Down) {
        return Status::Down;
    }
    if snap.iter().any(|s| s.status == Status::Degraded) {
        return Status::Degraded;
    }
    let mut up = false;
    for s in snap {
        if s.status == Status::Up {
            up = true;
        } else if s.status != Status::Unknown {
            return Status::Unknown;
        }
    }
    if up { Status::Up } else { Status::Unknown }
}

pub fn latest_checked_at(snap: &[ServiceStatus]) -> String {
    snap.iter().map(|s| s.checked_at.as_str()).reduce(|a, b| if b > a { b } else { a }).unwrap_or(EPOCH).to_string()
}

pub fn format_span(bucket: i64, max_buckets: i64) -> String {
    let h = ((bucket * max_buckets) as f64 / 3_600_000.0).round() as i64;
    if h < 48 { format!("{h}h") } else { format!("{}d", (h as f64 / 24.0).round() as i64) }
}

fn sum_window(buckets: &[Bucket], bucket: i64, now: i64, w: i64) -> (Bucket, bool) {
    let mut out = Bucket::default();
    let cutoff = now - w;
    let mut partial = true;
    for b in buckets {
        if b.t <= cutoff {
            partial = false;
        }
        if b.t + bucket > cutoff {
            out.merge(b);
        }
    }
    (out, partial)
}

/// The window the histogram is drawn from.
pub fn last_day(buckets: &[Bucket], bucket: i64, now: i64) -> Bucket {
    sum_window(buckets, bucket, now, DAY_MS).0
}

/// Buckets starting in `[from, to)`.
pub fn sum_range(buckets: &[Bucket], from: i64, to: i64) -> Bucket {
    let mut out = Bucket::default();
    for b in buckets.iter().filter(|b| b.t >= from && b.t < to) {
        out.merge(b);
    }
    out
}

fn window_from(label: &'static str, b: &Bucket, interval: i64, partial: bool) -> UptimeWindow {
    let mut w =
        UptimeWindow { label, checks: b.total(), failed: b.failed(), down: b.down, partial, ..Default::default() };
    let t = b.total();
    if t > 0 {
        w.uptime_pct = Some(b.up as f64 / t as f64 * 100.0);
        w.availability_pct = Some((b.up + b.degraded) as f64 / t as f64 * 100.0);
    }
    w.downtime_sec = (w.failed as f64 * (interval as f64 / 1000.0)) as i64;
    w
}

fn bucket_from_samples(samples: &[Sample], from: i64) -> (Bucket, Vec<i64>) {
    let mut b = Bucket::default();
    let mut lats = Vec::new();
    for s in samples.iter().filter(|s| s.t >= from) {
        if s.m {
            b.maint += 1;
        } else {
            match s.s {
                Status::Up => b.up += 1,
                Status::Degraded => b.degraded += 1,
                Status::Down => b.down += 1,
                _ => {}
            }
        }
        if let Some(l) = s.l {
            b.add_latency(l);
            lats.push(l);
        }
    }
    (b, lats)
}

pub fn exact_latency(window: &'static str, lats: &[i64]) -> LatencyStats {
    let mut ls = LatencyStats { window, samples: lats.len() as i64, ..Default::default() };
    if lats.is_empty() {
        return ls;
    }
    let mut sorted = lats.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    // Nearest rank: never a latency nobody saw.
    let pct = |q: f64| Some(sorted[((q * n as f64).ceil() as usize).saturating_sub(1).min(n - 1)] as f64);
    ls.avg = Some(round1(sorted.iter().sum::<i64>() as f64 / n as f64));
    ls.min = Some(sorted[0] as f64);
    ls.max = Some(sorted[n - 1] as f64);
    (ls.p50, ls.p95, ls.p99) = (pct(0.5), pct(0.95), pct(0.99));
    ls
}

fn hist_latency(window: &'static str, b: &Bucket) -> LatencyStats {
    let mut ls = LatencyStats { window, samples: b.lat_n, estimated: true, ..Default::default() };
    if b.lat_n == 0 {
        return ls;
    }
    ls.avg = Some(round1(b.lat_sum as f64 / b.lat_n as f64));
    ls.min = Some(b.lat_min as f64);
    ls.max = Some(b.lat_max as f64);
    ls.p50 = Some(round1(hist_quantile(b, 0.5)));
    ls.p95 = Some(round1(hist_quantile(b, 0.95)));
    ls.p99 = Some(round1(hist_quantile(b, 0.99)));
    ls
}

/// Interpolated inside the histogram bin, held within the observed extremes.
pub fn hist_quantile(b: &Bucket, q: f64) -> f64 {
    if b.lat_n == 0 || b.lat_hist.is_empty() {
        return 0.0;
    }
    let target = q * b.lat_n as f64;
    let mut cum = 0.0;
    for (i, &n) in b.lat_hist.iter().enumerate() {
        if n == 0 {
            continue;
        }
        if cum + n as f64 >= target {
            let lo = if i > 0 { LATENCY_BOUNDS.get(i - 1).map_or(0.0, |&v| v as f64) } else { 0.0 };
            let hi = LATENCY_BOUNDS.get(i).map_or(b.lat_max as f64, |&v| v as f64);
            let v = lo + (hi - lo) * ((target - cum) / n as f64);
            return (b.lat_max as f64).min(v).max(b.lat_min as f64);
        }
        cum += n as f64;
    }
    b.lat_max as f64
}

fn apdex_t(t: &Target) -> i64 {
    if t.degraded_after > 0 { t.degraded_after / 4 } else { 500 }
}

fn apdex(samples: &[Sample], from: i64, t: i64) -> Option<f64> {
    let (mut sat, mut tol, mut all) = (0.0, 0.0, 0.0);
    for s in samples.iter().filter(|s| s.t >= from && !s.m) {
        all += 1.0;
        let Some(l) = s.l else { continue };
        if s.s == Status::Down {
            continue;
        }
        if s.s == Status::Up && l <= t {
            sat += 1.0;
        } else if l <= 4 * t {
            tol += 1.0;
        }
    }
    (all != 0.0).then(|| round2((sat + tol / 2.0) / all))
}

const FLAP_THRESHOLD: i64 = 4;

/// What one bar of a strip is, by the share of its checks that failed.
pub fn bar_severity(b: &Bucket) -> &'static str {
    let t = b.total();
    if t == 0 {
        return if b.maint > 0 { "maint" } else { "empty" };
    }
    let bad = b.failed() as f64;
    if bad == 0.0 {
        "up"
    } else if b.down as f64 / t as f64 >= 0.10 {
        "down"
    } else if bad / (t as f64) < 0.02 {
        "blip"
    } else {
        "degraded"
    }
}

fn display_overall(states: impl Iterator<Item = Status>) -> Status {
    let rank = |s: Status| match s {
        Status::Up => 1,
        Status::Maintenance => 2,
        Status::Degraded => 3,
        Status::Down => 4,
        _ => 0,
    };
    states.fold(Status::Unknown, |worst, s| if rank(s) > rank(worst) { s } else { worst })
}

fn indicator_for(display: Status, svcs: &[ServiceView], ongoing: &[Incident]) -> String {
    let mut ind = match display {
        Status::Degraded => "minor",
        Status::Down if svcs.iter().any(|s| s.display == Status::Down && s.group == "Core") => "critical",
        Status::Down => "major",
        Status::Maintenance => "maintenance",
        _ => "none",
    }
    .to_string();
    for inc in ongoing {
        if impact_rank(&inc.impact) > impact_rank(&ind) || (ind == "maintenance" && inc.impact != "none") {
            ind = inc.impact.clone();
        }
    }
    ind
}

pub struct StatusMeta {
    pub label: &'static str,
    pub headline: &'static str,
}

pub fn status_meta(s: Status) -> StatusMeta {
    let (label, headline) = match s {
        Status::Up => ("Operational", "All systems operational"),
        Status::Degraded => ("Degraded", "Some systems degraded"),
        Status::Down => ("Down", "Major outage"),
        Status::Unknown => ("Unknown", "Status unknown"),
        Status::Maintenance => ("Maintenance", "Maintenance in progress"),
        Status::Unset => ("", ""),
    };
    StatusMeta { label, headline }
}

/// Every service down, or every one in the top tier.
fn outage_is_major(svcs: &[ServiceView]) -> bool {
    let Some(first) = svcs.first() else { return false };
    let top = if svcs.iter().any(|s| s.group == "Core") { "Core" } else { first.group.as_str() };
    let down = |s: &ServiceView| s.display == Status::Down;
    let top_services = || svcs.iter().filter(|s| s.group == top);
    svcs.iter().all(down) || (top_services().next().is_some() && top_services().all(down))
}

pub fn headline_for(display: Status, svcs: &[ServiceView]) -> String {
    if display == Status::Down && !outage_is_major(svcs) {
        "Partial outage".to_string()
    } else {
        status_meta(display).headline.to_string()
    }
}

/// What the view is built from, copied out of the prober.
pub struct Data<'a> {
    pub target: &'a Target,
    pub history: History,
}

pub struct Built {
    pub now: i64,
    pub slo: SloConfig,
}

/// Computes the page model at `now`. The `me` field is left for the service to fill.
pub fn build(p: &Prober, store: &Store, cfg: Built) -> View {
    let now = cfg.now;
    let data: Vec<Data> = {
        let state = p.read();
        p.targets.iter().zip(&state.hist).map(|(target, h)| Data { target, history: h.clone() }).collect()
    };
    let snap = p.snapshot();
    let incidents = store.incidents();
    let maint = store.maintenances();

    let hour_ago = now - 3_600_000;
    let day_ago = now - DAY_MS;
    let month_ago = now - 30 * DAY_MS;
    let interval = p.cfg.interval;
    let bucket = p.cfg.bucket;

    let mut v = View {
        now,
        overall: overall_status(&snap),
        checked_at: latest_checked_at(&snap),
        slo: p.slo(cfg.slo, now),
        bucket,
        max_buckets: p.cfg.max_buckets,
        max_days: p.cfg.max_days,
        interval,
        span: format_span(bucket, p.cfg.max_buckets),
        announcements: store.announcements(now),
        ..Default::default()
    };
    v.ongoing = incidents.iter().filter(|i| !i.resolved()).cloned().collect();
    v.incidents = incidents.iter().take(50).cloned().collect();
    v.maintenance = maint
        .iter()
        .filter(|m| {
            let st = m.state(now);
            st == SCHEDULED || st == IN_PROGRESS || (st == COMPLETED && now - m.ends_at < DAY_MS)
        })
        .cloned()
        .collect();

    let mut platform: [Bucket; 5] = Default::default();
    let mut platform_lats: Vec<i64> = Vec::new();
    let mut days: HashMap<i64, Bucket> = HashMap::new();

    for (d, ss) in data.into_iter().zip(snap) {
        let h = d.history;
        let t = d.target;
        let in_maintenance = maint.iter().any(|m| m.covers(&t.name, now));
        let mut sv = ServiceView {
            slug: slugify(&ss.name),
            name: ss.name,
            description: ss.description,
            group: ss.group,
            status: ss.status,
            // Inside a window the component reads "maintenance" whatever the probe says.
            display: if in_maintenance { Status::Maintenance } else { ss.status },
            in_maintenance,
            latency_ms: ss.latency_ms,
            detail: ss.detail,
            checked_at: ss.checked_at,
            uptime_pct: ss.uptime_pct,
            apdex_t_ms: apdex_t(t),
            budget_ms: t.degraded_after,
            ..Default::default()
        };

        let (b1h, lats) = bucket_from_samples(&h.recent, hour_ago);
        let partial_1h = h.recent.first().is_none_or(|s| s.t > hour_ago);
        let (b24, p24) = sum_window(&h.buckets, bucket, now, DAY_MS);
        let (b7, p7) = sum_window(&h.daily, DAY_MS, now, 7 * DAY_MS);
        let (b30, p30) = sum_window(&h.daily, DAY_MS, now, 30 * DAY_MS);
        let (b90, p90) = sum_window(&h.daily, DAY_MS, now, 90 * DAY_MS);
        sv.windows = vec![
            window_from("1h", &b1h, interval, partial_1h),
            window_from("24h", &b24, interval, p24),
            window_from("7d", &b7, interval, p7),
            window_from("30d", &b30, interval, p30),
            window_from("90d", &b90, interval, p90),
        ];
        for (sum, b) in platform.iter_mut().zip([&b1h, &b24, &b7, &b30, &b90]) {
            sum.merge(b);
        }
        platform_lats.extend_from_slice(&lats);
        for db in &h.daily {
            days.entry(db.t).or_insert_with(|| Bucket { t: db.t, ..Default::default() }).merge(db);
        }

        sv.latency_1h = exact_latency("1h", &lats);
        sv.latency_24h = hist_latency("24h", &b24);
        if let (Some(hour), Some(day)) = (sv.latency_1h.avg, sv.latency_24h.avg)
            && day > 0.0
        {
            sv.latency_trend_pct = Some(round1((hour - day) / day * 100.0));
        }
        let prev = sum_range(&h.buckets, floor_to(now - 2 * DAY_MS, bucket), floor_to(day_ago, bucket));
        if prev.total() > 0 && b24.total() > 0 {
            let cur = b24.up as f64 / b24.total() as f64 * 100.0;
            let old = prev.up as f64 / prev.total() as f64 * 100.0;
            sv.uptime_delta_pct = Some(round2(cur - old));
        }
        sv.apdex = apdex(&h.recent, hour_ago, sv.apdex_t_ms);
        sv.changes_1h = h.ctr.changes.iter().filter(|&&c| c >= hour_ago).count() as i64;
        sv.flapping = sv.changes_1h >= FLAP_THRESHOLD;
        if let Some(tls) = &h.detail.tls
            && tls.not_after > 0
        {
            sv.tls_days_left = Some((tls.not_after - now) / DAY_MS);
        }

        // MTTR and MTBF over the incidents that touched this service in 30 days.
        let (mut resolved_time, mut total_time, mut resolved) = (0i64, 0i64, 0i64);
        for inc in incidents.iter().filter(|i| i.components.contains(&t.name)) {
            if inc.started_at < month_ago && inc.resolved() && inc.resolved_at < month_ago {
                continue;
            }
            sv.incidents_30d += 1;
            let dur = inc.duration(now);
            total_time += dur;
            if inc.resolved() {
                resolved += 1;
                resolved_time += dur;
            } else if sv.open_incident.is_empty() {
                sv.open_incident = inc.id.clone();
            }
        }
        if resolved > 0 {
            sv.mttr_sec = Some(resolved_time / resolved / 1000);
        }
        if sv.incidents_30d > 0 && h.ctr.first_seen_at > 0 {
            let up = now - h.ctr.first_seen_at.max(month_ago) - total_time;
            if up > 0 {
                sv.mtbf_sec = Some(up / sv.incidents_30d / 1000);
            }
        }
        sv.counters = h.ctr;
        sv.probe = h.detail;
        sv.hourly = h.buckets;
        sv.daily = h.daily;
        sv.recent = h.recent;
        v.services.push(sv);
    }

    v.display = display_overall(v.services.iter().map(|s| s.display));
    v.indicator = indicator_for(v.display, &v.services, &v.ongoing);
    v.headline = headline_for(v.display, &v.services);

    // Tiers, in the order first seen.
    for s in &v.services {
        let i = match v.groups.iter().position(|g| g.name == s.group) {
            Some(i) => i,
            None => {
                v.groups.push(GroupView {
                    name: s.group.clone(),
                    slug: slugify(&s.group),
                    display: Status::Unknown,
                    ..Default::default()
                });
                v.groups.len() - 1
            }
        };
        let g = &mut v.groups[i];
        g.services += 1;
        g.healthy += i64::from(s.display == Status::Up);
        g.display = display_overall([g.display, s.display].into_iter());
    }
    for g in &mut v.groups {
        let mut sum = Bucket::default();
        for s in v.services.iter().filter(|s| s.group == g.name) {
            sum.merge(&sum_window(&s.hourly, bucket, now, DAY_MS).0);
        }
        if sum.total() > 0 {
            g.uptime_24h = Some(sum.up as f64 / sum.total() as f64 * 100.0);
        }
    }

    let [p1h, p24, p7, p30, p90] = platform;
    let k = &mut v.kpis;
    k.windows = [("1h", &p1h), ("24h", &p24), ("7d", &p7), ("30d", &p30), ("90d", &p90)]
        .map(|(label, b)| window_from(label, b, interval, false))
        .to_vec();
    let lat = exact_latency("1h", &platform_lats);
    if lat.samples > 0 {
        (k.avg_latency_1h, k.p95_latency_1h) = (lat.avg, lat.p95);
    }
    k.checks_24h = p24.total() + p24.maint;
    k.downtime_30d_sec = (p30.failed() as f64 * (interval as f64 / 1000.0)) as i64;
    k.total = v.services.len() as i64;
    for s in &v.services {
        k.checks_total += s.counters.checks;
        k.blips += s.counters.blips;
        k.healthy += i64::from(s.display == Status::Up);
        k.flapping += i64::from(s.flapping);
        k.certs_expiring += i64::from(s.tls_days_left.is_some_and(|d| d < 14));
    }
    let (mut resolved_time, mut resolved) = (0i64, 0i64);
    for inc in &incidents {
        k.open_incidents += i64::from(!inc.resolved());
        k.incidents_7d += i64::from(inc.started_at >= now - 7 * DAY_MS);
        if inc.started_at >= month_ago {
            k.incidents_30d += 1;
            if inc.resolved() {
                resolved += 1;
                resolved_time += inc.duration(now);
            }
        }
    }
    if resolved > 0 {
        k.mttr_sec = Some(resolved_time / resolved / 1000);
    }

    // The platform's calendar, oldest first, with a place for a day nothing was seen.
    let first_day = floor_to(now, DAY_MS) - (p.cfg.max_days - 1) * DAY_MS;
    for d in 0..p.cfg.max_days {
        let t = first_day + d * DAY_MS;
        let mut day = DayRollup { t, ..Default::default() };
        if let Some(sum) = days.get(&t).filter(|s| s.total() > 0) {
            day.checks = sum.total();
            day.failed = sum.failed();
            day.down = sum.down;
            day.uptime_pct = Some(sum.up as f64 / sum.total() as f64 * 100.0);
        }
        day.incidents = incidents.iter().filter(|i| i.started_at >= t && i.started_at < t + DAY_MS).count() as i64;
        k.daily.push(day);
    }
    v
}
