//! The community's numbers (`ModInsights.tsx`), with `LineChart` and `BarChart` as SVG the server draws.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Here, answer, around, grouped};
use crate::address::Address;
use crate::calc::chart;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::pages::Answers;
use crate::ui::button::{Size, Variant};

pub(super) fn range(address: &Address) -> &'static str {
    match address.query("range") {
        Some("90") => "90",
        Some("365") => "365",
        _ => "28",
    }
}

#[derive(Deserialize, Clone, Copy)]
struct Compared {
    value: i64,
    previous: i64,
    change: i64,
}

#[derive(Deserialize)]
struct Line {
    day: String,
    total: i64,
}

#[derive(Deserialize)]
struct Week {
    week: String,
    posts: i64,
    posters: i64,
    reactions: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TopPost {
    id: String,
    author: String,
    author_name: Option<String>,
    excerpt: String,
    likes: Option<i64>,
    reactions: Option<i64>,
    replies: Option<i64>,
}

#[derive(Deserialize)]
struct Flair {
    name: Option<String>,
    posts: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Insights {
    range: u32,
    time_zone: String,
    losses_known_from: Option<String>,
    members: i64,
    net_change: Compared,
    joins: Compared,
    leaves: Compared,
    removed: Compared,
    posts: Compared,
    posters: Compared,
    reactors: Compared,
    member_line: Vec<Line>,
    weekly: Vec<Week>,
    top_posts: Vec<TopPost>,
    hours: Vec<Vec<u64>>,
    flairs: Vec<Flair>,
}

/// `2026-12-28` as the page writes a day.
fn day_of(key: &str, how: Day) -> String {
    Moment::read(&[key, "T00:00:00Z"].concat()).map_or_else(|| key.to_owned(), |at| at.day(how))
}

pub(super) fn insights(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("community-insights");
    let chosen = range(here.address);
    let options = ["28", "90", "365"]
        .into_iter()
        .map(|days| {
            let n: usize = days.parse().unwrap_or(28);
            let words = t.count("range-option", "Last {{days}} day", "Last {{days}} days", n).replace("{{days}}", days);
            view! { <option value=days selected=days == chosen>{words}</option> }
        })
        .collect_view();
    let found = answer::<Insights>(answers, 0);
    let zone = found.as_ref().map(|i| i.time_zone.clone());
    // The server cannot know where the reader is: the browser asks again with its own zone.
    let asked = here.address.query("tz").is_some();
    let head = view! {
        <div class="md-head">
            <h2 class="md-title">{t.s("title", "Insights")}</h2>
            <select
                data-slot="select"
                class="md-field"
                data-range=""
                data-base=here.view("").replace("#mod", "")
                aria-label=t.s("range-label", "Time range")
            >
                {options}
            </select>
        </div>
    };
    let body = match found {
        None => view! {
            <div class="md-head">
                <p class="t-heading">{t.s("error-title", "Could not load the insights")}</p>
                <p class="t-meta">{t.s("error-body", "Try again in a moment.")}</p>
                <a class="md-seg" href=here.view(&["&range=", chosen].concat()) data-native="">
                    {t.s("retry", "Try again")}
                </a>
            </div>
        }
        .into_any(),
        Some(data) => numbers(data),
    };
    view! {
        {head}
        <div data-live="insights" data-zone=zone data-asked=asked.then_some("")>{body}</div>
    }
    .into_any()
}

fn figure(label: &str, value: i64, compared: Option<(Compared, u32)>) -> AnyView {
    let t = use_t("community-insights");
    let label = label.to_owned();
    let under = compared.map(|(c, days)| {
        let words = t
            .count(
                "vs-previous",
                "Previous {{days}} day: {{previous}} ({{change}})",
                "Previous {{days}} days: {{previous}} ({{change}})",
                days as usize,
            )
            .replace("{{days}}", &days.to_string())
            .replace("{{previous}}", &grouped(c.previous))
            .replace("{{change}}", &[if c.change > 0 { "+" } else { "" }, &grouped(c.change)].concat());
        view! { <dd class="t-meta">{words}</dd> }
    });
    view! {
        <div>
            <dt class="t-label">{label}</dt>
            <dd class="md-figure">{grouped(value)}</dd>
            {under}
        </div>
    }
    .into_any()
}

fn numbers(data: Insights) -> AnyView {
    let t = use_t("community-insights");
    let days = data.range;
    let compared = |label: &str, c: Compared| figure(label, c.value, Some((c, days)));
    let losses = match &data.losses_known_from {
        Some(day) => t
            .with(
                "losses-known-from",
                "People leaving are recorded from {{date}}. Before that only joins are known.",
                &[("date", &day_of(day, Day::Medium))],
            )
            .into_owned(),
        None => t.s("losses-unknown", "People leaving are not recorded yet. For now only joins are known.").to_owned(),
    };
    let top = if data.top_posts.is_empty() {
        let words = t.s("top-empty", "No post in this range has had a like, reaction or reply yet.");
        view! { <p class="t-meta">{words}</p> }.into_any()
    } else {
        let rows = data.top_posts.into_iter().map(top_post).collect_view();
        view! { <ol class="md-rows">{rows}</ol> }.into_any()
    };
    let weekly = |label: &str, values: Vec<i64>, weeks: &[Week]| bars(label, values, weeks);
    let flairs = if data.flairs.is_empty() {
        view! { <p class="t-meta">{t.s("flairs-empty", "No posts in this range.")}</p> }.into_any()
    } else {
        let rows = data
            .flairs
            .into_iter()
            .map(|flair| {
                let name = flair.name.unwrap_or_else(|| t.s("flairs-none", "No flair").to_owned());
                view! {
                    <tr>
                        <th scope="row" dir="auto">{name}</th>
                        <td>{grouped(flair.posts)}</td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <table class="md-table">
                <caption class="sr-only">{t.s("flairs-caption", "Posts per flair")}</caption>
                <thead>
                    <tr>
                        <th scope="col">{t.s("flairs-flair", "Flair")}</th>
                        <th scope="col">{t.s("flairs-posts", "Posts")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        }
        .into_any()
    };
    let posts: Vec<i64> = data.weekly.iter().map(|w| w.posts).collect();
    let posters: Vec<i64> = data.weekly.iter().map(|w| w.posters).collect();
    let reactions: Vec<i64> = data.weekly.iter().map(|w| w.reactions).collect();
    view! {
        <p class="t-meta">{losses}</p>
        <dl class="md-figures">
            {figure(t.s("figure-members", "Members now"), data.members, None)}
            {compared(t.s("figure-net", "Net change"), data.net_change)}
            {compared(t.s("figure-joins", "Joined"), data.joins)}
            {compared(t.s("figure-leaves", "Left"), data.leaves)}
            {compared(t.s("figure-removed", "Removed"), data.removed)}
            {compared(t.s("figure-posts", "Posts"), data.posts)}
            {compared(t.s("figure-posters", "People who posted"), data.posters)}
            {compared(t.s("figure-reactors", "People who reacted"), data.reactors)}
        </dl>
        <section class="md-block">{line(&data.member_line)}</section>
        <section class="md-block">
            <h3 class="t-heading">{t.s("weekly-heading", "Activity by week")}</h3>
            {weekly(t.s("weekly-posts", "Posts per week"), posts, &data.weekly)}
            {weekly(t.s("weekly-posters", "People who posted, per week"), posters, &data.weekly)}
            {weekly(t.s("weekly-reactions", "Reactions and likes per week"), reactions, &data.weekly)}
        </section>
        <section class="md-block">
            <h3 class="t-heading">{t.s("top-heading", "Top posts")}</h3>
            {top}
        </section>
        <section class="md-block">
            <h3 class="t-heading">{t.s("hours-heading", "Activity by hour")}</h3>
            {hours(data.hours, &data.time_zone)}
        </section>
        <section class="md-block">
            <h3 class="t-heading">{t.s("flairs-heading", "Flair use")}</h3>
            {flairs}
        </section>
    }
    .into_any()
}

fn top_post(p: TopPost) -> AnyView {
    let t = use_t("community-insights");
    let to = crate::link::localized(&["/u/", &crate::address::segment(&p.author), "/post/", &p.id].concat());
    let text = if p.excerpt.is_empty() { t.s("top-no-text", "Post without text").to_owned() } else { p.excerpt };
    let counts = match (p.likes, p.reactions, p.replies) {
        (Some(likes), Some(reactions), Some(replies)) => {
            t.with(
                "top-counts",
                "{{likes}} likes, {{reactions}} reactions, {{replies}} replies",
                &[("likes", &grouped(likes)), ("reactions", &grouped(reactions)), ("replies", &grouped(replies))],
            )
            .into_owned()
                + " · "
        }
        _ => String::new(),
    };
    view! {
        <li class="md-row">
            <a class="md-link md-clamp" href=to dir="auto">{text}</a>
            <p class="t-meta">{counts} <bdi>{p.author_name.unwrap_or(p.author)}</bdi></p>
        </li>
    }
    .into_any()
}

const WIDTH: u32 = 640;
const HEIGHT: u32 = 220;
const EDGE: u32 = 12;

/// The members over time: a line, each day a point the keyboard reaches, and the same numbers as a table.
fn line(points: &[Line]) -> AnyView {
    let t = use_t("community-insights");
    let label = t.s("members-over-time", "Members over time");
    let series = t.s("series-members", "Members");
    if points.is_empty() {
        return view! { <h3 class="t-heading">{label}</h3> }.into_any();
    }
    let values: Vec<i64> = points.iter().map(|p| p.total).collect();
    let low = values.iter().copied().min().unwrap_or(0);
    let high = values.iter().copied().max().unwrap_or(0);
    let span = (high - low).max(1);
    let inner = (WIDTH - 2 * EDGE, HEIGHT - 2 * EDGE);
    let path = chart::line(&values, inner.0, inner.1);
    let last = points.len().saturating_sub(1).max(1) as i64;
    let dots = points
        .iter()
        .enumerate()
        .map(|(n, p)| {
            let x = i64::from(inner.0) * n as i64 / last;
            let y = if high == low {
                i64::from(inner.1) / 2
            } else {
                i64::from(inner.1) - i64::from(inner.1) * (p.total - low) / span
            };
            let reading = [&day_of(&p.day, Day::Short), ": ", series, " ", &grouped(p.total)].concat();
            let stop = if n + 1 == points.len() { "0" } else { "-1" };
            view! { <circle cx=x cy=y r="6" role="img" tabindex=stop aria-label=reading></circle> }
        })
        .collect_view();
    let first = points.first().map(|p| day_of(&p.day, Day::Short));
    let end = points.last().map(|p| day_of(&p.day, Day::Short));
    let summary = t
        .with(
            "chart-series-summary",
            "{{label}}: from {{first}} to {{last}}, lowest {{min}}, highest {{max}}.",
            &[
                ("label", &series),
                ("first", &grouped(values[0])),
                ("last", &grouped(values[values.len() - 1])),
                ("min", &grouped(low)),
                ("max", &grouped(high)),
            ],
        )
        .into_owned();
    let rows = points
        .iter()
        .map(|p| {
            view! {
                <tr>
                    <th scope="row">{day_of(&p.day, Day::Short)}</th>
                    <td>{grouped(p.total)}</td>
                </tr>
            }
        })
        .collect_view();
    let view_box = format!("-{EDGE} -{EDGE} {WIDTH} {HEIGHT}");
    view! {
        <div class="md-head">
            <h3 class="t-heading">{label}</h3>
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                class=Variant::Ghost.class(Size::Sm)
                data-act="table"
                aria-pressed="false"
                data-chart=t.s("chart-show-chart", "Show as chart")
                data-table=t.s("chart-show-table", "Show as table")
            >
                {t.s("chart-show-table", "Show as table")}
            </button>
        </div>
        <div data-chart-drawn="">
            <p class="md-scale t-meta">
                <span>{grouped(high)}</span>
                <span>{grouped(low)}</span>
            </p>
            <div role="group" aria-label=t.s("chart-points", "Data points")>
                <svg class="md-line" viewBox=view_box dir="ltr">
                    <title>{[label, ". ", &summary].concat()}</title>
                    <polyline points=path></polyline>
                    {dots}
                </svg>
            </div>
            <p class="md-scale t-meta">
                <span>{first}</span>
                <span>{end}</span>
            </p>
            <p class="t-meta md-reading" aria-live="polite" data-reading=""></p>
        </div>
        <div class="md-scroll" data-chart-table="" hidden="">
            <table class="md-table">
                <caption class="sr-only">{label}</caption>
                <thead>
                    <tr>
                        <th scope="col">{t.s("chart-table-day", "Day")}</th>
                        <th scope="col">{series}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
    .into_any()
}

/// A week's bars, with their words and numbers for a reader who does not see them.
fn bars(label: &str, values: Vec<i64>, weeks: &[Week]) -> AnyView {
    let t = use_t("community-insights");
    let most = values.iter().copied().max().unwrap_or(0).max(0);
    let total: i64 = values.iter().sum();
    let summary = t
        .with(
            "bar-summary",
            "{{label}}: {{total}} in total, up to {{max}} in one week.",
            &[("label", &label), ("total", &grouped(total)), ("max", &grouped(most))],
        )
        .into_owned();
    let drawn = values
        .iter()
        .map(|value| {
            let tall = chart::bar(value.unsigned_abs(), most.unsigned_abs(), 100);
            view! { <span style=format!("height:{tall}%")></span> }
        })
        .collect_view();
    let rows = weeks
        .iter()
        .zip(&values)
        .map(|(week, value)| {
            view! {
                <tr>
                    <th scope="row">{day_of(&week.week, Day::Short)}</th>
                    <td>{grouped(*value)}</td>
                </tr>
            }
        })
        .collect_view();
    let first = weeks.first().map(|w| day_of(&w.week, Day::Short));
    let last = weeks.last().map(|w| day_of(&w.week, Day::Short));
    let label = label.to_owned();
    view! {
        <figure class="md-weeks">
            <p class="t-label" aria-hidden="true">{label.clone()}</p>
            <figcaption class="sr-only">{summary}</figcaption>
            <div class="md-bars" aria-hidden="true">{drawn}</div>
            <p class="md-scale t-meta" aria-hidden="true">
                <span>{first}</span>
                <span>{last}</span>
            </p>
            <div class="sr-only">
                <table>
                    <caption>{label}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{t.s("table-week", "Week starting")}</th>
                            <th scope="col">{t.s("table-value", "Value")}</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </figure>
    }
    .into_any()
}

/// The weekday a week begins with (`lib/locale-week.ts`), by the page's language. Sunday is 0.
fn first_day(code: &str) -> usize {
    match code {
        "en" | "ja" | "hi" | "pt" => 0,
        "ar" => 6,
        _ => 1,
    }
}

fn hours(grid: Vec<Vec<u64>>, zone: &str) -> AnyView {
    let t = use_t("community-insights");
    let note = t
        .with("hours-note", "Posts, replies, reactions and likes, in your time zone ({{zone}}).", &[("zone", &zone)])
        .into_owned();
    let (before, after) = around(&note, zone);
    let most = grid.iter().flatten().copied().max().unwrap_or(0);
    if most == 0 {
        return view! {
            <p class="t-meta">{before} <bdi>{zone.to_owned()}</bdi> {after}</p>
            <p class="t-meta">{t.s("hours-empty", "No activity in this range yet.")}</p>
        }
        .into_any();
    }
    // Written in English here; `browser/community_mod` names them in the page's language.
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let start = first_day(Locale::current().code);
    let heads = (0..24).map(|h| view! { <th scope="col">{h}</th> }).collect_view();
    let rows = (0..7)
        .map(|n| {
            let day = (start + n) % 7;
            let cells = grid
                .get(day)
                .into_iter()
                .flatten()
                .map(|&count| view! { <td data-level=chart::level(count, most)>{count}</td> })
                .collect_view();
            view! {
                <tr>
                    <th scope="row" data-dow=day>{DAYS[day]}</th>
                    {cells}
                </tr>
            }
        })
        .collect_view();
    view! {
        <p class="t-meta">{before} <bdi>{zone.to_owned()}</bdi> {after}</p>
        <div class="md-scroll" tabindex="0">
            <table class="md-hours" dir="ltr">
                <caption class="sr-only">{t.s("hours-caption", "Activity by weekday and hour of day")}</caption>
                <thead>
                    <tr>
                        <td></td>
                        {heads}
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
    .into_any()
}
