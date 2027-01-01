//! /admin/performance (`performance.tsx`, `components/admin/perf/`): `?tab=overview|routes|database|processes|errors|
//! runtime|profiler`, `?q=` filters the routes. It draws itself again every 10 s while the box is ticked; the database
//! and runtime tabs, whose diagnostics cost something, start unticked. The profiler is `browser/admin_profiler.rs`.

use std::collections::BTreeMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::super::{Answers, Drawn};
use super::desk::{self, Col, Frame, Tone};
use super::perf_data::{self as data, Overview, figures, snapshots};
use crate::address::{Address, href};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::link::localized;

const HERE: &str = "/admin/performance";
const DASH: &str = "—";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Diagnostics {
    activity: Option<Vec<Row>>,
    connections: Option<Row>,
    longest_running: Option<Vec<Row>>,
    database: Option<Row>,
    statements: Statements,
    tables: Option<Vec<Row>>,
    seq_scan_hints: Option<Vec<Row>>,
    unused_indexes: Option<Vec<Row>>,
    waiting_locks: Option<f64>,
    server: Option<Row>,
    #[serde(default)]
    pool: Value,
}

#[derive(Deserialize)]
struct Statements {
    available: bool,
    rows: Option<Vec<Row>>,
}

type Row = Map<String, Value>;

#[derive(Deserialize)]
struct Heap {
    pid: u64,
    heap: std::collections::BTreeMap<String, f64>,
    spaces: Vec<Space>,
}

#[derive(Deserialize)]
struct Space {
    space_name: String,
    space_size: f64,
    space_used_size: f64,
    space_available_size: f64,
}

fn tab_of(address: &Address) -> &'static str {
    match address.query("tab") {
        Some("routes") => "routes",
        Some("database") => "database",
        Some("processes") => "processes",
        Some("errors") => "errors",
        Some("runtime") => "runtime",
        Some("profiler") => "profiler",
        _ => "overview",
    }
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = Vec::new();
    match tab_of(address) {
        "profiler" => {}
        "database" => asks.extend(["/api/admin/perf".to_owned(), "/api/admin/perf/db".to_owned()]),
        "runtime" => asks.extend(["/api/admin/perf".to_owned(), "/api/admin/perf/heap".to_owned()]),
        _ => asks.push("/api/admin/perf".to_owned()),
    }
    desk::asks(asks)
}

// ── How a figure is written (`perf/format.ts`) ──

fn int(n: f64) -> String {
    desk::num(n.round().max(0.0) as u64)
}

fn dec(n: f64, digits: usize) -> String {
    let scale = 10f64.powi(digits as i32);
    desk::decimal((n * scale).round() / scale)
}

fn pct(n: Option<f64>, digits: usize) -> String {
    n.map_or_else(|| DASH.to_owned(), |n| format!("{}%", dec(n, digits)))
}

fn ms(n: Option<f64>) -> String {
    match n {
        None => DASH.to_owned(),
        Some(n) if n >= 10_000.0 => format!("{} s", dec(n / 1000.0, 1)),
        Some(n) if n >= 1000.0 => format!("{} s", dec(n / 1000.0, 2)),
        Some(n) if n >= 100.0 => format!("{} ms", int(n)),
        Some(n) => format!("{} ms", dec(n, if n < 10.0 { 2 } else { 1 })),
    }
}

fn bytes(n: Option<f64>) -> String {
    let Some(mut value) = n else { return DASH.to_owned() };
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut at = 0;
    while value.abs() >= 1024.0 && at < units.len() - 1 {
        value /= 1024.0;
        at += 1;
    }
    format!("{} {}", dec(value, usize::from(value < 100.0 && at > 0)), units[at])
}

fn uptime(sec: f64) -> String {
    let sec = sec.max(0.0) as u64;
    let (d, h, m) = (sec / 86_400, sec % 86_400 / 3600, sec % 3600 / 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m {}s", sec % 60)
    }
}

fn clock(at: f64) -> AnyView {
    desk::when(&Moment::from_ms(at as i64).iso())
}

fn tone(value: Option<f64>, (warn, danger): (f64, f64)) -> Tone {
    match value {
        Some(v) if v > danger => Tone::Bad,
        Some(v) if v > warn => Tone::Warn,
        _ => Tone::Plain,
    }
}

/// One headline figure; past a limit it carries a mark and a word as well as its colour.
fn kpi(label: impl Into<String>, value: String, hint: impl Into<String>, tone: Tone) -> AnyView {
    let (label, hint) = (label.into(), hint.into());
    let t = use_t("f-perf");
    let mark = match tone {
        Tone::Bad => Some(desk::badge(t.s("desk-tone-danger", "High"), Tone::Bad)),
        Tone::Warn => Some(desk::badge(t.s("desk-tone-warn", "Watch"), Tone::Warn)),
        _ => None,
    };
    view! {
        <div class="dk-stat">
            <dt>{label}</dt>
            <dd>{value}</dd>
            <dd class="dk-line dk-note">{mark} {(!hint.is_empty()).then_some(hint)}</dd>
        </div>
    }
    .into_any()
}

fn kpis(of: Vec<AnyView>) -> AnyView {
    view! { <dl class="dk-stats">{of}</dl> }.into_any()
}

fn pairs(rows: Vec<(String, String)>) -> AnyView {
    let rows = rows.into_iter().map(|(k, v)| view! { <dt class="dk-note">{k}</dt><dd>{v}</dd> }).collect_view();
    view! { <dl class="dk-facts">{rows}</dl> }.into_any()
}

fn spark(label: &str, values: Vec<f64>, format: fn(f64) -> String) -> AnyView {
    let t = use_t("f-perf");
    let latest = values.last().map_or_else(|| DASH.to_owned(), |v| format(*v));
    let top = values.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
    let step = 300.0 / (values.len().saturating_sub(1).max(1) as f64);
    let line = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{:.1},{:.1}", i as f64 * step, 34.0 - v / top * 32.0))
        .collect::<Vec<_>>()
        .join(" ");
    let said = t
        .count(
            "spark-label",
            "{{label}}, last {{count}} minute, latest {{latest}}",
            "{{label}}, last {{count}} minutes, latest {{latest}}",
            values.len(),
        )
        .replace("{{label}}", label)
        .replace("{{latest}}", &latest);
    view! {
        <figure class="dk-chart">
            <figcaption><span>{label.to_owned()}</span><span>{latest}</span></figcaption>
            <svg class="dk-spark" viewBox="0 0 300 36" preserveAspectRatio="none" role="img" aria-label=said>
                <polyline points=line fill="none" stroke="var(--site-accent)" stroke-width="2" vector-effect="non-scaling-stroke" />
            </svg>
        </figure>
    }
    .into_any()
}

fn overview(o: &Overview) -> AnyView {
    let t = use_t("f-perf");
    let k = figures(o);
    let c = &o.cluster;
    let recent = if k.window > 0 {
        t.count("window-recent", "last {{count}} min", "last {{count}} min", k.window).into_owned()
    } else {
        t.s("window-boot", "since boot").to_owned()
    };
    let gauge = |name: &str| c.gauges.get(name).copied().flatten();
    let (total, idle, waiting, max) =
        (gauge("db.pool.total"), gauge("db.pool.idle"), gauge("db.pool.waiting"), gauge("db.pool.max"));
    let pool = match (total, idle, max) {
        (Some(total), Some(idle), Some(max)) if max > 0.0 => format!("{} / {}", int(total - idle), int(max)),
        (Some(total), Some(idle), _) => int(total - idle),
        _ => DASH.to_owned(),
    };
    let cores = c.cgroup.as_ref().and_then(|g| g.cpu_cores);
    let cpu_hint = match cores {
        Some(n) => t.with("kpi-cpu-quota", "of {{cores}} core quota", &[("cores", &dec(n, 2))]).into_owned(),
        None => t.s("kpi-cpu-sum", "sum across workers").to_owned(),
    };
    let cpu_tone = match (k.cpu, cores) {
        (Some(cpu), Some(n)) if n > 0.0 => tone(Some(cpu / n), data::CPU_QUOTA),
        _ => Tone::Plain,
    };
    let cg = c.cgroup.as_ref();
    let cg_hint = match cg.and_then(|g| g.memory_max) {
        Some(limit) => format!("{} / {}", bytes(cg.and_then(|g| g.memory_current)), bytes(Some(limit))),
        None => t.s("no-limit", "no limit reported").to_owned(),
    };
    let throttled = cg.and_then(|g| g.throttled_pct_last_minute);
    let workers = t.count(
        "overview-scope",
        "Web tier: {{count}} worker(s) merged. Percentiles are recomputed from merged histograms, not averaged.",
        "Web tier: {{count}} worker(s) merged. Percentiles are recomputed from merged histograms, not averaged.",
        c.processes as usize,
    );
    let worst = t.s("kpi-worst-process", "worst process");
    let boot = t.s("since-boot", "since boot");
    let traffic = kpis(vec![
        kpi(
            t.s("kpi-req-min", "Requests / min"),
            k.req_per_min.map_or_else(|| DASH.into(), int),
            t.s("kpi-req-min-hint", "last full minute"),
            Tone::Plain,
        ),
        kpi(t.s("kpi-5xx", "5xx rate"), pct(k.error5, 2), recent.clone(), tone(k.error5, data::ERROR_PCT)),
        kpi(t.s("kpi-4xx", "4xx rate"), pct(k.error4, 2), recent.clone(), Tone::Plain),
        kpi(t.s("kpi-429", "Rate-limited (429)"), int(c.requests.s429), boot, Tone::Plain),
        kpi(t.s("kpi-p50", "Latency p50"), ms(k.p50), recent.clone(), Tone::Plain),
        kpi(t.s("kpi-p95", "Latency p95"), ms(k.p95), recent.clone(), tone(k.p95, data::P95_MS)),
        kpi(t.s("kpi-p99", "Latency p99"), ms(k.p99), recent.clone(), Tone::Plain),
        kpi(
            t.s("kpi-cache", "Cache hit ratio"),
            pct(k.cache_hit, 1),
            t.s("kpi-cache-hint", "L1 + L2 + stale-served"),
            Tone::Plain,
        ),
    ]);
    let runtime = kpis(vec![
        kpi(t.s("kpi-el-p99", "Event-loop delay p99"), ms(k.loop_p99), worst, tone(k.loop_p99, data::LOOP_MS)),
        kpi(
            t.s("kpi-elu", "Event-loop utilization"),
            k.elu.map_or_else(|| DASH.into(), |v| dec(v, 2)),
            worst,
            tone(k.elu, data::ELU),
        ),
        kpi(t.s("kpi-cpu", "CPU"), pct(k.cpu, 0), cpu_hint, cpu_tone),
        kpi(
            t.s("kpi-throttled", "CPU throttled"),
            pct(throttled, 1),
            t.s("kpi-throttled-hint", "cgroup periods, last minute"),
            tone(throttled, data::THROTTLED),
        ),
        kpi(
            t.s("kpi-rss", "Memory (RSS)"),
            bytes((c.processes > 0).then_some(c.memory.rss)),
            t.s("kpi-rss-hint", "sum across workers"),
            Tone::Plain,
        ),
        kpi(
            t.s("kpi-heap", "Heap used"),
            pct(k.heap, 0),
            format!("{} / {}", bytes(Some(c.memory.heap_used)), bytes(Some(c.memory.heap_limit))),
            tone(k.heap, data::HEAP_PCT),
        ),
        kpi(
            t.s("kpi-cgroup-mem", "Container memory"),
            pct(k.cgroup_mem, 0),
            cg_hint,
            tone(k.cgroup_mem, data::CGROUP_PCT),
        ),
    ]);
    let database = kpis(vec![
        kpi(t.s("kpi-pool", "Pool in use"), pool, t.s("kpi-pool-hint", "summed across workers"), Tone::Plain),
        kpi(
            t.s("kpi-pool-waiting", "Pool waiting"),
            waiting.map_or_else(|| DASH.into(), int),
            t.s("kpi-pool-waiting-hint", "queries queued for a connection"),
            tone(waiting, data::WAITING),
        ),
        kpi(t.s("kpi-db-avg", "Avg query"), ms(k.db_avg), recent, tone(k.db_avg, data::DB_MS)),
    ]);
    let series = |of: fn(&data::Minute) -> f64| c.timeseries.iter().map(of).collect::<Vec<_>>();
    let trends = view! {
        <div class="dk-charts">
            {spark(t.s("spark-requests", "Requests / min"), series(|m| m.requests), int)}
            {spark(t.s("spark-5xx", "5xx / min"), series(|m| m.s5xx), int)}
            {spark(t.s("spark-p95", "Latency p95"), series(|m| m.p95), |v| ms(Some(v)))}
            {spark(t.s("spark-el", "Event-loop delay p99"), series(|m| m.event_loop_p99), |v| ms(Some(v)))}
            {spark(t.s("spark-cpu", "CPU"), series(|m| m.cpu), |v| pct(Some(v), 0))}
            {spark(t.s("spark-heap", "Heap used"), series(|m| m.heap_used), |v| bytes(Some(v)))}
        </div>
    };
    view! {
        <p class="dk-note">{workers.into_owned()}</p>
        {desk::section(t.s("section-traffic", "Traffic"), traffic)}
        {desk::section(t.s("section-runtime", "Runtime"), runtime)}
        {desk::section(t.s("section-database", "Database"), database)}
        {desk::section(t.s("section-trends", "Last 60 minutes"), trends)}
    }
    .into_any()
}

/// A number's cell, sorted by `value` and written as `said`; `bad` marks it.
fn figure(value: f64, said: String, bad: bool) -> AnyView {
    let said = if bad { desk::badge(said, Tone::Bad) } else { view! { {said} }.into_any() };
    view! { <td data-num="" data-v=value.to_string()>{said}</td> }.into_any()
}

fn routes(o: &Overview, address: &Address) -> AnyView {
    let t = use_t("f-perf");
    let q = address.query("q").map(str::trim).unwrap_or_default().to_owned();
    let needle = q.to_lowercase();
    let mut rows: Vec<&data::RouteRow> = o.cluster.routes.iter().collect();
    // Worked out from the whole table, so the mark survives the filter.
    let mut costly: Vec<&data::RouteRow> = rows.clone();
    costly.sort_by(|a, b| b.sum_ms.total_cmp(&a.sum_ms));
    costly.truncate(3);
    rows.retain(|r| needle.is_empty() || format!("{} {}", r.method, r.route).to_lowercase().contains(&needle));
    rows.sort_by(|a, b| b.count.total_cmp(&a.count));
    let form = desk::filters(
        HERE,
        vec![("tab", "routes".to_owned())],
        view! { {desk::field(t.s("routes-filter-label", "Filter routes"), view! { <input type="search" name="q" value=q.clone() placeholder=t.s("routes-filter", "Filter routes…") /> })} },
    );
    let note = view! { <p class="dk-note">{t.s("routes-note", "Paths are normalised (ids and handles collapse to :id, at most 4 segments); counts are since each worker started.")}</p> };
    let list = if rows.is_empty() {
        desk::empty(t.s("routes-empty", "No requests recorded yet."))
    } else {
        let rows = rows
            .iter()
            .map(|r| {
                let errors = if r.count > 0.0 { r.errors5xx / r.count * 100.0 } else { 0.0 };
                let mark = costly
                    .iter()
                    .any(|c| std::ptr::eq(*c, *r))
                    .then(|| desk::badge(t.s("badge-costly", "top cost"), Tone::Warn));
                view! {
                    <tr>
                        {desk::cell(view! { <code>{format!("{} {}", r.method, r.route)}</code> " " {mark} })}
                        {figure(r.count, int(r.count), false)}
                        {figure(r.errors5xx, int(r.errors5xx), false)}
                        {figure(errors, pct(Some(errors), 2), errors >= 1.0)}
                        {figure(r.errors4xx, int(r.errors4xx), false)}
                        {figure(r.avg_ms, ms(Some(r.avg_ms)), false)}
                        {figure(r.p95, ms(Some(r.p95)), r.p95 >= 1000.0)}
                        {figure(r.p99, ms(Some(r.p99)), false)}
                        {figure(r.max_ms, ms(Some(r.max_ms)), false)}
                        {figure(r.avg_queries, dec(r.avg_queries, 1), r.avg_queries >= 15.0)}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("tab-routes", "Routes"),
            vec![
                desk::col(t.s("col-route", "Route")),
                desk::num_col(t.s("col-count", "Requests")),
                desk::num_col(t.s("col-5xx", "5xx")),
                desk::num_col(t.s("col-err-pct", "Error %")),
                desk::num_col(t.s("col-4xx", "4xx")),
                desk::num_col(t.s("col-avg", "Avg")),
                desk::num_col(t.s("col-p95", "p95")),
                desk::num_col(t.s("col-p99", "p99")),
                desk::num_col(t.s("col-max", "Max")),
                desk::num_col(t.s("col-queries", "Queries / req")),
            ],
            rows,
        )
    };
    view! { {form} {note} {list} }.into_any()
}

/// What a column of a diagnostic table holds.
#[derive(Clone, Copy)]
enum As {
    Text,
    Code,
    Raw,
    Int,
    Ms,
    Bytes,
}

/// A table of loosely typed diagnostic rows; `None` is a query that failed.
fn diag(title: &str, rows: Option<&Vec<Row>>, none: &str, cols: &[(&str, &'static str, As)]) -> AnyView {
    let t = use_t("f-perf");
    let body = match rows {
        None => desk::empty(t.s("diag-unavailable", "Unavailable (the query failed or timed out).")),
        Some(rows) if rows.is_empty() => desk::empty(none),
        Some(rows) => {
            let heads: Vec<Col> = cols
                .iter()
                .map(|(label, _, of)| match of {
                    As::Int | As::Ms | As::Bytes | As::Raw => desk::num_col(*label),
                    As::Text | As::Code => desk::col(*label),
                })
                .collect();
            let rows = rows
                .iter()
                .map(|row| {
                    let cells = cols
                        .iter()
                        .map(|(_, key, of)| {
                            let value = row.get(*key).unwrap_or(&Value::Null);
                            let text = match value {
                                Value::Null => DASH.to_owned(),
                                Value::String(s) => s.clone(),
                                other => other.to_string(),
                            };
                            let n =
                                value.as_f64().or_else(|| value.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0);
                            match of {
                                As::Text => desk::cell(text),
                                As::Code => desk::cell(view! { <code>{text}</code> }),
                                As::Raw => figure(n, text, false),
                                As::Int => figure(n, int(n), false),
                                As::Ms => figure(n, ms(Some(n)), false),
                                As::Bytes => figure(n, bytes(Some(n)), false),
                            }
                        })
                        .collect_view();
                    view! { <tr>{cells}</tr> }.into_any()
                })
                .collect();
            desk::table(title, heads, rows)
        }
    };
    desk::section(title, body)
}

fn diagnostics(d: &Diagnostics) -> AnyView {
    let t = use_t("f-perf");
    let of = |row: &Option<Row>, key: &str| {
        row.as_ref()
            .and_then(|r| r.get(key))
            .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
    };
    let used = of(&d.connections, "used");
    let max = of(&d.connections, "max");
    let hit = of(&d.database, "cacheHitRatio");
    let deadlocks = of(&d.database, "deadlocks");
    let locks = d.waiting_locks;
    let version = d.server.as_ref().and_then(|s| s.get("version")).and_then(Value::as_str);
    let version = version.map(|v| v.split(' ').take(2).collect::<Vec<_>>().join(" ")).unwrap_or_default();
    let pool = &d.pool["primary"];
    let pool = match (pool["total"].as_f64(), pool["idle"].as_f64(), pool["max"].as_f64()) {
        (Some(total), Some(idle), Some(max)) => format!("{} / {}", int(total - idle), int(max)),
        _ => DASH.to_owned(),
    };
    let dash = |v: Option<f64>| v.map_or_else(|| DASH.to_owned(), int);
    let commits = of(&d.database, "xact_commit")
        .map(|n| t.count("diag-commits", "{{count}} commit", "{{count}} commits", n.max(0.0) as usize).into_owned())
        .unwrap_or_default();
    let warn = |yes: bool| if yes { Tone::Warn } else { Tone::Plain };
    let heads = kpis(vec![
        kpi(
            t.s("diag-connections", "Connections"),
            if d.connections.is_some() { format!("{} / {}", dash(used), dash(max)) } else { DASH.into() },
            "",
            warn(used.zip(max).is_some_and(|(u, m)| u / m.max(1.0) > 0.8)),
        ),
        kpi(
            t.s("diag-cache-hit", "Buffer cache hit"),
            pct(hit.map(|h| h * 100.0), 2),
            t.s("diag-cache-hit-hint", "blocks served from memory"),
            warn(hit.is_some_and(|h| h < 0.95)),
        ),
        kpi(t.s("diag-locks", "Waiting locks"), dash(locks), "", warn(locks.is_some_and(|l| l > 0.0))),
        kpi(t.s("diag-size", "Database size"), bytes(of(&d.server, "size_bytes")), version, Tone::Plain),
        kpi(
            t.s("diag-deadlocks", "Deadlocks"),
            dash(deadlocks),
            t.s("diag-since-reset", "since stats reset"),
            warn(deadlocks.is_some_and(|l| l > 0.0)),
        ),
        kpi(t.s("diag-rollbacks", "Rollbacks"), dash(of(&d.database, "xact_rollback")), commits, Tone::Plain),
        kpi(
            t.s("diag-temp", "Temp files"),
            dash(of(&d.database, "temp_files")),
            of(&d.database, "temp_bytes").map(|b| bytes(Some(b))).unwrap_or_default(),
            Tone::Plain,
        ),
        kpi(
            t.s("diag-pool", "App pool (this worker)"),
            pool,
            t.s("diag-pool-hint", "in use / max connections"),
            Tone::Plain,
        ),
    ]);
    let nothing = t.s("diag-none", "Nothing to show.");
    let candidates = t.s("diag-none-hints", "No candidates.");
    let table = t.s("col-table", "Table");
    let seq = t.s("col-seq", "Seq scans");
    let idx = t.s("col-idx", "Index scans");
    let live = t.s("col-live", "Live rows");
    let size = t.s("col-size", "Size");
    let query = t.s("col-query", "Query");
    let state = t.s("col-state", "State");
    let activity = diag(
        t.s("diag-activity", "Connections by state"),
        d.activity.as_ref(),
        nothing,
        &[
            (state, "state", As::Text),
            (t.s("col-wait-type", "Wait type"), "wait_event_type", As::Text),
            (t.s("col-count-short", "Count"), "count", As::Int),
        ],
    );
    let longest = diag(
        t.s("diag-longest", "Longest-running queries"),
        d.longest_running.as_ref(),
        t.s("diag-none-running", "No active queries right now."),
        &[
            (t.s("col-pid", "PID"), "pid", As::Raw),
            (state, "state", As::Text),
            (t.s("col-duration", "Duration"), "duration_ms", As::Ms),
            (t.s("col-wait", "Wait"), "wait_event", As::Text),
            (t.s("col-app", "Application"), "application_name", As::Text),
            (query, "query", As::Code),
        ],
    );
    let statements = if d.statements.available {
        diag(
            t.s("diag-statements", "Top statements by total time"),
            d.statements.rows.as_ref(),
            nothing,
            &[
                (query, "query", As::Code),
                (t.s("col-calls", "Calls"), "calls", As::Int),
                (t.s("col-total", "Total"), "total_exec_time", As::Ms),
                (t.s("col-mean", "Mean"), "mean_exec_time", As::Ms),
                (t.s("col-max", "Max"), "max_exec_time", As::Ms),
                (t.s("col-rows", "Rows"), "rows", As::Int),
            ],
        )
    } else {
        desk::section(
            t.s("diag-statements", "Top statements by total time"),
            desk::empty(t.s("diag-no-pgss", "The pg_stat_statements extension is not installed on this database.")),
        )
    };
    let tables = diag(
        t.s("diag-tables", "Largest tables"),
        d.tables.as_ref(),
        nothing,
        &[
            (table, "table", As::Code),
            (size, "total_bytes", As::Bytes),
            (live, "n_live_tup", As::Int),
            (t.s("col-dead", "Dead rows"), "n_dead_tup", As::Int),
            (seq, "seq_scan", As::Int),
            (idx, "idx_scan", As::Int),
            (t.s("col-autovacuum", "Last autovacuum"), "last_autovacuum", As::Text),
        ],
    );
    let hints = diag(
        t.s("diag-seq-hints", "Possible missing indexes"),
        d.seq_scan_hints.as_ref(),
        candidates,
        &[
            (table, "table", As::Code),
            (seq, "seq_scan", As::Int),
            (idx, "idx_scan", As::Int),
            (live, "n_live_tup", As::Int),
            (t.s("col-seq-read", "Rows read by seq scans"), "seq_tup_read", As::Int),
        ],
    );
    let unused = diag(
        t.s("diag-unused", "Unused indexes"),
        d.unused_indexes.as_ref(),
        candidates,
        &[(table, "table", As::Code), (t.s("col-index", "Index"), "index", As::Code), (size, "bytes", As::Bytes)],
    );
    view! {
        {heads} {activity} {longest} {statements} {tables}
        <p class="dk-note">{t.s("diag-seq-hints-note", "Tables over 10,000 rows scanned sequentially more often than by index.")}</p>
        {hints}
        <p class="dk-note">{t.s("diag-unused-note", "Never scanned since the last stats reset, over 1 MB, and not enforcing a unique or primary-key constraint.")}</p>
        {unused}
    }
    .into_any()
}

fn database(o: &Overview, answers: &Answers) -> AnyView {
    let t = use_t("f-perf");
    let db = &o.cluster.db;
    let gauge = |name: &str| o.cluster.gauges.get(name).copied().flatten();
    let mut heads = vec![
        kpi(t.s("db-queries", "Queries"), int(db.totals.count), t.s("since-boot", "since boot"), Tone::Plain),
        kpi(t.s("db-avg", "Avg query"), ms(Some(db.totals.avg_ms)), "", Tone::Plain),
        kpi(
            t.s("db-errors", "Query errors"),
            int(db.totals.errors),
            "",
            if db.totals.errors > 0.0 { Tone::Warn } else { Tone::Plain },
        ),
        kpi(
            t.s("db-slow", "Slow queries"),
            int(db.totals.slow),
            t.s("db-slow-hint", "over the slow-query threshold"),
            Tone::Plain,
        ),
    ];
    let used = |total: Option<f64>, idle: Option<f64>, max: Option<f64>| {
        let used = total.map(|n| n - idle.unwrap_or(0.0));
        format!("{} / {}", used.map_or_else(|| DASH.into(), int), max.map_or_else(|| DASH.into(), int))
    };
    if let Some(total) = gauge("db.pool.total") {
        let idle = gauge("db.pool.idle");
        let waiting = gauge("db.pool.waiting");
        heads.push(kpi(
            t.s("db-pool-in-use", "Pool in use"),
            used(Some(total), idle, gauge("db.pool.max")),
            t.s("db-pool-hint", "summed across workers"),
            Tone::Plain,
        ));
        heads.push(kpi(t.s("db-pool-idle", "Pool idle"), idle.map_or_else(|| DASH.into(), int), "", Tone::Plain));
        heads.push(kpi(
            t.s("db-pool-waiting", "Pool waiting"),
            waiting.map_or_else(|| DASH.into(), int),
            "",
            if waiting.is_some_and(|w| w > 0.0) { Tone::Warn } else { Tone::Plain },
        ));
    }
    if let Some(total) = gauge("db.replica.pool.total") {
        let waiting =
            format!("{} {}", int(gauge("db.replica.pool.waiting").unwrap_or(0.0)), t.s("db-waiting-word", "waiting"));
        heads.push(kpi(
            t.s("db-replica", "Replica pool in use"),
            used(Some(total), gauge("db.replica.pool.idle"), gauge("db.replica.pool.max")),
            waiting,
            Tone::Plain,
        ));
    }
    let ops = if db.ops.is_empty() {
        desk::empty(t.s("db-ops-empty", "No queries recorded yet."))
    } else {
        let mut ops: Vec<&data::Op> = db.ops.iter().collect();
        ops.sort_by(|a, b| b.total_ms.total_cmp(&a.total_ms));
        let rows = ops
            .iter()
            .map(|o| {
                view! {
                    <tr>
                        {desk::cell(view! { <code>{o.op.clone()}</code> })}
                        {figure(o.count, int(o.count), false)}
                        {figure(o.errors, int(o.errors), o.errors > 0.0)}
                        {figure(o.avg_ms, ms(Some(o.avg_ms)), false)}
                        {figure(o.p95, ms(Some(o.p95)), false)}
                        {figure(o.max_ms, ms(Some(o.max_ms)), false)}
                        {figure(o.total_ms, ms(Some(o.total_ms)), false)}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("db-ops", "Queries by operation"),
            vec![
                desk::col(t.s("col-op", "Operation")),
                desk::num_col(t.s("col-count-short", "Count")),
                desk::num_col(t.s("col-errors", "Errors")),
                desk::num_col(t.s("col-avg", "Avg")),
                desk::num_col(t.s("col-p95", "p95")),
                desk::num_col(t.s("col-max", "Max")),
                desk::num_col(t.s("col-total-time", "Total time")),
            ],
            rows,
        )
    };
    let slow = if db.slow_queries.is_empty() {
        desk::empty(t.s("db-slow-empty", "No slow queries recorded."))
    } else {
        let mut slow: Vec<&data::Slow> = db.slow_queries.iter().collect();
        slow.sort_by(|a, b| b.at.total_cmp(&a.at));
        let rows = slow
            .iter()
            .map(|s| {
                let process = format!(
                    "{}:{}",
                    s.service.as_deref().unwrap_or("?"),
                    s.pid.map_or_else(|| "?".to_owned(), |p| p.to_string())
                );
                view! {
                    <tr>
                        <td data-v=s.at.to_string()>{clock(s.at)}</td>
                        {figure(s.ms, ms(Some(s.ms)), false)}
                        {desk::cell(view! { <code>{s.op.clone()}</code> })}
                        {desk::cell(view! { <code>{s.route.clone()}</code> })}
                        {desk::cell(process)}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("db-slow-feed", "Slow queries"),
            vec![
                desk::col(t.s("col-time", "Time")),
                desk::num_col(t.s("col-duration", "Duration")),
                desk::col(t.s("col-op", "Operation")),
                desk::col(t.s("col-route", "Route")),
                desk::col(t.s("col-process", "Process")),
            ],
            rows,
        )
    };
    let below = match answers.found::<Diagnostics>(2) {
        None => desk::empty(t.s("diag-failed", "Could not load Postgres diagnostics.")),
        Some(d) => diagnostics(&d),
    };
    view! {
        {desk::section(t.s("db-app-side", "Application side (web tier)"), kpis(heads))}
        {desk::section(t.s("db-ops", "Queries by operation"), ops)}
        {desk::section(
            t.s("db-slow-feed", "Slow queries"),
            view! { <p class="dk-note">{t.s("db-slow-feed-note", "Newest first, last 50. Threshold is PERF_SLOW_QUERY_MS (default 250 ms).")}</p> {slow} },
        )}
        {desk::section(t.s("diag-title", "Postgres diagnostics"), below)}
    }
    .into_any()
}

fn meter(label: &str, value: f64, max: Option<f64>, said: String, tone: Tone) -> AnyView {
    let mark = match tone {
        Tone::Bad => "✕ ",
        Tone::Warn => "! ",
        _ => "",
    };
    let bar = max.filter(|m| *m > 0.0).map(|max| {
        view! { <meter min="0" max=max.to_string() value=value.to_string() aria-label=label.to_owned()></meter> }
    });
    view! { <div class="dk-meter"><p class="dk-line dk-note"><span>{label.to_owned()}</span><b>{mark}{said}</b></p>{bar}</div> }.into_any()
}

fn process(p: &data::Process) -> AnyView {
    let t = use_t("f-perf");
    let cg = p.cgroup.as_ref();
    let heap_pct = (p.memory.heap_limit > 0.0).then_some(p.memory.heap_used / p.memory.heap_limit * 100.0);
    let limit = cg.and_then(|g| g.memory_max);
    let rss_pct = limit.map(|l| p.memory.rss / l * 100.0);
    let worker = p.cluster_worker_id.as_ref().filter(|v| !v.is_null()).map(|v| {
        let id = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        desk::badge(t.with("proc-worker", "worker {{id}}", &[("id", &id)]).into_owned(), Tone::Plain)
    });
    let stats = kpis(vec![
        kpi(t.s("proc-cpu", "CPU"), pct(Some(p.cpu.percent), 1), "", Tone::Plain),
        kpi(
            t.s("proc-elu", "Event-loop util."),
            dec(p.event_loop.elu_recent, 2),
            "",
            tone(Some(p.event_loop.elu_recent), data::ELU),
        ),
        kpi(
            t.s("proc-el-p99", "Loop delay p99"),
            ms(Some(p.event_loop.current.p99)),
            "",
            tone(Some(p.event_loop.current.p99), data::LOOP_MS),
        ),
        kpi(t.s("proc-el-max", "Loop delay max"), ms(Some(p.event_loop.current.max)), "", Tone::Plain),
        kpi(t.s("proc-requests", "Requests"), int(p.requests.count), "", Tone::Plain),
        kpi(
            t.s("proc-5xx", "5xx"),
            int(p.requests.s5xx),
            "",
            if p.requests.s5xx > 0.0 { Tone::Warn } else { Tone::Plain },
        ),
        kpi(t.s("proc-p95", "p95"), ms(Some(p.requests.p95)), "", tone(Some(p.requests.p95), data::P95_MS)),
        kpi(
            t.s("proc-gc", "GC pause (total)"),
            format!("{} / {}", ms(Some(p.gc.total.pause_ms)), int(p.gc.total.count)),
            "",
            Tone::Plain,
        ),
    ]);
    let rss = match limit {
        Some(l) => format!("{} / {}", bytes(Some(p.memory.rss)), bytes(Some(l))),
        None => bytes(Some(p.memory.rss)),
    };
    let listed = |title: &str, rows: Vec<(String, String)>| {
        (!rows.is_empty()).then(|| view! { <div><p><b>{title.to_owned()}</b></p>{pairs(rows)}</div> })
    };
    let gauges: Vec<_> = p.gauges.iter().filter_map(|(k, v)| v.map(|v| (k.clone(), desk::decimal(v)))).collect();
    // Refusals have a table of their own, above the cards.
    let mut counters: Vec<_> = p.counters.iter().filter(|(name, _)| !name.starts_with(REFUSAL_PREFIX)).collect();
    counters.sort_by(|a, b| b.1.total_cmp(a.1));
    let counters: Vec<_> = counters.into_iter().take(12).map(|(k, v)| (k.clone(), int(*v))).collect();
    let mut handles: Vec<_> = p.handles.iter().collect();
    handles.sort_by(|a, b| b.1.total_cmp(a.1));
    let handles: Vec<_> = handles.into_iter().map(|(k, v)| (k.clone(), int(*v))).collect();
    view! {
        <article class="dk-sheet dk-section">
            <p class="dk-line">
                <b>{format!("{} · {}", p.service, p.hostname)}</b>
                {desk::badge(t.with("proc-pid", "pid {{pid}}", &[("pid", &p.pid)]).into_owned(), Tone::Plain)}
                {worker}
                <span class="dk-note">{t.with("proc-uptime", "up {{uptime}}", &[("uptime", &uptime(p.uptime_sec))]).into_owned()}</span>
            </p>
            {stats}
            {meter(t.s("proc-heap", "Heap used"), p.memory.heap_used, Some(p.memory.heap_limit), format!("{} / {}", bytes(Some(p.memory.heap_used)), bytes(Some(p.memory.heap_limit))), tone(heap_pct, data::HEAP_PCT))}
            {meter(t.s("proc-rss", "RSS vs container limit"), p.memory.rss, limit, rss, tone(rss_pct, data::CGROUP_PCT))}
            <div class="dk-form__row">
                {listed(t.s("proc-gauges", "Gauges"), gauges)}
                {listed(t.s("proc-counters", "Counters"), counters)}
                {listed(t.s("proc-handles", "Active handles"), handles)}
            </div>
        </article>
    }
    .into_any()
}

const REFUSAL_PREFIX: &str = "refused|";

/// The refusals among the counters of all processes, added up, most first (`sumRefusals` in `lib/perf/refusals.ts`).
fn sum_refusals<'a>(counters: impl IntoIterator<Item = &'a BTreeMap<String, f64>>) -> Vec<([String; 3], f64)> {
    let mut sums: BTreeMap<&str, f64> = BTreeMap::new();
    for (name, n) in counters.into_iter().flatten() {
        if let Some(rest) = name.strip_prefix(REFUSAL_PREFIX) {
            *sums.entry(rest).or_default() += n;
        }
    }
    let mut rows: Vec<_> = sums.into_iter().collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    rows.into_iter()
        .map(|(name, n)| {
            let mut parts = name.split('|').map(str::to_owned);
            (std::array::from_fn(|_| parts.next().unwrap_or_default()), n)
        })
        .collect()
}

/// How often the game's APIs turned players away, and why.
fn refusals(o: &Overview) -> AnyView {
    let t = use_t("f-perf");
    let rows = sum_refusals(snapshots(o).into_iter().map(|p| &p.counters));
    let list = if rows.is_empty() {
        desk::empty(t.s("refused-empty", "Nobody has been turned away since the processes started."))
    } else {
        let rows = rows
            .into_iter()
            .map(|([api, code, version], n)| {
                view! {
                    <tr>
                        {desk::cell(view! { <code>{api}</code> })}
                        {desk::cell(view! { <code>{code}</code> })}
                        {desk::cell(view! { <code>{version}</code> })}
                        {desk::num_cell(n)}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("refused-title", "Players turned away"),
            vec![
                desk::col(t.s("refused-col-api", "API")),
                desk::col(t.s("refused-col-reason", "Reason")),
                desk::col(t.s("refused-col-version", "Game version")),
                desk::num_col(t.s("refused-col-times", "Times")),
            ],
            rows,
        )
    };
    desk::section(
        t.s("refused-title", "Players turned away"),
        view! {
            <p class="dk-note">{t.s("refused-note", "By the game’s APIs since each process started. A deploy starts the count anew.")}</p>
            {list}
        },
    )
    .into_any()
}

fn processes(o: &Overview) -> AnyView {
    let t = use_t("f-perf");
    let down = o
        .hubs
        .iter()
        .filter_map(|h| match h {
            data::Hub::Down { service, error } if !error.is_empty() => Some(service),
            _ => None,
        })
        .map(|service| {
            let said = t
                .with(
                    "hub-unreachable",
                    "{{service}} hub is unreachable (no metrics within 1.5 s).",
                    &[("service", service)],
                )
                .into_owned();
            view! { <p class="dk-empty">{desk::badge(said, Tone::Bad)}</p> }
        })
        .collect_view();
    let cards = snapshots(o).into_iter().map(process).collect_view();
    view! { {down} {refusals(o)} {cards} }.into_any()
}

fn errors(o: &Overview) -> AnyView {
    let t = use_t("f-perf");
    let mut all: Vec<(&data::Error, &str, u64)> =
        snapshots(o).into_iter().flat_map(|s| s.errors.iter().map(move |e| (e, s.service.as_str(), s.pid))).collect();
    all.sort_by(|a, b| b.0.at.total_cmp(&a.0.at));
    all.truncate(100);
    if all.is_empty() {
        return desk::empty(t.s("errors-empty", "No server errors since the processes started."));
    }
    let rows = all
        .iter()
        .map(|(e, service, pid)| {
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="dk-line">{desk::badge(e.status.to_string(), Tone::Bad)} <code>{e.route.clone()}</code> <span class="dk-note">{clock(e.at)} " · " {format!("{service}:{pid}")}</span></p>
                        <p><code>{e.message.clone()}</code></p>
                        {e.trace_id.as_ref().map(|id| view! { <p class="dk-note">{t.with("errors-trace", "trace {{id}}", &[("id", id)]).into_owned()}</p> })}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <p class="dk-note">{t.s("errors-note", "The 50 most recent 5xx errors held in each process’s memory. They reset when a process restarts.")}</p>
        <ul class="dk-rows">{rows}</ul>
    }
    .into_any()
}

fn redis(title: &str, plane: Option<&data::Plane>) -> AnyView {
    let t = use_t("f-perf");
    let body = match plane.and_then(|p| p.info.as_ref().map(|i| (p.ping, i))) {
        None => desk::empty(t.s("redis-unreachable", "Redis is not configured or did not answer.")),
        Some((ping, info)) => {
            let text = |k: &str| match info.get(k) {
                None | Some(Value::Null) => DASH.to_owned(),
                Some(Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
            };
            let n = |k: &str| {
                info.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0)
            };
            let (hits, misses) = (n("keyspace_hits"), n("keyspace_misses"));
            let max =
                if n("maxmemory") > 0.0 { text("maxmemory_human") } else { t.s("redis-no-max", "no max").to_owned() };
            pairs(vec![
                (t.s("redis-ping", "Ping").into(), ms(ping)),
                (t.s("redis-version", "Version").into(), text("redis_version")),
                (t.s("redis-uptime", "Uptime").into(), uptime(n("uptime_in_seconds"))),
                (t.s("redis-memory", "Memory").into(), format!("{} / {max}", text("used_memory_human"))),
                (t.s("redis-policy", "Eviction policy").into(), text("maxmemory_policy")),
                (t.s("redis-evicted", "Evicted keys").into(), int(n("evicted_keys"))),
                (t.s("redis-keys", "Keys").into(), int(n("keys"))),
                (t.s("redis-clients", "Clients").into(), int(n("connected_clients"))),
                (t.s("redis-ops", "Ops / sec").into(), int(n("instantaneous_ops_per_sec"))),
                (t.s("redis-commands", "Commands processed").into(), int(n("total_commands_processed"))),
                (
                    t.s("redis-hit", "Keyspace hit ratio").into(),
                    pct((hits + misses > 0.0).then_some(hits / (hits + misses) * 100.0), 1),
                ),
                (t.s("redis-rejected", "Rejected connections").into(), int(n("rejected_connections"))),
            ])
        }
    };
    view! { <article class="dk-sheet dk-section"><p><b>{title.to_owned()}</b></p>{body}</article> }.into_any()
}

fn runtime(o: &Overview, answers: &Answers) -> AnyView {
    let t = use_t("f-perf");
    let snaps = snapshots(o);
    let caches = if !o.redis.enabled {
        desk::empty(
            t.s("redis-off", "Redis is not configured (REDIS_URL unset); caches and rate limits are per-process."),
        )
    } else {
        let first = if o.redis.distinct {
            t.s("redis-cache-plane", "Cache plane")
        } else {
            t.s("redis-single", "Cache + state (one instance)")
        };
        let second = o.redis.distinct.then(|| redis(t.s("redis-state-plane", "State plane"), o.redis.state.as_ref()));
        view! { <div class="dk-charts">{redis(first, o.redis.cache.as_ref())} {second}</div> }.into_any()
    };
    // Every process in one container reads the same cgroup: one per service.
    let mut seen: Vec<&str> = Vec::new();
    let groups: Vec<AnyView> = snaps
        .iter()
        .filter_map(|s| s.cgroup.as_ref().map(|c| (s, c)))
        .filter(|(s, _)| {
            let new = !seen.contains(&s.service.as_str());
            seen.push(&s.service);
            new
        })
        .map(|(s, c)| {
            let none = t.s("no-limit-short", "no limit").to_owned();
            // The plural form of the whole number, with the figure itself in its place.
            let cores = |n: f64| {
                let whole = n.round().max(0.0) as usize;
                t.count("cg-cores", "{{count}} core", "{{count}} cores", whole).replacen(
                    &whole.to_string(),
                    &dec(n, 2),
                    1,
                )
            };
            let max = c.memory_max.map_or_else(|| none.clone(), |m| bytes(Some(m)));
            let count = |v: Option<f64>| v.map_or_else(|| DASH.to_owned(), int);
            let rows = vec![
                (t.s("cg-mem", "Memory").into(), format!("{} / {max}", bytes(c.memory_current))),
                (t.s("cg-anon", "Anon / file").into(), format!("{} / {}", bytes(c.memory_anon), bytes(c.memory_file))),
                (t.s("cg-oom", "OOM events / kills").into(), format!("{} / {}", count(c.oom), count(c.oom_kill))),
                (t.s("cg-cpu-quota", "CPU quota").into(), c.cpu_cores.map_or_else(|| none.clone(), cores)),
                (
                    t.s("cg-cpu-used", "CPU used (last minute)").into(),
                    c.cpu_cores_used_last_minute.map_or_else(|| DASH.to_owned(), cores),
                ),
                (
                    t.s("cg-periods", "Throttled periods").into(),
                    format!("{} / {}", count(c.nr_throttled), count(c.nr_periods)),
                ),
                (t.s("cg-throttled-pct", "Throttled (last minute)").into(), pct(c.throttled_pct_last_minute, 1)),
                (t.s("cg-throttled-time", "Throttled time").into(), ms(c.throttled_usec.map(|u| u / 1000.0))),
            ];
            let title = format!("{} · cgroup v{}", s.service, c.version);
            view! { <article class="dk-sheet dk-section"><p><b>{title}</b></p>{pairs(rows)}</article> }.into_any()
        })
        .collect();
    let groups = if groups.is_empty() {
        desk::empty(t.s("cgroup-none", "No cgroup information (not running in a Linux container)."))
    } else {
        view! { <div class="dk-charts">{groups}</div> }.into_any()
    };
    let gc_rows = snaps
        .iter()
        .map(|s| {
            let kind = |k: &str| s.gc.total.by_kind.get(k).map_or_else(|| DASH.to_owned(), |r| format!("{} · {}", int(r.count), ms(Some(r.pause_ms))));
            let last = s.gc.last_minute.as_ref().map_or_else(|| DASH.to_owned(), |l| format!("{} · {}", int(l.count), ms(Some(l.pause_ms))));
            view! {
                <tr>
                    {desk::cell(format!("{}:{}", s.service, s.pid))}
                    {desk::cell(kind("minor"))} {desk::cell(kind("major"))} {desk::cell(kind("incremental"))} {desk::cell(kind("weakcb"))}
                    {desk::cell(last)}
                </tr>
            }
            .into_any()
        })
        .collect();
    let gc = desk::table(
        t.s("gc-title", "Garbage collection"),
        vec![
            desk::col(t.s("col-process", "Process")),
            desk::col(t.s("col-gc-minor", "Minor")),
            desk::col(t.s("col-gc-major", "Major")),
            desk::col(t.s("col-gc-incremental", "Incremental")),
            desk::col(t.s("col-gc-weakcb", "Weak callbacks")),
            desk::col(t.s("col-gc-last-min", "Last minute")),
        ],
        gc_rows,
    );
    let heap = match answers.found::<Heap>(2) {
        None => desk::empty(t.s("heap-failed", "Could not load heap statistics.")),
        Some(h) => {
            let detached = int(h.heap.get("number_of_detached_contexts").copied().unwrap_or(0.0));
            let scope = t
                .with(
                    "heap-scope",
                    "Worker pid {{pid}} (the one that answered). Detached contexts: {{detached}}.",
                    &[("pid", &h.pid), ("detached", &detached)],
                )
                .into_owned();
            let rows = h
                .spaces
                .iter()
                .map(|s| {
                    view! {
                        <tr>
                            {desk::cell(view! { <code>{s.space_name.clone()}</code> })}
                            {figure(s.space_used_size, bytes(Some(s.space_used_size)), false)}
                            {figure(s.space_size, bytes(Some(s.space_size)), false)}
                            {figure(s.space_available_size, bytes(Some(s.space_available_size)), false)}
                        </tr>
                    }
                    .into_any()
                })
                .collect();
            let table = desk::table(
                t.s("heap-title", "V8 heap spaces"),
                vec![
                    desk::col(t.s("col-space", "Space")),
                    desk::num_col(t.s("col-used", "Used")),
                    desk::num_col(t.s("col-size", "Size")),
                    desk::num_col(t.s("col-available", "Available")),
                ],
                rows,
            );
            view! { <p class="dk-note">{scope}</p> {table} }.into_any()
        }
    };
    let os = o.processes.first().map(|p| &p.os).or_else(|| snaps.first().map(|s| &s.os)).map(|os| {
        let load = os.loadavg.iter().map(|n| dec(*n, 2)).collect::<Vec<_>>().join(" / ");
        desk::section(
            t.s("os-title", "Host"),
            view! { <div class="dk-sheet">{pairs(vec![
                (t.s("os-load", "Load average (1 / 5 / 15 min)").into(), load),
                (t.s("os-cpus", "CPUs visible").into(), int(os.cpus)),
                (t.s("os-mem", "Memory free / total").into(), format!("{} / {}", bytes(Some(os.freemem)), bytes(Some(os.totalmem)))),
            ])}</div> },
        )
    });
    view! {
        {desk::section("Redis", caches)}
        {desk::section(t.s("cgroup-title", "Container limits (cgroup)"), groups)}
        {desk::section(t.s("gc-title", "Garbage collection"), gc)}
        {desk::section(t.s("heap-title", "V8 heap spaces"), heap)}
        {os}
    }
    .into_any()
}

fn profiler() -> AnyView {
    let t = use_t("f-perf");
    let seconds = [5, 10, 20, 30]
        .into_iter()
        .map(|d: usize| {
            let said = t.count("profile-seconds", "{{count}} s", "{{count}} s", d).into_owned();
            view! { <option value=d.to_string() selected={d == 10}>{said}</option> }
        })
        .collect_view();
    view! {
        <p class="dk-note">{t.s("profile-intro", "Samples the JavaScript call stack of ONE web worker (whichever the cluster routes this request to; its pid is shown with the result) at 1 ms intervals. Users are not affected beyond a few percent of that worker’s CPU while it runs.")}</p>
        <div
            class="dk-section"
            data-profiler=""
            data-busy-said=t.s("profile-busy", "A profile is already running on that worker. Try again in a moment.")
            data-failed=t.s("profile-failed", "Profiling failed.")
            data-saved=t.s("profile-saved", "Saved {{name}}. Open it in Chrome DevTools, Performance tab.")
            data-running=t.s("desk-profile-running", "Profiling for {{count}} s…")
            data-result=t.s("desk-profile-result", "Top functions by self time (worker pid {{pid}}, {{count}} s)")
            data-meta=t.s("desk-profile-meta", "{{samples}} samples; the worker was idle {{idle}}% of the time.")
            data-empty=t.s("profile-empty", "No samples were captured.")
            data-function=t.s("col-function", "Function")
            data-location=t.s("col-location", "Location")
            data-self-time=t.s("col-self-time", "Self time")
            data-self-pct=t.s("col-self-pct", "Self %")
            data-samples=t.s("col-samples", "Samples")
        >
            <div class="dk-filters">
                <label class="dk-field">
                    <span>{t.s("profile-duration", "Duration")}</span>
                    <select data-profile-seconds="" aria-label=t.s("profile-duration-label", "Profile duration in seconds")>{seconds}</select>
                </label>
                <button type="button" class="dk-btn dk-btn--primary" data-profile="download">{t.s("profile-capture", "Capture CPU profile")}</button>
                <button type="button" class="dk-btn" data-profile="summary">{t.s("profile-summarise", "Capture & summarise")}</button>
            </div>
            <p class="dk-note">{t.s("profile-hint", "The downloaded .cpuprofile opens in Chrome DevTools: Performance tab, Load profile.")}</p>
            <div class="dk-section" data-profile-out="" role="status"></div>
        </div>
    }
    .into_any()
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-perf");
    let tab = tab_of(address);
    let tabs = desk::tabs(
        t.s("page-tabs", "Performance views"),
        HERE,
        "tab",
        tab,
        vec![
            ("overview", t.s("tab-overview", "Overview").to_owned(), None),
            ("routes", t.s("tab-routes", "Routes").to_owned(), None),
            ("database", t.s("tab-database", "Database").to_owned(), None),
            ("processes", t.s("tab-processes", "Processes").to_owned(), None),
            ("errors", t.s("tab-errors", "Errors").to_owned(), None),
            ("runtime", t.s("tab-runtime", "Runtime").to_owned(), None),
            ("profiler", t.s("tab-profiler", "Profiler").to_owned(), None),
        ],
    );
    let again = href(HERE, &[("tab", (tab != "overview").then_some(tab)), ("q", address.query("q"))]);
    let actions = (tab != "profiler").then(|| {
        let auto = !matches!(tab, "database" | "runtime");
        view! {
            <label class="dk-check">
                <input type="checkbox" data-dk-every="10" checked=auto />
                <span>{t.s("auto-refresh", "Auto-refresh every 10 seconds")}</span>
            </label>
            <a class="dk-btn" href=localized(&again)>{t.s("refresh", "Refresh")}</a>
        }
    });
    let body = if tab == "profiler" {
        profiler()
    } else {
        match answers.found::<Overview>(1) {
            None => desk::empty(t.s("load-failed", "Could not load performance data.")),
            Some(o) => match tab {
                "routes" => routes(&o, address),
                "database" => database(&o, answers),
                "processes" => processes(&o),
                "errors" => errors(&o),
                "runtime" => runtime(&o, answers),
                _ => overview(&o),
            },
        }
    };
    let mut frame = Frame::of(HERE).title(t.s("page-title", "Performance"));
    if let Some(actions) = actions {
        frame = frame.actions(actions);
    }
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up_the_refusals_of_all_processes_as_the_react_page_does() {
        let of = |rows: &[(&str, f64)]| rows.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect::<BTreeMap<_, _>>();
        let one = of(&[("refused|worlds|full|0.6.3", 2.0), ("ratelimit.rejected", 9.0)]);
        let two = of(&[("refused|worlds|full|0.6.3", 3.0), ("refused|cloud-saves|conflict|older", 7.0)]);
        let row = |api: &str, code: &str, version: &str, n| ([api, code, version].map(str::to_owned), n);
        assert_eq!(
            sum_refusals([&one, &two]),
            [row("cloud-saves", "conflict", "older", 7.0), row("worlds", "full", "0.6.3", 5.0)]
        );
    }
}
