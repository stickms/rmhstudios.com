//! /rmh-research: the lobby as a document (`silo/SiloHome.tsx`): the name, the search field, the five places, the
//! papers cited most lately, the sheets held lately, the words painted on the room's wall and the sources' notices.

use leptos::prelude::*;
use serde::Deserialize;

use super::types::Work;
use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::calc::research::{SECTIONS, paper_href};
use crate::i18n::T;
use crate::layout::{Waiting, early};
use crate::pages::{Answers, Drawn, drawn};
use crate::viewer::use_user;

/// As many as hang in the lobby.
const PAPERS: usize = 12;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pulse {
    results: Vec<Work>,
    mode: String,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/research/pulse".to_owned()]
}

/// "A. Author, B. Author et al., 2024, Venue".
pub fn byline(t: T, work: &Work) -> String {
    let names: Vec<&str> = work.authors.iter().map(|a| a.name.trim()).filter(|n| !n.is_empty()).collect();
    let mut who = names.iter().take(2).copied().collect::<Vec<_>>().join(", ");
    if !who.is_empty() && (work.more_authors || names.len() > 2) {
        who = [&who, " ", t.s("rr-et-al", "et al.")].concat();
    }
    let year = work.year.map(|y| y.to_string()).unwrap_or_default();
    [who.as_str(), &year, work.venue.as_deref().unwrap_or_default().trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A sheet of the wall as a row.
fn face(to: String, title: String, kind: String, meta: String, note: String) -> impl IntoView {
    view! {
        <li class="pp-home-sheet">
            <a class="pp-home-face" href=to>
                <bdi dir="auto" class="pp-home-title">{title}</bdi>
                <span class="pp-home-typed">
                    <span class="pp-home-kind">{kind}</span>
                    {(!meta.is_empty()).then(|| view! { <bdi dir="auto" class="pp-home-meta">{meta}</bdi> })}
                    {(!note.is_empty()).then(|| view! { <bdi dir="auto" class="pp-home-note">{note}</bdi> })}
                </span>
            </a>
        </li>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let pulse: Pulse = if early() { Pulse::default() } else { answers.found(0)? };
    let name = t.s("lk-crumb-home", "RMH Research");
    // The five places: the sections but the search, with each one's line.
    let places = SECTIONS.iter().filter(|(id, _)| *id != "search").map(|(id, to)| {
        let (title, line) = match *id {
            "fields" => (t.s("rr-nav-fields", "Fields"), t.s("rr-fl-h1", "26 fields in four domains")),
            "register" => (
                t.s("pp-nav-register", "Researchers"),
                t.s("pp-silo-line-register", "People and how far their work travelled"),
            ),
            "reports" => (
                t.s("pp-nav-reports", "Reports"),
                t.s("pp-pl-reports-line", "Three reports, and the sources they stand on"),
            ),
            "reader" => (t.s("pp-nav-reader", "Free to read"), t.s("pp-silo-line-reader", "Papers you can read here")),
            _ => (t.s("rr-nav-library", "Library"), t.s("rr-silo-line-library", "The papers you keep")),
        };
        face((*to).to_owned(), title.to_owned(), String::new(), String::new(), line.to_owned())
    });
    let mut seen: Vec<&str> = Vec::new();
    // 'top' is a pulse that could not be fetched: it is empty.
    let rows: Vec<&Work> = pulse.results.iter().filter(|_| pulse.mode != "top").collect();
    let papers: Vec<_> = rows
        .into_iter()
        .filter_map(|work| {
            let to = paper_href(&work.id, work.locations.landing_url.as_deref())?;
            (!seen.contains(&work.id.as_str()) || work.id.is_empty()).then_some(())?;
            seen.push(&work.id);
            let title = match work.title.trim() {
                "" => t.s("rr-untitled", "Untitled").to_owned(),
                title => title.to_owned(),
            };
            let note = work.field.as_ref().map(|f| kit::field_name(t, f.id, &f.name)).unwrap_or_default();
            Some(face(to, title, t.s("rr-kind-paper", "Paper").to_owned(), byline(t, work), note))
        })
        .take(PAPERS)
        .collect();
    let account = match use_user() {
        Some(_) => (t.s("rr-silo-account", "Account"), "/settings"),
        None => (t.s("rr-sign-in", "Sign in"), "/login?callbackURL=%2Frmh-research"),
    };
    let waiting = early();
    let cited = (waiting || !papers.is_empty()).then(|| {
        view! {
            <section class="pp-part pp-home-sec" aria-labelledby="search-h">
                <div class="pp-home-sechead">
                    <h2 id="search-h" class="pp-home-secname">{t.s("pp-pl-lobby-cited", "Most cited lately")}</h2>
                </div>
                <div class="pp-part-body">
                    {if waiting {
                        view! { <Waiting count=4 height="5rem" /> }.into_any()
                    } else {
                        view! { <ul class="pp-rows pp-home-list">{papers}</ul> }.into_any()
                    }}
                </div>
            </section>
        }
    });
    drawn(frame(
        Sheet::new("home"),
        view! {
            <div class="silo" data-mode="flat">
                <div class="silo-page pp-body">
                    <header class="pp-record pp-home-record">
                        <h1 class="pp-title pp-home-name" tabindex="-1">{name}</h1>
                    </header>
                    <div role="none" class="pp-home-ask">
                        {kit::ask(kit::Ask {
                            label: Some(t.s("pp-silo-ask", "Search papers and researchers")),
                            ..kit::Ask::page(String::new())
                        })}
                    </div>
                    <nav class="pp-part pp-home-sec" aria-label=name>
                        <div class="pp-part-body">
                            <ul class="pp-rows pp-home-list">{places.collect_view()}</ul>
                        </div>
                    </nav>
                    {cited}
                    <nav class="pp-part pp-home-sec pp-home-lately" aria-labelledby="pp-home-lately-h" data-rr-lately="rows" hidden>
                        <div class="pp-home-sechead">
                            <h2 id="pp-home-lately-h" class="pp-home-secname">{t.s("pp-silo-lately", "Lately")}</h2>
                        </div>
                        <div class="pp-part-body"><ul class="pp-rows pp-home-list"></ul></div>
                    </nav>
                    <nav class="pp-home-own" aria-label=t.s("rr-silo-own", "Settings and account")>
                        <ul>
                            <li>
                                <a class="pp-act pp-home-word" href="/settings/appearance" data-rr-flip="light">
                                    {t.s("rr-head-light", "Light")}" "
                                    <span class="pp-when-day">{t.s("rr-head-day", "Day")}</span>
                                    <span class="pp-when-night">{t.s("rr-head-night", "Night")}</span>
                                </a>
                            </li>
                            <li>
                                <a class="pp-act pp-home-word" href="/settings/appearance" data-rr-flip="motion">
                                    {t.s("rr-head-motion", "Motion")}" "
                                    <span class="pp-when-moving">{t.s("rr-head-moving", "Moving")}</span>
                                    <span class="pp-when-still">{t.s("rr-head-still", "Still")}</span>
                                </a>
                            </li>
                            <li><a class="pp-act pp-home-word" href=account.1>{account.0}</a></li>
                            <li><a class="pp-act pp-home-word" href="/">{t.s("rr-silo-studio", "RMH Studios")}</a></li>
                        </ul>
                    </nav>
                    <div class="pp-home-notes">
                        <p>{super::data_line(t)}</p>
                        {kit::required_credits(true, true)}
                        <p>
                            <a href="/rmh-research/sources#credits">
                                {t.s("pp-foot-sources-credits", "Sources and credits")}
                            </a>
                        </p>
                    </div>
                </div>
            </div>
        },
    ))
}
