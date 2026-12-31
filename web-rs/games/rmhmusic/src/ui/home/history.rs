//! `/rmhmusic/history` (`PracticeHistory.tsx`, `PracticeList.tsx`), and with `?song=<id>` that song's attempts
//! (`SongProgress.tsx`). The requests are those of `history.contract.ts`.

use kit::Html as Markup;
use kit::cx::Answer;
use kit::{Cx, Html, Key, T, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::cards::sign_in;
use super::charts::{self, Columns, Words};
use super::format::{self, Style};
use super::today::TEXT;
use super::{Tab, tabs};
use crate::engine::content::path::get_lesson;
use crate::engine::history::{self, Day, HEATMAP_DAYS, MAX_WEEK_OFFSET};
use crate::ui::shell::{self, SECONDARY};
use crate::ui::{Msg as App, Screen, Shared};

pub const URL: &str = "/api/rmhmusic/history";

const HEADING: &str = "text-lg font-semibold text-app-text";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GoalDays {
    met: i64,
    elapsed: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WeekDays {
    start: String,
    days: Vec<Day>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Summary {
    today: String,
    daily_goal: i64,
    this_week_minutes: i64,
    last_week_minutes: i64,
    goal_days: GoalDays,
    week: WeekDays,
    year: Vec<Day>,
    total_entries: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    id: String,
    kind: String,
    ref_id: String,
    mode: Option<String>,
    score: Option<f64>,
    duration_ms: Option<f64>,
    created_at: String,
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryPage {
    entries: Vec<Entry>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Song {
    title: String,
    attempts: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// The week asked for, and the answer.
    #[serde(skip)]
    Summary(i64, Answer),
    #[serde(skip)]
    Entries(String, Answer),
    #[serde(skip)]
    Song(String, Answer),
    Week(String),
    Filter(String),
    Mode(String),
    More,
    Retry,
    RetryEntries,
    AskClear,
    Cancel,
    Clear,
    #[serde(skip)]
    Cleared(Answer),
    ToastGone(u32),
    Table,
    Point(usize),
    Step(i64),
}

fn msg(m: Msg) -> App {
    App::Home(super::Msg::History(m))
}

/// What is asked for and how it stands.
enum Got<T> {
    Loading,
    Here(T),
    /// Signed out, or not.
    Failed(bool),
}

impl<T> Got<T> {
    fn here(&self) -> Option<&T> {
        match self {
            Got::Here(value) => Some(value),
            _ => None,
        }
    }
}

pub struct History {
    /// The song whose attempts are shown instead of the log.
    song: Option<String>,
    week: i64,
    summary: Option<Summary>,
    /// Signed out, or not, when there is no summary to keep showing.
    summary_failed: Option<bool>,
    filter: String,
    entries: Got<()>,
    rows: Vec<Entry>,
    next: Option<String>,
    fetching: bool,
    mode: String,
    attempts: Got<(String, Vec<Entry>)>,
    missing: bool,
    table: bool,
    point: Option<usize>,
    asking: bool,
    clearing: bool,
    toast: Option<bool>,
    toasts: u32,
}

/// A query value as `URLSearchParams` writes it.
fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"*-._".contains(&byte) {
            out.push(char::from(byte));
        } else if byte == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn summary_url(week: i64, first_day: i64, zone: Option<&str>) -> String {
    let mut url = format!("{URL}?week={week}&firstDay={first_day}");
    if let Some(zone) = zone.filter(|z| !z.is_empty()) {
        url.push_str("&tz=");
        url.push_str(&encode(zone));
    }
    url
}

pub fn entries_url(filter: &str, cursor: Option<&str>) -> String {
    let mut query = Vec::new();
    if filter != "all" {
        query.push(format!("kind={filter}"));
    }
    if let Some(cursor) = cursor {
        query.push(format!("cursor={}", encode(cursor)));
    }
    let mut url = format!("{URL}/entries");
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    url
}

pub fn song_url(song: &str, mode: &str) -> String {
    let mut url = format!("{URL}/songs/{}", encode(song));
    if mode != "all" {
        url.push_str("?mode=");
        url.push_str(mode);
    }
    url
}

impl History {
    pub fn new(song: Option<String>) -> Self {
        Self {
            song: song.filter(|s| !s.is_empty() && s.len() <= 64),
            week: 0,
            summary: None,
            summary_failed: None,
            filter: "all".into(),
            entries: Got::Loading,
            rows: Vec::new(),
            next: None,
            fetching: false,
            mode: "all".into(),
            attempts: Got::Loading,
            missing: false,
            table: false,
            point: None,
            asking: false,
            clearing: false,
            toast: None,
            toasts: 0,
        }
    }

    fn ask_summary(&self, cx: &mut Cx<App>) {
        let week = self.week;
        let url = summary_url(week, format::first_day(), format::time_zone().as_deref());
        cx.get(&url, move |answer| msg(Msg::Summary(week, answer)));
    }

    fn ask_entries(&mut self, more: bool, cx: &mut Cx<App>) {
        let filter = self.filter.clone();
        let cursor = if more { self.next.clone() } else { None };
        if more {
            self.fetching = true;
        } else {
            self.entries = Got::Loading;
            self.rows.clear();
            self.next = None;
        }
        cx.get(&entries_url(&filter, cursor.as_deref()), move |answer| msg(Msg::Entries(filter, answer)));
    }

    fn ask_song(&mut self, cx: &mut Cx<App>) {
        let Some(song) = &self.song else { return };
        self.attempts = Got::Loading;
        self.point = None;
        let mode = self.mode.clone();
        cx.get(&song_url(song, &mode), move |answer| msg(Msg::Song(mode, answer)));
    }

    fn heard(&mut self, message: Msg, cx: &mut Cx<App>) {
        match message {
            Msg::Summary(week, answer) => {
                if week != self.week {
                    return;
                }
                let unauthorized = answer.status == 401;
                match answer.found::<Summary>() {
                    Some(found) => {
                        self.summary = Some(found);
                        self.summary_failed = None;
                    }
                    None => self.summary_failed = Some(unauthorized),
                }
            }
            Msg::Entries(filter, answer) => {
                if filter != self.filter {
                    return;
                }
                self.fetching = false;
                let unauthorized = answer.status == 401;
                match answer.found::<EntryPage>() {
                    Some(page) => {
                        self.rows.extend(page.entries);
                        self.next = page.next_cursor;
                        self.entries = Got::Here(());
                    }
                    None => self.entries = Got::Failed(unauthorized),
                }
            }
            Msg::Song(mode, answer) => {
                if mode != self.mode {
                    return;
                }
                let (status, unauthorized) = (answer.status, answer.status == 401);
                self.attempts = match answer.found::<Song>() {
                    Some(mut song) => {
                        song.attempts.retain(|a| a.score.is_some());
                        Got::Here((song.title, song.attempts))
                    }
                    None => {
                        self.missing = status == 404;
                        Got::Failed(unauthorized)
                    }
                };
            }
            Msg::Week(value) => {
                if let Ok(week) = value.parse::<i64>() {
                    self.week = week.clamp(0, MAX_WEEK_OFFSET);
                    self.ask_summary(cx);
                }
            }
            Msg::Filter(filter) => {
                if filter != self.filter {
                    self.filter = filter;
                    self.fetching = false;
                    self.ask_entries(false, cx);
                }
            }
            Msg::Mode(mode) => {
                if mode != self.mode {
                    self.mode = mode;
                    self.ask_song(cx);
                }
            }
            Msg::More => {
                if !self.fetching && self.next.is_some() {
                    self.ask_entries(true, cx);
                }
            }
            Msg::Retry => {
                if self.song.is_some() {
                    self.ask_song(cx);
                } else {
                    self.summary_failed = None;
                    self.ask_summary(cx);
                }
            }
            Msg::RetryEntries => self.ask_entries(false, cx),
            Msg::AskClear => self.asking = true,
            Msg::Cancel => self.asking = false,
            Msg::Clear => {
                if !self.asking || self.clearing {
                    return;
                }
                self.asking = false;
                self.clearing = true;
                cx.send("DELETE", URL, None::<&()>, |answer| msg(Msg::Cleared(answer)));
            }
            Msg::Cleared(answer) => {
                self.clearing = false;
                self.toasts += 1;
                self.toast = Some(answer.ok());
                cx.later(4000.0, msg(Msg::ToastGone(self.toasts)));
                if answer.ok() {
                    self.ask_summary(cx);
                    self.ask_entries(false, cx);
                }
            }
            Msg::ToastGone(n) => {
                if n == self.toasts {
                    self.toast = None;
                }
            }
            Msg::Table => self.table = !self.table,
            Msg::Point(i) => self.point = Some(i),
            Msg::Step(by) => {
                let count = self.attempts.here().map_or(0, |a| a.1.len()) as i64;
                if count > 0 {
                    let from = self.point.map_or(count - 1, |p| p as i64);
                    self.point = Some((from + by).clamp(0, count - 1) as usize);
                    cx.focus("[data-point-on]");
                }
            }
        }
    }
}

fn words() -> T {
    use_t("music-history")
}

/// A song's mode as its tab names it.
fn mode_name(t: T, mode: Option<&str>) -> &'static str {
    if mode == Some("play") { t.s("mode-play", "Play along") } else { t.s("mode-wait", "Wait for me") }
}

/// What the entry was.
fn entry_name(t: T, entry: &Entry) -> String {
    match entry.kind.as_str() {
        "lesson" => get_lesson(&entry.ref_id).map_or_else(|| entry.ref_id.clone(), |l| l.title.to_string()),
        "song" => entry.title.clone().unwrap_or_else(|| t.s("song-gone", "A song").to_owned()),
        "sprint" if entry.mode.as_deref() == Some("daily") => t.s("sprint-daily", "Daily challenge").to_owned(),
        "sprint" => {
            let level = super::names::level_name(crate::ui::shell::t(), &entry.ref_id);
            let level = level.unwrap_or(&entry.ref_id);
            t.with("sprint-free", "Sight reading: {{level}}", &[("level", &level)]).into_owned()
        }
        _ => t.s("kind-cards-entry", "Card review").to_owned(),
    }
}

fn row_score(t: T, score: f64) -> String {
    t.with("row-score", "Score {{score}}", &[("score", &format::num(score as i64))]).into_owned()
}

fn skeleton(class: &str) -> Markup {
    html! { div data-slot="skeleton" class={ "rounded-site-sm bg-site-bg-subtle " (class) } {} }
}

fn failed(t: T, signed_out: bool, english: (&'static str, &'static str), back: &str, retry: Msg) -> Markup {
    html! {
        div role="alert" class="space-y-3" {
            p class="text-sm text-app-text-muted" {
                @if signed_out {
                    (t.s("signed-out", "Your session ended. Sign in again to see your history."))
                } @else {
                    (t.s(english.0, english.1))
                }
            }
            @if signed_out {
                a href=(sign_in(back)) class=(TEXT) { (t.s("sign-in", "Sign in")) }
            } @else {
                button type="button" data-do=(act(&msg(retry))) class=(SECONDARY) { (t.s("retry", "Try again")) }
            }
        }
    }
}

fn figure(label: &str, value: Option<String>) -> Markup {
    html! {
        div {
            dt class="text-sm text-app-text-muted" { (label) }
            dd class="mt-0.5 text-xl font-semibold text-app-text" {
                @match value {
                    Some(value) => { span { (value) } }
                    None => {
                        div data-slot="skeleton" aria-hidden="true"
                            class="inline-block h-5 w-24 rounded-site-sm bg-site-bg-subtle align-middle" {}
                    }
                }
            }
        }
    }
}

impl History {
    fn days(&self, t: T) -> Markup {
        let label = t.s("week-chart-label", "Minutes of practice per day");
        // The weeks the picker offers, from the server's today once it is known.
        let today = self.summary.as_ref().map_or_else(format::today, |s| s.today.clone());
        let current = history::week_bounds(&today, format::first_day());
        html! {
            section class="space-y-3" aria-labelledby="rmm-history-week" {
                div class="flex flex-wrap items-center justify-between gap-2" {
                    h2 id="rmm-history-week" class=(HEADING) { (t.s("week-heading", "Days")) }
                    select aria-label=(t.s("week-select", "Week"))
                        data-change=(act(&msg(Msg::Week("$value".into()))))
                        class="h-10 max-w-full cursor-pointer rounded-app-sm border border-app-border bg-app-surface px-3 py-2 text-sm text-app-text hover:border-app-border-bright" {
                        @for offset in 0..=MAX_WEEK_OFFSET {
                            @let week = history::week_from(&history::add_days(&current.start, -7 * offset));
                            option value=(offset) selected[offset == self.week] {
                                @if offset == 0 {
                                    (t.s("week-option-this", "This week"))
                                } @else {
                                    (t.with("week-option-range", "{{start}} to {{end}}", &[
                                        ("start", &format::day(&week.start, Style::Short)),
                                        ("end", &format::day(&week.end, Style::Short)),
                                    ]))
                                }
                            }
                        }
                    }
                }
                @match &self.summary {
                    Some(data) => {
                        @let week = &data.week;
                        @let total: i64 = week.days.iter().map(|d| d.minutes).sum();
                        @let most = week.days.iter().map(|d| d.minutes).max().unwrap_or(0).max(0);
                        @let end = week.days.get(6).map_or(week.start.as_str(), |d| d.date.as_str());
                        @let rows: Vec<(String, i64, String)> = week.days.iter()
                            .map(|d| (format::day(&d.date, Style::Weekday), d.minutes, format::minutes(d.minutes)))
                            .collect();
                        @let summary = t.with("week-summary",
                            "{{label}}, {{start}} to {{end}}: {{total}} in total, up to {{max}} in one day.",
                            &[
                                ("label", &label),
                                ("start", &format::day(&week.start, Style::Medium)),
                                ("end", &format::day(end, Style::Medium)),
                                ("total", &format::minutes(total)),
                                ("max", &format::minutes(most)),
                            ]);
                        (charts::bars(&rows, label, &summary, Columns {
                            label: t.s("table-day", "Day"),
                            value: t.s("table-minutes", "Practice time"),
                        }))
                    }
                    None => { (charts::bars_skeleton()) }
                }
            }
        }
    }

    fn year(&self, t: T) -> Markup {
        let label = t.s("year-label", "Practice per day, last 365 days");
        html! {
            section class="space-y-3" aria-labelledby="rmm-history-year" {
                h2 id="rmm-history-year" class=(HEADING) { (t.s("year-heading", "Last year")) }
                @match &self.summary {
                    Some(data) => {
                        @let year = history::heat_days(&data.year, &data.today, HEATMAP_DAYS);
                        // The first of the days with the most.
                        @let best = year.iter().fold(None::<&(String, i64)>, |a, d| match a {
                            Some(a) if d.1 <= a.1 => Some(a),
                            _ => Some(d),
                        });
                        @let active = year.iter().filter(|d| d.1 > 0).count() as i64;
                        @let summary = match best.filter(|b| b.1 > 0) {
                            Some(best) => t
                                .count("year-summary", "{{label}}: practised on {{days}} day. Busiest day {{date}}.",
                                    "{{label}}: practised on {{days}} days. Busiest day {{date}}.", active)
                                .replace("{{label}}", label)
                                .replace("{{days}}", &format::num(active))
                                .replace("{{date}}", &format::day(&best.0, Style::Medium)),
                            None => t.with("year-summary-empty", "{{label}}: no practice yet.", &[("label", &label)]).into_owned(),
                        };
                        (charts::heatmap(&year, format::first_day(), label, &summary, Columns {
                            label: t.s("table-day", "Day"),
                            value: t.s("table-heat", "Minutes, or activities when no time is known"),
                        }))
                    }
                    None => { (charts::heatmap_skeleton()) }
                }
            }
        }
    }

    fn recent(&self, t: T) -> Markup {
        let tab = |id: &'static str, key: &str, english: &'static str| {
            (id, t.of(key, english).to_owned(), act(&msg(Msg::Filter(id.to_owned()))))
        };
        let all = [
            tab("all", "filter-all", "All"),
            tab("lesson", "filter-lessons", "Lessons"),
            tab("song", "filter-songs", "Songs"),
            tab("sprint", "filter-sprints", "Sprints"),
            tab("cards", "filter-cards", "Cards"),
        ];
        let all: Vec<Tab> =
            all.iter().map(|(id, label, press)| Tab { id, label, icon: None, press: Some(press.clone()) }).collect();
        let panel = ["rmm-history-filter-panel-", &self.filter].concat();
        let tabbed = ["rmm-history-filter-tab-", &self.filter].concat();
        html! {
            section class="space-y-3" aria-labelledby="rmm-history-recent" {
                h2 id="rmm-history-recent" class=(HEADING) { (t.s("recent-heading", "Recent activity")) }
                (tabs(t.s("filter-label", "Filter by kind"), Some("rmm-history-filter"), &self.filter, &all))
                div role="tabpanel" id=(panel) aria-labelledby=(tabbed) {
                    @match &self.entries {
                        Got::Failed(signed_out) => {
                            (failed(t, *signed_out, ("list-error", "Could not load your recent activity."),
                                "/rmhmusic/history", Msg::RetryEntries))
                        }
                        Got::Loading => {
                            ul aria-busy="true" {
                                @for width in ["w-40", "w-56", "w-32"] {
                                    li aria-hidden="true"
                                        class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-app-border py-3" {
                                        div class="min-w-0" {
                                            div class="flex h-6 items-center" { (skeleton(&["h-4 ", width].concat())) }
                                            div class="flex h-5 items-center" { (skeleton("h-3 w-28")) }
                                        }
                                        div class="flex h-5 items-center" { (skeleton("h-3 w-20")) }
                                    }
                                }
                            }
                        }
                        Got::Here(()) if self.rows.is_empty() => {
                            p class="py-4 text-sm text-app-text-muted" {
                                @if self.filter == "all" {
                                    (t.s("list-empty", "No practice yet. Finish a lesson, a song, a sprint or a card review and it appears here."))
                                } @else {
                                    (t.s("list-empty-kind", "Nothing of this kind yet."))
                                }
                            }
                        }
                        Got::Here(()) => {
                            ul {
                                @for r in &self.rows {
                                    li data-key=(r.id)
                                        class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-app-border py-3" {
                                        div class="min-w-0" {
                                            @if r.kind == "song" {
                                                a href={ "/rmhmusic/history?song=" (encode(&r.ref_id)) }
                                                    class="font-medium break-words text-app-text underline decoration-1 underline-offset-4" {
                                                    (entry_name(t, r))
                                                }
                                            } @else {
                                                span class="font-medium break-words text-app-text" { (entry_name(t, r)) }
                                            }
                                            p class="text-sm text-app-text-muted" {
                                                @if r.kind == "song" { (mode_name(t, r.mode.as_deref())) " · " }
                                                (format::time(&r.created_at, Style::DateTime))
                                            }
                                        }
                                        p class="text-sm text-app-text-muted" {
                                            ([r.score.map(|s| row_score(t, s)), r.duration_ms.map(format::duration)]
                                                .into_iter().flatten().collect::<Vec<_>>().join(" · "))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if self.next.is_some() {
                        div class="pt-3" {
                            button type="button" disabled[self.fetching] data-do=(act(&msg(Msg::More))) class=(SECONDARY) {
                                (t.s("load-more", "Load more"))
                            }
                        }
                    }
                }
            }
        }
    }

    fn dialog(&self, t: T) -> Markup {
        html! {
            div class="glass-scrim fixed inset-0 z-50" data-key="clear-scrim" data-do=(act(&msg(Msg::Cancel))) {}
            div role="dialog" aria-modal="true" aria-labelledby="rmm-clear-title" aria-describedby="rmm-clear-body"
                data-key="clear-dialog"
                class="surface-overlay app-glass rmm-dialog fixed left-1/2 top-1/2 z-50 grid w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-md -translate-x-1/2 -translate-y-1/2 grid-cols-[minmax(0,1fr)] gap-4 overflow-y-auto p-5 text-app-text sm:w-full sm:p-6" {
                div class="flex flex-col gap-2" {
                    h2 id="rmm-clear-title" class="text-lg font-semibold text-app-text" {
                        (t.s("clear-confirm-title", "Clear your practice history?"))
                    }
                    p id="rmm-clear-body" class="text-sm text-app-text-muted" {
                        (t.s("clear-confirm-body", "This deletes every entry in the log. Your stars, best scores and streak stay as they are."))
                    }
                }
                div class="flex flex-wrap justify-end gap-2" {
                    button type="button" data-do=(act(&msg(Msg::Cancel))) class=(SECONDARY) { (t.s("clear-cancel", "Cancel")) }
                    button type="button" data-do=(act(&msg(Msg::Clear)))
                        class="inline-flex min-h-11 items-center justify-center rounded-app-sm bg-app-danger px-4 text-sm font-semibold text-white" {
                        (t.s("clear-confirm", "Clear history"))
                    }
                }
            }
        }
    }

    fn log(&self, shared: &Shared) -> Html {
        let t = words();
        let title = t.s("title", "Practice history");
        if let (Some(signed_out), None) = (self.summary_failed, &self.summary) {
            let body = failed(
                t,
                signed_out,
                ("error-title", "Could not load your practice history."),
                "/rmhmusic/history",
                Msg::Retry,
            );
            return shell::page(shared, shell::Page::titled(title), body);
        }
        let data = self.summary.as_ref();
        let empty = data.is_some_and(|d| d.total_entries == 0);
        let body = html! {
            div class="space-y-8" style="--chart-ink:var(--app-accent);--heat-ink:var(--app-accent);--heat-ground:var(--app-bg-subtle)"
                aria-busy=[data.is_none().then_some("true")] {
                @if empty {
                    p class="text-app-text-muted" {
                        (t.s("empty-description", "No practice yet. Finish a lesson, a song, a sprint or a card review and your history starts here."))
                    }
                }
                section aria-labelledby="rmm-history-totals" {
                    h2 id="rmm-history-totals" class="sr-only" { (t.s("totals-heading", "This week and last week")) }
                    dl class="grid grid-cols-1 gap-x-6 gap-y-4 sm:grid-cols-3" {
                        (figure(t.s("this-week", "This week"), data.map(|d| format::minutes(d.this_week_minutes))))
                        (figure(t.s("last-week", "Last week"), data.map(|d| format::minutes(d.last_week_minutes))))
                        (figure(t.s("goal-days-label", "Daily goal"), data.map(|d| t
                            .count("goal-days", "{{met}} of {{count}} day with your goal met",
                                "{{met}} of {{count}} days with your goal met", d.goal_days.elapsed)
                            .replace("{{met}}", &format::num(d.goal_days.met)))))
                    }
                    @match data {
                        Some(data) => {
                            p class="mt-3 text-xs text-app-text-muted" {
                                (t.count("goal-note",
                                    "A day meets your goal with {{count}} finished activity: a lesson, a song, a sprint or a card review.",
                                    "A day meets your goal with {{count}} finished activities: lessons, songs, sprints or card reviews.",
                                    data.daily_goal))
                            }
                        }
                        None => {
                            div aria-hidden="true" class="mt-3 flex h-4 items-center" { (skeleton("h-2.5 w-80 max-w-full")) }
                        }
                    }
                }
                (self.days(t))
                (self.year(t))
                (self.recent(t))
                div {
                    button type="button" disabled[self.clearing || data.is_none() || empty] data-do=(act(&msg(Msg::AskClear)))
                        class={ (SECONDARY) " text-app-danger" } {
                        (t.s("clear-button", "Clear history"))
                    }
                    p class="mt-2 text-xs text-app-text-muted" {
                        (t.s("clear-note", "Clearing removes this log only. Stars, best scores and your streak stay."))
                    }
                }
            }
            @if self.asking { (self.dialog(t)) }
            @if let Some(done) = self.toast {
                p role="status" data-key="toast"
                    class="surface-overlay fixed inset-x-4 bottom-[calc(1rem+var(--safe-bottom))] z-50 mx-auto max-w-sm rounded-app-sm px-4 py-3 text-sm text-app-text" {
                    @if done {
                        (t.s("clear-done", "Practice history cleared."))
                    } @else {
                        (t.s("clear-failed", "Could not clear your history. Try again."))
                    }
                }
            }
        };
        let mut page = shell::Page::titled(title);
        page.busy = data.is_none();
        shell::page(shared, page, body)
    }

    fn progress(&self, shared: &Shared, song: &str) -> Html {
        let t = words();
        let back = Some(("/rmhmusic/history", t.s("song-back", "Practice history")));
        if self.missing {
            let mut page = shell::Page::titled(t.s("song-unknown", "Song not found"));
            page.back = back;
            let body = html! {
                p class="text-app-text-muted" { (t.s("song-unknown-body", "That song is not in the songbook.")) }
            };
            return shell::page(shared, page, body);
        }
        let found = self.attempts.here();
        let title = found.map_or("", |f| f.0.as_str());
        let chart_label = t.with("song-chart-label", "Score of each attempt at {{title}}", &[("title", &title)]);
        let modes = [
            ("all", t.s("song-filter-all", "All attempts")),
            ("wait", mode_name(t, Some("wait"))),
            ("play", mode_name(t, Some("play"))),
        ];
        let modes: Vec<Tab> = modes
            .iter()
            .map(|(id, label)| Tab { id, label, icon: None, press: Some(act(&msg(Msg::Mode((*id).to_owned())))) })
            .collect();
        let panel = ["rmm-song-progress-panel-", &self.mode].concat();
        let tabbed = ["rmm-song-progress-tab-", &self.mode].concat();
        let body = html! {
            div class="space-y-6" style="--chart-ink:var(--app-accent);--chart-rule:var(--app-border)" {
                h2 class=(HEADING) { (t.s("song-progress-heading", "Progress")) }
                (tabs(t.s("song-filter-label", "How it was played"), Some("rmm-song-progress"), &self.mode, &modes))
                div role="tabpanel" id=(panel) aria-labelledby=(tabbed) class="space-y-6" {
                    @match &self.attempts {
                        Got::Failed(signed_out) => {
                            (failed(t, *signed_out, ("song-error", "Could not load your attempts."),
                                &["/rmhmusic/history?song=", song].concat(), Msg::Retry))
                        }
                        Got::Loading => {
                            div aria-busy="true" class="space-y-6" {
                                div aria-hidden="true" class="flex h-5 items-center" { (skeleton("h-3 w-56")) }
                                (charts::line_skeleton(&chart_label))
                                ul aria-hidden="true" {
                                    @for _ in 0..3 {
                                        li class="flex justify-between gap-x-4 border-b border-app-border py-3" {
                                            div class="min-w-0" {
                                                div class="flex h-6 items-center" { (skeleton("h-4 w-24")) }
                                                div class="flex h-5 items-center" { (skeleton("h-3 w-32")) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Got::Here((title, attempts)) if attempts.is_empty() => {
                            p class="text-sm text-app-text-muted" {
                                (t.with("song-empty", "No attempts yet. Play {{title}} and each run is kept here.",
                                    &[("title", title)]))
                            }
                        }
                        Got::Here((_, attempts)) => {
                            (self.scores(t, &chart_label, attempts))
                        }
                    }
                }
                a href={ "/rmhmusic/songs/" (encode(song)) } class=(TEXT) { (t.s("song-open", "Play this song")) }
            }
        };
        let mut page = shell::Page::titled(title);
        page.back = back;
        page.busy = matches!(self.attempts, Got::Loading);
        shell::page(shared, page, body)
    }

    fn scores(&self, t: T, chart_label: &str, attempts: &[Entry]) -> Markup {
        let score = |a: &Entry| a.score.unwrap_or(0.0);
        let best = attempts.iter().map(score).fold(0.0, f64::max);
        let worst = attempts.iter().map(score).fold(best, f64::min);
        let points: Vec<(String, f64)> =
            attempts.iter().map(|a| (format::time(&a.created_at, Style::Medium), score(a))).collect();
        let series = t.s("song-series", "Score");
        let summary = t.with(
            "chart-series-summary",
            "{{label}}: from {{first}} to {{last}}, lowest {{min}}, highest {{max}}.",
            &[
                ("label", &series),
                ("first", &format::num(points.first().map_or(0.0, |p| p.1) as i64)),
                ("last", &format::num(points.last().map_or(0.0, |p| p.1) as i64)),
                ("min", &format::num(worst as i64)),
                ("max", &format::num(best as i64)),
            ],
        );
        let words = Words {
            label: chart_label,
            series,
            show_chart: t.s("chart-show", "Show chart"),
            show_table: t.s("chart-table", "Show as table"),
            day: t.s("chart-x", "Attempt"),
            points: t.s("chart-points", "Attempts"),
            summary: &summary,
        };
        html! {
            div class="space-y-6" {
                p class="text-sm text-app-text-muted" {
                    (t.count("song-summary", "{{count}} attempt, best score {{best}}.",
                        "{{count}} attempts, best score {{best}}.", attempts.len() as i64)
                        .replace("{{best}}", &format::num(best as i64)))
                }
                (charts::line(&points, words, self.table, self.point, &act(&msg(Msg::Table)), |i| act(&msg(Msg::Point(i)))))
                ul {
                    @for a in attempts.iter().rev() {
                        li data-key=(a.id)
                            class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-app-border py-3" {
                            div class="min-w-0" {
                                span class="font-medium text-app-text" { (row_score(t, score(a))) }
                                p class="text-sm text-app-text-muted" { (format::time(&a.created_at, Style::DateTime)) }
                            }
                            p class="text-sm text-app-text-muted" {
                                (mode_name(t, a.mode.as_deref()))
                                @if let Some(ms) = a.duration_ms { " · " (format::duration(ms)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Screen for History {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        if self.song.is_some() {
            self.ask_song(cx);
        } else {
            self.ask_summary(cx);
            self.ask_entries(false, cx);
        }
    }

    fn update(&mut self, message: App, _shared: &mut Shared, cx: &mut Cx<App>) {
        if let App::Home(super::Msg::History(message)) = message {
            self.heard(message, cx);
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        if self.asking {
            return (key.key == "Escape").then(|| msg(Msg::Cancel));
        }
        if self.song.is_none() || self.table {
            return None;
        }
        match key.key.as_str() {
            "ArrowLeft" => Some(msg(Msg::Step(-1))),
            "ArrowRight" => Some(msg(Msg::Step(1))),
            _ => None,
        }
    }

    fn view(&self, shared: &Shared) -> Html {
        match &self.song {
            Some(song) => self.progress(shared, song),
            None => self.log(shared),
        }
    }
}
