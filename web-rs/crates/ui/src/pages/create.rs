//! /create (`app/routes/_site/create/`, `PagesTab.tsx`): the slate, where what to make is chosen and described, and under
//! it the call sheet of the pages people have made.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::dates::{Moment, ago};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gallery {
    items: Vec<Card>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    slug: String,
    title: Option<String>,
    description: Option<String>,
    prompt: String,
    thumbnail_url: Option<String>,
    kind: String,
    created_at: String,
}

/// `VIBE_MODEL_META` (`lib/rmhvibe/vibe-types.ts`), by maker.
const MODELS: [(&str, [(&str, &str); 2]); 2] = [
    ("Kimi", [("kimi-k2", "Kimi K2 Code · Higher quality"), ("kimi-k2-turbo", "Kimi K2 Code Turbo · Faster")]),
    ("DeepSeek", [("deepseek-flash", "DeepSeek Flash · Faster"), ("deepseek-pro", "DeepSeek Pro · Higher quality")]),
];
const DEFAULT_MODEL: &str = "kimi-k2-turbo";

pub(super) fn asks(address: &Address) -> Vec<String> {
    let sort = address.query("sort").filter(|s| matches!(*s, "popular" | "newest")).unwrap_or("best");
    let mut ask = ["/api/vibe/gallery?sort=", sort].concat();
    for (name, value) in [("q", address.query("q")), ("cursor", address.query("cursor"))] {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            ask += &["&", name, "=", &segment(value.trim())].concat();
        }
    }
    vec![ask]
}

/// The Create hub's strip (`StudioTabs.tsx`): each tab is a page of its own.
pub(super) fn studio_tabs(current: &str) -> impl IntoView + use<> {
    let t = use_t("feed");
    let tabs = [
        ("/create", t.s("studio-tab-pages", "Pages")),
        ("/create/builds", t.s("studio-tab-user-builds", "User Builds")),
        ("/create/personas", t.s("studio-tab-personas", "AI Personas")),
        ("/create/earnings", t.s("studio-tab-earnings", "Earnings")),
    ]
    .into_iter()
    .map(|(to, label)| Tab { label: label.to_owned(), to: to.to_owned(), current: to == current })
    .collect::<Vec<_>>();
    view! { <PageTabs label=t.s("create", "Create") tabs=tabs /> }
}

/// The clapperboard's two sticks. The upper one turns on the hinge when a scene is chosen.
pub(super) fn clap() -> impl IntoView + use<> {
    view! {
        <div class="cr-clap" aria-hidden="true">
            <span class="cr-stick cr-stick--top"></span>
            <span class="cr-stick cr-stick--foot"></span>
            <svg class="cr-hinge" viewBox="-32 -32 64 64">
                <circle r="31"></circle>
                <g>
                    {(0..6)
                        .map(|n| view! { <ellipse cy="-13" rx="6" ry="12" transform=format!("rotate({})", n * 60)></ellipse> })
                        .collect_view()}
                </g>
            </svg>
        </div>
    }
}

fn scene(value: &'static str, name: &'static str, note: &'static str) -> impl IntoView + use<> {
    view! {
        <label class="cr-scene">
            <input type="radio" name="kind" value=value checked={value == "page"}/>
            <span class="cr-scene__name">{name}</span>
            <span class="cr-scene__note">{note}</span>
        </label>
    }
}

fn link_scene(to: &'static str, name: &'static str, note: &'static str) -> impl IntoView + use<> {
    view! {
        <a class="cr-scene cr-scene--away" href=localized(to)>
            <span class="cr-scene__name">{name}</span>
            <span class="cr-scene__note">{note}</span>
        </a>
    }
}

fn slate() -> impl IntoView + use<> {
    let t = use_t("v");
    let feed = use_t("feed");
    let models = MODELS.map(|(maker, models)| {
        view! {
            <optgroup label=maker>
                {models.map(|(id, name)| view! { <option value=id selected={id == DEFAULT_MODEL}>{name}</option> })}
            </optgroup>
        }
    });
    view! {
        <form class="cr-slate" novalidate>
            {clap()}
            <div class="cr-face">
                <fieldset class="cr-scenes">
                    <legend class="sr-only">{t.s("kind-aria-label", "What to generate")}</legend>
                    {scene("page", t.s("kind-page", "Page"), t.s("scene-page-note", "A web page at its own link"))}
                    {scene("widget", t.s("kind-widget", "Widget"), t.s("scene-widget-note", "A small tool for a feed card"))}
                    {link_scene(
                        "/create/builds/submit",
                        t.s("scene-build", "Submit a build"),
                        t.s("scene-build-note", "Share a game or app you made"),
                    )}
                    {link_scene(
                        "/create/personas",
                        feed.s("studio-tab-personas", "AI Personas"),
                        t.s("scene-persona-note", "Give a character a voice"),
                    )}
                </fieldset>
                <h2 class="cr-ask"><label for="cr-prompt">{t.s("prompt-heading", "Describe a page to generate")}</label></h2>
                <textarea
                    id="cr-prompt"
                    name="prompt"
                    rows="3"
                    autocomplete="off"
                    dir="auto"
                    placeholder=t.s("prompt-placeholder", "Where do you want to go?")
                    aria-label=t.s("prompt-aria-label", "Describe the page you want to create")
                ></textarea>
                <div class="cr-run">
                    <label class="cr-model">
                        <span>{use_t("c-rmhvibe").s("generation-model", "Generation model")}</span>
                        <select data-slot="select" name="model">{models}</select>
                    </label>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        data-size="default"
                        class=Variant::Primary.class(Size::Default)
                    >
                        <span data-slot="button-label" class="contents">
                            {t.s("generate-aria-label", "Generate")}
                            {icon(Icon::ArrowRight, "cr-go rtl:-scale-x-100")}
                        </span>
                    </button>
                </div>
            </div>
        </form>
    }
}

pub(super) fn hue_of(text: &str) -> u32 {
    let mixed = text.bytes().fold(0, |h: u32, b| h.wrapping_mul(31).wrapping_add(b.into()));
    (mixed.wrapping_mul(2_654_435_761) >> 16) % 360
}

/// The mark's six petals in the card's own hue, where a page has no picture yet.
fn blank(slug: &str) -> impl IntoView + use<> {
    view! {
        <span class="cr-shot__art cr-shot__art--blank" style=["--h:", &hue_of(slug).to_string()].concat()>
            <svg viewBox="-60 -60 120 120" aria-hidden="true">
                {(0..6)
                    .map(|n| view! { <ellipse cy="-26" rx="13" ry="24" transform=format!("rotate({})", n * 60)></ellipse> })
                    .collect_view()}
            </svg>
        </span>
    }
}

fn shot(card: Card, at: usize, now: Moment) -> impl IntoView + use<> {
    let t = use_t("v");
    let made = Moment::read(&card.created_at);
    let title = card.title.filter(|s| !s.is_empty()).unwrap_or(card.prompt);
    let widget = (card.kind == "widget").then(|| view! { <span class="cr-tag">{t.s("widget-label", "Widget")}</span> });
    let art = match card.thumbnail_url.filter(|url| !url.is_empty()) {
        Some(url) => view! {
            <span class="cr-shot__art">
                <img src=url alt="" width="640" height="400" decoding="async" loading={(at > 1).then_some("lazy")}/>
            </span>
        }
        .into_any(),
        None => blank(&card.slug).into_any(),
    };
    view! {
        <li class="cr-shot">
            <a href=["/v/", &segment(&card.slug)].concat()>
                {art}
                <span class="cr-shot__words">
                    <span class="cr-shot__title" dir="auto">{title}</span>
                    {card
                        .description
                        .filter(|d| !d.is_empty())
                        .map(|d| view! { <span class="cr-shot__said" dir="auto">{d}</span> })}
                    <span class="cr-shot__meta">
                        {widget}
                        {made.map(|at| view! { <time datetime=at.iso()><bdi>{ago(at, now)}</bdi></time> })}
                    </span>
                </span>
            </a>
        </li>
    }
}

/// The pages found, or what stands where they would.
fn shots(found: Gallery, address: &Address) -> AnyView {
    let t = use_t("v");
    let searching = address.query("q").is_some_and(|q| !q.trim().is_empty());
    if found.items.is_empty() {
        let (key, english) = if searching {
            ("no-results", "No pages match that search.")
        } else {
            ("empty-gallery", "No pages yet — be the first to make one.")
        };
        return view! {
            <div class="cr-none" data-slot="empty-state">
                <ol aria-hidden="true"><li></li><li></li><li></li></ol>
                <p>{t.s(key, english)}</p>
                {(!searching)
                    .then(|| {
                        view! {
                            <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) href="#cr-prompt">
                                {t.s("prompt-heading", "Describe a page to generate")}
                            </a>
                        }
                    })}
            </div>
        }
        .into_any();
    }
    let now = Moment::from_ms(now_ms());
    // Only the first page of the default order has a lead: a search or another order is a plain list.
    let lead = !searching && address.query("sort").is_none_or(|s| s == "best") && address.query("cursor").is_none();
    view! {
        <ol class="cr-shots" data-list data-lead=lead.then_some("") data-next=found.next_cursor>
            {found.items.into_iter().enumerate().map(|(n, card)| shot(card, n, now)).collect_view()}
        </ol>
    }
    .into_any()
}

/// The server's clock: only the server draws.
pub(super) fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The sheet's rows alone, for a search, another order and the next page.
pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(shots(answers.found(0)?, address))
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    // Old `?tab=` links are sent on by React's route.
    if address.query("tab").is_some() {
        return None;
    }
    let body = if early() { None } else { Some(shots(answers.found(0)?, address)) };
    let t = use_t("v");
    let b = use_t("builds");
    let sorts = [
        ("best", b.s("sort-best", "Best")),
        ("popular", b.s("sort-popular", "Popular")),
        ("newest", b.s("sort-newest", "Newest")),
    ];
    let sorted = address.query("sort").unwrap_or("best").to_owned();
    drawn(view! {
        <div data-slot="site-main-column" class="cr-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cr-head">
                <h1 class="cr-title">{use_t("feed").s("create", "Create")}</h1>
            </header>
            {studio_tabs("/create")}
            <div class="cr-body">
                {slate()}
                <section class="cr-sheet" aria-labelledby="cr-sheet-title" data-gallery="/api/rs/vibe-gallery">
                    <div class="cr-sheet__head">
                        <h2 id="cr-sheet-title">{t.s("pages-title", "Pages")}</h2>
                        <input
                            type="search"
                            data-slot="input"
                            class="cr-search"
                            maxlength="100"
                            value=address.query("q").unwrap_or_default().to_owned()
                            placeholder=t.s("search-placeholder", "Search pages...")
                            aria-label=t.s("search-aria-label", "Search pages")
                        />
                        <select data-slot="select" class="cr-sort" aria-label=b.s("sort-label", "Sort")>
                            {sorts
                                .map(|(id, label)| view! { <option value=id selected={id == sorted}>{label}</option> })}
                        </select>
                    </div>
                    <div class="cr-found" data-busy-words=t.s("loading", "Loading…")>
                        {match body {
                            Some(list) => list,
                            None => view! { <Waiting count=6 class="cr-shots" height="15rem"/> }.into_any(),
                        }}
                    </div>
                    <p class="cr-more" role="status" hidden></p>
                </section>
            </div>
        </div>
    })
}
