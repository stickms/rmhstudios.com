//! One title's page (`GamePage.tsx`): the art and the name across the window, the green Play on a bar with your
//! numbers, then achievements, cards, updates, reviews, guides and replays beside what the title is and who plays it.
//! What it draws comes from GET /api/games/title-page/$id, which reads what React's loader reads.
//!
//! React draws it for: a member with records in a scored game (the chart of their bests), Nightrail (its trick
//! board), an address with a language for a title that has no pages of its own in that language, and anything the
//! library does not know.

use std::time::{SystemTime, UNIX_EPOCH};

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::super::games;
use super::super::games_member::{Library, Member, playtime_words};
use super::super::{Answers, Drawn, Head, Image};
use super::shelved;
use crate::address::{Address, segment};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::{AddressLocale, localized};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TitlePage {
    game_id: String,
    kind: String,
    title: String,
    description: String,
    tags: Vec<String>,
    play_href: String,
    hue: u32,
    agg: Agg,
    reviews: Vec<Review>,
    guides: Vec<Guide>,
    signed_in: bool,
    ai_enabled: bool,
    extras: Extras,
    also_played: Vec<Also>,
    updates: Option<Updates>,
    replays: Option<Vec<Replay>>,
    personal_bests: Option<Bests>,
    head: FlatHead,
    in_store: bool,
    scored: bool,
    caps: Option<Caps>,
    award_catalog: Vec<Award>,
}

#[derive(Deserialize)]
pub(super) struct Agg {
    average: f64,
    count: u64,
    #[serde(default)]
    positive: u64,
}

#[derive(Deserialize)]
pub(super) struct Who {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    stars: u32,
    body: Option<String>,
    helpful_count: i64,
    author: Who,
    my_vote: Option<bool>,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
    playtime_seconds: Option<f64>,
    #[serde(default)]
    awards: Vec<Given>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Given {
    award_id: String,
    count: u64,
}

#[derive(Deserialize)]
struct Award {
    id: String,
    name: String,
    emoji: String,
    #[serde(rename = "priceCoins")]
    price_coins: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    published: bool,
    author: Who,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Extras {
    activity: Option<Activity>,
    achievements: Vec<Achievement>,
    friends: Vec<Player>,
    top_players: Vec<Player>,
    communities: Vec<Community>,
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
    target: u64,
    progress: u64,
    unlocked: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    user_id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    total_seconds: f64,
    #[serde(rename = "last2WeeksSeconds", default)]
    last_two_weeks_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    slug: String,
    name: String,
    icon: Option<String>,
    member_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cards {
    owned: Vec<u64>,
    foil_owned: Vec<u64>,
    drops_remaining: u64,
    badge_level: u64,
    can_craft: bool,
    can_craft_foil: bool,
}

#[derive(Deserialize)]
struct Also {
    id: String,
    title: String,
}

#[derive(Deserialize)]
struct Updates {
    notes: Vec<super::updates::Note>,
    follow: super::updates::Follow,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replay {
    id: String,
    author: Who,
    score: Option<f64>,
    duration_ms: f64,
    created_at: String,
}

#[derive(Deserialize)]
struct Bests {
    rows: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FlatHead {
    title: String,
    description: String,
    image: Option<String>,
    image_alt: Option<String>,
    noindex: bool,
    json_ld: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Caps {
    input: Inputs,
    players: Vec<String>,
    max_players: Option<u32>,
    accessibility: Vec<String>,
    #[serde(default)]
    descriptors: Vec<String>,
    shared_assists: bool,
    own_assists: bool,
}

#[derive(Deserialize)]
struct Inputs {
    supported: Vec<String>,
    required: Vec<String>,
}

#[derive(Deserialize)]
struct Backlog {
    stats: Stats,
    mine: Option<Tracked>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    median_minutes: Option<f64>,
    count: u64,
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
    rival: Option<RivalRow>,
    state: Option<String>,
}

#[derive(Deserialize)]
struct RivalRow {
    name: String,
    score: f64,
    rank: u64,
}

/// A title the library lists, and that React has nothing of its own for.
fn listed(id: &str) -> bool {
    id != "nightrail" && games::titles().iter().any(|title| title.id == id && !title.get)
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = address.param("gameId");
    if !listed(id) {
        return Vec::new();
    }
    let sort = if address.query("reviews") == Some("recent") { "?reviews=recent" } else { "" };
    let q = segment(id);
    vec![
        ["/api/games/title-page/", &q, sort].concat(),
        ["/api/arcade/backlog?gameId=", &q].concat(),
        ["/api/arcade/rival?gameId=", &q].concat(),
    ]
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/games/library".to_owned()]
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = address.param("gameId");
    if !listed(id) {
        return None;
    }
    let language = use_context::<AddressLocale>();
    if language.is_some() && !games::is_localized(&["/games/", id].concat()) {
        return None;
    }
    let data: TitlePage = answers.found(0)?;
    let member: Option<Member> = match use_user() {
        Some(_) => answers.found::<Library>(3)?.member,
        None => None,
    };
    // Their records are a chart React draws.
    if data.signed_in && data.scored && data.personal_bests.as_ref().is_none_or(|bests| !bests.rows.is_empty()) {
        return None;
    }
    let backlog = answers.found::<Backlog>(1);
    let rival = answers.found::<Rival>(2);
    let head = head(&data, address, language.is_some());
    let body = body(&data, address, member.as_ref(), backlog, rival);
    let view = shelved(address, member.as_ref(), &data.game_id, "tt-page", body);
    Some(Drawn { view, head: Some(head), status: 200 })
}

fn head(data: &TitlePage, address: &Address, in_language: bool) -> Head {
    let said = &data.head;
    let mut title = said.title.clone();
    let mut description = said.description.clone();
    let mut json_ld = said.json_ld.clone();
    if in_language {
        // `localizedCopy` and `localizeJsonLd` (`localized-head.ts`).
        let t = use_t("seo");
        title = t
            .with("game-title", "{{title}}: reviews, guides & leaderboard | RMH Studios", &[("title", &data.title)])
            .into_owned();
        let own = t.s(&["game-description-", &data.game_id].concat(), "");
        if !own.is_empty() {
            description = own.to_owned();
            for node in json_ld.iter_mut().filter_map(Value::as_array_mut).flatten() {
                if node.get("description").is_some() {
                    node["description"] = Value::String(own.to_owned());
                }
            }
        }
    }
    Head {
        title,
        description,
        path: address.path.to_string(),
        kind: "article",
        image: said.image.clone().map(|url| Image { url, size: Some((1200, 630)), alt: said.image_alt.clone() }),
        hidden: said.noindex,
        no_canonical: said.noindex,
        json_ld,
        alone: !games::is_localized(&["/games/", &data.game_id].concat()),
        ..Head::default()
    }
}

fn body(
    data: &TitlePage,
    address: &Address,
    member: Option<&Member>,
    backlog: Option<Backlog>,
    rival: Option<Rival>,
) -> AnyView {
    let t = use_t("games-hub");
    let is_game = data.kind == "game";
    let off_site = !data.play_href.starts_with('/') || data.play_href.starts_with("//");
    let recent = address.query("reviews") == Some("recent");
    let has = |shown: bool, to: &'static str, label: &'static str| shown.then(|| view! { <a href=to>{label}</a> });
    let nav = view! {
        <nav class="tt-nav" aria-label=t.s("steam-hub-nav", "On this page")>
            {has(!data.extras.achievements.is_empty(), "#achievements", t.s("steam-achievements", "Achievements"))}
            {has(data.extras.cards.is_some(), "#cards", t.s("steam-trading-cards", "Trading Cards"))}
            {has(!off_site, "#friends", t.s("steam-friends-short", "Friends"))}
            {has(data.updates.is_some(), "#updates", use_t("game-updates").s("updates", "Updates"))}
            {has(is_game, "#reviews", t.s("reviews", "Reviews"))}
            {has(is_game, "#guides", t.s("guides", "Player guides"))}
            <a href=localized(&["/games/hub/", &data.game_id].concat())>{t.s("steam-hub-heading", "Community Hub")}</a>
            {data
                .in_store
                .then(|| {
                    view! {
                        <a href=localized(&["/games/store/", &data.game_id].concat())>
                            {t.s("steam-store-page", "Store page")}
                        </a>
                    }
                })}
            <a href="#community">{t.s("steam-community", "Community")}</a>
        </nav>
    };
    let cards = data.extras.cards.as_ref().map(|cards| card_set(t, data, cards));
    let main = view! {
        <div class="tt-col">
            {(!off_site).then(|| achievements(t, data))}
            {cards}
            {data.updates.as_ref().map(|updates| super::updates::latest(&data.game_id, &updates.notes))}
            {is_game.then(|| tracker(data.signed_in, &data.game_id, backlog, rival))}
            {is_game.then(|| reviews(t, data, address, recent))}
            {is_game.then(|| guides(t, data))}
            {data.replays.as_ref().filter(|_| is_game).map(|replays| replay_board(replays))}
            {(is_game && data.ai_enabled).then(|| how_to_play(&data.game_id))}
        </div>
    };
    let about = {
        let own = use_t("seo").s(&["game-description-", &data.game_id].concat(), "");
        if own.is_empty() { data.description.clone() } else { own.to_owned() }
    };
    let side = view! {
        <aside class="tt-col tt-aside">
            <section class="tt-block" aria-labelledby="tt-about-h">
                <h2 id="tt-about-h">{t.s("steam-about", "About")}</h2>
                <p class="tt-about" dir="auto">{about}</p>
                <ul class="tt-tags" aria-label=t.s("steam-tags", "Tags")>
                    {data.tags.iter().map(|tag| view! { <li>{tag.clone()}</li> }).collect_view()}
                </ul>
            </section>
            {data.caps.as_ref().filter(|_| is_game).map(playing)}
            {also(t, data)}
            {(!off_site).then(|| friends(t, data))}
            {community(t, data, off_site)}
        </aside>
    };
    view! {
        <article class="tt-title" data-title=data.game_id.clone() style=["--h:", &data.hue.to_string()].concat()>
            <div class="tt-hero" inner_html=games::title_art(&data.game_id).map_or("", |art| &art.hero)></div>
            {action_bar(t, data, member, off_site)}
            {nav}
            <div class="tt-cols">{main} {side}</div>
        </article>
    }
    .into_any()
}

/// "Never", "Today", "Yesterday" or "{{n}} days ago", by UTC's days (`formatLastPlayed`).
fn last_played(t: T, at: Option<&str>) -> String {
    let Some(then) = at.and_then(Moment::read) else { return t.s("steam-never", "Never").to_owned() };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let days = now / 86_400 - then.ms().div_euclid(86_400_000);
    match days {
        ..=0 => t.s("steam-today", "Today").to_owned(),
        1 => t.s("steam-yesterday", "Yesterday").to_owned(),
        _ => t
            .count("steam-days-ago", "{{n}} day ago", "{{n}} days ago", usize::try_from(days).unwrap_or(0))
            .replace("{{n}}", &days.to_string()),
    }
}

fn action_bar(t: T, data: &TitlePage, member: Option<&Member>, off_site: bool) -> AnyView {
    let app = data.kind == "app";
    let play = if app { t.s("steam-launch", "Launch") } else { t.s("play", "Play") };
    let done = data.extras.achievements.iter().filter(|a| a.unlocked).count();
    let total = data.extras.achievements.len();
    let time_label = if app { t.s("steam-time-used", "Time used") } else { t.s("steam-play-time", "Play time") };
    let stat = |label: &'static str, value: String| view! { <div><dt>{label}</dt><dd>{value}</dd></div> };
    let activity = data.extras.activity.as_ref();
    let mine = data.signed_in.then(|| {
        view! {
            {stat(time_label, playtime_words(activity.map_or(0.0, |a| a.total_seconds)))}
            {stat(
                t.s("steam-last-played", "Last played"),
                last_played(t, activity.and_then(|a| a.last_played_at.as_deref())),
            )}
            {(total > 0)
                .then(|| stat(t.s("steam-achievements", "Achievements"), [done.to_string(), total.to_string()].join(" / ")))}
        }
    });
    let visitor = (!data.signed_in).then(|| {
        view! {
            <div>
                <dt>{time_label}</dt>
                <dd class="tt-note">{t.s("steam-signin-track", "Sign in to track your time and progress.")}</dd>
            </div>
        }
    });
    let rating = (data.kind == "game" && data.agg.count > 0).then(|| {
        view! {
            <div>
                <dt>{t.s("rating", "Rating")}</dt>
                <dd>{data.agg.average.to_string()} " " <span class="tt-note">"("{data.agg.count}")"</span></dd>
            </div>
        }
    });
    view! {
        <div class="tt-bar">
            <a
                class="tt-play"
                href=data.play_href.clone()
                target=off_site.then_some("_blank")
                rel=off_site.then_some("noopener noreferrer")
            >
                {icon(Icon::Play, "")}
                <span>{play}</span>
            </a>
            {member.map(|member| collections(t, member, &data.game_id))}
            {data
                .updates
                .as_ref()
                .filter(|_| data.signed_in)
                .map(|updates| super::updates::follow_button(&data.game_id, &updates.follow))}
            {(!off_site).then(|| view! { <dl class="tt-stats">{mine} {visitor} {rating}</dl> })}
        </div>
    }
    .into_any()
}

/// "Add to collection" (`CollectionMenu.tsx`): the collections a title is in, or a new one.
fn collections(t: T, member: &Member, id: &str) -> AnyView {
    let tick = |name: &str, label: String, on: bool| {
        view! {
            <label>
                <input type="checkbox" data-collection=name.to_owned() checked=on />
                {label}
            </label>
        }
    };
    let held = |name: &str| member.collections.iter().any(|c| c.name == name && c.ids.iter().any(|i| i == id));
    let custom = member
        .collections
        .iter()
        .filter(|c| c.name != games::FAVORITES)
        .map(|c| tick(&c.name, c.name.clone(), held(&c.name)))
        .collect_view();
    let new = t.s("steam-collections-new", "New collection");
    view! {
        <details class="mq-menu tt-collections">
            <summary>{icon(Icon::FolderPlus, "")} <span>{t.s("steam-collections-add", "Add to collection")}</span></summary>
            <div class="tt-panel">
                {tick(games::FAVORITES, t.s("steam-section-favorites", "Favorites").to_owned(), held(games::FAVORITES))}
                {custom}
                <form class="tt-new" data-new-collection>
                    <label class="mq-sr" for="tt-new">{new}</label>
                    <input id="tt-new" class="tt-input" name="name" maxlength="40" placeholder=new />
                    <button type="submit" class="tt-btn">{t.s("steam-collections-create", "Create")}</button>
                </form>
            </div>
        </details>
    }
    .into_any()
}

fn meter(now: u64, of: u64, label: String, thin: bool) -> AnyView {
    let share = if of == 0 { 0.0 } else { (now as f64 / of as f64 * 100.0).round() };
    view! {
        <div
            class=["tt-meter", if thin { " tt-thin" } else { "" }].concat()
            role="progressbar"
            aria-valuemin="0"
            aria-valuemax=of.to_string()
            aria-valuenow=now.to_string()
            aria-label=label
        >
            <div style=["width:", &share.to_string(), "%"].concat()></div>
        </div>
    }
    .into_any()
}

fn achievements(t: T, data: &TitlePage) -> Option<AnyView> {
    let items = &data.extras.achievements;
    if items.is_empty() {
        return None;
    }
    let done = items.iter().filter(|a| a.unlocked).count();
    let share = (done as f64 / items.len() as f64 * 100.0).round();
    let summary = if data.signed_in {
        let said = t.with(
            "steam-ach-summary",
            "You have unlocked {{done}} of {{total}} ({{pct}}%)",
            &[("done", &done), ("total", &items.len()), ("pct", &share)],
        );
        view! {
            <p>{said.into_owned()}</p>
            {meter(done as u64, items.len() as u64, t.s("steam-achievements", "Achievements").to_owned(), false)}
        }
        .into_any()
    } else {
        view! { <p class="tt-note">{t.s("steam-ach-signin", "Sign in to see which of these you have unlocked.")}</p> }
            .into_any()
    };
    let rows = items
        .iter()
        .map(|a| {
            let at = a.progress.min(a.target);
            let progress = (data.signed_in && a.target > 1 && !a.unlocked).then(|| {
                view! {
                    <div class="tt-progress">
                        {meter(at, a.target, a.name.clone(), true)}
                        <span>{at} " / " {a.target}</span>
                    </div>
                }
            });
            let state = match a.unlocked {
                true => t.s("steam-ach-unlocked", "Unlocked"),
                false => t.s("steam-ach-locked", "Locked"),
            };
            view! {
                <li data-unlocked=a.unlocked.to_string()>
                    <span class="tt-badge" inner_html=games::badge(&a.id, a.unlocked)></span>
                    <div>
                        <h3 dir="auto">{a.name.clone()}</h3>
                        <p dir="auto">{a.description.clone()}</p>
                        {progress}
                    </div>
                    <span class="tt-state">{state}</span>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <section id="achievements" class="tt-block" aria-labelledby="tt-ach-h">
                <h2 id="tt-ach-h">{t.s("steam-achievements", "Achievements")}</h2>
                {summary}
                <ul class="tt-ach">{rows}</ul>
            </section>
        }
        .into_any(),
    )
}

fn card_set(t: T, data: &TitlePage, cards: &Cards) -> AnyView {
    let have = cards.owned.iter().filter(|n| **n > 0).count();
    let drawn = games::title_art(&data.game_id).map_or(&[][..], |art| &art.cards);
    let set = drawn
        .iter()
        .enumerate()
        .map(|(i, states)| {
            let plain = cards.owned.get(i).copied().unwrap_or(0);
            let foil = cards.foil_owned.get(i).copied().unwrap_or(0);
            let copies = plain + foil;
            let art = &states[if plain > 0 {
                1
            } else if foil > 0 {
                2
            } else {
                0
            }];
            view! {
                <li>
                    <span inner_html=art.clone()></span>
                    {(copies > 1).then(|| view! { <span class="tt-copies">"×"{copies}</span> })}
                </li>
            }
        })
        .collect_view();
    let drops = match cards.drops_remaining {
        0 => t.s("steam-drops-done", "You have earned every card drop for this title.").to_owned(),
        n => t
            .with("steam-drops-left", "Card drops remaining: {{n}}. Keep playing to earn them.", &[("n", &n)])
            .into_owned(),
    };
    let of = drawn.len();
    view! {
        <section id="cards" class="tt-block" aria-labelledby="tt-cards-h">
            <h2 id="tt-cards-h">
                {t.s("steam-trading-cards", "Trading Cards")}
                <span class="tt-count">
                    {t.with("steam-cards-have", "{{have}} of {{total}}", &[("have", &have), ("total", &of)]).into_owned()}
                </span>
            </h2>
            <ul class="tt-cards">{set}</ul>
            <p class="tt-note">{drops}</p>
            <div class="tt-foot">
                <span>
                    {t
                        .with(
                            "steam-badge-level",
                            "Badge level {{level}} of {{max}}",
                            &[("level", &cards.badge_level), ("max", &5)],
                        )
                        .into_owned()}
                </span>
                <button type="button" class="tt-btn tt-go" data-craft="false" disabled=!cards.can_craft>
                    {t.with("steam-craft-badge", "Craft badge (+{{xp}} XP)", &[("xp", &100)]).into_owned()}
                </button>
                {cards
                    .can_craft_foil
                    .then(|| {
                        view! {
                            <button type="button" class="tt-btn tt-go" data-craft="true">
                                {t.s("steam-craft-foil", "Craft foil badge")}
                            </button>
                        }
                    })}
                <a href=localized("/games/inventory")>{t.s("steam-view-inventory", "Inventory")}</a>
            </div>
        </section>
    }
    .into_any()
}

/// "1h 5m", or "45m" (`GameTracker`).
fn minutes(m: f64) -> String {
    let m = m.max(0.0) as u64;
    if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m}m") }
}

fn tracker(signed_in: bool, id: &str, backlog: Option<Backlog>, rival: Option<Rival>) -> AnyView {
    let t = use_t("f-arcade");
    let mine = backlog.as_ref().and_then(|b| b.mine.as_ref());
    let status = mine.map_or("", |m| m.status.as_str());
    let finished = status == "finished" || status == "completed";
    let hours = mine.and_then(|m| m.finish_minutes).map(|m| ((m / 60.0 * 10.0).round() / 10.0).to_string());
    let labels = [
        ("", t.s("status-none", "Not tracked")),
        ("want", t.s("status-want", "Want to play")),
        ("playing", t.s("status-playing", "Playing")),
        ("finished", t.s("status-finished", "Finished")),
        ("completed", t.s("status-completed", "100% complete")),
        ("dropped", t.s("status-dropped", "Dropped")),
    ];
    let pick = signed_in.then(|| {
        view! {
            <label class="tt-field">
                {t.s("your-status", "Your status")}
                <select class="tt-input" data-status disabled=backlog.is_none()>
                    {labels
                        .map(|(value, label)| {
                            view! { <option value=value selected=value == status>{label}</option> }
                        })}
                </select>
            </label>
            <label class="tt-field" data-hours hidden=!finished>
                {t.s("hours-label", "Hours to finish")}
                <span class="tt-row">
                    <input class="tt-input" inputmode="decimal" maxlength="5" value=hours.unwrap_or_default() />
                    <button type="button" class="tt-btn" data-save-hours>{t.s("save", "Save")}</button>
                </span>
            </label>
        }
    });
    let median = backlog.as_ref().and_then(|b| b.stats.median_minutes.filter(|m| *m > 0.0).map(|m| (m, b.stats.count)));
    let median = match median {
        Some((time, count)) => t
            .count(
                "median-line",
                "Median time to finish: {{time}} ({{count}} player)",
                "Median time to finish: {{time}} ({{count}} players)",
                usize::try_from(count).unwrap_or(0),
            )
            .replace("{{time}}", &minutes(time)),
        None => t.s("median-none", "No completion times yet.").to_owned(),
    };
    let rival = rival.filter(|_| signed_in).and_then(|r| {
        let row = r.rival?;
        let said = match r.state.as_deref() {
            Some("behind") => t.with(
                "rival-behind",
                "You're ahead of {{name}}. We'll tell you if they pass you.",
                &[("name", &row.name)],
            ),
            _ => t.with(
                "rival-ahead",
                "Your rival: {{name}} (#{{rank}}) is {{gap}} points ahead.",
                &[
                    ("name", &row.name),
                    ("rank", &row.rank),
                    ("gap", &grouped((row.score - r.my_score.unwrap_or(0.0)).abs())),
                ],
            ),
        };
        Some(view! { <p class="tt-rival">{icon(Icon::Swords, "")} <span>{said.into_owned()}</span></p> })
    });
    view! {
        <section class="tt-block tt-tracker" data-tracker=id.to_owned()>
            <div class="tt-row">{pick}</div>
            <p class="tt-note">{median}</p>
            {rival}
        </section>
    }
    .into_any()
}

/// A score with its thousands marked.
fn grouped(n: f64) -> String {
    let digits = (n.max(0.0) as u64).to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn face(image: Option<&str>, name: &str) -> AnyView {
    match image.filter(|image| !image.is_empty()) {
        Some(src) => {
            view! { <img class="tt-face" src=src.to_owned() alt="" width="32" height="32" loading="lazy" /> }.into_any()
        }
        None => {
            let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            view! { <span class="tt-face" aria-hidden="true">{initial}</span> }.into_any()
        }
    }
}

fn stars(value: u32, label: &str) -> AnyView {
    let stars = (1..=5)
        .map(|n| view! { <span class="tt-star" data-on=(n <= value).to_string()>{icon(Icon::Star, "")}</span> })
        .collect_view();
    view! { <span class="tt-stars" role="img" aria-label=format!("{label}: {value} / 5")>{stars}</span> }.into_any()
}

fn report(signed_in: bool, own: bool, kind: &'static str, id: &str) -> Option<AnyView> {
    let t = use_t("game-reports");
    (signed_in && !own).then(|| {
        view! {
            <button type="button" class="tt-text" data-report=kind data-id=id.to_owned()>
                {icon(Icon::Flag, "")} {t.s("report", "Report")}
            </button>
        }
        .into_any()
    })
}

fn removed() -> AnyView {
    let t = use_t("game-reports");
    view! { <p class="tt-note" role="status">{t.s("removed-by-moderator", "Removed by a moderator")}</p> }.into_any()
}

/// Steam's words for the share of reviews that are positive (`summaryLabel`), from three reviews on.
fn summary(t: T, positive: u64, total: u64) -> Option<&'static str> {
    if total < 3 {
        return None;
    }
    let share = (positive.min(total) * 200 + total) / (total * 2);
    Some(match share {
        80.. => t.s("steam-rev-very-positive", "Very Positive"),
        70.. => t.s("steam-rev-mostly-positive", "Mostly Positive"),
        40.. => t.s("steam-rev-mixed", "Mixed"),
        20.. => t.s("steam-rev-mostly-negative", "Mostly Negative"),
        _ => t.s("steam-rev-very-negative", "Very Negative"),
    })
}

fn reviews(t: T, data: &TitlePage, address: &Address, recent: bool) -> AnyView {
    let count = (data.agg.count > 0).then(|| {
        let label = summary(t, data.agg.positive, data.agg.count).map(|label| [label, " · "].concat());
        let said =
            [label.unwrap_or_default(), data.agg.average.to_string(), " · ".to_owned(), data.agg.count.to_string()];
        view! { <span class="tt-count">{said.concat()}</span> }
    });
    let mine = data.reviews.iter().find(|r| r.is_mine);
    let write = match (data.signed_in, mine) {
        (true, Some(mine)) if mine.removed => view! {
            <div class="tt-write">
                <h3>{t.s("your-review", "Your review")}</h3>
                {removed()}
            </div>
        }
        .into_any(),
        (true, mine) => write_form(t, mine),
        (false, _) => {
            let back = crate::address::href("/login", &[("callbackURL", Some(&address.path))]);
            view! {
                <p>
                    <a class="tt-btn" href=back>{t.s("steam-review-signin", "Sign in to write a review")}</a>
                </p>
            }
            .into_any()
        }
    };
    let sort = (data.reviews.len() > 1).then(|| {
        let one = |key: &'static str, label: &'static str, on: bool| {
            view! { <button type="button" class="tt-btn" data-sort=key aria-pressed=on.to_string()>{label}</button> }
        };
        view! {
            <div class="tt-row" role="group" aria-label=t.s("reviews-sort", "Sort reviews")>
                {one("helpful", t.s("sort-helpful", "Most helpful"), !recent)}
                {one("recent", t.s("sort-recent", "Newest"), recent)}
            </div>
        }
    });
    let list = match data.reviews.is_empty() {
        true => {
            view! { <p class="tt-note">{t.s("no-reviews-hint", "Be the first to say what you thought of it.")}</p> }
                .into_any()
        }
        false => {
            let rows = data.reviews.iter().map(|r| review(t, data, r)).collect_view();
            view! { <ul class="tt-reviews">{rows}</ul> }.into_any()
        }
    };
    view! {
        <section id="reviews" class="tt-block" aria-labelledby="tt-reviews-h">
            <h2 id="tt-reviews-h">{t.s("reviews", "Reviews")} {count}</h2>
            {write}
            {sort}
            {list}
        </section>
    }
    .into_any()
}

fn write_form(t: T, mine: Option<&Review>) -> AnyView {
    let chosen = mine.map_or(0, |r| r.stars);
    let text = mine.and_then(|r| r.body.clone()).unwrap_or_default();
    let length = text.encode_utf16().count();
    let rate = (1..=5)
        .map(|n| {
            view! {
                <button
                    type="button"
                    class="tt-star"
                    data-rate=n.to_string()
                    data-on=(n <= chosen).to_string()
                    aria-label=n.to_string()
                    aria-pressed=(n == chosen).to_string()
                >
                    {icon(Icon::Star, "")}
                </button>
            }
        })
        .collect_view();
    let heading = match mine {
        Some(_) => t.s("your-review", "Your review"),
        None => t.s("write-review", "Write a review"),
    };
    let send = match mine {
        Some(_) => t.s("update", "Update"),
        None => t.s("post", "Post"),
    };
    view! {
        <div class="tt-write">
            <h3>{heading}</h3>
            <span class="tt-stars" role="group" aria-label=t.s("your-rating", "Your rating")>{rate}</span>
            <textarea
                class="tt-input"
                rows="4"
                maxlength="2000"
                dir="auto"
                placeholder=t.s("review-placeholder", "Share your thoughts (optional)")
                aria-label=t.s("write-review", "Write a review")
            >
                {text}
            </textarea>
            <div class="tt-row">
                <button type="button" class="tt-btn tt-go" data-post>{send}</button>
                <span class="tt-note" role="status" data-said></span>
                <span class="tt-note" aria-live="polite" data-length hidden={length < 1800}>
                    {t.with("review-length", "{{used}}/{{max}}", &[("used", &length), ("max", &2000)]).into_owned()}
                </span>
            </div>
        </div>
    }
    .into_any()
}

fn review(t: T, data: &TitlePage, r: &Review) -> AnyView {
    let name = r.author.name.clone().or_else(|| r.author.handle.clone()).unwrap_or_else(|| "User".to_owned());
    let (kind, word, thumb) = match r.stars {
        4.. => ("recommended", t.s("steam-rev-recommended", "Recommended"), Icon::ThumbsUp),
        3 => ("mixed", t.s("steam-rev-mixed-short", "Mixed"), Icon::ThumbsUp),
        _ => ("not-recommended", t.s("steam-rev-not-recommended", "Not recommended"), Icon::ThumbsDown),
    };
    let played = r.playtime_seconds.filter(|s| *s > 0.0).map(|s| {
        let time = playtime_words(s);
        view! {
            <span class="tt-note">
                {t.with("steam-on-record", "{{time}} on record", &[("time", &time)]).into_owned()}
            </span>
        }
    });
    let text = match (r.removed, r.body.as_deref().filter(|b| !b.is_empty())) {
        (true, _) => Some(removed()),
        (false, Some(body)) => Some(view! { <p class="tt-words" dir="auto">{body.to_owned()}</p> }.into_any()),
        _ => None,
    };
    let given = (!r.removed && !r.awards.is_empty()).then(|| {
        let medals = r
            .awards
            .iter()
            .map(|a| {
                let def = data.award_catalog.iter().find(|d| d.id == a.award_id);
                view! {
                    <li title=def.map(|d| d.name.clone())>
                        <span aria-hidden="true">{def.map_or_else(|| "🏅".to_owned(), |d| d.emoji.clone())}</span>
                        " "
                        {a.count}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="tt-medals" aria-label=t.s("steam-rev-awards", "Awards")>{medals}</ul> }
    });
    let helpful = (!r.removed).then(|| {
        view! {
            <button
                type="button"
                class="tt-text"
                data-vote=r.id.clone()
                aria-pressed=(r.my_vote == Some(true)).to_string()
                disabled=r.is_mine
            >
                {icon(Icon::ThumbsUp, "")} {r.helpful_count} " " {t.s("helpful", "helpful")}
            </button>
        }
    });
    let award = (data.signed_in && !r.is_mine).then(|| {
        let choices = data
            .award_catalog
            .iter()
            .map(|a| {
                let price = t
                    .count(
                        "steam-market-price",
                        "{{n}} coin",
                        "{{n}} coins",
                        usize::try_from(a.price_coins).unwrap_or(0),
                    )
                    .replace("{{n}}", &a.price_coins.to_string());
                view! {
                    <button type="button" class="tt-btn" data-award=a.id.clone() data-id=r.id.clone()>
                        <span aria-hidden="true">{a.emoji.clone()}</span>
                        " "
                        {a.name.clone()}
                        " · "
                        {price}
                    </button>
                }
            })
            .collect_view();
        view! {
            <details class="mq-menu tt-awards">
                <summary>{icon(Icon::Award, "")} <span>{t.s("steam-rev-award", "Award")}</span></summary>
                <div class="tt-panel">{choices}</div>
            </details>
        }
    });
    view! {
        <li>
            {face(r.author.image.as_deref(), &name)}
            <div>
                <div class="tt-row">
                    <bdi class="tt-name">{name.clone()}</bdi>
                    {stars(r.stars, t.s("rating", "Rating"))}
                    <span class="tt-rec" data-rec=kind>{icon(thumb, "")} {word}</span>
                    {played}
                </div>
                {text}
                {given}
                <div class="tt-row">
                    {helpful}
                    {report(data.signed_in, r.is_mine, "game-review", &r.id)}
                    {award}
                </div>
            </div>
        </li>
    }
    .into_any()
}

fn guides(t: T, data: &TitlePage) -> AnyView {
    let write = data.signed_in.then(|| {
        view! {
            <a class="tt-btn tt-end" href=localized(&["/games/", &data.game_id, "/guides/new"].concat())>
                {t.s("write-guide", "Write a guide")}
            </a>
        }
    });
    let list = match data.guides.is_empty() {
        true => view! { <p class="tt-note">{t.s("no-guides-hint", "Guides written by players will appear here.")}</p> }
            .into_any(),
        false => {
            let rows = data
                .guides
                .iter()
                .map(|g| {
                    let to = ["/games/", &data.game_id, "/guides/", &g.id].concat();
                    let draft = (!g.published).then(|| {
                        view! { <span class="tt-note">" ("{t.s("draft", "draft")}")"</span> }
                    });
                    let after = match g.removed {
                        true => Some(removed()),
                        false => report(data.signed_in, g.is_mine || !g.published, "game-guide", &g.id),
                    };
                    view! {
                        <li>
                            <a class="tt-line" href=localized(&to)>
                                {icon(Icon::BookOpen, "")}
                                <span>
                                    <span class="tt-name" dir="auto">{g.title.clone()} {draft}</span>
                                    <bdi class="tt-note">
                                        {g.author.name.clone().or_else(|| g.author.handle.clone())}
                                    </bdi>
                                </span>
                            </a>
                            {after}
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="tt-lines">{rows}</ul> }.into_any()
        }
    };
    view! {
        <section id="guides" class="tt-block" aria-labelledby="tt-guides-h">
            <h2 id="tt-guides-h">{t.s("guides", "Player guides")} {write}</h2>
            {list}
        </section>
    }
    .into_any()
}

fn replay_board(replays: &[Replay]) -> AnyView {
    let t = use_t("replay-library");
    let list = match replays.is_empty() {
        true => view! { <p class="tt-note">{t.s("board-empty", "No public replays yet")}</p> }.into_any(),
        false => {
            let rows = replays
                .iter()
                .map(|r| {
                    let author = r
                        .author
                        .name
                        .clone()
                        .or_else(|| r.author.handle.clone())
                        .unwrap_or_else(|| t.s("someone", "Someone").to_owned());
                    let score = r.score.map_or_else(|| t.s("unscored", "Unscored").to_owned(), grouped);
                    let label = t.with(
                        "board-row-aria",
                        "Watch replay by {{author}}, score {{score}}",
                        &[("author", &author), ("score", &score)],
                    );
                    let seconds = (r.duration_ms / 1000.0).round().max(0.0) as u64;
                    let length = match seconds / 60 {
                        0 => format!("{seconds}s"),
                        m => format!("{m}m {}s", seconds % 60),
                    };
                    let day = Moment::read(&r.created_at).map(|at| at.day(Day::Medium));
                    view! {
                        <li>
                            <a class="tt-line" href=localized(&["/replays/", &r.id].concat()) aria-label=label.into_owned()>
                                <span>
                                    <span class="tt-name">{score} " · " <bdi>{author}</bdi></span>
                                    <span class="tt-note">{length} " · " {day}</span>
                                </span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="tt-lines">{rows}</ul> }.into_any()
        }
    };
    view! {
        <section id="replays" class="tt-block" aria-labelledby="tt-replays-h">
            <h2 id="tt-replays-h">{t.s("board-title", "Replays")}</h2>
            {list}
        </section>
    }
    .into_any()
}

/// "How do I play?": shut until it is asked for.
fn how_to_play(id: &str) -> AnyView {
    let t = use_t("f-devplatform");
    let ask = t.s("howToPlay-ask", "Ask about this game");
    view! {
        <details class="tt-block tt-how" data-how=id.to_owned()>
            <summary>{icon(Icon::HelpCircle, "")} {t.s("howToPlay-title", "How do I play?")}</summary>
            <form class="tt-row">
                <input class="tt-input" maxlength="400" aria-label=ask placeholder=ask />
                <button type="submit" class="tt-btn" disabled>{t.s("howToPlay-submit", "Ask")}</button>
            </form>
            <p class="tt-words" aria-live="polite" data-answer></p>
            <p class="tt-note">
                {t.s("howToPlay-note", "AI answers use only this game’s description and can be incomplete.")}
            </p>
        </details>
    }
    .into_any()
}

/// "Playing this game": what the capabilities registry claims, and no more.
fn playing(caps: &Caps) -> AnyView {
    let t = use_t("game-access");
    let input = |key: &str| match key {
        "keyboard" => (t.s("input-keyboard", "keyboard"), t.s("required-keyboard", "Needs a keyboard")),
        "mouse" => (t.s("input-mouse", "mouse"), t.s("required-mouse", "Needs a mouse")),
        "touch" => (t.s("input-touch", "touch"), t.s("required-touch", "Needs a touch screen")),
        "gamepad" => (t.s("input-gamepad", "gamepad"), t.s("required-gamepad", "Needs a gamepad")),
        _ => (t.s("input-gyro", "motion sensors"), t.s("required-gyro", "Needs motion sensors")),
    };
    let mut controls = Vec::new();
    if !caps.input.supported.is_empty() {
        let names: Vec<&str> = caps.input.supported.iter().map(|m| input(m).0).collect();
        // The browser writes the list as its language does (`data-or`); this is what it says until then.
        let said = t.with("controls-with", "Play with {{inputs}}", &[("inputs", &names.join(", "))]);
        let template = t.with("controls-with", "Play with {{inputs}}", &[("inputs", &"%s")]);
        controls.push(
            view! { <li data-or=names.join("\n") data-template=template.into_owned()>{said.into_owned()}</li> }
                .into_any(),
        );
    }
    controls.extend(caps.input.required.iter().map(|r| view! { <li>{input(r).1}</li> }.into_any()));
    let most = caps.max_players.unwrap_or(0);
    let players = caps
        .players
        .iter()
        .map(|mode| {
            let said = match (mode.as_str(), caps.max_players) {
                ("single", _) => t.s("players-single", "1 player").to_owned(),
                ("online-versus", Some(_)) => t
                    .with("players-online-versus", "Up to {{n}} online, against each other", &[("n", &most)])
                    .into_owned(),
                ("online-coop", Some(_)) => {
                    t.with("players-online-coop", "Up to {{n}} online, together", &[("n", &most)]).into_owned()
                }
                ("online-versus", None) => t.s("players-online-versus-open", "Online, against each other").to_owned(),
                ("online-coop", None) => t.s("players-online-coop-open", "Online, together").to_owned(),
                _ => t.s("players-leaderboard", "Compete on leaderboards").to_owned(),
            };
            view! { <li>{said}</li> }
        })
        .collect_view();
    let features = caps
        .accessibility
        .iter()
        .map(|f| {
            if f == "assist-mode" && caps.shared_assists {
                return view! {
                    <li>
                        <a href=localized("/settings/game-assists")>
                            {t.s("assists-shared", "Assists: set them once in Game assists")}
                        </a>
                    </li>
                }
                .into_any();
            }
            let said = match f.as_str() {
                "assist-mode" if caps.own_assists => t.s("assists-own", "Assists are in this game's own settings"),
                "assist-mode" => t.s("feature-assist-mode", "Assists are available"),
                "remappable-input" => t.s("feature-remappable-input", "Controls can be remapped"),
                "reduced-flashing" => t.s("feature-reduced-flashing", "Can turn off flashing"),
                "colorblind-safe" => t.s("feature-colorblind-safe", "Works for colour-blind players"),
                "subtitles" => t.s("feature-subtitles", "Has subtitles"),
                _ => t.s("feature-no-timed-input", "Works without timed input"),
            };
            view! { <li>{said}</li> }.into_any()
        })
        .collect_view();
    let access = match caps.accessibility.is_empty() {
        true => view! {
            <p class="tt-note">
                {t.s("accessibility-none", "No accessibility features are listed for this game yet.")}
            </p>
        }
        .into_any(),
        false => view! { <ul>{features}</ul> }.into_any(),
    };
    let content = (!caps.descriptors.is_empty()).then(|| {
        let rows = caps
            .descriptors
            .iter()
            .map(|d| {
                let said = match d.as_str() {
                    "flashing" => t.s("descriptor-flashing", "This game contains flashing lights."),
                    "gambling-themes" => t.s("descriptor-gambling-themes", "Gambling themes"),
                    "violence" => t.s("descriptor-violence", "Violence"),
                    "user-content" => t.s("descriptor-user-content", "Content made by players"),
                    _ => t.s("descriptor-ai-generated", "AI-generated content"),
                };
                view! { <li>{said}</li> }
            })
            .collect_view();
        view! {
            <h3>{t.s("content-heading", "Content")}</h3>
            <ul>{rows}</ul>
        }
    });
    view! {
        <section class="tt-block tt-playing" id="playing" aria-labelledby="tt-playing-h">
            <h2 id="tt-playing-h">{t.s("playing-heading", "Playing this game")}</h2>
            <h3>{t.s("controls-heading", "Controls")}</h3>
            <ul>{controls}</ul>
            <h3>{t.s("players-heading", "Players")}</h3>
            <ul>{players}</ul>
            <h3>{t.s("accessibility-heading", "Accessibility")}</h3>
            {access}
            {content}
        </section>
    }
    .into_any()
}

fn also(t: T, data: &TitlePage) -> Option<AnyView> {
    if data.also_played.is_empty() {
        return None;
    }
    let rows = data
        .also_played
        .iter()
        .map(|a| {
            let art = games::capsule_of(&a.id).unwrap_or_default();
            view! {
                <li>
                    <a class="tt-line" href=localized(&["/games/", &a.id].concat())>
                        <span class="tt-thumb" inner_html=art></span>
                        <span class="tt-name">{a.title.clone()}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <section class="tt-block" aria-labelledby="tt-also-h">
                <h2 id="tt-also-h">{t.s("steam-also-played", "Players also played")}</h2>
                <ul class="tt-lines">{rows}</ul>
            </section>
        }
        .into_any(),
    )
}

fn player(t: T, p: &Player) -> AnyView {
    let name = p.name.clone().or_else(|| p.handle.clone()).unwrap_or_else(|| t.s("steam-player", "Player").to_owned());
    let to = ["/games/profile/", p.handle.as_deref().unwrap_or(&p.user_id)].concat();
    let time = playtime_words(p.total_seconds);
    let mut line = t.with("steam-on-record", "{{time}} on record", &[("time", &time)]).into_owned();
    if p.last_two_weeks_seconds > 0.0 {
        let time = playtime_words(p.last_two_weeks_seconds);
        line += " · ";
        line += &t.with("steam-past-two-weeks", "{{time}} past two weeks", &[("time", &time)]);
    }
    view! {
        <li>
            <a class="tt-line" href=localized(&to)>
                {face(p.image.as_deref(), &name)}
                <span>
                    <bdi class="tt-name">{name.clone()}</bdi>
                    <span class="tt-note">{line}</span>
                </span>
            </a>
        </li>
    }
    .into_any()
}

fn friends(t: T, data: &TitlePage) -> AnyView {
    let friends = &data.extras.friends;
    let heading = match data.kind == "app" {
        true => t.s("steam-friends-use", "Friends who use it"),
        false => t.s("steam-friends-play", "Friends who play"),
    };
    let body = if !data.signed_in {
        let said = t.s("steam-friends-signin", "Sign in to see which of the people you follow are here.");
        view! { <p class="tt-note">{said}</p> }.into_any()
    } else if friends.is_empty() {
        let said = t.s("steam-friends-none", "None of the people you follow have played this yet.");
        view! { <p class="tt-note">{said}</p> }.into_any()
    } else {
        let rows = friends.iter().map(|p| player(t, p)).collect_view();
        view! { <ul class="tt-lines">{rows}</ul> }.into_any()
    };
    let count =
        (data.signed_in && !friends.is_empty()).then(|| view! { <span class="tt-count">{friends.len()}</span> });
    view! {
        <section id="friends" class="tt-block" aria-labelledby="tt-friends-h">
            <h2 id="tt-friends-h">{heading} {count}</h2>
            {body}
        </section>
    }
    .into_any()
}

fn community(t: T, data: &TitlePage, off_site: bool) -> AnyView {
    let groups = match data.extras.communities.is_empty() {
        true => {
            view! { <p class="tt-note">{t.s("steam-community-none", "No group has made this title its home yet.")}</p> }
                .into_any()
        }
        false => {
            let rows =
                data.extras
                    .communities
                    .iter()
                    .map(|c| {
                        let mark = match c.icon.clone().filter(|i| !i.is_empty()) {
                            Some(mark) => view! { <span class="tt-face" aria-hidden="true">{mark}</span> }.into_any(),
                            None => view! { <span class="tt-face" aria-hidden="true">{icon(Icon::Users, "")}</span> }
                                .into_any(),
                        };
                        view! {
                            <li>
                                <a class="tt-line" href=localized(&["/c/", &c.slug].concat())>
                                    {mark}
                                    <span>
                                        <span class="tt-name" dir="auto">{c.name.clone()}</span>
                                        <span class="tt-note">
                                            {t
                                                .with("steam-members", "Members: {{n}}", &[("n", &c.member_count)])
                                                .into_owned()}
                                        </span>
                                    </span>
                                </a>
                            </li>
                        }
                    })
                    .collect_view();
            view! { <ul class="tt-lines">{rows}</ul> }.into_any()
        }
    };
    let top = (!off_site && !data.extras.top_players.is_empty()).then(|| {
        let rows = data.extras.top_players.iter().map(|p| player(t, p)).collect_view();
        view! {
            <h3>{t.s("steam-most-played-by", "Most played by")}</h3>
            <ul class="tt-lines">{rows}</ul>
        }
    });
    view! {
        <section id="community" class="tt-block" aria-labelledby="tt-community-h">
            <h2 id="tt-community-h">{t.s("steam-community", "Community")}</h2>
            {groups}
            {top}
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::{grouped, minutes};

    #[test]
    fn times_and_scores_read_as_reacts_do() {
        assert_eq!((minutes(45.0), minutes(65.0)), ("45m".to_owned(), "1h 5m".to_owned()));
        assert_eq!((grouped(999.0), grouped(1_234_567.0)), ("999".to_owned(), "1,234,567".to_owned()));
    }
}
