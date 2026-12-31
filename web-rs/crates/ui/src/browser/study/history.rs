//! `FocusHistory`, `FocusGoal` and `FocusSessions`. The server drew every section waiting; what is in them is asked for
//! here, with the reader's own time zone and first day of the week.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement};

use super::{day_written, input_of, number_of, time_zone, written};
use crate::browser::dom::{find, number, set_attr};
use crate::browser::{api, listen, page_locale};
use crate::calc::html::esc;
use crate::calc::study::{FIELD, add_days, button, heat_level, week_start, weekday};
use crate::i18n::use_t;
use crate::islands::toast;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    minutes: f64,
}

#[derive(Deserialize)]
struct Best {
    #[serde(alias = "date", alias = "start")]
    day: String,
    minutes: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Records {
    longest_run_minutes: f64,
    best_day: Option<Best>,
    best_week: Option<Best>,
    total_sessions: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    current: usize,
    longest: usize,
    days: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Breaks {
    break_minutes: f64,
    focus_per_break: Option<f64>,
}

#[derive(Deserialize)]
struct Week {
    start: String,
    days: Vec<Day>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct History {
    today: String,
    this_week_minutes: f64,
    last_week_minutes: f64,
    goal_minutes: Option<f64>,
    streak: Streak,
    this_week_breaks: Option<Breaks>,
    week: Week,
    year: Vec<Day>,
    records: Records,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    id: String,
    started_at: String,
    focus_minutes: f64,
    break_minutes: f64,
    pomodoros: f64,
    room_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    sessions: Vec<Session>,
    next_cursor: Option<String>,
}

struct State {
    root: Element,
    first_day: usize,
    zone: Option<String>,
    offset: usize,
    /// Which request is newest: an older answer is dropped.
    asked: u32,
    drawn: bool,
    goal: Option<f64>,
    this_week: f64,
    editing: bool,
    draft: String,
    saving: bool,
    seen: HashSet<String>,
    cursor: Option<String>,
    loading_more: bool,
}

type Shared = Rc<RefCell<State>>;

/// `GOAL_MIN_MINUTES` and `GOAL_MAX_MINUTES`.
const GOAL: (f64, f64) = (30.0, 3000.0);

/// `value.toLocaleString(language, options)` of a number.
fn counted(value: f64, options: &Value) -> String {
    let options = js_sys::JSON::parse(&options.to_string()).unwrap_or(JsValue::UNDEFINED);
    let value = JsValue::from_f64(value);
    js_sys::Reflect::get(&value, &"toLocaleString".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok()?.call2(&value, &page_locale().code.into(), &options).ok())
        .and_then(|text| text.as_string())
        .unwrap_or_default()
}

/// `formatMinutes`.
fn duration(minutes: f64) -> String {
    let total = minutes.round().max(0.0);
    let (hours, rest) = ((total / 60.0).floor(), total % 60.0);
    let unit = |value, unit: &str| counted(value, &json!({ "style": "unit", "unit": unit, "unitDisplay": "short" }));
    let mut parts = Vec::new();
    if hours > 0.0 {
        parts.push(unit(hours, "hour"));
    }
    if rest > 0.0 || hours == 0.0 {
        parts.push(unit(rest, "minute"));
    }
    parts.join(" ")
}

/// `firstDayOfWeek`: Monday where the browser does not say.
fn first_day() -> usize {
    let info = || -> Option<f64> {
        let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
        let class = js_sys::Reflect::get(&intl, &"Locale".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
        let locale = js_sys::Reflect::construct(&class, &js_sys::Array::of1(&page_locale().code.into())).ok()?;
        let info = match js_sys::Reflect::get(&locale, &"getWeekInfo".into()).ok()?.dyn_into::<js_sys::Function>() {
            Ok(ask) => ask.call0(&locale).ok()?,
            Err(_) => js_sys::Reflect::get(&locale, &"weekInfo".into()).ok()?,
        };
        js_sys::Reflect::get(&info, &"firstDay".into()).ok()?.as_f64()
    };
    match info() {
        Some(day) if (1.0..=7.0).contains(&day) => day as usize % 7,
        _ => 1,
    }
}

fn short_date(key: &str) -> String {
    day_written(key, json!({ "month": "short", "day": "numeric" }))
}

fn long_date(key: &str) -> String {
    day_written(key, json!({ "dateStyle": "medium" }))
}

/// The weeks that can be picked, counted from today.
fn week_select(state: &State) -> String {
    let t = use_t("rmhstudy-focus");
    let zone = state.zone.as_deref().unwrap_or("UTC");
    let today = written_key(zone);
    let start = week_start(&today, state.first_day);
    let mut out = format!(r#"<select data-week aria-label="{}" class="{FIELD}">"#, esc(t.s("week-select", "Week")));
    // This week and the seven before (`MAX_WEEK_OFFSET`).
    for offset in 0..8_usize {
        let first = add_days(&start, -7 * offset as i64);
        let words = if offset == 0 {
            t.s("week-option-this", "This week").to_owned()
        } else {
            let (from, to) = (short_date(&first), short_date(&add_days(&first, 6)));
            t.with("week-option-range", "{{start}} to {{end}}", &[("start", &from), ("end", &to)]).into_owned()
        };
        let selected = if offset == state.offset { " selected" } else { "" };
        out.push_str(&format!(r#"<option value="{offset}"{selected}>{}</option>"#, esc(&words)));
    }
    out.push_str("</select>");
    out
}

/// Today's key in `zone` (`dayKeyInZone`).
fn written_key(zone: &str) -> String {
    let options = js_sys::Object::new();
    for (key, value) in [("timeZone", zone), ("year", "numeric"), ("month", "2-digit"), ("day", "2-digit")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    js_sys::Date::new_0().to_locale_string("en-CA", &options).as_string().unwrap_or_default().chars().take(10).collect()
}

fn figure(label: &str, value: &str) -> String {
    format!(
        r#"<div><dt class="text-sm text-app-text-muted">{}</dt><dd class="m-0 text-lg font-semibold">{value}</dd></div>"#,
        esc(label)
    )
}

fn days_of(count: usize) -> String {
    esc(&use_t("rmhstudy-focus").count("streak-days", "{{count}} day", "{{count}} days", count))
}

fn totals(data: &History) -> String {
    let t = use_t("rmhstudy-focus");
    let s = use_t("rmhstudy-streaks");
    let mut out = String::new();
    if data.records.total_sessions == 0.0 {
        out.push_str(&format!(
            r#"<div class="space-y-2"><p class="text-lg font-semibold">{}</p><p class="text-sm text-app-text-muted">{}</p><a href="/rmhstudy" class="inline-block text-sm underline">{}</a></div>"#,
            esc(t.s("empty-title", "No focus time yet")),
            esc(t.s("empty-description", "Finish a focus run in a room and your history starts here.")),
            esc(t.s("empty-action", "Go to rooms")),
        ));
    }
    let breaks = data.this_week_breaks.as_ref();
    let ratio = breaks.and_then(|b| b.focus_per_break).filter(|n| *n > 0.0).map_or_else(
        || "—".to_owned(),
        |n| {
            esc(&s.count(
                "break-ratio-sentence",
                "1 minute of break for every minute of focus",
                "1 minute of break for every {{count}} of focus",
                n as usize,
            ))
        },
    );
    out.push_str(&format!(
        r#"<section aria-labelledby="focus-totals"><h2 id="focus-totals" class="sr-only">{}</h2><dl class="grid grid-cols-1 gap-4 sm:grid-cols-3">{}{}{}{}{}{}</dl></section>"#,
        esc(t.s("totals-heading", "This week and last week")),
        figure(t.s("this-week", "This week"), &esc(&duration(data.this_week_minutes))),
        figure(t.s("last-week", "Last week"), &esc(&duration(data.last_week_minutes))),
        figure(t.s("streak", "Current streak"), &days_of(data.streak.current)),
        figure(s.s("longest-streak", "Longest streak"), &days_of(data.streak.longest)),
        figure(
            s.s("break-total", "Break time this week"),
            &breaks.map_or_else(|| "—".to_owned(), |b| esc(&duration(b.break_minutes))),
        ),
        figure(s.s("break-ratio", "Break to focus"), &ratio),
    ));
    out
}

/// `FocusGoal`, under its heading.
fn goal(state: &State) -> String {
    let t = use_t("rmhstudy-focus");
    let mut out = format!(
        r#"<h2 id="focus-goal" class="text-lg font-semibold">{}</h2>"#,
        esc(t.s("goal-heading", "Weekly goal"))
    );
    match state.goal.filter(|goal| *goal > 0.0) {
        Some(goal) => {
            let done = state.this_week.max(0.0);
            let percent = (done / goal * 100.0).round();
            let bar = number(percent.min(100.0));
            let (done_words, goal_words, percent) = (duration(state.this_week), duration(goal), number(percent));
            let words = t.with(
                "goal-progress",
                "{{done}} of {{goal}} ({{percent}}%)",
                &[("done", &done_words), ("goal", &goal_words), ("percent", &percent)],
            );
            let under = if done >= goal {
                t.s("goal-reached", "Goal reached for this week.").to_owned()
            } else {
                let left = duration(goal - done);
                t.with("goal-remaining", "{{left}} to go this week.", &[("left", &left)]).into_owned()
            };
            out.push_str(&format!(
                r#"<div class="space-y-2"><p class="text-sm">{}</p><div role="progressbar" aria-label="{}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="{bar}" class="h-2 w-full overflow-hidden rounded-app-sm bg-app-bg-subtle"><div class="h-full bg-app-accent" style="width:{bar}%"></div></div><p class="text-sm text-app-text-muted">{}</p></div>"#,
                esc(&words),
                esc(t.s("goal-bar", "Progress toward your weekly goal")),
                esc(&under),
            ));
        }
        None => out.push_str(&format!(
            r#"<p class="text-sm text-app-text-muted">{}</p>"#,
            esc(t.s("goal-none", "No weekly goal set. Pick a target to track your progress."))
        )),
    }
    if state.editing {
        let cancel = if state.goal.is_some() {
            button("ghost", "default", r#"type="button" data-do="goal-cancel""#, &esc(t.s("goal-cancel", "Cancel")))
        } else {
            String::new()
        };
        let off = if valid(&state.draft).is_some() && !state.saving { "" } else { " disabled" };
        let save = button("primary", "default", &format!(r#"type="submit"{off}"#), &esc(t.s("goal-save", "Save goal")));
        out.push_str(&format!(
            r#"<form class="flex flex-wrap items-end gap-2"><div class="space-y-1"><label for="focus-goal-input" class="text-sm font-medium">{}</label><input id="focus-goal-input" type="number" inputmode="numeric" min="30" max="3000" step="1" value="{}" aria-describedby="focus-goal-hint" aria-invalid="{}" class="surface-field block h-10 w-36 rounded-app-sm px-3 text-sm text-app-text"></div>{save}{cancel}<p id="focus-goal-hint" class="w-full text-sm text-app-text-muted">{}</p></form>"#,
            esc(t.s("goal-label", "Goal in minutes per week")),
            esc(&state.draft),
            !state.draft.is_empty() && valid(&state.draft).is_none(),
            esc(&hint(&state.draft)),
        ));
    } else {
        let off = if state.saving { " disabled" } else { "" };
        out.push_str(&format!(
            r#"<div class="flex flex-wrap gap-2">{}{}</div>"#,
            button(
                "default",
                "default",
                r#"type="button" data-do="goal-change""#,
                &esc(t.s("goal-change", "Change goal"))
            ),
            button(
                "ghost",
                "default",
                &format!(r#"type="button" data-do="goal-clear"{off}"#),
                &esc(t.s("goal-clear", "Clear goal")),
            ),
        ));
    }
    out
}

fn valid(draft: &str) -> Option<f64> {
    let parsed = number_of(draft);
    (!draft.trim().is_empty() && parsed.fract() == 0.0 && parsed >= GOAL.0 && parsed <= GOAL.1).then_some(parsed)
}

fn hint(draft: &str) -> String {
    let t = use_t("rmhstudy-focus");
    match valid(draft) {
        Some(minutes) => {
            let time = duration(minutes);
            t.with("goal-hint-value", "That is {{duration}} a week.", &[("duration", &time)]).into_owned()
        }
        None => t
            .count(
                "goal-hint",
                "From {{min}} minutes to {{max}} minute (50 hours).",
                "From {{min}} minutes to {{max}} minutes (50 hours).",
                3000,
            )
            .replace("{{min}}", "30")
            .replace("{{max}}", "3000"),
    }
}

/// `BarChart` of the week.
fn bars(data: &History) -> String {
    let t = use_t("rmhstudy-focus");
    let label = t.s("week-chart-label", "Focus minutes per day");
    let days: Vec<(String, f64)> = data
        .week
        .days
        .iter()
        .map(|d| (day_written(&d.date, json!({ "weekday": "short", "day": "numeric" })), d.minutes))
        .collect();
    let sum: f64 = days.iter().map(|d| d.1).sum();
    let max = days.iter().fold(0.0_f64, |max, d| max.max(d.1));
    let start = long_date(&data.week.start);
    let end = long_date(data.week.days.get(6).map_or(&data.week.start, |d| &d.date));
    let (total, most) = (duration(sum), duration(max));
    let summary = t.with(
        "week-summary",
        "{{label}}, {{start}} to {{end}}: {{total}} in total, up to {{max}} in one day.",
        &[("label", &label), ("start", &start), ("end", &end), ("total", &total), ("max", &most)],
    );
    let mut columns = String::new();
    let mut rows = String::new();
    for (name, value) in &days {
        let height = if max > 0.0 { [&number(value / max * 100.0), "%"].concat() } else { "0".to_owned() };
        let least = if *value > 0.0 { 2 } else { 0 };
        columns.push_str(&format!(
            r#"<div class="min-w-0 flex-1" style="height:{height};min-height:{least}px;background:var(--chart-ink, var(--site-text))"></div>"#
        ));
        rows.push_str(&format!(r#"<tr><th scope="row">{}</th><td>{}</td></tr>"#, esc(name), esc(&duration(*value))));
    }
    let ends = match (days.first(), days.last()) {
        (Some(first), Some(last)) => format!(
            r#"<div aria-hidden="true" class="t-meta mt-1 flex justify-between"><span>{}</span><span>{}</span></div>"#,
            esc(&first.0),
            esc(&last.0)
        ),
        _ => String::new(),
    };
    format!(
        r#"<figure class="m-0"><figcaption class="sr-only">{}</figcaption><div aria-hidden="true" class="flex h-28 items-end gap-0.5 border-b border-site-border">{columns}</div>{ends}<div class="sr-only"><table><caption>{}</caption><thead><tr><th scope="col">{}</th><th scope="col">{}</th></tr></thead><tbody>{rows}</tbody></table></div></figure>"#,
        esc(&summary),
        esc(label),
        esc(t.s("table-day", "Day")),
        esc(t.s("table-focus", "Focus time")),
    )
}

/// `DayHeatmap` of the last year.
fn heatmap(data: &History, first_day: usize) -> String {
    let t = use_t("rmhstudy-focus");
    let s = use_t("rmhstudy-streaks");
    let held: HashMap<&str, f64> = data.year.iter().map(|d| (d.date.as_str(), d.minutes)).collect();
    // `HEATMAP_DAYS`, ending today.
    let days: Vec<(String, f64)> = (0..365)
        .map(|at| {
            let date = add_days(&data.today, at - 364);
            let minutes = held.get(date.as_str()).copied().unwrap_or(0.0);
            (date, minutes)
        })
        .collect();
    let marked: HashSet<&str> = data.streak.days.iter().map(String::as_str).collect();
    let max = days.iter().fold(0.0_f64, |max, d| max.max(d.1));
    let total: f64 = days.iter().map(|d| d.1).sum();
    let label = t.s("year-label", "Focus minutes per day, last 365 days");
    let mut best: Option<&(String, f64)> = None;
    for day in &days {
        if best.is_none_or(|b| day.1 > b.1) {
            best = Some(day);
        }
    }
    let summary = match best.filter(|b| b.1 > 0.0) {
        Some((date, minutes)) => {
            let (total, date, most) = (duration(total), long_date(date), duration(*minutes));
            t.with(
                "year-summary",
                "{{label}}: {{total}} in total. Busiest day {{date}} with {{max}}.",
                &[("label", &label), ("total", &total), ("date", &date), ("max", &most)],
            )
        }
        None => t.with("year-summary-empty", "{{label}}: no focus time.", &[("label", &label)]),
    };
    let pad = days.first().map_or(0, |d| (weekday(&d.0) + 7 - first_day) % 7);
    let mut cells = vec![r#"<div class="aspect-square w-full"></div>"#.to_owned(); pad];
    for (date, minutes) in &days {
        let ring = if marked.contains(date.as_str()) { "border border-site-text" } else { "" };
        let mix = [8, 28, 48, 72, 100][heat_level(*minutes, max)];
        cells.push(format!(
            r#"<div class="aspect-square w-full rounded-site-sm {ring}" style="background:color-mix(in srgb, var(--heat-ink, var(--site-text)) {mix}%, var(--heat-ground, var(--site-bg)))"></div>"#
        ));
    }
    let weeks: Vec<String> = cells
        .chunks(7)
        .map(|week| {
            format!(
                r#"<div class="grid min-w-0 gap-0.5" style="grid-template-columns:minmax(0, 1fr)">{}</div>"#,
                week.concat()
            )
        })
        .collect();
    let shown = &weeks[weeks.len().saturating_sub(53)..];
    let number_style = json!({});
    let mut rows = String::new();
    let day_word = s.s("streak-day", "Streak day");
    for (date, minutes) in &days {
        let mark = if marked.contains(date.as_str()) { day_word } else { "" };
        rows.push_str(&format!(
            r#"<tr><th scope="row">{}</th><td>{}</td><td>{}</td></tr>"#,
            esc(&long_date(date)),
            esc(&counted(*minutes, &number_style)),
            esc(mark)
        ));
    }
    format!(
        r#"<figure class="m-0"><figcaption class="sr-only">{}</figcaption><div aria-hidden="true" class="grid w-full gap-0.5" style="grid-template-columns:repeat({}, minmax(0, 1fr));max-width:{}px">{}</div><div class="sr-only"><table><caption>{}</caption><thead><tr><th scope="col">{}</th><th scope="col">{}</th><th scope="col">{}</th></tr></thead><tbody>{rows}</tbody></table></div></figure>"#,
        esc(&summary),
        shown.len().max(1),
        shown.len() * 16,
        shown.concat(),
        esc(label),
        esc(t.s("table-date", "Date")),
        esc(t.s("table-minutes", "Minutes")),
        esc(s.s("streak-column", "Streak")),
    )
}

fn records(data: &History) -> String {
    let t = use_t("rmhstudy-focus");
    let records = &data.records;
    let longest =
        if records.longest_run_minutes > 0.0 { esc(&duration(records.longest_run_minutes)) } else { "–".to_owned() };
    let under = |best: &Best, words: &str| {
        format!(
            r#"{}<span class="block text-sm text-app-text-muted">{}</span>"#,
            esc(&duration(best.minutes)),
            esc(words)
        )
    };
    let day = records.best_day.as_ref().map_or_else(|| "–".to_owned(), |b| under(b, &long_date(&b.day)));
    let week = records.best_week.as_ref().map_or_else(
        || "–".to_owned(),
        |b| {
            let date = short_date(&b.day);
            under(b, &t.with("record-week-of", "Week of {{date}}", &[("date", &date)]))
        },
    );
    format!(
        r#"<h2 id="focus-records" class="text-lg font-semibold">{}</h2><dl class="grid grid-cols-2 gap-4 sm:grid-cols-4">{}{}{}{}</dl><p class="text-sm text-app-text-muted">{}</p>"#,
        esc(t.s("records-heading", "Records")),
        figure(t.s("record-longest", "Longest run"), &longest),
        figure(t.s("record-day", "Best day"), &day),
        figure(t.s("record-week", "Best week"), &week),
        figure(t.s("record-sessions", "Total sessions"), &esc(&counted(records.total_sessions, &json!({})))),
        esc(t.s("records-note", "Best day and best week cover the last 400 days.")),
    )
}

fn part(state: &Shared, selector: &str) -> Option<Element> {
    find::<Element>(&state.borrow().root, selector)
}

fn draw_goal(state: &Shared) {
    if let Some(at) = part(state, "[data-goal]") {
        at.set_inner_html(&goal(&state.borrow()));
    }
}

fn draw(state: &Shared, data: &History) {
    let Some(figures) = part(state, "[data-study-figures]") else { return };
    let drawn = state.borrow().drawn;
    {
        let mut s = state.borrow_mut();
        let goal = data.goal_minutes;
        if !drawn {
            s.editing = goal.is_none();
            s.draft = goal.map(number).unwrap_or_default();
        }
        s.goal = goal;
        s.this_week = data.this_week_minutes;
        s.drawn = true;
    }
    if drawn {
        // Only the week's bars differ from one week to another.
        if let Some(chart) = part(state, "[data-chart]") {
            chart.set_inner_html(&bars(data));
        }
        return;
    }
    let t = use_t("rmhstudy-focus");
    let html = {
        let s = state.borrow();
        format!(
            r#"{}<section class="space-y-3" aria-labelledby="focus-goal" data-goal>{}</section><section class="space-y-3" aria-labelledby="focus-week"><div class="flex flex-wrap items-center justify-between gap-2"><h2 id="focus-week" class="text-lg font-semibold">{}</h2>{}</div><div data-chart>{}</div></section><section class="space-y-3" aria-labelledby="focus-year"><h2 id="focus-year" class="text-lg font-semibold">{}</h2>{}</section><section class="space-y-3" aria-labelledby="focus-records">{}</section>"#,
            totals(data),
            goal(&s),
            esc(t.s("week-heading", "Days")),
            week_select(&s),
            bars(data),
            esc(t.s("year-heading", "Last year")),
            heatmap(data, s.first_day),
            records(data),
        )
    };
    let _ = figures.remove_attribute("aria-busy");
    set_attr(&figures, "class", Some("space-y-8 arrive"));
    figures.set_inner_html(&html);
}

async fn load(state: Shared) {
    let (path, asked) = {
        let mut s = state.borrow_mut();
        s.asked += 1;
        let mut path = format!("/api/rmhstudy/history?weekOffset={}&firstDay={}", s.offset, s.first_day);
        if let Some(zone) = &s.zone {
            path.push_str("&tz=");
            path.push_str(&String::from(js_sys::encode_uri_component(zone)));
        }
        (path, s.asked)
    };
    let answer = api::get::<History>(&path).await;
    if state.borrow().asked != asked {
        return;
    }
    match answer {
        Ok(data) => draw(&state, &data),
        // With figures already there, they stay.
        Err(_) if state.borrow().drawn => {}
        Err(_) => failed(&state),
    }
}

/// Nothing could be read: only that and a way to try again are shown.
fn failed(state: &Shared) {
    let t = use_t("rmhstudy-focus");
    if let Some(figures) = part(state, "[data-study-figures]") {
        let _ = figures.remove_attribute("aria-busy");
        figures.set_inner_html(&format!(
            r#"<p class="text-sm text-app-text-muted">{}</p>{}"#,
            esc(t.s("error-title", "Could not load your focus history.")),
            button("default", "default", r#"type="button" data-do="retry""#, &esc(t.s("retry", "Try again"))),
        ));
    }
    if let Some(sessions) = part(state, "[aria-labelledby=focus-sessions]") {
        set_attr(&sessions, "hidden", Some(""));
    }
}

fn row(session: &Session, zone: Option<&str>, arrives: bool) -> String {
    let at = js_sys::Date::new(&session.started_at.as_str().into());
    let style = |key: &str, value: &str| {
        let mut options = json!({ key: value });
        if let Some(zone) = zone {
            options["timeZone"] = zone.into();
        }
        written(&at, &options)
    };
    let pause = if session.break_minutes > 0.0 { duration(session.break_minutes) } else { "–".to_owned() };
    format!(
        r#"<tr class="border-b border-app-border{}"><th scope="row" class="py-2 pe-3 text-start font-medium">{}</th><td class="px-2 py-2 text-app-text-muted">{}</td><td class="px-2 py-2 text-end">{}</td><td class="px-2 py-2 text-end text-app-text-muted">{}</td><td class="px-2 py-2 text-end">{}</td><td class="py-2 ps-3 text-app-text-muted">{}</td></tr>"#,
        if arrives { " arrive" } else { "" },
        esc(&style("dateStyle", "medium")),
        esc(&style("timeStyle", "short")),
        esc(&duration(session.focus_minutes)),
        esc(&pause),
        number(session.pomodoros),
        esc(session.room_code.as_deref().unwrap_or("–")),
    )
}

fn table(rows: &str) -> String {
    let t = use_t("rmhstudy-focus");
    let head =
        |class: &str, words: &str| format!(r#"<th scope="col" class="{class} font-semibold">{}</th>"#, esc(words));
    [
        r#"<div class="overflow-x-auto arrive"><table class="w-full min-w-[32rem] border-collapse text-start text-sm"><thead><tr class="border-b border-app-border">"#,
        &head("py-2 pe-3 text-start", t.s("col-date", "Date")),
        &head("px-2 py-2 text-start", t.s("col-time", "Start time")),
        &head("px-2 py-2 text-end", t.s("col-focus", "Focus")),
        &head("px-2 py-2 text-end", t.s("col-break", "Break")),
        &head("px-2 py-2 text-end", t.s("col-pomodoros", "Pomodoros")),
        &head("py-2 ps-3 text-start", t.s("col-room", "Room")),
        "</tr></thead><tbody>",
        rows,
        "</tbody></table></div>",
    ]
    .concat()
}

/// The next twenty runs, newest first.
async fn sessions(state: Shared) {
    let Some(at) = part(&state, "[data-study-sessions]") else { return };
    let cursor = state.borrow().cursor.clone();
    let more = cursor.is_some();
    let mut path = "/api/rmhstudy/history/sessions".to_owned();
    if let Some(cursor) = &cursor {
        path = [&path, "?cursor=", &String::from(js_sys::encode_uri_component(cursor))].concat();
    }
    state.borrow_mut().loading_more = true;
    let button_of = || find::<HtmlButtonElement>(&at, "[data-do=more]");
    if let Some(shown) = button_of() {
        shown.set_disabled(true);
    }
    let answer = api::get::<Page>(&path).await;
    state.borrow_mut().loading_more = false;
    let t = use_t("rmhstudy-focus");
    let page = match answer {
        Ok(page) => page,
        Err(_) if more => {
            if let Some(shown) = button_of() {
                shown.set_disabled(false);
            }
            return;
        }
        Err(_) => {
            let _ = at.remove_attribute("aria-label");
            let _ = at.remove_attribute("role");
            at.set_inner_html(&format!(
                r#"<div class="space-y-2"><p class="text-sm text-app-text-muted">{}</p>{}</div>"#,
                esc(t.s("sessions-error", "Could not load your sessions.")),
                button(
                    "default",
                    "default",
                    r#"type="button" data-do="sessions-retry""#,
                    &esc(t.s("retry", "Try again"))
                ),
            ));
            return;
        }
    };
    let zone = state.borrow().zone.clone();
    let rows: String = {
        let mut s = state.borrow_mut();
        s.cursor = page.next_cursor.clone();
        page.sessions
            .iter()
            .filter(|session| s.seen.insert(session.id.clone()))
            .map(|session| row(session, zone.as_deref(), more))
            .collect()
    };
    let _ = at.remove_attribute("aria-label");
    let _ = at.remove_attribute("role");
    if more {
        if let Some(body) = find::<Element>(&at, "tbody") {
            let _ = body.insert_adjacent_html("beforeend", &rows);
        }
        if let Some(shown) = button_of() {
            shown.set_disabled(false);
            if page.next_cursor.is_none() {
                shown.remove();
            }
        }
    } else if rows.is_empty() {
        at.set_inner_html(&format!(
            r#"<p class="text-sm text-app-text-muted">{}</p>"#,
            esc(t.s("sessions-empty", "No sessions yet. Finish a focus run and it appears here."))
        ));
    } else {
        let next = if page.next_cursor.is_some() {
            button("default", "default", r#"type="button" data-do="more""#, &esc(t.s("sessions-more", "Show more")))
        } else {
            String::new()
        };
        at.set_inner_html(&[r#"<div class="space-y-3">"#, &table(&rows), &next, "</div>"].concat());
    }
}

/// Saves the weekly goal, or clears it.
async fn save(state: Shared, minutes: Option<f64>) {
    state.borrow_mut().saving = true;
    draw_goal(&state);
    let body = json!({ "minutes": minutes.map(|m| m as u64) });
    let answer = api::send::<Value>("PUT", "/api/rmhstudy/goal", &body).await;
    state.borrow_mut().saving = false;
    let t = use_t("rmhstudy-focus");
    match answer {
        Ok(said) => {
            let saved = said["goalMinutes"].as_f64();
            {
                let mut s = state.borrow_mut();
                s.goal = saved;
                s.draft = saved.map(number).unwrap_or_default();
                s.editing = saved.is_none();
            }
            toast::success(if saved.is_none() {
                t.s("goal-cleared", "Weekly goal cleared")
            } else {
                t.s("goal-saved", "Weekly goal saved")
            });
            draw_goal(&state);
            load(state).await;
        }
        Err(_) => {
            toast::error(t.s("goal-error", "Could not save your goal"));
            draw_goal(&state);
        }
    }
}

fn click(state: &Shared, event: &Event) {
    let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(pressed)) = at.closest("button[data-do]") else { return };
    match pressed.get_attribute("data-do").as_deref() {
        Some("goal-change") => {
            state.borrow_mut().editing = true;
            draw_goal(state);
        }
        Some("goal-cancel") => {
            {
                let mut s = state.borrow_mut();
                s.draft = s.goal.map(number).unwrap_or_default();
                s.editing = false;
            }
            draw_goal(state);
        }
        Some("goal-clear") => spawn_local(save(state.clone(), None)),
        Some("retry") => {
            if let Some(button) = pressed.dyn_ref::<HtmlButtonElement>() {
                button.set_disabled(true);
            }
            let held = state.clone();
            spawn_local(async move {
                load(held.clone()).await;
                if held.borrow().drawn
                    && let Some(sessions) = part(&held, "[aria-labelledby=focus-sessions]")
                {
                    let _ = sessions.remove_attribute("hidden");
                }
            });
        }
        Some("more" | "sessions-retry") => {
            if !state.borrow().loading_more {
                spawn_local(sessions(state.clone()));
            }
        }
        _ => {}
    }
}

pub fn attach(root: Element) {
    let state: Shared = Rc::new(RefCell::new(State {
        root: root.clone(),
        first_day: first_day(),
        zone: time_zone(),
        offset: 0,
        asked: 0,
        drawn: false,
        goal: None,
        this_week: 0.0,
        editing: false,
        draft: String::new(),
        saving: false,
        seen: HashSet::new(),
        cursor: None,
        loading_more: false,
    }));
    // The week picker needs no data: its weeks are counted from today.
    if let Some(select) = find::<Element>(&root, "[data-study-figures] select") {
        let html = week_select(&state.borrow());
        select.set_outer_html(&html.replacen("data-week ", "", 1));
    }
    let held = state.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    let held = state.clone();
    listen(&root, "change", false, move |event| {
        let Some((at, value)) = input_of(&event) else { return };
        if at.has_attribute("data-week") {
            held.borrow_mut().offset = number_of(&value) as usize;
            spawn_local(load(held.clone()));
        }
    });
    let held = state.clone();
    listen(&root, "input", false, move |event| {
        let Some((at, value)) = input_of(&event) else { return };
        if at.id() != "focus-goal-input" {
            return;
        }
        held.borrow_mut().draft = value.clone();
        let ok = valid(&value).is_some();
        set_attr(&at, "aria-invalid", Some(if !value.is_empty() && !ok { "true" } else { "false" }));
        if let Some(words) = part(&held, "#focus-goal-hint") {
            words.set_text_content(Some(&hint(&value)));
        }
        if let Some(save) = part(&held, "[data-goal] button[type=submit]") {
            set_attr(&save, "disabled", (!ok).then_some(""));
        }
    });
    let held = state.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        let minutes = valid(&held.borrow().draft);
        if let Some(minutes) = minutes
            && !held.borrow().saving
        {
            spawn_local(save(held.clone(), Some(minutes)));
        }
    });
    spawn_local(load(state.clone()));
    spawn_local(sessions(state));
}
