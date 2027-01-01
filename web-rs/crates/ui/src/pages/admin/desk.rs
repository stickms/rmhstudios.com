//! The admin desk: the one frame and the few parts every admin page is made of.
//!
//! **A page** is an entry of `PAGES` written `Page { path, route, title, asks, draw, ..ADMIN }`. `ADMIN` sets
//! `admin: true`, which is the lock: `Page::body` draws such a page for an admin and for nobody else, whatever its
//! `draw` says, and hands every other request to React, which sends them away as before. Never set it false on an
//! admin address, and never read admin data in a page without it. Ask through `member_asks` (the reader's session),
//! with [`asks`] so that the queue counts are always first, and keep `early` false.
//!
//! **Draw** with [`page`]: it gives the head (never indexed), the index of every admin page with the queue counts, the
//! title, the line under it, actions and the body. All state is in the address: tabs ([`tabs`]) and filters (a
//! [`filters`] form, which is a `GET`) are links the server answers, so Back, sharing and reload work by themselves.
//!
//! **The parts.** [`table`] (with [`Col`], sortable, scrolls in its own box) and [`cell`]; [`stats`] for large
//! numbers; [`bars`] for a chart; [`empty`], [`trouble`] for an answer that did not come; [`who`], [`when`],
//! [`badge`], [`num`], [`section`].
//!
//! **Doing things** needs no code: the script (`browser/admin.rs`) reads what the markup says.
//! - [`Act`] is a button that sends one request. `ask`/`about` put a question first, `word` makes the reader type it
//!   (for what cannot be undone), `danger` colours it. Afterwards the page is drawn again in place (`then`).
//! - A form `class="dk-form" data-send="POST" data-to="/api/…"` sends its named fields as JSON: `a.b` nests,
//!   `type=number` is a number, a checkbox a boolean, `data-as="lines"`, `"csv"` or `"json"` reshape a text, and an
//!   empty optional field is left out (`data-null` sends `null` instead). The same `data-ask` attributes apply.
//! - A queue: wrap it in `data-bulk`, give each row [`pick`] and the top [`bulk_bar`] with [`Act`]s marked
//!   `each(..)`: the request goes once per picked row with `{id}` filled, or once with `ids(field)`.
//! - `data-sift` on a search field hides the `data-find` rows of the nearest `data-sift-in`.
//!
//! References (SR1; ideas only, SR2): Linear's lists (dense rows, one line each, the act at the row's end), Stripe's
//! dashboard (large figures over small labels, filters as chips above a table), Height's command index (all places
//! one keystroke away).

// The desk is made whole before every page that will use its parts is here.
#![allow(dead_code)]

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;

pub(crate) const SHEET: &str = include_str!("../../../sheets/admin.css");

/// What is asked first on every admin page.
pub(crate) const COUNTS: &str = "/api/admin/review-counts";

/// [`COUNTS`], then what the page itself shows: its answers start at index 1.
pub(crate) fn asks(of: impl IntoIterator<Item = String>) -> Vec<String> {
    std::iter::once(COUNTS.to_owned()).chain(of).collect()
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default, rename_all = "camelCase")]
struct Counts {
    reports: u64,
    appeals: u64,
    emoji_packs: u64,
    market: u64,
}

// ── The index ──

struct Place {
    path: &'static str,
    ns: &'static str,
    key: &'static str,
    english: &'static str,
}

const fn place(path: &'static str, ns: &'static str, key: &'static str, english: &'static str) -> Place {
    Place { path, ns, key, english }
}

/// Every admin page, by what it is for. A new page gets its line here, or nobody finds it.
const INDEX: &[(&str, &str, &[Place])] = &[
    (
        "desk-group-queues",
        "Queues",
        &[
            place("/admin/reports", "admin", "moderation-queue-title", "Moderation Queue"),
            place("/admin/appeals", "admin", "appeals-title", "Strike Appeals"),
            place("/admin/emoji-packs", "admin", "emoji-packs-review-title", "Emoji Pack Review"),
            place("/admin/market", "admin", "market-review-title", "Marketplace Review"),
            place("/admin/security-reports", "admin", "security-reports-title", "Security Reports"),
            place("/admin/feedback", "feedback-inbox", "card-title", "Feedback"),
            place("/admin/rideshare", "admin", "rideshare-title", "Rideshare Applications"),
            place("/admin/redemptions", "admin", "redemptions-title", "Redemption Queue"),
            place("/admin/speedruns", "speedrun-queue", "card-title", "Speedrun review"),
            place("/admin/daily-puzzles", "puzzle-reports", "card-title", "Daily puzzles"),
        ],
    ),
    (
        "desk-group-people",
        "People",
        &[
            place("/admin/users", "admin", "users-title", "Users"),
            place("/admin/lookup", "admin-lookup", "card-title", "Lookup"),
            place("/admin/communities", "admin-communities", "card-title", "Communities"),
            place("/admin/sweeps", "admin-spam-sweep", "card-title", "Spam sweeps"),
            place("/admin/deletions", "admin-deletions", "card-title", "Account deletions"),
            place("/admin/safety", "f-safety", "admin-title", "Safety Tools"),
        ],
    ),
    (
        "desk-group-publishing",
        "Publishing",
        &[
            place("/admin/blog", "admin", "blog-title", "Manage Blog Posts"),
            place("/admin/email", "admin", "email-title", "Email"),
            place("/admin/qotd", "f-posts-plus", "admin-link-title", "Question of the day"),
            place("/admin/release-notes", "f-devplatform", "admin-cardTitle", "Release notes"),
            place("/admin/patch-notes", "admin", "desk-patch-notes", "Patch notes"),
            place("/admin/reading", "f-reading", "admin-reading", "Reading tools"),
            place("/admin/library", "admin", "library-admin-title", "Library"),
            place("/admin/albums", "admin", "albums-title", "Library Albums"),
            place("/admin/user-builds", "admin", "user-builds-title", "All User Builds"),
            place("/admin/canvas", "f-canvas", "admin-link-title", "Canvas and context notes"),
            place("/admin/delight", "f-delight", "admin-link-title", "Delight tools"),
        ],
    ),
    (
        "desk-group-games",
        "Games and money",
        &[
            place("/admin/economy", "admin", "economy-title", "Coin Economy"),
            place("/admin/predictions", "admin", "predictions-title", "Prediction Markets"),
            place("/admin/industrial-messiah", "f-ops", "gr-title", "Industrial Messiah"),
            place("/admin/slice-it", "r-slice-it", "admin-rank-card-title", "Slice It Ranked Pool"),
            place("/admin/slice-it-content", "r-slice-it", "admin-content-card-title", "Slice It Content & Storage"),
            place("/admin/studio-challenges", "f-creative", "admin-link-title", "Studio sample flip"),
            place("/admin/medschools", "medschools", "admin-link-title", "Med Schools"),
            place("/admin/bots", "admin", "bots-title", "AI Bots"),
        ],
    ),
    (
        "desk-group-systems",
        "Systems",
        &[
            place("/admin/alarms", "f-oncall", "link-title", "On-call Alarms"),
            place("/admin/performance", "f-perf", "link-title", "Performance"),
            place("/admin/jobs", "admin-jobs", "card-title", "Background jobs"),
            place("/admin/outbox", "admin-outbox", "card-title", "Outbox"),
            place("/admin/webhooks", "admin-webhooks", "card-title", "Webhooks"),
            place("/admin/api-keys", "admin-api-oversight", "card-title", "API keys"),
            place("/admin/flags", "admin", "flags-card-title", "Feature flags"),
            place("/admin/media-sweep", "media-sweep", "card-title", "Media sweep"),
            place("/admin/deepseek", "f-deepseek", "link-title", "DeepSeek Balance"),
        ],
    ),
    (
        "desk-group-numbers",
        "Numbers and records",
        &[
            place("/admin/analytics", "admin", "analytics-title", "Analytics"),
            place("/admin/insights", "f-ops", "link-title", "Insights"),
            place("/admin/census", "admin", "census-title", "Census"),
            place("/admin/audit", "admin", "audit-log-title", "Audit Log"),
        ],
    ),
];

/// The place's name in the reader's language.
pub(crate) fn name_of(path: &str) -> &'static str {
    INDEX
        .iter()
        .flat_map(|(_, _, places)| places.iter())
        .find(|p| p.path == path)
        .map_or("", |p| use_t(p.ns).s(p.key, p.english))
}

fn counted(path: &str, counts: Counts) -> u64 {
    match path {
        "/admin/reports" => counts.reports,
        "/admin/appeals" => counts.appeals,
        "/admin/emoji-packs" => counts.emoji_packs,
        "/admin/market" => counts.market,
        _ => 0,
    }
}

fn index(here: &str, counts: Counts) -> impl IntoView + use<> {
    let t = use_t("admin");
    let groups = INDEX
        .iter()
        .map(|(key, english, places)| {
            let heading = t.s(key, english);
            let links = places
                .iter()
                .map(|p| {
                    let said = use_t(p.ns).s(p.key, p.english);
                    let n = counted(p.path, counts);
                    let current = here == p.path;
                    view! {
                        <li data-find=said.to_lowercase()>
                            <a href=localized(p.path) aria-current=current.then_some("page")>
                                <span>{said}</span>
                                {(n > 0).then(|| view! { <b class="dk-count">{num(n)}</b> })}
                            </a>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <section data-sift-group="">
                    <h2>{heading}</h2>
                    <ul>{links}</ul>
                </section>
            }
        })
        .collect_view();
    let all = t.s("desk-all", "All admin pages");
    let find = t.s("desk-find", "Find a page");
    view! {
        <nav class="dk-index" aria-label=all data-sift-in="">
            <a class="dk-home" href=localized("/admin") aria-current=(here == "/admin").then_some("page")>
                {icon(Icon::LayoutDashboard, "")}
                <span>{t.s("admin-dashboard", "Admin Dashboard")}</span>
            </a>
            <details class="dk-index__more">
                <summary>{icon(Icon::ListChecks, "")}<span>{all}</span></summary>
                <input
                    type="search"
                    data-sift=""
                    data-dk-index=""
                    placeholder=find
                    aria-label=find
                    aria-keyshortcuts="."
                    title="."
                    autocomplete="off"
                />
                <div class="dk-groups">{groups}</div>
            </details>
        </nav>
    }
}

// ── The frame ──

/// What a page puts in the frame.
pub(crate) struct Frame {
    /// The path of the index entry that is this page.
    pub here: &'static str,
    /// Empty: the name the index has for `here`.
    pub title: String,
    pub about: String,
    pub actions: Option<AnyView>,
}

impl Frame {
    pub(crate) fn of(here: &'static str) -> Self {
        Self { here, title: String::new(), about: String::new(), actions: None }
    }

    pub(crate) fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub(crate) fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    pub(crate) fn actions(mut self, actions: impl IntoView + 'static) -> Self {
        self.actions = Some(actions.into_any());
        self
    }
}

/// The whole page: the desk with `body` on it.
pub(crate) fn page(address: &Address, answers: &Answers, frame: Frame, body: impl IntoView + 'static) -> Option<Drawn> {
    let t = use_t("admin");
    let Frame { here, title, about, actions } = frame;
    let title = if title.is_empty() { name_of(here).to_owned() } else { title };
    let counts: Counts = answers.found(0).unwrap_or_default();
    let head = Head {
        title: format!("{title} | Admin | RMH Studios"),
        description: format!("{title}: the RMH Studios control room. Admins only."),
        path: address.path.to_string(),
        noindex: true,
        ..Head::default()
    };
    // The words the script says, drawn by the server: the admin area's own words go to no other page.
    let words = view! {
        <span
            hidden=""
            data-dk-words=""
            data-failed=t.s("desk-failed", "That did not work")
            data-done=t.s("desk-done", "Done")
            data-yes=t.s("desk-yes", "Confirm")
            data-type=t.s("desk-type", "Type {{word}} to confirm")
            data-picked=t.s("desk-picked", "{{count}} selected")
            data-copied=t.s("desk-copied", "Copied")
            data-bad-json=t.s("desk-bad-json", "That is not valid JSON")
            data-some-failed=t.s("desk-some-failed", "{{count}} of them did not work")
        ></span>
    };
    drawn(view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div class="dk-desk">
                <div class="dk" data-desk="">
                {index(here, counts)}
                <div class="dk-main">
                    <header class="dk-head">
                        <div>
                            <h1>{title}</h1>
                            {(!about.is_empty()).then(|| view! { <p class="dk-about">{about}</p> })}
                        </div>
                        {actions.map(|a| view! { <div class="dk-actions">{a}</div> })}
                    </header>
                    {body}
                    {words}
                </div>
                </div>
            </div>
        </div>
    })
    .map(|d| d.with_head(head))
}

/// In place of a part whose answer did not come or was not understood.
pub(crate) fn trouble() -> AnyView {
    let t = use_t("admin");
    let said = t.s("desk-load-failed", "This could not be loaded. Reload to try again.");
    view! { <p class="dk-empty" role="alert">{said}</p> }.into_any()
}

pub(crate) fn empty(said: impl Into<String>) -> AnyView {
    let said = said.into();
    view! { <p class="dk-empty">{said}</p> }.into_any()
}

/// A titled part of a page.
pub(crate) fn section(title: impl Into<String>, body: impl IntoView + 'static) -> AnyView {
    let title = title.into();
    view! { <section class="dk-section"><h2>{title}</h2>{body}</section> }.into_any()
}

/// Tabs as links: `(value, label, count)`; `?name=value`, the first being the bare path.
pub(crate) fn tabs(
    label: impl Into<String>,
    path: &str,
    name: &str,
    current: &str,
    of: Vec<(&'static str, String, Option<u64>)>,
) -> AnyView {
    let label = label.into();
    let first = of.first().map(|t| t.0).unwrap_or_default();
    let links = of
        .into_iter()
        .map(|(value, said, count)| {
            let to = href(path, &[(name, (value != first).then_some(value))]);
            view! {
                <a href=localized(&to) aria-current=(value == current).then_some("page")>
                    <span>{said}</span>
                    {count.filter(|n| *n > 0).map(|n| view! { <b class="dk-count">{num(n)}</b> })}
                </a>
            }
        })
        .collect_view();
    view! { <nav class="dk-tabs" aria-label=label>{links}</nav> }.into_any()
}

/// A `GET` form: what is typed becomes the address, and the server answers it. `keep` are the parts of the address
/// that stay (a tab).
pub(crate) fn filters(path: &str, keep: Vec<(&'static str, String)>, fields: impl IntoView + 'static) -> AnyView {
    let t = use_t("admin");
    let go = t.s("desk-apply", "Show");
    let clear = t.s("desk-clear", "Clear");
    let to = localized(path);
    // Clearing keeps what is not a filter: the tab, the record that is open.
    let kept: Vec<(&str, Option<&str>)> = keep.iter().map(|(n, v)| (*n, Some(v.as_str()))).collect();
    let clear_to = localized(&href(path, &kept));
    let keep = keep.into_iter().map(|(n, v)| view! { <input type="hidden" name=n value=v /> }).collect_view();
    view! {
        <form class="dk-filters" method="get" action=to role="search">
            {keep}
            {fields}
            <button type="submit" class="dk-btn">{go}</button>
            <a class="dk-btn dk-btn--quiet" href=clear_to>{clear}</a>
        </form>
    }
    .into_any()
}

/// A labelled field of a form.
pub(crate) fn field(label: impl Into<String>, control: impl IntoView + 'static) -> AnyView {
    let label = label.into();
    view! { <label class="dk-field"><span>{label}</span>{control}</label> }.into_any()
}

/// A `<select>` of `(value, said)`.
pub(crate) fn select(name: &'static str, current: &str, options: Vec<(String, String)>) -> AnyView {
    let options = options
        .into_iter()
        .map(|(value, said)| {
            let on = value == current;
            view! { <option value=value selected=on>{said}</option> }
        })
        .collect_view();
    view! { <select name=name>{options}</select> }.into_any()
}

/// A column: its head, and whether it holds numbers (set to the end, sorted as numbers).
pub(crate) struct Col(pub String, pub bool);

pub(crate) fn col(said: impl Into<String>) -> Col {
    Col(said.into(), false)
}

pub(crate) fn num_col(said: impl Into<String>) -> Col {
    Col(said.into(), true)
}

/// A table that scrolls in its own box and sorts by a press on a head. `rows` are `<tr>`s of [`cell`]s.
pub(crate) fn table(label: impl Into<String>, cols: Vec<Col>, rows: Vec<AnyView>) -> AnyView {
    let label = label.into();
    let heads = cols
        .into_iter()
        .map(|Col(said, numeric)| {
            let kind = if numeric { "n" } else { "s" };
            if said.is_empty() {
                view! { <th><span class="sr-only">"·"</span></th> }.into_any()
            } else {
                view! {
                    <th data-num=numeric.then_some("")>
                        <button type="button" data-sort=kind>{said}</button>
                    </th>
                }
                .into_any()
            }
        })
        .collect_view();
    view! {
        <div class="dk-scroll" role="region" aria-label=label tabindex="0">
            <table class="dk-table">
                <thead>
                    <tr>{heads}</tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
    .into_any()
}

pub(crate) fn cell(content: impl IntoView + 'static) -> AnyView {
    view! { <td>{content}</td> }.into_any()
}

/// A number's cell; it sorts by its value and not by how it is written.
pub(crate) fn num_cell(value: f64) -> AnyView {
    let said = decimal(value);
    view! { <td data-num="" data-v=value.to_string()>{said}</td> }.into_any()
}

/// How many columns `n` cards fill without leaving one alone.
pub(crate) fn columns(n: usize) -> String {
    let cols = match n {
        0..=4 => n.max(1),
        5 | 6 | 9 => 3,
        _ => 4,
    };
    format!("--cols:{cols}")
}

/// Large figures over small labels: `(label, value, note)`.
pub(crate) fn stats(of: Vec<(String, String, String)>) -> AnyView {
    let cols = columns(of.len());
    let of = of
        .into_iter()
        .map(|(label, value, note)| {
            view! {
                <div class="dk-stat">
                    <dt>{label}</dt>
                    <dd>{value}</dd>
                    {(!note.is_empty()).then(|| view! { <dd class="dk-note">{note}</dd> })}
                </div>
            }
        })
        .collect_view();
    view! { <dl class="dk-stats" style=cols>{of}</dl> }.into_any()
}

/// A bar chart of `(label, value)`, readable as a list: each bar says its own figure.
pub(crate) fn bars(label: impl Into<String>, points: Vec<(String, f64)>) -> AnyView {
    let label = label.into();
    let top = points.iter().map(|p| p.1).fold(0.0_f64, f64::max).max(1.0);
    let ends = [points.first(), points.last()].map(|p| p.map(|p| p.0.clone()).unwrap_or_default());
    let items = points
        .into_iter()
        .map(|(at, value)| {
            let said = format!("{at}: {}", decimal(value));
            let height = format!("--h:{:.2}", (value.max(0.0) / top * 100.0));
            let title = said.clone();
            view! { <li style=height title=title><span class="sr-only">{said}</span></li> }
        })
        .collect_view();
    view! {
        <figure class="dk-chart">
            <figcaption>
                <span>{label}</span>
                <span class="dk-note">{decimal(top)}</span>
            </figcaption>
            <ol class="dk-bars">{items}</ol>
            <p class="dk-ends" aria-hidden="true">
                <span>{ends[0].clone()}</span>
                <span>{ends[1].clone()}</span>
            </p>
        </figure>
    }
    .into_any()
}

/// `12345` as `12,345`.
pub(crate) fn num(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Any figure, with at most two places.
pub(crate) fn decimal(value: f64) -> String {
    let whole = value.abs().trunc() as u64;
    let part = ((value.abs() - value.abs().trunc()) * 100.0).round() as u64;
    let (whole, part) = if part == 100 { (whole + 1, 0) } else { (whole, part) };
    let sign = if value < 0.0 && (whole > 0 || part > 0) { "-" } else { "" };
    match part {
        0 => format!("{sign}{}", num(whole)),
        p if p % 10 == 0 => format!("{sign}{}.{}", num(whole), p / 10),
        p => format!("{sign}{}.{p:02}", num(whole)),
    }
}

/// A moment: the day in UTC on the server, the reader's own day and hour once the script has it.
pub(crate) fn when(at: &str) -> AnyView {
    let said = Moment::read(at).map_or_else(|| at.to_owned(), |m| m.day(Day::Medium));
    view! { <time class="dk-when" datetime=at.to_owned() data-local=""><bdi>{said}</bdi></time> }.into_any()
}

/// [`when`], or a dash.
pub(crate) fn when_or(at: Option<&str>) -> AnyView {
    at.map_or_else(|| view! { <span class="dk-note">"-"</span> }.into_any(), when)
}

#[derive(Clone, Copy)]
pub(crate) enum Tone {
    Plain,
    Warn,
    Bad,
    Good,
}

/// A word in a box. The tone adds a mark, so colour never says it alone.
pub(crate) fn badge(said: impl Into<String>, tone: Tone) -> AnyView {
    let said = said.into();
    let (tone, mark) = match tone {
        Tone::Plain => ("plain", ""),
        Tone::Warn => ("warn", "! "),
        Tone::Bad => ("bad", "✕ "),
        Tone::Good => ("good", "✓ "),
    };
    view! { <span class="dk-badge" data-tone=tone><span aria-hidden="true">{mark}</span>{said}</span> }.into_any()
}

/// A member as the admin answers name one.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub(crate) struct Who {
    pub id: Option<String>,
    pub name: Option<String>,
    pub image: Option<String>,
    pub handle: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
}

impl Who {
    pub(crate) fn said(&self) -> String {
        self.name
            .clone()
            .or_else(|| self.handle.clone())
            .or_else(|| self.username.clone())
            .or_else(|| self.email.clone())
            .or_else(|| self.id.clone())
            .unwrap_or_else(|| "-".to_owned())
    }
}

/// A member: picture, name, handle, linked to their page.
pub(crate) fn who(of: &Who) -> AnyView {
    let name = of.said();
    let handle = of.handle.as_ref().map(|h| format!("@{h}"));
    let initial = name.chars().next().unwrap_or('?').to_string();
    let face = match of.image.clone().filter(|src| !src.is_empty()) {
        Some(src) => view! { <img src=src alt="" width="28" height="28" loading="lazy" /> }.into_any(),
        None => view! { <i aria-hidden="true">{initial}</i> }.into_any(),
    };
    let inner = view! {
        {face}
        <span><b dir="auto">{name}</b>{handle.map(|h| view! { <small>{h}</small> })}</span>
    };
    match of.id.as_ref() {
        Some(id) => {
            let to = localized(&["/u/", &crate::address::segment(id)].concat());
            view! { <a class="dk-who" href=to>{inner}</a> }.into_any()
        }
        None => view! { <span class="dk-who">{inner}</span> }.into_any(),
    }
}

/// A button that sends one request (`browser/admin.rs`).
#[derive(Default)]
pub(crate) struct Act {
    label: String,
    method: &'static str,
    to: String,
    body: Option<String>,
    ask: Option<String>,
    about: Option<String>,
    yes: Option<String>,
    word: Option<String>,
    danger: bool,
    done: Option<String>,
    then: Option<String>,
    each: bool,
    out: Option<String>,
    ids: Option<&'static str>,
    ask_one: Option<String>,
    said_one: Option<String>,
    failed: Option<String>,
    codes: Option<String>,
    into: Option<&'static str>,
    note: Option<Note>,
    csv: bool,
    again: bool,
    one: bool,
    off: bool,
}

/// An optional note asked for before sending: the field it goes in, the question, and how long it may be.
struct Note {
    field: &'static str,
    ask: String,
    max: usize,
    long: String,
}

impl Act {
    pub(crate) fn new(label: impl Into<String>, method: &'static str, to: impl Into<String>) -> Self {
        Self { label: label.into(), method, to: to.into(), ..Self::default() }
    }

    pub(crate) fn post(label: impl Into<String>, to: impl Into<String>) -> Self {
        Self::new(label, "POST", to)
    }

    pub(crate) fn body(mut self, body: impl Serialize) -> Self {
        self.body = serde_json::to_string(&body).ok();
        self
    }

    /// A question put first, and what follows from agreeing.
    pub(crate) fn ask(mut self, ask: impl Into<String>, about: impl Into<String>) -> Self {
        self.ask = Some(ask.into());
        self.about = Some(about.into());
        self
    }

    /// What the question's agreeing button says.
    pub(crate) fn yes(mut self, said: impl Into<String>) -> Self {
        self.yes = Some(said.into());
        self
    }

    /// The word the reader types to agree: for what cannot be undone.
    pub(crate) fn word(mut self, word: impl Into<String>) -> Self {
        self.word = Some(word.into());
        self
    }

    pub(crate) fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub(crate) fn done(mut self, said: impl Into<String>) -> Self {
        self.done = Some(said.into());
        self
    }

    /// After it worked: `remove` takes the row away, `go:/path` goes there, `none` does nothing; else the page is
    /// drawn again.
    pub(crate) fn then(mut self, then: impl Into<String>) -> Self {
        self.then = Some(then.into());
        self
    }

    /// Where the answer is shown: an element with a `<template>` of lines and an empty `<div>`. A line says
    /// `data-say="… {{a.b}} …"`, stays only `data-if="a.b"` or `data-unless="a.b"`, or lists an array (`data-list`).
    pub(crate) fn out(mut self, selector: impl Into<String>) -> Self {
        self.out = Some(selector.into());
        self
    }

    /// Once for each picked row, `{id}` in the address and the body being its id.
    pub(crate) fn each(mut self) -> Self {
        self.each = true;
        self
    }

    /// Once, with the picked ids as `field` of the body.
    pub(crate) fn ids(mut self, field: &'static str) -> Self {
        self.ids = Some(field);
        self
    }

    /// The question when exactly one row is picked; `{{count}}` in [`Self::ask`] is how many are.
    pub(crate) fn ask_one(mut self, ask: impl Into<String>) -> Self {
        self.ask_one = Some(ask.into());
        self
    }

    /// What [`Self::done`] says when the answer's `count` is 1. `{{name}}` in either is that field of the answer.
    pub(crate) fn done_one(mut self, said: impl Into<String>) -> Self {
        self.said_one = Some(said.into());
        self
    }

    /// What is said when it fails and the server gave no words.
    pub(crate) fn failed(mut self, said: impl Into<String>) -> Self {
        self.failed = Some(said.into());
        self
    }

    /// A line of ours for each refusal code (or error word) of the server; `*` for any other.
    pub(crate) fn codes(mut self, lines: &[(&str, &str)]) -> Self {
        let lines: serde_json::Map<_, _> = lines.iter().map(|(c, l)| ((*c).to_owned(), (*l).into())).collect();
        self.codes = Some(serde_json::Value::Object(lines).to_string());
        self
    }

    /// What it says goes into the element this selector finds, not into a toast.
    pub(crate) fn into_element(mut self, selector: &'static str) -> Self {
        self.into = Some(selector);
        self
    }

    pub(crate) fn note(
        mut self,
        field: &'static str,
        ask: impl Into<String>,
        max: usize,
        long: impl Into<String>,
    ) -> Self {
        self.note = Some(Note { field, ask: ask.into(), max, long: long.into() });
        self
    }

    /// [`Self::ids`] as one string with commas.
    pub(crate) fn csv(mut self, field: &'static str) -> Self {
        self.csv = true;
        self.ids(field)
    }

    /// The page is drawn again when it fails too: what was on it is out of date.
    pub(crate) fn again(mut self) -> Self {
        self.again = true;
        self
    }

    /// Not while another thing is being sent.
    pub(crate) fn one(mut self) -> Self {
        self.one = true;
        self
    }

    /// Drawn, but not to be pressed.
    pub(crate) fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }

    pub(crate) fn view(self) -> AnyView {
        let bulk = self.each || self.ids.is_some();
        let off = bulk || self.off;
        let note = self.note.map(|n| (n.field, n.ask, n.max.to_string(), n.long));
        let (field, asks, max, long) = match note {
            Some((field, ask, max, long)) => (Some(field), Some(ask), Some(max), Some(long)),
            None => (None, None, None, None),
        };
        let class = if self.danger { "dk-btn dk-btn--danger" } else { "dk-btn" };
        view! {
            <button
                type="button"
                class=class
                data-act-send=self.method
                data-to=self.to
                data-body=self.body
                data-ask=self.ask
                data-about=self.about
                data-yes=self.yes
                data-word=self.word
                data-danger=self.danger.then_some("")
                data-said=self.done
                data-then=self.then
                data-out=self.out
                data-each=self.each.then_some("")
                data-ids=self.ids
                data-ask-one=self.ask_one
                data-said-one=self.said_one
                data-failed=self.failed
                data-codes=self.codes
                data-into=self.into
                data-note=field
                data-note-ask=asks
                data-note-max=max
                data-note-long=long
                data-csv=self.csv.then_some("")
                data-again=self.again.then_some("")
                data-one=self.one.then_some("")
                disabled=off
            >
                {self.label}
            </button>
        }
        .into_any()
    }
}

/// The tick at the start of a queue's row.
pub(crate) fn pick(id: &str) -> AnyView {
    let label = use_t("admin").s("desk-pick", "Select this row");
    let id = id.to_owned();
    view! { <label class="dk-pick"><input type="checkbox" data-pick="" value=id /><span class="sr-only">{label}</span></label> }
        .into_any()
}

/// Over a queue: "select all", how many are picked, and what to do with them.
pub(crate) fn bulk_bar(acts: Vec<AnyView>) -> AnyView {
    let all = use_t("admin").s("desk-pick-all", "Select all");
    view! {
        <div class="dk-bulk">
            <label class="dk-pick"><input type="checkbox" data-pick-all="" /><span>{all}</span></label>
            <span class="dk-note" data-picked="" role="status"></span>
            {acts}
        </div>
    }
    .into_any()
}
