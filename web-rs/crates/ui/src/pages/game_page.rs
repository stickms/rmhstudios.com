//! A title's library page (`app/routes/games/_library/$gameId.tsx`, `components/steam/GamePage.tsx`) with the library's
//! list beside it (`LibraryList.tsx`), in the games' own frame. React's look, from its own sheet;
//! `browser/game_page.rs` does what they do.
//!
//! Everything is drawn here, a sorted or opened section too: the browser asks for this page again with `?sort=recent`
//! or `?tricks=1` and takes that part of it.
//!
//! React draws it when an answer failed, for a title this list does not have (Slice It! has its own page), for a
//! member whose records could not be read, and at a language's own address.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::games::{ACCESS, PLAY, catalogue};
use super::games_member::{Library, Member, owes_notice};
use super::page::Image;
use super::steam::{avatar, counted, login, shell, sized_card};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, href};
use crate::calc::html::esc;
use crate::calc::trade::grouped;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::viewer::use_user;

const SITE: &str = "https://rmhstudios.com";
const INPUT: &str = "h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text placeholder:text-site-text-muted disabled:cursor-not-allowed disabled:opacity-50";

// ─── What the build drew ─────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Statics {
    titles: HashMap<String, Fixed>,
    /// Each achievement's badge, locked and unlocked.
    badges: HashMap<String, [String; 2]>,
    icons: HashMap<String, String>,
    small: HashMap<String, String>,
    awards: Vec<Award>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixed {
    head: FixedHead,
    hero: String,
    downloads: Option<Vec<String>>,
    in_store: bool,
    scored: bool,
    /// The translated description's key and English.
    about: Option<(String, String)>,
    caps: Option<Caps>,
    assist_shared: bool,
    assist_own: bool,
}

#[derive(Deserialize)]
struct FixedHead {
    title: String,
    description: String,
    path: String,
    image: String,
    alt: String,
    ld: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Caps {
    players: Vec<String>,
    max_players: Option<u32>,
    input: Inputs,
    accessibility: Vec<String>,
    #[serde(default)]
    descriptors: Vec<String>,
}

#[derive(Deserialize)]
struct Inputs {
    supported: Vec<String>,
    required: Vec<String>,
}

#[derive(Deserialize)]
struct Award {
    id: String,
    name: String,
    emoji: String,
    price: i64,
}

/// The build's list is the same for every request, so it is read once.
fn statics(answers: &Answers) -> Option<&'static Statics> {
    static READ: OnceLock<Statics> = OnceLock::new();
    if let Some(read) = READ.get() {
        return Some(read);
    }
    let read = answers.found(answers.0.len().checked_sub(1)?)?;
    Some(READ.get_or_init(|| read))
}

// ─── What the app answers ────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hub {
    game_id: String,
    kind: String,
    title: String,
    description: String,
    tags: Vec<String>,
    play_href: String,
    hue: i64,
    agg: Agg,
    reviews: Vec<Review>,
    guides: Vec<Guide>,
    signed_in: bool,
    ai_enabled: bool,
    trick_of_the_week: Option<Trick>,
    extras: Extras,
    also_played: Vec<Also>,
    updates: Option<Updates>,
    replays: Option<Vec<Replay>>,
    personal_bests: Option<Bests>,
}

#[derive(Deserialize)]
struct Agg {
    average: f64,
    count: i64,
    positive: Option<i64>,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    stars: i64,
    body: Option<String>,
    helpful_count: i64,
    author: Author,
    my_vote: Option<bool>,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
    playtime_seconds: Option<f64>,
    #[serde(default)]
    awards: Option<Vec<Given>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Given {
    award_id: String,
    count: i64,
}

#[derive(Deserialize)]
struct Reviews {
    reviews: Vec<Review>,
    agg: Agg,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    published: bool,
    author: Author,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
}

#[derive(Deserialize)]
struct Trick {
    id: String,
    author: Option<String>,
    level: i64,
    score: i64,
    multiplier: f64,
    chain: Vec<String>,
    #[serde(default)]
    votes: i64,
    #[serde(default)]
    mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tricks {
    tricks: Vec<Trick>,
    my_vote_trick_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Extras {
    activity: Option<Activity>,
    achievements: Vec<Achievement>,
    friends: Vec<Player>,
    top_players: Vec<Player>,
    communities: Vec<Group>,
    cards: Option<Cards>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Activity {
    total_seconds: f64,
    last_played_at: Option<String>,
}

#[derive(Deserialize)]
struct Achievement {
    id: String,
    name: String,
    description: String,
    target: i64,
    progress: f64,
    unlocked: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
    total_seconds: f64,
    last2_weeks_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    slug: String,
    name: String,
    icon: Option<String>,
    member_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cards {
    owned: Vec<i64>,
    foil_owned: Vec<i64>,
    drops_remaining: i64,
    badge_level: i64,
    can_craft: bool,
    can_craft_foil: bool,
}

#[derive(Deserialize)]
struct Also {
    id: String,
    title: String,
    hue: i64,
}

#[derive(Deserialize)]
struct Updates {
    notes: Vec<Note>,
    follow: Follow,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    version: String,
    title: String,
    body: String,
    created_at: String,
}

#[derive(Deserialize)]
struct Follow {
    following: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replay {
    id: String,
    score: Option<f64>,
    duration_ms: f64,
    created_at: String,
    author: Author,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bests {
    lower_is_better: bool,
    rows: Vec<Best>,
}

#[derive(Deserialize)]
struct Best {
    score: f64,
    previous: Option<f64>,
    at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backlog {
    stats: Median,
    mine: Option<Tracked>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Median {
    median_minutes: Option<f64>,
    count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tracked {
    status: String,
    finish_minutes: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rival {
    my_score: Option<f64>,
    rival: Option<Ahead>,
    state: Option<String>,
}

#[derive(Deserialize)]
struct Ahead {
    name: String,
    score: f64,
    rank: i64,
}

// ─── What is asked ───────────────────────────────────────────────────────────

fn recent(address: &Address) -> bool {
    address.query("sort") == Some("recent")
}

fn tricks_open(address: &Address) -> bool {
    address.param("game") == "nightrail" && address.query("tricks") == Some("1")
}

fn part(address: &Address) -> String {
    let game = href("", &[("game", Some(address.param("game")))]);
    game.trim_start_matches("?game=").to_owned()
}

pub fn asks(address: &Address) -> Vec<String> {
    let game = part(address);
    let mut asks = vec![format!("/api/games/{game}/page"), format!("/api/arcade/backlog?gameId={game}")];
    if recent(address) {
        asks.push(format!("/api/games/{game}/reviews?sort=recent"));
    }
    if tricks_open(address) {
        asks.push("/api/nightrail/tricks".to_owned());
    }
    asks
}

pub fn member_asks(address: &Address) -> Vec<String> {
    vec!["/api/games/library".to_owned(), format!("/api/arcade/rival?gameId={}", part(address))]
}

// ─── Words ───────────────────────────────────────────────────────────────────

/// "42 min" under an hour, "10.5 h" above (`formatPlaytime`).
fn playtime(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0 min".to_owned();
    }
    if seconds < 3600.0 {
        return format!("{} min", (seconds / 60.0).floor());
    }
    // A quarter is exact in binary; `toFixed` rounds it up where Rust rounds it to even.
    let nudge = if seconds % 1800.0 == 900.0 { 0.01 } else { 0.0 };
    format!("{:.1} h", seconds / 3600.0 + nudge)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn date(at: &str) -> String {
    Moment::read(at).map_or_else(|| at.to_owned(), |at| at.day(Day::Medium))
}

/// `formatDurationMs`.
fn duration(ms: f64) -> String {
    let total = (ms / 1000.0).round() as i64;
    let (m, s) = (total / 60, total % 60);
    if m > 0 { format!("{m}m {s}s") } else { format!("{s}s") }
}

fn number(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    grouped(&rounded.to_string())
}

// ─── The page ────────────────────────────────────────────────────────────────

pub fn game_page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let fixed_all = statics(answers)?;
    let id = address.param("game");
    let fixed = fixed_all.titles.get(id)?;
    let mut hub: Hub = answers.found(0)?;
    let user = use_user();
    if hub.signed_in != user.is_some() || hub.game_id != id {
        return None;
    }
    let is_game = hub.kind == "game";
    if hub.signed_in && is_game && fixed.scored && hub.personal_bests.is_none() {
        return None;
    }
    // In the order `asks` and `member_asks` name them.
    let mut at = 1;
    let backlog: Option<Backlog> = answers.found(at);
    at += 1;
    if recent(address) {
        let sorted: Reviews = answers.found(at)?;
        (hub.reviews, hub.agg) = (sorted.reviews, sorted.agg);
        at += 1;
    }
    let tricks: Option<Option<Tricks>> = tricks_open(address).then(|| {
        let tricks = answers.found(at);
        at += 1;
        tricks
    });
    let (mine, rival): (Option<Member>, Option<Rival>) = match &user {
        Some(_) => (Some(answers.found::<Library>(at)?.member?), answers.found(at + 1)),
        None => (None, None),
    };

    let t = use_t("games-hub");
    let path = format!("/games/{id}");
    let head = head(fixed, &hub);
    let side = sidebar(t, address, id, mine.as_ref(), &fixed_all.icons);
    let notice = mine.as_ref().filter(|m| owes_notice(m)).map(|_| notice(t));
    let article = article(t, address, fixed_all, fixed, &hub, mine.as_ref(), backlog, rival, tricks);
    let pending = mine.as_ref().map_or(0, |m| m.pending_trades as usize);
    let body = view! {
        <div class="stm-lib" data-gp-page="">
            {side}
            <main class="stm-main">
                {notice}
                <div class="stm-enter">{article}</div>
            </main>
        </div>
    };
    drawn(shell(&path, "library", pending, body.into_any())).map(|d| d.with_head(head))
}

fn head(fixed: &Fixed, hub: &Hub) -> Head {
    let from = &fixed.head;
    let game = hub.kind == "game";
    let mut json_ld = from.ld.clone();
    if game
        && hub.agg.count > 0
        && let Some(Value::Object(first)) = json_ld.first_mut()
    {
        let rating = json!({
            "@type": "AggregateRating", "ratingValue": hub.agg.average, "ratingCount": hub.agg.count,
            "bestRating": 5, "worstRating": 1,
        });
        first.insert("aggregateRating".to_owned(), rating);
    }
    let url = match from.image.starts_with('/') {
        true => format!("{SITE}{}", from.image),
        false => from.image.clone(),
    };
    Head {
        title: from.title.clone(),
        description: from.description.clone(),
        path: from.path.clone(),
        kind: if game { "article" } else { "" },
        image: Some(Image { url, size: Some((1200, 630)), alt: Some(from.alt.clone()) }),
        hidden: !game,
        json_ld,
        ..Head::default()
    }
}

fn notice(t: T) -> AnyView {
    view! {
        <aside class="stm-notice" aria-label=t.s("playtime-notice-label", "Playtime visibility")>
            {icon(Icon::Eye, "")}
            <p>{t.s("playtime-notice-body", "Your playtime is now visible to other signed-in members. You can change who sees it.")}</p>
            <a href="/settings/privacy" class="stm-btn stm-btn-ghost">{t.s("playtime-notice-change", "Change")}</a>
            <button type="button" class="stm-btn stm-btn-ghost" data-act="gp-dismiss">{t.s("playtime-notice-dismiss", "Got it")}</button>
        </aside>
    }
    .into_any()
}

// ─── The library's list ──────────────────────────────────────────────────────

fn sidebar(t: T, address: &Address, current: &str, mine: Option<&Member>, icons: &HashMap<String, String>) -> AnyView {
    let access_t = use_t("game-access");
    let kind = ["game", "app"].into_iter().find(|k| address.query("kind") == Some(k)).unwrap_or("");
    let chosen = |name: &str, all: &[&'static str]| -> Vec<&'static str> {
        let wanted: Vec<_> = address.query(name).unwrap_or_default().split(',').collect();
        all.iter().copied().filter(|option| wanted.contains(option)).collect()
    };
    let (play, access) = (chosen("play", &PLAY), chosen("access", &ACCESS));
    let kinds = [
        ("", t.s("steam-filter-all", "All")),
        ("game", t.s("steam-filter-games", "Games")),
        ("app", t.s("steam-filter-apps", "Apps")),
    ]
    .map(|(value, label)| {
        view! {
            <button type="button" data-act="gp-kind" data-kind=value aria-pressed=if value == kind { "true" } else { "false" }>{label}</button>
        }
    })
    .collect_view();

    let play_words = [
        access_t.s("filter-play-keyboard", "Keyboard only"),
        access_t.s("filter-play-touch", "Touch"),
        access_t.s("filter-play-gamepad", "Gamepad"),
    ];
    let access_words = [
        access_t.s("filter-access-no-flashing", "No flashing"),
        access_t.s("filter-access-no-timed-input", "No timed input"),
        access_t.s("filter-access-assists", "Assists"),
        access_t.s("filter-access-remappable", "Remappable controls"),
        access_t.s("filter-access-colorblind", "Colour-blind safe"),
        access_t.s("filter-access-subtitles", "Subtitles"),
    ];
    let clear = access_t.s("filter-clear", "Clear");
    let menu = |name: &'static str,
                label: &'static str,
                options: &[&'static str],
                words: &[&'static str],
                on: &[&str]| {
        let rows = options
            .iter()
            .zip(words)
            .map(|(option, word)| {
                view! {
                    <label class="stm-collmenu-row">
                        <input type="checkbox" data-filter-option=*option checked=on.contains(option) />
                        {*word}
                    </label>
                }
            })
            .collect_view();
        view! {
            <details class="stm-collmenu stm-filtermenu" data-shut-outside="" data-filter-menu=name data-active=(!on.is_empty()).then_some("true")>
                <summary>
                    <span>{label}</span>
                    <span class="stm-filtermenu-count" hidden=on.is_empty()>{on.len()}</span>
                    {icon(Icon::ChevronDown, "")}
                </summary>
                <div class="stm-collmenu-panel" role="group" aria-label=label>
                    {rows}
                    <button type="button" class="stm-btn stm-filtermenu-clear" data-act="gp-clear" hidden=on.is_empty()>{clear}</button>
                </div>
            </details>
        }
    };
    let play_menu = menu("play", access_t.s("filter-play-label", "Can be played with"), &PLAY, &play_words, &play);
    let access_menu =
        menu("access", access_t.s("filter-access-label", "Accessibility"), &ACCESS, &access_words, &access);

    let search = t.s("steam-search", "Search games and apps");
    view! {
        <nav class="stm-side" data-hide-on-phone="true" aria-label=t.s("steam-list-label", "Games and apps")>
            <div class="stm-side-head">
                <a href="/games" class="stm-home-row">{icon(Icon::Home, "")}{t.s("steam-library-home", "Home")}</a>
                <label class="stm-search">
                    {icon(Icon::Search, "")}
                    <span class="stm-sr">{search}</span>
                    <input type="search" class="field-bare" placeholder=search data-gp-search="" />
                </label>
                <div class="stm-kinds" role="group" aria-label=t.s("steam-filter-label", "Show")>{kinds}</div>
                <div class="stm-access-filters">
                    {play_menu}
                    {access_menu}
                    <p class="stm-sr" role="status" aria-live="polite" data-matches=access_t.s("filter-count", "Matching titles: {{n}}")></p>
                </div>
            </div>
            {list(t, (kind, &play, &access), current, mine, icons)}
        </nav>
    }
    .into_any()
}

/// One row. A title in several sections has a row in each.
fn row(
    t: T,
    icons: &HashMap<String, String>,
    title: &super::games::Title,
    shown: bool,
    current: &str,
    favorite: bool,
) -> AnyView {
    let add = t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &title.title)]).into_owned();
    let remove = t.with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &title.title)]).into_owned();
    let label = if favorite { remove.clone() } else { add.clone() };
    let art = icons.get(&title.id).cloned().unwrap_or_default();
    view! {
        <li class="stm-row-wrap" data-id=title.id.clone() data-app=(!title.game).then_some("") data-words=title.words.clone()
            data-play=title.play.join(" ") data-access=title.access.join(" ") hidden=!shown style=(!shown).then_some("display:none")>
            <a href=localized(&format!("/games/{}", title.id)) class="stm-row" aria-current=(title.id == current).then_some("page")>
                <span class="contents" inner_html=art></span>
                <span>{title.title.clone()}</span>
            </a>
            <button type="button" class="stm-fav" data-act="gp-fav" aria-pressed=if favorite { "true" } else { "false" }
                aria-label=label data-add=add data-remove=remove>
                {icon(Icon::Star, "")}
            </button>
        </li>
    }
    .into_any()
}

fn list(
    t: T,
    (kind, play, access): (&str, &[&str], &[&str]),
    current: &str,
    mine: Option<&Member>,
    icons: &HashMap<String, String>,
) -> AnyView {
    let filtering = !play.is_empty() || !access.is_empty();
    let titles = &catalogue().items;
    let collection = |name: &str| mine.and_then(|m| m.collections.iter().find(|c| c.name == name));
    let favorites: Vec<&str> =
        collection("favorites").map(|c| c.ids.iter().map(String::as_str).collect()).unwrap_or_default();
    let keeps = |title: &super::games::Title| {
        let has = |wanted: &[&str], met: &[String]| wanted.iter().all(|o| met.iter().any(|m| m == o));
        (kind.is_empty() || (kind == "game") == title.game) && has(play, &title.play) && has(access, &title.access)
    };
    let section = |key: String, label: String, ids: &dyn Fn(&super::games::Title) -> bool| {
        let rows: Vec<_> = titles.iter().filter(|x| ids(x)).collect();
        let count = rows.iter().filter(|x| keeps(x)).count();
        let rows = rows
            .into_iter()
            .map(|x| row(t, icons, x, keeps(x), current, favorites.contains(&x.id.as_str())))
            .collect_view();
        view! {
            <section data-sec=key hidden=count == 0>
                <h2>
                    <button type="button" class="stm-fold" data-act="gp-fold" aria-expanded="true">
                        <span data-fold="open">{icon(Icon::Minus, "")}</span>
                        <span data-fold="shut" hidden="">{icon(Icon::Plus, "")}</span>
                        {label} " " <span data-count="">"(" {count} ")"</span>
                    </button>
                </h2>
                <ul>{rows}</ul>
            </section>
        }
        .into_any()
    };
    let favorite_label = t.s("steam-section-favorites", "Favorites").to_owned();
    let custom = mine.map(|m| {
        m.collections
            .iter()
            .filter(|c| c.name != "favorites")
            .map(|c| section(format!("c:{}", c.name), c.name.clone(), &|x| c.ids.contains(&x.id)))
            .collect_view()
    });
    let none = !titles.iter().any(&keeps);
    let empty_words = match filtering {
        true => use_t("game-access").s("filter-empty", "No game claims all of those. Turn one off to see more."),
        false => t.s("steam-empty", "Nothing matches that search."),
    };
    view! {
        <div class="stm-list" data-gp-list="">
            {section("favorites".to_owned(), favorite_label, &|x| favorites.contains(&x.id.as_str()))}
            {custom}
            {section("games".to_owned(), t.s("steam-section-games", "Games").to_owned(), &|x| x.game && !favorites.contains(&x.id.as_str()))}
            {section("apps".to_owned(), t.s("steam-section-apps", "Apps").to_owned(), &|x| !x.game && !favorites.contains(&x.id.as_str()))}
            <p class="stm-empty" hidden=!none data-gp-empty="" data-searched=t.s("steam-empty", "Nothing matches that search.")
                data-filtered=use_t("game-access").s("filter-empty", "No game claims all of those. Turn one off to see more.")>
                {empty_words}
            </p>
        </div>
    }
    .into_any()
}

// ─── The title ───────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn article(
    t: T,
    address: &Address,
    all: &'static Statics,
    fixed: &'static Fixed,
    hub: &Hub,
    mine: Option<&Member>,
    backlog: Option<Backlog>,
    rival: Option<Rival>,
    tricks: Option<Option<Tricks>>,
) -> AnyView {
    let id = hub.game_id.clone();
    let path = format!("/games/{id}");
    let is_game = hub.kind == "game";
    let signed = hub.signed_in;
    let off_site = !hub.play_href.starts_with('/') || hub.play_href.starts_with("//");
    let away = off_site || fixed.downloads.is_some();
    let extras = &hub.extras;
    let total = extras.achievements.len();
    let done = extras.achievements.iter().filter(|a| a.unlocked).count();
    let updates_t = use_t("game-updates");
    let about = fixed
        .about
        .as_ref()
        .map(|(key, english)| use_t("seo").s(key, english.as_str()).to_owned())
        .unwrap_or_else(|| hub.description.clone());

    let play = match &fixed.downloads {
        Some(systems) => download(t, &id, systems),
        None => {
            let label = if is_game { t.s("play", "Play") } else { t.s("steam-launch", "Launch") };
            view! {
                <a class="stm-btn stm-btn-play" href=hub.play_href.clone() target=off_site.then_some("_blank")
                    rel=off_site.then_some("noopener noreferrer")>
                    {icon(Icon::Play, "")}{label}
                </a>
            }
            .into_any()
        }
    };
    let follow = hub.updates.as_ref().filter(|_| signed).map(|u| {
        let on = u.follow.following;
        view! {
            <button type="button" class="stm-btn" aria-pressed=if on { "true" } else { "false" } data-act="follow" data-game=id.clone()
                data-on=updates_t.s("following", "Following") data-off=updates_t.s("follow", "Follow")
                data-failed=updates_t.s("follow-failed", "Could not change that. Try again.")>
                <span data-bell="off" hidden=on>{icon(Icon::Bell, "")}</span>
                <span data-bell="on" hidden=!on>{icon(Icon::BellRing, "")}</span>
                <span data-label="">{if on { updates_t.s("following", "Following") } else { updates_t.s("follow", "Follow") }}</span>
            </button>
        }
    });
    let time_label = match is_game {
        true => t.s("steam-play-time", "Play time"),
        false => t.s("steam-time-used", "Time used"),
    };
    let stats = (!away).then(|| {
        let own = match signed {
            true => {
                let activity = extras.activity.as_ref();
                let last = activity.and_then(|a| a.last_played_at.as_deref()).and_then(Moment::read);
                let last = match last {
                    None => t.s("steam-never", "Never").to_owned(),
                    Some(at) => match now_ms().div_euclid(86_400_000) - at.ms().div_euclid(86_400_000) {
                        ..=0 => t.s("steam-today", "Today").to_owned(),
                        1 => t.s("steam-yesterday", "Yesterday").to_owned(),
                        days => counted(t, "steam-days-ago", "{{n}} day ago", "{{n}} days ago", days),
                    },
                };
                view! {
                    <div><dt>{time_label}</dt><dd>{playtime(activity.map_or(0.0, |a| a.total_seconds))}</dd></div>
                    <div><dt>{t.s("steam-last-played", "Last played")}</dt><dd>{last}</dd></div>
                    {(total > 0).then(|| view! {
                        <div><dt>{t.s("steam-achievements", "Achievements")}</dt><dd>{done} " / " {total}</dd></div>
                    })}
                }
                .into_any()
            }
            false => view! {
                <div>
                    <dt>{time_label}</dt>
                    <dd class="stm-stat-note">{t.s("steam-signin-track", "Sign in to track your time and progress.")}</dd>
                </div>
            }
            .into_any(),
        };
        let rating = (is_game && hub.agg.count > 0).then(|| {
            view! {
                <div>
                    <dt>{t.s("rating", "Rating")}</dt>
                    <dd>{hub.agg.average.to_string()} " " <span class="stm-muted">"(" {hub.agg.count} ")"</span></dd>
                </div>
            }
        });
        view! { <dl class="stm-stats">{own}{rating}</dl> }
    });
    let link = |show: bool, to: String, label: &'static str| show.then(|| view! { <a href=to>{label}</a> });

    let cards = extras.cards.as_ref().map(|c| trading_cards(t, &id, &hub.title, hub.hue, c));
    let bests = hub
        .personal_bests
        .as_ref()
        .filter(|b| is_game && signed && fixed.scored && !b.rows.is_empty())
        .map(personal_bests);
    let trick = (id == "nightrail").then(|| trick_board(hub.trick_of_the_week.as_ref(), signed, tricks));
    let game_parts = is_game.then(|| {
        view! {
            <div class="stm-legacy">{tracker(signed, backlog, rival)}</div>
            {reviews(t, address, all, hub, &path)}
            {guides(t, &id, &hub.guides, signed)}
            {hub.replays.as_ref().map(|r| replays(r))}
            {hub.ai_enabled.then(|| view! { <div class="stm-legacy">{how_to_play()}</div> })}
        }
    });

    view! {
        <article class="stm-hub" data-gp=id.clone() data-signed=signed.then_some("")>
            <a href="/games" class="stm-back stm-back-phone">{icon(Icon::ArrowLeft, "")}{t.s("steam-back-library", "Library")}</a>
            <div class="contents" inner_html=fixed.hero.clone()></div>
            <div class="stm-actionbar">
                {play}
                {mine.map(|m| collection_menu(t, &id, m))}
                {follow}
                {stats}
            </div>
            <nav class="stm-hubnav" aria-label=t.s("steam-hub-nav", "On this page")>
                {link(total > 0, "#achievements".to_owned(), t.s("steam-achievements", "Achievements"))}
                {link(extras.cards.is_some(), "#cards".to_owned(), t.s("steam-trading-cards", "Trading Cards"))}
                {link(!away, "#friends".to_owned(), t.s("steam-friends-short", "Friends"))}
                {link(hub.updates.is_some(), "#updates".to_owned(), updates_t.s("updates", "Updates"))}
                {link(is_game, "#reviews".to_owned(), t.s("reviews", "Reviews"))}
                {link(is_game, "#guides".to_owned(), t.s("guides", "Player guides"))}
                <a href=format!("/games/hub/{id}")>{t.s("steam-hub-heading", "Community Hub")}</a>
                {link(fixed.in_store, format!("/games/store/{id}"), t.s("steam-store-page", "Store page"))}
                <a href="#community">{t.s("steam-community", "Community")}</a>
            </nav>
            <div class="stm-hub-cols">
                <div class="stm-hub-main">
                    {(!away).then(|| achievements(t, all, &extras.achievements, signed))}
                    {cards}
                    {bests}
                    {trick.map(|trick| view! { <div class="stm-legacy">{trick}</div> })}
                    {hub.updates.as_ref().map(|u| patch_notes(&id, &u.notes))}
                    {game_parts}
                </div>
                <aside class="stm-hub-side">
                    <section class="stm-card" aria-labelledby="stm-about-h">
                        <h2 id="stm-about-h" class="stm-card-head">{t.s("steam-about", "About")}</h2>
                        <p class="stm-about">{about}</p>
                        <ul class="stm-tags" aria-label=t.s("steam-tags", "Tags")>
                            {hub.tags.iter().map(|tag| view! { <li>{tag.clone()}</li> }).collect_view()}
                        </ul>
                    </section>
                    {fixed.caps.as_ref().filter(|_| is_game).map(|caps| playing(fixed, caps))}
                    {also_played(t, all, &hub.also_played)}
                    {(!away).then(|| friends(t, &extras.friends, signed, is_game))}
                    {community(t, &extras.communities, if away { &[] } else { &extras.top_players })}
                </aside>
            </div>
        </article>
    }
    .into_any()
}

fn download(t: T, id: &str, systems: &[String]) -> AnyView {
    let name = |s: &str| match s {
        "windows" => "Windows",
        "mac" => "macOS",
        _ => "Linux",
    };
    let words = t.s("steam-download-for", "Download for {{system}}");
    let rows = systems
        .iter()
        .map(|s| {
            view! {
                <li>
                    <a class="stm-collmenu-row" href=format!("/api/games/{id}/download?system={s}") data-system=s.clone()
                        aria-label=words.replace("{{system}}", name(s))>
                        <bdi>{name(s)}</bdi>
                        {icon(Icon::Download, "")}
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <div class="stm-get">
            <a class="stm-btn stm-btn-play stm-get-go" href=format!("/api/games/{id}/download")>
                {icon(Icon::Download, "")}{t.s("steam-download", "Download")}
            </a>
            <details class="stm-collmenu stm-get-menu" data-shut-outside="">
                <summary class="stm-btn stm-btn-play" aria-label=t.s("steam-download-system", "Choose your system")>
                    <bdi data-own=""></bdi>
                    {icon(Icon::ChevronDown, "")}
                </summary>
                <ul class="stm-collmenu-panel">{rows}</ul>
            </details>
        </div>
    }
    .into_any()
}

fn collection_menu(t: T, id: &str, mine: &Member) -> AnyView {
    let tick = |name: &str, label: String| {
        let on = mine.collections.iter().any(|c| c.name == name && c.ids.iter().any(|x| x == id));
        view! {
            <label class="stm-collmenu-row">
                <input type="checkbox" data-coll=name.to_owned() checked=on />
                {label}
            </label>
        }
    };
    let favorites = tick("favorites", t.s("steam-section-favorites", "Favorites").to_owned());
    let custom =
        mine.collections.iter().filter(|c| c.name != "favorites").map(|c| tick(&c.name, c.name.clone())).collect_view();
    let new = t.s("steam-collections-new", "New collection");
    view! {
        <details class="stm-collmenu">
            <summary class="stm-btn">{icon(Icon::FolderPlus, "")}{t.s("steam-collections-add", "Add to collection")}</summary>
            <div class="stm-collmenu-panel" data-gp-colls="" data-err=t.s("steam-collections-err", "Could not update your collections.")
                data-err-many=t.s("steam-collections-err-many", "You have too many collections.")
                data-err-name=t.s("steam-collections-err-name", "Choose a different name for the collection.")>
                <div data-gp-ticks="">{favorites}{custom}</div>
                <form class="stm-collmenu-new" data-gp-new="">
                    <label for="gp-new-coll" class="stm-sr">{new}</label>
                    <input id="gp-new-coll" class="stm-input" maxlength="40" placeholder=new autocomplete="off" />
                    <button type="submit" class="stm-btn" disabled="">{t.s("steam-collections-create", "Create")}</button>
                </form>
            </div>
        </details>
    }
    .into_any()
}

fn achievements(t: T, all: &Statics, items: &[Achievement], signed: bool) -> Option<AnyView> {
    if items.is_empty() {
        return None;
    }
    let done = items.iter().filter(|a| a.unlocked).count();
    let pct = (done as f64 / items.len() as f64 * 100.0).round() as i64;
    let title = t.s("steam-achievements", "Achievements");
    let summary = match signed {
        true => view! {
            <div class="stm-ach-summary">
                <span>
                    {t.with("steam-ach-summary", "You have unlocked {{done}} of {{total}} ({{pct}}%)",
                        &[("done", &done), ("total", &items.len()), ("pct", &pct)]).into_owned()}
                </span>
                <div class="stm-bar" role="progressbar" aria-valuemin="0" aria-valuemax=items.len() aria-valuenow=done aria-label=title>
                    <div class="stm-bar-fill" style=format!("width:{pct}%")></div>
                </div>
            </div>
        }
        .into_any(),
        false => view! {
            <p class="stm-muted stm-card-note">{t.s("steam-ach-signin", "Sign in to see which of these you have unlocked.")}</p>
        }
        .into_any(),
    };
    let rows = items
        .iter()
        .map(|a| {
            let badge = all.badges.get(&a.id).map(|b| b[usize::from(a.unlocked)].clone()).unwrap_or_default();
            let p = a.progress.min(a.target as f64);
            let progress = (signed && a.target > 1 && !a.unlocked).then(|| {
                let width = (p / a.target as f64 * 100.0).round() as i64;
                view! {
                    <div class="stm-ach-progress">
                        <div class="stm-bar stm-bar-thin" role="progressbar" aria-valuemin="0" aria-valuemax=a.target aria-valuenow=p.to_string() aria-label=a.name.clone()>
                            <div class="stm-bar-fill" style=format!("width:{width}%")></div>
                        </div>
                        <span>{p.to_string()} " / " {a.target}</span>
                    </div>
                }
            });
            let state = match a.unlocked {
                true => t.s("steam-ach-unlocked", "Unlocked"),
                false => t.s("steam-ach-locked", "Locked"),
            };
            view! {
                <li class="stm-ach" data-unlocked=if a.unlocked { "true" } else { "false" }>
                    <span class="contents" inner_html=badge></span>
                    <div class="stm-ach-body">
                        <h3>{a.name.clone()}</h3>
                        <p>{a.description.clone()}</p>
                        {progress}
                    </div>
                    <span class="stm-ach-state">{state}</span>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <section id="achievements" class="stm-card" aria-labelledby="stm-ach-h">
                <h2 id="stm-ach-h" class="stm-card-head">{title}</h2>
                {summary}
                <ul class="stm-ach-list">{rows}</ul>
            </section>
        }
        .into_any(),
    )
}

fn trading_cards(t: T, id: &str, title: &str, hue: i64, cards: &Cards) -> AnyView {
    let held = |list: &[i64], i: usize| list.get(i).copied().unwrap_or(0);
    let have = cards.owned.iter().filter(|n| **n > 0).count();
    let set = (0..6)
        .map(|i| {
            let (own, foil) = (held(&cards.owned, i), held(&cards.foil_owned, i));
            let count = own + foil;
            view! {
                <li>
                    {sized_card(id, title, hue, i as i64, (count > 0, own == 0 && foil > 0), 104, i)}
                    {(count > 1).then(|| view! { <span class="stm-cardcount">"×" {count}</span> })}
                </li>
            }
        })
        .collect_view();
    let drops = match cards.drops_remaining {
        n if n > 0 => t
            .s("steam-drops-left", "Card drops remaining: {{n}}. Keep playing to earn them.")
            .replace("{{n}}", &n.to_string()),
        _ => t.s("steam-drops-done", "You have earned every card drop for this title.").to_owned(),
    };
    let level = t
        .with("steam-badge-level", "Badge level {{level}} of {{max}}", &[("level", &cards.badge_level), ("max", &5)])
        .into_owned();
    let craft = |foil: bool, shut: bool, label: String| {
        view! {
            <button type="button" class="stm-btn stm-btn-blue" data-act="gp-craft" data-foil=if foil { "true" } else { "false" }
                disabled=shut data-done=t.s("steam-craft-done", "Badge crafted.")
                data-failed=t.s("steam-craft-failed", "Could not craft the badge.")>
                {label}
            </button>
        }
    };
    view! {
        <section id="cards" class="stm-card" aria-labelledby="stm-cards-h" data-gp-part="cards">
            <h2 id="stm-cards-h" class="stm-card-head">
                {t.s("steam-trading-cards", "Trading Cards")}
                <span class="stm-count">{t.with("steam-cards-have", "{{have}} of {{total}}", &[("have", &have), ("total", &6)]).into_owned()}</span>
            </h2>
            <ul class="stm-cardset">{set}</ul>
            <p class="stm-card-note stm-muted">{drops}</p>
            <div class="stm-card-foot">
                <span>{level}</span>
                {craft(false, !cards.can_craft, t.s("steam-craft-badge", "Craft badge (+{{xp}} XP)").replace("{{xp}}", "100"))}
                {cards.can_craft_foil.then(|| craft(true, false, t.s("steam-craft-foil", "Craft foil badge").to_owned()))}
                <a href="/games/inventory" class="stm-link">{t.s("steam-view-inventory", "Inventory")}</a>
            </div>
        </section>
    }
    .into_any()
}

// ─── Your bests ──────────────────────────────────────────────────────────────

const WIDE: f64 = 640.0;
const TALL: f64 = 260.0;
/// Left, right, top, bottom.
const PAD: [f64; 4] = [48.0, 14.0, 14.0, 30.0];
const INK: &str = "var(--chart-ink, var(--site-text))";
const INK_2: &str = "var(--chart-ink-2, var(--site-text-muted))";
const RULE: &str = "var(--chart-rule, var(--site-border))";

/// `niceTicks` (`components/ui/line-chart.tsx`).
fn ticks(mut min: f64, mut max: f64) -> Vec<f64> {
    if min == max {
        let pad = if min == 0.0 { 1.0 } else { min.abs() * 0.1 };
        (min, max) = (min - pad, max + pad);
    }
    let raw = (max - min) / 4.0;
    let magnitude = 10f64.powf(raw.log10().floor());
    let norm = raw / magnitude;
    let step = magnitude * [1.0, 2.0, 5.0].into_iter().find(|s| norm <= *s).unwrap_or(10.0);
    let mut out = Vec::new();
    let mut v = (min / step).floor() * step;
    while v <= (max / step).ceil() * step + step / 2.0 && out.len() < 16 {
        out.push((v / step).round() * step);
        v += step;
    }
    out
}

fn score(value: f64, lower: bool) -> String {
    if lower { duration(value) } else { number(value) }
}

/// A change with its sign; a time's is in seconds (`formatChange`).
fn change(delta: f64, lower: bool) -> String {
    let (value, unit) = match lower {
        true => ((delta / 100.0).round() / 10.0, "s"),
        false => (delta, ""),
    };
    let sign = if value > 0.0 { "+" } else { "" };
    [sign, &number(value), unit].concat()
}

fn personal_bests(bests: &Bests) -> AnyView {
    let t = use_t("personal-bests");
    let lower = bests.lower_is_better;
    let mut oldest: Vec<(i64, f64, Option<f64>)> =
        bests.rows.iter().filter_map(|r| Some((Moment::read(&r.at)?.ms(), r.score, r.previous))).collect();
    oldest.sort_by_key(|r| r.0);
    let mut points: Vec<(i64, f64)> = Vec::new();
    let mut held = None;
    for &(at, value, _) in &oldest {
        if let Some(held) = held
            && held != value
        {
            points.push((at - 1, held));
        }
        points.push((at, value));
        held = Some(value);
    }
    let now = now_ms();
    let past: Vec<_> = oldest.iter().filter(|r| r.0 <= now).collect();
    let thirty = past
        .iter()
        .find(|r| r.0 >= now - 30 * 86_400_000)
        .zip(past.last())
        .map(|(first, last)| last.1 - first.2.unwrap_or(first.1));

    let day = |ms: i64| Moment::from_ms(ms).day(Day::Medium);
    let low = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let high = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let marks = if points.is_empty() { vec![0.0, 1.0] } else { ticks(low, high) };
    let (from, to) = (marks[0], marks[marks.len() - 1]);
    let inner = WIDE - PAD[0] - PAD[1];
    let count = points.len();
    let px = |i: usize| PAD[0] + if count > 1 { i as f64 / (count - 1) as f64 * inner } else { inner / 2.0 };
    let span = if to == from { 1.0 } else { to - from };
    let py = |y: f64| PAD[2] + (1.0 - (y - from) / span) * (TALL - PAD[2] - PAD[3]);

    let grid = marks
        .iter()
        .map(|&v| {
            view! {
                <g>
                    <line x1=PAD[0] x2=WIDE - PAD[1] y1=py(v) y2=py(v) stroke=RULE stroke-width="1"></line>
                    <text x=PAD[0] - 6.0 y=py(v) text-anchor="end" dominant-baseline="middle" font-size="11" fill=INK_2>{score(v, lower)}</text>
                </g>
            }
        })
        .collect_view();
    let mut named = vec![0, count.saturating_sub(1) / 2, count.saturating_sub(1)];
    named.dedup();
    let days = named
        .into_iter()
        .filter_map(|i| {
            let anchor = match i {
                0 if count > 1 => "start",
                i if i + 1 == count && count > 1 => "end",
                _ => "middle",
            };
            points.get(i).map(
                |p| view! { <text x=px(i) y=TALL - 8.0 text-anchor=anchor font-size="11" fill=INK_2>{day(p.0)}</text> },
            )
        })
        .collect_view();
    let drawn_line =
        points.iter().enumerate().map(|(i, p)| format!("{},{}", px(i), py(p.1))).collect::<Vec<_>>().join(" ");
    let series = t.s("series-best", "Best");
    let label = t.s("chart-label", "Your best over time");
    let summary = match points.first().zip(points.last()) {
        Some((first, last)) => t
            .with(
                "chart-series-summary",
                "{{label}}: from {{first}} to {{last}}, lowest {{min}}, highest {{max}}.",
                &[
                    ("label", &series),
                    ("first", &score(first.1, lower)),
                    ("last", &score(last.1, lower)),
                    ("min", &score(low, lower)),
                    ("max", &score(high, lower)),
                ],
            )
            .into_owned(),
        None => String::new(),
    };
    let radius = if count > 120 { "5" } else { "8" };
    let stops = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let reading = format!("{}: {series} {}", day(p.0), score(p.1, lower));
            view! {
                <circle cx=px(i) cy=py(p.1) r=radius role="img" fill="transparent"
                    tabindex=if i + 1 == count { "0" } else { "-1" } aria-label=reading></circle>
            }
        })
        .collect_view();
    let cells = points
        .iter()
        .map(|p| {
            view! {
                <tr class="border-b" style=format!("border-color:{RULE}")>
                    <th scope="row" class="py-1.5 pr-3 font-normal">{day(p.0)}</th>
                    <td class="py-1.5 pr-3 text-right font-mono">{score(p.1, lower)}</td>
                </tr>
            }
        })
        .collect_view();

    let rows = |list: &[Best]| {
        let items = list
            .iter()
            .map(|r| {
                let said = match r.previous {
                    None => t.s("first-score", "First score").to_owned(),
                    Some(previous) => change(r.score - previous, lower),
                };
                view! {
                    <li class="stm-pb-row">
                        <time class="stm-pb-date" datetime=r.at.clone()>{date(&r.at)}</time>
                        <span class="stm-pb-score">{score(r.score, lower)}</span>
                        <span class="stm-pb-change">{said}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ol class="stm-pb-rows">{items}</ol> }
    };
    let latest = bests.rows.first().map(|r| score(r.score, lower));
    let in_thirty = thirty.filter(|d| *d != 0.0).map(|d| {
        view! { <span class="stm-pb-note">{t.s("improvement-30", "{{change}} in 30 days").replace("{{change}}", &change(d, lower))}</span> }
    });
    let described = t
        .count("all-description", "{{n}} record, newest first.", "{{n}} records, newest first.", bests.rows.len())
        .replace("{{n}}", &bests.rows.len().to_string());
    let table = t.s("chart-show-table", "Show as table");

    view! {
        <section id="your-bests" class="stm-card" aria-labelledby="stm-pb-h">
            <h2 id="stm-pb-h" class="stm-card-head">{t.s("title", "Your bests")}</h2>
            <div class="stm-pb">
                <p class="stm-pb-head">
                    <span class="stm-pb-best">
                        <span class="stm-pb-note">{t.s("current-best", "Current best")} " "</span>
                        {latest}
                    </span>
                    {in_thirty}
                </p>
                <figure class="m-0">
                    <div class="flex items-center justify-between gap-3">
                        <figcaption class="t-label">{label}</figcaption>
                        <button type="button" data-slot="button" class=Variant::Ghost.class(Size::Sm) aria-pressed="false" data-act="gp-table"
                            data-chart=t.s("chart-show-chart", "Show as chart") data-table=table>
                            {table}
                        </button>
                    </div>
                    <div class="mt-2 max-h-72 overflow-auto" data-chart-table="" hidden="">
                        <table class="w-full text-left text-sm">
                            <caption class="sr-only">{label}</caption>
                            <thead>
                                <tr class="border-b" style=format!("border-color:{RULE}")>
                                    <th scope="col" class="py-1.5 pr-3 font-medium">{t.s("chart-table-date", "Date")}</th>
                                    <th scope="col" class="py-1.5 pr-3 text-right font-medium">{series}</th>
                                </tr>
                            </thead>
                            <tbody>{cells}</tbody>
                        </table>
                    </div>
                    <div data-chart-drawn="">
                        <div class="relative mt-2">
                            <svg viewBox="0 0 640 260" preserveAspectRatio="xMidYMid meet" role="img" aria-label=format!("{label}. {summary}") class="block h-auto w-full">
                                {grid}
                                {days}
                                {(count > 1).then(|| view! {
                                    <polyline points=drawn_line fill="none" stroke=INK stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"></polyline>
                                })}
                                {(count == 1).then(|| points.first().map(|p| view! { <circle cx=px(0) cy=py(p.1) r="3" fill=INK></circle> }))}
                            </svg>
                            <svg viewBox="0 0 640 260" preserveAspectRatio="xMidYMid meet" role="group" aria-label=t.s("chart-points", "Records") class="absolute inset-0 block h-full w-full" data-gp-points="">
                                {stops}
                            </svg>
                        </div>
                        <p class="t-meta mt-1 min-h-[1.2em]" aria-live="polite" data-reading=""></p>
                    </div>
                </figure>
                {rows(&bests.rows[..bests.rows.len().min(10)])}
                <div class="stm-pb-actions">
                    <button type="button" data-slot="button" class=Variant::Ghost.class(Size::Sm) data-act="gp-all">{t.s("show-all", "Show all")}</button>
                </div>
            </div>
            <template data-gp-all="">
                <div class=crate::islands::dialog::HEADER>
                    <h2 data-dialog-title="" class="t-heading">{t.s("all-title", "All your records")}</h2>
                    <p data-dialog-description="" class="text-sm text-site-text-muted">{described}</p>
                </div>
                <div class="stm-pb max-h-[60vh] overflow-y-auto">{rows(&bests.rows)}</div>
                <div class="stm-pb-actions">
                    <button type="button" data-slot="button" class=Variant::Danger.class(Size::Sm) data-act="clear">{t.s("clear-history", "Clear history")}</button>
                </div>
            </template>
            <span hidden="" data-gp-clear="" data-title=t.s("clear-title", "Clear your history for this game?")
                data-description=t.s("clear-description", "Your record history here is deleted. Your best on the leaderboard is not affected.")
                data-confirm=t.s("clear-confirm", "Clear history") data-cancel=t.s("clear-cancel", "Cancel")
                data-done=t.s("cleared", "History cleared") data-failed=t.s("clear-failed", "Could not clear your history")></span>
        </section>
    }
    .into_any()
}

// ─── Nightrail's trick of the week ───────────────────────────────────────────

fn trick_line(t: T, trick: &Trick) -> AnyView {
    let name = trick.author.clone().unwrap_or_else(|| t.s("trick-anon", "A courier").to_owned());
    let line = t
        .count(
            "trick-line",
            "{{name}} · {{points}} point · ×{{mult}} · Line {{level}}",
            "{{name}} · {{points}} points · ×{{mult}} · Line {{level}}",
            trick.score.unsigned_abs() as usize,
        )
        .replace("{{name}}", &name)
        .replace("{{points}}", &grouped(&trick.score.to_string()))
        .replace("{{mult}}", &trick.multiplier.to_string())
        .replace("{{level}}", &trick.level.to_string());
    view! {
        <div class="min-w-0">
            <p class="truncate text-sm font-semibold text-site-text">{trick.chain.join(" → ")}</p>
            <p class="truncate text-xs text-site-text-muted">{line}</p>
        </div>
    }
    .into_any()
}

/// `tricks`: the list is closed, or open and possibly not read.
fn trick_board(winner: Option<&Trick>, signed: bool, tricks: Option<Option<Tricks>>) -> AnyView {
    let t = use_t("f-async-games");
    let open = tricks.is_some();
    let winner = match winner {
        Some(winner) => trick_line(t, winner),
        None => view! {
            <p class="text-sm text-site-text-muted">{t.s("trick-no-winner", "No winner yet. Enter your best combo after a run, then vote.")}</p>
        }
        .into_any(),
    };
    let list = tricks.map(|read| match read {
        None => view! { <p class="text-sm text-site-danger">{t.s("trick-load-error", "The entries did not load.")}</p> }.into_any(),
        Some(data) if data.tricks.is_empty() => {
            view! { <p class="text-sm text-site-text-muted">{t.s("trick-empty", "No entries yet this week.")}</p> }.into_any()
        }
        Some(data) => {
            let rows = data
                .tricks
                .iter()
                .map(|trick| {
                    let on = data.my_vote_trick_id.as_deref() == Some(&trick.id);
                    view! {
                        <li class="flex items-center gap-3 border-b border-site-border py-3">
                            {trick_line(t, trick)}
                            <button type="button" data-slot="button" class=format!("{} ms-auto shrink-0", Variant::Default.class(Size::Sm))
                                aria-pressed=if on { "true" } else { "false" } disabled=!signed || trick.mine data-act="gp-trick-vote"
                                data-id=trick.id.clone() data-failed=t.s("trick-vote-error", "Could not save your vote.")>
                                {icon(Icon::ThumbsUp, "")}
                                {trick.votes}
                            </button>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul>{rows}</ul> }.into_any()
        }
    });
    view! {
        <section class="rule-section flex flex-col gap-3" data-gp-part="tricks">
            <h2 class="site-section-label flex items-center gap-2">
                {icon(Icon::Trophy, "h-4 w-4 text-site-warning")}
                {t.s("trick-week-title", "Trick of the week")}
            </h2>
            {winner}
            <button type="button" data-slot="button" class=Variant::Default.class(Size::Sm) data-act="gp-tricks" aria-expanded=if open { "true" } else { "false" }>
                {t.s("trick-vote-open", "Vote on this week’s tricks")}
            </button>
            {list}
        </section>
    }
    .into_any()
}

fn patch_notes(id: &str, notes: &[Note]) -> AnyView {
    let t = use_t("game-updates");
    let body = match notes.is_empty() {
        true => view! { <p class="stm-muted stm-card-note">{t.s("no-updates-hint", "Patch notes for this game will appear here.")}</p> }.into_any(),
        false => {
            let list = notes
                .iter()
                .map(|n| {
                    view! {
                        <article class="stm-update">
                            <h3 class="stm-update-title">{n.title.clone()}</h3>
                            <p class="stm-update-meta">
                                <span>{n.version.clone()}</span>
                                <time datetime=n.created_at.clone()>{date(&n.created_at)}</time>
                            </p>
                            <p class="stm-update-body">{n.body.clone()}</p>
                        </article>
                    }
                })
                .collect_view();
            view! { <div class="stm-updates">{list}</div> }.into_any()
        }
    };
    view! {
        <section id="updates" class="stm-card" aria-labelledby="stm-updates-h">
            <h2 id="stm-updates-h" class="stm-card-head">
                {t.s("updates", "Updates")}
                <a href=format!("/games/{id}/updates") class="stm-btn stm-card-action">{t.s("all-updates", "All updates")}</a>
            </h2>
            {body}
        </section>
    }
    .into_any()
}

// ─── Status, reviews, guides, replays, help ──────────────────────────────────

fn tracker(signed: bool, backlog: Option<Backlog>, rival: Option<Rival>) -> AnyView {
    let t = use_t("f-arcade");
    let mine = backlog.as_ref().and_then(|b| b.mine.as_ref());
    let status = mine.map_or("", |m| m.status.as_str()).to_owned();
    let failed = t.s("save-failed", "Could not save that.");
    let hours =
        mine.and_then(|m| m.finish_minutes).map(|m| ((m / 60.0 * 10.0).round() / 10.0).to_string()).unwrap_or_default();
    let finished = status == "finished" || status == "completed";
    let select = signed.then(|| {
        let options = [
            ("", t.s("status-none", "Not tracked")),
            ("want", t.s("status-want", "Want to play")),
            ("playing", t.s("status-playing", "Playing")),
            ("finished", t.s("status-finished", "Finished")),
            ("completed", t.s("status-completed", "100% complete")),
            ("dropped", t.s("status-dropped", "Dropped")),
        ]
        .map(|(value, label)| view! { <option value=value selected=value == status>{label}</option> })
        .collect_view();
        view! {
            <label class="flex min-w-44 flex-1 flex-col gap-2 text-xs text-site-text-muted">
                {t.s("your-status", "Your status")}
                <select class=INPUT data-gp-status="" data-failed=failed disabled=backlog.is_none()>{options}</select>
            </label>
        }
    });
    let time = (signed && finished).then(|| {
        view! {
            <label class="flex w-36 flex-col gap-2 text-xs text-site-text-muted">
                {t.s("hours-label", "Hours to finish")}
                <span class="flex gap-2">
                    <input class=INPUT inputmode="decimal" value=hours data-gp-hours="" />
                    <button type="button" data-slot="button" class=Variant::Default.class(Size::Sm) data-act="gp-hours">{t.s("save", "Save")}</button>
                </span>
            </label>
        }
    });
    let median = backlog.as_ref().map(|b| match b.stats.median_minutes.filter(|m| *m > 0.0) {
        Some(m) => {
            let m = m as i64;
            let time = if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m}m") };
            t.count(
                "median-line",
                "Median time to finish: {{time}} ({{count}} player)",
                "Median time to finish: {{time}} ({{count}} players)",
                b.stats.count,
            )
            .replace("{{time}}", &time)
        }
        None => t.s("median-none", "No completion times yet.").to_owned(),
    });
    let rival = rival.and_then(|found| {
        let ahead = found.rival?;
        let line = if found.state.as_deref() == Some("behind") {
            t.with(
                "rival-behind",
                "You're ahead of {{name}}. We'll tell you if they pass you.",
                &[("name", &ahead.name)],
            )
        } else {
            let gap = number((ahead.score - found.my_score.unwrap_or(0.0)).abs());
            t.with(
                "rival-ahead",
                "Your rival: {{name}} (#{{rank}}) is {{gap}} points ahead.",
                &[("name", &ahead.name), ("rank", &ahead.rank), ("gap", &gap)],
            )
        }
        .into_owned();
        Some(view! {
            <p class="flex items-center gap-2 text-sm text-site-text">
                {icon(Icon::Swords, "h-4 w-4 shrink-0 text-site-accent")}
                {line}
            </p>
        })
    });
    view! {
        <section class="rule-section flex min-h-28 flex-col gap-3" data-gp-part="tracker">
            <div class="flex flex-wrap items-end gap-3">{select}{time}</div>
            <p class="text-sm text-site-text-muted">{median}</p>
            {rival}
        </section>
    }
    .into_any()
}

fn stars(value: i64) -> impl IntoView + use<> {
    (1..=5)
        .map(|n| {
            view! {
                <span class="stm-star" data-on=if n <= value { "true" } else { "false" } aria-hidden="true">{icon(Icon::Star, "")}</span>
            }
        })
        .collect_view()
}

fn report_button(t: T, entity: &'static str, id: &str) -> impl IntoView + use<> {
    view! {
        <button type="button" class="stm-helpful" data-act="gp-report" data-entity=entity data-id=id.to_owned()>
            {icon(Icon::Flag, "size-3.5")}
            {t.s("report", "Report")}
        </button>
    }
}

fn removed(t: T) -> impl IntoView + use<> {
    view! { <p class="stm-muted" role="status">{t.s("removed-by-moderator", "Removed by a moderator")}</p> }
}

fn reviews(t: T, address: &Address, all: &Statics, hub: &Hub, path: &str) -> AnyView {
    let reports = use_t("game-reports");
    let signed = hub.signed_in;
    let agg = &hub.agg;
    let summary = (agg.count > 0).then(|| {
        let label = (agg.count >= 3).then(|| {
            let positive = agg.positive.unwrap_or(0).min(agg.count);
            match (positive as f64 / agg.count as f64 * 100.0).round() as i64 {
                80.. => t.s("steam-rev-very-positive", "Very Positive"),
                70.. => t.s("steam-rev-mostly-positive", "Mostly Positive"),
                40.. => t.s("steam-rev-mixed", "Mixed"),
                20.. => t.s("steam-rev-mostly-negative", "Mostly Negative"),
                _ => t.s("steam-rev-very-negative", "Very Negative"),
            }
        });
        let label = label.map(|l| format!("{l} · ")).unwrap_or_default();
        view! { <span class="stm-count">{label}{agg.average.to_string()} " · " {agg.count}</span> }
    });
    let mine = hub.reviews.iter().find(|r| r.is_mine);
    let write = match (signed, mine) {
        (true, Some(mine)) if mine.removed => view! {
            <div class="stm-write">
                <h3 class="stm-subhead">{t.s("your-review", "Your review")}</h3>
                {removed(reports)}
            </div>
        }
        .into_any(),
        (true, _) => {
            let value = mine.map_or(0, |m| m.stars);
            let body = mine.and_then(|m| m.body.clone()).unwrap_or_default();
            let buttons = (1..=5)
                .map(|n| {
                    view! {
                        <button type="button" class="stm-star" data-on=if n <= value { "true" } else { "false" } aria-label=n.to_string()
                            aria-pressed=if n == value { "true" } else { "false" } data-act="gp-star" data-n=n>
                            {icon(Icon::Star, "")}
                        </button>
                    }
                })
                .collect_view();
            let write = t.s("write-review", "Write a review");
            view! {
                <div class="stm-write" data-gp-write="">
                    <h3 class="stm-subhead">{if mine.is_some() { t.s("your-review", "Your review") } else { write }}</h3>
                    <span class="stm-stars" role="group" aria-label=t.s("your-rating", "Your rating")>{buttons}</span>
                    <textarea class="stm-textarea" rows="4" maxlength="2000" placeholder=t.s("review-placeholder", "Share your thoughts (optional)") aria-label=write>{body}</textarea>
                    <div class="stm-write-actions">
                        <button type="button" class="stm-btn" data-act="gp-review" data-stars=t.s("pick-stars", "Pick a star rating first")
                            data-saved=t.s("review-saved", "Review saved") data-failed=t.s("error", "Something went wrong")>
                            {if mine.is_some() { t.s("update", "Update") } else { t.s("post", "Post") }}
                        </button>
                        <span class="stm-muted" role="status" data-gp-said="" hidden=""></span>
                        <span class="stm-muted stm-write-count" aria-live="polite" data-gp-count="" data-words=t.s("review-length", "{{used}}/{{max}}") hidden=""></span>
                    </div>
                </div>
            }
            .into_any()
        }
        (false, _) => view! {
            <div class="stm-card-note"><a href=login(path) class="stm-btn">{t.s("steam-review-signin", "Sign in to write a review")}</a></div>
        }
        .into_any(),
    };
    let sort = (hub.reviews.len() > 1).then(|| {
        let newest = recent(address);
        let button = |key: &'static str, on: bool, label: &'static str| {
            view! {
                <button type="button" class=if on { "stm-btn stm-btn-blue" } else { "stm-btn stm-btn-ghost" }
                    aria-pressed=if on { "true" } else { "false" } data-act="gp-sort" data-sort=key>{label}</button>
            }
        };
        view! {
            <div class="stm-card-note stm-sort" role="group" aria-label=t.s("reviews-sort", "Sort reviews")>
                {button("helpful", !newest, t.s("sort-helpful", "Most helpful"))}
                {button("recent", newest, t.s("sort-recent", "Newest"))}
            </div>
        }
    });
    let rating = t.s("rating", "Rating");
    let list = match hub.reviews.is_empty() {
        true => view! { <p class="stm-muted stm-card-note">{t.s("no-reviews-hint", "Be the first to say what you thought of it.")}</p> }.into_any(),
        false => {
            let rows = hub
                .reviews
                .iter()
                .map(|r| {
                    let name = r.author.name.clone().or_else(|| r.author.handle.clone()).unwrap_or_else(|| "User".to_owned());
                    let (kind, thumb, word) = match r.stars {
                        4.. => ("recommended", Icon::ThumbsUp, t.s("steam-rev-recommended", "Recommended")),
                        3 => ("mixed", Icon::ThumbsUp, t.s("steam-rev-mixed-short", "Mixed")),
                        _ => ("not-recommended", Icon::ThumbsDown, t.s("steam-rev-not-recommended", "Not recommended")),
                    };
                    let on_record = r.playtime_seconds.filter(|s| *s > 0.0).map(|s| {
                        view! { <span class="stm-muted">{t.s("steam-on-record", "{{time}} on record").replace("{{time}}", &playtime(s))}</span> }
                    });
                    let body = match (r.removed, r.body.clone().filter(|b| !b.is_empty())) {
                        (true, _) => Some(removed(reports).into_any()),
                        (false, Some(body)) => Some(view! { <p dir="auto">{body}</p> }.into_any()),
                        _ => None,
                    };
                    let awards = r.awards.as_ref().filter(|a| !r.removed && !a.is_empty()).map(|given| {
                        let list = given
                            .iter()
                            .map(|g| {
                                let def = all.awards.iter().find(|d| d.id == g.award_id);
                                view! {
                                    <li title=def.map(|d| d.name.clone())>
                                        <span aria-hidden="true">{def.map_or("🏅", |d| d.emoji.as_str()).to_owned()}</span> " " {g.count}
                                    </li>
                                }
                            })
                            .collect_view();
                        view! { <ul class="stm-awards" aria-label=t.s("steam-rev-awards", "Awards")>{list}</ul> }
                    });
                    let helpful = (!r.removed).then(|| {
                        view! {
                            <button type="button" class="stm-helpful" aria-pressed=if r.my_vote == Some(true) { "true" } else { "false" }
                                disabled=r.is_mine data-act="gp-helpful" data-id=r.id.clone()>
                                {icon(Icon::ThumbsUp, "")}
                                <span data-n="">{r.helpful_count}</span> " " {t.s("helpful", "helpful")}
                            </button>
                        }
                    });
                    let report = (signed && !r.is_mine).then(|| report_button(reports, "game-review", &r.id));
                    let award = (signed && !r.is_mine).then(|| {
                        let choices = all
                            .awards
                            .iter()
                            .map(|a| {
                                view! {
                                    <button type="button" class="stm-btn" data-act="gp-award" data-award=a.id.clone() data-id=r.id.clone()>
                                        <span aria-hidden="true">{a.emoji.clone()}</span> " " {a.name.clone()} " · " {counted(t, "steam-market-price", "{{n}} coin", "{{n}} coins", a.price)}
                                    </button>
                                }
                            })
                            .collect_view();
                        view! {
                            <details class="stm-collmenu stm-award-menu">
                                <summary class="stm-helpful">{icon(Icon::Award, "")}{t.s("steam-rev-award", "Award")}</summary>
                                <div class="stm-collmenu-panel">{choices}</div>
                            </details>
                        }
                    });
                    view! {
                        <li class="stm-review">
                            {avatar(r.author.image.as_deref(), &name)}
                            <div class="stm-review-body">
                                <div class="stm-review-head">
                                    <bdi class="stm-person-name">{name.clone()}</bdi>
                                    <span class="stm-stars" role="img" aria-label=format!("{rating}: {} / 5", r.stars)>{stars(r.stars)}</span>
                                    <span class="stm-recommend" data-kind=kind>{icon(thumb, "")}{word}</span>
                                    {on_record}
                                </div>
                                {body}
                                {awards}
                                {helpful}
                                {report}
                                {award}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="stm-reviews">{rows}</ul> }.into_any()
        }
    };
    view! {
        <section id="reviews" class="stm-card" aria-labelledby="stm-reviews-h" data-gp-part="reviews"
            data-sent=t.s("steam-rev-award-sent", "Award given.") data-poor=t.s("steam-gems-err-coins", "You do not have enough coins.")
            data-refused=t.s("steam-rev-award-err", "Could not give that award.")>
            <h2 id="stm-reviews-h" class="stm-card-head">{t.s("reviews", "Reviews")}{summary}</h2>
            {write}
            {sort}
            {list}
        </section>
    }
    .into_any()
}

fn guides(t: T, id: &str, guides: &[Guide], signed: bool) -> AnyView {
    let reports = use_t("game-reports");
    let body = match guides.is_empty() {
        true => view! { <p class="stm-muted stm-card-note">{t.s("no-guides-hint", "Guides written by players will appear here.")}</p> }.into_any(),
        false => {
            let rows = guides
                .iter()
                .map(|g| {
                    let draft = (!g.published).then(|| view! { <span class="stm-muted">" (" {t.s("draft", "draft")} ")"</span> });
                    let after = match g.removed {
                        true => Some(removed(reports).into_any()),
                        // A draft is private to its author, so only a published guide by someone else is reportable.
                        false => (signed && !g.is_mine && g.published).then(|| report_button(reports, "game-guide", &g.id).into_any()),
                    };
                    view! {
                        <li>
                            <a href=format!("/games/{id}/guides/{}", g.id) class="stm-guide">
                                {icon(Icon::BookOpen, "")}
                                <span class="stm-person-body">
                                    <span class="stm-person-name" dir="auto">{g.title.clone()}{draft}</span>
                                    <bdi class="stm-person-sub">{g.author.name.clone().or_else(|| g.author.handle.clone())}</bdi>
                                </span>
                            </a>
                            {after}
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="stm-guides">{rows}</ul> }.into_any()
        }
    };
    view! {
        <section id="guides" class="stm-card" aria-labelledby="stm-guides-h">
            <h2 id="stm-guides-h" class="stm-card-head">
                {t.s("guides", "Player guides")}
                {signed.then(|| view! { <a class="stm-btn stm-card-action" href=format!("/games/{id}/guides/new")>{t.s("write-guide", "Write a guide")}</a> })}
            </h2>
            {body}
        </section>
    }
    .into_any()
}

fn replays(items: &[Replay]) -> AnyView {
    let t = use_t("replay-library");
    let body = match items.is_empty() {
        true => {
            view! { <p class="stm-muted stm-card-note">{t.s("board-empty", "No public replays yet")}</p> }.into_any()
        }
        false => {
            let rows = items
                .iter()
                .map(|r| {
                    let author = r.author.name.clone().or_else(|| r.author.handle.clone()).unwrap_or_else(|| t.s("someone", "Someone").to_owned());
                    let score = r.score.map_or_else(|| t.s("unscored", "Unscored").to_owned(), number);
                    let label = t
                        .with("board-row-aria", "Watch replay by {{author}}, score {{score}}", &[("author", &author), ("score", &score)])
                        .into_owned();
                    view! {
                        <li>
                            <a href=format!("/replays/{}", r.id) class="stm-guide" aria-label=label>
                                <span class="stm-person-body">
                                    <span class="stm-person-name">{score} " · " <bdi>{author}</bdi></span>
                                    <span class="stm-person-sub">{duration(r.duration_ms)} " · " {date(&r.created_at)}</span>
                                </span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="stm-guides">{rows}</ul> }.into_any()
        }
    };
    view! {
        <section class="stm-card" aria-labelledby="stm-replays-h">
            <h2 id="stm-replays-h" class="stm-card-head">{t.s("board-title", "Replays")}</h2>
            {body}
        </section>
    }
    .into_any()
}

fn how_to_play() -> AnyView {
    let t = use_t("f-devplatform");
    let ask = t.s("howToPlay-ask", "Ask about this game");
    view! {
        <section class="rule-section" data-gp-how="">
            <button type="button" data-slot="list-row" class="flex min-h-11 w-full items-center gap-2 py-2 text-start text-site-text hover:bg-site-bg-subtle" aria-expanded="false" data-act="gp-how">
                {icon(Icon::HelpCircle, "h-4 w-4 text-site-accent")}
                {t.s("howToPlay-title", "How do I play?")}
            </button>
            <div class="mt-3 space-y-3" hidden="">
                <form class="flex gap-2" data-gp-ask="" data-failed=t.s("howToPlay-error", "Could not get an answer")>
                    <input class=INPUT maxlength="400" aria-label=ask placeholder=ask />
                    <button type="submit" data-slot="button" class=Variant::Default.class(Size::Sm) disabled="">{t.s("howToPlay-submit", "Ask")}</button>
                </form>
                <p class="text-sm text-site-text-muted" role="status" data-gp-busy="" hidden="">{use_t("c-ui").s("loading", "Loading…")}</p>
                <p class="text-sm text-site-text-muted" aria-live="polite" data-gp-answer=""></p>
                <p class="text-xs text-site-text-muted">{t.s("howToPlay-note", "AI answers use only this game’s description and can be incomplete.")}</p>
            </div>
        </section>
    }
    .into_any()
}

// ─── Beside ──────────────────────────────────────────────────────────────────

fn playing(fixed: &Fixed, caps: &Caps) -> AnyView {
    let t = use_t("game-access");
    let input = |m: &str| match m {
        "keyboard" => t.s("input-keyboard", "keyboard"),
        "mouse" => t.s("input-mouse", "mouse"),
        "touch" => t.s("input-touch", "touch"),
        "gamepad" => t.s("input-gamepad", "gamepad"),
        _ => t.s("input-gyro", "motion sensors"),
    };
    let mut controls = Vec::new();
    if !caps.input.supported.is_empty() {
        // English's "a, b, or c"; the server has no list words of other languages.
        let names: Vec<&str> = caps.input.supported.iter().map(|m| input(m)).collect();
        let list = match names.as_slice() {
            _ if Locale::current().code != "en" => names.join(", "),
            [a, b] => format!("{a} or {b}"),
            [most @ .., last] if !most.is_empty() => format!("{}, or {last}", most.join(", ")),
            _ => names.concat(),
        };
        controls.push(t.s("controls-with", "Play with {{inputs}}").replace("{{inputs}}", &list));
    }
    for required in &caps.input.required {
        controls.push(
            match required.as_str() {
                "keyboard" => t.s("required-keyboard", "Needs a keyboard"),
                "mouse" => t.s("required-mouse", "Needs a mouse"),
                "touch" => t.s("required-touch", "Needs a touch screen"),
                "gamepad" => t.s("required-gamepad", "Needs a gamepad"),
                _ => t.s("required-gyro", "Needs motion sensors"),
            }
            .to_owned(),
        );
    }
    let players = caps
        .players
        .iter()
        .map(|mode| {
            let capped = |key, english: &'static str, open_key, open: &'static str| match caps.max_players {
                Some(n) => t.s(key, english).replace("{{n}}", &n.to_string()),
                None => t.s(open_key, open).to_owned(),
            };
            let line = match mode.as_str() {
                "single" => t.s("players-single", "1 player").to_owned(),
                "online-versus" => capped(
                    "players-online-versus",
                    "Up to {{n}} online, against each other",
                    "players-online-versus-open",
                    "Online, against each other",
                ),
                "online-coop" => capped(
                    "players-online-coop",
                    "Up to {{n}} online, together",
                    "players-online-coop-open",
                    "Online, together",
                ),
                _ => t.s("players-leaderboard", "Compete on leaderboards").to_owned(),
            };
            view! { <li>{line}</li> }
        })
        .collect_view();
    let access = caps
        .accessibility
        .iter()
        .map(|f| {
            if f == "assist-mode" && fixed.assist_shared {
                return view! { <li><a href="/settings/game-assists">{t.s("assists-shared", "Assists: set them once in Game assists")}</a></li> }.into_any();
            }
            let word = match f.as_str() {
                "assist-mode" if fixed.assist_own => t.s("assists-own", "Assists are in this game's own settings"),
                "assist-mode" => t.s("feature-assist-mode", "Assists are available"),
                "remappable-input" => t.s("feature-remappable-input", "Controls can be remapped"),
                "reduced-flashing" => t.s("feature-reduced-flashing", "Can turn off flashing"),
                "colorblind-safe" => t.s("feature-colorblind-safe", "Works for colour-blind players"),
                "subtitles" => t.s("feature-subtitles", "Has subtitles"),
                _ => t.s("feature-no-timed-input", "Works without timed input"),
            };
            view! { <li>{word}</li> }.into_any()
        })
        .collect_view();
    let access = match caps.accessibility.is_empty() {
        true => view! { <p>{t.s("accessibility-none", "No accessibility features are listed for this game yet.")}</p> }
            .into_any(),
        false => view! { <ul>{access}</ul> }.into_any(),
    };
    let content = (!caps.descriptors.is_empty()).then(|| {
        let list = caps
            .descriptors
            .iter()
            .map(|d| {
                let word = match d.as_str() {
                    "flashing" => t.s("descriptor-flashing", "This game contains flashing lights."),
                    "gambling-themes" => t.s("descriptor-gambling-themes", "Gambling themes"),
                    "violence" => t.s("descriptor-violence", "Violence"),
                    "user-content" => t.s("descriptor-user-content", "Content made by players"),
                    _ => t.s("descriptor-ai-generated", "AI-generated content"),
                };
                view! { <li>{word}</li> }
            })
            .collect_view();
        view! { <h3>{t.s("content-heading", "Content")}</h3><ul>{list}</ul> }
    });
    view! {
        <section class="stm-card" aria-labelledby="stm-playing-h" id="playing">
            <h2 id="stm-playing-h" class="stm-card-head">{t.s("playing-heading", "Playing this game")}</h2>
            <div class="stm-access">
                <h3>{t.s("controls-heading", "Controls")}</h3>
                <ul>{controls.into_iter().map(|c| view! { <li>{c}</li> }).collect_view()}</ul>
                <h3>{t.s("players-heading", "Players")}</h3>
                <ul>{players}</ul>
                <h3>{t.s("accessibility-heading", "Accessibility")}</h3>
                {access}
                {content}
            </div>
        </section>
    }
    .into_any()
}

fn also_played(t: T, all: &Statics, titles: &[Also]) -> Option<AnyView> {
    (!titles.is_empty()).then(|| {
        let rows = titles
            .iter()
            .map(|a| {
                let art = all.small.get(&a.id).cloned().unwrap_or_else(|| {
                    format!(
                        r#"<span aria-hidden="true" class="stm-art stm-art-tile stm-art-sm" style="background:hsl({} 32% 22%)">{}</span>"#,
                        a.hue,
                        esc(&a.title.chars().take(1).collect::<String>())
                    )
                });
                view! {
                    <li>
                        <a href=localized(&format!("/games/{}", a.id)) class="stm-person">
                            <span class="contents" inner_html=art></span>
                            <span class="stm-person-name">{a.title.clone()}</span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="stm-card" aria-labelledby="stm-also-h">
                <h2 id="stm-also-h" class="stm-card-head">{t.s("steam-also-played", "Players also played")}</h2>
                <ul class="stm-people">{rows}</ul>
            </section>
        }
        .into_any()
    })
}

fn player(t: T, p: &Player) -> AnyView {
    let name = p.name.clone().or_else(|| p.handle.clone()).unwrap_or_else(|| t.s("steam-player", "Player").to_owned());
    let mut said = t.s("steam-on-record", "{{time}} on record").replace("{{time}}", &playtime(p.total_seconds));
    if p.last2_weeks_seconds > 0.0 {
        let recent = t
            .s("steam-past-two-weeks", "{{time}} past two weeks")
            .replace("{{time}}", &playtime(p.last2_weeks_seconds));
        said = format!("{said} · {recent}");
    }
    view! {
        <li>
            <a href=format!("/games/profile/{}", p.handle.as_deref().unwrap_or(&p.user_id)) class="stm-person">
                {avatar(p.image.as_deref(), &name)}
                <span class="stm-person-body">
                    <span class="stm-person-name">{name.clone()}</span>
                    <span class="stm-person-sub">{said}</span>
                </span>
            </a>
        </li>
    }
    .into_any()
}

fn friends(t: T, friends: &[Player], signed: bool, is_game: bool) -> AnyView {
    let note = |text: &'static str| view! { <p class="stm-muted stm-card-note">{text}</p> }.into_any();
    let body = if !signed {
        note(t.s("steam-friends-signin", "Sign in to see which of the people you follow are here."))
    } else if friends.is_empty() {
        note(t.s("steam-friends-none", "None of the people you follow have played this yet."))
    } else {
        view! { <ul class="stm-people">{friends.iter().map(|p| player(t, p)).collect_view()}</ul> }.into_any()
    };
    let title = match is_game {
        true => t.s("steam-friends-play", "Friends who play"),
        false => t.s("steam-friends-use", "Friends who use it"),
    };
    view! {
        <section id="friends" class="stm-card" aria-labelledby="stm-friends-h">
            <h2 id="stm-friends-h" class="stm-card-head">
                {title}
                {(signed && !friends.is_empty()).then(|| view! { <span class="stm-count">{friends.len()}</span> })}
            </h2>
            {body}
        </section>
    }
    .into_any()
}

fn community(t: T, communities: &[Group], top: &[Player]) -> AnyView {
    let groups = match communities.is_empty() {
        true => view! { <p class="stm-muted stm-card-note">{t.s("steam-community-none", "No group has made this title its home yet.")}</p> }.into_any(),
        false => {
            let rows = communities
                .iter()
                .map(|c| {
                    let mark = match &c.icon {
                        Some(mark) => mark.clone().into_any(),
                        None => icon(Icon::Users, "").into_any(),
                    };
                    view! {
                        <li>
                            <a href=format!("/c/{}", c.slug) class="stm-person">
                                <span class="stm-avatar stm-avatar-fallback" aria-hidden="true">{mark}</span>
                                <span class="stm-person-body">
                                    <span class="stm-person-name">{c.name.clone()}</span>
                                    <span class="stm-person-sub">{t.s("steam-members", "Members: {{n}}").replace("{{n}}", &c.member_count.to_string())}</span>
                                </span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="stm-people">{rows}</ul> }.into_any()
        }
    };
    let most = (!top.is_empty()).then(|| {
        view! {
            <h3 class="stm-subhead">{t.s("steam-most-played-by", "Most played by")}</h3>
            <ul class="stm-people">{top.iter().map(|p| player(t, p)).collect_view()}</ul>
        }
    });
    view! {
        <section id="community" class="stm-card" aria-labelledby="stm-community-h">
            <h2 id="stm-community-h" class="stm-card-head">{t.s("steam-community", "Community")}</h2>
            {groups}
            {most}
        </section>
    }
    .into_any()
}
