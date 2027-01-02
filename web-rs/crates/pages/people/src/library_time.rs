//! Reading time on My reading (`components/reading/ReadingTimeSection.tsx`), asked for by the browser, which alone
//! knows the reader's time zone, and which writes the days as the reader's own (`time[data-day]`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct Seconds {
    day: Option<String>,
    #[serde(rename = "weekStart")]
    week: Option<String>,
    title: Option<String>,
    seconds: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    track_time: bool,
    weekly_minutes_target: Option<u32>,
    today: String,
    days: Vec<Seconds>,
    week_seconds: u64,
    previous_weeks: Vec<Seconds>,
    top_this_month: Vec<Seconds>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let mut path = String::from("/api/reading/time?locale=");
    path.push_str(&segment(address.query("locale").unwrap_or("en")));
    if let Some(zone) = address.query("tz") {
        path.push_str("&tz=");
        path.push_str(&segment(zone));
    }
    vec![path]
}

pub fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("reading-time");
    let Some(s) = answers.found::<Summary>(0) else {
        return drawn(view! {
            <div class="lbc-time" data-time="">
                <p class="t-body text-site-text-muted" role="status">{t.s("load-failed", "Could not load your reading time.")}</p>
            </div>
        });
    };
    let minutes = |seconds: u64| {
        let n = if seconds == 0 { 0 } else { ((seconds + 30) / 60).max(1) };
        t.count("minutes-short", "{{count}} min", "{{count}} min", n as usize).into_owned()
    };
    let date = |day: &str| view! { <time data-day=day.to_owned()>{day.to_owned()}</time> };
    let has = s.week_seconds > 0 || s.previous_weeks.iter().any(|w| w.seconds > 0) || !s.top_this_month.is_empty();
    let week_minutes = if s.week_seconds == 0 { 0 } else { ((s.week_seconds + 30) / 60).max(1) };
    let week = match s.weekly_minutes_target {
        Some(target) => t
            .with("week-progress", "{{done}} of {{target}} minutes", &[("done", &week_minutes), ("target", &target)])
            .into_owned(),
        None => minutes(s.week_seconds),
    };
    let target = s.weekly_minutes_target.map(|n| n.to_string()).unwrap_or_default();
    let invalid = t
        .count(
            "target-invalid",
            "Enter a target between {{min}} and {{max}} minute.",
            "Enter a target between {{min}} and {{max}} minutes.",
            2000,
        )
        .replace("{{min}}", "10")
        .replace("{{max}}", "2000");
    let settings = if s.track_time {
        view! {
            <form data-target="" novalidate="" class="lbc-target">
                <label>
                    <span class="t-label">{t.s("target-label", "Weekly target (minutes)")}</span>
                    <input type="number" name="minutes" inputmode="numeric" min="10" max="2000" data-slot="input" class=super::library::INPUT value=target />
                </label>
                <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>{t.s("target-save", "Save target")}</button>
                {s.weekly_minutes_target.map(|_| view! {
                    <button type="button" data-do="target-clear" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Default)>{t.s("target-clear", "Clear target")}</button>
                })}
            </form>
        }
        .into_any()
    } else {
        view! { <p class="t-meta">{t.s("off-note", "Tracking is off. Nothing is measured or sent.")}</p> }.into_any()
    };
    let row = |name: AnyView, seconds: u64| view! { <li><span class="t-body">{name}</span><span class="t-meta">{minutes(seconds)}</span></li> };
    let figures = (s.track_time || has).then(|| {
        let days = s
            .days
            .iter()
            .map(|d| {
                let day = d.day.clone().unwrap_or_default();
                let today = (day == s.today).then(|| view! { <span class="t-meta ms-2">{t.s("today", "Today")}</span> });
                row(view! { {date(&day)} {today} }.into_any(), d.seconds)
            })
            .collect_view();
        let weeks = s
            .previous_weeks
            .iter()
            .map(|w| {
                let day = w.week.clone().unwrap_or_default();
                let words = t.s("week-of", "Week of {{date}}");
                let (before, after) = words.split_once("{{date}}").unwrap_or((words, ""));
                row(view! { {before} {date(&day)} {after} }.into_any(), w.seconds)
            })
            .collect_view();
        let top = s
            .top_this_month
            .iter()
            .map(|d| row(view! { <bdi>{d.title.clone().unwrap_or_default()}</bdi> }.into_any(), d.seconds))
            .collect_view();
        view! {
            <div class="lbc-figures">
                <div><h4 class="t-label">{t.s("this-week", "This week")}</h4><p class="lbc-count">{week}</p><ul>{days}</ul></div>
                <div><h4 class="t-label">{t.s("previous-weeks", "Previous four weeks")}</h4><ul>{weeks}</ul></div>
                <div>
                    <h4 class="t-label">{t.s("top-month", "Most time this month")}</h4>
                    {s.top_this_month.is_empty().then(|| view! { <p class="t-meta">{t.s("top-empty", "Nothing read yet this month.")}</p> })}
                    <ul>{top}</ul>
                </div>
            </div>
        }
    });
    drawn(view! {
        <div class="lbc-time" data-time=""
            data-failed=t.s("save-failed", "Could not save that.")
            data-saved=t.s("target-saved", "Weekly target saved.")
            data-invalid=invalid
            data-delete-title=t.s("delete-title", "Delete your reading time?")
            data-delete-body=t.s("delete-body", "Every day and document total is removed. This cannot be undone.")
            data-delete-label=t.s("delete-confirm", "Delete")
            data-deleted=t.s("deleted", "Reading time deleted.")
            data-delete-failed=t.s("delete-failed", "Could not delete your reading time.")
        >
            <header>
                <div>
                    <h3 class="t-heading">{t.s("title", "Reading time")}</h3>
                    <p class="t-body text-site-text-muted">{t.s("hint", "Counted from scrolling, keys and page turns while a book or article is open. Only you can see it.")}</p>
                </div>
                <button type="button" role="switch" data-do="track" aria-checked=if s.track_time { "true" } else { "false" } data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                    <span class="lbc-knob" aria-hidden="true"></span>
                    {t.s("track-label", "Keep track of my reading time")}
                </button>
            </header>
            {settings}
            {figures}
            <button type="button" data-do="time-delete" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{t.s("delete", "Delete my reading time")}</button>
        </div>
    })
}
