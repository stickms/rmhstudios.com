//! The games Store's front, its search and its tags: a shop window. The most played title fills it, its name set as
//! large as the window allows, over shelves that page sideways and lists to work down. React's page is
//! `components/steam/StorePage.tsx`; the frame is [`super::steam`]'s.

use std::collections::HashMap;
use std::sync::OnceLock;

use leptos::prelude::*;
use serde::Deserialize;

use super::steam::{self, Frame, Sub};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;

/// What the Vite build hands over for the Store's pages (`store()` in `scripts/web-rs/bridge.ts`).
#[derive(Default, Deserialize)]
pub struct Shelves {
    titles: HashMap<String, Art>,
    #[serde(default)]
    categories: Vec<Category>,
    /// An achievement's badge, drawn.
    #[serde(default)]
    pub(super) badges: HashMap<String, String>,
    /// How each language writes "a or b" and "a, b or c": `{0}`, `{1}` and `{2}` where the names go.
    #[serde(default)]
    pub(super) either: HashMap<String, (String, String)>,
}

/// A title's art, with `SIZES` where the width it is drawn at goes, and what it says it supports.
#[derive(Deserialize)]
pub(super) struct Art {
    wide: String,
    tall: String,
    pub(super) caps: Option<Caps>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Caps {
    pub(super) input: Input,
    pub(super) players: Vec<String>,
    pub(super) max_players: Option<u32>,
    pub(super) accessibility: Vec<String>,
    #[serde(default)]
    pub(super) descriptors: Vec<String>,
    pub(super) shared_assists: bool,
    pub(super) own_assists: bool,
}

#[derive(Deserialize)]
pub(super) struct Input {
    pub(super) supported: Vec<String>,
    pub(super) required: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    tag: String,
    art_id: String,
}

static SHELVES: OnceLock<Shelves> = OnceLock::new();

/// Given once, when the server starts.
pub fn provide(shelves: Shelves) {
    let _ = SHELVES.set(shelves);
}

pub(super) fn shelves() -> &'static Shelves {
    SHELVES.get_or_init(Shelves::default)
}

pub(super) fn art(id: &str) -> Option<&'static Art> {
    shelves().titles.get(id)
}

/// A title's wide art, its banner with the wordmark on it, for a slot `sizes` wide.
pub(super) fn wide(id: &str, sizes: &str) -> String {
    art(id).map_or_else(
        || r#"<span class="stm-wide" aria-hidden="true"></span>"#.to_owned(),
        |art| art.wide.replace("SIZES", sizes),
    )
}

#[derive(Deserialize)]
pub(super) struct Card {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) description: String,
    pub(super) tags: Vec<String>,
    pub(super) kind: String,
    #[serde(default)]
    pub(super) href: String,
    #[serde(default)]
    pub(super) players: u32,
    pub(super) rating: Option<Rating>,
}

#[derive(Deserialize)]
pub(super) struct Rating {
    pub(super) average: f64,
    pub(super) count: u32,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    count: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Front {
    featured: Vec<Card>,
    trending: Vec<Card>,
    top_rated: Vec<Card>,
    games: Vec<Card>,
    apps: Vec<Card>,
    tags: Vec<Tag>,
    results: Option<Vec<Card>>,
    tag: Option<String>,
    q: Option<String>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let mut path = String::from("/api/games/store");
    let mut with = '?';
    for name in ["tag", "q"] {
        if let Some(value) = address.query(name) {
            path.push(with);
            with = '&';
            path.push_str(name);
            path.push('=');
            path.push_str(&segment(value));
        }
    }
    vec![path]
}

const TALL: &str = "(max-width: 767px) 72vw, 300px";
const THREE: &str = "(max-width: 767px) 135vw, 660px";
const FOUR: &str = "(max-width: 767px) 135vw, 490px";
const ROW: &str = "300px";

fn store_href(id: &str) -> String {
    localized(&["/games/store/", &segment(id)].concat())
}

fn tag_href(tag: &str) -> String {
    localized(&["/games/store?tag=", &segment(tag)].concat())
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let front: Front = answers.found(0)?;
    let t = use_t("games-hub");
    let q = address.query("q").map(str::to_owned).unwrap_or_default();
    let body = match &front.results {
        Some(cards) => results(t, cards, &front),
        None => window(t, &front),
    };
    drawn(steam::frame(
        Frame {
            path: "/games/store",
            title: Some(t.s("steam-nav-store", "Store")),
            sub: Sub::Store { q },
            pending: steam::pending(answers, 1),
            class: "gs-page",
        },
        body,
    ))
}

/// The rating as the chips and rows write it, with its name for a reader.
fn score(t: T, rating: &Rating, with_count: bool) -> impl IntoView + use<> {
    let average = format!("{:.1}", rating.average);
    let text = if with_count { [&average, " (", &rating.count.to_string(), ")"].concat() } else { average };
    view! {
        <span class="gs-score">
            {icon(Icon::Star, "")}
            <span class="mq-sr">{t.s("rating", "Rating")}</span>
            {text}
        </span>
    }
}

fn played(t: T, players: u32) -> Option<impl IntoView + use<>> {
    (players > 0).then(|| {
        view! {
            <span class="gs-played">
                {icon(Icon::Users, "")}
                {t.with("steam-store-players", "Players: {{n}}", &[("n", &players)]).into_owned()}
            </span>
        }
    })
}

/// One row of a list: the wide art, the name over its tags, then players, rating and "Free".
fn row(t: T, card: &Card) -> impl IntoView + use<> {
    view! {
        <li>
            <a class="gs-row" href=store_href(&card.id)>
                <span class="gs-row-art" inner_html=wide(&card.id, ROW)></span>
                <span class="gs-row-body">
                    <b dir="auto">{card.title.clone()}</b>
                    <span dir="auto">{card.tags.join(", ")}</span>
                </span>
                <span class="gs-row-stats">
                    {played(t, card.players)}
                    {card.rating.as_ref().map(|rating| score(t, rating, true))}
                </span>
                <span class="gs-free">{t.s("steam-free", "Free")}</span>
            </a>
        </li>
    }
}

fn rows(t: T, cards: &[Card]) -> impl IntoView + use<> {
    cards.iter().map(|card| row(t, card)).collect_view()
}

/// Search and tag results: every match as a row, with "Narrow by tag" beside them.
fn results(t: T, cards: &[Card], front: &Front) -> AnyView {
    let tag = front.tag.as_deref();
    let q = front.q.as_deref();
    let heading = match q {
        Some(q) => t.with("steam-store-results", "Results for “{{q}}”", &[("q", &q)]),
        None => t.with("steam-store-tagged", "Tagged: {{tag}}", &[("tag", &tag.unwrap_or_default())]),
    }
    .into_owned();
    let narrow = front
        .tags
        .iter()
        .map(|one| {
            let on = tag.is_some_and(|tag| tag.to_lowercase() == one.tag.to_lowercase());
            // The chosen tag links to the same search without it, so choosing it again takes it off.
            let mut to = String::from("/games/store");
            let mut with = "?";
            if let Some(q) = q {
                to = [&to, with, "q=", &segment(q)].concat();
                with = "&";
            }
            if !on {
                to = [&to, with, "tag=", &segment(&one.tag)].concat();
            }
            view! {
                <li>
                    <a href=localized(&to) aria-current=on.then_some("true")>
                        <span class="gs-tick" aria-hidden="true">{on.then(|| icon(Icon::Check, ""))}</span>
                        <span dir="auto">{one.tag.clone()}</span>
                        <span class="gs-n">{one.count}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <div class="gs">
            <header class="gs-found">
                <h2 id="gs-found" dir="auto">{heading}</h2>
                <p>{t.with("steam-results-count", "Titles found: {{n}}", &[("n", &cards.len())]).into_owned()}</p>
                <a class="gs-btn" href=localized("/games/store")>{t.s("steam-store-clear", "Back to the Store")}</a>
            </header>
            <div class="gs-split">
                <section aria-labelledby="gs-found">
                    {cards.is_empty().then(|| view! { <p class="gs-none">{t.s("steam-empty", "Nothing matches that search.")}</p> })}
                    <ul class="gs-rows">{rows(t, cards)}</ul>
                </section>
                <nav class="gs-narrow" aria-labelledby="gs-narrow">
                    <h2 id="gs-narrow">{t.s("steam-narrow-tag", "Narrow by tag")}</h2>
                    <ul>{narrow}</ul>
                </nav>
            </div>
        </div>
    }
    .into_any()
}

/// A shelf that pages sideways: a scroller that snaps, with an arrow at each side and a dot a page under it
/// (`StoreCarousel.tsx`). `browser/games_store.rs` moves it.
pub(super) fn carousel(t: T, label: &str, per: u8, items: Vec<AnyView>) -> AnyView {
    let back = t.with("steam-carousel-back", "{{shelf}}: previous page", &[("shelf", &label)]).into_owned();
    let next = t.with("steam-carousel-next", "{{shelf}}: next page", &[("shelf", &label)]).into_owned();
    view! {
        <div class="gs-car" data-car="" data-per=per>
            <button type="button" class="gs-arrow" data-step="-1" aria-label=back disabled="">
                {icon(Icon::ChevronLeft, "rtl-flip")}
            </button>
            <ul class="gs-track" aria-label=label.to_owned()>
                {items.into_iter().map(|item| view! { <li>{item}</li> }).collect_view()}
            </ul>
            <button type="button" class="gs-arrow" data-step="1" aria-label=next>
                {icon(Icon::ChevronRight, "rtl-flip")}
            </button>
            <div class="gs-dots" aria-hidden="true"></div>
        </div>
    }
    .into_any()
}

/// The capsule of the games, apps and "More like this" shelves: the art, then the name, rating and "Free".
pub(super) fn capsule(t: T, card: &Card, sizes: &str) -> AnyView {
    view! {
        <a class="gs-cap" href=store_href(&card.id)>
            <span class="gs-cap-art" inner_html=wide(&card.id, sizes)></span>
            <span class="gs-cap-foot">
                <b dir="auto">{card.title.clone()}</b>
                {card.rating.as_ref().map(|rating| score(t, rating, false))}
                <span class="gs-free">{t.s("steam-free", "Free")}</span>
            </span>
        </a>
    }
    .into_any()
}

fn shelf(id: &'static str, title: &str, note: Option<&str>, all: Option<AnyView>, body: AnyView) -> AnyView {
    view! {
        <section class="gs-shelf" aria-labelledby=id>
            <div class="gs-shelf-top">
                <div>
                    <h2 id=id>{title.to_owned()}</h2>
                    {note.map(|note| view! { <p>{note.to_owned()}</p> })}
                </div>
                {all}
            </div>
            {body}
        </section>
    }
    .into_any()
}

/// The window: the first featured title, as large as the page.
fn hero(t: T, card: &Card) -> AnyView {
    view! {
        <a class="gs-hero" href=store_href(&card.id) style=crate::layout::poster(&card.title)>
            <span class="gs-hero-art" inner_html=wide(&card.id, "100vw").replace(r#"loading="lazy""#, r#"fetchpriority="high""#)></span>
            <span class="gs-hero-says">
                <b class="gs-giant" dir="auto">{card.title.clone()}</b>
                <span class="gs-hero-about" dir="auto">{card.description.clone()}</span>
                <span class="gs-hero-facts">
                    <span class="gs-free">{t.s("steam-free", "Free")}</span>
                    {card.rating.as_ref().map(|rating| score(t, rating, true))}
                    {played(t, card.players)}
                    <span dir="auto">{card.tags.join(", ")}</span>
                </span>
            </span>
        </a>
    }
    .into_any()
}

fn tall(t: T, card: &Card) -> AnyView {
    let pic = art(&card.id).map(|art| art.tall.replace("SIZES", TALL)).unwrap_or_default();
    view! {
        <a class="gs-tall" href=store_href(&card.id)>
            <span class="gs-tall-art" inner_html=pic></span>
            <span class="gs-cap-foot">
                <b dir="auto">{card.title.clone()}</b>
                {card.rating.as_ref().map(|rating| score(t, rating, false))}
                <span class="gs-free">{t.s("steam-free", "Free")}</span>
            </span>
        </a>
    }
    .into_any()
}

fn promos(t: T) -> AnyView {
    let one = |to: &'static str, tone: &'static str, over: &'static str, name: &'static str, act: &'static str| {
        view! {
            <a class="gs-promo" data-tone=tone href=localized(to)>
                <span><span>{over}</span><b>{name}</b></span>
                <span class="gs-btn">{act}</span>
            </a>
        }
    };
    view! {
        <div class="gs-promos">
            {one(
                "/arcade",
                "arcade",
                t.s("steam-promo-arcade-over", "Three new challenges a day"),
                t.s("steam-promo-arcade", "Arcade Pass"),
                t.s("steam-promo-arcade-act", "See today’s"),
            )}
            {one(
                "/games/shop",
                "points",
                t.s("steam-promo-points-over", "Spend your coins"),
                t.s("steam-promo-points", "Points shop"),
                t.s("steam-promo-points-act", "Open the shop"),
            )}
        </div>
    }
    .into_any()
}

/// A hue from a tag's name (`hueFromString`), over the UTF-16 units as React counts them.
fn hue(text: &str) -> u32 {
    text.encode_utf16().fold(0, |hue, unit| (hue * 31 + u32::from(unit)) % 360)
}

fn categories(t: T) -> Option<AnyView> {
    let tiles = &shelves().categories;
    if tiles.is_empty() {
        return None;
    }
    let label = t.s("steam-store-categories", "Browse by category");
    let items = tiles
        .iter()
        .map(|one| {
            let style = ["--h:", &hue(&one.tag.to_lowercase()).to_string()].concat();
            view! {
                <a class="gs-cat" href=tag_href(&one.tag) style=style>
                    <span inner_html=wide(&one.art_id, FOUR)></span>
                    <b dir="auto">{one.tag.clone()}</b>
                </a>
            }
            .into_any()
        })
        .collect();
    Some(shelf("gs-categories", label, None, None, carousel(t, label, 4, items)))
}

fn by_title(cards: &[Card]) -> Vec<&Card> {
    let mut cards: Vec<&Card> = cards.iter().collect();
    cards.sort_by_key(|card| card.title.to_lowercase());
    cards
}

/// The tabbed list at the foot. A tab with nothing in it is not drawn.
fn lists(t: T, front: &Front) -> Option<AnyView> {
    let tabs: Vec<(&str, &str, Vec<&Card>)> = [
        ("trending", t.s("steam-store-trending", "New & Trending"), front.trending.iter().collect()),
        ("top", t.s("steam-store-top-rated", "Top Rated"), front.top_rated.iter().collect()),
        ("games", t.s("steam-all-games", "All Games"), by_title(&front.games)),
        ("apps", t.s("steam-all-apps", "All Apps"), by_title(&front.apps)),
    ]
    .into_iter()
    .filter(|(.., cards): &(&str, &str, Vec<&Card>)| !cards.is_empty())
    .collect();
    if tabs.is_empty() {
        return None;
    }
    let buttons = tabs
        .iter()
        .enumerate()
        .map(|(at, (id, label, _))| {
            view! {
                <button type="button" data-tab=*id aria-pressed=(at == 0).to_string()>
                    {label.to_string()}
                </button>
            }
        })
        .collect_view();
    let panels = tabs
        .iter()
        .enumerate()
        .map(|(at, (id, _, cards))| {
            view! {
                <ul class="gs-rows" data-panel=*id hidden={at > 0}>
                    {cards.iter().map(|card| row(t, card)).collect_view()}
                </ul>
            }
        })
        .collect_view();
    Some(
        view! {
            <section class="gs-lists" aria-labelledby="gs-lists">
                <h2 id="gs-lists" class="mq-sr">{t.s("steam-store-lists", "Lists")}</h2>
                <div class="gs-tabs" role="group" aria-labelledby="gs-lists">{buttons}</div>
                {panels}
            </section>
        }
        .into_any(),
    )
}

fn window(t: T, front: &Front) -> AnyView {
    let featured = t.s("steam-store-featured", "Featured & Recommended");
    let mut rest = front.featured.iter();
    let first = rest.next().map(|card| hero(t, card));
    let others: Vec<AnyView> = rest.map(|card| tall(t, card)).collect();
    let see_all = |kind: &str, words: &'static str| {
        view! { <a class="gs-all" href=localized(&["/games?kind=", kind].concat())>{words}</a> }.into_any()
    };
    let games = t.s("steam-section-games", "Games");
    let apps = t.s("steam-section-apps", "Apps");
    let capsules = |cards: &[Card], sizes| cards.iter().map(|card| capsule(t, card, sizes)).collect::<Vec<_>>();
    view! {
        <div class="gs">
            <section class="gs-window" aria-labelledby="gs-featured">
                <h2 id="gs-featured">{featured}</h2>
                {first}
                {(!others.is_empty()).then(|| carousel(t, featured, 4, others))}
            </section>
            {promos(t)}
            {categories(t)}
            {shelf(
                "gs-games",
                games,
                Some(t.s("steam-store-games-note", "Play them in your browser. Nothing to install.")),
                Some(see_all("game", t.s("steam-see-all-games", "See all games"))),
                carousel(t, games, 3, capsules(&front.games, THREE)),
            )}
            {shelf(
                "gs-apps",
                apps,
                None,
                Some(see_all("app", t.s("steam-see-all-apps", "See all apps"))),
                carousel(t, apps, 4, capsules(&front.apps, FOUR)),
            )}
            {lists(t, front)}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_is_asked_as_the_address_has_it() {
        let at = |query| asks(&Address::matched("/games/store", "/games/store", Some(query)).unwrap_or_default());
        assert_eq!(at("q=two+words&tag=C%2B%2B&x=1"), ["/api/games/store?tag=C%2B%2B&q=two%20words"]);
        assert_eq!(at("q=%20"), ["/api/games/store"]);
    }

    /// `hueFromString` (`lib/builds/curated.ts`).
    #[test]
    fn a_tag_has_reacts_hue() {
        assert_eq!(hue("a"), 97);
        assert_eq!(hue("ab"), 225);
    }
}
