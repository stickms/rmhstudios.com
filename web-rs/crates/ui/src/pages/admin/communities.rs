//! /admin/communities (`communities.tsx`, `CommunitiesAdmin.tsx`): which communities need an admin, and the one act,
//! taking one out of discovery and back. `?filter=`, `?q=`, `?open=<slug>` for its moderators, reports and log.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    communities: Vec<Row>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    slug: String,
    name: String,
    is_private: bool,
    member_count: u64,
    posts_this_week: u64,
    open_reports: u64,
    open_mod_items: u64,
    last_mod_action_at: Option<String>,
    joins_this_week: u64,
    joins_previous_week: u64,
    delisted_at: Option<String>,
    delisted_reason: Option<String>,
}

#[derive(Deserialize)]
struct Detail {
    moderators: Vec<Moderator>,
    log: Vec<Entry>,
    reports: Vec<Report>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moderator {
    name: String,
    role: String,
    last_action_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    action: String,
    actor_name: Option<String>,
    reason: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    reason: String,
    created_at: String,
}

fn filter(address: &Address) -> &'static str {
    ["reports", "quiet", "growing", "delisted"]
        .into_iter()
        .find(|f| address.query("filter") == Some(f))
        .unwrap_or("all")
}

fn asked<'a>(address: &'a Address, name: &str) -> Option<&'a str> {
    address.query(name).map(str::trim).filter(|v| !v.is_empty())
}

fn at(address: &Address, more: &[(&str, Option<&str>)]) -> String {
    let f = filter(address);
    let mut pairs: Vec<(&str, Option<&str>)> = vec![("filter", (f != "all").then_some(f)), ("q", asked(address, "q"))];
    pairs.extend_from_slice(more);
    href("/admin/communities", &pairs)
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let list = href(
        "/api/admin/communities",
        &[("filter", Some(filter(address))), ("q", asked(address, "q")), ("cursor", asked(address, "cursor"))],
    );
    let mut all = vec![list];
    if let Some(slug) = asked(address, "open") {
        all.push(["/api/admin/communities/", &segment(slug)].concat());
    }
    desk::asks(all)
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-communities");
    let f = filter(address);
    let tabs = desk::tabs(
        t.s("filter-aria", "Filter communities"),
        "/admin/communities",
        "filter",
        f,
        vec![
            ("all", t.s("filter-all", "All").to_owned(), None),
            ("reports", t.s("filter-reports", "Reports open").to_owned(), None),
            ("quiet", t.s("filter-quiet", "No moderator action in 30 days").to_owned(), None),
            ("growing", t.s("filter-growing", "Growing fast").to_owned(), None),
            ("delisted", t.s("filter-delisted", "Out of discovery").to_owned(), None),
        ],
    );
    let q = asked(address, "q").unwrap_or_default().to_owned();
    let keep = if f == "all" { Vec::new() } else { vec![("filter", f.to_owned())] };
    let filters = desk::filters(
        "/admin/communities",
        keep,
        desk::field(
            t.s("search-label", "Search communities by name or slug"),
            view! { <input type="search" name="q" value=q maxlength="60" placeholder=t.s("search-placeholder", "Name or slug") /> },
        ),
    );
    let body = match answers.found::<List>(1) {
        None => desk::empty(t.s("load-failed", "The communities did not load.")),
        Some(list) if list.communities.is_empty() => desk::empty(t.s("empty-title", "No communities match")),
        Some(list) => {
            let open = asked(address, "open").map(str::to_owned);
            let rows = list
                .communities
                .into_iter()
                .map(|c| {
                    let shown = open.as_deref() == Some(c.slug.as_str());
                    row(address, answers, c, shown)
                })
                .collect_view();
            let more = list.next_cursor.map(|cursor| {
                let to = localized(&at(address, &[("cursor", Some(&cursor))]));
                view! { <p><a class="dk-btn" href=to>{t.s("show-more", "Show more")}</a></p> }
            });
            view! { <ul class="dk-rows">{rows}</ul> {more} }.into_any()
        }
    };
    let frame = Frame::of("/admin/communities").title(t.s("page-title", "Communities"));
    desk::page(address, answers, frame, view! { {tabs} {filters} {body} })
}

fn row(address: &Address, answers: &Answers, c: Row, shown: bool) -> AnyView {
    let t = use_t("admin-communities");
    let figure = |key: &str, english: &'static str, n: u64| t.with(key, english, &[("n", &desk::num(n))]).into_owned();
    let day = |at: &str| at.get(..10).unwrap_or(at).to_owned();
    let last = c.last_mod_action_at.as_deref().map_or_else(
        || t.s("row-no-action", "no moderator action yet").to_owned(),
        |at| t.with("row-last-action", "last moderator action {{date}}", &[("date", &day(at))]).into_owned(),
    );
    let figures = [
        figure("row-members", "{{n}} members", c.member_count),
        figure("row-posts", "{{n}} posts in 7 days", c.posts_this_week),
        figure("row-reports", "{{n}} open reports", c.open_reports),
        figure("row-queue", "{{n}} in the mod queue", c.open_mod_items),
        last,
        t.with(
            "row-growth",
            "{{now}} joined in 7 days, {{prev}} the week before",
            &[("now", &desk::num(c.joins_this_week)), ("prev", &desk::num(c.joins_previous_week))],
        )
        .into_owned(),
    ]
    .join(" · ");
    let note = c.delisted_at.as_deref().map(|at| {
        t.with(
            "row-delisted-note",
            "Out of discovery since {{date}}: {{reason}}",
            &[("date", &day(at)), ("reason", &c.delisted_reason.clone().unwrap_or_default())],
        )
        .into_owned()
    });
    let api = ["/api/admin/communities/", &segment(&c.slug)].concat();
    let act = if c.delisted_at.is_some() {
        let relist = Act::post(t.s("relist", "Return to discovery"), [api.as_str(), "/relist"].concat())
            .ask(
                t.s("relist-title", "Return this community to discovery?"),
                t.s(
                    "relist-description",
                    "It appears in the directory, Explore, the related rail, its game and the sitemap again.",
                ),
            )
            .done(t.s("relisted-toast", "The community is back in discovery."))
            .yes(t.s("relist-confirm", "Return to discovery"))
            .view();
        // Refused: another admin was first, so the list is drawn again.
        view! { <span data-stale="">{relist}</span> }.into_any()
    } else {
        let hint = t
            .with(
                "delist-reason-length",
                "The reason is {{min}} to {{max}} characters.",
                &[("min", &10), ("max", &500)],
            )
            .into_owned();
        view! {
            <details class="dk-fold">
                <summary class="dk-btn">{t.s("delist", "Take out of discovery")}</summary>
                <form
                    class="dk-form"
                    data-send="POST"
                    data-to=[api.as_str(), "/delist"].concat()
                    data-said=t.s("delisted-toast", "The community is out of discovery.")
                >
                    {desk::field(
                        t.s("delist-label", "Reason (its moderators can read it)"),
                        view! { <textarea name="reason" rows="2" minlength="10" maxlength="500" required=""></textarea> },
                    )}
                    <p class="dk-note">{hint}</p>
                    <button type="submit" class="dk-btn dk-btn--primary">{t.s("delist-confirm", "Take out of discovery")}</button>
                </form>
            </details>
        }
        .into_any()
    };
    let toggle = localized(&at(address, &[("open", (!shown).then_some(c.slug.as_str()))]));
    let detail = shown.then(|| match answers.found::<Detail>(2) {
        None => desk::empty(t.s("detail-failed", "The detail did not load.")),
        Some(of) => detail(of),
    });
    let page = localized(&["/c/", &segment(&c.slug)].concat());
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <a href=page>
                        <b><bdi>{c.name}</bdi></b>
                    </a>
                    <span class="dk-note" dir="ltr">{format!("/c/{}", c.slug)}</span>
                    {c.is_private.then(|| desk::badge(t.s("private", "Private"), Tone::Plain))}
                    {c.delisted_at.is_some().then(|| desk::badge(t.s("row-out-of-discovery", "Out of discovery"), Tone::Bad))}
                </p>
                <p class="dk-note">{figures}</p>
                {note.map(|n| view! { <p class="dk-note" dir="auto">{n}</p> })}
                {detail}
            </div>
            <div class="dk-rows__do">
                {act}
                <a class="dk-btn dk-btn--quiet" href=toggle aria-expanded=shown.to_string()>
                    {if shown { t.s("hide-detail", "Hide detail") } else { t.s("show-detail", "Moderators and log") }}
                </a>
            </div>
        </li>
    }
    .into_any()
}

fn detail(of: Detail) -> AnyView {
    let t = use_t("admin-communities");
    let moderators = if of.moderators.is_empty() {
        view! { <p class="dk-note">{t.s("moderators-none", "No moderators.")}</p> }.into_any()
    } else {
        let items = of
            .moderators
            .into_iter()
            .map(|m| {
                let role =
                    if m.role == "ADMIN" { t.s("role-owner", "Owner") } else { t.s("role-moderator", "Moderator") };
                let last = m.last_action_at.as_deref().map_or_else(
                    || t.s("moderator-no-action", "no action yet").to_owned(),
                    |at| {
                        t.with(
                            "moderator-last-action",
                            "last action {{date}}",
                            &[("date", &at.get(..10).unwrap_or(at))],
                        )
                        .into_owned()
                    },
                );
                view! { <li><bdi>{m.name}</bdi> " · " {role} " · " {last}</li> }
            })
            .collect_view();
        view! { <ul>{items}</ul> }.into_any()
    };
    let reports = if of.reports.is_empty() {
        view! { <p class="dk-note">{t.s("reports-none", "No open reports.")}</p> }.into_any()
    } else {
        let items = of
            .reports
            .into_iter()
            .map(|r| view! { <li><span dir="ltr">{r.reason}</span> " · " {desk::when(&r.created_at)}</li> })
            .collect_view();
        let to = localized("/admin/reports");
        view! { <ul>{items}</ul> <p><a href=to>{t.s("reports-link", "Open the reports queue")}</a></p> }.into_any()
    };
    let log = if of.log.is_empty() {
        view! { <p class="dk-note">{t.s("log-none", "No moderation actions yet.")}</p> }.into_any()
    } else {
        let items = of
            .log
            .into_iter()
            .map(|l| {
                view! {
                    <li>
                        <span dir="ltr">{l.action}</span>
                        " · "
                        {desk::when(&l.created_at)}
                        {l.actor_name.map(|n| view! { " · " <bdi>{n}</bdi> })}
                        {l.reason.map(|r| view! { <p class="dk-note" dir="auto">{r}</p> })}
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{items}</ul> }.into_any()
    };
    view! {
        <div class="dk-sheet">
            <h3>{t.s("moderators-heading", "Moderators")}</h3>
            {moderators}
            <h3>{t.s("reports-heading", "Open reports")}</h3>
            {reports}
            <h3>{t.s("log-heading", "Moderation log")}</h3>
            {log}
        </div>
    }
    .into_any()
}
