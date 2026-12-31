//! /rmh-research/library for a member: the papers on their account as a place (`places/LibraryPlace.tsx`,
//! `library-place.ts`), with the find box and the order. React draws the rest, by these conditions: a signed-out
//! reader (their papers are in the browser alone), `?view=` (connections, the map, export and watches) and
//! `?page=` from the second (the account's list is read on by a cursor). The notices on kept papers come after the
//! list, as a part the browser asks for (`browser/research/library.rs`).

use leptos::prelude::*;
use serde::Deserialize;

use super::place::{Face, Place, State, place};
use super::{Sheet, frame, kit, words};
use crate::address::{Address, href};
use crate::calc::research::library::{PAGE, PATH, Query};
use crate::calc::research::paper_href;
use crate::pages::{Answers, Drawn, Head, drawn};
use crate::viewer::use_user;

pub const TITLE: &str = "Library | RMH Research";
pub const DESCRIPTION: &str = "The papers you keep from any field, with tags, notes and the page you reached, exported to BibTeX, RIS or CSL-JSON. Kept in this browser until you sign in.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    items: Vec<Item>,
    next_cursor: Option<String>,
    total: i64,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    work_id: String,
    title: String,
    authors: String,
    year: Option<i64>,
    venue: Option<String>,
    tags: Vec<String>,
    status: String,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    count: i64,
}

pub fn asks(at: &Address) -> Vec<String> {
    let query = Query::read(at);
    if query.view.is_some() || query.page.is_some() { Vec::new() } else { vec![query.ask()] }
}

pub fn draw(at: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    let query = Query::read(at);
    if query.view.is_some() || query.page.is_some() {
        return None;
    }
    let list: List = answers.found(0)?;
    let t = words();
    let name = |status: &str| match status {
        "to_read" => t.s("rr-lib-to-read", "To read"),
        "reading" => t.s("rr-lib-reading", "Reading"),
        _ => t.s("rr-keep-done", "Done"),
    };
    let kept = |n: i64| t.with("pp-lib-count", "{{n}} kept", &[("n", &kit::fig(n))]).into_owned();
    let library = t.s("pp-pl-lib-title", "Library");
    let lobby = t.s("lk-crumb-home", "RMH Research");
    let title = query.tag.clone().unwrap_or_else(|| library.to_owned());
    let mut back = Vec::new();
    if query.at() != PATH {
        back.push((PATH.to_owned(), library.to_owned()));
    }
    back.push(("/rmh-research".to_owned(), lobby.to_owned()));
    let prev =
        query.tag.is_none().then(|| ("/rmh-research/read".to_owned(), t.s("pp-nav-reader", "Free to read").to_owned()));

    let mut next = None;
    let mut line = String::new();
    let ready = !list.items.is_empty();
    let state = if ready {
        line = kept(list.total);
        let mut sheets: Vec<Face> = ["to_read", "reading", "done"]
            .into_iter()
            .map(|status| {
                let current = query.status == Some(status);
                let to = Query { status: (!current).then_some(status), ..query.clone() };
                Face {
                    href: to.at(),
                    title: name(status).to_owned(),
                    kind: t.s("rr-lib-status-filter", "How far along").to_owned(),
                    current,
                    role: "choice",
                    ..Face::default()
                }
            })
            .collect();
        if query.tag.is_none() {
            sheets.extend(list.tags.iter().take(6).map(|tag| {
                let to = Query { sort: query.sort, tag: Some(tag.tag.clone()), ..Query::default() };
                Face {
                    href: to.at(),
                    title: tag.tag.clone(),
                    kind: t.s("rr-lib-tags", "Your tags").to_owned(),
                    meta: kept(tag.count),
                    role: "place",
                    ..Face::default()
                }
            }));
            let views = [
                ("connections", t.s("pp-lib-view-connections", "Connections")),
                ("map", t.s("pp-lib-view-map", "Map")),
                ("export", t.s("pp-pl-lib-export-watches", "Export and watches")),
            ];
            sheets.extend(views.map(|(view, title)| Face {
                href: href(PATH, &[("view", Some(view))]),
                title: title.to_owned(),
                kind: t.s("pp-lib-kind", "Library").to_owned(),
                role: "leaf",
                ..Face::default()
            }));
        }
        let mut seen: Vec<&str> = Vec::new();
        let mut papers = 0;
        for item in &list.items {
            if seen.contains(&item.work_id.as_str()) {
                continue;
            }
            seen.push(&item.work_id);
            papers += 1;
            if papers > PAGE {
                continue;
            }
            let year = item.year.map(|y| y.to_string()).unwrap_or_default();
            let byline = [item.authors.as_str(), &year, item.venue.as_deref().unwrap_or_default()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            sheets.push(Face {
                href: paper_href(&item.work_id, None).unwrap_or_else(|| PATH.to_owned()),
                title: match item.title.trim() {
                    "" => t.s("rr-untitled", "Untitled").to_owned(),
                    title => title.to_owned(),
                },
                kind: name(&item.status).to_owned(),
                meta: byline,
                note: item.tags.join(", "),
                role: "leaf",
                ..Face::default()
            });
        }
        let last = list.total.min(2 * PAGE as i64);
        if (papers > PAGE || list.next_cursor.is_some()) && last > PAGE as i64 {
            let range = t
                .with(
                    "pp-pl-lib-range",
                    "Papers {{from}} to {{to}}",
                    &[("from", &kit::fig(PAGE as i64 + 1)), ("to", &kit::fig(last))],
                )
                .into_owned();
            next = Some((Query { page: Some(2), ..query.clone() }.at(), range));
        }
        State::Ready(sheets)
    } else if query.filtered() {
        State::Empty(t.s("rr-lib-none-match", "Nothing here matches.").to_owned())
    } else {
        State::Empty(t.s("pp-lib-empty", "Nothing kept yet.").to_owned())
    };

    let tools = (ready || query.filtered()).then(|| {
        let clear =
            query.filtered().then(|| kit::act(PATH.to_owned(), t.s("pp-lib-clear-filters", "Clear filters"), false));
        kit::part(t.s("pp-lib-find-part", "Find and order"), "", false, view! { {tools(&query)} {clear} })
    });
    let total = (list.total > 0).then_some(list.total);
    let extra = view! {
        {tools}
        {total.map(|_| view! { <div data-rr-lib-notices="" hidden></div> })}
    };
    let body = place(
        Place {
            title,
            kind: String::new(),
            label: t.s("pp-lib-papers", "Papers").to_owned(),
            line,
            state,
            back,
            prev,
            next,
        },
        extra,
    );
    drawn(frame(Sheet::new("library"), body)).map(|page| {
        page.with_head(Head {
            title: TITLE.to_owned(),
            description: DESCRIPTION.to_owned(),
            path: PATH.to_owned(),
            hidden: true,
            ..Head::default()
        })
    })
}

/// The find box and the order (`FlatTools`): a plain `GET` and links, both replacing the address in the browser.
fn tools(query: &Query) -> impl IntoView + use<> {
    let t = words();
    let now = match query.sort {
        Some("year") => "year",
        Some("title") => "title",
        Some("added") => "kept",
        _ => "changed",
    };
    let label = t.s("pp-lib-order", "Order");
    let orders = [
        ("kept", Some("added"), t.s("pp-lib-sort-kept", "Kept")),
        ("year", Some("year"), t.s("pp-lib-sort-year", "Year")),
        ("title", Some("title"), t.s("pp-lib-sort-title", "Title")),
        ("changed", None, t.s("pp-lib-sort-changed", "Changed")),
    ];
    let choices = orders
        .into_iter()
        .map(|(word, sort, name)| {
            let chosen = word == now;
            let to = Query { sort, ..query.clone() }.at();
            view! {
                <a
                    class="pp-choice-item"
                    href=to
                    data-rr-replace=""
                    data-chosen=chosen.then_some("")
                    aria-current=chosen.then_some("true")
                >
                    <span class="pp-choice-mark" aria-hidden="true"></span>
                    <span class="pp-choice-text">{name}</span>
                </a>
            }
        })
        .collect_view();
    let kept = [
        ("sort", query.sort.map(str::to_owned)),
        ("status", query.status.map(str::to_owned)),
        ("tag", query.tag.clone()),
    ]
    .into_iter()
    .filter_map(|(name, value)| value.map(|value| view! { <input type="hidden" name=name value=value /> }))
    .collect_view();
    view! {
        <div class="pp-lib-tools">
            <form role="search" action=PATH method="get" data-rr-lib-find="">
                {kept}
                <div class="pp-field">
                    <label class="pp-field-label" for="rr-lib-find">{t.s("rr-lib-find", "Find in your library")}</label>
                    <input
                        type="search"
                        id="rr-lib-find"
                        class="pp-field-input"
                        name="q"
                        value=query.q.clone().unwrap_or_default()
                        maxlength="200"
                    />
                </div>
            </form>
            <nav class="pp-choice" data-layout="row" aria-label=label>
                <span class="pp-choice-legend">{label}</span>
                <div class="pp-choice-items">{choices}</div>
            </nav>
        </div>
    }
}
