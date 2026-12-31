//! The machine-readable surfaces (api.go) and the widget (pages.go): all read the same view the dashboard does.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::Serialize;
use serde_json::{Value, json};
use site_svc::gotime;
use site_svc::web::{Reply, not_found, query_get};

use crate::Service;
use crate::assets::{EMBED_CSS, EMBED_JS};
use crate::fmt::title_case;
use crate::gofmt::{self, esc, g, xml_esc};
use crate::model::{Bucket, Sample, Status};
use crate::store::{
    Announcement, AnnouncementInput, CANCELLED, COMPLETED, IN_PROGRESS, Incident, IncidentInput, MONITORING,
    Maintenance, MaintenanceInput, Notification, SCHEDULED, StoreError, deleted, first_value,
};
use crate::text::{favicon_for, sym_inner};
use crate::view::{ServiceView, UptimeWindow, View, bar_severity, hist_quantile, slugify, status_meta};

const JSON_TYPE: &str = "application/json; charset=utf-8";
/// The most of an admin request's body that is read.
pub const MAX_ADMIN_BODY: usize = 64 << 10;
const PAGE_ID: &str = "rmhstudios";

fn cors(reply: &mut Reply) {
    reply.set("access-control-allow-origin", "*");
    reply.set("access-control-allow-methods", "GET, OPTIONS");
}

/// The answer to `OPTIONS` on a public read.
pub fn preflight() -> Reply {
    let mut reply = Reply::new(204);
    cors(&mut reply);
    reply
}

pub fn write_json<T: Serialize + ?Sized>(code: u16, value: &T) -> Reply {
    let mut reply = Reply::new(code).with("content-type", JSON_TYPE).with("cache-control", "no-store");
    cors(&mut reply);
    reply.body(gofmt::indent(value))
}

pub fn write_error(code: u16, message: &str) -> Reply {
    write_json(code, &json!({ "error": message }))
}

/// A public body of a given type.
fn public(content_type: &str, cache: &str, body: String) -> Reply {
    let mut reply = Reply::new(200).with("content-type", content_type).with("cache-control", cache);
    cors(&mut reply);
    reply.body(body)
}

fn rfc(ms: i64) -> String {
    if ms == 0 { String::new() } else { gotime::iso(ms) }
}

fn rfc_opt(ms: i64) -> Option<String> {
    (ms != 0).then(|| gotime::iso(ms))
}

fn list_or_null(list: Vec<Value>) -> Value {
    if list.is_empty() { Value::Null } else { Value::Array(list) }
}

// ── /api/dashboard, /api/services, /api/uptime, /api/history ───────────────

pub fn dashboard(mut v: View, query: &str) -> Reply {
    if query_get(query, "compact") == "1" {
        for s in &mut v.services {
            (s.hourly, s.daily, s.recent) = (Vec::new(), Vec::new(), Vec::new());
        }
    }
    write_json(200, &v)
}

#[derive(Serialize)]
struct Services<'a> {
    #[serde(rename = "generatedAt")]
    generated_at: String,
    services: &'a [ServiceView],
}

pub fn services(mut v: View) -> Reply {
    for s in &mut v.services {
        (s.hourly, s.daily, s.recent) = (Vec::new(), Vec::new(), Vec::new());
    }
    write_json(200, &Services { generated_at: gotime::iso(v.now), services: &v.services })
}

pub fn service(v: &View, slug: &str) -> Reply {
    match v.service(slug) {
        Some(s) => write_json(200, s),
        None => write_error(404, "unknown service"),
    }
}

#[derive(Serialize)]
struct UptimeRow<'a> {
    name: &'a str,
    slug: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    group: &'a str,
    display: Status,
    windows: &'a [UptimeWindow],
}

#[derive(Serialize)]
struct Uptime<'a> {
    #[serde(rename = "generatedAt")]
    generated_at: String,
    platform: &'a [UptimeWindow],
    services: Vec<UptimeRow<'a>>,
}

pub fn uptime(v: &View) -> Reply {
    let services = v
        .services
        .iter()
        .map(|s| UptimeRow { name: &s.name, slug: &s.slug, group: &s.group, display: s.display, windows: &s.windows })
        .collect();
    write_json(200, &Uptime { generated_at: gotime::iso(v.now), platform: &v.kpis.windows, services })
}

#[derive(Serialize)]
#[serde(untagged)]
enum Series<'a> {
    Nothing(Option<()>),
    Buckets(&'a [Bucket]),
    Samples(&'a [Sample]),
}

#[derive(Serialize)]
struct History<'a> {
    #[serde(rename = "generatedAt")]
    generated_at: String,
    history: BTreeMap<&'a str, Series<'a>>,
    range: &'a str,
}

pub fn history(v: &View, query: &str) -> Reply {
    let mut range = query_get(query, "range");
    if range.is_empty() {
        range = "hourly".into();
    }
    if !matches!(range.as_str(), "hourly" | "daily" | "recent") {
        return write_error(400, "range must be hourly, daily or recent");
    }
    let want = query_get(query, "service");
    let mut out = BTreeMap::new();
    for s in &v.services {
        if !want.is_empty() && s.slug != want && s.name != want {
            continue;
        }
        let series = match range.as_str() {
            "recent" if !s.recent.is_empty() => Series::Samples(&s.recent),
            "hourly" if !s.hourly.is_empty() => Series::Buckets(&s.hourly),
            "daily" if !s.daily.is_empty() => Series::Buckets(&s.daily),
            _ => Series::Nothing(None),
        };
        out.insert(s.slug.as_str(), series);
    }
    if !want.is_empty() && out.is_empty() {
        return write_error(404, "unknown service");
    }
    write_json(200, &History { generated_at: gotime::iso(v.now), history: out, range: &range })
}

/// A field as `encoding/csv` writes it.
fn csv_field(out: &mut String, field: &str) {
    let quote = !field.is_empty()
        && (field == "\\."
            || field.contains([',', '"', '\r', '\n'])
            || field.chars().next().is_some_and(char::is_whitespace));
    if quote {
        out.push('"');
        out.push_str(&field.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(field);
    }
}

fn csv_line(out: &mut String, fields: &[&str]) {
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        csv_field(out, f);
    }
    out.push('\n');
}

pub fn history_csv(v: &View, query: &str) -> Reply {
    let daily = query_get(query, "range") == "daily";
    let name = if daily { "status-history-daily.csv" } else { "status-history-hourly.csv" };
    let mut out = String::new();
    csv_line(
        &mut out,
        &[
            "service",
            "group",
            "bucket_start_utc",
            "up",
            "degraded",
            "down",
            "maintenance",
            "uptime_pct",
            "latency_avg_ms",
            "latency_min_ms",
            "latency_max_ms",
            "latency_p95_ms_est",
            "severity",
        ],
    );
    for s in &v.services {
        for b in if daily { &s.daily } else { &s.hourly } {
            let mut uptime = String::new();
            let (mut avg, mut min, mut max, mut p95) = (String::new(), String::new(), String::new(), String::new());
            if b.total() > 0 {
                uptime = format!("{:.3}", b.up as f64 / b.total() as f64 * 100.0);
            }
            if b.lat_n > 0 {
                avg = format!("{:.1}", b.lat_sum as f64 / b.lat_n as f64);
                min = b.lat_min.to_string();
                max = b.lat_max.to_string();
                p95 = format!("{:.1}", hist_quantile(b, 0.95));
            }
            csv_line(
                &mut out,
                &[
                    &s.name,
                    &s.group,
                    &gotime::format(b.t, gotime::RFC3339),
                    &b.up.to_string(),
                    &b.degraded.to_string(),
                    &b.down.to_string(),
                    &b.maint.to_string(),
                    &uptime,
                    &avg,
                    &min,
                    &max,
                    &p95,
                    bar_severity(b),
                ],
            );
        }
    }
    let mut reply = public("text/csv; charset=utf-8", "no-store", out);
    reply.set("content-disposition", &format!("attachment; filename=\"{name}\""));
    reply
}

// ── Incidents, maintenance, announcements ──────────────────────────────────

#[derive(Serialize)]
struct Incidents {
    incidents: Vec<Incident>,
}

pub fn incidents(s: &Service, query: &str) -> Reply {
    let filter = query_get(query, "status");
    let limit = query_get(query, "limit").parse::<i64>().ok().filter(|&n| n > 0 && n <= 500).unwrap_or(100) as usize;
    let component = query_get(query, "component");
    let out: Vec<Incident> = s
        .store
        .incidents()
        .into_iter()
        .filter(|i| !(filter == "open" && i.resolved() || filter == "resolved" && !i.resolved()))
        .filter(|i| component.is_empty() || i.components.iter().any(|c| *c == component || slugify(c) == component))
        .take(limit)
        .collect();
    write_json(200, &Incidents { incidents: out })
}

pub fn incident(s: &Service, id: &str) -> Reply {
    match s.store.incident(id) {
        Some(i) => write_json(200, &i),
        None => write_error(404, "unknown incident"),
    }
}

#[derive(Serialize)]
struct Window {
    #[serde(flatten)]
    window: Maintenance,
    state: &'static str,
}

#[derive(Serialize)]
struct Windows {
    maintenance: Vec<Window>,
}

pub fn maintenance(s: &Service) -> Reply {
    let now = crate::now();
    let maintenance = s.store.maintenances().into_iter().map(|m| Window { state: m.state(now), window: m }).collect();
    write_json(200, &Windows { maintenance })
}

#[derive(Serialize)]
struct Announcements {
    announcements: Vec<Announcement>,
}

pub fn announcements(s: &Service) -> Reply {
    write_json(200, &Announcements { announcements: s.store.announcements(crate::now()) })
}

// ── Statuspage.io-compatible API (v2) ──────────────────────────────────────

fn v2_page(s: &Service, v: &View) -> Value {
    let url = if s.cfg.page_url.is_empty() { "https://status.rmhstudios.com" } else { &s.cfg.page_url };
    json!({"id": PAGE_ID, "name": s.cfg.page_name, "url": url, "time_zone": "Etc/UTC", "updated_at": gotime::iso(v.now)})
}

fn v2_description(indicator: &str) -> &'static str {
    match indicator {
        "none" => "All Systems Operational",
        "minor" => "Minor Service Outage",
        "major" => "Partial System Outage",
        "critical" => "Major Service Outage",
        "maintenance" => "Service Under Maintenance",
        _ => "Status Unknown",
    }
}

/// A display state in Statuspage's words.
pub fn v2_component_status(s: &ServiceView) -> &'static str {
    match s.display {
        Status::Maintenance => "under_maintenance",
        Status::Degraded => "degraded_performance",
        Status::Down if s.flapping => "partial_outage",
        Status::Down => "major_outage",
        _ => "operational",
    }
}

fn v2_components(s: &Service, v: &View) -> Value {
    let created = rfc(s.started_at);
    let mut out = Vec::new();
    for (i, sv) in v.services.iter().enumerate() {
        let group = (!sv.group.is_empty()).then(|| format!("group-{}", slugify(&sv.group)));
        out.push(json!({
            "id": sv.slug, "name": sv.name, "status": v2_component_status(sv),
            "created_at": created, "updated_at": sv.checked_at, "position": i + 1,
            "description": sv.description, "showcase": true, "start_date": null,
            "group_id": group, "page_id": PAGE_ID, "group": false, "only_show_if_degraded": false,
        }));
    }
    let rank = |s: &str| match s {
        "under_maintenance" => 1,
        "degraded_performance" => 2,
        "partial_outage" => 3,
        "major_outage" => 4,
        _ => 0,
    };
    for (i, group) in v.groups.iter().enumerate() {
        if group.name.is_empty() {
            continue;
        }
        let mut worst = "operational";
        let mut members = Vec::new();
        for sv in v.services.iter().filter(|sv| sv.group == group.name) {
            members.push(sv.slug.clone());
            if rank(v2_component_status(sv)) > rank(worst) {
                worst = v2_component_status(sv);
            }
        }
        out.push(json!({
            "id": format!("group-{}", group.slug), "name": group.name, "status": worst,
            "created_at": created, "updated_at": gotime::iso(v.now), "position": v.services.len() + i + 1,
            "description": null, "showcase": false, "start_date": null, "group_id": null,
            "page_id": PAGE_ID, "group": true, "only_show_if_degraded": false,
            "components": members,
        }));
    }
    list_or_null(out)
}

fn v2_refs(components: &[String]) -> Value {
    list_or_null(components.iter().map(|c| json!({"id": slugify(c), "name": c})).collect())
}

fn v2_incident(s: &Service, inc: &Incident) -> Value {
    let mut updates = Vec::new();
    let mut monitoring: Option<String> = None;
    for (i, u) in inc.updates.iter().enumerate().rev() {
        if u.state == MONITORING && monitoring.is_none() {
            monitoring = rfc_opt(u.at);
        }
        updates.push(json!({
            "id": format!("{}-{i}", inc.id), "status": u.state, "body": u.body,
            "incident_id": inc.id, "created_at": rfc(u.at), "updated_at": rfc(u.at), "display_at": rfc(u.at),
            "affected_components": null,
        }));
    }
    let postmortem = (!inc.postmortem.is_empty()).then_some(&inc.postmortem);
    json!({
        "id": inc.id, "name": inc.title, "status": inc.state, "impact": inc.impact,
        "created_at": rfc(inc.started_at), "updated_at": rfc(inc.updated_at), "started_at": rfc(inc.started_at),
        "monitoring_at": monitoring, "resolved_at": rfc_opt(inc.resolved_at),
        "shortlink": format!("{}/incidents/{}", s.cfg.page_url, inc.id), "page_id": PAGE_ID,
        "incident_updates": list_or_null(updates), "components": v2_refs(&inc.components),
        "postmortem_body": postmortem,
    })
}

fn v2_maintenance(s: &Service, m: &Maintenance, now: i64) -> Value {
    let mut state = m.state(now);
    if state == CANCELLED {
        state = COMPLETED;
    }
    let updates = m
        .updates
        .iter()
        .enumerate()
        .rev()
        .map(|(i, u)| {
            json!({
                "id": format!("{}-{i}", m.id), "status": u.state, "body": u.body,
                "incident_id": m.id, "created_at": rfc(u.at), "updated_at": rfc(u.at), "display_at": rfc(u.at),
            })
        })
        .collect();
    let mut resolved = None;
    if state == COMPLETED {
        resolved = rfc_opt(if m.cancelled_at != 0 { m.cancelled_at } else { m.ends_at });
    }
    json!({
        "id": m.id, "name": m.title, "status": state, "impact": "maintenance",
        "created_at": rfc(m.created_at), "updated_at": rfc(m.created_at),
        "scheduled_for": rfc(m.starts_at), "scheduled_until": rfc(m.ends_at),
        "resolved_at": resolved,
        "shortlink": format!("{}/#maintenance", s.cfg.page_url), "page_id": PAGE_ID,
        "incident_updates": list_or_null(updates), "components": v2_refs(&m.components),
        "description": m.description,
    })
}

pub fn v2(s: &Service, v: &View, doc: &str) -> Reply {
    let now = v.now;
    let indicator = if v.indicator == "maintenance" { "none" } else { v.indicator.as_str() };
    let status = json!({"indicator": indicator, "description": v2_description(&v.indicator)});
    let incidents = |only_open: bool| -> Vec<Value> {
        let all = s.store.incidents();
        let take = if only_open { all.len() } else { 50 };
        all.iter().take(take).filter(|i| !only_open || !i.resolved()).map(|i| v2_incident(s, i)).collect()
    };
    let maint = |states: &[&str]| -> Vec<Value> {
        s.store
            .maintenances()
            .iter()
            .filter(|m| states.is_empty() || states.contains(&m.state(now)))
            .map(|m| v2_maintenance(s, m, now))
            .collect()
    };
    let page = v2_page(s, v);
    let body = match doc {
        "status.json" => json!({"page": page, "status": status}),
        "summary.json" => json!({
            "page": page, "status": status, "components": v2_components(s, v),
            "incidents": incidents(true), "scheduled_maintenances": maint(&[SCHEDULED, IN_PROGRESS]),
        }),
        "components.json" => json!({"page": page, "components": v2_components(s, v)}),
        "incidents.json" => json!({"page": page, "incidents": incidents(false)}),
        "scheduled-maintenances.json" => json!({"page": page, "scheduled_maintenances": maint(&[])}),
        _ => return write_error(404, "unknown v2 document"),
    };
    write_json(200, &body)
}

pub fn v2_sub(s: &Service, v: &View, kind: &str, doc: &str) -> Reply {
    let now = v.now;
    let page = v2_page(s, v);
    let body = match format!("{kind}/{doc}").as_str() {
        "incidents/unresolved.json" => {
            let open: Vec<Value> =
                s.store.incidents().iter().filter(|i| !i.resolved()).map(|i| v2_incident(s, i)).collect();
            json!({"page": page, "incidents": open})
        }
        "scheduled-maintenances/upcoming.json" | "scheduled-maintenances/active.json" => {
            let want = if doc == "active.json" { IN_PROGRESS } else { SCHEDULED };
            let list: Vec<Value> = s
                .store
                .maintenances()
                .iter()
                .filter(|m| m.state(now) == want)
                .map(|m| v2_maintenance(s, m, now))
                .collect();
            json!({"page": page, "scheduled_maintenances": list})
        }
        _ => return write_error(404, "unknown v2 document"),
    };
    write_json(200, &body)
}

// ── Prometheus exposition ──────────────────────────────────────────────────

fn prom_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

pub fn metrics(v: &View) -> Reply {
    let mut b = String::new();
    let metric = |b: &mut String, name: &str, help: &str, kind: &str| {
        let _ = write!(b, "# HELP {name} {help}\n# TYPE {name} {kind}\n");
    };
    let label = |s: &ServiceView, extra: &[(&str, &str)]| {
        let mut parts =
            vec![format!("service=\"{}\"", prom_escape(&s.name)), format!("group=\"{}\"", prom_escape(&s.group))];
        parts.extend(extra.iter().map(|(k, v)| format!("{k}=\"{}\"", prom_escape(v))));
        format!("{{{}}}", parts.join(","))
    };
    metric(&mut b, "rmh_status_up", "1 when the service's last probe was up.", "gauge");
    for s in &v.services {
        let _ = writeln!(b, "rmh_status_up{} {}", label(s, &[]), i32::from(s.status == Status::Up));
    }
    metric(&mut b, "rmh_status_state", "Current display state, one series per state.", "gauge");
    for s in &v.services {
        for st in [Status::Up, Status::Degraded, Status::Down, Status::Maintenance, Status::Unknown] {
            let _ =
                writeln!(b, "rmh_status_state{} {}", label(s, &[("state", st.as_str())]), i32::from(s.display == st));
        }
    }
    metric(&mut b, "rmh_status_latency_ms", "Latency of the last successful probe in milliseconds.", "gauge");
    for s in &v.services {
        if let Some(l) = s.latency_ms {
            let _ = writeln!(b, "rmh_status_latency_ms{} {l}", label(s, &[]));
        }
    }
    metric(&mut b, "rmh_status_latency_quantile_ms", "Latency quantiles over the last hour in milliseconds.", "gauge");
    for s in &v.services {
        for (q, value) in [("0.5", s.latency_1h.p50), ("0.95", s.latency_1h.p95), ("0.99", s.latency_1h.p99)] {
            if let Some(value) = value {
                let _ = writeln!(b, "rmh_status_latency_quantile_ms{} {}", label(s, &[("quantile", q)]), g(value));
            }
        }
    }
    metric(&mut b, "rmh_status_uptime_ratio", "Fraction of checks up over a trailing window.", "gauge");
    for s in &v.services {
        for w in &s.windows {
            if let Some(p) = w.uptime_pct {
                let _ = writeln!(b, "rmh_status_uptime_ratio{} {}", label(s, &[("window", w.label)]), g(p / 100.0));
            }
        }
    }
    metric(&mut b, "rmh_status_checks_total", "Probes run against the service.", "counter");
    for s in &v.services {
        let _ = writeln!(b, "rmh_status_checks_total{} {}", label(s, &[]), s.counters.checks);
    }
    metric(&mut b, "rmh_status_check_failures_total", "Failed probes by category.", "counter");
    for s in &v.services {
        for (k, n) in &s.counters.errors {
            let _ = writeln!(b, "rmh_status_check_failures_total{} {n}", label(s, &[("category", k)]));
        }
    }
    metric(&mut b, "rmh_status_http_responses_total", "HTTP responses by status class.", "counter");
    for s in &v.services {
        for (k, n) in &s.counters.codes {
            let _ = writeln!(b, "rmh_status_http_responses_total{} {n}", label(s, &[("class", k)]));
        }
    }
    metric(&mut b, "rmh_status_apdex", "Apdex score over the last hour (0-1).", "gauge");
    for s in &v.services {
        if let Some(a) = s.apdex {
            let _ = writeln!(b, "rmh_status_apdex{} {}", label(s, &[]), g(a));
        }
    }
    metric(
        &mut b,
        "rmh_status_flapping",
        "1 when the service changed state at least 4 times in the last hour.",
        "gauge",
    );
    for s in &v.services {
        let _ = writeln!(b, "rmh_status_flapping{} {}", label(s, &[]), i32::from(s.flapping));
    }
    metric(&mut b, "rmh_status_in_maintenance", "1 inside a scheduled maintenance window.", "gauge");
    for s in &v.services {
        let _ = writeln!(b, "rmh_status_in_maintenance{} {}", label(s, &[]), i32::from(s.in_maintenance));
    }
    metric(
        &mut b,
        "rmh_status_tls_cert_expiry_timestamp_seconds",
        "NotAfter of the certificate the service served.",
        "gauge",
    );
    for s in &v.services {
        if let Some(tls) = &s.probe.tls {
            let _ =
                writeln!(b, "rmh_status_tls_cert_expiry_timestamp_seconds{} {}", label(s, &[]), tls.not_after / 1000);
        }
    }
    metric(&mut b, "rmh_status_error_budget_remaining_ratio", "Unspent fraction of the error budget.", "gauge");
    metric(&mut b, "rmh_status_burn_rate", "Error-budget burn rate over the fast/slow windows.", "gauge");
    for s in &v.slo.services {
        let name = prom_escape(&s.name);
        let _ = writeln!(
            b,
            "rmh_status_error_budget_remaining_ratio{{service=\"{name}\",group=\"{}\"}} {}",
            prom_escape(&s.group),
            g(s.budget_remaining)
        );
        for (window, burn) in [(&v.slo.fast_window, s.burn_fast), (&v.slo.slow_window, s.burn_slow)] {
            let _ = writeln!(b, "rmh_status_burn_rate{{service=\"{name}\",window=\"{window}\"}} {}", g(burn));
        }
    }
    metric(&mut b, "rmh_status_incidents_open", "Unresolved incidents.", "gauge");
    let _ = writeln!(b, "rmh_status_incidents_open {}", v.kpis.open_incidents);
    metric(&mut b, "rmh_status_probe_cycles_total", "Probe cycles completed by this process.", "counter");
    let _ = writeln!(b, "rmh_status_probe_cycles_total {}", v.me.cycles);
    metric(&mut b, "rmh_status_probe_cycle_seconds", "Duration of the last probe cycle.", "gauge");
    let _ = writeln!(b, "rmh_status_probe_cycle_seconds {}", g(v.me.last_cycle_ms / 1000.0));
    Reply::new(200)
        .with("content-type", "text/plain; version=0.0.4; charset=utf-8")
        .with("cache-control", "no-store")
        .body(b)
}

// ── Badges ─────────────────────────────────────────────────────────────────

fn badge_text_width(s: &str) -> i64 {
    let mut w = 0.0;
    for c in s.chars() {
        w += if "ijlI.,:;|! ".contains(c) {
            3.5
        } else if "mwMW%@".contains(c) {
            10.0
        } else if c.is_ascii_uppercase() {
            7.5
        } else {
            6.5
        };
    }
    w as i64 + 10
}

const PAPER: &str = "#ECEEF4";
const INK: &str = "#14141C";

/// The label on paper, then the state's symbol and word.
pub fn render_badge(label: &str, message: &str, state: Status) -> String {
    let (lw, mw) = (badge_text_width(label), badge_text_width(message) + 14);
    let total = lw + mw;
    let (fill, text, stroke) = if state == Status::Up {
        (INK, PAPER, String::new())
    } else {
        (PAPER, INK, format!(" stroke=\"{INK}\" stroke-width=\"2\""))
    };
    let (label, message) = (xml_esc(label), xml_esc(message));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total}\" height=\"20\" role=\"img\" aria-label=\"{label}: {message}\"><title>{label}: {message}</title><rect width=\"{total}\" height=\"20\" rx=\"10\" fill=\"{PAPER}\"/><rect x=\"{lw}\" width=\"{mw}\" height=\"20\" rx=\"10\" fill=\"{fill}\"{stroke}/><rect x=\".5\" y=\".5\" width=\"{}\" height=\"19\" rx=\"9.5\" fill=\"none\" stroke=\"{INK}\"/><g font-family=\"Verdana,DejaVu Sans,sans-serif\" font-size=\"11\" text-anchor=\"middle\"><text x=\"{}\" y=\"14\" fill=\"{INK}\">{label}</text><g transform=\"translate({},4)\" color=\"{text}\"><svg viewBox=\"0 0 24 24\" width=\"12\" height=\"12\">{}</svg></g><text x=\"{}\" y=\"14\" fill=\"{text}\">{message}</text></g></svg>",
        total - 1,
        lw / 2,
        lw + 5,
        sym_inner(state),
        lw + 14 + (mw - 14) / 2
    )
}

/// `file` is the name under `/badge/`, empty for `/badge.svg`.
pub fn badge(v: &View, file: &str, query: &str) -> Reply {
    let mut label = query_get(query, "label");
    let given = !label.is_empty();
    let mut state = v.display;
    let mut message = status_meta(v.display).label.to_string();
    if v.display == Status::Up {
        message = "operational".into();
    }
    if !given {
        label = "status".into();
    }
    let slug = file.strip_suffix(".svg").unwrap_or(file);
    let mut service = None;
    if !slug.is_empty() {
        let Some(s) = v.service(slug) else { return not_found() };
        if !given {
            label = s.name.to_lowercase();
        }
        state = s.display;
        message = status_meta(s.display).label.to_lowercase();
        service = Some(s);
    }
    if query_get(query, "style") == "uptime" {
        let mut window = query_get(query, "window");
        if window.is_empty() {
            window = "24h".into();
        }
        let windows = service.map_or(&v.kpis.windows, |s| &s.windows);
        message = "no data".into();
        state = Status::Unknown;
        for w in windows {
            if let Some(p) = w.uptime_pct
                && w.label == window
            {
                message = format!("{p:.2}%");
                state = if p >= v.slo.target * 100.0 {
                    Status::Up
                } else if p >= 99.0 {
                    Status::Degraded
                } else {
                    Status::Down
                };
            }
        }
        if !given {
            label = match service {
                Some(s) => format!("{} {window}", s.name.to_lowercase()),
                None => format!("uptime {window}"),
            };
        }
    }
    // A short cache: a stale "operational" well into an outage is what a badge must not say.
    public("image/svg+xml; charset=utf-8", "public, max-age=60", render_badge(&label, &message, state))
}

// ── Feeds ──────────────────────────────────────────────────────────────────

struct Entry {
    id: String,
    title: String,
    body: String,
    link: String,
    at: i64,
    updated: i64,
}

fn entries(s: &Service) -> Vec<Entry> {
    let now = crate::now();
    let mut out = Vec::new();
    for inc in s.store.incidents() {
        let mut body = String::new();
        for u in inc.updates.iter().rev() {
            let _ =
                writeln!(body, "{} — {}: {}", gotime::format(u.at, "2 Jan 15:04 UTC"), title_case(&u.state), u.body);
        }
        if !inc.components.is_empty() {
            let _ = writeln!(body, "Affected: {}", inc.components.join(", "));
        }
        out.push(Entry {
            id: format!("incident-{}", inc.id),
            title: format!("[{}] {}", title_case(&inc.state), inc.title),
            body,
            link: format!("{}/incidents/{}", s.cfg.page_url, inc.id),
            at: inc.started_at,
            updated: inc.updated_at,
        });
    }
    for m in s.store.maintenances() {
        out.push(Entry {
            id: format!("maintenance-{}", m.id),
            title: format!("[Maintenance · {}] {}", title_case(&m.state(now).replace('_', " ")), m.title),
            body: format!(
                "Scheduled {} → {}.\n{}",
                gotime::format(m.starts_at, "2 Jan 2006 15:04"),
                gotime::format(m.ends_at, "2 Jan 2006 15:04 UTC"),
                m.description
            ),
            link: format!("{}/#maintenance", s.cfg.page_url),
            at: m.created_at,
            updated: m.created_at,
        });
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.updated));
    out.truncate(50);
    out
}

pub fn rss(s: &Service) -> Reply {
    let (name, url) = (xml_esc(&s.cfg.page_name), xml_esc(&s.cfg.page_url));
    let mut b = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\"><channel>",
    );
    let _ = write!(b, "<title>{name} status — incident history</title><link>{url}/</link>");
    let _ = write!(b, "<atom:link href=\"{url}/feed.rss\" rel=\"self\" type=\"application/rss+xml\"/>");
    b.push_str(
        "<description>Incidents and maintenance for every RMH Studios service.</description><language>en</language>",
    );
    let entries = entries(s);
    let _ = write!(b, "<lastBuildDate>{}</lastBuildDate>", gotime::format(crate::now(), gotime::RFC1123Z));
    for e in entries {
        let _ = write!(
            b,
            "<item><title>{}</title><link>{}</link><guid isPermaLink=\"false\">{}</guid><pubDate>{}</pubDate><description>{}</description></item>",
            xml_esc(&e.title),
            xml_esc(&e.link),
            xml_esc(&e.id),
            gotime::format(e.updated, gotime::RFC1123Z),
            xml_esc(&e.body)
        );
    }
    b.push_str("</channel></rss>");
    public("application/rss+xml; charset=utf-8", "public, max-age=60", b)
}

pub fn atom(s: &Service) -> Reply {
    let entries = entries(s);
    let updated = entries.first().map_or_else(crate::now, |e| e.updated);
    let (name, url) = (xml_esc(&s.cfg.page_name), xml_esc(&s.cfg.page_url));
    let mut b =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\">");
    let _ = write!(
        b,
        "<id>{url}/feed.atom</id><title>{name} status — incident history</title><updated>{}</updated>",
        gotime::format(updated, gotime::RFC3339)
    );
    let _ = write!(b, "<link rel=\"self\" href=\"{url}/feed.atom\"/><link rel=\"alternate\" href=\"{url}/\"/>");
    let _ = write!(b, "<author><name>{name}</name></author>");
    for e in entries {
        let _ = write!(
            b,
            "<entry><id>tag:status.rmhstudios.com,2026:{}</id><title>{}</title><link href=\"{}\"/><published>{}</published><updated>{}</updated><content type=\"text\">{}</content></entry>",
            xml_esc(&e.id),
            xml_esc(&e.title),
            xml_esc(&e.link),
            gotime::format(e.at, gotime::RFC3339),
            gotime::format(e.updated, gotime::RFC3339),
            xml_esc(&e.body)
        );
    }
    b.push_str("</feed>");
    public("application/atom+xml; charset=utf-8", "public, max-age=60", b)
}

fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n").replace('\r', "")
}

/// Maintenance windows as an iCalendar.
pub fn ics(s: &Service) -> Reply {
    let now = crate::now();
    let stamp = |ms: i64| {
        let c = gotime::civil(ms);
        format!("{:04}{:02}{:02}T{:02}{:02}{:02}Z", c.year, c.month, c.day, c.hour, c.minute, c.second)
    };
    let mut b = String::new();
    let mut line = |text: &str| {
        b.push_str(text);
        b.push_str("\r\n");
    };
    line("BEGIN:VCALENDAR");
    line("VERSION:2.0");
    line("PRODID:-//RMH Studios//Status//EN");
    line("CALSCALE:GREGORIAN");
    line(&format!("X-WR-CALNAME:{}", ics_escape(&format!("{} maintenance", s.cfg.page_name))));
    for m in s.store.maintenances() {
        line("BEGIN:VEVENT");
        line(&format!("UID:maintenance-{}@status.rmhstudios.com", m.id));
        line(&format!("DTSTAMP:{}", stamp(now)));
        line(&format!("DTSTART:{}", stamp(m.starts_at)));
        line(&format!("DTEND:{}", stamp(m.ends_at)));
        line(&format!("SUMMARY:{}", ics_escape(&format!("Maintenance: {}", m.title))));
        let mut desc = m.description.clone();
        if !m.components.is_empty() {
            desc.push_str("\nAffected: ");
            desc.push_str(&m.components.join(", "));
        }
        line(&format!("DESCRIPTION:{}", ics_escape(&desc)));
        if !s.cfg.page_url.is_empty() {
            line(&format!("URL:{}/#maintenance", s.cfg.page_url));
        }
        line(if m.state(now) == CANCELLED { "STATUS:CANCELLED" } else { "STATUS:CONFIRMED" });
        line("END:VEVENT");
    }
    line("END:VCALENDAR");
    public("text/calendar; charset=utf-8", "public, max-age=300", b)
}

// ── /embed, /embed.js, the manifest and robots ─────────────────────────────

/// A small widget for a frame on someone else's page.
pub fn embed(s: &Service, v: &View) -> Reply {
    let page = if s.cfg.page_url.is_empty() { "/" } else { &s.cfg.page_url };
    let headline = if v.headline.is_empty() { status_meta(v.display).headline.to_string() } else { v.headline.clone() };
    let doc = format!(
        "<!doctype html><html lang=\"en\" data-status=\"{}\"><head><meta charset=\"utf-8\" /><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" /><meta name=\"color-scheme\" content=\"light dark\" /><meta http-equiv=\"refresh\" content=\"60\" /><title>Status</title><style>{EMBED_CSS}</style></head><body><a class=\"w\" href=\"{}\" target=\"_blank\" rel=\"noopener\"><svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" aria-hidden=\"true\">{}</svg><span class=\"t\"><b>{}</b><small>{} · RMH Studios status</small></span></a></body></html>",
        v.display,
        esc(page),
        sym_inner(v.display),
        esc(&headline),
        esc(&format!("{}/{} operational", v.kpis.healthy, v.kpis.total))
    );
    crate::web::html(200, doc).with("content-security-policy", "frame-ancestors *")
}

pub fn embed_js() -> Reply {
    public("text/javascript; charset=utf-8", "public, max-age=300", EMBED_JS.to_string())
}

pub fn manifest(s: &Service) -> Reply {
    let mut body = gofmt::marshal(&json!({
        "name": format!("{} Status", s.cfg.page_name),
        "short_name": "RMH Status",
        "description": "Live health of every RMH Studios service.",
        "start_url": "/",
        "scope": "/",
        "display": "standalone",
        "background_color": "#16161D",
        "theme_color": "#16161D",
        "icons": [{"src": favicon_for(Status::Up), "sizes": "any", "type": "image/svg+xml"}],
    }));
    body.push(b'\n');
    Reply::new(200)
        .with("content-type", "application/manifest+json")
        .with("cache-control", "public, max-age=86400")
        .body(body)
}

pub fn robots() -> Reply {
    Reply::new(200)
        .with("content-type", "text/plain; charset=utf-8")
        .body("User-agent: *\nDisallow: /api/admin/\nAllow: /\n")
}

// ── Admin API ──────────────────────────────────────────────────────────────

/// Every byte is looked at whatever the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && std::hint::black_box(a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y))) == 0
}

/// With no token set there is no write surface to speak of.
pub fn authorise(token: &str, authorization: &[u8]) -> Result<(), Reply> {
    if token.is_empty() {
        return Err(not_found());
    }
    let got = authorization.strip_prefix(b"Bearer ").unwrap_or(authorization);
    if !same(got, token.as_bytes()) {
        let mut reply = write_error(401, "unauthorized");
        reply.set("www-authenticate", "Bearer realm=\"status-admin\"");
        return Err(reply);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Admin {
    CreateIncident,
    IncidentUpdate,
    PatchIncident,
    DeleteIncident,
    CreateMaintenance,
    PatchMaintenance,
    CancelMaintenance,
    DeleteMaintenance,
    ListAnnouncements,
    CreateAnnouncement,
    DeleteAnnouncement,
    TestWebhook,
}

fn result<T: Serialize>(code: u16, value: Result<T, StoreError>) -> Reply {
    match value {
        Ok(v) => write_json(code, &v),
        Err(StoreError::NotFound) => write_error(404, "not found"),
        Err(StoreError::Invalid(m)) => write_error(400, &m),
    }
}

/// Reads the body as `of`, or answers 400.
macro_rules! input {
    ($kind:ty, $body:expr, $cut:expr) => {
        match first_value($body, $cut).and_then(|v| <$kind>::read(&v)) {
            Ok(input) => input,
            Err(e) => return write_error(400, &format!("invalid JSON: {e}")),
        }
    };
}

/// `body` is at most [`MAX_ADMIN_BODY`] bytes; `cut` says there was more.
pub fn admin(s: &Service, which: Admin, id: &str, body: &[u8], cut: bool) -> Reply {
    let now = crate::now();
    match which {
        Admin::CreateIncident => result(201, s.store.create_incident(input!(IncidentInput, body, cut), now)),
        Admin::IncidentUpdate => result(200, s.store.add_incident_update(id, input!(IncidentInput, body, cut), now)),
        Admin::PatchIncident => result(200, s.store.patch_incident(id, input!(IncidentInput, body, cut), now)),
        Admin::DeleteIncident => result(200, s.store.delete_incident(id).map(|()| deleted())),
        Admin::CreateMaintenance => result(201, s.store.create_maintenance(input!(MaintenanceInput, body, cut), now)),
        Admin::PatchMaintenance => {
            result(200, s.store.update_maintenance(id, input!(MaintenanceInput, body, cut), now))
        }
        Admin::CancelMaintenance => result(200, s.store.cancel_maintenance(id, now)),
        Admin::DeleteMaintenance => result(200, s.store.delete_maintenance(id).map(|()| deleted())),
        Admin::ListAnnouncements => write_json(200, &Announcements { announcements: s.store.all_announcements() }),
        Admin::CreateAnnouncement => {
            result(201, s.store.create_announcement(input!(AnnouncementInput, body, cut), now))
        }
        Admin::DeleteAnnouncement => result(200, s.store.delete_announcement(id).map(|()| deleted())),
        Admin::TestWebhook => {
            let Some(notifier) = &s.webhooks else {
                return write_error(400, "no webhooks configured (STATUS_WEBHOOK_URLS)");
            };
            notifier.notify(&Notification {
                event: "announcement.created".into(),
                announcement: Some(Announcement {
                    id: "test".into(),
                    message: "Test notification from the status page.".into(),
                    level: "info".into(),
                    created_at: now,
                    ..Default::default()
                }),
                ..Default::default()
            });
            write_json(202, &json!({ "queued": notifier.urls.len() }))
        }
    }
}
