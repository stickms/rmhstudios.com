//! /library (`app/routes/_site/library/index.tsx`), drawn as a card catalogue: a bank of drawer fronts, the card on
//! top (what a member was reading, at size), and the shelves as open drawers of catalogue cards. Searching, the drawers
//! and a member's collections and playlists work in `browser/library.rs`. React draws what needs its own machinery: My
//! reading, adding a book (the file is read by pdf.js) and everything an admin manages.

use leptos::prelude::*;
use serde::Deserialize;

use super::library_reading::{self, Goal};
use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::ui::ad;
use crate::ui::button::{Size, Variant};
use crate::ui::feed::sized;
use crate::viewer::{User, use_user};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Uploader {
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Book {
    /// None for a book not yet moved to storage: it cannot be managed.
    id: Option<String>,
    hidden: bool,
    reported: bool,
    slug: String,
    title: String,
    description: String,
    pages: u32,
    format: String,
    cover_url: Option<String>,
    hue: u16,
    uploaded_by: Option<Uploader>,
    curated: bool,
    created_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entry {
    slug: String,
    title: String,
    date: String,
    description: Option<String>,
    tags: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Collection {
    id: String,
    title: String,
    description: String,
    official: bool,
    owner: Option<Uploader>,
    cover_url: Option<String>,
    books: Vec<Book>,
    can_edit: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Album {
    id: String,
    title: String,
    cover: String,
    prints: Vec<String>,
    words: String,
    images: u32,
    videos: u32,
    total: u32,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Playlist {
    id: String,
    name: String,
    item_count: u32,
    role: String,
    kind: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Continued {
    slug: String,
    title: String,
    cover_url: Option<String>,
    hue: u16,
    percent: f64,
    updated_at: i64,
}

#[derive(Deserialize)]
struct Reading {
    books: Vec<Continued>,
    goal: Option<Goal>,
    year: i32,
}

#[derive(Deserialize, Default)]
pub struct Front {
    books: Vec<Book>,
    posts: Vec<Entry>,
    collections: Vec<Collection>,
    albums: Vec<Album>,
    playlists: Option<Vec<Playlist>>,
    reading: Option<Reading>,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/library/front".to_owned()]
}

/// The drawer `?view=` names, retired names included.
fn view_of(asked: Option<&str>) -> &'static str {
    match asked {
        Some("books" | "collections") => "books",
        Some("albums") => "albums",
        Some("reads") => "reads",
        Some("playlists" | "music") => "playlists",
        Some("reading") => "reading",
        _ => "all",
    }
}

/// The collections' drawer alone, asked for after one changes.
pub fn collections_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let user = use_user()?;
    let front: Front = answers.found(0)?;
    drawn(collections(use_t("library"), &front, Some(&user)))
}

/// The shelves of books alone, asked for after an admin changes one, or after an upload.
pub fn books_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let user = use_user()?;
    let front: Front = answers.found(0)?;
    let (curated, community) = shelves_of(&front);
    drawn(books(use_t("library"), &curated, &community, true, user.is_admin))
}

/// What stands on the two shelves of books: those no collection holds.
fn shelves_of(front: &Front) -> (Vec<&Book>, Vec<&Book>) {
    let collected: std::collections::HashSet<&str> =
        front.collections.iter().flat_map(|c| c.books.iter().map(|book| book.slug.as_str())).collect();
    front.books.iter().filter(|book| !collected.contains(book.slug.as_str())).partition(|book| book.curated)
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let user = use_user();
    let view = view_of(address.query("view"));
    // The build's entry, answered after everything the page asked for.
    let analyze = answers
        .0
        .len()
        .checked_sub(1)
        .and_then(|last| answers.found::<serde_json::Value>(last))
        .and_then(|data| data["src"].as_str().map(str::to_owned));
    let front: Front = if early() { Front::default() } else { answers.found(0)? };
    // My reading, with its tab's answer after the shelves. A signed-out reader is shown the way in.
    let reading = (view == "reading" && !early()).then(|| {
        let (goal, year) = match &front.reading {
            Some(reading) => (reading.goal.as_ref(), reading.year),
            None => (None, 0),
        };
        library_reading::section(address, answers, 1, user.is_some(), goal, year).into_any()
    });
    let drawn = drawn(page(view, &front, user.as_ref(), analyze, reading))?;
    let (page, ..) = super::find("/library", None)?;
    Some(drawn.with_head(Head {
        title: page.title.to_owned(),
        description: page.description.to_owned(),
        path: "/library".to_owned(),
        ..Head::default()
    }))
}

pub(super) const INPUT: &str =
    "h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text";

/// What the search looks through, lowercased on the server so the browser only compares.
fn found_by<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let mut all = String::new();
    for word in words {
        all.push_str(&word.to_lowercase());
        all.push('\n');
    }
    all
}

fn book_href(slug: &str) -> String {
    ["/library/", slug].concat()
}

/// Where a cover stands, which says how wide it is drawn.
#[derive(Clone, Copy)]
enum Place {
    /// On the card on top: the largest picture of the first screen, asked for ahead of the rest.
    Top,
    /// Behind it, in a row of its own.
    Behind,
    /// On a catalogue card.
    Card,
    /// Fanned out on a collection's drawer.
    Fan,
}

impl Place {
    /// How wide the cover is drawn (`sheets/library.css`). Two pixels to the point are all an eye tells apart in a
    /// picture, so a phone of three is told less (`ui::feed::blur_image`).
    fn sizes(self) -> &'static str {
        match self {
            Self::Top => "(min-width: 64rem) 240px, (min-resolution: 3dppx) 27vw, 40vw",
            Self::Behind => "(min-resolution: 3dppx) 88px, 132px",
            Self::Card => "(min-width: 64rem) 190px, (min-width: 40rem) 22vw, (min-resolution: 3dppx) 28vw, 42vw",
            Self::Fan => "(min-resolution: 3dppx) 75px, 112px",
        }
    }
}

/// The widths a cover is made in (`COVER_WIDTHS` in `media_files/variants.rs`) that one of these places can use.
const COVER_WIDTHS: [u32; 3] = [320, 480, 640];

/// A cover, or the title set on the book's own hue.
fn cover(url: Option<&str>, title: &str, hue: u16, place: Place) -> AnyView {
    match url {
        Some(url) => {
            let (src, list) = sized(url, &COVER_WIDTHS);
            let top = matches!(place, Place::Top);
            view! {
                <span class="lbc-cover">
                    <img
                        src=src
                        sizes=list.is_some().then(|| place.sizes())
                        srcset=list
                        alt=""
                        fetchpriority=top.then_some("high")
                        decoding=if top { "sync" } else { "async" }
                        loading=matches!(place, Place::Card | Place::Fan).then_some("lazy")
                    />
                </span>
            }
            .into_any()
        }
        None => view! {
            <span class="lbc-cover lbc-cover--drawn" style=["--h:", &hue.to_string()].concat() aria-hidden="true">
                <b>{title.to_owned()}</b>
                <i class="lbc-mark"></i>
            </span>
        }
        .into_any(),
    }
}

fn who(uploader: Option<&Uploader>) -> Option<String> {
    let uploader = uploader?;
    match &uploader.handle {
        Some(handle) if !handle.is_empty() => Some(["@", handle].concat()),
        _ => uploader.name.clone().filter(|name| !name.is_empty()),
    }
}

fn book_count(t: T, count: usize) -> String {
    t.count("book-count", "{{count}} book", "{{count}} books", count).into_owned()
}

fn page_count(t: T, book: &Book) -> String {
    if book.pages > 0 {
        t.count("page-count", "{{count}} page", "{{count}} pages", book.pages as usize).into_owned()
    } else {
        book.format.to_uppercase()
    }
}

/// One catalogue card. The rod hole at its foot is the mark's six petals.
fn card(t: T, book: &Book, attributed: bool, admin: bool) -> impl IntoView + use<> {
    let by = attributed.then(|| who(book.uploaded_by.as_ref())).flatten();
    let date =
        attributed.then(|| book.created_at.as_deref().and_then(Moment::read)).flatten().map(|at| at.day(Day::Medium));
    let by = match (by, date) {
        (Some(by), Some(date)) => Some([by.as_str(), " · ", &date].concat()),
        (by, date) => by.or(date),
    };
    let id = admin.then(|| book.id.clone()).flatten();
    let words = use_t("c-library");
    let marks = admin.then(|| {
        let mark = |on: bool, text: &'static str| on.then(|| view! { <span class="lbc-flag">{text}</span> });
        view! {
            {mark(book.hidden, words.s("hidden-mark", "Hidden"))}
            {mark(book.reported, words.s("reported", "Reported"))}
        }
    });
    view! {
        <li
            class="lbc-card"
            data-find=found_by([book.title.as_str(), &book.description])
            data-id=id.clone()
            draggable=id.is_some().then_some("true")
            data-hidden=(admin && book.hidden).then_some("")
            data-curated=(admin && book.curated).then_some("")
            data-title=admin.then(|| book.title.clone())
            data-about=admin.then(|| book.description.clone())
        >
            <a href=book_href(&book.slug) aria-label=t.with("open-book", "Open {{title}}", &[("title", &book.title)])>
                <span class="lbc-tab">{book.format.to_uppercase()}</span>
                {cover(book.cover_url.as_deref(), &book.title, book.hue, Place::Card)}
                <span class="lbc-name">{book.title.clone()}</span>
                {(!book.description.is_empty())
                    .then(|| view! { <span class="lbc-about">{book.description.clone()}</span> })}
                <span class="lbc-facts">{page_count(t, book)}</span>
                {by.map(|by| view! { <span class="lbc-facts">{by}</span> })}
                {marks}
            </a>
            {admin.then(|| manage_book(t, book))}
        </li>
    }
}

/// An admin's controls for one book (`LibraryEditControls.tsx`), under its card; `browser/library_admin.rs` works
/// them, and opens them on a right press.
fn manage_book(t: T, book: &Book) -> impl IntoView + use<> {
    let words = use_t("c-library");
    let button = |act: &'static str, variant: Variant, glyph: Icon, text: &'static str| {
        view! { <button type="button" data-do=act data-slot="button" data-variant=variant.name() class=variant.class(Size::Sm)>{icon(glyph, "size-4")} {text}</button> }
    };
    let inside = if book.id.is_none() {
        view! {
            <button type="button" disabled="" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{words.s("edit-migrate-first", "Migrate to manage")}</button>
        }
        .into_any()
    } else {
        let curate = if book.curated {
            words.s("edit-uncurate", "Move to community")
        } else {
            words.s("edit-curate", "Mark curated")
        };
        let hide = if book.hidden { words.s("edit-show", "Show") } else { words.s("edit-hide", "Hide") };
        view! {
            {button("book-edit", Variant::Default, Icon::Pencil, words.s("edit-metadata", "Edit metadata"))}
            {button("book-up", Variant::Default, Icon::ArrowUp, words.s("edit-move-up", "Move up"))}
            {button("book-down", Variant::Default, Icon::ArrowDown, words.s("edit-move-down", "Move down"))}
            {button("book-curate", Variant::Default, Icon::Star, curate)}
            {button("book-hide", Variant::Default, if book.hidden { Icon::Eye } else { Icon::EyeOff }, hide)}
            {button("book-delete", Variant::Danger, Icon::Trash2, words.s("edit-delete", "Delete"))}
        }
        .into_any()
    };
    view! {
        <details class="lbc-admin">
            <summary data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>
                {icon(Icon::Pencil, "size-4")}
                {t.s("manage", "Manage")}
                <span class="sr-only">{book.title.clone()}</span>
            </summary>
            <div role="group" aria-label=t.s("manage", "Manage")>{inside}</div>
        </details>
    }
}

/// An open drawer: its front, carrying the label, and what stands in it.
fn drawer(shelf: &'static str, title: String, count: Option<String>, within: impl IntoView) -> impl IntoView {
    view! {
        <section class="lbc-drawer" data-shelf=shelf>
            <div class="lbc-front">
                <div class="lbc-label">
                    <h2>{title}</h2>
                    {count.map(|count| view! { <span>{count}</span> })}
                </div>
                <span class="lbc-pull" aria-hidden="true"></span>
            </div>
            <div class="lbc-inside">{within}</div>
        </section>
    }
}

/// What a drawer says when the search leaves it empty.
fn none(text: &'static str, hint: Option<&'static str>, clear: Option<&'static str>) -> impl IntoView {
    view! {
        <div data-none="" hidden="">
            <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
            <p class="t-heading">{text}</p>
            {hint.map(|hint| view! { <p class="t-body">{hint}</p> })}
            {clear.map(|clear| view! { <button type="button" data-do="clear" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{clear}</button> })}
            </div>
        </div>
    }
}

fn page(
    view: &'static str,
    front: &Front,
    user: Option<&User>,
    analyze: Option<String>,
    reading: Option<AnyView>,
) -> impl IntoView + use<> {
    let t = use_t("library");
    let member = user.is_some();
    let admin = user.is_some_and(|user| user.is_admin);
    let (curated, community) = shelves_of(front);
    let search = t.s("search-label", "Search the library");
    let title = t.s("library-heading", "Library");
    let counted = |count: usize| (!early()).then_some(count);
    let shelves = [
        ("all", t.s("cat-all", "Everything"), None, Icon::LayoutGrid),
        ("books", t.s("cat-books", "Books"), counted(front.books.len()), Icon::BookOpen),
        ("albums", t.s("cat-albums", "Albums"), counted(front.albums.len()), Icon::Disc3),
        ("playlists", t.s("cat-playlists", "Playlists"), front.playlists.as_ref().map(Vec::len), Icon::ListVideo),
        ("reads", t.s("cat-reads", "Reads"), counted(front.posts.len()), Icon::Newspaper),
        ("reading", t.s("cat-reading", "My reading"), None, Icon::Highlighter),
    ];
    view! {
        <div data-slot="site-main-column" class="lbc-page w-full min-w-0 pb-dock" data-library="" data-view=view data-admin=admin.then_some("") data-member=member.then_some("") data-analyze=analyze>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div class="lbc-case">
                <header class="lbc-head">
                    <h1 class="lbc-title" style=format!("--n:{}", length(title))>
                        {title}
                    </h1>
                    <div class="lbc-finder relative min-w-0" data-slot="search-field">
                        {icon(
                            Icon::Search,
                            "pointer-events-none absolute start-4 top-1/2 size-4 -translate-y-1/2 text-site-text-muted",
                        )}
                        <input
                            type="search"
                            class="h-10 w-full rounded-site border border-site-border bg-site-surface ps-11 pe-4 text-base sm:text-sm text-site-text placeholder:text-site-text-muted"
                            aria-label=search
                            value=""
                            autocomplete="off"
                            placeholder=t.s("search-placeholder", "Search books, albums, playlists, and reads…")
                        />
                    </div>
                    {member.then(|| view! {
                        <a href="/library?view=books&add=1" data-upload="" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                            {icon(Icon::Plus, "size-4")}
                            <span>{t.s("upload-button", "Add a book")}</span>
                        </a>
                    })}
                </header>
                <nav class="lbc-bank" aria-label=t.s("sections-label", "Library sections")>
                    {shelves
                        .into_iter()
                        .map(|(id, label, count, glyph)| {
                            let href = match id {
                                "all" => "/library".to_owned(),
                                _ => ["/library?view=", id].concat(),
                            };
                            // My reading is not on the page until it is asked for, so it is followed rather than shown.
                            let here = id != "reading";
                            view! {
                                <a href=href data-drawer=here.then_some(id) aria-current=(view == id).then_some("page")>
                                    {icon(glyph, "")}
                                    <span>{label}</span>
                                    {count.map(|count| view! { <b>{count}</b> })}
                                </a>
                            }
                        })
                        .collect_view()}
                </nav>
                {if early() { view! { <Waiting class="lbc-top" height="20rem" /> }.into_any() } else { top(front).into_any() }}
            </div>
            {early().then(|| view! { <Waiting count=2 class="mt-2" height="24rem" /> })}
            {front.reading.as_ref().map(|reading| challenge(reading).into_any())}
            {reading}
            {books(t, &curated, &community, member, admin).into_any()}
            {collections(t, front, user).into_any()}
            {albums(t, &front.albums, admin).into_any()}
            {(!early()).then(|| playlists(front.playlists.as_deref()))}
            {reads(t, &front.posts).into_any()}
            {(!early()).then(|| ad("index-footer", "mt-(--site-section-gap)"))}
        </div>
    }
}

/// How wide the longest word of a title is, in Latin letters: one of a script with wider signs counts twice.
fn length(title: &str) -> usize {
    let wide = |word: &str| word.chars().map(|c| if c >= '\u{900}' { 2 } else { 1 }).sum();
    title.split_whitespace().map(wide).max().unwrap_or(0).max(6)
}

/// The card on top of the catalogue: the book a member was last in, with the others behind it. Without one, the first
/// curated book.
fn top(front: &Front) -> impl IntoView + use<> {
    let t = use_t("library");
    let sync = use_t("reading-sync");
    let continued = front.reading.as_ref().map(|reading| reading.books.as_slice()).unwrap_or_default();
    if let Some(first) = continued.first() {
        let percent = |book: &Continued| {
            sync.with(
                "continue-progress",
                "{{percent}} read",
                &[("percent", &[&book.percent.round().to_string(), "%"].concat())],
            )
        };
        let others = continued
            .iter()
            .skip(1)
            .map(|book| {
                view! {
                    <li>
                        <a href=book_href(&book.slug) title=book.title.clone()>
                            {cover(book.cover_url.as_deref(), &book.title, book.hue, Place::Behind)}
                            <span class="lbc-name">{book.title.clone()}</span>
                            <span class="lbc-facts">{percent(book)}</span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        return view! {
            <section class="lbc-top" aria-labelledby="lbc-continue">
                <a class="lbc-feature" href=book_href(&first.slug)>
                    {cover(first.cover_url.as_deref(), &first.title, first.hue, Place::Top)}
                    <span class="lbc-slip">
                        <h2 id="lbc-continue">{sync.s("continue-heading", "Continue reading")}</h2>
                        <span class="lbc-big">{first.title.clone()}</span>
                        <span class="lbc-ruler" aria-hidden="true">
                            <i style=["width:", &first.percent.clamp(0.0, 100.0).round().to_string(), "%"].concat()></i>
                        </span>
                        <span class="lbc-facts">{percent(first)}</span>
                        <span class="lbc-stamp">{Moment::from_ms(first.updated_at).day(Day::Medium)}</span>
                    </span>
                </a>
                {(continued.len() > 1).then(|| view! { <ul class="lbc-behind">{others}</ul> })}
            </section>
        }
        .into_any();
    }
    let Some(book) = front.books.iter().find(|book| book.curated).or_else(|| front.books.first()) else {
        return ().into_any();
    };
    view! {
        <section class="lbc-top" aria-label=book.title.clone()>
            <a
                class="lbc-feature"
                href=book_href(&book.slug)
                aria-label=t.with("open-book", "Open {{title}}", &[("title", &book.title)])
            >
                {cover(book.cover_url.as_deref(), &book.title, book.hue, Place::Top)}
                <span class="lbc-slip">
                    <span class="lbc-big">{book.title.clone()}</span>
                    {(!book.description.is_empty())
                        .then(|| view! { <span class="lbc-about">{book.description.clone()}</span> })}
                    <span class="lbc-facts">{page_count(t, book)}</span>
                </span>
            </a>
        </section>
    }
    .into_any()
}

/// The year's reading goal. Setting and changing it is in My reading; removing it is done here.
fn challenge(reading: &Reading) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    let year = reading.year.to_string();
    let heading = t.with("challenge-heading", "{{year}} reading challenge", &[("year", &year)]);
    let goal = reading.goal.as_ref();
    let line = goal.map(|goal| {
        let unit = if goal.unit == "books" { t.s("unit-books", "books") } else { t.s("unit-pages", "pages") };
        let done = goal.done.to_string();
        let target = goal.target.to_string();
        let progress = t
            .with(
                "challenge-progress",
                "{{done}} of {{target}} {{unit}}",
                &[("done", &done), ("target", &target), ("unit", &unit)],
            )
            .into_owned();
        let percent = (u64::from(goal.done) * 100 / u64::from(goal.target.max(1))).min(100).to_string();
        view! {
            <p class="t-body"><b>{progress.clone()}</b></p>
            <div
                class="lbc-ruler"
                role="progressbar"
                aria-valuemin="0"
                aria-valuemax=goal.target
                aria-valuenow=goal.done.min(goal.target)
                aria-label=progress
            >
                <i style=["width:", &percent, "%"].concat()></i>
            </div>
        }
    });
    let link = |href: &'static str, text: &'static str| view! { <a href=href data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{text}</a> };
    view! {
        <section class="lbc-goal" data-shelf="books" aria-labelledby="lbc-goal">
            <div>
                <h2 id="lbc-goal" class="t-label">{heading}</h2>
                {if goal.is_some() {
                    view! {
                        {link("/library?view=reading&tab=challenge", t.s("challenge-edit", "Change goal"))}
                        <button
                            type="button"
                            data-do="goal"
                            data-year=year.clone()
                            data-failed=t.s("challenge-remove-failed", "Could not remove your goal. Try again.")
                            data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)
                        >
                            {t.s("challenge-remove", "Remove goal")}
                        </button>
                    }
                    .into_any()
                } else {
                    link("/library?view=reading&tab=challenge", t.s("challenge-set-link", "Set a goal")).into_any()
                }}
                {link("/library?view=reading", t.s("challenge-open", "My reading"))}
            </div>
            {match line {
                Some(line) => line.into_any(),
                None => view! {
                    <p class="t-body text-site-text-muted">
                        {t.s("challenge-how", "Books count when you finish them in the reader or move them to your Read shelf.")}
                    </p>
                }
                .into_any(),
            }}
        </section>
    }
}

fn books(t: T, curated: &[&Book], community: &[&Book], member: bool, admin: bool) -> impl IntoView + use<> {
    let words = use_t("c-library");
    let shelf = |title: &'static str, books: &[&Book], attributed: bool| {
        (!books.is_empty()).then(|| {
            let cards = books.iter().map(|book| card(t, book, attributed, admin)).collect_view();
            drawer(
                "books",
                title.to_owned(),
                Some(book_count(t, books.len())),
                view! { <ul class="lbc-cards">{cards}</ul> },
            )
        })
    };
    let empty = (curated.is_empty() && community.is_empty()).then(|| {
        drawer(
            "books",
            t.s("cat-books", "Books").to_owned(),
            None,
            view! {
                <div class="lbc-first">
                    <p class="t-heading">{t.s("no-books-title", "No books here yet")}</p>
                    {member.then(|| view! {
                        <a href="/library?view=books&add=1" data-upload="" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default)>
                            {icon(Icon::Plus, "size-4")}
                            {t.s("upload-button", "Add a book")}
                        </a>
                    })}
                </div>
            },
        )
    });
    view! {
        {shelf(t.s("section-curated", "Curated"), curated, false)}
        {shelf(t.s("section-community", "Community uploads"), community, true)}
        {empty}
        <div
            data-shelf="books"
            data-no-books=""
            data-edit=admin.then(|| words.s("edit-metadata", "Edit metadata"))
            data-label-title=admin.then(|| words.s("label-title", "Title"))
            data-label-about=admin.then(|| words.s("label-description", "Description"))
            data-curated-label=admin.then(|| words.s("edit-curated-label", "Curated (show in the top section)"))
            data-cancel=admin.then(|| words.s("cancel", "Cancel"))
            data-save=admin.then(|| words.s("save", "Save"))
            data-saving=admin.then(|| words.s("saving", "Saving…"))
            data-required=admin.then(|| words.s("error-title-required", "A title is required."))
            data-failed=admin.then(|| words.s("edit-failed", "Update failed."))
            data-delete-failed=admin.then(|| words.s("edit-delete-failed", "Delete failed."))
            data-delete=admin.then(|| words.s("edit-delete-confirm", "Delete this book permanently?"))
            data-delete-label=admin.then(|| words.s("edit-delete", "Delete"))
        >
            {none(
                t.s("no-results", "No books match that search."),
                Some(t.s("no-results-hint", "Try a different title, author, or subject.")),
                Some(t.s("clear-search", "Clear search")),
            )}
        </div>
    }
}

fn collections(t: T, front: &Front, user: Option<&User>) -> impl IntoView + use<> {
    // An empty one is its owner's business only.
    let shown: Vec<&Collection> = front.collections.iter().filter(|c| !c.books.is_empty() || c.can_edit).collect();
    let member = user.is_some();
    if shown.is_empty() && !member {
        return ().into_any();
    }
    let group = |title: &'static str, official: bool| {
        let boxes: Vec<_> = shown.iter().filter(|c| c.official == official).map(|c| boxed(t, c)).collect();
        (!boxes.is_empty()).then(|| view! { <h3 class="lbc-group">{title}</h3> <ul class="lbc-boxes">{boxes}</ul> })
    };
    let title_label = t.s("label-title", "Title");
    let new = member.then(|| {
        view! {
            <details class="lbc-new">
                <summary data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                    {icon(Icon::Plus, "size-4")}
                    {t.s("new-collection", "New collection")}
                </summary>
                <form data-new="">
                    <label>
                        {title_label}
                        <input data-slot="input" class=INPUT name="title" required="" maxlength="120" placeholder=t.s("collection-title-placeholder", "e.g. My reading list") />
                    </label>
                    <label>
                        {t.s("label-description", "Description")}
                        <input data-slot="input" class=INPUT name="description" maxlength="500" placeholder=t.s("collection-desc-placeholder", "Optional") />
                    </label>
                    <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm)>{t.s("create", "Create")}</button>
                </form>
            </details>
        }
    });
    // The books a member may put in one: their own uploads, listed once and moved to the drawer that asks.
    let picker = user.filter(|_| shown.iter().any(|c| c.can_edit)).map(|user| {
        let mine: Vec<&Book> = front
            .books
            .iter()
            .filter(|book| {
                let handle = book.uploaded_by.as_ref().and_then(|by| by.handle.as_deref());
                user.is_admin || (handle.is_some() && handle == user.handle.as_deref())
            })
            .collect();
        let search = t.s("field-search-books", "Search your books");
        view! {
            <div class="lbc-picker" data-picker="" hidden="">
                <input data-slot="input" class=INPUT type="search" aria-label=search placeholder=t.s("search-your-books", "Search your books…") />
                {mine.is_empty().then(|| view! { <p class="t-body">{t.s("no-books-to-add", "No books to add. Upload some first.")}</p> })}
                <ul>
                    {mine
                        .into_iter()
                        .map(|book| {
                            view! {
                                <li data-find=found_by([book.title.as_str()])>
                                    <span>{book.title.clone()}</span>
                                    <button type="button" data-do="put" data-slug=book.slug.clone() aria-pressed="false" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                                        <span class="lbc-off">{t.s("add", "Add")}</span>
                                        <span class="lbc-on">{icon(Icon::Check, "size-4")} {t.s("added", "Added")}</span>
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
                <button type="button" data-do="done" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm)>{t.s("done", "Done")}</button>
            </div>
        }
    });
    let empty = shown.is_empty().then(|| {
        view! {
            <p class="t-heading">{t.s("collections-empty-title", "No collections yet")}</p>
            <p class="t-body">{t.s("collections-empty-desc", "Create one to group books into a series.")}</p>
        }
    });
    let section = drawer(
        "books",
        t.s("section-collections", "Collections").to_owned(),
        None,
        view! {
            <div
                data-collections=""
                data-delete=t.s("collection-delete-confirm", "Delete this collection? The books are not deleted.")
                data-delete-label=t.s("delete", "Delete")
                data-rename=t.s("collection-rename-prompt", "Collection name")
                data-no-cover=t.s("cover-failed", "Could not generate a cover.")
            >
                {new}
                {empty}
                {group(t.s("collections-official", "Curated series"), true)}
                {group(t.s("collections-community", "Reader collections"), false)}
                {none(t.s("no-collections-match", "No collections match that search."), None, None)}
                {picker}
            </div>
        },
    );
    section.into_any()
}

/// A collection: a small drawer that pulls open where it is.
fn boxed(t: T, c: &Collection) -> impl IntoView + use<> {
    let by = (!c.official).then(|| who(c.owner.as_ref())).flatten();
    let fronts: Vec<_> = match &c.cover_url {
        Some(url) => vec![cover(Some(url), &c.title, 0, Place::Fan)],
        None => c.books.iter().take(3).map(|b| cover(b.cover_url.as_deref(), &b.title, b.hue, Place::Fan)).collect(),
    };
    let words =
        found_by([c.title.as_str(), &c.description].into_iter().chain(c.books.iter().map(|book| book.title.as_str())));
    let manage = c.can_edit.then(|| {
        let generate = if c.cover_url.is_some() {
            t.s("regenerate-cover", "Regenerate cover")
        } else {
            t.s("generate-cover", "Generate cover")
        };
        let button = |act: &'static str, variant: Variant, glyph: Icon, text: &'static str| {
            view! { <button type="button" data-do=act data-slot="button" data-variant=variant.name() class=variant.class(Size::Sm)>{icon(glyph, "size-4")} {text}</button> }
        };
        view! {
            <div class="lbc-manage" role="group" aria-label=t.s("manage", "Manage")>
                {button("add", Variant::Default, Icon::Plus, t.s("add-books", "Add books"))}
                {button("cover", Variant::Default, Icon::ImagePlus, generate)}
                {button("rename", Variant::Default, Icon::Pencil, t.s("rename", "Rename"))}
                {button("delete", Variant::Danger, Icon::Trash2, t.s("delete", "Delete"))}
            </div>
        }
    });
    let remove = t.s("remove-from-collection", "Remove from collection");
    view! {
        <li class="lbc-box" data-find=words>
            <details data-id=c.id.clone() data-title=c.title.clone()>
                <summary>
                    <span class="lbc-fan" aria-hidden="true">{fronts}</span>
                    <span class="lbc-name">{c.title.clone()}</span>
                    <span class="lbc-facts">
                        {book_count(t, c.books.len())}
                        {by.map(|by| [" · ", &t.with("collection-by", "by {{who}}", &[("who", &by)])].concat())}
                    </span>
                </summary>
                {(!c.description.is_empty()).then(|| view! { <p class="t-body">{c.description.clone()}</p> })}
                {manage}
                {c.books.is_empty().then(|| view! { <p class="t-body">{t.s("collection-empty", "No books yet.")}</p> })}
                <ul class="lbc-cards">
                    {c
                        .books
                        .iter()
                        .map(|book| {
                            view! {
                                <li class="lbc-card" data-slug=book.slug.clone()>
                                    <a href=book_href(&book.slug) aria-label=t.with("open-book", "Open {{title}}", &[("title", &book.title)])>
                                        {cover(book.cover_url.as_deref(), &book.title, book.hue, Place::Card)}
                                        <span class="lbc-name">{book.title.clone()}</span>
                                        <span class="lbc-facts">{page_count(t, book)}</span>
                                    </a>
                                    {c.can_edit.then(|| view! {
                                        <button type="button" data-do="remove" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)>{remove}</button>
                                    })}
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </details>
        </li>
    }
}

fn albums(t: T, albums: &[Album], admin: bool) -> impl IntoView + use<> {
    // An admin always has the drawer: it is the way to the first album.
    if albums.is_empty() && !admin {
        return ().into_any();
    }
    let cards = albums
        .iter()
        .map(|album| {
            let total = album.total.to_string();
            let count = t.count("album-item-count", "{{total}} item", "{{total}} items", album.total as usize);
            let parts = t.with(
                "album-breakdown",
                "{{images}} photos · {{videos}} videos",
                &[("images", &album.images), ("videos", &album.videos)],
            );
            view! {
                <li class="lbc-album" data-find=found_by([album.title.as_str(), &album.words])>
                    <a
                        href=["/library/albums/", &album.id].concat()
                        aria-label=t.with("open-album", "Open {{title}}", &[("title", &album.title)])
                    >
                        <span class="lbc-prints">
                            {album
                                .prints
                                .iter()
                                .map(|print| view! { <img src=print.clone() alt="" loading="lazy" decoding="async" aria-hidden="true" /> })
                                .collect_view()}
                            <img src=album.cover.clone() alt=album.title.clone() loading="lazy" decoding="async" />
                        </span>
                        <span class="lbc-name">{album.title.clone()}</span>
                        <span class="lbc-facts">{count.replace("{{total}}", &total)}</span>
                        <span class="lbc-facts">{parts}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let make = |variant: Variant, label: Option<&'static str>, text: &'static str| {
        view! {
            <a href="/admin/albums" data-slot="button" data-variant=variant.name() class=variant.class(Size::Sm) aria-label=label>
                {icon(Icon::Plus, "size-4")}
                {text}
            </a>
        }
    };
    let within = if albums.is_empty() {
        view! {
            <div class="lbc-first">
                <p class="t-heading">{t.s("no-albums-admin", "No albums yet.")}</p>
                {make(Variant::Primary, None, t.s("create-first-album", "Create your first album"))}
            </div>
        }
        .into_any()
    } else {
        view! {
            {admin.then(|| view! {
                <div class="lbc-manage">
                    {make(Variant::Default, Some(t.s("manage-albums", "Create or manage albums")), t.s("new-album", "New album"))}
                </div>
            })}
            <ul class="lbc-albums">{cards}</ul>
            {none(t.s("no-albums-match", "No albums match that search."), None, None)}
        }
        .into_any()
    };
    drawer("albums", t.s("section-albums", "Albums").to_owned(), None, within).into_any()
}

fn playlists(mine: Option<&[Playlist]>) -> impl IntoView + use<> {
    let t = use_t("library");
    let feed = use_t("feed");
    let title = t.s("section-playlists", "Playlists").to_owned();
    let Some(mine) = mine else {
        return drawer(
            "playlists",
            title,
            None,
            view! {
                <p class="t-heading">{feed.s("playlists-signin-title", "Sign in to build playlists")}</p>
                <a href="/login?callbackURL=%2Fplaylists" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{feed.s("sign-in", "Sign in")}</a>
            },
        )
        .into_any();
    };
    let count = t.count("playlist-count", "{{count}} playlist", "{{count}} playlists", mine.len()).into_owned();
    let rows = mine
        .iter()
        .map(|playlist| {
            let n = playlist.item_count.to_string();
            let items = feed.count("playlist-item-count", "{{n}} item", "{{n}} items", playlist.item_count as usize);
            let shared = (playlist.role == "collaborator")
                .then(|| [" · ", feed.s("playlist-shared-badge", "Shared with you")].concat());
            view! {
                <li data-find=found_by([playlist.name.as_str(), &playlist.kind])>
                    <details data-playlist=playlist.id.clone() data-role=playlist.role.clone()>
                        <summary>
                            <span class="lbc-name">{playlist.name.clone()}</span>
                            <span class="lbc-facts">
                                <span data-count="">{items.replace("{{n}}", &n)}</span>
                                {" · "}
                                {playlist.kind.clone()}
                                {shared}
                            </span>
                        </summary>
                    </details>
                </li>
            }
        })
        .collect_view();
    let label = feed.s("playlist-new-label", "New playlist name");
    drawer(
        "playlists",
        title,
        Some(count),
        view! {
            <form class="lbc-playlist" data-playlist-new="" data-failed=feed.s("playlist-create-failed", "Could not create playlist.")>
                <input data-slot="input" class=INPUT name="name" required="" maxlength="100" aria-label=label placeholder=feed.s("playlist-new-placeholder", "New playlist name…") />
                <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                    {icon(Icon::Plus, "size-4")}
                    {feed.s("playlist-create", "Create")}
                </button>
            </form>
            {mine.is_empty().then(|| view! {
                <p class="t-heading">{feed.s("playlists-empty-title", "No playlists yet")}</p>
                <p class="t-body">{feed.s("playlists-empty-desc-rmhtube-v2", "Save videos from an RMH Tube room to start a playlist.")}</p>
            })}
            <ul
                class="lbc-reels"
                data-reels=""
                data-load-failed=feed.s("playlist-load-failed", "Could not open the playlist. Try again.")
                data-loading=feed.s("loading", "Loading…")
                data-rename=feed.s("playlist-rename-prompt", "Rename playlist")
                data-rename-failed=feed.s("playlist-rename-failed", "Could not rename.")
                data-delete=feed.s("playlist-delete-title", "Delete this playlist?")
                data-delete-desc=feed.s("playlist-delete-desc", "This cannot be undone.")
                data-delete-label=feed.s("playlist-delete", "Delete")
                data-delete-failed=feed.s("playlist-delete-failed", "Could not delete.")
                data-item-failed=feed.s("playlist-item-remove-failed", "Could not remove item.")
                data-add-failed=feed.s("playlist-collab-add-failed", "Could not add collaborator.")
                data-collab-failed=feed.s("playlist-collab-remove-failed", "Could not remove collaborator.")
            >
                {rows}
            </ul>
            {none(
                feed.s("playlists-search-empty-title", "No matching playlists"),
                Some(feed.s("playlists-search-empty-desc-name", "Try a different playlist name.")),
                None,
            )}
        },
    )
    .into_any()
}

fn reads(t: T, posts: &[Entry]) -> impl IntoView + use<> {
    if posts.is_empty() {
        return ().into_any();
    }
    let rows = posts
        .iter()
        .map(|post| {
            let description = post.description.clone().unwrap_or_default();
            let words =
                found_by([post.title.as_str(), &description].into_iter().chain(post.tags.iter().map(String::as_str)));
            view! {
                <li data-find=words>
                    <a href=["/blog/", &post.slug].concat()>
                        <span class="lbc-facts">{post.date.clone()}</span>
                        <span class="lbc-name">{post.title.clone()}</span>
                        <span class="lbc-about">{description}</span>
                        <span class="lbc-tags">
                            {post.tags.iter().take(3).map(|tag| view! { <i>{tag.clone()}</i> }).collect_view()}
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();
    drawer("reads", t.s("section-blog", "Blog").to_owned(), None, view! { <ul class="lbc-reads">{rows}</ul> })
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_drawer_and_whose() {
        assert_eq!(view_of(None), "all");
        assert_eq!(view_of(Some("collections")), "books");
        assert_eq!(view_of(Some("music")), "playlists");
        assert_eq!(view_of(Some("reading")), "reading");
    }

    #[test]
    fn search_words_are_lowercase() {
        assert_eq!(found_by(["A Book", "Über"]), "a book\nüber\n");
    }

    #[test]
    fn a_cover_is_asked_for_at_the_size_it_is_drawn() {
        let html = |place| Owner::new().with(|| cover(Some("/api/library/cover/a"), "A", 0, place).to_html());
        let (top, card) = (html(Place::Top), html(Place::Card));
        for cover in [&top, &card] {
            assert!(cover.contains(r#"src="/api/library/cover/a?w=320&amp;q=80""#), "{cover}");
            assert!(cover.contains("/api/library/cover/a?w=480&amp;q=80 480w"), "{cover}");
        }
        assert!(top.contains(r#"fetchpriority="high""#) && !top.contains("lazy"), "{top}");
        assert!(card.contains(r#"loading="lazy""#) && !card.contains("fetchpriority"), "{card}");
    }
}
