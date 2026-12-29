//! /analytics (`app/routes/_site/analytics.tsx`, `AnalyticsDashboard.tsx`, `AudienceInsights.tsx`,
//! `EngagementHoursGrid.tsx`): how a member's work is doing. The audience's days are the reader's own, so its section is
//! asked for by the browser, which knows their time zone, and drawn here all the same.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::calc::chart::{bar, level, line};
use crate::calc::count::count_of;
use crate::calc::html::{apart, isolated};
use crate::calc::store::coins;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::viewer::Viewer;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Creator {
    summary: Summary,
    follower_count: u64,
    daily: Vec<Posted>,
    top_posts: Vec<Top>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    posts: u64,
    impressions: u64,
    likes: u64,
    comments: u64,
    reposts: u64,
    engagement_rate: f64,
}

#[derive(Deserialize)]
struct Posted {
    date: String,
    posts: u64,
}

#[derive(Deserialize)]
struct Top {
    id: String,
    content: String,
    views: u64,
    likes: u64,
    comments: u64,
    reposts: u64,
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/profile/analytics".to_owned()]
}

fn signed_in() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()))
}

fn short(n: u64) -> String {
    count_of(n).unwrap_or_else(|| "0".to_owned())
}

/// A count with its thousands marked as the page's language marks them.
fn grouped(n: impl TryInto<i64>) -> String {
    coins(Locale::current().code, n.try_into().unwrap_or(i64::MAX))
}

/// A change, with its sign either way.
fn signed(n: i64) -> String {
    if n > 0 { ["+", &grouped(n)].concat() } else { grouped(n) }
}

/// `2026-12-28` as the page's language writes a day.
fn day(key: &str, style: Day) -> String {
    Moment::read(&[key, "T00:00:00Z"].concat()).map_or_else(|| key.to_owned(), |at| at.day(style))
}

/// The same numbers as a table, behind a press that needs no script.
fn table(caption: &str, columns: [&str; 2], rows: Vec<(String, String)>) -> impl IntoView + use<> {
    let t = use_t("audience");
    view! {
        <details class="an-table">
            <summary>{t.s("chart-show-table", "Show as table")}</summary>
            <div class="an-table__scroll" tabindex="0">
                <table>
                    <caption class="sr-only">{caption.to_owned()}</caption>
                    <thead>
                        <tr>{columns.map(|c| view! { <th scope="col">{c.to_owned()}</th> })}</tr>
                    </thead>
                    <tbody>
                        {rows
                            .into_iter()
                            .map(|(at, value)| view! { <tr><th scope="row">{at}</th><td><bdi>{value}</bdi></td></tr> })
                            .collect_view()}
                    </tbody>
                </table>
            </div>
        </details>
    }
}

/// Bars over a zero rule: gains above it, losses below, hatched as well as lower.
fn bars(values: &[i64], titles: Vec<String>) -> impl IntoView + use<> {
    let most = values.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    let below = values.iter().any(|v| *v < 0);
    let (height, zero) = if below { (120, 60) } else { (120, 119) };
    let room: u32 = if below { 58 } else { 118 };
    let width = values.len() * 12;
    view! {
        <svg class="an-bars" viewBox=format!("0 0 {width} {height}") preserveAspectRatio="none" aria-hidden="true">
            {values
                .iter()
                .zip(titles)
                .enumerate()
                .map(|(n, (value, title))| {
                    let tall = bar(value.unsigned_abs(), most, room);
                    let top = if *value < 0 { zero + 1 } else { zero - tall };
                    view! {
                        <rect class=(*value < 0).then_some("an-bars--lost") x=n * 12 + 2 y=top width="8" height=tall rx="2">
                            <title>{title}</title>
                        </rect>
                    }
                })
                .collect_view()}
            <line x1="0" x2=width y1=zero y2=zero></line>
        </svg>
    }
}

/// The figures on the slate, each with what it counts.
fn board(said: &Creator) -> impl IntoView + use<> {
    let t = use_t("feed");
    let s = &said.summary;
    let figure = |glyph: Icon, label: &'static str, value: String| {
        view! {
            <div class="an-figure">
                <dt>{icon(glyph, "")} {label}</dt>
                <dd><bdi>{value}</bdi></dd>
            </div>
        }
    };
    let rate = format!("{:.1}%", s.engagement_rate * 100.0);
    view! {
        <section class="cr-slate an-board" aria-labelledby="an-totals">
            {super::create::clap()}
            <div class="cr-face">
                <h2 id="an-totals" class="cr-ask">{use_t("audience").s("totals-heading", "All your posts, all time")}</h2>
                <dl>
                    {figure(Icon::Eye, t.s("impressions", "Impressions"), short(s.impressions))}
                    {figure(Icon::Heart, t.s("likes", "Likes"), short(s.likes))}
                    {figure(Icon::MessageCircle, t.s("comments", "Comments"), short(s.comments))}
                    {figure(Icon::Repeat2, t.s("reposts", "Reposts"), short(s.reposts))}
                    {figure(Icon::FileText, t.s("posts", "Posts"), short(s.posts))}
                    {figure(Icon::Users, t.s("followers-label", "Followers"), short(said.follower_count))}
                </dl>
                <p class="an-rate">
                    <strong><bdi>{rate}</bdi></strong>
                    <span>{t.s("engagement-rate", "Engagement rate")}</span>
                    <small>{t.s("engagement-rate-desc", "Interactions ÷ impressions across all your posts")}</small>
                </p>
            </div>
        </section>
    }
}

fn daily(days: &[Posted]) -> impl IntoView + use<> {
    let t = use_t("feed");
    let a = use_t("audience");
    let total: u64 = days.iter().map(|d| d.posts).sum();
    let best = days.iter().max_by_key(|d| d.posts).filter(|d| d.posts > 0);
    let summary = match best {
        Some(best) => a.with(
            "posted-summary",
            "Posts in all: {{total}}. The most in one day: {{most}}, on {{day}}.",
            &[
                ("total", &apart(grouped(total))),
                ("most", &apart(grouped(best.posts))),
                ("day", &apart(day(&best.date, Day::Medium))),
            ],
        ),
        None => a.s("posted-none", "No posts in the last 30 days.").into(),
    };
    let values: Vec<i64> = days.iter().map(|d| d.posts as i64).collect();
    let titles = days.iter().map(|d| [&day(&d.date, Day::Short), ": ", &grouped(d.posts)].concat()).collect();
    let rows = days.iter().rev().map(|d| (day(&d.date, Day::Medium), grouped(d.posts))).collect();
    let chart = t.s("posts-per-day-chart", "Posts per day, last 30 days");
    view! {
        <section class="an-card" aria-labelledby="an-daily">
            <h2 id="an-daily">{t.s("posts-last-30-days", "Posts in the last 30 days")}</h2>
            <p class="an-said" dir="auto" inner_html=isolated(&summary)></p>
            {bars(&values, titles)}
            {table(chart, [a.s("chart-table-day", "Day"), t.s("posts", "Posts")], rows)}
        </section>
    }
}

fn top(posts: Vec<Top>) -> impl IntoView + use<> {
    let t = use_t("feed");
    let counted = |glyph: Icon, label: &'static str, n: u64| {
        view! { <span>{icon(glyph, "")} <span class="sr-only">{label} " "</span><bdi>{short(n)}</bdi></span> }
    };
    view! {
        <section class="an-card" aria-labelledby="an-top">
            <h2 id="an-top">{t.s("top-posts", "Top posts by impressions")}</h2>
            <ol class="an-top">
                {posts
                    .into_iter()
                    .map(|p| {
                        let words = if p.content.trim().is_empty() {
                            t.s("no-text-post", "(media post)").to_owned()
                        } else {
                            p.content
                        };
                        view! {
                            <li>
                                <a href=localized(&["/u/_/post/", &p.id].concat())>
                                    <span class="an-top__words" dir="auto">{words}</span>
                                    <span class="an-top__counts">
                                        {counted(Icon::Eye, t.s("impressions", "Impressions"), p.views)}
                                        {counted(Icon::Heart, t.s("likes", "Likes"), p.likes)}
                                        {counted(Icon::MessageCircle, t.s("comments", "Comments"), p.comments)}
                                        {counted(Icon::Repeat2, t.s("reposts", "Reposts"), p.reposts)}
                                    </span>
                                </a>
                            </li>
                        }
                    })
                    .collect_view()}
            </ol>
        </section>
    }
}

/// A member with nothing yet: blank frames where the takes will be, and the one press that fills them.
fn no_posts() -> impl IntoView + use<> {
    let t = use_t("feed");
    view! {
        <section class="an-card an-blank">
            <ol aria-hidden="true"><li></li><li></li><li></li></ol>
            <p>{t.s("no-posts-yet", "No posts yet. Be the first!")}</p>
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=localized("/")>
                {use_t("audience").s("write-post", "Write a post")}
            </a>
        </section>
    }
}

fn signed_out() -> impl IntoView + use<> {
    let t = use_t("feed");
    view! {
        <section class="cr-slate an-board">
            {super::create::clap()}
            <div class="cr-face an-out">
                <h2 class="cr-ask">{t.s("sign-in-to-view-analytics", "Sign in to view your analytics")}</h2>
                <a
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    href="/login?callbackURL=%2Fanalytics"
                >
                    {use_t("c-predictions").s("sign-in", "Sign in")}
                </a>
            </div>
        </section>
    }
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let member = signed_in();
    let said: Option<Creator> = if member && !early() { Some(answers.found(0)?) } else { None };
    let t = use_t("feed");
    let body = if !member {
        signed_out().into_any()
    } else {
        match said {
            None => view! { <Waiting count=3 class="an-body" height="16rem"/> }.into_any(),
            Some(mut said) => {
                let top_posts = std::mem::take(&mut said.top_posts);
                let posted = said.summary.posts > 0;
                view! {
                    <div class="an-body">
                        {board(&said)}
                        {if posted {
                            view! { {daily(&said.daily)} {top(top_posts)} }.into_any()
                        } else {
                            no_posts().into_any()
                        }}
                        <section class="an-audience" data-audience="">
                            <div class="an-pending" data-slot="skeleton"></div>
                        </section>
                    </div>
                }
                .into_any()
            }
        }
    };
    drawn(view! {
        <div data-slot="site-main-column" class="cr-page an-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cr-head">
                <h1 class="cr-title">{t.s("creator-analytics", "Creator analytics")}</h1>
            </header>
            <div class="cr-body">{body}</div>
        </div>
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Audience {
    range: u32,
    log_start: Option<String>,
    follower_count: i64,
    days: Vec<Followed>,
    totals: Totals,
    weeks: Vec<Week>,
    new_followers: Vec<Follower>,
    engagement: Vec<Vec<u64>>,
    mutuals: Mutuals,
}

#[derive(Deserialize)]
struct Followed {
    date: String,
    followers: i64,
}

#[derive(Deserialize)]
struct Totals {
    gained: i64,
    lost: i64,
    net: i64,
}

#[derive(Deserialize)]
struct Week {
    start: String,
    net: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Follower {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    followed_at: String,
    follows_back: bool,
}

#[derive(Deserialize)]
struct Mutuals {
    followers: u64,
    mutual: u64,
}

pub(super) fn audience_asks(address: &Address) -> Vec<String> {
    let range = address.query("range").filter(|r| matches!(*r, "90" | "365")).unwrap_or("30");
    let mut ask = ["/api/analytics/audience?range=", range].concat();
    if let Some(zone) = address.query("tz") {
        ask += &["&tz=", &crate::address::segment(zone)].concat();
    }
    vec![ask]
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// A weekday's name, which the browser writes over in the page's language.
fn weekday(dow: usize, short: bool) -> impl IntoView + use<> {
    let name = DAYS[dow % 7];
    let text = if short { &name[..3] } else { name };
    view! { <span data-dow=dow % 7 data-short=short.then_some("")>{text}</span> }
}

/// Day of the week by hour: stepped squares, the three busiest slots in words, and every number in a table.
fn hours(grid: &[Vec<u64>], first: usize) -> AnyView {
    let t = use_t("audience");
    let at = |dow: usize, hour: usize| grid.get(dow).and_then(|row| row.get(hour)).copied().unwrap_or(0);
    let most = grid.iter().flatten().copied().max().unwrap_or(0);
    if most == 0 {
        return view! { <p class="an-said">{t.s("grid-empty", "No engagement on your posts in the last 90 days.")}</p> }
            .into_any();
    }
    let order: Vec<usize> = (0..7).map(|n| (first + n) % 7).collect();
    // `busiestSlots`: most first, then the earlier day and hour.
    let mut slots: Vec<(u64, usize, usize)> =
        (0..7).flat_map(|d| (0..24).map(move |h| (d, h))).map(|(d, h)| (at(d, h), d, h)).filter(|s| s.0 > 0).collect();
    slots.sort_by_key(|&(n, d, h)| (std::cmp::Reverse(n), d, h));
    slots.truncate(3);
    let clock = |hour: usize| [if hour < 10 { "0" } else { "" }, &hour.to_string(), ":00"].concat();
    view! {
        <div class="an-hours" aria-hidden="true">
            {order
                .iter()
                .map(|&dow| {
                    view! {
                        <span class="an-hours__day">{weekday(dow, true)}</span>
                        {(0..24)
                            .map(|h| view! { <i data-level=level(at(dow, h), most)></i> })
                            .collect_view()}
                    }
                })
                .collect_view()}
            <span></span>
            {[0, 6, 12, 18].map(|h| view! { <span class="an-hours__hour"><bdi>{clock(h)}</bdi></span> })}
        </div>
        <ol class="an-slots">
            {slots
                .into_iter()
                .map(|(count, dow, hour)| {
                    let n = grouped(count);
                    let said = t
                        .count("slot-count", "{{n}} interaction", "{{n}} interactions", count as usize)
                        .replace("{{n}}", &apart(&n));
                    view! {
                        <li>
                            <span>{weekday(dow, false)} " " <bdi>{clock(hour)}</bdi></span>
                            <span inner_html=isolated(&said)></span>
                        </li>
                    }
                })
                .collect_view()}
        </ol>
        <table class="sr-only">
            <caption>{t.s("grid-label", "Interactions on your posts by day and hour")}</caption>
            <thead>
                <tr>
                    <th scope="col">{t.s("grid-day", "Day")}</th>
                    {(0..24).map(|h| view! { <th scope="col">{clock(h)}</th> }).collect_view()}
                </tr>
            </thead>
            <tbody>
                {order
                    .iter()
                    .map(|&dow| {
                        view! {
                            <tr>
                                <th scope="row">{weekday(dow, false)}</th>
                                {(0..24).map(|h| view! { <td>{grouped(at(dow, h))}</td> }).collect_view()}
                            </tr>
                        }
                    })
                    .collect_view()}
            </tbody>
        </table>
    }
    .into_any()
}

fn followers(days: &[Followed]) -> impl IntoView + use<> {
    let t = use_t("audience");
    let label = t.s("followers", "Followers");
    let values: Vec<i64> = days.iter().map(|d| d.followers).collect();
    let (low, high) = (values.iter().min().copied().unwrap_or(0), values.iter().max().copied().unwrap_or(0));
    let ends = (values.first().copied().unwrap_or(0), values.last().copied().unwrap_or(0));
    let summary = t.with(
        "chart-series-summary",
        "{{label}}: from {{first}} to {{last}}, lowest {{min}}, highest {{max}}.",
        &[
            ("label", &label),
            ("first", &apart(grouped(ends.0))),
            ("last", &apart(grouped(ends.1))),
            ("min", &apart(grouped(low))),
            ("max", &apart(grouped(high))),
        ],
    );
    let points = line(&values, 600, 140);
    let date = |d: Option<&Followed>| d.map(|d| day(&d.date, Day::Short)).unwrap_or_default();
    let rows = days.iter().rev().map(|d| (day(&d.date, Day::Medium), grouped(d.followers))).collect();
    let title = t.s("chart-followers", "Followers per day");
    view! {
        <h3>{title}</h3>
        <p class="an-said" dir="auto" inner_html=isolated(&summary)></p>
        <div class="an-line" aria-hidden="true">
            <svg viewBox="-4 -6 608 152" preserveAspectRatio="none">
                <polyline class="an-line__under" points=["0,140 ", &points, " 600,140"].concat()></polyline>
                <polyline points=points.clone()></polyline>
            </svg>
            <p><bdi>{date(days.first())}</bdi><bdi>{date(days.last())}</bdi></p>
        </div>
        {table(title, [t.s("chart-table-day", "Day"), label], rows)}
    }
}

/// The audience section alone, for the browser to put on the page.
pub(super) fn audience(address: &Address, answers: &Answers) -> Option<Drawn> {
    let said: Audience = answers.found(0)?;
    let first = address.query("week").and_then(|w| w.parse::<usize>().ok()).unwrap_or(1) % 7;
    let t = use_t("audience");
    let title = view! { <h2 id="an-audience">{t.s("title", "Audience")}</h2> };
    let quiet = said.follower_count == 0
        && said.log_start.is_none()
        && said.new_followers.is_empty()
        && said.engagement.iter().flatten().all(|n| *n == 0);
    if quiet {
        return drawn(view! {
            <div class="an-card an-blank">
                {title}
                <ol aria-hidden="true"><li></li><li></li><li></li></ol>
                <p class="t-heading">{t.s("empty-title", "No audience yet")}</p>
                <p>{t.s("empty-desc", "When people follow you or engage with your posts, their numbers appear here.")}</p>
            </div>
        });
    }
    let ranges = [
        (30, t.s("range-30", "Last 30 days")),
        (90, t.s("range-90", "Last 90 days")),
        (365, t.s("range-365", "Last 365 days")),
    ];
    let totals = [
        (t.s("followers", "Followers"), grouped(said.follower_count)),
        (t.s("gained", "Gained"), signed(said.totals.gained)),
        (t.s("lost", "Lost"), grouped(said.totals.lost)),
        (t.s("net", "Net"), signed(said.totals.net)),
    ];
    let note = match (&said.log_start, said.days.first()) {
        (None, _) => Some(
            t.s("log-not-started", "Losses are counted from your next follower change. Earlier days show gains only.")
                .to_owned(),
        ),
        (Some(start), Some(first)) if *start > first.date => Some(
            t.with(
                "log-started",
                "Losses are counted from {{date}}. Earlier days show gains only.",
                &[("date", &apart(day(start, Day::Medium)))],
            )
            .into_owned(),
        ),
        _ => None,
    };
    let weekly: Vec<i64> = said.weeks.iter().map(|w| w.net).collect();
    let net: i64 = weekly.iter().sum();
    let weekly_said = t
        .count(
            "weekly-summary",
            "Net change per week over {{weeks}} week, {{total}} in all.",
            "Net change per week over {{weeks}} weeks, {{total}} in all.",
            weekly.len(),
        )
        .replace("{{weeks}}", &apart(grouped(weekly.len())))
        .replace("{{total}}", &apart(signed(net)));
    let titles = said.weeks.iter().map(|w| [&day(&w.start, Day::Short), ": ", &signed(w.net)].concat()).collect();
    let rows = said.weeks.iter().rev().map(|w| (day(&w.start, Day::Medium), signed(w.net))).collect();
    let share = (said.mutuals.mutual * 100 + said.mutuals.followers / 2).checked_div(said.mutuals.followers);
    let mutuals = match share {
        None => t.s("mutuals-empty", "You have no followers yet.").to_owned(),
        Some(share) => t
            .with(
                "mutuals-share",
                "You follow back {{share}} of your followers ({{mutual}} of {{followers}}).",
                &[
                    ("share", &apart([&share.to_string(), "%"].concat())),
                    ("mutual", &apart(grouped(said.mutuals.mutual))),
                    ("followers", &apart(grouped(said.mutuals.followers))),
                ],
            )
            .into_owned(),
    };
    let follower = |f: Follower| {
        let name = f
            .name
            .filter(|n| !n.is_empty())
            .or_else(|| f.handle.clone())
            .unwrap_or_else(|| t.s("unknown-member", "Member").to_owned());
        let at = f.handle.filter(|h| !h.is_empty()).unwrap_or(f.id);
        let back = if f.follows_back {
            t.s("follows-back", "You follow them")
        } else {
            t.s("not-following-back", "You do not follow them")
        };
        view! {
            <li>
                <span inner_html=crate::avatar::html(f.image.as_deref(), "", 40, "an-face")></span>
                <span>
                    <a href=localized(&["/u/", &crate::address::segment(&at)].concat()) dir="auto">{name}</a>
                    <small><bdi>{day(f.followed_at.get(..10).unwrap_or_default(), Day::Medium)}</bdi></small>
                </span>
                <small>{back}</small>
            </li>
        }
    };
    drawn(view! {
        <div class="an-crowd">
            <div class="an-card an-card--wide">
                {title}
                <fieldset class="an-ranges">
                    <legend class="sr-only">{t.s("range-label", "Time range")}</legend>
                    {ranges
                        .map(|(days, label)| {
                            view! {
                                <label>
                                    <input type="radio" name="range" value=days checked={days == said.range}/>
                                    <span>{label}</span>
                                </label>
                            }
                        })}
                </fieldset>
                <dl class="an-totals">
                    {totals.map(|(label, value)| view! { <div><dt>{label}</dt><dd><bdi>{value}</bdi></dd></div> })}
                </dl>
                {followers(&said.days)}
                {note.map(|note| view! { <p class="an-note" dir="auto" inner_html=isolated(&note)></p> })}
                <h3>{t.s("weekly-title", "Net change per week")}</h3>
                <p class="an-said" dir="auto" inner_html=isolated(&weekly_said)></p>
                {bars(&weekly, titles)}
                {table(
                    t.s("weekly-label", "Net follower change per week"),
                    [t.s("weekly-week", "Week starting"), t.s("weekly-net", "Net")],
                    rows,
                )}
            </div>
            <div class="an-card">
                <h3>{t.s("new-title", "New followers")}</h3>
                {if said.new_followers.is_empty() {
                    view! { <p class="an-said">{t.s("new-empty", "No new followers in this range.")}</p> }.into_any()
                } else {
                    view! {
                        <ul class="an-followers">{said.new_followers.into_iter().map(follower).collect_view()}</ul>
                    }
                    .into_any()
                }}
                <h3>{t.s("mutuals-title", "Mutuals")}</h3>
                <p class="an-said" dir="auto" inner_html=isolated(&mutuals)></p>
            </div>
            <div class="an-card an-card--wide">
                <h3>{t.s("hours-title", "When your audience engages")}</h3>
                <p class="an-note">
                    {t.s("hours-note", "Likes, comments and reposts on your posts over the last 90 days, in your time zone.")}
                </p>
                {hours(&said.engagement, first)}
            </div>
        </div>
    })
}
