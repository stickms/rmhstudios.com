//! /roadmap (`roadmap.tsx`, `components/roadmap/`, `components/requests/`): a line map. Each era is a line with its
//! milestones as stations, solid where committed and dashed beyond, and the request board is the desk beside it.
//! `browser/roadmap.rs` works the board; the rows it asks for again are drawn here too (`part`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, href, segment};
use crate::calc::html::esc;
use crate::calc::roadmap::{BODY, NOTE, SORTS, STATUSES, TITLE};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::ui::button::{Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    requests: Vec<Request>,
    counts: std::collections::HashMap<String, u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    title: String,
    body: String,
    status: String,
    official_note: Option<String>,
    merged_into_id: Option<String>,
    merged_into_title: Option<String>,
    vote_count: i64,
    #[serde(default)]
    has_voted: bool,
    author: Option<Author>,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct Era {
    year: String,
    tagline: String,
    committed: bool,
    milestones: Vec<Milestone>,
}

#[derive(Deserialize)]
struct Milestone {
    title: String,
    body: String,
}

fn list_ask(status: Option<&str>, sort: Option<&str>, q: Option<&str>) -> String {
    let status = status.filter(|s| STATUSES.contains(s));
    let sort = sort.filter(|s| SORTS.contains(s)).unwrap_or("top");
    let q: Option<String> = q.map(|q| q.chars().take(80).collect());
    href("/api/requests", &[("sort", Some(sort)), ("limit", Some("20")), ("status", status), ("q", q.as_deref())])
}

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec![list_ask(None, None, None)]
}

/// `?one=` is one card again; otherwise the strip and the rows for a filter, with `?first=` put at their head.
pub(super) fn part_asks(address: &Address) -> Vec<String> {
    let one = |id: &str| format!("/api/requests/{}", segment(id));
    if let Some(id) = address.query("one") {
        return vec![one(id)];
    }
    let mut asks = vec![list_ask(address.query("status"), address.query("sort"), address.query("q"))];
    asks.extend(address.query("first").map(one));
    asks
}

pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    if address.query("one").is_some() {
        return drawn(card(answers.found(0)?));
    }
    let mut board: Board = answers.found(0)?;
    if address.query("first").is_some() {
        let new: Request = answers.found(1)?;
        board.requests.retain(|r| r.id != new.id);
        board.requests.insert(0, new);
    }
    let status = address.query("status").filter(|s| STATUSES.contains(s));
    drawn(results(board, status.unwrap_or("")))
}

fn status_label(status: &str) -> &'static str {
    let t = use_t("c-roadmap");
    match status {
        "PLANNED" => t.s("request-status-planned", "Planned"),
        "IN_PROGRESS" => t.s("request-status-in-progress", "In progress"),
        "SHIPPED" => t.s("request-status-shipped", "Shipped"),
        "DECLINED" => t.s("request-status-declined", "Declined"),
        _ => t.s("request-status-open", "Open"),
    }
}

/// The chip of a status: the word, and for the three that mean something a glyph.
fn badge(status: &str) -> impl IntoView + use<> {
    let (variant, glyph) = match status {
        "IN_PROGRESS" => ("warning", Some(Icon::TriangleAlert)),
        "SHIPPED" => ("success", Some(Icon::Check)),
        "DECLINED" => ("danger", Some(Icon::X)),
        _ => ("default", None),
    };
    view! {
        <span data-slot="badge" data-variant=variant class="rm-badge">
            {glyph.map(|glyph| icon(glyph, "size-3"))}
            {status_label(status)}
        </span>
    }
}

fn card(request: Request) -> impl IntoView + use<> {
    let t = use_t("c-roadmap");
    let admin = use_user().is_some_and(|u| u.is_admin);
    let votable = request.merged_into_id.is_none() && !matches!(request.status.as_str(), "SHIPPED" | "DECLINED");
    let vote = if request.has_voted {
        t.s("request-unvote", "Remove your vote")
    } else {
        t.s("request-vote", "Vote for this request")
    };
    let name = request
        .author
        .as_ref()
        .and_then(|a| a.handle.as_ref().filter(|h| !h.is_empty()).map(|h| format!("@{h}")).or_else(|| a.name.clone()))
        .unwrap_or_else(|| t.s("request-anonymous", "someone").to_owned());
    let merged = request.merged_into_title.as_ref().map(|title| {
        t.with("request-merged-into", "Merged into “{{title}}” — your vote moved with it.", &[("title", title)])
            .into_owned()
    });
    let manage = admin.then(|| panel(&request));
    view! {
        <li class="rm-req" data-id=request.id.clone() data-status=request.status.clone()>
            <button
                type="button"
                data-slot="button"
                class=format!("{} rm-vote", Variant::Default.class(Size::Sm))
                data-vote
                aria-pressed=if request.has_voted { "true" } else { "false" }
                aria-label=vote
                disabled=!votable
            >
                {icon(Icon::ChevronUp, "size-5")}
                <span>{request.vote_count}</span>
            </button>
            <div class="rm-req__what">
                <div class="rm-req__head">
                    <h3 dir="auto">{request.title}</h3>
                    {badge(&request.status)}
                </div>
                <p class="rm-req__body" dir="auto">{request.body}</p>
                {merged
                    .map(|line| {
                        view! { <p class="rm-req__merged" dir="auto">{icon(Icon::GitMerge, "size-4")} {line}</p> }
                    })}
                {request
                    .official_note
                    .filter(|note| !note.is_empty())
                    .map(|note| {
                        view! {
                            <div class="rm-reply">
                                <p class="rm-reply__by">
                                    {icon(Icon::Megaphone, "size-4")}
                                    {t.s("request-official-reply", "Official reply")}
                                </p>
                                <p dir="auto">{note}</p>
                            </div>
                        }
                    })}
                <p class="rm-req__by" dir="auto">
                    {t.with("request-by", "Requested by {{name}}", &[("name", &name)]).into_owned()}
                </p>
                {manage}
            </div>
        </li>
    }
}

/// An admin's controls on a card. Drawn for nobody else.
fn panel(request: &Request) -> impl IntoView + use<> {
    let t = use_t("c-roadmap");
    let id = |what: &str| ["rm-", what, "-", &request.id].concat();
    let (form, status, note) = (id("form"), id("status"), id("note"));
    let options = STATUSES
        .iter()
        .map(|value| {
            view! {
                <option value=*value selected={*value == request.status}>{status_label(value)}</option>
            }
        })
        .collect_view();
    let ghost = Variant::Ghost.class(Size::Sm);
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            class=format!("{ghost} rm-manage")
            data-manage
            aria-expanded="false"
            aria-controls=form.clone()
        >
            {t.s("request-manage", "Manage")}
        </button>
        <form class="rm-admin" id=form hidden>
            <label for=status.clone()>{t.s("request-status", "Status")}</label>
            <select data-slot="select" id=status name="status">{options}</select>
            <label for=note.clone()>{t.s("request-note-label", "Official reply")}</label>
            <textarea
                data-slot="textarea"
                id=note
                name="note"
                rows="3"
                maxlength=NOTE.1.to_string()
                dir="auto"
                placeholder=t.s("request-note-placeholder", "Shipped and declined requests need a reason. Say it here.")
                inner_html=esc(request.official_note.as_deref().unwrap_or_default())
            ></textarea>
            <p class="rm-admin__problem" role="status"></p>
            <span class="rm-admin__run">
                <button type="button" data-slot="button" data-variant="ghost" class=ghost data-close>
                    {t.s("request-cancel", "Cancel")}
                </button>
                <button type="submit" data-slot="button" class=Variant::Default.class(Size::Sm)>
                    {t.s("request-save", "Save")}
                </button>
            </span>
        </form>
    }
}

/// The filter strip with its counts, and the rows under it.
fn results(board: Board, current: &str) -> impl IntoView + use<> {
    let t = use_t("c-roadmap");
    let chip = |status: &'static str, label: &'static str, count: u64| {
        view! {
            <button
                type="button"
                data-filter=status
                aria-pressed=if status == current { "true" } else { "false" }
            >
                <span>{label}</span>
                " "
                <span class="rm-count">{count}</span>
            </button>
        }
    };
    let count = |status: &str| board.counts.get(status).copied().unwrap_or(0);
    let all = STATUSES.iter().map(|s| count(s)).sum();
    let tabs = STATUSES.iter().map(|s| chip(s, status_label(s), count(s))).collect_view();
    let empty = board.requests.is_empty();
    view! {
        <div class="rm-filters" role="group" aria-label=t.s("request-filter-label", "Filter requests by status")>
            {chip("", t.s("request-filter-all", "All"), all)}
            {tabs}
        </div>
        {if empty {
            view! {
                <div data-slot="empty-state" class="rm-empty">
                    {icon(Icon::Inbox, "size-6")}
                    <p class="t-heading">{t.s("request-empty-title", "Nothing here yet")}</p>
                    <p class="t-body">
                        {t.s("request-empty-description", "Be the first to ask for something in this category.")}
                    </p>
                </div>
            }
                .into_any()
        } else {
            view! { <ul class="rm-reqs">{board.requests.into_iter().map(card).collect_view()}</ul> }.into_any()
        }}
    }
}

fn line(eras: Vec<Era>) -> impl IntoView + use<> {
    eras.into_iter()
        .enumerate()
        .map(|(at, era)| {
            let stations = era
                .milestones
                .into_iter()
                .map(|m| {
                    view! {
                        <li>
                            <h3>{m.title}</h3>
                            <p>{m.body}</p>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <section
                    class="rm-era"
                    data-kind=if era.committed { "committed" } else { "aspirational" }
                    style=format!("--rm-ink:var(--rm-{})", at % 4 + 1)
                >
                    <header>
                        <h2>{era.year}</h2>
                        <p>{era.tagline}</p>
                    </header>
                    <ol>{stations}</ol>
                </section>
            }
        })
        .collect_view()
}

fn desk(board: Option<Board>) -> impl IntoView {
    let t = use_t("c-roadmap");
    let signed_in = use_user().is_some();
    let sorts = [
        ("top", t.s("request-sort-top", "Most wanted")),
        ("new", t.s("request-sort-new", "Newest")),
        ("status", t.s("request-sort-status", "By status")),
    ];
    let search = t.s("request-search-placeholder", "Search before you file…");
    view! {
        <aside
            class="rm-desk"
            id="request-board"
            aria-labelledby="request-board-title"
            data-rm-board
            data-signed-in=signed_in.then_some("1")
            data-say-vote=t.s("request-vote", "Vote for this request")
            data-say-unvote=t.s("request-unvote", "Remove your vote")
        >
            <div class="rm-desk__head">
                <h2 id="request-board-title">{t.s("request-board-title", "Request board")}</h2>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    data-new
                    disabled=!signed_in
                    data-min=format!("{},{}", TITLE.0, BODY.0)
                >
                    {icon(Icon::Plus, "size-4")}
                    {t.s("request-new", "New request")}
                </button>
            </div>
            <div class="rm-find">
                <input
                    data-slot="input"
                    type="search"
                    name="q"
                    maxlength="80"
                    autocomplete="off"
                    dir="auto"
                    placeholder=search
                    aria-label=t.s("request-search-label", "Search requests")
                />
                <select data-slot="select" name="sort" aria-label=t.s("request-sort-label", "Sort requests")>
                    {sorts
                        .into_iter()
                        .map(|(value, words)| view! { <option value=value>{words}</option> })
                        .collect_view()}
                </select>
            </div>
            <div class="rm-results" aria-live="polite">
                {match board {
                    Some(board) => results(board, "").into_any(),
                    None => view! { <Waiting count=3 height="9rem" /> }.into_any(),
                }}
            </div>
            {(!signed_in)
                .then(|| {
                    view! { <p class="rm-hint">{t.s("request-sign-in-hint", "Sign in to file a request or vote.")}</p> }
                })}
        </aside>
    }
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("c-roadmap");
    let (board, eras): (Option<Board>, Option<Vec<Era>>) =
        if early() { (None, None) } else { (Some(answers.found(0)?), Some(answers.found(1)?)) };
    let title = format!("{} {}", t.s("hero-heading-line1", "The road"), t.s("hero-heading-line2", "ahead."));
    drawn(view! {
        <div data-slot="site-main-column" class="rm-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header class="rm-head">
                <h1>{title}</h1>
                <p>
                    {t.s(
                        "intro-body",
                        "We're an indie studio building rhythm games, deckbuilders, narrative horror, and more. Our roadmap isn't tied to one title—we're growing the catalog, Discord, and new worlds in parallel. Timelines are guides, not promises.",
                    )}
                </p>
                <nav class="rm-jump">
                    <a href="#line">{t.s("hero-scroll-cue", "Where we're going")}</a>
                    <a href="#request-board">{t.s("request-board-title", "Request board")}</a>
                </nav>
            </header>
            <div class="rm-cols">
                <div class="rm-line" id="line">
                    {match eras {
                        Some(eras) => line(eras).into_any(),
                        None => view! { <Waiting count=3 height="28rem" /> }.into_any(),
                    }}
                    <p class="rm-note">{t.s("update-note", "We'll update this as we ship.")}</p>
                </div>
                {desk(board)}
            </div>
        </div>
    })
}
