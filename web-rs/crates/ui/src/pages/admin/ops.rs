//! /admin/canvas, /admin/deepseek, /admin/outbox and /admin/studio-challenges (`canvas.tsx`, `deepseek.tsx`,
//! `outbox.tsx`, `studio-challenges.tsx` and their components). `browser/admin_ops.rs` does what the desk's script
//! cannot: the sample upload, the chart's readout.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use super::parts;
use crate::address::{Address, href, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;

pub(crate) const SHEET: &str =
    concat!(include_str!("../../../sheets/admin.css"), include_str!("../../../sheets/admin_ops.css"));

// ── Canvas and context notes ──

#[derive(Deserialize)]
struct Events {
    events: Vec<CanvasEvent>,
}

#[derive(Deserialize)]
struct CanvasEvent {
    id: String,
    title: String,
    width: u32,
    phase: String,
    placements: u64,
}

#[derive(Deserialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    body: String,
    helpful_count: u64,
    not_count: u64,
    hidden: bool,
    post_excerpt: String,
}

fn filter_of(address: &Address) -> &'static str {
    match address.query("filter") {
        Some("pending") => "pending",
        Some("hidden") => "hidden",
        _ => "shown",
    }
}

fn notes_open(address: &Address) -> bool {
    address.query("tab") == Some("notes")
}

pub(in super::super) fn canvas_asks(address: &Address) -> Vec<String> {
    if notes_open(address) {
        desk::asks([["/api/admin/context-notes?filter=", filter_of(address)].concat()])
    } else {
        desk::asks(["/api/admin/canvas".to_owned()])
    }
}

pub(in super::super) fn canvas(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-canvas");
    let notes = notes_open(address);
    let tabs = desk::tabs(
        t.s("admin-tabs", "Canvas admin sections"),
        "/admin/canvas",
        "tab",
        if notes { "notes" } else { "canvas" },
        vec![
            ("canvas", t.s("admin-tab-canvas", "Canvas").to_owned(), None),
            ("notes", t.s("admin-tab-notes", "Context notes").to_owned(), None),
        ],
    );
    let body = if notes { notes_panel(address, answers) } else { canvas_panel(answers) };
    let frame = Frame::of("/admin/canvas").title(t.s("admin-page-title", "Canvas and context notes"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn canvas_panel(answers: &Answers) -> AnyView {
    let t = use_t("f-canvas");
    let failed = t.s("admin-error", "Something went wrong");
    let title_label = t.s("admin-title-label", "Event title");
    let sizes = [64, 128, 256]
        .into_iter()
        .map(|size: u32| {
            view! {
                <label class="dk-check">
                    <input type="radio" name="size" value=size.to_string() data-as="number" checked={size == 128} />
                    {format!("{size} × {size}")}
                </label>
            }
        })
        .collect_view();
    let form = view! {
        <form
            class="dk-form"
            data-send="POST"
            data-to="/api/admin/canvas"
            data-said=t.s("admin-created", "Canvas event scheduled")
            data-failed=failed
        >
            <h2>{t.s("admin-new", "Start a canvas event")}</h2>
            <input name="title" required maxlength="80" aria-label=title_label placeholder=title_label />
            <div class="dk-line" role="radiogroup" aria-label=t.s("admin-size", "Canvas size")>{sizes}</div>
            <div class="dk-form__row">
                {desk::field(
                    t.s("admin-cooldown", "Minutes between pixels"),
                    view! { <input type="number" name="cooldownMinutes" required min="1" max="120" value="5" /> },
                )}
                {desk::field(
                    t.s("admin-start", "Starts"),
                    view! { <input type="datetime-local" name="startsAt" data-as="time" required /> },
                )}
                {desk::field(
                    t.s("admin-end", "Ends"),
                    view! { <input type="datetime-local" name="endsAt" data-as="time" required /> },
                )}
            </div>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("admin-create", "Schedule event")}</button>
        </form>
    };
    let list = match answers.found::<Events>(1) {
        None => desk::trouble(),
        Some(of) if of.events.is_empty() => parts::hollow(t.s("desk-no-events", "No canvas events yet."), "", None),
        Some(of) => {
            let delete = t.s("admin-delete", "Delete event");
            let rows = of
                .events
                .into_iter()
                .map(|e| {
                    let line = t
                        .count(
                            "admin-row",
                            "{{size}}px, {{phase}}, {{count}} pixel placed",
                            "{{size}}px, {{phase}}, {{count}} pixels placed",
                            e.placements as usize,
                        )
                        .replace("{{size}}", &e.width.to_string())
                        .replace("{{phase}}", &e.phase);
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <b dir="auto">{e.title}</b>
                                <span class="dk-note">{line}</span>
                            </div>
                            <div class="dk-rows__do">
                                {Act::new(delete, "DELETE", ["/api/admin/canvas/", &segment(&e.id)].concat())
                                    .ask(t.s("admin-confirm", "Delete this event and its history?"), "")
                                    .yes(delete)
                                    .danger()
                                    .failed(failed)
                                    .view()}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! { {form} {list} }.into_any()
}

fn notes_panel(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-canvas");
    let current = filter_of(address);
    let links = [
        ("shown", t.s("notes-shown", "Showing")),
        ("pending", t.s("notes-pending", "Awaiting ratings")),
        ("hidden", t.s("notes-hidden", "Hidden")),
    ]
    .into_iter()
    .map(|(value, said)| {
        let to = href("/admin/canvas", &[("tab", Some("notes")), ("filter", Some(value))]);
        view! { <a href=localized(&to) aria-current=(value == current).then_some("page")>{said}</a> }
    })
    .collect_view();
    let filters = view! { <nav class="dk-tabs" aria-label=t.s("notes-filter", "Note filter")>{links}</nav> };
    let list = match answers.found::<Notes>(1) {
        None => desk::trouble(),
        Some(of) if of.notes.is_empty() => desk::empty(t.s("notes-empty", "No notes here")),
        Some(of) => {
            let rows = of
                .notes
                .into_iter()
                .map(|n| {
                    let act = Act::new(
                        if n.hidden { t.s("notes-restore", "Restore") } else { t.s("notes-hide", "Hide") },
                        "PATCH",
                        ["/api/admin/context-notes/", &segment(&n.id)].concat(),
                    )
                    .body(json!({ "hidden": !n.hidden }))
                    .failed(t.s("admin-error", "Something went wrong"));
                    let act = if n.hidden { act } else { act.danger() };
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p dir="auto">{n.body}</p>
                                <p class="dk-quote dk-note" dir="auto">
                                    {t.with("notes-on-post", "On: {{post}}", &[("post", &n.post_excerpt)])}
                                </p>
                                <span class="dk-note">
                                    {t.with(
                                        "notes-counts",
                                        "{{up}} helpful, {{down}} not helpful",
                                        &[("up", &n.helpful_count), ("down", &n.not_count)],
                                    )}
                                </span>
                            </div>
                            <div class="dk-rows__do">{act.view()}</div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! { {filters} {list} }.into_any()
}

// ── DeepSeek balance ──

#[derive(Deserialize, Default)]
#[serde(default)]
struct Balance {
    live: Option<Live>,
    latest: Vec<Money>,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Live {
    is_available: bool,
    balances: Vec<Money>,
    fetched_at: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Money {
    currency: String,
    total_balance: f64,
    granted_balance: f64,
    topped_up_balance: f64,
}

#[derive(Deserialize)]
struct History {
    series: Vec<Series>,
}

#[derive(Deserialize)]
struct Series {
    currency: String,
    points: Vec<Point>,
    summary: Burn,
}

#[derive(Deserialize)]
struct Point {
    hour: String,
    total: f64,
    delta: Option<f64>,
    source: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Burn {
    spent: f64,
    topped_up: f64,
    per_hour: Option<f64>,
    per_day: Option<f64>,
    hours_remaining: Option<f64>,
    span_hours: f64,
}

const WINDOWS: [(&str, u32); 4] = [("24h", 24), ("7d", 168), ("30d", 720), ("90d", 2160)];

fn window_of(address: &Address) -> (&'static str, u32) {
    WINDOWS.into_iter().find(|(id, _)| address.query("window") == Some(id)).unwrap_or(WINDOWS[1])
}

pub(in super::super) fn deepseek_asks(address: &Address) -> Vec<String> {
    let (_, hours) = window_of(address);
    desk::asks(["/api/admin/deepseek/balance".to_owned(), format!("/api/admin/deepseek/history?hours={hours}")])
}

/// `$12.34`, with up to `digits` places, and never fewer than two.
fn money(n: Option<f64>, currency: &str, digits: usize) -> String {
    let Some(n) = n.filter(|n| n.is_finite()) else { return "—".to_owned() };
    let mut said = format!("{:.*}", digits.max(2), n.abs());
    while said.split_once('.').is_some_and(|(_, part)| part.len() > 2) && said.ends_with('0') {
        said.pop();
    }
    let (whole, part) = said.split_once('.').unwrap_or((&said, ""));
    let whole = desk::num(whole.parse().unwrap_or(0));
    let sign = if n < 0.0 && !said.trim_matches(['0', '.']).is_empty() { "-" } else { "" };
    match currency {
        "USD" => format!("{sign}${whole}.{part}"),
        "CNY" => format!("{sign}CN¥{whole}.{part}"),
        other => format!("{sign}{whole}.{part} {other}"),
    }
}

fn signed(n: Option<f64>, currency: &str) -> String {
    match n.filter(|n| n.is_finite()) {
        None => "—".to_owned(),
        Some(0.0) => money(Some(0.0), currency, 4),
        Some(n) => format!("{}{}", if n > 0.0 { "+" } else { "−" }, money(Some(n.abs()), currency, 4)),
    }
}

/// `3d 4h`: a projection, so no finer than the hour.
fn duration(hours: Option<f64>) -> String {
    let Some(hours) = hours.filter(|h| h.is_finite()) else { return "—".to_owned() };
    let total = hours.round().max(0.0) as u64;
    let (d, h) = (total / 24, total % 24);
    match total {
        0 => "<1h".to_owned(),
        _ if d >= 365 => format!("{}y+", (d + 182) / 365),
        _ if d > 0 => format!("{d}d {h}h"),
        _ => format!("{h}h"),
    }
}

/// The hour of a point, in UTC until the script rewrites the readout.
fn hour_said(at: &str) -> String {
    let day = Moment::read(at).map_or_else(String::new, |m| m.day(Day::Medium));
    format!("{day} {}", at.get(11..16).unwrap_or_default())
}

pub(in super::super) fn deepseek(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-deepseek");
    let frame = Frame::of("/admin/deepseek").title(t.s("page-title", "DeepSeek balance"));
    // The balance says what went wrong beside its snapshots, under a status that is not 200.
    let balance = answers.0.get(1).and_then(|a| {
        let said: Value = serde_json::from_slice(&a.body).ok()?;
        let mut balance: Balance = serde_json::from_value(said).ok()?;
        if !(200..300).contains(&a.status) && balance.error.is_none() {
            balance.error = Some(format!("http_{}", a.status));
        }
        Some(balance)
    });
    let Some(balance) = balance else {
        return desk::page(address, answers, frame, desk::trouble());
    };
    let error_line = |code: &str| -> String {
        match code {
            "timeout" => t.s("error-timeout", "DeepSeek did not answer within 10 seconds.").to_owned(),
            "invalid_response" => t.s("error-invalid", "DeepSeek returned a response we could not read.").to_owned(),
            "http_401" => t
                .s("error-unauthorized", "DeepSeek rejected the API key (HTTP 401). Check DEEPSEEK_API_KEY.")
                .to_owned(),
            "network" => t.s("error-network", "Could not reach the server.").to_owned(),
            code => t.with("error-upstream", "DeepSeek returned an error ({{code}}).", &[("code", &code)]).into_owned(),
        }
    };
    if balance.error.as_deref() == Some("not_configured") {
        let body = view! {
            <div class="dk-empty">
                <h2>{t.s("not-configured-title", "DeepSeek is not configured")}</h2>
                <p>
                    {t.s(
                        "not-configured-body",
                        "Set the DEEPSEEK_API_KEY environment variable on the web and jobs services (optionally DEEPSEEK_BASE_URL) and redeploy. Balance is then sampled every hour.",
                    )}
                </p>
                {(!balance.latest.is_empty())
                    .then(|| view! { <p>{t.s("stale-history", "Showing history recorded before the key was removed.")}</p> })}
            </div>
        };
        return desk::page(address, answers, frame, body);
    }
    let history = answers.found::<History>(2);
    let (window, _) = window_of(address);
    let mut options: Vec<String> = match &balance.live {
        Some(live) => live.balances.iter().map(|b| b.currency.clone()).collect(),
        None => balance.latest.iter().map(|b| b.currency.clone()).collect(),
    };
    for series in history.iter().flat_map(|h| &h.series) {
        if !options.contains(&series.currency) {
            options.push(series.currency.clone());
        }
    }
    let currency = address
        .query("currency")
        .and_then(|c| options.iter().find(|o| *o == c))
        .or(options.first())
        .cloned()
        .unwrap_or_else(|| "USD".to_owned());

    let status = match &balance.live {
        Some(live) if live.is_available => desk::badge(t.s("available", "API available"), Tone::Good),
        Some(_) => desk::badge(t.s("unavailable", "Insufficient balance"), Tone::Bad),
        None => desk::badge(t.s("live-unknown", "Live status unknown"), Tone::Warn),
    };
    let upstream = t.with("error-upstream", "DeepSeek returned an error ({{code}}).", &[("code", &"{{code}}")]);
    let refresh = Act::post(t.s("refresh-now", "Refresh now"), "/api/admin/deepseek/refresh")
        .done(t.s("refreshed", "Balance refreshed and saved."))
        .codes(&[
            ("timeout", &error_line("timeout")),
            ("invalid_response", &error_line("invalid_response")),
            ("http_401", &error_line("http_401")),
            ("*", &upstream),
        ])
        .view();
    let updated = balance.live.as_ref().map(|live| {
        let line = t.s("updated-at", "Updated {{time}}");
        let (before, after) = line.split_once("{{time}}").unwrap_or((line, ""));
        view! { <span class="dk-note">{before} {desk::when(&live.fetched_at)} {after}</span> }
    });
    let alarm = balance.error.as_deref().map(|code| {
        let saved = (!balance.latest.is_empty()).then(|| t.s("showing-saved", "Showing the last saved balance."));
        view! { <p class="dk-empty ax-bad" role="alert">{error_line(code)} " " {saved}</p> }
    });
    let cards = match &balance.live {
        Some(live) => live.balances.clone(),
        None => balance.latest.clone(),
    };
    let empty_card = cards.is_empty().then(|| Money {
        currency: currency.clone(),
        total_balance: f64::NAN,
        granted_balance: f64::NAN,
        topped_up_balance: f64::NAN,
    });
    let cards = cards
        .into_iter()
        .chain(empty_card)
        .map(|b| {
            view! {
                <section>
                    <h2>{t.with("balance-heading", "{{currency}} balance", &[("currency", &b.currency)])}</h2>
                    <b>{money(Some(b.total_balance), &b.currency, 2)}</b>
                    <dl>
                        <div>
                            <dt>{t.s("granted", "Granted")}</dt>
                            <dd>{money(Some(b.granted_balance), &b.currency, 2)}</dd>
                        </div>
                        <div>
                            <dt>{t.s("topped-up", "Topped up")}</dt>
                            <dd>{money(Some(b.topped_up_balance), &b.currency, 2)}</dd>
                        </div>
                    </dl>
                </section>
            }
        })
        .collect_view();
    let link = |w: &str, c: &str| localized(&href("/admin/deepseek", &[("window", Some(w)), ("currency", Some(c))]));
    let windows = [
        ("24h", t.s("window-24h", "24 hours")),
        ("7d", t.s("window-7d", "7 days")),
        ("30d", t.s("window-30d", "30 days")),
        ("90d", t.s("window-90d", "90 days")),
    ]
    .into_iter()
    .map(|(id, said)| view! { <a href=link(id, &currency) aria-current=(id == window).then_some("page")>{said}</a> })
    .collect_view();
    let currencies = (options.len() > 1).then(|| {
        let links = options
            .iter()
            .map(|c| view! { <a href=link(window, c) aria-current=(*c == currency).then_some("page")>{c.clone()}</a> })
            .collect_view();
        view! { <nav class="dk-tabs" aria-label=t.s("currency-label", "Currency")>{links}</nav> }
    });
    let past = match history {
        None => desk::empty(t.s("history-failed", "Could not load balance history.")),
        Some(history) => {
            let series = history.series.into_iter().find(|s| s.currency == currency);
            let summary = series.as_ref().map(|s| &s.summary);
            let figures = desk::stats(vec![
                (
                    t.s("burn-hour", "Spend per hour").to_owned(),
                    money(summary.and_then(|s| s.per_hour), &currency, 4),
                    t.with(
                        "burn-hint",
                        "Top-ups excluded; over {{hours}} h of samples",
                        &[("hours", &desk::decimal(summary.map_or(0.0, |s| s.span_hours)))],
                    )
                    .into_owned(),
                ),
                (
                    t.s("burn-day", "Spend per day").to_owned(),
                    money(summary.and_then(|s| s.per_day), &currency, 2),
                    String::new(),
                ),
                (
                    t.s("remaining", "Projected time left").to_owned(),
                    duration(summary.and_then(|s| s.hours_remaining)),
                    t.s("remaining-hint", "At the average spend rate for this window").to_owned(),
                ),
                (
                    t.s("spent-window", "Spent in window").to_owned(),
                    money(summary.map(|s| s.spent), &currency, 2),
                    summary
                        .filter(|s| s.topped_up > 0.0)
                        .map(|s| {
                            t.with(
                                "topped-up-window",
                                "Plus {{amount}} added",
                                &[("amount", &money(Some(s.topped_up), &currency, 2))],
                            )
                            .into_owned()
                        })
                        .unwrap_or_default(),
                ),
            ]);
            let points = series.map(|s| s.points).unwrap_or_default();
            let chart = chart(&points, &currency);
            let table = samples(points, &currency);
            view! { {figures} {chart} {table} }.into_any()
        }
    };
    let body = view! {
        <div class="dk-line">{status} {refresh} {updated}</div>
        {alarm}
        <div class="ax-money">{cards}</div>
        <nav class="dk-tabs" aria-label=t.s("window-label", "History window")>{windows}</nav>
        {currencies}
        {past}
    };
    desk::page(address, answers, frame, body)
}

/// The hourly balance as a line. The scale is not pinned to zero: a slow drain would read as flat.
fn chart(points: &[Point], currency: &str) -> AnyView {
    let t = use_t("f-deepseek");
    let title = t.s("chart-title", "Total balance per hour");
    if points.len() < 2 {
        let none = t.s("chart-empty", "Not enough samples in this window yet. One is recorded every hour.");
        return view! { <figure class="ax-chart"><figcaption>{title}</figcaption><p>{none}</p></figure> }.into_any();
    }
    const W: f64 = 640.0;
    const H: f64 = 220.0;
    const LEFT: f64 = 56.0;
    const BASE: f64 = H - 24.0;
    let mut min = points.iter().map(|p| p.total).fold(f64::INFINITY, f64::min);
    let mut max = points.iter().map(|p| p.total).fold(f64::NEG_INFINITY, f64::max);
    if max - min < 1e-6 {
        (min, max) = (min - 1.0, max + 1.0);
    }
    let span = max - min;
    (min, max) = (min - span * 0.05, max + span * 0.05);
    let ms = |at: &str| Moment::read(at).map_or(0, Moment::ms);
    let start = ms(&points[0].hour);
    let length = (ms(&points[points.len() - 1].hour) - start).max(1) as f64;
    let x = |at: &str| LEFT + (ms(at) - start) as f64 / length * (W - LEFT - 12.0);
    let y = |v: f64| 12.0 + (1.0 - (v - min) / (max - min)) * (BASE - 12.0);
    let line: Vec<String> = points
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, x(&p.hour), y(p.total)))
        .collect();
    let line = line.join(" ");
    let area = format!("{line} L{:.1} {BASE} L{LEFT} {BASE} Z", x(&points[points.len() - 1].hour));
    let ticks = [0.0, 0.5, 1.0]
        .into_iter()
        .map(|f| {
            let v = min + (max - min) * f;
            view! {
                <line class="ax-grid" x1=LEFT x2=W - 12.0 y1=y(v) y2=y(v) />
                <text x=LEFT - 6.0 y=y(v) + 3.0 text-anchor="end">{desk::decimal(v)}</text>
            }
        })
        .collect_view();
    let step = (W - LEFT - 12.0) / points.len() as f64;
    let marks = points
        .iter()
        .map(|p| {
            let said = format!("{} · {}", hour_said(&p.hour), money(Some(p.total), currency, 2));
            view! {
                <rect
                    x=format!("{:.1}", x(&p.hour) - step / 2.0)
                    y="12"
                    width=format!("{step:.1}")
                    height=BASE - 12.0
                    data-at=p.hour.clone()
                    data-said=money(Some(p.total), currency, 2)
                >
                    <title>{said}</title>
                </rect>
            }
        })
        .collect_view();
    let label = t.with(
        "chart-label",
        "Hourly {{currency}} balance, latest {{value}}",
        &[("currency", &currency), ("value", &money(points.last().map(|p| p.total), currency, 2))],
    );
    view! {
        <figure class="ax-chart" data-dk-more="chart">
            <figcaption>
                <span>{title}</span>
                <span data-readout=""></span>
            </figcaption>
            <svg role="img" aria-label=label.into_owned() viewBox="0 0 640 220">
                {ticks}
                <text x=LEFT y=H - 6.0>{hour_said(&points[0].hour)}</text>
                <text x=W - 12.0 y=H - 6.0 text-anchor="end">{hour_said(&points[points.len() - 1].hour)}</text>
                <path class="ax-area" d=area />
                <path class="ax-line" d=line />
                {marks}
            </svg>
        </figure>
    }
    .into_any()
}

fn samples(points: Vec<Point>, currency: &str) -> AnyView {
    let t = use_t("f-deepseek");
    if points.is_empty() {
        return desk::empty(t.s("history-empty", "No samples recorded in this window yet."));
    }
    let rows = points
        .into_iter()
        .rev()
        .take(2200)
        .map(|p| {
            let ms = Moment::read(&p.hour).map_or(0, Moment::ms);
            let source =
                if p.source == "manual" { t.s("source-manual", "Manual") } else { t.s("source-cron", "Hourly") };
            view! {
                <tr>
                    <td data-num="" data-v=ms.to_string()>{desk::when(&p.hour)}</td>
                    <td data-num="" data-v=p.total.to_string()>{money(Some(p.total), currency, 2)}</td>
                    <td data-num="" data-v=p.delta.unwrap_or(0.0).to_string()>{signed(p.delta, currency)}</td>
                    {desk::cell(source)}
                </tr>
            }
            .into_any()
        })
        .collect();
    desk::table(
        t.s("col-hour", "Hour"),
        vec![
            desk::num_col(t.s("col-hour", "Hour")),
            desk::num_col(t.s("col-balance", "Balance")),
            desk::num_col(t.s("col-delta", "Change")),
            desk::col(t.s("col-source", "Source")),
        ],
        rows,
    )
}

// ── Outbox ──

#[derive(Deserialize)]
struct Summary {
    topics: Vec<Topic>,
    now: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Topic {
    topic: String,
    pending_due: u64,
    scheduled: u64,
    dead: u64,
    delivered24h: u64,
    oldest_pending_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    events: Vec<Event>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    created_at: String,
    attempts: u64,
    next_attempt: String,
    dead_at: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Opened {
    event: Detail,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    id: String,
    topic: String,
    created_at: String,
    attempts: u64,
    next_attempt: String,
    dead_at: Option<String>,
    delivered_at: Option<String>,
    last_error: Option<String>,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    text: String,
    truncated: bool,
}

fn topic_of(address: &Address) -> Option<&str> {
    address.query("topic").filter(|t| {
        (1..=80).contains(&t.len())
            && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._:-".contains(&b))
    })
}

fn state_of(address: &Address) -> &'static str {
    if address.query("state") == Some("pending") { "pending" } else { "dead" }
}

fn digits(text: Option<&str>) -> Option<&str> {
    text.filter(|t| (1..=19).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()))
}

pub(in super::super) fn outbox_asks(address: &Address) -> Vec<String> {
    let mut asks = vec!["/api/admin/outbox".to_owned()];
    if let Some(topic) = topic_of(address) {
        asks.push(href(
            "/api/admin/outbox/events",
            &[("topic", Some(topic)), ("state", Some(state_of(address))), ("after", digits(address.query("after")))],
        ));
        if let Some(id) = digits(address.query("event")) {
            asks.push(["/api/admin/outbox/events/", id].concat());
        }
    }
    desk::asks(asks)
}

/// An age as at most two units (`formatAge`).
fn age(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (d, h, m) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    match (d, h, m) {
        (0, 0, 0) => format!("{s}s"),
        (0, 0, m) => format!("{m}m"),
        (0, h, 0) => format!("{h}h"),
        (0, h, m) => format!("{h}h {m}m"),
        (d, 0, _) => format!("{d}d"),
        (d, h, _) => format!("{d}d {h}h"),
    }
}

pub(in super::super) fn outbox(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-outbox");
    let frame = Frame::of("/admin/outbox").title(t.s("page-title", "Outbox")).about(
        t.s("page-description", "Events that gave up delivering, why, and a way to send them again or discard them."),
    );
    let summary = answers.found::<Summary>(1);
    let refresh = {
        let here = localized(&address.whole());
        view! {
            <a class="dk-btn" href=here aria-label=t.s("refresh", "Refresh")>
                {icon(Icon::RefreshCw, "")}
                <span>{t.s("refresh", "Refresh")}</span>
            </a>
        }
    };
    let frame = frame.actions(refresh);
    let body = match topic_of(address) {
        Some(topic) => events(address, answers, topic, summary.as_ref()),
        None => topics(summary),
    };
    desk::page(address, answers, frame, body)
}

fn topics(summary: Option<Summary>) -> AnyView {
    let t = use_t("admin-outbox");
    let Some(summary) = summary else {
        let failed = t.s("topics-error", "The request failed. Refresh to try again.");
        return view! { <div class="dk-empty" role="alert"><h2>{t.s("topics-error-title", "Topics could not be loaded")}</h2><p>{failed}</p></div> }
            .into_any();
    };
    let total = |of: fn(&Topic) -> u64| desk::num(summary.topics.iter().map(of).sum());
    let figures = desk::stats(vec![
        (t.s("count-dead", "Dead").to_owned(), total(|s| s.dead), String::new()),
        (t.s("count-due", "Pending").to_owned(), total(|s| s.pending_due), String::new()),
        (t.s("count-scheduled", "Scheduled").to_owned(), total(|s| s.scheduled), String::new()),
        (t.s("count-delivered", "Delivered 24 h").to_owned(), total(|s| s.delivered24h), String::new()),
    ]);
    let now = Moment::read(&summary.now).map_or(0, Moment::ms);
    let list = if summary.topics.is_empty() {
        parts::hollow(t.s("topics-empty", "The outbox is empty."), "", None)
    } else {
        let rows = summary
            .topics
            .into_iter()
            .map(|s| {
                let to = localized(&href("/admin/outbox", &[("topic", Some(&s.topic))]));
                let oldest = s.oldest_pending_at.as_deref().and_then(Moment::read).map(|at| {
                    let age = age(now - at.ms());
                    view! { <span>{t.with("oldest-pending", "Oldest pending {{age}}", &[("age", &age)])}</span> }
                });
                view! {
                    <li>
                        <a class="ax-topic" href=to>
                            <b class="ax-mono">{s.topic}</b>
                            <span class="ax-counts">
                                <span class=(s.dead > 0).then_some("ax-bad")>
                                    {t.s("count-dead", "Dead")} " " {s.dead}
                                </span>
                                <span>{t.s("count-due", "Pending")} " " {s.pending_due}</span>
                                <span>{t.s("count-scheduled", "Scheduled")} " " {s.scheduled}</span>
                                <span>{t.s("count-delivered", "Delivered 24 h")} " " {s.delivered24h}</span>
                                {oldest}
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    view! { {figures} {list} }.into_any()
}

/// The two acts on dead events, asked first. `body` gets the ids from the picked rows when there is none of its own.
fn outbox_act(requeue: bool, label: &'static str, count: Option<u64>) -> Act {
    let t = use_t("admin-outbox");
    let (ask_one, ask_many, about, said) = if requeue {
        (
            t.s("confirm-requeue-title_one", "Requeue {{count}} event?"),
            t.s("confirm-requeue-title_other", "Requeue {{count}} events?"),
            t.s(
                "confirm-requeue-description",
                "Each goes back to the queue with its attempts reset and is delivered again. The receiver must tolerate a repeat delivery.",
            ),
            t.s("toast-requeue", "Requeued {{affected}} of {{requested}}."),
        )
    } else {
        (
            t.s("confirm-discard-title_one", "Discard {{count}} event?"),
            t.s("confirm-discard-title_other", "Discard {{count}} events?"),
            t.s(
                "confirm-discard-description",
                "Dead events are removed for good, with their payload and error. They are never delivered.",
            ),
            t.s("toast-discard", "Discarded {{affected}} of {{requested}}."),
        )
    };
    // With a number known here the question is written out; a bulk question is written by the script.
    let ask = match count {
        Some(1) => ask_one.replace("{{count}}", "1"),
        Some(n) => ask_many.replace("{{count}}", &desk::num(n)),
        None => ask_many.to_owned(),
    };
    let yes = if requeue { t.s("action-requeue", "Requeue") } else { t.s("action-discard", "Discard") };
    let act = Act::post(label, "/api/admin/outbox/actions")
        .ask(ask, about)
        .ask_one(ask_one)
        .yes(yes)
        .done(said)
        .failed(t.s("toast-failed", "The action failed. Refresh and check the list."));
    if requeue { act } else { act.danger() }
}

fn events(address: &Address, answers: &Answers, topic: &str, summary: Option<&Summary>) -> AnyView {
    let t = use_t("admin-outbox");
    let state = state_of(address);
    let dead = summary.and_then(|s| s.topics.iter().find(|s| s.topic == topic)).map_or(0, |s| s.dead);
    let here = |pairs: &[(&str, Option<&str>)]| {
        let mut all = vec![("topic", Some(topic)), ("state", Some(state))];
        all.extend_from_slice(pairs);
        localized(&href("/admin/outbox", &all))
    };
    let tabs = [("dead", t.s("tab-dead", "Dead")), ("pending", t.s("tab-pending", "Pending"))]
        .into_iter()
        .map(|(id, said)| {
            let to = localized(&href("/admin/outbox", &[("topic", Some(topic)), ("state", Some(id))]));
            view! { <a href=to aria-current=(id == state).then_some("page")>{said}</a> }
        })
        .collect_view();
    let after = digits(address.query("after"));
    let opened = digits(address.query("event")).map(|_| match answers.found::<Opened>(3) {
        None => {
            let gone = t.s("detail-error", "This event could not be loaded. It may have been discarded.");
            view! { <p class="dk-empty ax-bad" role="alert">{gone}</p> }.into_any()
        }
        Some(of) => detail(of.event, here(&[("after", after)]), format!("go:{}", here(&[]))),
    });
    let list = match answers.found::<Waiting>(2) {
        None => {
            let failed = t.s("events-error", "The request failed. Refresh to try again.");
            view! { <div class="dk-empty" role="alert"><h2>{t.s("events-error-title", "Events could not be loaded")}</h2><p>{failed}</p></div> }
                .into_any()
        }
        Some(of) if of.events.is_empty() => desk::empty(if state == "dead" {
            t.s("events-empty-dead", "No dead events in this topic.")
        } else {
            t.s("events-empty-pending", "No pending events in this topic.")
        }),
        Some(of) => {
            let bulk = state == "dead";
            let rows = of
                .events
                .into_iter()
                .map(|e| {
                    let pick = bulk.then(|| desk::pick(&e.id));
                    let open = here(&[("after", after), ("event", Some(&e.id))]);
                    let line = |key: &str, english: &'static str, at: &str| {
                        let line = t.s(key, english);
                        let (before, rest) = line.split_once("{{time}}").unwrap_or((line, ""));
                        view! { <span>{before} {desk::when(at)} {rest}</span> }
                    };
                    let end = match &e.dead_at {
                        Some(at) => line("row-dead", "gave up {{time}}", at).into_any(),
                        None => line("row-next", "next attempt {{time}}", &e.next_attempt).into_any(),
                    };
                    view! {
                        <li>
                            {pick}
                            <div class="dk-rows__what">
                                <a class="ax-mono" href=open>{e.id.clone()}</a>
                                <span class="dk-line dk-note">
                                    {line("row-created", "Created {{time}}", &e.created_at)}
                                    <span>{t.with("row-attempts", "attempts {{n}}", &[("n", &e.attempts)])}</span>
                                    {end}
                                </span>
                                {e.error.map(|why| view! { <p class="ax-bad" dir="auto">{why}</p> })}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            let next = of.next_cursor.map(|cursor| {
                view! { <a class="dk-btn" href=here(&[("after", Some(&cursor))])>{t.s("load-more", "Load more")}</a> }
            });
            let first = after
                .map(|_| view! { <a class="dk-btn" href=here(&[])>{t.s("desk-newest", "Back to the first page")}</a> });
            let bar = bulk.then(|| {
                desk::bulk_bar(vec![
                    outbox_act(true, t.s("bulk-requeue", "Requeue selected"), None)
                        .body(json!({ "action": "requeue" }))
                        .csv("ids")
                        .view(),
                    outbox_act(false, t.s("bulk-discard", "Discard selected"), None)
                        .body(json!({ "action": "discard" }))
                        .csv("ids")
                        .view(),
                ])
            });
            view! {
                <div data-bulk="" class="dk-section">
                    {bar}
                    <ul class="dk-rows">{rows}</ul>
                    <div class="dk-line">{first} {next}</div>
                </div>
            }
            .into_any()
        }
    };
    let all = (state == "dead").then(|| {
        outbox_act(true, t.s("requeue-all", "Requeue all dead in this topic"), Some(dead.min(500)))
            .body(json!({ "action": "requeue", "topic": topic, "allDead": true }))
            .off(dead == 0)
            .view()
    });
    view! {
        <a class="dk-btn dk-btn--quiet" href=localized("/admin/outbox")>
            {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
            {t.s("back-to-topics", "All topics")}
        </a>
        <h2 class="ax-mono">{topic.to_owned()}</h2>
        <nav class="dk-tabs" aria-label=t.s("tabs-label", "Event states")>{tabs}</nav>
        {all.map(|all| view! { <div class="dk-line">{all}</div> })}
        {opened}
        {list}
    }
    .into_any()
}

/// One event: its times, its whole last error and its payload, and requeue or discard when it is dead.
fn detail(event: Detail, close: String, then: String) -> AnyView {
    let t = use_t("admin-outbox");
    let none = t.s("detail-none", "None");
    let time = |at: Option<&str>| match at {
        Some(at) => desk::when(at),
        None => view! { <span>{none}</span> }.into_any(),
    };
    let acts = (event.dead_at.is_some() && event.delivered_at.is_none()).then(|| {
        view! {
            <div class="dk-line">
                {outbox_act(true, t.s("action-requeue", "Requeue"), Some(1))
                    .body(json!({ "action": "requeue", "ids": event.id }))
                    .then(then.clone())
                    .view()}
                {outbox_act(false, t.s("action-discard", "Discard"), Some(1))
                    .body(json!({ "action": "discard", "ids": event.id }))
                    .then(then.clone())
                    .view()}
            </div>
        }
    });
    view! {
        <section class="ax-open" aria-labelledby="ax-event">
            <div class="dk-line">
                <h2 id="ax-event">{t.s("detail-title", "Outbox event")}</h2>
                <span class="ax-mono dk-note">{format!("{} · {}", event.topic, event.id)}</span>
                <a class="dk-btn dk-btn--quiet" href=close>{use_t("c-ui").s("close", "Close")}</a>
            </div>
            <dl class="ax-facts">
                <dt>{t.s("detail-created", "Created")}</dt>
                <dd>{time(Some(&event.created_at))}</dd>
                <dt>{t.s("detail-attempts", "Attempts")}</dt>
                <dd>{event.attempts}</dd>
                <dt>{t.s("detail-next-attempt", "Next attempt")}</dt>
                <dd>{time(Some(&event.next_attempt))}</dd>
                <dt>{t.s("detail-dead", "Gave up")}</dt>
                <dd>{time(event.dead_at.as_deref())}</dd>
                <dt>{t.s("detail-delivered", "Delivered")}</dt>
                <dd>{time(event.delivered_at.as_deref())}</dd>
            </dl>
            {match event.last_error {
                Some(error) => view! { <h3>{t.s("detail-error-label", "Last error")}</h3><pre class="dk-pre">{error}</pre> }.into_any(),
                None => view! { <p class="dk-note">{t.s("detail-no-error", "No error recorded.")}</p> }.into_any(),
            }}
            <h3>{t.s("detail-payload", "Payload")}</h3>
            <pre class="dk-pre">{event.payload.text}</pre>
            {event.payload.truncated.then(|| view! { <p class="dk-note">{t.s("detail-truncated", "Truncated at 8 KB.")}</p> })}
            {acts}
        </section>
    }
    .into_any()
}

// ── Studio sample flip ──

pub(in super::super) fn studio_asks(_: &Address) -> Vec<String> {
    desk::asks([])
}

pub(in super::super) fn studio(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-creative");
    let title = t.s("field-challenge-title", "Challenge title");
    let brief = t.s("field-challenge-brief", "Brief and rules");
    let date = |name: &'static str, said: &'static str, days: u8| {
        desk::field(said, view! { <input type="datetime-local" name=name data-days=days.to_string() required /> })
    };
    let body = view! {
        <form
            class="dk-form"
            data-dk-more="studio"
            data-said=t.s("admin-created", "Challenge created")
            data-failed=t.s("admin-error", "Something went wrong")
            data-upload-failed=t.s("desk-upload-failed", "Upload failed")
        >
            <input name="title" required maxlength="120" aria-label=title placeholder=t.s("admin-title", "Challenge title") />
            <textarea name="brief" rows="5" maxlength="1000" aria-label=brief placeholder=t.s("admin-brief", "Brief and rules")></textarea>
            {desk::field(
                t.s("admin-sample", "Sample audio (WAV or MP3, up to 8 MB)"),
                view! { <input type="file" name="audio" accept="audio/*" required /> },
            )}
            <div class="dk-form__row">
                {date("startsAt", t.s("admin-starts", "Opens"), 0)}
                {date("endsAt", t.s("admin-ends", "Submissions close"), 5)}
                {date("votingEndsAt", t.s("admin-voting", "Voting ends"), 7)}
            </div>
            <button type="submit" class="dk-btn dk-btn--primary" disabled>{t.s("admin-create", "Start challenge")}</button>
        </form>
    };
    let frame = Frame::of("/admin/studio-challenges")
        .title(t.s("admin-page-title", "Studio sample flip"))
        .about(t.s("admin-page-desc", "Post a sample and a window; members submit flips and vote."));
    desk::page(address, answers, frame, body)
}
