//! /create/builds/$slug/insights (`BuildInsights.tsx`): the strip board. Each day is a strip as tall as what happened,
//! a release flags its day, and every figure is also written in a table. All of it is the server's: the range is a link.

use leptos::prelude::*;
use serde::Deserialize;

use super::office::{button, door, frame, signed_in};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::store::coins;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::Variant;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Insights {
    title: String,
    range: i64,
    has_views: bool,
    totals: Totals,
    days: Vec<Counts>,
    releases: Vec<Release>,
    biggest_days: Vec<Counts>,
}

#[derive(Deserialize)]
struct Totals {
    views: Compared,
    likes: Compared,
    comments: Compared,
    unlocks: Compared,
    coins: Compared,
}

#[derive(Deserialize, Clone, Copy)]
struct Compared {
    value: i64,
    change: i64,
}

#[derive(Deserialize)]
struct Counts {
    #[serde(default)]
    day: String,
    views: i64,
    likes: i64,
    comments: i64,
    unlocks: i64,
    coins: i64,
}

#[derive(Deserialize)]
struct Release {
    day: String,
    version: String,
}

const RANGES: [i64; 3] = [7, 30, 90];

fn range(address: &Address) -> i64 {
    address.query("range").and_then(|r| r.parse().ok()).filter(|r| RANGES.contains(r)).unwrap_or(30)
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    let id = segment(address.param("slug"));
    vec![["/api/user-builds/", &id, "/insights?range=", &range(address).to_string()].concat()]
}

fn grouped(n: i64) -> String {
    coins(Locale::current().code, n)
}

fn day(key: &str, style: Day) -> String {
    Moment::read(&[key, "T12:00:00Z"].concat()).map_or_else(|| key.to_owned(), |at| at.day(style))
}

fn released(versions: &str) -> String {
    use_t("build-insights").with("released", "{{versions}} released", &[("versions", &versions)]).into_owned()
}

fn figure(label: &'static str, of: Compared, days: i64) -> impl IntoView + use<> {
    let t = use_t("build-insights");
    let change = if of.change > 0 { ["+", &grouped(of.change)].concat() } else { grouped(of.change) };
    let versus = t
        .count(
            "vs-previous",
            "{{change}} vs previous {{days}} day",
            "{{change}} vs previous {{days}} days",
            days as usize,
        )
        .replace("{{change}}", &crate::calc::html::apart(change))
        .replace("{{days}}", &days.to_string());
    view! {
        <div>
            <dt>{label}</dt>
            <dd class="bi-figure"><bdi>{grouped(of.value)}</bdi></dd>
            <dd class="bi-versus" dir="auto" inner_html=crate::calc::html::isolated(&versus)></dd>
        </div>
    }
}

/// One count, day by day, as strips. The words around it say what it shows; the table below has each number.
fn board(data: &Insights, label: &'static str, of: fn(&Counts) -> i64) -> impl IntoView + use<> {
    let most = data.days.iter().map(of).max().unwrap_or(0);
    let total: i64 = data.days.iter().map(of).sum();
    let first = data.days.first().map(|d| day(&d.day, Day::Short)).unwrap_or_default();
    let last = data.days.last().map(|d| day(&d.day, Day::Short)).unwrap_or_default();
    let strips = data
        .days
        .iter()
        .map(|d| {
            let n = of(d);
            let tall = (n * 1000 / most.max(1)).to_string();
            let flags: Vec<&str> =
                data.releases.iter().filter(|r| r.day == d.day).map(|r| r.version.as_str()).collect();
            let mut tip = [day(&d.day, Day::Short), ": ".to_owned(), grouped(n)].concat();
            if !flags.is_empty() {
                tip = [tip, " · ".to_owned(), released(&flags.join(", "))].concat();
            }
            view! {
                <li title=tip data-flag=(!flags.is_empty()).then_some("")>
                    <i style=["--h:", &tall].concat() data-none=(n == 0).then_some("")></i>
                </li>
            }
        })
        .collect_view();
    view! {
        <figure class="bi-board">
            <figcaption>
                <h3>{label}</h3>
                <span>{grouped(total)}</span>
            </figcaption>
            <span class="bi-board__most" aria-hidden="true"><bdi>{grouped(most)}</bdi></span>
            <ol aria-hidden="true">{strips}</ol>
            <span class="bi-board__ends" aria-hidden="true"><bdi>{first}</bdi> <bdi>{last}</bdi></span>
        </figure>
    }
}

fn table(data: &Insights) -> impl IntoView + use<> {
    let t = use_t("build-insights");
    let mut heads = vec![];
    if data.has_views {
        heads.push(t.s("total-views", "First views"));
    }
    heads.extend([
        t.s("total-likes", "Likes"),
        t.s("total-comments", "Comments"),
        t.s("total-unlocks", "Unlocks"),
        t.s("total-coins", "Coins from unlocks"),
    ]);
    let rows = data
        .days
        .iter()
        .map(|d| {
            let mut counts = vec![];
            if data.has_views {
                counts.push(d.views);
            }
            counts.extend([d.likes, d.comments, d.unlocks, d.coins]);
            let versions: Vec<&str> =
                data.releases.iter().filter(|r| r.day == d.day).map(|r| r.version.as_str()).collect();
            view! {
                <tr>
                    <th scope="row"><bdi>{day(&d.day, Day::Medium)}</bdi></th>
                    {counts.into_iter().map(|n| view! { <td><bdi>{grouped(n)}</bdi></td> }).collect_view()}
                    <td><bdi>{versions.join(", ")}</bdi></td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <details class="bi-table">
            <summary>{t.s("table-show", "Show as table")}</summary>
            <div tabindex="0" role="region" aria-label=t.s("table-caption", "Daily counts for this build")>
                <table>
                    <caption class="sr-only">{t.s("table-caption", "Daily counts for this build")}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{t.s("chart-table-day", "Day")}</th>
                            {heads.into_iter().map(|h| view! { <th scope="col">{h}</th> }).collect_view()}
                            <th scope="col">{t.s("table-release", "Release")}</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </details>
    }
}

fn floor(data: Insights, address: &Address) -> AnyView {
    let t = use_t("build-insights");
    let days = data.range;
    let totals = &data.totals;
    let mut figures = vec![];
    if data.has_views {
        figures.push((t.s("total-views", "First views"), totals.views));
    }
    figures.extend([
        (t.s("total-likes", "Likes"), totals.likes),
        (t.s("total-comments", "Comments"), totals.comments),
        (t.s("total-unlocks", "Unlocks"), totals.unlocks),
        (t.s("total-coins", "Coins from unlocks"), totals.coins),
    ]);
    let note = if data.has_views {
        t.s("views-note", "First views count each signed-in viewer or device once, ever; a returning viewer is not counted again. Days are UTC.")
    } else {
        t.s(
            "curated-note",
            "A curated build does not record views, so only likes, comments and unlocks are shown. Days are UTC.",
        )
    };
    let empty = data.days.iter().all(|d| d.views + d.likes + d.comments + d.unlocks == 0);
    let nothing = empty.then(|| {
        t.count(
            "empty",
            "Nothing happened on this build in the last {{days}} day.",
            "Nothing happened on this build in the last {{days}} days.",
            days as usize,
        )
        .replace("{{days}}", &days.to_string())
    });
    let tabs = RANGES
        .map(|n| {
            let words = t
                .count("range-option", "Last {{days}} day", "Last {{days}} days", n as usize)
                .replace("{{days}}", &n.to_string());
            let href = [localized(&address.path), ["?range=", &n.to_string()].concat()].concat();
            view! { <a href=href aria-current=(n == days).then_some("page")>{words}</a> }
        })
        .collect_view();
    let biggest = data
        .biggest_days
        .iter()
        .map(|d| {
            let line = if data.has_views {
                t.with(
                    "biggest-line",
                    "{{views}} first views, {{likes}} likes, {{comments}} comments, {{unlocks}} unlocks",
                    &[
                        ("views", &grouped(d.views)),
                        ("likes", &grouped(d.likes)),
                        ("comments", &grouped(d.comments)),
                        ("unlocks", &grouped(d.unlocks)),
                    ],
                )
            } else {
                t.with(
                    "biggest-line-curated",
                    "{{likes}} likes, {{comments}} comments, {{unlocks}} unlocks",
                    &[
                        ("likes", &grouped(d.likes)),
                        ("comments", &grouped(d.comments)),
                        ("unlocks", &grouped(d.unlocks)),
                    ],
                )
            };
            view! {
                <li>
                    <strong><bdi>{self::day(&d.day, Day::Medium)}</bdi></strong>
                    <span dir="auto">{line.into_owned()}</span>
                </li>
            }
        })
        .collect_view();
    view! {
        <p class="bi-name" dir="auto">{data.title.clone()}</p>
        <nav class="bi-ranges" aria-label=t.s("range-label", "Time range")>{tabs}</nav>
        <dl class="bi-totals">
            {figures.into_iter().map(|(label, of)| figure(label, of, days)).collect_view()}
        </dl>
        <p class="of-note" dir="auto">{note}</p>
        {nothing.map(|words| view! { <p class="bi-nothing" dir="auto">{words}</p> })}
        <section class="bi-chart" aria-labelledby="bi-days">
            <h2 id="bi-days">{t.s("chart-title", "Day by day")}</h2>
            {data.has_views.then(|| board(&data, t.s("chart-views", "First views per day"), |d| d.views))}
            {board(&data, t.s("chart-likes", "Likes per day"), |d| d.likes)}
            {table(&data)}
        </section>
        <div class="bi-pair">
            <section aria-labelledby="bi-big">
                <h2 id="bi-big">{t.s("biggest-title", "Biggest days")}</h2>
                {if data.biggest_days.is_empty() {
                    view! { <p class="of-note">{t.s("biggest-empty", "No busy days in this range yet.")}</p> }.into_any()
                } else {
                    view! { <ol class="bi-days">{biggest}</ol> }.into_any()
                }}
            </section>
            {(!data.releases.is_empty())
                .then(|| {
                    view! {
                        <section aria-labelledby="bi-releases">
                            <h2 id="bi-releases">{t.s("releases-title", "Releases")}</h2>
                            <ul class="bi-days">
                                {data
                                    .releases
                                    .iter()
                                    .map(|r| {
                                        view! {
                                            <li>
                                                <strong><bdi>{self::day(&r.day, Day::Medium)}</bdi></strong>
                                                <span dir="auto">{released(&r.version)}</span>
                                            </li>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        </section>
                    }
                })}
        </div>
    }
    .into_any()
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("build-insights");
    let title = t.s("title", "Build insights");
    let slug = segment(address.param("slug"));
    let path = ["/create/builds/", &slug, "/insights"].concat();
    let mut status = 200;
    let body = if !signed_in() {
        door(
            &path,
            t.s("sign-in-title", "Sign in to see your build insights"),
            Some(t.s("sign-in-body", "Insights are shown to the build’s owner.")),
            t.s("sign-in", "Sign in"),
        )
    } else if early() {
        view! { <Waiting count=4 class="bi-totals" height="7rem"/> }.into_any()
    } else {
        match answers.said(0)? {
            Said::Found(data) => floor(data, address),
            Said::Missing => {
                status = 404;
                view! {
                    <section class="of-door">
                        <h2>{t.s("not-found-title", "Build not found")}</h2>
                        <p>{t.s("not-found-body", "There is no build here that you can see insights for.")}</p>
                        {button(
                            localized("/create/builds/manage"),
                            Variant::Default,
                            t.s("back-to-builds", "My builds"),
                        )}
                    </section>
                }
                .into_any()
            }
        }
    };
    let head = Head {
        title: "Build insights | RMH Studios".to_owned(),
        description: "Views, likes, comments and unlocks of your build, day by day.".to_owned(),
        path,
        noindex: true,
        ..Head::default()
    };
    let back = ("/create/builds/manage", t.s("back-to-builds", "My builds"));
    Some(drawn(frame("bi-page", title, Some(back), None, body))?.with_head(head).with_status(status))
}
