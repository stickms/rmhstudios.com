//! My reading, /library's sixth drawer (`components/reading/MyReadingView.tsx` and its panels): reading time, and the
//! tabs of highlights, the notebook, the shelves and the year's challenge. The server draws each list; after a change
//! or a new filter `browser/library_reading.rs` asks for the list alone again (`/api/rs/library-reading`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::calc::reading::{Pace, pace, year_gone};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};

const TABS: [&str; 4] = ["highlights", "notebook", "shelves", "challenge"];

pub fn tab_of(address: &Address) -> &'static str {
    let asked = address.query("tab").unwrap_or_default();
    TABS.into_iter().find(|tab| *tab == asked).unwrap_or(TABS[0])
}

#[derive(Deserialize)]
struct Deck {
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    kind: String,
    key: String,
    title: String,
    href: String,
    exact: String,
    note: Option<String>,
    is_public: bool,
    created_at: String,
    #[serde(default)]
    card_decks: Vec<Deck>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Highlights {
    items: Vec<Row>,
    next_cursor: Option<String>,
    #[serde(default)]
    total: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shelved {
    slug: String,
    title: String,
    shelf: String,
    pages: u32,
    finished_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Prefs {
    want_public: bool,
    reading_public: bool,
    read_public: bool,
}

#[derive(Deserialize)]
struct Shelves {
    entries: Vec<Shelved>,
    #[serde(default)]
    prefs: Prefs,
}

#[derive(Deserialize)]
pub struct Goal {
    pub unit: String,
    pub target: u32,
    pub done: u32,
    #[serde(default)]
    pub books: u32,
    #[serde(default)]
    pub pages: u32,
}

#[derive(Deserialize)]
struct Asked {
    goal: Option<Goal>,
}

/// What the page asks for besides the shelves, for a member on My reading.
pub fn member_asks(address: &Address) -> Vec<String> {
    if address.query("view") != Some("reading") {
        return Vec::new();
    }
    match tab_of(address) {
        "highlights" => vec!["/api/reading/highlights".to_owned()],
        "notebook" => vec!["/api/reading/highlights/search?sort=newest".to_owned()],
        "shelves" => vec!["/api/reading/shelves".to_owned()],
        // The goal comes with the shelves of the library.
        _ => Vec::new(),
    }
}

/// The list alone, with the notebook's filters.
pub fn part_asks(address: &Address) -> Vec<String> {
    let mut query = String::new();
    let mut with = |name: &str, value: Option<&str>| {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            query.push(if query.is_empty() { '?' } else { '&' });
            query.push_str(name);
            query.push('=');
            query.push_str(&segment(value));
        }
    };
    with("cursor", address.query("cursor"));
    let path = match tab_of(address) {
        "highlights" => "/api/reading/highlights",
        "shelves" => "/api/reading/shelves",
        "challenge" => "/api/reading/goal",
        _ => {
            for name in ["q", "kind", "hasNote", "visibility", "sort"] {
                with(name, address.query(name));
            }
            "/api/reading/highlights/search"
        }
    };
    vec![[path, &query].concat()]
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let tab = tab_of(address);
    let year: i32 = address.query("year").and_then(|year| year.parse().ok()).unwrap_or(0);
    let goal = (tab == "challenge").then(|| answers.found::<Asked>(0)).flatten().and_then(|a| a.goal);
    let grouped = address.query("group").is_some();
    let filtered = ["q", "kind", "hasNote", "visibility"].iter().any(|name| address.query(name).is_some());
    drawn(panel(tab, answers, 0, goal.as_ref(), year, grouped, filtered))
}

/// The whole drawer. `at` is where the tab's answer is; `member` is false for a signed-out reader.
pub fn section(
    address: &Address,
    answers: &Answers,
    at: usize,
    member: bool,
    goal: Option<&Goal>,
    year: i32,
) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    let tab = tab_of(address);
    let h = use_t("highlights");
    let label = |id: &str| match id {
        "notebook" => h.s("tab-notebook", "Notebook"),
        "shelves" => t.s("tab-shelves", "Shelves"),
        "challenge" => t.s("tab-challenge", "Challenge"),
        _ => t.s("tab-highlights", "Highlights"),
    };
    let tabs = TABS
        .into_iter()
        .map(|id| Tab {
            label: label(id).to_owned(),
            to: ["/library?view=reading&tab=", id].concat(),
            current: id == tab,
        })
        .collect();
    let time = member.then(|| {
        view! { <div class="lbc-time" data-time="" aria-busy="true"></div> }
    });
    let body =
        if member { panel(tab, answers, at, goal, year, false, false).into_any() } else { signed_out(tab).into_any() };
    view! {
        <section class="lbc-reading" data-shelf="reading" data-reading=tab data-year=year.to_string() aria-labelledby="lbc-reading-title">
            <h2 id="lbc-reading-title" class="t-heading">{t.s("my-reading", "My reading")}</h2>
            {time}
            <PageTabs label=t.s("my-reading-tabs", "My reading sections") tabs=tabs />
            {(member && tab == "notebook").then(filters)}
            {body}
            {(member && tab == "notebook").then(selection_bar)}
            {member.then(words)}
        </section>
    }
}

/// What the dialogs and toasts say, for the behaviour.
fn words() -> impl IntoView {
    let t = use_t("highlights");
    let r = use_t("f-reading");
    view! {
        <span
            hidden=""
            data-words=""
            data-failed=r.s("highlight-failed", "Could not save that. Try again.")
            data-save-failed=t.s("save-failed", "Could not save that. Try again.")
            data-remove-title=t.s("remove-title", "Remove this highlight?")
            data-remove-about=t.s("remove-description", "Its note is removed with it.")
            data-remove=t.s("remove", "Remove")
            data-shelf-failed=r.s("shelf-failed", "Could not update the shelf.")
            data-goal-bad=r.s("challenge-bad-target", "Enter a goal of at least 1.")
            data-goal-saved=r.s("challenge-saved", "Goal saved.")
            data-goal-failed=r.s("challenge-failed", "Could not save your goal.")
            data-goal-remove-failed=r.s("challenge-remove-failed", "Could not remove your goal. Try again.")
        ></span>
    }
}

fn signed_out(tab: &str) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    let (glyph, title) = match tab {
        "notebook" => (Icon::NotebookPen, use_t("highlights").s("signed-out-title", "Sign in to open your notebook")),
        "shelves" => (Icon::BookMarked, t.s("shelves-signed-out", "Sign in to keep shelves")),
        "challenge" => (Icon::Target, t.s("challenge-signed-out", "Sign in to set a reading goal")),
        _ => (Icon::Highlighter, t.s("highlights-signed-out-title", "Sign in to see your highlights")),
    };
    let back = match tab {
        "highlights" => "%2Flibrary%3Fview%3Dreading".to_owned(),
        _ => ["%2Flibrary%3Fview%3Dreading%26tab%3D", tab].concat(),
    };
    nothing(
        glyph,
        title,
        None,
        view! {
            <a href=["/login?callbackURL=", &back].concat() data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default)>
                {use_t("common").s("sign-in", "Sign in")}
            </a>
        },
    )
}

/// A list with nothing in it, at a list's size, with the way to begin.
fn nothing(glyph: Icon, title: &'static str, hint: Option<&'static str>, way: impl IntoView) -> impl IntoView {
    view! {
        <div data-slot="empty-state" class="lbc-nothing">
            {icon(glyph, "")}
            <p class="t-title">{title}</p>
            {hint.map(|hint| view! { <p class="t-body">{hint}</p> })}
            {way}
        </div>
    }
}

fn to_books() -> impl IntoView {
    view! {
        <a href="/library?view=books" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default)>
            {use_t("f-reading").s("open-library", "Open the library")}
        </a>
    }
}

fn panel(
    tab: &str,
    answers: &Answers,
    at: usize,
    goal: Option<&Goal>,
    year: i32,
    grouped: bool,
    filtered: bool,
) -> impl IntoView + use<> {
    let inside = match tab {
        "shelves" => answers.found::<Shelves>(at).map(|shelves| self::shelves(&shelves).into_any()),
        "challenge" => Some(challenge(goal, year).into_any()),
        "notebook" => answers.found::<Highlights>(at).map(|found| notebook(found, grouped, filtered).into_any()),
        _ => answers.found::<Highlights>(at).map(|found| highlights(found).into_any()),
    };
    // An answer that did not come says so and offers to ask again.
    let inside = inside.unwrap_or_else(|| {
        let t = use_t("highlights");
        view! {
            <div class="lbc-nothing" role="status">
                <p class="t-title">{t.s("load-failed", "Could not load your highlights")}</p>
                <button type="button" data-do="again" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>{t.s("retry", "Try again")}</button>
            </div>
        }
        .into_any()
    });
    view! { <div data-panel="">{inside}</div> }
}

fn icon_button(act: &'static str, glyph: Icon, label: &'static str) -> impl IntoView {
    view! {
        <button type="button" data-do=act data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::IconSm) aria-label=label title=label>
            {icon(glyph, "size-4")}
        </button>
    }
}

fn more(cursor: Option<String>, label: &'static str) -> impl IntoView {
    cursor.map(|cursor| {
        view! {
            <div class="lbc-more">
                <button type="button" data-do="more" data-cursor=cursor data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{label}</button>
            </div>
        }
    })
}

fn decks(row: &Row) -> Option<impl IntoView + use<>> {
    let t = use_t("highlight-cards");
    (!row.card_decks.is_empty()).then(|| {
        let names: Vec<&str> = row.card_decks.iter().map(|deck| deck.title.as_str()).collect();
        view! { <span>{t.s("in-deck", "In")} " " <bdi>{names.join(", ")}</bdi></span> }
    })
}

fn seen_by(t: T, public: bool) -> impl IntoView {
    let (glyph, text) =
        if public { (Icon::Globe, t.s("public", "Public")) } else { (Icon::Lock, t.s("private", "Private")) };
    view! { <span class="lbc-seen">{icon(glyph, "size-3.5")} {text}</span> }
}

fn highlights(found: Highlights) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    if found.items.is_empty() {
        return nothing(
            Icon::Highlighter,
            t.s("no-highlights", "No highlights yet"),
            Some(t.s(
                "no-highlights-hint",
                "Select text in a blog post, news article or library book to highlight it or add a note.",
            )),
            to_books(),
        )
        .into_any();
    }
    let card = use_t("highlight-cards").s("make-card", "Make a card");
    let kind = |kind: &str| match kind {
        "blog" => t.s("kind-blog", "Blog"),
        "news" => t.s("kind-news", "News"),
        _ => t.s("kind-library", "Library"),
    };
    let rows = found
        .items
        .into_iter()
        .map(|row| {
            let in_decks = decks(&row);
            view! {
                <li class="lbc-mine" data-id=row.id.clone() data-exact=row.exact.clone() data-note=row.note.clone() data-title=row.title.clone()>
                    <div>
                        <p class="t-label">{kind(&row.kind)}</p>
                        <a href=row.href.clone()>{row.title.clone()}</a>
                        <blockquote>{["“", &row.exact, "”"].concat()}</blockquote>
                        {row.note.clone().map(|note| view! { <p class="t-body text-site-text-muted">{note}</p> })}
                        <p class="t-meta">{seen_by(t, row.is_public)} {in_decks}</p>
                    </div>
                    <div class="lbc-acts">
                        {icon_button("card", Icon::Layers, card)}
                        {icon_button("forget", Icon::Trash2, t.s("remove-highlight", "Remove highlight"))}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <ul class="lbc-marks">{rows}</ul>
        {more(found.next_cursor, t.s("load-more", "Load more"))}
    }
    .into_any()
}

fn filters() -> impl IntoView {
    let t = use_t("highlights");
    let select = |name: &'static str, label: &'static str, choices: Vec<(&'static str, &'static str)>| {
        view! {
            <span class="relative block" data-slot="select-control">
                <select data-slot="select" name=name aria-label=label class=super::library::INPUT>
                    {choices.into_iter().map(|(value, text)| view! { <option value=value>{text}</option> }).collect_view()}
                </select>
            </span>
        }
    };
    let search = t.s("search-label", "Search highlights and notes");
    view! {
        <form class="lbc-filters" data-filters="">
            <input type="search" name="q" data-slot="input" class=super::library::INPUT maxlength="200" autocomplete="off" aria-label=search placeholder=t.s("search-placeholder", "Search highlights and notes") />
            {select("kind", t.s("filter-kind", "Document type"), vec![
                ("", t.s("kind-all", "All documents")),
                ("blog", t.s("kind-logs", "Logs")),
                ("news", t.s("kind-news", "News")),
                ("library", t.s("kind-library", "Library")),
            ])}
            {select("hasNote", t.s("filter-note", "Notes"), vec![
                ("", t.s("note-any", "With or without note")),
                ("true", t.s("note-with", "With a note")),
            ])}
            {select("visibility", t.s("filter-visibility", "Visibility"), vec![
                ("", t.s("visibility-any", "Public or private")),
                ("public", t.s("visibility-public", "Public")),
                ("private", t.s("visibility-private", "Private")),
            ])}
            {select("sort", t.s("sort-label", "Sort"), vec![
                ("newest", t.s("sort-newest", "Newest first")),
                ("oldest", t.s("sort-oldest", "Oldest first")),
                ("document", t.s("sort-document", "By document")),
            ])}
            <label class="lbc-check"><input type="checkbox" data-slot="checkbox" name="group" /> {t.s("group-by-document", "Group by document")}</label>
        </form>
    }
}

fn selection_bar() -> impl IntoView {
    let ui = use_t("c-ui");
    let t = use_t("highlights");
    let button = |act: &'static str, glyph: Icon, text: &'static str| {
        view! { <button type="button" data-do=act data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{icon(glyph, "size-4")} {text}</button> }
    };
    view! {
        <div class="lbc-chosen surface-overlay" data-chosen="" hidden="" role="group" aria-label=ui.s("selection-actions", "Selection actions")>
            <span aria-live="polite" data-count=""></span>
            {button("all", Icon::Check, ui.s("select-all", "Select all"))}
            {button("export-chosen", Icon::Download, t.s("export-selected-action", "Export selected"))}
            {button("cards", Icon::Layers, use_t("highlight-cards").s("make-cards", "Make cards"))}
            {icon_button("none", Icon::X, ui.s("clear-selection", "Clear selection"))}
        </div>
    }
}

fn notebook(found: Highlights, grouped: bool, filtered: bool) -> impl IntoView + use<> {
    let t = use_t("highlights");
    if found.items.is_empty() {
        return if filtered {
            nothing(
                Icon::Search,
                t.s("no-matches", "No highlights match"),
                Some(t.s("no-matches-hint", "Try a different word or clear a filter.")),
                view! { <button type="button" data-do="unfilter" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>{use_t("library").s("clear-search", "Clear search")}</button> },
            )
            .into_any()
        } else {
            nothing(
                Icon::NotebookPen,
                t.s("empty-title", "No highlights yet"),
                Some(t.s(
                    "empty-hint",
                    "Select text in a log, news article or library book to highlight it or add a note.",
                )),
                to_books(),
            )
            .into_any()
        };
    }
    let count = t.count("result-count", "{{count}} highlight", "{{count}} highlights", found.total).into_owned();
    let list = if grouped {
        // One section per document, in the order first seen.
        let mut groups: Vec<(String, Vec<Row>)> = Vec::new();
        for row in found.items {
            let id = [row.kind.as_str(), ":", &row.key].concat();
            match groups.iter_mut().find(|(key, _)| *key == id) {
                Some((_, rows)) => rows.push(row),
                None => groups.push((id, vec![row])),
            }
        }
        groups
            .into_iter()
            .map(|(id, rows)| {
                let first = &rows[0];
                let kind = match first.kind.as_str() {
                    "blog" => t.s("kind-logs", "Logs"),
                    "news" => t.s("kind-news", "News"),
                    _ => t.s("kind-library", "Library"),
                };
                let count =
                    t.count("group-count", "{{count}} highlight", "{{count}} highlights", rows.len()).into_owned();
                view! {
                    <section class="lbc-group-of" data-group=id>
                        <header>
                            <h3 class="t-heading"><a href=first.href.clone()>{first.title.clone()}</a></h3>
                            <span class="t-meta">{kind} " · " <span data-group-count="">{count}</span></span>
                        </header>
                        <ul class="lbc-marks">{rows.into_iter().map(note_row).collect_view()}</ul>
                    </section>
                }
            })
            .collect_view()
            .into_any()
    } else {
        view! { <ul class="lbc-marks">{found.items.into_iter().map(note_row).collect_view()}</ul> }.into_any()
    };
    view! {
        <div class="lbc-results">
            <p class="t-meta" role="status" data-total=found.total.to_string()>{count}</p>
            <button type="button" data-do="export" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm)>
                {icon(Icon::Download, "size-4")}
                {t.s("export", "Export")}
            </button>
        </div>
        <div data-list="">{list}</div>
        {more(found.next_cursor, t.s("load-more", "Load more"))}
    }
    .into_any()
}

fn note_row(row: Row) -> impl IntoView {
    let t = use_t("highlights");
    let short: String = match row.exact.char_indices().nth(80) {
        Some((at, _)) => [&row.exact[..at], "…"].concat(),
        None => row.exact.clone(),
    };
    let date = Moment::read(&row.created_at).map(|at| at.day(Day::Medium));
    let in_decks = decks(&row);
    let note = row.note.clone().unwrap_or_default();
    view! {
        <li class="lbc-mine lbc-noted" data-id=row.id.clone() data-exact=row.exact.clone() data-note=row.note.clone() data-title=row.title.clone() data-url=row.href.clone()>
            <input type="checkbox" data-slot="checkbox" data-pick="" aria-label=t.with("select-highlight", "Select highlight: {{quote}}", &[("quote", &short)]) />
            <div>
                <blockquote>{row.exact.clone()}</blockquote>
                <p class="t-body text-site-text-muted whitespace-pre-line" data-shown="" hidden=note.is_empty().then_some("")>{note.clone()}</p>
                <form class="lbc-edit" data-edit="" hidden="">
                    <textarea data-slot="textarea" rows="3" maxlength="2000" aria-label=t.s("note-label", "Note") placeholder=t.s("note-placeholder", "Your thoughts (optional)")>{note}</textarea>
                    <div>
                        <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{t.s("save-note", "Save note")}</button>
                        <button type="button" data-do="unedit" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{t.s("cancel", "Cancel")}</button>
                    </div>
                </form>
                <p class="t-meta">{seen_by(t, row.is_public)} <time datetime=row.created_at.clone()>{date}</time> {in_decks}</p>
            </div>
            <div class="lbc-acts">
                {icon_button("cite", Icon::Quote, t.s("copy-citation", "Copy as citation"))}
                {icon_button("card", Icon::Layers, use_t("highlight-cards").s("make-card", "Make a card"))}
                {icon_button("edit", Icon::Pencil, t.s("edit-note", "Edit note"))}
                {icon_button("remove", Icon::Trash2, t.s("remove-highlight", "Remove highlight"))}
            </div>
        </li>
    }
}

fn shelf_name(t: T, shelf: &str) -> &'static str {
    match shelf {
        "want" => t.s("shelf-want", "Want to read"),
        "reading" => t.s("shelf-reading", "Reading"),
        _ => t.s("shelf-read", "Read"),
    }
}

const SHELVES: [&str; 3] = ["want", "reading", "read"];

fn shelves(found: &Shelves) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    if found.entries.is_empty() {
        return nothing(
            Icon::BookMarked,
            t.s("shelves-empty", "Your shelves are empty"),
            Some(t.s("shelves-empty-hint", "Open a book in the library and use its Shelf menu to add it here.")),
            to_books(),
        )
        .into_any();
    }
    let all = SHELVES
        .into_iter()
        .map(|shelf| {
            let books: Vec<&Shelved> = found.entries.iter().filter(|book| book.shelf == shelf).collect();
            let public = match shelf {
                "want" => found.prefs.want_public,
                "reading" => found.prefs.reading_public,
                _ => found.prefs.read_public,
            };
            let name = shelf_name(t, shelf);
            let rows = books
                .iter()
                .map(|book| {
                    let finished = book.finished_at.as_deref().and_then(Moment::read).map(|at| at.day(Day::Medium));
                    view! {
                        <li data-slug=book.slug.clone() data-title=book.title.clone() data-pages=book.pages.to_string() data-was=shelf>
                            <a href=["/library/", &book.slug].concat()>{book.title.clone()}</a>
                            {finished.map(|date| view! { <span class="t-meta">{date}</span> })}
                            <span class="relative block" data-slot="select-control">
                                <select data-slot="select" data-move="" class=super::library::INPUT aria-label=t.with("move-shelf", "Move {{title}} to another shelf", &[("title", &book.title)])>
                                    {SHELVES.map(|to| view! { <option value=to selected=(to == shelf).then_some("")>{shelf_name(t, to)}</option> }).collect_view()}
                                </select>
                            </span>
                            <button type="button" data-do="unshelve" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{t.s("remove-from-shelf", "Remove")}</button>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <section class="lbc-shelf" aria-label=name>
                    <header>
                        <h3 class="t-heading">{name} " (" {books.len()} ")"</h3>
                        <button type="button" role="switch" data-do="public" data-shelf-pref=[shelf, "Public"].concat() aria-checked=if public { "true" } else { "false" } data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)
                            aria-label=t.with("shelf-public-toggle", "Show the {{shelf}} shelf on your profile", &[("shelf", &name)])>
                            {icon(if public { Icon::Globe } else { Icon::Lock }, "size-4")}
                            {if public { t.s("shelf-public", "Public on your profile") } else { t.s("shelf-private", "Private") }}
                        </button>
                    </header>
                    {books.is_empty().then(|| view! { <p class="t-body text-site-text-muted">{t.s("shelf-none", "Nothing here yet.")}</p> })}
                    <ul>{rows}</ul>
                </section>
            }
        })
        .collect_view();
    all.into_any()
}

/// Milliseconds since 1970, for the pace.
fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

fn challenge(goal: Option<&Goal>, year: i32) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    let heading = t.with("challenge-heading", "{{year}} reading challenge", &[("year", &year)]);
    let unit = |unit: &str| if unit == "books" { t.s("unit-books", "books") } else { t.s("unit-pages", "pages") };
    let chosen = goal.map_or("books", |goal| goal.unit.as_str()).to_owned();
    let progress = goal.map(|goal| {
        let name = unit(&goal.unit);
        let line = t
            .with("challenge-progress", "{{done}} of {{target}} {{unit}}", &[("done", &goal.done), ("target", &goal.target), ("unit", &name)])
            .into_owned();
        let percent = (u64::from(goal.done) * 100 / u64::from(goal.target.max(1))).min(100);
        let (share, left) = year_gone(i64::from(year), now());
        let number = |n: f64| if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.1}") };
        let pace = match pace(goal.done, goal.target, share) {
            Pace::Done => t.s("pace-done", "Goal reached. Well read.").to_owned(),
            Pace::Ahead(n) => t.with("pace-ahead", "{{n}} {{unit}} ahead of pace", &[("n", &number(n)), ("unit", &name)]).into_owned(),
            Pace::Behind(n) => t.with("pace-behind", "{{n}} {{unit}} behind pace", &[("n", &number(n)), ("unit", &name)]).into_owned(),
            Pace::OnTrack => t.s("pace-on-track", "Right on pace").to_owned(),
        };
        let days = t.count("days-left", "{{count}} day left", "{{count}} days left", left as usize).into_owned();
        view! {
            <div data-progress="">
                <p class="lbc-count">{line.clone()}</p>
                <div class="lbc-ruler" role="progressbar" aria-valuemin="0" aria-valuemax=goal.target aria-valuenow=goal.done.min(goal.target) aria-label=line>
                    <i style=["width:", &percent.to_string(), "%"].concat()></i>
                </div>
                <p class="t-body">{pace} " · " {days}</p>
                <p class="t-body text-site-text-muted">{t.with("challenge-totals", "{{books}} finished · {{pages}} pages", &[("books", &goal.books), ("pages", &goal.pages)])}</p>
                <div class="lbc-manage">
                    <button type="button" data-do="goal-edit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{t.s("challenge-edit", "Change goal")}</button>
                    <button type="button" data-do="goal-remove" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{t.s("challenge-remove", "Remove goal")}</button>
                </div>
            </div>
        }
    });
    let save =
        if goal.is_some() { t.s("challenge-update", "Update goal") } else { t.s("challenge-start", "Start challenge") };
    let name = heading.to_string();
    view! {
        <section class="lbc-year" aria-label=name>
            <h3 class="t-title">{heading}</h3>
            {progress}
            <form data-goal="" novalidate="" hidden=goal.is_some().then_some("")>
                <label>
                    {t.s("challenge-target", "I want to read")}
                    <input type="number" name="target" inputmode="numeric" min="1" max="100000" data-slot="input" class=super::library::INPUT
                        value=goal.map(|goal| goal.target.to_string()) placeholder=if chosen == "books" { "12" } else { "3000" } />
                </label>
                <span class="relative block" data-slot="select-control">
                    <select data-slot="select" name="unit" class=super::library::INPUT aria-label=t.s("challenge-unit", "Goal unit")>
                        <option value="books" selected=(chosen == "books").then_some("")>{unit("books")}</option>
                        <option value="pages" selected=(chosen == "pages").then_some("")>{unit("pages")}</option>
                    </select>
                </span>
                <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default)>{save}</button>
                {goal.map(|_| view! { <button type="button" data-do="goal-cancel" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Default)>{t.s("cancel", "Cancel")}</button> })}
                <p class="t-body text-site-text-muted">{t.s("challenge-how", "Books count when you finish them in the reader or move them to your Read shelf.")}</p>
            </form>
        </section>
    }
}
