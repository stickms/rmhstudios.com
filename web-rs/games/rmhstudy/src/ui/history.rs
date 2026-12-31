//! `/rmhstudy/history` (`FocusHistory.tsx`, `FocusGoal.tsx`, `FocusSessions.tsx`).

use kit::{Cx, Html, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::wire::Reply;
use super::{App, Kind, Msg as Top, chrome, fmt, history_act};
use crate::engine::date;
use crate::engine::history::{
    DayMinutes, GOAL_MAX_MINUTES, GOAL_MIN_MINUTES, HEATMAP_DAYS, MAX_WEEK_OFFSET, fill_minutes, goal_progress,
    heat_level, week_start,
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Streak {
    current: i64,
    longest: i64,
    days: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Breaks {
    break_minutes: f64,
    focus_per_break: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Week {
    start: String,
    days: Vec<DayMinutes>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Records {
    longest_run_minutes: f64,
    best_day: Option<DayMinutes>,
    best_week: Option<BestWeek>,
    total_sessions: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BestWeek {
    start: String,
    minutes: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    today: String,
    this_week_minutes: f64,
    last_week_minutes: f64,
    goal_minutes: Option<i64>,
    streak: Streak,
    this_week_breaks: Option<Breaks>,
    week: Week,
    year: Vec<DayMinutes>,
    records: Records,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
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

#[derive(Default)]
pub struct History {
    offset: i64,
    data: Option<Box<Data>>,
    failed: bool,
    draft: String,
    /// Whether the goal's field is shown.
    editing: bool,
    saving: bool,
    sessions: Vec<Session>,
    cursor: Option<String>,
    /// The first page is in.
    listed: bool,
    list_failed: bool,
    more: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Week(String),
    Retry,
    Got(i64, Reply),
    Listed(Reply),
    Relist,
    More,
    Draft(String),
    Save,
    Clear,
    Change,
    Cancel,
    Saved(Reply),
}

fn ask(offset: i64, cx: &mut Cx<Top>) {
    let zone = fmt::time_zone().map_or_else(String::new, |zone| ["&tz=", &zone.replace('/', "%2F")].concat());
    let path = format!("/api/rmhstudy/history?weekOffset={offset}&firstDay={}{zone}", fmt::first_day_of_week());
    cx.get(&path, move |answer| Top::History(Msg::Got(offset, answer.into())));
}

fn list(cursor: Option<&str>, cx: &mut Cx<Top>) {
    let query = cursor.map_or_else(String::new, |cursor| {
        let safe = cursor.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        ["?cursor=", &safe.collect::<String>()].concat()
    });
    cx.get(&["/api/rmhstudy/history/sessions", &query].concat(), |answer| Top::History(Msg::Listed(answer.into())));
}

pub fn arrive(app: &mut App, cx: &mut Cx<Top>) {
    app.history = History::default();
    ask(0, cx);
    list(None, cx);
}

#[derive(Serialize)]
struct Goal {
    minutes: Option<i64>,
}

/// The field's number, when it is one the server takes.
fn goal_of(draft: &str) -> Option<i64> {
    let value: f64 = draft.trim().parse().ok()?;
    let whole = value.fract() == 0.0 && value >= GOAL_MIN_MINUTES as f64 && value <= GOAL_MAX_MINUTES as f64;
    whole.then_some(value as i64)
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    let t = use_t("rmhstudy-focus");
    let h = &mut app.history;
    let put = |minutes: Option<i64>, cx: &mut Cx<Top>| {
        cx.send("PUT", "/api/rmhstudy/goal", Some(&Goal { minutes }), |answer| Top::History(Msg::Saved(answer.into())));
    };
    match msg {
        Msg::Week(text) => {
            if let Ok(offset) = text.parse::<i64>() {
                h.offset = offset.clamp(0, MAX_WEEK_OFFSET);
                ask(h.offset, cx);
            }
        }
        Msg::Retry => {
            h.failed = false;
            ask(h.offset, cx);
        }
        Msg::Got(offset, reply) => {
            if offset != h.offset {
                return;
            }
            match reply.found::<Data>() {
                Some(data) => {
                    if h.data.is_none() {
                        h.draft = data.goal_minutes.map_or_else(String::new, |m| m.to_string());
                        h.editing = data.goal_minutes.is_none();
                    }
                    h.data = Some(Box::new(data));
                }
                None => h.failed = true,
            }
        }
        Msg::Listed(reply) => {
            h.more = false;
            match reply.found::<Page>() {
                Some(page) => {
                    h.sessions.extend(page.sessions);
                    h.cursor = page.next_cursor;
                    (h.listed, h.list_failed) = (true, false);
                }
                None => h.list_failed = true,
            }
        }
        Msg::Relist => {
            h.list_failed = false;
            h.sessions.clear();
            h.listed = false;
            list(None, cx);
        }
        Msg::More => {
            if let Some(cursor) = h.cursor.clone().filter(|_| !h.more) {
                h.more = true;
                list(Some(&cursor), cx);
            }
        }
        Msg::Draft(text) => h.draft = text,
        Msg::Save => {
            if let Some(minutes) = goal_of(&h.draft).filter(|_| !h.saving) {
                h.saving = true;
                put(Some(minutes), cx);
            }
        }
        Msg::Clear => {
            if !h.saving {
                h.saving = true;
                put(None, cx);
            }
        }
        Msg::Change => h.editing = true,
        Msg::Cancel => {
            h.draft = h.data.as_ref().and_then(|d| d.goal_minutes).map_or_else(String::new, |m| m.to_string());
            h.editing = false;
        }
        Msg::Saved(reply) => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Saved {
                goal_minutes: Option<i64>,
            }
            h.saving = false;
            match reply.found::<Saved>() {
                Some(saved) => {
                    if let Some(data) = &mut h.data {
                        data.goal_minutes = saved.goal_minutes;
                    }
                    h.draft = saved.goal_minutes.map_or_else(String::new, |m| m.to_string());
                    h.editing = saved.goal_minutes.is_none();
                    let offset = h.offset;
                    ask(offset, cx);
                    let said = match saved.goal_minutes {
                        None => t.s("goal-cleared", "Weekly goal cleared"),
                        Some(_) => t.s("goal-saved", "Weekly goal saved"),
                    };
                    app.toast(Kind::Success, said, cx);
                }
                None => app.toast(Kind::Error, t.s("goal-error", "Could not save your goal"), cx),
            }
        }
    }
}

const BUTTON: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm border border-app-border bg-app-surface px-4 text-sm font-medium text-app-text hover:bg-app-surface-hover disabled:opacity-45";
const PRIMARY: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm px-4 text-sm font-medium bg-app-accent text-app-accent-fg hover:opacity-90 disabled:opacity-45";
const GHOST: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm px-4 text-sm font-medium text-app-text hover:bg-app-surface-hover disabled:opacity-45";

fn figure(label: &str, value: Html) -> Html {
    html! { div { dt class="text-sm text-app-text-muted" { (label) } dd class="m-0 text-lg font-semibold" { (value) } } }
}

fn dash(value: Option<String>) -> Html {
    html! { (value.unwrap_or_else(|| "–".to_owned())) }
}

fn days_count(count: i64) -> Html {
    html! { (use_t("rmhstudy-focus").count("streak-days", "{{count}} day", "{{count}} days", count)) }
}

fn week_select(app: &App) -> Html {
    let t = use_t("rmhstudy-focus");
    let current = week_start(&fmt::today(app.now), fmt::first_day_of_week());
    html! {
        select aria-label=(t.s("week-select", "Week")) data-change=(history_act(Msg::Week("$value".into())))
            class="surface-field h-11 rounded-app-sm px-3 text-sm text-app-text" {
            @for offset in 0..=MAX_WEEK_OFFSET {
                @let start = date::add(&current, -7 * offset);
                option data-key=(offset) value=(offset) selected[app.history.offset == offset] {
                    @if offset == 0 {
                        (t.s("week-option-this", "This week"))
                    } @else {
                        (t.with("week-option-range", "{{start}} to {{end}}",
                            &[("start", &fmt::short_date(&start)), ("end", &fmt::short_date(&date::add(&start, 6)))]))
                    }
                }
            }
        }
    }
}

fn goal(app: &App, data: &Data) -> Html {
    let t = use_t("rmhstudy-focus");
    let h = &app.history;
    let done = data.this_week_minutes.round() as i64;
    let progress = goal_progress(done, data.goal_minutes);
    let valid = goal_of(&h.draft);
    html! {
        section class="space-y-3" aria-labelledby="focus-goal" {
            h2 id="focus-goal" class="text-lg font-semibold" { (t.s("goal-heading", "Weekly goal")) }
            @if let Some((progress, goal)) = progress.zip(data.goal_minutes) {
                div class="space-y-2" {
                    p class="text-sm" {
                        (t.with("goal-progress", "{{done}} of {{goal}} ({{percent}}%)",
                            &[("done", &fmt::minutes(data.this_week_minutes)), ("goal", &fmt::minutes(goal as f64)), ("percent", &progress.percent)]))
                    }
                    div role="progressbar" aria-label=(t.s("goal-bar", "Progress toward your weekly goal")) aria-valuemin="0"
                        aria-valuemax="100" aria-valuenow=(progress.bar) class="h-2 w-full overflow-hidden rounded-app-sm bg-app-bg-subtle" {
                        div class="h-full bg-app-accent" style={ "width: " (progress.bar) "%" } {}
                    }
                    p class="text-sm text-app-text-muted" {
                        @if progress.reached {
                            (t.s("goal-reached", "Goal reached for this week."))
                        } @else {
                            (t.with("goal-remaining", "{{left}} to go this week.", &[("left", &fmt::minutes(progress.remaining as f64))]))
                        }
                    }
                }
            } @else {
                p class="text-sm text-app-text-muted" { (t.s("goal-none", "No weekly goal set. Pick a target to track your progress.")) }
            }
            @if h.editing {
                div data-key="form" class="flex flex-wrap items-end gap-2" {
                    div class="space-y-1" {
                        label for="focus-goal-input" class="text-sm font-medium" { (t.s("goal-label", "Goal in minutes per week")) }
                        input id="focus-goal-input" type="number" inputmode="numeric" min=(GOAL_MIN_MINUTES) max=(GOAL_MAX_MINUTES) step="1"
                            value=(h.draft) aria-describedby="focus-goal-hint" aria-invalid=((!h.draft.is_empty() && valid.is_none()).to_string())
                            data-input=(history_act(Msg::Draft("$value".into()))) data-enter=(history_act(Msg::Save))
                            class="surface-field block h-11 w-36 rounded-app-sm px-3 text-sm text-app-text";
                    }
                    button type="button" class=(PRIMARY) data-do=(history_act(Msg::Save)) disabled[valid.is_none() || h.saving] {
                        (t.s("goal-save", "Save goal"))
                    }
                    @if data.goal_minutes.is_some() {
                        button type="button" class=(GHOST) data-do=(history_act(Msg::Cancel)) { (t.s("goal-cancel", "Cancel")) }
                    }
                    p id="focus-goal-hint" class="w-full text-sm text-app-text-muted" {
                        @if let Some(minutes) = valid {
                            (t.with("goal-hint-value", "That is {{duration}} a week.", &[("duration", &fmt::minutes(minutes as f64))]))
                        } @else {
                            (t.count("goal-hint", "From {{min}} minutes to {{max}} minute (50 hours).", "From {{min}} minutes to {{max}} minutes (50 hours).", GOAL_MAX_MINUTES)
                                .replace("{{min}}", &GOAL_MIN_MINUTES.to_string()).replace("{{max}}", &GOAL_MAX_MINUTES.to_string()))
                        }
                    }
                }
            } @else {
                div data-key="buttons" class="flex flex-wrap gap-2" {
                    button type="button" class=(BUTTON) data-do=(history_act(Msg::Change)) { (t.s("goal-change", "Change goal")) }
                    button type="button" class=(GHOST) data-do=(history_act(Msg::Clear)) disabled[h.saving] { (t.s("goal-clear", "Clear goal")) }
                }
            }
        }
    }
}

fn bars(data: &Data) -> Html {
    let t = use_t("rmhstudy-focus");
    let week = &data.week;
    let max = week.days.iter().fold(0.0_f64, |max, d| max.max(d.minutes));
    let sum: f64 = week.days.iter().map(|d| d.minutes).sum();
    let label = t.s("week-chart-label", "Focus minutes per day");
    let end = week.days.get(6).map_or(week.start.as_str(), |d| d.date.as_str());
    let summary = t.with(
        "week-summary",
        "{{label}}, {{start}} to {{end}}: {{total}} in total, up to {{max}} in one day.",
        &[
            ("label", &label),
            ("start", &fmt::medium_date(&week.start)),
            ("end", &fmt::medium_date(end)),
            ("total", &fmt::minutes(sum)),
            ("max", &fmt::minutes(max)),
        ],
    );
    html! {
        figure class="m-0" {
            figcaption class="sr-only" { (summary) }
            div aria-hidden="true" class="flex h-28 items-end gap-0.5 border-b border-app-border" {
                @for day in &week.days {
                    @let height = if max > 0.0 { day.minutes / max * 100.0 } else { 0.0 };
                    div class="min-w-0 flex-1 bg-app-accent" style={ "height: " (height) "%; min-height: " (if day.minutes > 0.0 { "2px" } else { "0" }) } {}
                }
            }
            @if let Some((first, last)) = week.days.first().zip(week.days.last()) {
                div aria-hidden="true" class="mt-1 flex justify-between text-xs text-app-text-muted" {
                    span { (fmt::weekday_day(&first.date)) } span { (fmt::weekday_day(&last.date)) }
                }
            }
            div class="sr-only" {
                table {
                    caption { (label) }
                    thead { tr { th scope="col" { (t.s("table-day", "Day")) } th scope="col" { (t.s("table-focus", "Focus time")) } } }
                    tbody { @for day in &week.days { tr { th scope="row" { (fmt::weekday_day(&day.date)) } td { (fmt::minutes(day.minutes)) } } } }
                }
            }
        }
    }
}

const LEVEL_MIX: [u32; 5] = [8, 28, 48, 72, 100];

fn heatmap(data: &Data) -> Html {
    let t = use_t("rmhstudy-focus");
    let streaks = use_t("rmhstudy-streaks");
    let year = fill_minutes(&data.year, &data.today, HEATMAP_DAYS);
    let total: f64 = year.iter().map(|d| d.minutes).sum();
    let best = year.iter().fold(None::<&DayMinutes>, |best, d| match best {
        Some(best) if d.minutes <= best.minutes => Some(best),
        _ => Some(d),
    });
    let max = best.map_or(0.0, |d| d.minutes.max(0.0));
    let label = t.s("year-label", "Focus minutes per day, last 365 days");
    let summary = match best.filter(|d| d.minutes > 0.0) {
        Some(best) => t.with(
            "year-summary",
            "{{label}}: {{total}} in total. Busiest day {{date}} with {{max}}.",
            &[
                ("label", &label),
                ("total", &fmt::minutes(total)),
                ("date", &fmt::medium_date(&best.date)),
                ("max", &fmt::minutes(best.minutes)),
            ],
        ),
        None => t.with("year-summary-empty", "{{label}}: no focus time.", &[("label", &label)]),
    };
    let offset = year
        .first()
        .and_then(|d| date::parse(&d.date))
        .map_or(0, |days| (date::weekday(days) - fmt::first_day_of_week() + 7) % 7);
    let mut cells: Vec<Option<&DayMinutes>> = vec![None; offset as usize];
    cells.extend(year.iter().map(Some));
    let columns: Vec<&[Option<&DayMinutes>]> = cells.chunks(7).collect();
    let shown = &columns[columns.len().saturating_sub(53)..];
    let marked = |day: &str| data.streak.days.iter().any(|d| d == day);
    html! {
        figure class="m-0" {
            figcaption class="sr-only" { (summary) }
            div aria-hidden="true" class="grid w-full gap-0.5" style={ "grid-template-columns: repeat(" (shown.len().max(1)) ", minmax(0, 1fr)); max-width: " (shown.len() * 16) "px" } {
                @for week in shown {
                    div class="grid min-w-0 gap-0.5" style="grid-template-columns: minmax(0, 1fr)" {
                        @for cell in *week {
                            @if let Some(day) = cell {
                                div class={ "aspect-square w-full rounded-site-sm " @if marked(&day.date) { "border border-app-text" } }
                                    style={ "background: color-mix(in srgb, var(--app-accent) " (LEVEL_MIX[heat_level(day.minutes, max)]) "%, var(--app-bg-subtle))" } {}
                            } @else {
                                div class="aspect-square w-full" {}
                            }
                        }
                    }
                }
            }
            div class="sr-only" {
                table {
                    caption { (label) }
                    thead { tr {
                        th scope="col" { (t.s("table-date", "Date")) } th scope="col" { (t.s("table-minutes", "Minutes")) }
                        th scope="col" { (streaks.s("streak-column", "Streak")) }
                    } }
                    tbody {
                        @for day in &year {
                            tr { th scope="row" { (fmt::medium_date(&day.date)) } td { (number(day.minutes)) }
                                td { @if marked(&day.date) { (streaks.s("streak-day", "Streak day")) } } }
                        }
                    }
                }
            }
        }
    }
}

fn sessions(app: &App) -> Html {
    let t = use_t("rmhstudy-focus");
    let h = &app.history;
    let head = html! {
        thead { tr class="border-b border-app-border" {
            th scope="col" class="py-2 pe-3 text-start font-semibold" { (t.s("col-date", "Date")) }
            th scope="col" class="px-2 py-2 text-start font-semibold" { (t.s("col-time", "Start time")) }
            th scope="col" class="px-2 py-2 text-end font-semibold" { (t.s("col-focus", "Focus")) }
            th scope="col" class="px-2 py-2 text-end font-semibold" { (t.s("col-break", "Break")) }
            th scope="col" class="px-2 py-2 text-end font-semibold" { (t.s("col-pomodoros", "Pomodoros")) }
            th scope="col" class="py-2 ps-3 text-start font-semibold" { (t.s("col-room", "Room")) }
        } }
    };
    html! {
        section data-key="sessions" class="space-y-3" aria-labelledby="focus-sessions" {
            h2 id="focus-sessions" class="text-lg font-semibold" { (t.s("sessions-heading", "Sessions")) }
            @if h.list_failed {
                div class="space-y-2" {
                    p class="text-sm text-app-text-muted" { (t.s("sessions-error", "Could not load your sessions.")) }
                    button type="button" class=(BUTTON) data-do=(history_act(Msg::Relist)) { (t.s("retry", "Try again")) }
                }
            } @else if !h.listed {
                div role="status" aria-label=(t.s("sessions-loading", "Loading sessions")) {
                    @for i in 0..5 { div data-key=(i) aria-hidden="true" class="app-skeleton my-2 h-5" {} }
                }
            } @else if h.sessions.is_empty() {
                p class="text-sm text-app-text-muted" { (t.s("sessions-empty", "No sessions yet. Finish a focus run and it appears here.")) }
            } @else {
                div class="overflow-x-auto" tabindex="0" {
                    table class="w-full min-w-[32rem] border-collapse text-start text-sm" {
                        (head)
                        tbody {
                            @for r in &h.sessions {
                                @let at = fmt::parse_time(&r.started_at);
                                tr data-key=(r.id) class="border-b border-app-border" {
                                    th scope="row" class="py-2 pe-3 text-start font-medium" { (fmt::date_of(at)) }
                                    td class="px-2 py-2 text-app-text-muted" { (fmt::time_of(at)) }
                                    td class="px-2 py-2 text-end" { (fmt::minutes(r.focus_minutes)) }
                                    td class="px-2 py-2 text-end text-app-text-muted" {
                                        @if r.break_minutes > 0.0 { (fmt::minutes(r.break_minutes)) } @else { "–" }
                                    }
                                    td class="px-2 py-2 text-end" { (r.pomodoros) }
                                    td class="py-2 ps-3 text-app-text-muted" { (r.room_code.as_deref().unwrap_or("–")) }
                                }
                            }
                        }
                    }
                }
                @if h.cursor.is_some() {
                    button type="button" class=(BUTTON) data-do=(history_act(Msg::More)) disabled[h.more] { (t.s("sessions-more", "Show more")) }
                }
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let t = use_t("rmhstudy-focus");
    let streaks = use_t("rmhstudy-streaks");
    let h = &app.history;
    let header = chrome::header(app, chrome::Bar { back: t.s("back", "Study"), code: None, left: html! {} });
    let heading = html! { h1 class="text-3xl font-bold" style="font-family: var(--app-font-display)" { (t.s("title", "Focus history")) } };
    let shell = |body: Html| {
        html! {
            div class="app-page" {
                (header)
                div class="flex-1 p-4 md:p-8" { div class="mx-auto max-w-3xl space-y-8" { (heading) (body) } }
            }
        }
    };
    let Some(data) = &h.data else {
        return shell(html! {
            @if h.failed {
                p class="text-sm text-app-text-muted" { (t.s("error-title", "Could not load your focus history.")) }
                button type="button" class=(BUTTON) data-do=(history_act(Msg::Retry)) { (t.s("retry", "Try again")) }
            } @else {
                p role="status" class="sr-only" { (t.s("loading", "Loading your focus history…")) }
                div aria-hidden="true" class="app-skeleton h-40" {}
                div aria-hidden="true" class="app-skeleton h-28" {}
                div aria-hidden="true" class="app-skeleton h-32" {}
                (sessions(app))
            }
        });
    };
    let records = &data.records;
    let ratio = data.this_week_breaks.as_ref().and_then(|b| b.focus_per_break).filter(|n| *n > 0);
    shell(html! {
        @if records.total_sessions == 0 {
            div class="space-y-2" {
                p class="text-lg font-semibold" { (t.s("empty-title", "No focus time yet")) }
                p class="text-sm text-app-text-muted" { (t.s("empty-description", "Finish a focus run in a room and your history starts here.")) }
                a href="/rmhstudy" data-nav class="inline-block text-sm underline" { (t.s("empty-action", "Go to rooms")) }
            }
        }
        section aria-labelledby="focus-totals" {
            h2 id="focus-totals" class="sr-only" { (t.s("totals-heading", "This week and last week")) }
            dl class="grid grid-cols-1 gap-4 sm:grid-cols-3" {
                (figure(t.s("this-week", "This week"), html! { (fmt::minutes(data.this_week_minutes)) }))
                (figure(t.s("last-week", "Last week"), html! { (fmt::minutes(data.last_week_minutes)) }))
                (figure(t.s("streak", "Current streak"), days_count(data.streak.current)))
                (figure(streaks.s("longest-streak", "Longest streak"), days_count(data.streak.longest)))
                (figure(streaks.s("break-total", "Break time this week"),
                    html! { (data.this_week_breaks.as_ref().map_or_else(|| "—".to_owned(), |b| fmt::minutes(b.break_minutes))) }))
                (figure(streaks.s("break-ratio", "Break to focus"), html! {
                    @if let Some(count) = ratio {
                        (streaks.count("break-ratio-sentence", "1 minute of break for every minute of focus", "1 minute of break for every {{count}} of focus", count))
                    } @else { "—" }
                }))
            }
        }
        (goal(app, data))
        section class="space-y-3" aria-labelledby="focus-week" {
            div class="flex flex-wrap items-center justify-between gap-2" {
                h2 id="focus-week" class="text-lg font-semibold" { (t.s("week-heading", "Days")) }
                (week_select(app))
            }
            (bars(data))
        }
        section class="space-y-3" aria-labelledby="focus-year" {
            h2 id="focus-year" class="text-lg font-semibold" { (t.s("year-heading", "Last year")) }
            (heatmap(data))
        }
        section class="space-y-3" aria-labelledby="focus-records" {
            h2 id="focus-records" class="text-lg font-semibold" { (t.s("records-heading", "Records")) }
            dl class="grid grid-cols-2 gap-4 sm:grid-cols-4" {
                (figure(t.s("record-longest", "Longest run"),
                    dash((records.longest_run_minutes > 0.0).then(|| fmt::minutes(records.longest_run_minutes)))))
                (figure(t.s("record-day", "Best day"), html! {
                    @if let Some(best) = &records.best_day {
                        (fmt::minutes(best.minutes)) span class="block text-sm text-app-text-muted" { (fmt::medium_date(&best.date)) }
                    } @else { "–" }
                }))
                (figure(t.s("record-week", "Best week"), html! {
                    @if let Some(best) = &records.best_week {
                        (fmt::minutes(best.minutes))
                        span class="block text-sm text-app-text-muted" { (t.with("record-week-of", "Week of {{date}}", &[("date", &fmt::short_date(&best.start))])) }
                    } @else { "–" }
                }))
                (figure(t.s("record-sessions", "Total sessions"), html! { (number(records.total_sessions as f64)) }))
            }
            p class="text-sm text-app-text-muted" { (t.s("records-note", "Best day and best week cover the last 400 days.")) }
        }
        (sessions(app))
    })
}
