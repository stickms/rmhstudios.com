//! RMH Research (`app/routes/rmh-research*`, `components/rmh-research/`): every page is a sheet of paper on the room's
//! ground, drawn whole here so that it reads with no script and no WebGL. The site's frame is not on it (`bare`); its
//! sheets are React's (room.css, silo.css, paper.css; `scripts/web-rs/bridge.ts` names them) and each page adds its own
//! with `sheet`. What the browser adds is `browser/research/`, fetched for these pages alone.
//!
//! A page: an entry of `PAGES` made from [`BASE`], a `draw` that ends in [`frame`], and its parts from [`kit`].

use leptos::prelude::*;

use super::{PAGE, Page};
use crate::address::href;
use crate::calc::research::{SECTIONS, section_of};
use crate::i18n::{T, use_t};
use crate::viewer::use_user;

pub mod cite;
pub mod fields;
pub mod home;
pub mod kit;
pub mod leak;
pub mod library;
pub mod library_notices;
pub mod method;
pub mod optimization;
pub mod paper;
pub mod paper_parts;
pub mod place;
pub mod psychology;
mod psychology_data;
pub mod read;
pub mod register;
pub mod reports;
pub mod researcher;
pub mod rindex_panel;
pub mod search;
pub mod sources;
pub mod topics;
pub mod works;

pub mod types;

/// The sheets a page adds to the four every page has: React's own for that page.
pub const SHEET_HOME: &str = include_str!("../../../sheets/research.css");

pub const NS: &str = "c-rmh-research";

/// What every Research page is. An entry adds its path, title, description, `draw` and what it asks.
pub const BASE: Page = Page {
    route: "/rmh-research",
    bare: true,
    // Its search field, its words for Light and Motion, its copies and what was held lately work for every reader.
    script: true,
    parts: &["research"],
    ..PAGE
};

/// The words of these pages.
pub fn words() -> T {
    use_t(NS)
}

/// What a sheet was, for the reader's "Lately" (`paper/lately.ts`). Only leaves are kept.
#[derive(Clone, Default)]
pub struct Held {
    pub kind: String,
    pub title: String,
    pub meta: String,
}

#[derive(Clone, Default)]
pub struct Sheet {
    /// The page's key (`page-keys.ts`): `home`, `search`, `paper`, `authors`, `fields`, `library`, `status`, …
    pub key: &'static str,
    /// A table or a reader wider than the usual sheet is `paper.css`'s business, by the key.
    pub held: Option<Held>,
}

impl Sheet {
    pub fn new(key: &'static str) -> Self {
        Sheet { key, held: None }
    }
}

/// The page: the skip link and the sheet with its head and foot around `page`. `home` has no sheet: it is the room's
/// own document.
pub fn frame(sheet: Sheet, page: impl IntoView + 'static) -> impl IntoView {
    let t = words();
    let home = sheet.key == "home";
    let held = sheet.held.unwrap_or_default();
    let key = sheet.key;
    let body = if home {
        page.into_any()
    } else {
        view! {
            <div class="rr-paper">
                {head(t, key)}
                <a class="rr-paper-tab" href="/rmh-research" data-rr-noprint="">
                    <span class="pp-vh">{t.s("pp-sheet-home", "Home")}</span>
                </a>
                <div class="rr-paper-page">{page}</div>
                {foot(t, key)}
                <span class="rr-paper-veil" aria-hidden="true"></span>
            </div>
        }
        .into_any()
    };
    // A member's papers kept in this browser go into the account on any of these pages (`browser/research/library.rs`).
    let member = use_user().map(|_| {
        (
            t.s("rr-keep-merged", "Kept. The papers from this browser are in your library now."),
            t.s("rr-keep-merge-some", "Some papers stayed in this browser. They are tried again on your next visit."),
        )
    });
    view! {
        // The room's ground, the sheet held in it (`data-room="flat"`: the document is the page).
        <div
            class="rr"
            data-rr-page=key
            data-room-phase=if home { "room" } else { "held" }
            data-room="flat"
            data-rr-kind=held.kind
            data-rr-title=held.title
            data-rr-meta=held.meta
            data-rr-member=member.map(|_| "")
            data-rr-merged=member.map(|m| m.0)
            data-rr-some=member.map(|m| m.1)
        >
            <a class="rr-skip" href="#main">{t.s("skip-to-content", "Skip to content")}</a>
            <main id="main" class="rr-main" tabindex="-1">{body}</main>
        </div>
    }
}

/// The head's one line: the lobby, and the search field (none on a page with its own).
fn head(t: T, key: &'static str) -> impl IntoView {
    view! {
        <header class="pp-head" data-rr-noprint="">
            <a href="/rmh-research" class="pp-head-section">{t.s("lk-crumb-home", "RMH Research")}</a>
            {(!matches!(key, "search" | "authors")).then(|| kit::ask(kit::Ask::head()))}
        </header>
    }
}

fn section_name(t: T, id: &str) -> &'static str {
    match id {
        "search" => t.s("rr-nav-search", "Search"),
        "fields" => t.s("rr-nav-fields", "Fields"),
        "register" => t.s("pp-nav-register", "Researchers"),
        "reports" => t.s("pp-nav-reports", "Reports"),
        "reader" => t.s("pp-nav-reader", "Free to read"),
        _ => t.s("rr-nav-library", "Library"),
    }
}

/// Light and Motion are words that say the setting in force (the stylesheet shows the one that is on); a plain press
/// flips it (`browser/research`), and the link is what a modified press or a page with no script follows.
pub fn prefs(t: T) -> impl IntoView {
    let settings = t.s("rr-head-settings", "Settings");
    view! {
        <a class="pp-word" href="/settings/appearance" data-rr-flip="light">
            <span class="pp-vh">{settings}", "</span>
            <span class="pp-word-k">{t.s("rr-head-light", "Light")}"\u{a0}"</span>
            <span class="pp-word-state pp-when-day">{t.s("rr-head-day", "Day")}</span>
            <span class="pp-word-state pp-when-night">{t.s("rr-head-night", "Night")}</span>
        </a>
        <a class="pp-word" href="/settings/appearance" data-rr-flip="motion">
            <span class="pp-vh">{settings}", "</span>
            <span class="pp-word-k">{t.s("rr-head-motion", "Motion")}"\u{a0}"</span>
            <span class="pp-word-state pp-when-moving">{t.s("rr-head-moving", "Moving")}</span>
            <span class="pp-word-state pp-when-still">{t.s("rr-head-still", "Still")}</span>
        </a>
    }
}

/// Sign in as a word, or Account once signed in.
fn account(t: T) -> impl IntoView {
    match use_user() {
        Some(_) => view! { <a class="pp-word" href="/settings">{t.s("rr-silo-account", "Account")}</a> }.into_any(),
        None => {
            let path = use_context::<crate::address::Address>().map(|a| a.path.to_string()).unwrap_or_default();
            let to = href("/login", &[("callbackURL", Some(&path))]);
            view! { <a class="pp-word" href=to>{t.s("rr-sign-in", "Sign in")}</a> }.into_any()
        }
    }
}

/// The sheet's foot: the sheets held lately (the browser fills them in), the six places with Light, Motion and the
/// account, and the sources with the notices their terms ask for.
fn foot(t: T, key: &'static str) -> impl IntoView {
    let current = section_of(key);
    view! {
        <footer class="pp-foot" data-rr-noprint="">
            <div class="pp-foot-block pp-foot-block--first">
                <div class="pp-foot-onward"><span class="pp-foot-first" data-rr-first=""></span></div>
            </div>
            <nav class="pp-foot-block" aria-labelledby="pp-foot-lately" data-rr-lately="" hidden>
                <h2 class="pp-foot-label" id="pp-foot-lately">{t.s("pp-silo-lately", "Lately")}</h2>
                <ul class="pp-foot-list"></ul>
            </nav>
            <div class="pp-foot-block">
                <h2 class="pp-foot-label" id="pp-foot-home">{t.s("pp-foot-home", "Home")}</h2>
                <div>
                    <nav aria-labelledby="pp-foot-home">
                        <ul class="pp-foot-list pp-foot-sections">
                            {SECTIONS
                                .iter()
                                .map(|(id, to)| {
                                    let here = (current == Some(*id)).then_some("page");
                                    view! { <li><a href=*to aria-current=here>{section_name(t, id)}</a></li> }
                                })
                                .collect_view()}
                        </ul>
                    </nav>
                    <div class="pp-foot-own">
                        {prefs(t)}
                        {account(t)}
                        <a class="pp-word" href="/">{t.s("rr-silo-studio", "RMH Studios")}</a>
                    </div>
                </div>
            </div>
            <div class="pp-foot-block">
                <h2 class="pp-foot-label">{t.s("rr-foot-sources", "Sources")}</h2>
                <div class="pp-foot-sources">
                    <p>{data_line(t)}</p>
                    {kit::required_credits(true, true)}
                    <div class="pp-foot-small">
                        <a href="/rmh-research/sources">{t.s("pp-foot-sources-credits", "Sources and credits")}</a>
                        <span>"© RMH Studios"</span>
                    </div>
                </div>
            </div>
        </footer>
    }
}

pub fn data_line(t: T) -> &'static str {
    t.s(
        "rr-foot-data-2",
        "Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.",
    )
}
