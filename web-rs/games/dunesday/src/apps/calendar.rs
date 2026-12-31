//! Marathon Calendar (`CalendarApp.tsx`, `Schedule.tsx`): tonight, the plan day by day or as months, and the ways to
//! take it elsewhere: a calendar file, a share link, plain text, the printer.

use kit::{Html, Start, T};
use maud::html;
use serde::{Deserialize, Serialize};

use super::planner::glyphs::{self, glyph};
use super::planner::parts::{self, Choice, LONG, SHORT, fmt_day, label};
use crate::engine::date;
use crate::engine::ics;
use crate::engine::schedule::{PlanDay, PlanEntry, minutes};
use crate::engine::state::Entry;
use crate::ui::app::{App, At, Ctx};
use crate::ui::dom;
use crate::ui::sfx::Sfx;

const PREVIEW_DAYS: usize = 14;
const MONTHS_MOST: usize = 18;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    View(bool),
    ViewArrow(usize, String),
    ShowAll,
    Export,
    Share,
    CopyText,
    /// Whether the clipboard took it, and whether it was the link.
    Copied(bool, bool),
    Print,
    Done(PlanEntry),
    Skip(String),
}

pub struct Calendar {
    month: bool,
    all: bool,
}

/// The first day from today with something on it.
fn tonight<'a>(days: &'a [PlanDay], today: &str) -> Option<&'a PlanDay> {
    days.iter().find(|d| d.date.as_str() >= today && !d.entries.is_empty())
}

fn summary(t: T, titles: &[Entry], entries: &[PlanEntry]) -> String {
    entries.iter().map(|e| label(t, titles, e)).collect::<Vec<_>>().join(" + ")
}

/// What tells one entry from another on a day.
fn key(e: &PlanEntry) -> String {
    format!("{}-{}", e.title_id, e.episodes.or(e.part).map_or(0, |p| p[0]))
}

impl App for Calendar {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self { month: false, all: false }
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::View(month) => self.month = month,
            Msg::ViewArrow(at, key) => {
                self.month = parts::step(at, 2, &key) == 1;
                ctx.focus(".ds-os-win--active [data-seg=\"view\"] [aria-checked=\"true\"]");
            }
            Msg::ShowAll => self.all = !self.all,
            Msg::Export => export(ctx),
            Msg::Share => {
                let code = ctx.desk.book.state.share_code();
                let link = [&Start::address_of("/dunesday"), "#plan=", &code].concat();
                parts::copy_then(ctx, &link, |done| Msg::Copied(done, true));
            }
            Msg::CopyText => {
                let text = plain(ctx);
                parts::copy_then(ctx, &text, |done| Msg::Copied(done, false));
            }
            Msg::Copied(done, link) => {
                let t = ctx.desk.words();
                let said = match (done, link) {
                    (false, _) => t.s("copy-failed", "Couldn’t copy — your browser blocked the clipboard."),
                    (true, true) => {
                        t.s("link-copied", "Share link copied. Friends get your list and pace, not your progress.")
                    }
                    (true, false) => t.s("text-copied", "Plan copied as text."),
                };
                parts::toast(ctx, said);
            }
            Msg::Print => dom::print(),
            Msg::Done(entry) => {
                let today = ctx.desk.book.today.clone();
                let state = &mut ctx.desk.book.state;
                let Some(title) = state.title(&entry.title_id) else { return };
                match (entry.episodes, title.episodes.filter(|&n| n > 0.0)) {
                    (Some([_, last]), Some(total)) => state.set_episodes(&title.id, f64::from(last), total, &today),
                    // Not a toggle: a late second press must not untick it.
                    _ => state.mark_watched([title.id.as_str()], &today),
                }
                ctx.sfx(Sfx::Chime);
            }
            Msg::Skip(day) => ctx.desk.book.state.toggle_skip(&day),
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let days = &book.plan.days;
        let titles = book.state.all_titles();
        let view_label = t.s("view-label", "Schedule view");
        let views: Vec<Choice> = [t.s("view-list", "Day by day"), t.s("view-month", "Calendar")]
            .iter()
            .enumerate()
            .map(|(i, name)| Choice {
                label: (*name).to_owned(),
                on: self.month == (i == 1),
                press: at.act(Msg::View(i == 1)),
                arrow: at.act(Msg::ViewArrow(i, "$key".into())),
            })
            .collect();
        let body = html! {
            div class="ds-toolbar ds-no-print" style="margin-bottom:16px" {
                (parts::segmented(view_label, "view", false, &views))
                div class="ds-row" style="margin-left:auto" {
                    button type="button" class="ds-btn ds-btn--sm" data-do=(at.act(Msg::Export)) disabled[days.is_empty()] {
                        (glyph(glyphs::CALENDAR_PLUS, 14))
                        (t.s("export-ics", "Add to calendar"))
                    }
                    button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Share)) {
                        (glyph(glyphs::LINK_2, 14))
                        (t.s("share", "Share"))
                    }
                    button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::CopyText))
                        disabled[days.is_empty()] {
                        (glyph(glyphs::CLIPBOARD_COPY, 14))
                        (t.s("copy-text", "Copy"))
                    }
                    button type="button" class="ds-btn ds-btn--ghost ds-btn--sm ds-btn--icon" data-do=(at.act(Msg::Print))
                        aria-label=(t.s("print", "Print")) {
                        (glyph(glyphs::PRINTER, 14))
                    }
                }
            }
            (self.tonight(at, &titles))
            @if days.is_empty() {
                p class="ds-muted" {
                    (t.s("empty-plan", "Nothing to schedule. Tick some titles in the watch list below to build a plan."))
                }
            } @else if self.month {
                (months(at, &titles))
            } @else {
                (self.list(at, &titles))
            }
        };
        let id = format!("ds-schedule-{}", at.win.id);
        let icon = glyph(glyphs::CALENDAR_DAYS, 16);
        parts::group(&id, t.s("schedule-title", "Your schedule"), Some(icon), None, "", None, body)
    }
}

impl Calendar {
    fn tonight(&self, at: &At<Msg>, titles: &[Entry]) -> Html {
        let t = at.t;
        let today = at.desk.book.today.as_str();
        let Some(day) = tonight(&at.desk.book.plan.days, today) else { return html! {} };
        let is_today = day.date == today;
        html! {
            div class="ds-tonight" data-key="tonight" {
                div class="ds-row" {
                    (glyph(glyphs::POPCORN, 22))
                    h3 {
                        @if is_today {
                            (t.s("tonight", "Tonight"))
                        } @else {
                            (t.with("next-up", "Next up · {{date}}", &[("date", &fmt_day(&day.date, LONG))]))
                        }
                    }
                    span style="margin-left:auto;font-weight:700" { (minutes(day.minutes)) }
                }
                @for entry in &day.entries {
                    @let hook = parts::find(titles, &entry.title_id).map_or("", |x| x.hook);
                    div class="ds-tonight-item" data-key=(key(entry)) {
                        div style="flex:1;min-width:0" {
                            strong { (label(t, titles, entry)) }
                            @if !hook.is_empty() { div style="font-size:13px;opacity:0.9" { (hook) } }
                        }
                        span { (minutes(entry.minutes)) }
                        @if entry.part.is_none_or(|[a, b]| a == b) {
                            button type="button" class="ds-btn ds-btn--green ds-btn--sm" data-sfx="custom"
                                data-do=(at.act(Msg::Done(entry.clone()))) {
                                (glyph(glyphs::CHECK, 14))
                                (t.s("mark-done", "Watched"))
                            }
                        }
                    }
                }
                @if is_today {
                    div {
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm"
                            data-do=(at.act(Msg::Skip(today.to_owned()))) {
                            (glyph(glyphs::COFFEE, 14))
                            (t.s("skip-tonight", "Not tonight — reshuffle"))
                        }
                    }
                }
            }
        }
    }

    fn list(&self, at: &At<Msg>, titles: &[Entry]) -> Html {
        let t = at.t;
        let all = &at.desk.book.plan.days;
        let shown = if self.all { &all[..] } else { &all[..all.len().min(PREVIEW_DAYS)] };
        // By week, which begins on Monday.
        let mut weeks: Vec<(String, Vec<&PlanDay>)> = Vec::new();
        for day in shown {
            let n = date::parse(&day.date);
            let start = date::format(n - ((date::weekday(n) + 6) % 7) as i64);
            match weeks.last_mut() {
                Some(week) if week.0 == start => week.1.push(day),
                _ => weeks.push((start, vec![day])),
            }
        }
        html! {
            @for (start, days) in &weeks {
                div data-key=(start) {
                    div class="ds-week-head" {
                        (t.with("week-of", "Week of {{date}}",
                            &[("date", &fmt_day(start, &[("month", "short"), ("day", "numeric")]))]))
                    }
                    div class="ds-stack" style="gap:8px" {
                        @for day in days {
                            (row(at, titles, day))
                        }
                    }
                }
            }
            @if all.len() > PREVIEW_DAYS {
                div style="margin-top:14px;text-align:center" class="ds-no-print" data-key="more" {
                    button type="button" class="ds-btn ds-btn--ghost" data-do=(at.act(Msg::ShowAll)) {
                        @if self.all {
                            (t.s("show-less", "Show the next two weeks"))
                        } @else {
                            (t.count("show-all", "Show all {{count}} day", "Show all {{count}} days", all.len() as i64))
                        }
                    }
                }
            }
        }
    }
}

fn row(at: &At<Msg>, titles: &[Entry], day: &PlanDay) -> Html {
    let t = at.t;
    let book = &at.desk.book;
    let off = book.state.settings.skip_dates.contains(&day.date);
    let skipped = off || day.budget == 0.0;
    let over = day.budget > 0.0 && day.minutes > day.budget;
    let mut class = String::from("ds-card ds-day");
    if day.date == book.today {
        class.push_str(" ds-day--today");
    }
    if skipped {
        class.push_str(" ds-day--skip");
    }
    html! {
        div class=(class) data-key=(day.date) {
            div class="ds-date-tile" {
                span class="ds-dow" { (fmt_day(&day.date, &[("weekday", "short")])) }
                span class="ds-dom" { (date::civil(date::parse(&day.date)).2) }
                span class="ds-mon" { (fmt_day(&day.date, &[("month", "short")])) }
            }
            div style="min-width:0" {
                @if skipped && day.entries.is_empty() {
                    div class="ds-row" {
                        span class="ds-muted" { (t.s("day-off", "Day off")) }
                        @if off {
                            button type="button" class="ds-btn ds-btn--ghost ds-btn--sm ds-no-print"
                                data-do=(at.act(Msg::Skip(day.date.clone()))) {
                                (t.s("day-on", "Watch this day after all"))
                            }
                        }
                    }
                } @else {
                    @for entry in &day.entries {
                        div class="ds-entry" data-key=(key(entry)) {
                            @if let Some(x) = parts::find(titles, &entry.title_id) { (tag(t, x.franchise)) }
                            span { (label(t, titles, entry)) }
                            span class="ds-entry-meta" { (minutes(entry.minutes)) }
                        }
                    }
                    div class="ds-row" style="margin-top:6px" data-key="total" {
                        span class="ds-entry-meta" {
                            (t.with("day-total", "{{total}} of a {{budget}} night",
                                &[("total", &minutes(day.minutes)), ("budget", &minutes(day.budget))]))
                        }
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm ds-no-print" style="margin-left:auto"
                            data-do=(at.act(Msg::Skip(day.date.clone()))) {
                            (t.s("take-off", "Take this day off"))
                        }
                    }
                    (parts::progress(day.minutes / day.budget.max(1.0), None, if over { "paused" } else { "" }, false, ""))
                }
            }
        }
    }
}

fn tag(t: T, franchise: &str) -> Html {
    let (class, word) = match franchise {
        "dune" => ("ds-tag ds-tag--dune", t.s("tag-dune", "Dune")),
        "extra" => ("ds-tag ds-tag--extra", t.s("tag-extra", "Extra")),
        _ => ("ds-tag ds-tag--mcu", t.s("tag-mcu", "MCU")),
    };
    html! { span class=(class) { (word) } }
}

/// From the month of the first night through the later of the finish and the deadline.
fn months(at: &At<Msg>, titles: &[Entry]) -> Html {
    let t = at.t;
    let book = &at.desk.book;
    let plan = &book.plan;
    let today = book.today.as_str();
    let deadline = book.state.settings.deadline.as_str();
    let first = plan.days.first().map_or(today, |d| d.date.as_str());
    let finish = plan.finish_date.as_deref().unwrap_or(first);
    let last = if deadline > finish { deadline } else { finish };
    let peak = plan.days.iter().map(|d| d.minutes).fold(1.0_f64, f64::max);
    let mut all = Vec::new();
    let (mut year, mut month, _) = date::civil(date::parse(first));
    while all.len() < MONTHS_MOST {
        let start = date::days_of(year, month, 1);
        if date::format(start).as_str() > last {
            break;
        }
        (year, month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
        all.push((start, date::days_of(year, month, 1) - start));
    }
    // 2026-10-04 is a Sunday.
    let sunday = date::parse("2026-10-04");
    let narrow: Vec<String> = (0..7).map(|i| fmt_day(&date::format(sunday + i), &[("weekday", "narrow")])).collect();
    html! {
        div class="ds-months" data-key="months" {
            @for (start, length) in all {
                @let first_day = date::format(start);
                div class="ds-card ds-month" data-key=(first_day) {
                    h4 { (fmt_day(&first_day, &[("month", "long"), ("year", "numeric")])) }
                    div class="ds-month-grid" {
                        @for name in &narrow { span class="ds-month-dow" aria-hidden="true" { (name) } }
                        @for _ in 0..date::weekday(start) { span class="ds-cell ds-cell--empty" aria-hidden="true" {} }
                        @for i in 0..length {
                            (cell(at, titles, &date::format(start + i), i + 1, peak))
                        }
                    }
                }
            }
            p class="ds-hint" style="grid-column:1 / -1" {
                (t.s("month-hint", "Darker days are longer nights. Tap a future day to take it off (or put it back). Green ring: today · gold ring: your deadline."))
            }
        }
    }
}

fn cell(at: &At<Msg>, titles: &[Entry], day: &str, number: i64, peak: f64) -> Html {
    let t = at.t;
    let book = &at.desk.book;
    let state = &book.state;
    let today = book.today.as_str();
    let planned = book.plan.days.iter().find(|d| d.date == day);
    let level = planned.filter(|d| d.minutes > 0.0).map_or(0, |d| ((d.minutes / peak * 3.0).ceil() as u32).min(3));
    let skip = state.settings.skip_dates.iter().any(|d| d == day);
    let short = fmt_day(day, SHORT);
    let title = match planned.filter(|d| !d.entries.is_empty()) {
        Some(d) => format!("{short}: {} ({})", summary(t, titles, &d.entries), minutes(d.minutes)),
        None => short,
    };
    let spoken = if skip { format!("{title} — {}", t.s("day-off", "Day off")) } else { title.clone() };
    let mut class = String::from("ds-cell");
    let marks = [
        (level == 1, " ds-cell--l1"),
        (level == 2, " ds-cell--l2"),
        (level == 3, " ds-cell--l3"),
        (skip, " ds-cell--skip"),
        (day == today, " ds-cell--today"),
        (day == state.settings.deadline, " ds-cell--deadline"),
        (state.watched.values().any(|d| d == day), " ds-cell--watched"),
    ];
    marks.iter().filter(|m| m.0).for_each(|m| class.push_str(m.1));
    let may = day >= today && day <= state.settings.deadline.as_str();
    html! {
        button type="button" data-key=(day) title=(title) aria-label=(spoken) class=(class)
            data-do=[may.then(|| at.act(Msg::Skip(day.to_owned())))]
            style={ "cursor:" (if day >= today { "pointer" } else { "default" }) } { (number) }
    }
}

/// The calendar file of every night with something on it, handed to the reader.
fn export(ctx: &mut Ctx<Msg>) {
    let t = ctx.desk.words();
    let book = &ctx.desk.book;
    if book.plan.days.is_empty() {
        return;
    }
    let titles = book.state.all_titles();
    let days: Vec<ics::Day> = book
        .plan
        .days
        .iter()
        .filter(|d| !d.entries.is_empty())
        .map(|d| ics::Day {
            date: d.date.clone(),
            minutes: d.minutes,
            summary: format!("Dunesday: {}", summary(t, &titles, &d.entries)),
            lines: d.entries.iter().map(|e| format!("{} ({})", label(t, &titles, e), minutes(e.minutes))).collect(),
        })
        .collect();
    let file = ics::build(&days, &book.state.watch_time, ctx.desk.now);
    let address = ["data:text/calendar;charset=utf-8,", &ics::encode_component(&file)].concat();
    dom::download("dunesday-marathon.ics", &address);
    parts::toast(ctx, t.s("ics-done", "Calendar file downloaded — open it to add every night."));
}

fn plain(ctx: &Ctx<Msg>) -> String {
    let t = ctx.desk.words();
    let book = &ctx.desk.book;
    let titles = book.state.all_titles();
    let mut lines = vec![t.s("text-header", "My Dunesday marathon plan").to_owned()];
    lines.extend(book.plan.days.iter().filter(|d| !d.entries.is_empty()).map(|d| {
        format!("{} — {} ({})", fmt_day(&d.date, SHORT), summary(t, &titles, &d.entries), minutes(d.minutes))
    }));
    lines.join("\n")
}
