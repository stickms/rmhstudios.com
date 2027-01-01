//! /admin/alarms (`alarms.tsx`, `components/admin/oncall/`): what the watchdog has open, the check-ins, the metrics
//! behind the threshold alarms and their rules. `?alarm=KEY` (the Discord alert's button) puts that alarm first and
//! marks it; `?show=open|resolved|all`, `?q=` and `?range=1h|24h|7d` are the filters. Draws itself again every 30 s.

use std::collections::BTreeMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::RelativeTime;

const RUNBOOK: &str = "https://github.com/stickms/rmhstudios.com/blob/main/docs/runbooks/oncall";
const DAY_MS: f64 = 86_400_000.0;
const HERE: &str = "/admin/alarms";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Oncall {
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    now: f64,
    #[serde(default)]
    alarms: Vec<Alarm>,
    #[serde(default)]
    heartbeats: Vec<Heartbeat>,
    #[serde(default)]
    remediations: BTreeMap<String, Available>,
}

#[derive(Deserialize)]
struct Available {
    available: bool,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct Actor {
    by: String,
    at: f64,
    via: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alarm {
    key: String,
    id: String,
    sev: u64,
    title: String,
    #[serde(default)]
    detail: String,
    runbook: Option<String>,
    #[serde(default)]
    source: String,
    state: String,
    fired_at: f64,
    updated_at: f64,
    resolved_at: Option<f64>,
    acked: Option<Actor>,
    escalated: Option<Actor>,
    #[serde(default)]
    page_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Heartbeat {
    name: String,
    max_age_ms: f64,
    last_seen: Option<f64>,
}

#[derive(Deserialize)]
struct Rules {
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    key: String,
    id: String,
    title: String,
    metric: String,
    dim: Option<String>,
    unit: String,
    sev: u64,
    threshold: f64,
    code_threshold: f64,
    for_minutes: f64,
    muted: bool,
    overridden: bool,
    #[serde(default)]
    evaluations: Vec<Evaluation>,
}

#[derive(Deserialize)]
struct Evaluation {
    current: Option<f64>,
    active: bool,
}

#[derive(Deserialize)]
struct SeriesAnswer {
    series: Vec<Series>,
    #[serde(default)]
    deploys: Vec<Deploy>,
}

#[derive(Deserialize)]
struct Deploy {
    at: f64,
    sha: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Series {
    unit: String,
    title: String,
    #[serde(default)]
    worst_of: bool,
    #[serde(default)]
    thresholds: Vec<Threshold>,
    points: Vec<Point>,
}

#[derive(Deserialize)]
struct Threshold {
    value: f64,
    label: String,
    muted: bool,
}

#[derive(Deserialize)]
struct Point {
    t: f64,
    v: f64,
}

fn range_of(address: &Address) -> &'static str {
    match address.query("range") {
        Some("1h") => "1h",
        Some("7d") => "7d",
        _ => "24h",
    }
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([
        "/api/admin/oncall".to_owned(),
        "/api/admin/oncall-rules".to_owned(),
        href("/api/admin/oncall-series", &[("range", Some(range_of(address)))]),
    ])
}

fn at(ms: f64) -> AnyView {
    let moment = Moment::from_ms(ms as i64);
    view! { <RelativeTime at=moment /> }.into_any()
}

/// A metric's value as the rules say it (`formatValue`).
fn value(v: Option<f64>, unit: &str) -> String {
    match v {
        None => "—".to_owned(),
        Some(v) if unit == "ms" && v >= 10_000.0 => format!("{:.0} s", v / 1000.0),
        Some(v) if unit == "ms" && v >= 1000.0 => format!("{:.1} s", v / 1000.0),
        Some(v) if unit == "ms" => format!("{v:.0} ms"),
        Some(v) if unit == "%" => format!("{}%", desk::decimal((v * 10.0).round() / 10.0)),
        Some(v) => format!("{v:.0}"),
    }
}

fn rank(a: &Alarm) -> u8 {
    match (a.state.as_str(), a.acked.is_some()) {
        ("resolved", _) => 3,
        (_, true) => 1,
        _ if a.sev <= 2 => 0,
        _ => 2,
    }
}

fn late(h: &Heartbeat, now: f64) -> bool {
    h.last_seen.is_some_and(|seen| now - seen > h.max_age_ms)
}

fn actor(a: &Actor) -> String {
    let t = use_t("f-oncall");
    if a.via.as_deref() == Some("web") {
        a.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| "an admin".to_owned())
    } else {
        t.with("discord-user", "Discord user {{id}}", &[("id", &a.by)]).into_owned()
    }
}

fn runbook(a: &Alarm) -> Option<String> {
    if let Some(url) = a.runbook.as_ref().filter(|r| r.starts_with("https://")) {
        return Some(url.clone());
    }
    let name = a.runbook.as_deref().unwrap_or(&a.id);
    let safe = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c));
    safe.then(|| format!("{RUNBOOK}/{}.md", name.trim_end_matches(".md")))
}

/// The remediations an alarm offers (`lib/oncall/remediations.ts`): id, label, question, what follows.
fn remedies(alarm: &str) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let t = use_t("f-oncall");
    let mut out = Vec::new();
    if ["D01", "D02", "D03", "D04"].contains(&alarm) {
        out.push((
            "deploy.rerun",
            t.s("rem-deploy-label", "Re-run deploy"),
            t.s("rem-deploy-title", "Re-run the deploy?"),
            t.s("rem-deploy-body", "Starts the deploy workflow on main again. It builds, tests and ships the latest commit, so a fix pushed since the failure goes out with it."),
        ));
    }
    if ["A15", "B13"].contains(&alarm) {
        out.push((
            "outbox.requeue-dead",
            t.s("rem-outbox-label", "Requeue dead events"),
            t.s("rem-outbox-title", "Requeue dead outbox events?"),
            t.s(
                "rem-outbox-body",
                "Gives every dead outbox event another round of delivery attempts. Delivered events are not touched.",
            ),
        ));
    }
    if ["A16", "B06", "B13"].contains(&alarm) {
        out.push((
            "jobs.retry-failed",
            t.s("rem-jobs-label", "Retry failed jobs"),
            t.s("rem-jobs-title", "Retry failed jobs?"),
            t.s(
                "rem-jobs-body",
                "Retries the newest failed jobs, up to 100 per queue, in every queue that has failures.",
            ),
        ));
    }
    out
}

fn card(a: &Alarm, now: f64, available: &BTreeMap<String, Available>, focused: bool) -> AnyView {
    let t = use_t("f-oncall");
    let resolved = a.state == "resolved";
    let phase = match rank(a) {
        0 => desk::badge(t.s("phase-paging", "Paging — not acknowledged"), Tone::Bad),
        1 => desk::badge(t.s("phase-acked", "Acknowledged"), Tone::Plain),
        2 => desk::badge(t.s("phase-firing", "Firing"), Tone::Warn),
        _ => desk::badge(t.s("phase-resolved", "Resolved"), Tone::Good),
    };
    let sev = t.with("sev", "SEV{{sev}}", &[("sev", &a.sev)]).into_owned();
    let last = if resolved {
        let minutes = (((a.resolved_at.unwrap_or(now) - a.fired_at) / 60_000.0).round() as i64).max(1);
        let after =
            t.with("resolved-after", "{{when}}, after {{minutes}} min", &[("when", &""), ("minutes", &minutes)]);
        view! { {at(a.resolved_at.unwrap_or(a.updated_at))} {after.into_owned()} }.into_any()
    } else {
        match &a.acked {
            Some(by) => view! { {actor(by)} ", " {at(by.at)} }.into_any(),
            None => view! { "—" }.into_any(),
        }
    };
    let last_label = if resolved { t.s("resolved-at", "Resolved") } else { t.s("acked-by", "Acknowledged by") };
    let act = |label: &'static str, action: &str| {
        Act::post(label, "/api/admin/oncall/alarm").body(json!({ "key": a.key, "action": action }))
    };
    let mut buttons: Vec<AnyView> = Vec::new();
    if a.state == "firing" {
        if a.acked.is_none() {
            buttons.push(act(t.s("ack", "Acknowledge"), "ack").view());
        }
        if a.sev > 1 {
            buttons.push(
                act(t.s("escalate", "Escalate"), "escalate")
                    .ask(
                        t.s("confirm-escalate-title", "Escalate to Sev1?"),
                        t.s(
                            "confirm-escalate-body",
                            "This pages everyone, clears any acknowledgement and keeps paging until someone takes it.",
                        ),
                    )
                    .danger()
                    .view(),
            );
        }
        buttons.push(
            act(t.s("resolve", "Resolve"), "resolve")
                .ask(
                    t.s("confirm-resolve-title", "Resolve this alarm?"),
                    t.s("confirm-resolve-body", "It closes the alert in Discord. If the check is still failing, the alarm fires again on its next run."),
                )
                .view(),
        );
        for (id, label, question, about) in remedies(&a.id) {
            let can = available.get(id);
            if can.is_some_and(|c| c.available) {
                buttons.push(
                    Act::post(label, "/api/admin/oncall/remediate")
                        .body(json!({ "key": a.key, "action": id }))
                        .ask(question, about)
                        .danger()
                        .view(),
                );
            } else {
                let why = can.and_then(|c| c.reason.clone());
                buttons.push(
                    view! {
                        <span>
                            <button type="button" class="dk-btn" disabled="">{label}</button>
                            {why.map(|why| view! { <span class="dk-note">{why}</span> })}
                        </span>
                    }
                    .into_any(),
                );
            }
        }
    }
    let book = runbook(a).map(|url| {
        view! { <a class="dk-btn dk-btn--quiet" href=url target="_blank" rel="noreferrer">{t.s("runbook", "Runbook")}</a> }
    });
    let escalated = a.escalated.as_ref().map(|by| {
        let said =
            t.with("escalated-by", "Escalated to Sev1 by {{who}}, {{when}}", &[("who", &actor(by)), ("when", &"")]);
        view! { <p class="dk-line">{desk::badge(said.into_owned(), Tone::Bad)} {at(by.at)}</p> }
    });
    view! {
        <li id=format!("alarm-{}", a.key) class=focused.then_some("dk-focus") aria-current=focused.then_some("true") data-again="">
            <div class="dk-rows__what">
                <p class="dk-line">
                    {desk::badge(sev, if a.sev <= 2 { Tone::Bad } else { Tone::Warn })} {phase} <code>{a.key.clone()}</code>
                </p>
                <p><b>{a.title.clone()}</b></p>
                {(!a.detail.is_empty()).then(|| view! { <p class="dk-quote">{a.detail.clone()}</p> })}
                <p class="dk-line dk-note">
                    <span>{t.s("since", "Since")} " " {at(a.fired_at)}</span>
                    <span>{t.s("source", "Source")} " " {a.source.clone()}</span>
                    <span>{t.s("pages", "Pages sent")} " " {a.page_count}</span>
                    <span>{last_label} " " {last}</span>
                </p>
                {escalated}
                <div class="dk-rows__do">{buttons} {book}</div>
            </div>
        </li>
    }
    .into_any()
}

/// The next 1, 2, 2.5, 5 or 10 × 10ⁿ at or above `v`.
fn nice(v: f64) -> f64 {
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|m| m * p).find(|top| *top >= v).unwrap_or(10.0 * p)
}

fn chart(s: &Series, deploys: &[Deploy]) -> AnyView {
    let t = use_t("f-oncall");
    let title = if s.worst_of {
        t.with("chart-worst", "{{title}} — worst of each", &[("title", &s.title)]).into_owned()
    } else {
        s.title.clone()
    };
    if s.points.len() < 2 {
        let none = t.s(
            "chart-empty-2",
            "No data for this metric yet. It appears a few minutes after the metric first sees traffic.",
        );
        return view! { <figure class="dk-chart"><figcaption><span>{title}</span></figcaption><p class="dk-note">{none}</p></figure> }
            .into_any();
    }
    let latest = s.points.last().map(|p| p.v);
    let most = s.points.iter().map(|p| p.v).chain(s.thresholds.iter().map(|th| th.value)).fold(1e-9, f64::max);
    let top = nice(most * 1.05);
    let (t0, t1) = (s.points[0].t, s.points[s.points.len() - 1].t);
    let x = move |ts: f64| (ts - t0) / (t1 - t0).max(1.0) * 1000.0;
    let y = move |v: f64| 8.0 + (1.0 - v / top) * 144.0;
    let line = s.points.iter().map(|p| format!("{:.1},{:.1}", x(p.t), y(p.v))).collect::<Vec<_>>().join(" ");
    let marks: Vec<&Deploy> = deploys.iter().filter(|d| d.at >= t0 && d.at <= t1).collect();
    let label = t.with(
        "chart-label-data",
        "{{title}}, latest {{value}}. Open Show data to read earlier points.",
        &[("title", &title), ("value", &value(latest, &s.unit))],
    );
    let thresholds = s
        .thresholds
        .iter()
        .map(|th| {
            let said = if th.muted {
                t.with("chart-threshold-muted", "{{rule}} (muted)", &[("rule", &th.label)])
            } else {
                t.with(
                    "chart-threshold",
                    "Alarm above {{value}} · {{rule}}",
                    &[("value", &value(Some(th.value), &s.unit)), ("rule", &th.label)],
                )
            };
            view! { <li class="dk-note">"┄ " {said.into_owned()}</li> }
        })
        .collect_view();
    let dashes = s
        .thresholds
        .iter()
        .map(|th| {
            let at = format!("{:.1}", y(th.value));
            view! { <line x1="0" x2="1000" y1=at.clone() y2=at stroke="currentColor" stroke-dasharray="5 4" vector-effect="non-scaling-stroke" /> }
        })
        .collect_view();
    let shipped = marks
        .iter()
        .map(|d| {
            let at = format!("{:.1}", x(d.at));
            let said = format!("{} ({})", d.sha, d.status);
            view! { <line x1=at.clone() x2=at y1="0" y2="160" stroke="currentColor" stroke-opacity="0.5" vector-effect="non-scaling-stroke"><title>{said}</title></line> }
        })
        .collect_view();
    let deployed = (!marks.is_empty()).then(|| {
        let n = marks.len();
        let said = t.count("chart-deploys", "{{n}} deploy", "{{n}} deploys", n).replace("{{n}}", &n.to_string());
        view! { <li class="dk-note">"│ " {said}</li> }
    });
    let rows = s
        .points
        .iter()
        .rev()
        .map(|p| {
            let when = Moment::from_ms(p.t as i64).iso();
            view! { <tr>{desk::cell(desk::when(&when))}<td data-num="" data-v=p.v.to_string()>{value(Some(p.v), &s.unit)}</td></tr> }
                .into_any()
        })
        .collect();
    let data = desk::table(
        title.clone(),
        vec![desk::col(t.s("desk-time", "Time")), desk::num_col(t.s("desk-value", "Value"))],
        rows,
    );
    view! {
        <figure class="dk-chart">
            <figcaption>
                <span>{title.clone()}</span>
                <span>{t.s("chart-latest", "Latest")} " " <b>{value(latest, &s.unit)}</b></span>
            </figcaption>
            <div class="dk-plot">
                <span class="dk-note" aria-hidden="true">{value(Some(top), &s.unit)}</span>
                <svg viewBox="0 0 1000 160" preserveAspectRatio="none" role="img" aria-label=label.into_owned()>
                    {dashes}
                    {shipped}
                    <polyline points=line fill="none" stroke="var(--site-accent)" stroke-width="2" vector-effect="non-scaling-stroke" />
                </svg>
            </div>
            <ul class="dk-line">{thresholds} {deployed}</ul>
            <details>
                <summary>{t.s("chart-show-data", "Show data")}</summary>
                {data}
            </details>
        </figure>
    }
    .into_any()
}

fn rule(r: &Rule) -> AnyView {
    let t = use_t("f-oncall");
    let worst = r.evaluations.iter().filter_map(|e| e.current).reduce(f64::max);
    let firing = r.evaluations.iter().any(|e| e.active);
    let state = if r.muted {
        desk::badge(t.s("rule-muted", "Muted"), Tone::Plain)
    } else if firing {
        desk::badge(t.s("rule-firing", "Over threshold"), Tone::Bad)
    } else {
        desk::badge(t.s("rule-ok", "OK"), Tone::Good)
    };
    let dim = r
        .dim
        .as_deref()
        .filter(|d| !d.is_empty())
        .map(|d| format!(" ({})", if d == "*" { t.s("rule-each", "each") } else { d }));
    let unit = if r.unit == "ms" || r.unit == "%" { r.unit.clone() } else { String::new() };
    let above = t.with("rule-threshold", "Alarm above ({{unit}})", &[("unit", &unit)]).into_owned();
    let kept = (r.threshold != r.code_threshold).then_some(r.threshold);
    let patch = |label: &'static str, threshold: Option<f64>, muted: bool| {
        Act::new(label, "PATCH", "/api/admin/oncall-rules")
            .body(json!({ "key": r.key, "threshold": threshold, "muted": muted }))
            .done(t.s("rule-saved", "Alarm rule saved."))
            .view()
    };
    let mute = if r.muted {
        patch(t.s("rule-unmute", "Unmute"), kept, false)
    } else {
        patch(t.s("rule-mute", "Mute"), kept, true)
    };
    let reset = r.overridden.then(|| patch(t.s("rule-reset", "Reset to code"), None, false));
    let minutes = t.with("rule-minutes", "{{n}} min", &[("n", &desk::decimal(r.for_minutes))]).into_owned();
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <b>{r.title.clone()}</b>
                    {desk::badge(t.with("sev", "SEV{{sev}}", &[("sev", &r.sev)]).into_owned(), if r.sev <= 2 { Tone::Bad } else { Tone::Warn })}
                    {state}
                </p>
                <p class="dk-note"><code>{r.id.clone()} " · " {r.metric.clone()} {dim}</code></p>
                <p class="dk-line dk-note">
                    <span>{t.s("rule-current", "Now")} " " <b>{value(worst, &r.unit)}</b></span>
                    <span>{t.s("rule-window", "Window")} " " {minutes}</span>
                    <span>{t.s("rule-code", "In code")} " " {value(Some(r.code_threshold), &r.unit)}</span>
                </p>
            </div>
            <form class="dk-line" data-send="PATCH" data-to="/api/admin/oncall-rules" data-said=t.s("rule-saved", "Alarm rule saved.")>
                <input type="hidden" name="key" value=r.key.clone() />
                <input type="hidden" name="muted" data-as="bool" value=r.muted.to_string() />
                {desk::field(above, view! { <input type="number" name="threshold" min="0" step="any" required="" value=r.threshold.to_string() /> })}
                <button type="submit" class="dk-btn">{t.s("rule-save", "Save threshold")}</button>
            </form>
            <div class="dk-rows__do">{mute} {reset}</div>
        </li>
    }
    .into_any()
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-oncall");
    let frame = Frame::of(HERE).title(t.s("page-title", "On-call alarms")).actions(view! {
        <a class="dk-btn" href=localized(&address.whole())>{t.s("refresh", "Refresh")}</a>
        <input type="checkbox" hidden="" checked="" data-dk-every="30" />
    });
    let data = match answers.found::<Oncall>(1) {
        Some(data) if data.ok => data,
        other => {
            let missing = other.and_then(|o| o.error).as_deref() == Some("not_configured");
            let (title, body) = if missing {
                (
                    t.s("not-configured-title", "On-call watchdog not configured"),
                    t.s("not-configured-body", "Set ONCALL_URL and ONCALL_SIGNING_SECRET in .env.production and restart web. Paging itself does not depend on this page."),
                )
            } else {
                (
                    t.s("unreachable-title", "Watchdog unreachable"),
                    t.s("unreachable-body", "The watchdog did not answer. Paging runs on the watchdog itself, so alerts still reach #rmh-oncall — check there."),
                )
            };
            return desk::page(address, answers, frame, desk::section(title, view! { <p class="dk-empty">{body}</p> }));
        }
    };
    let now = data.now;
    let open = data.alarms.iter().filter(|a| a.state == "firing").count();
    let paging = data.alarms.iter().filter(|a| rank(a) == 0).count();
    let resolved: Vec<&Alarm> = data.alarms.iter().filter(|a| a.state == "resolved").collect();
    let day = resolved.iter().filter(|a| now - a.resolved_at.unwrap_or(0.0) < DAY_MS).count();
    let lates = data.heartbeats.iter().filter(|h| late(h, now)).count();
    let figure = |label: &str, n: usize| (label.to_owned(), desk::num(n as u64), String::new());
    let figures = desk::stats(vec![
        figure(t.s("kpi-paging", "Paging (unacked)"), paging),
        figure(t.s("kpi-open", "Open alarms"), open),
        figure(t.s("kpi-resolved", "Resolved (24h)"), day),
        figure(t.s("kpi-heartbeats", "Check-ins late"), lates),
    ]);

    let key = address.query("alarm");
    let focused = key.and_then(|key| data.alarms.iter().find(|a| a.key == key));
    let show = match address.query("show") {
        Some("resolved") => "resolved",
        Some("all") => "all",
        Some("open") => "open",
        _ if focused.is_some_and(|a| a.state == "resolved") => "all",
        _ => "open",
    };
    let q = address.query("q").map(str::trim).unwrap_or_default().to_owned();
    let needle = q.to_lowercase();
    let mut shown: Vec<&Alarm> = data
        .alarms
        .iter()
        .filter(|a| (show != "open" || a.state == "firing") && (show != "resolved" || a.state == "resolved"))
        .filter(|a| {
            needle.is_empty()
                || format!("{} {} {} {}", a.key, a.title, a.detail, a.source).to_lowercase().contains(&needle)
        })
        .collect();
    shown.sort_by(|a, b| {
        let first = |x: &Alarm| Some(x.key.as_str()) != key;
        first(a).cmp(&first(b)).then(rank(a).cmp(&rank(b))).then(a.sev.cmp(&b.sev)).then_with(|| {
            if a.state == "resolved" {
                b.resolved_at.unwrap_or(0.0).total_cmp(&a.resolved_at.unwrap_or(0.0))
            } else {
                a.fired_at.total_cmp(&b.fired_at)
            }
        })
    });
    let tab = |value: &'static str, said: &str, count: Option<usize>| (value, said.to_owned(), count.map(|n| n as u64));
    let tabs = desk::tabs(
        t.s("alarms-filter", "Which alarms to show"),
        HERE,
        "show",
        show,
        vec![
            tab("open", t.s("filter-open", "Open"), Some(open)),
            tab("resolved", t.s("filter-resolved", "Resolved"), Some(resolved.len())),
            tab("all", t.s("filter-all", "All"), None),
        ],
    );
    let search = desk::filters(
        HERE,
        vec![("show", show.to_owned()), ("range", range_of(address).to_owned())],
        view! { {desk::field(t.s("alarms-search", "Search alarms"), view! { <input type="search" name="q" value=q.clone() /> })} },
    );
    let list = if shown.is_empty() {
        desk::empty(match show {
            _ if !q.is_empty() => t.s("alarms-none-match", "No alarms match that search."),
            "resolved" => t.s("alarms-none-resolved", "Nothing resolved in the last 14 days."),
            "open" => t.s("open-empty", "Nothing firing."),
            _ => t.s("alarms-none", "No alarms in the last 14 days."),
        })
    } else {
        let cards = shown.iter().map(|a| card(a, now, &data.remediations, Some(a.key.as_str()) == key)).collect_view();
        view! { <ul class="dk-rows">{cards}</ul> }.into_any()
    };
    let alarms = desk::section(t.s("alarms-title", "Alarms"), view! { {tabs} {search} {list} });

    let beats = data
        .heartbeats
        .iter()
        .map(|h| {
            let health = if late(h, now) {
                desk::badge(t.s("hb-late", "Late"), Tone::Bad)
            } else if h.last_seen.is_some() {
                desk::badge(t.s("hb-ok", "OK"), Tone::Good)
            } else {
                desk::badge(t.s("hb-waiting", "Not reporting yet"), Tone::Plain)
            };
            let said = match h.last_seen {
                None => view! { {t.s("hb-never", "No check-in yet — not watched until the first one.")} }.into_any(),
                Some(seen) => {
                    let limit = (h.max_age_ms / 60_000.0).round() as i64;
                    let said = t.with("hb-last", "Last {{when}} · pages after {{limit}} min of silence", &[("when", &""), ("limit", &limit)]);
                    view! { {at(seen)} " · " {said.into_owned()} }.into_any()
                }
            };
            view! { <li><div class="dk-rows__what"><p class="dk-line"><code>{h.name.clone()}</code> {health}</p><p class="dk-note">{said}</p></div></li> }
        })
        .collect_view();
    let beats = desk::section(
        t.s("heartbeats-title", "Check-ins"),
        view! {
            <p class="dk-note">{t.s("heartbeats-body", "Senders on the VPS check in with the watchdog; silence past the limit pages.")}</p>
            <ul class="dk-rows">{beats}</ul>
        },
    );

    let range = range_of(address);
    let ranges = desk::tabs(
        t.s("metrics-range", "Time range"),
        HERE,
        "range",
        range,
        // The first is the bare address, which is 24 hours.
        vec![
            ("24h", t.s("range-24h", "24 hours").to_owned(), None),
            ("1h", t.s("range-1h", "1 hour").to_owned(), None),
            ("7d", t.s("range-7d", "7 days").to_owned(), None),
        ],
    );
    let charts = match answers.found::<SeriesAnswer>(3) {
        None => desk::empty(t.s("metrics-failed", "Could not load the metrics. Refresh to try again.")),
        Some(of) => {
            let charts = of.series.iter().map(|s| chart(s, &of.deploys)).collect_view();
            view! { <div class="dk-charts">{charts}</div> }.into_any()
        }
    };
    let metrics = desk::section(
        t.s("metrics-title", "Metrics"),
        view! {
            <p class="dk-note">{t.s("metrics-body-2", "Response times, page loads, LLM calls and the games’ crossing, with each alarm’s threshold as a dashed line.")}</p>
            {ranges}
            {charts}
        },
    );

    let rules = match answers.found::<Rules>(2) {
        None => desk::empty(t.s("rules-failed", "Could not load the alarm rules. Refresh to try again.")),
        Some(of) => {
            let rows = of.rules.iter().map(rule).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let rules = desk::section(
        t.s("rules-title", "Alarm rules"),
        view! {
            <p class="dk-note">{t.s("rules-body", "Thresholds over the one-minute metrics history. Defaults live in lib/ops/alarm-rules.ts; a change here overrides the code until you reset it.")}</p>
            {rules}
        },
    );
    let said = t.s("refreshed", "Updated {{when}} · refreshes every 30s");
    let updated = match said.split_once("{{when}}") {
        Some((before, after)) => view! { <p class="dk-note">{before} {at(now)} {after}</p> }.into_any(),
        None => view! { <p class="dk-note">{said}</p> }.into_any(),
    };
    desk::page(address, answers, frame, view! { {updated} {figures} {alarms} {beats} {metrics} {rules} })
}
