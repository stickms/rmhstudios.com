//! `/daily/stats` (`components/daily-puzzles/DailyStats.tsx`, `StatsCalendar.tsx`), in the words of `daily-stats`. A
//! member's figures are the server's; a visitor's are reckoned from this device's stores.

mod intl;

use std::borrow::Cow;
use std::collections::BTreeMap;

use daily::icons::Icon;
use daily::modes::{self, MODES};
use daily::persist::Store;
use daily::seed::{self, Day};
use daily::shell;
use daily::stats::{self, DailyStats, ModeStats};
use intl::Said;
use kit::{Answer, Cx, Game, Html, Start, act, html, number, use_t};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Msg {
    Stats(u16, String),
    Retry,
    /// A month back or on.
    Month(i32),
    /// The puzzle the calendar shows, or all.
    Mode(String),
}

#[derive(Debug)]
pub enum Figures {
    Loading,
    Failed,
    Ready(Box<DailyStats>),
}

#[derive(Debug)]
pub struct Page {
    signed_in: bool,
    today: Day,
    figures: Figures,
    /// The first of the month the calendar shows.
    month: Day,
    mode: String,
}

fn first_of(day: Day) -> Day {
    Day::new(day.y, day.m, 1)
}

fn month_by(first: Day, by: i32) -> Day {
    let months = first.y * 12 + first.m as i32 - 1 + by;
    Day::new(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1)
}

impl Page {
    pub fn stats(&self) -> Option<&DailyStats> {
        match &self.figures {
            Figures::Ready(stats) => Some(stats),
            _ => None,
        }
    }

    fn ask(cx: &mut Cx<Msg>) {
        cx.get(stats::STATS_PATH, |a| Msg::Stats(a.status, a.text));
    }

    /// The first month with something solved, and this one.
    fn months(&self) -> (Day, Day) {
        let last = first_of(self.today);
        let first = self.stats().and_then(|s| s.first_day.as_deref()).and_then(Day::parse).map_or(last, first_of);
        (first, last)
    }
}

impl Game for Page {
    const ID: &'static str = "daily-puzzles";
    const NAME: &'static str = "Daily Puzzles";
    type Msg = Msg;

    fn cover() -> Html {
        shell::page(
            false,
            html! {
                div aria-hidden="true" class="flex flex-col gap-8" {
                    div class="h-8 w-64 max-w-full rounded-site-sm bg-site-bg-subtle" {}
                    div class="h-28 rounded-site-sm bg-site-bg-subtle" {}
                    div class="h-40 rounded-site-sm bg-site-bg-subtle" {}
                }
            },
        )
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let today = seed::today(cx.clock);
        let signed_in = start.user.is_some();
        let figures = if signed_in {
            Self::ask(cx);
            Figures::Loading
        } else {
            let rows = stats::device_rows(start, &Store::load(start));
            Figures::Ready(Box::new(stats::compute(&rows, today)))
        };
        Self { signed_in, today, figures, month: first_of(today), mode: String::new() }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Stats(status, text) => {
                let read = Answer { status, text }.found::<DailyStats>();
                self.figures = read.map_or(Figures::Failed, |stats| Figures::Ready(Box::new(stats)));
            }
            Msg::Retry => {
                self.figures = Figures::Loading;
                Self::ask(cx);
            }
            Msg::Month(by) => {
                let (first, last) = self.months();
                let month = month_by(self.month, by.signum());
                if month >= first && month <= last {
                    self.month = month;
                }
            }
            Msg::Mode(mode) => self.mode = mode,
        }
    }

    fn view(&self) -> Html {
        let t = use_t("daily-stats");
        shell::page(
            false,
            html! {
                (shell::back_link())
                h1 class="t-title mb-6 text-site-text" { (t.s("title", "Daily puzzle statistics")) }
                @match &self.figures {
                    Figures::Loading => {
                        div class="flex flex-col gap-8" role="status" aria-label=(t.s("loading", "Loading your statistics…")) {
                            (overall(None))
                            div aria-hidden="true" data-slot="skeleton" class="h-40 w-full rounded-site-sm bg-site-bg-subtle" {}
                        }
                    }
                    Figures::Failed => {
                        div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8" {
                            p class="t-heading text-site-text" { (t.s("error-title", "Could not load your statistics")) }
                            div class="mt-2" { (shell::button(&act(&Msg::Retry), "default", "", false, html! { (t.s("retry", "Try again")) })) }
                        }
                    }
                    Figures::Ready(stats) => (self.ready(stats)),
                }
            },
        )
    }
}

impl Page {
    fn ready(&self, stats: &DailyStats) -> Html {
        let t = use_t("daily-stats");
        html! {
            div class="flex flex-col gap-8" {
                @if !self.signed_in {
                    div class="flex flex-wrap items-center justify-between gap-3 border-b border-site-border pb-4" {
                        p class="t-body max-w-prose text-site-text-muted" {
                            (t.s("guest-note", "These figures come from this browser. Sign in to keep your history and streak across devices."))
                        }
                        (shell::button_link("/login?callbackURL=%2Fdaily%2Fstats", "default", "", html! { (t.s("sign-in", "Sign in")) }))
                    }
                }
                @if stats.total_solves == 0 {
                    div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8" {
                        p class="t-heading text-site-text" { (t.s("empty-title", "No puzzles solved yet")) }
                        p class="t-body max-w-prose text-site-text-muted" {
                            (t.s("empty-description", "Solve a daily puzzle and your streak and scores appear here."))
                        }
                        div class="mt-2" { (shell::button_link("/daily", "default", "", html! { (t.s("empty-action", "Play today")) })) }
                    }
                } @else {
                    (overall(Some(stats)))
                    (self.calendar(stats))
                    @for mode in &stats.modes { (mode_section(mode)) }
                }
            }
        }
    }

    fn calendar(&self, stats: &DailyStats) -> Html {
        let t = use_t("daily-stats");
        let (first, last) = self.months();
        let start = intl::first_day_of_week();
        let lead = (self.month.weekday() + 7 - start) % 7;
        let mut cursor = self.month.add(-i64::from(lead));
        let mut weeks: Vec<Vec<Day>> = Vec::new();
        loop {
            weeks.push((0..7).map(|i| cursor.add(i)).collect());
            cursor = cursor.add(7);
            if first_of(cursor) != self.month {
                break;
            }
        }
        let count = |day: Day| {
            stats.days.get(&day.key()).map_or(0, |solved| {
                if self.mode.is_empty() { solved.len() } else { usize::from(solved.contains(&self.mode)) }
            })
        };
        let month = intl::date(self.month, Said::Month);
        html! {
            section aria-labelledby="daily-stats-calendar" class="flex flex-col gap-3" {
                div class="flex flex-wrap items-center justify-between gap-3" {
                    h2 id="daily-stats-calendar" class="t-heading text-site-text" { (t.s("calendar-heading", "Calendar")) }
                    select aria-label=(t.s("calendar-filter", "Show puzzle")) data-change=(act(&Msg::Mode("$value".to_owned())))
                        class="h-9 rounded-site border border-site-border bg-site-surface px-3 text-sm text-site-text pointer-coarse:h-11" {
                        option value="" selected[self.mode.is_empty()] { (t.s("calendar-all-puzzles", "All puzzles")) }
                        @for mode in &MODES {
                            option value=(mode.id) selected[self.mode == mode.id] { (modes::mode_title(t, mode.id)) }
                        }
                    }
                }
                div class="flex items-center justify-between" {
                    (arrow(&act(&Msg::Month(-1)), t.s("calendar-prev", "Previous month"), self.month <= first, Icon::ArrowLeft))
                    p class="t-label text-site-text" aria-live="polite" { (month) }
                    (arrow(&act(&Msg::Month(1)), t.s("calendar-next", "Next month"), self.month >= last, Icon::ArrowRight))
                }
                table class="w-full table-fixed border-collapse" {
                    caption class="sr-only" { (month) }
                    thead {
                        tr {
                            th scope="col" class="w-0 overflow-hidden p-0" { span class="sr-only" { (t.s("calendar-week", "Week")) } }
                            @for day in &weeks[0] {
                                th scope="col" class="t-meta pb-2 text-center font-normal" {
                                    abbr title=(intl::date(*day, Said::WeekdayLong)) class="no-underline" { (intl::date(*day, Said::Weekday)) }
                                }
                            }
                        }
                    }
                    tbody {
                        @for week in &weeks {
                            tr data-key=(week[0].key()) {
                                th scope="row" class="w-0 overflow-hidden p-0" {
                                    span class="sr-only" {
                                        (t.with("calendar-week-of", "Week of {{date}}", &[("date", &intl::date(week[0], Said::Day))]))
                                    }
                                }
                                @for &day in week {
                                    @let inside = first_of(day) == self.month;
                                    @let solved = if inside { count(day) } else { 0 };
                                    td class={ "h-12 border-t border-site-border p-1 text-center align-top "
                                        (if solved > 0 { "bg-site-bg-subtle " } else { "" })
                                        (if day == self.today { "font-semibold" } else { "" }) } {
                                        @if inside {
                                            span aria-hidden="true" class="t-meta block text-site-text" { (day.d) }
                                            @if solved > 0 {
                                                span aria-hidden="true" class="t-meta block text-site-text" { (number(solved as f64)) }
                                            }
                                            span class="sr-only" { (day_words(intl::date(day, Said::Day), solved)) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn day_words(date: String, solved: usize) -> String {
    let t = use_t("daily-stats");
    if solved > 0 {
        t.count(
            "calendar-day-solved",
            "{{date}}: {{count}} puzzle solved",
            "{{date}}: {{count}} puzzles solved",
            solved as i64,
        )
        .replace("{{date}}", &date)
    } else {
        t.with("calendar-day-none", "{{date}}: no puzzles solved", &[("date", &date)]).into_owned()
    }
}

fn arrow(press: &str, label: &str, disabled: bool, icon: Icon) -> Html {
    html! {
        button type="button" aria-label=(label) title=(label) data-do=(press) disabled[disabled]
            class={ (shell::BUTTON) " " (shell::GHOST) " " (shell::ICON) } {
            (icon.draw("size-4 shrink-0 rtl:-scale-x-100"))
        }
    }
}

/// A list of figures; None while they load.
fn figures(items: &[(&str, Option<String>)]) -> Html {
    html! {
        dl class="grid grid-cols-2 gap-x-6 gap-y-4 sm:grid-cols-3" {
            @for (label, value) in items {
                div class="flex flex-col gap-1" {
                    dt class="t-label" { (label) }
                    dd class="t-title tabular-nums text-site-text" {
                        @if let Some(value) = value {
                            (value)
                        } @else {
                            div aria-hidden="true" data-slot="skeleton" class="h-[1em] w-[4ch] rounded-site-sm bg-site-bg-subtle" {}
                        }
                    }
                }
            }
        }
    }
}

fn overall(stats: Option<&DailyStats>) -> Html {
    let t = use_t("daily-stats");
    html! {
        section aria-labelledby="daily-stats-overall" class="flex flex-col gap-4" {
            h2 id="daily-stats-overall" class="t-heading text-site-text" { (t.s("overall-heading", "Overall")) }
            (figures(&[
                (t.s("figure-streak", "Current streak"), stats.map(|s| number(s.current_streak.into()))),
                (t.s("figure-longest", "Longest streak"), stats.map(|s| number(s.longest_streak.into()))),
                (t.s("figure-days-played", "Days played"), stats.map(|s| number(s.days_played.into()))),
            ]))
        }
    }
}

/// Seconds as `m:ss`.
fn clock(seconds: f64) -> String {
    let s = kit::js::round(seconds).max(0);
    [&(s / 60).to_string(), ":", &(100 + s % 60).to_string()[1..]].concat()
}

/// A best or an average: a time, or a number with at most one decimal.
fn shown(metric: &str, value: Option<f64>) -> String {
    match value {
        None => "–".to_owned(),
        Some(value) if metric == "time" => clock(value),
        #[cfg(target_arch = "wasm32")]
        Some(value) => number((value * 10.0).round() / 10.0),
        #[cfg(not(target_arch = "wasm32"))]
        Some(value) => kit::js::short(value),
    }
}

fn mode_section(stats: &ModeStats) -> Html {
    let t = use_t("daily-stats");
    let title = modes::mode_title(t, &stats.mode);
    let metric = stats.metric.as_str();
    let show = |n: f64| if metric == "time" { clock(n) } else { number(n) };
    let bars: Vec<(Cow<'static, str>, u32)> = stats
        .distribution
        .iter()
        .map(|b| {
            let label = match b.max {
                None => t.with("bucket-open", "{{min}}+", &[("min", &show(b.min))]),
                Some(max) => t.with("bucket-range", "{{min}}–{{max}}", &[("min", &show(b.min)), ("max", &show(max))]),
            };
            (label, b.count)
        })
        .collect();
    let (best, average) = match metric {
        "moves" => (t.s("figure-best-moves", "Fewest moves"), t.s("figure-average-moves", "Average moves")),
        "time" => (t.s("figure-best-time", "Fastest time"), t.s("figure-average-time", "Average time")),
        _ => (t.s("figure-best-score", "Best score"), t.s("figure-average-score", "Average score")),
    };
    let id = ["daily-stats-", &stats.mode].concat();
    let named: BTreeMap<&str, &str> = BTreeMap::from([("mode", title)]);
    let of_mode = |key: &str, english: &'static str| {
        let vars: Vec<(&str, &dyn std::fmt::Display)> =
            named.iter().map(|(k, v)| (*k, v as &dyn std::fmt::Display)).collect();
        t.with(key, english, &vars)
    };
    html! {
        section data-key=(stats.mode) aria-labelledby=(id) class="flex flex-col gap-4 border-t border-site-border pt-6" {
            h2 id=(id) class="t-heading text-site-text" { (title) }
            @if stats.played == 0 {
                p class="t-body text-site-text-muted" { (t.s("mode-empty", "Not played yet.")) }
            } @else {
                (figures(&[
                    (t.s("figure-played", "Played"), Some(number(stats.played.into()))),
                    (t.s("figure-solved", "Solved"), Some(number(stats.solved.into()))),
                    (t.s("figure-solve-rate", "Solve rate"), Some(intl::percent(stats.solve_rate))),
                    (t.s("figure-streak", "Current streak"), Some(number(stats.current_streak.into()))),
                    (t.s("figure-longest", "Longest streak"), Some(number(stats.longest_streak.into()))),
                    (best, Some(shown(metric, stats.best))),
                    (average, Some(shown(metric, stats.average))),
                ]))
                @if stats.solved > 0 {
                    (chart(
                        &bars,
                        &of_mode("distribution-label", "Results for {{mode}}"),
                        &of_mode("distribution-summary", "How your {{mode}} results are spread across ranges."),
                    ))
                    ul aria-hidden="true" class="t-meta m-0 flex list-none flex-wrap gap-x-4 gap-y-1 p-0" {
                        @for (label, count) in bars.iter().filter(|(_, count)| *count > 0) {
                            li { (label) ": " (number((*count).into())) }
                        }
                    }
                }
            }
        }
    }
}

/// `components/ui/bar-chart.tsx`, of counts.
fn chart(bars: &[(Cow<'static, str>, u32)], label: &str, summary: &str) -> Html {
    let t = use_t("daily-stats");
    let max = bars.iter().map(|(_, count)| *count).max().unwrap_or(0);
    html! {
        figure class="m-0" {
            figcaption class="sr-only" { (summary) }
            div aria-hidden="true" class="flex h-28 items-end gap-0.5 border-b border-site-border" {
                @for (_, count) in bars {
                    div class="min-w-0 flex-1" style={
                        "height:" (kit::js::short(if max > 0 { f64::from(*count) / f64::from(max) * 100.0 } else { 0.0 }))
                        "%;min-height:" (if *count > 0 { "2px" } else { "0" })
                        ";background:var(--chart-ink, var(--site-text))" } {}
                }
            }
            @if let (Some(first), Some(last)) = (bars.first(), bars.last()) {
                div aria-hidden="true" class="t-meta mt-1 flex justify-between" { span { (first.0) } span { (last.0) } }
            }
            div class="sr-only" {
                table {
                    caption { (label) }
                    thead {
                        tr {
                            th scope="col" { (t.s("distribution-column-range", "Range")) }
                            th scope="col" { (t.s("distribution-column-count", "Runs")) }
                        }
                    }
                    tbody {
                        @for (label, count) in bars { tr { th scope="row" { (label) } td { (number((*count).into())) } } }
                    }
                }
            }
        }
    }
}

kit::page!(Page);
