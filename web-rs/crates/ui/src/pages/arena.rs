//! /compete and /wager/:id (`app/routes/_site/compete.tsx`, `components/{compete,wager}/`,
//! `components/feed/{Ranked,Leaderboard}Column.tsx`): the arena; the speedrun boards are `speedruns.rs`. A member who
//! shut themselves out of money games is shown no wager: the ladders in place of that tab, and until when in place of
//! a match (`components/settings/ExcludedNotice.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Said, drawn, exclusion, speedruns};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::calc::html::apart;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::poster;
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};
use crate::viewer::Viewer;

pub(super) fn viewer() -> Viewer {
    use_context::<StoredValue<Viewer>>().map(|v| v.get_value()).unwrap_or_default()
}

/// The last answer: the list the build made for the page (`scripts/web-rs/data.ts`, `arena`).
#[derive(Deserialize)]
struct Lists {
    ranked: Vec<Game>,
    handicap: Vec<String>,
    wager: Vec<WagerGame>,
    #[serde(rename = "minStake")]
    min_stake: i64,
    #[serde(rename = "maxStake")]
    max_stake: i64,
}

#[derive(Deserialize, Clone)]
struct Game {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct WagerGame {
    id: String,
    title: String,
    authoritative: bool,
}

fn lists(answers: &Answers) -> Option<Lists> {
    answers.found(answers.0.len().checked_sub(1)?)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Who {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

impl Who {
    fn called(&self) -> String {
        let given = self.name.as_deref().filter(|n| !n.is_empty()).or(self.handle.as_deref());
        given.map_or_else(|| use_t("feed").s("player-fallback", "Player").to_owned(), str::to_owned)
    }
}

fn face(who: &Who, size: u32) -> impl IntoView + use<> {
    view! { <UserAvatar src=who.image.clone() size=size fallback_name=who.called() initials=true /> }
}

/// A button the browser hears by `data-act`.
fn act(variant: Variant, act: &'static str, label: impl IntoView + 'static) -> impl IntoView {
    view! {
        <button type="button" data-slot="button" data-variant=variant.name() data-size=Size::Sm.name()
            class=variant.class(Size::Sm) data-act=act>
            <span data-slot="button-label" class="contents">{label}</span>
        </button>
    }
}

fn submit(label: &'static str, disabled: bool) -> impl IntoView {
    view! {
        <button type="submit" data-slot="button" data-variant="primary" data-size="default"
            class=Variant::Primary.class(Size::Default) disabled=disabled>
            <span data-slot="button-label" class="contents">{label}</span>
        </button>
    }
}

fn link_button(to: String, label: &'static str) -> impl IntoView {
    view! {
        <a data-slot="button" data-variant="default" data-size="sm"
            class=Variant::Default.class(Size::Sm) href=to>{label}</a>
    }
}

fn empty(text: &'static str) -> impl IntoView {
    view! { <p class="ar-empty" data-slot="empty-state">{text}</p> }
}

/// A list with nothing in it: what will be here, the way in, and the list's own drawing at the size of the full page.
pub(super) fn vacant(
    title: &'static str,
    note: &'static str,
    next: impl IntoView + 'static,
    drawing: impl IntoView + 'static,
) -> impl IntoView {
    view! {
        <section class="ar-vacant">
            <div class="ar-vacant-say">
                <h2 class="ar-big">{title}</h2>
                <p>{note}</p>
                <div class="ar-acts">{next}</div>
            </div>
            {drawing}
        </section>
    }
}

/// The way to a page, as the one button of an empty one.
pub(super) fn onward(to: &str, label: &'static str) -> impl IntoView + use<> {
    view! {
        <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=localized(to)>{label}</a>
    }
}

pub(super) fn sign_in(back: &str) -> impl IntoView + use<> {
    onward(&["/login?callbackURL=", &segment(back)].concat(), use_t("common").s("sign-in", "Sign in"))
}

pub(super) fn open_word() -> &'static str {
    use_t("c-tournaments").s("place-open", "Place open")
}

/// The places of a ladder that nobody holds yet, from `from` to the fifth.
pub(super) fn open_places(from: usize) -> impl IntoView {
    (from..=5)
        .map(|place| {
            view! {
                <li class="ar-rank ar-rank--open">
                    <span class="ar-place">{place}</span>
                    <span class="ar-seat" aria-hidden="true"></span>
                    <span class="ar-who">{open_word()}</span>
                    <span class="ar-score" aria-hidden="true">"–"</span>
                </li>
            }
        })
        .collect_view()
}

/// An empty knockout of eight: the first round, the semifinals, the final and the winner's place.
fn bracket() -> impl IntoView {
    let round = |matches: usize| {
        let matches = (0..matches)
            .map(|_| view! { <div class="ar-match"><span class="ar-slot">{open_word()}</span><span class="ar-slot">{open_word()}</span></div> })
            .collect_view();
        view! { <div class="ar-round">{matches}</div> }
    };
    view! {
        <div class="ar-tree" aria-hidden="true">
            {round(4)}{round(2)}{round(1)}
            <div class="ar-round"><span class="ar-slot ar-slot--cup">{icon(Icon::Trophy, "")}</span></div>
        </div>
    }
}

/// What a visitor finds at an address that is a member's.
fn way_in(back: &str) -> AnyView {
    let to = ["/login?callbackURL=", &segment(back)].concat();
    view! { <p class="ar-empty">{link_button(to, use_t("common").s("sign-in", "Sign in"))}</p> }.into_any()
}

/// The head of every arena page: the name as a poster.
pub(super) fn head(title: String) -> impl IntoView {
    let style = poster(&title);
    view! {
        <header data-slot="page-header" class="ar-head">
            <h1 class="ar-title" style=style dir="auto">{title}</h1>
        </header>
    }
}

// --- /compete ---

fn tab_of(address: &Address, excluded: bool) -> &'static str {
    match address.query("tab") {
        Some("tournaments") => "tournaments",
        Some("speedruns") => "speedruns",
        Some("wagers") if !excluded => "wagers",
        Some("leaderboard") => "leaderboard",
        _ => "ranked",
    }
}

fn status(address: &Address) -> &'static str {
    match address.query("status") {
        Some("live") => "LIVE",
        Some("done") => "COMPLETE",
        Some("yours") => "YOURS",
        _ => "REGISTRATION",
    }
}

fn wager_view(address: &Address) -> &'static str {
    if address.query("view") == Some("mine") { "mine" } else { "open" }
}

fn scope(address: &Address) -> &'static str {
    if address.query("scope") == Some("friends") { "friends" } else { "global" }
}

/// The ladder asked for before the list of games is here: the first of `RANKED_GAMES`.
fn ladder(address: &Address) -> String {
    address.query("ladder").unwrap_or("altair").to_owned()
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    match tab_of(address, false) {
        "tournaments" if status(address) != "YOURS" => vec![["/api/tournaments?status=", status(address)].concat()],
        "wagers" => vec![["/api/wager?filter=", wager_view(address)].concat()],
        "leaderboard" => vec![["/api/leaderboards/players?scope=", scope(address)].concat()],
        "speedruns" => speedruns::asks(address),
        "ranked" => vec![
            "/api/ranked".to_owned(),
            ["/api/ranked/", &segment(&ladder(address)), "/leaderboard?scope=season"].concat(),
        ],
        _ => Vec::new(),
    }
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = tab_member_asks(address);
    // Last, so that the tab's own answers stay where they are.
    asks.push(exclusion::ASK.to_owned());
    asks
}

/// Where [`member_asks`] leaves the limits' answer.
fn limits_at(address: &Address) -> usize {
    asks(address).len() + tab_member_asks(address).len()
}

/// A member shut out of wagers who asks for them gets the ladders, which are asked for once that is known.
pub(super) fn then(address: &Address, answers: &Answers) -> Vec<String> {
    let shut = address.query("tab") == Some("wagers")
        && matches!(exclusion::until(answers, limits_at(address)), Some(Some(_)));
    if !shut {
        return Vec::new();
    }
    let ladders = Address::matched("/compete", "/compete", None);
    ladders.map(|at| [asks(&at), tab_member_asks(&at)].concat()).unwrap_or_default()
}

fn tab_member_asks(address: &Address) -> Vec<String> {
    match tab_of(address, false) {
        "ranked" => vec!["/api/ranked/standing".to_owned(), "/api/friendly".to_owned()],
        "tournaments" if status(address) == "YOURS" => {
            let cursor = address.query("cursor").map(|c| ["?cursor=", &segment(c)].concat()).unwrap_or_default();
            vec![["/api/tournaments/mine", &cursor].concat()]
        }
        _ => Vec::new(),
    }
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let viewer = viewer();
    let signed_in = viewer.user.is_some();
    // The limits say it, not the menus' flag alone, which is off when it could not be read.
    let shut = viewer.risk_hidden || (signed_in && exclusion::until(answers, limits_at(address))?.is_some());
    let tab = tab_of(address, shut);
    // Theirs are the ladders' answers, after the limits (`then`).
    let moved;
    let answers = if shut && address.query("tab") == Some("wagers") {
        let after = answers.0.get(limits_at(address) + 1..)?;
        // A visitor's flag is never set, so these are a member's.
        moved = Answers(after.to_vec());
        &moved
    } else {
        answers
    };
    let body = match tab {
        "speedruns" => speedruns::section(answers, &viewer)?,
        "tournaments" => tournaments(address, answers, signed_in)?,
        "wagers" => wagers(address, answers, viewer.user.as_ref().map(|u| u.id.as_str()))?,
        "leaderboard" => players(address, answers, signed_in)?,
        _ => ranked(address, answers, signed_in)?,
    };
    let t = use_t("site");
    let title = t.s("compete-title", "Compete");
    let mut tabs = vec![
        ("ranked", t.s("compete-tab-ranked", "Ranked"), "/compete"),
        ("tournaments", t.s("compete-tab-tournaments", "Tournaments"), "/compete?tab=tournaments"),
        ("speedruns", t.s("compete-tab-speedruns", "Speedruns"), "/compete?tab=speedruns"),
        ("wagers", t.s("compete-tab-wagers", "Wagers"), "/compete?tab=wagers"),
        ("leaderboard", t.s("compete-tab-leaderboard", "Leaderboard"), "/compete?tab=leaderboard"),
    ];
    if shut {
        tabs.retain(|(id, ..)| *id != "wagers");
    }
    let tabs = tabs
        .into_iter()
        .map(|(id, label, to)| Tab { label: label.to_owned(), to: to.to_owned(), current: id == tab })
        .collect::<Vec<_>>();
    drawn(view! {
        <div data-slot="site-main-column" class="ar-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            {head(title.to_owned())}
            <PageTabs label=title tabs=tabs />
            <div class="ar-live" data-signed=signed_in.then_some("")>{body}</div>
        </div>
    })
}

#[derive(Deserialize)]
struct Overview {
    games: Vec<Game>,
    #[serde(default)]
    ratings: Vec<Rating>,
    #[serde(default)]
    incoming: Vec<Challenge>,
    #[serde(default)]
    outgoing: Vec<Challenge>,
}

#[derive(Deserialize)]
struct Tier {
    key: String,
    label: String,
}

#[derive(Deserialize)]
struct Rating {
    game: String,
    rating: i64,
    tier: Option<Tier>,
    wins: i64,
    losses: i64,
    draws: i64,
}

#[derive(Deserialize)]
struct Challenge {
    id: String,
    game: String,
    status: String,
    user: Who,
}

#[derive(Deserialize)]
struct Ladder {
    leaderboard: Vec<Rank>,
}

#[derive(Deserialize)]
struct Rank {
    rank: i64,
    rating: i64,
    tier: Option<Tier>,
    wins: i64,
    losses: i64,
    draws: i64,
    user: Who,
}

pub(super) fn tier_name(id: &str, fallback: &str) -> String {
    let t = use_t("ranked-standing");
    match id {
        "master" => t.s("tier-master", "Master"),
        "diamond" => t.s("tier-diamond", "Diamond"),
        "platinum" => t.s("tier-platinum", "Platinum"),
        "gold" => t.s("tier-gold", "Gold"),
        "silver" => t.s("tier-silver", "Silver"),
        "bronze" => t.s("tier-bronze", "Bronze"),
        _ => return fallback.to_owned(),
    }
    .to_owned()
}

fn record(wins: i64, losses: i64, draws: i64) -> String {
    use_t("ranked-standing")
        .with("record", "{{wins}}W {{losses}}L {{draws}}D", &[("wins", &wins), ("losses", &losses), ("draws", &draws)])
        .into_owned()
}

fn select(name: &'static str, label: &'static str, games: &[Game], chosen: &str) -> impl IntoView + use<> {
    let options = games
        .iter()
        .map(|g| view! { <option value=g.id.clone() selected=g.id == chosen>{g.name.clone()}</option> })
        .collect_view();
    view! { <select data-slot="select" class="ar-field" name=name aria-label=label>{options}</select> }
}

fn handle_field(label: &'static str, placeholder: &'static str) -> impl IntoView {
    view! {
        <input data-slot="input" class="ar-field ar-field--grow" name="opponent" autocomplete="off" list="ar-handles"
            aria-label=label placeholder=placeholder />
    }
}

fn ranked(address: &Address, answers: &Answers, signed_in: bool) -> Option<AnyView> {
    let overview: Overview = answers.found(0)?;
    let board: Ladder = answers.found(1)?;
    let t = use_t("feed");
    let names: Vec<Game> = overview.games.clone();
    let name = |id: &str| names.iter().find(|g| g.id == id).map_or_else(|| id.to_owned(), |g| g.name.clone());
    let chosen = ladder(address);

    let report = move || {
        let t = use_t("feed");
        view! {
            <span class="ar-note">{t.s("report-label", "report:")}</span>
            {act(Variant::Default, "rank-win", t.s("won", "Won"))}
            {act(Variant::Default, "rank-loss", t.s("lost", "Lost"))}
            {act(Variant::Ghost, "rank-draw", t.s("draw", "Draw"))}
        }
    };
    let challenges = |rows: &[Challenge], incoming: bool| -> Vec<AnyView> {
        rows.iter()
            .map(|c| {
                let actions = match (c.status.as_str(), incoming) {
                    ("pending", true) => view! {
                        {act(Variant::Primary, "rank-accept", t.s("accept", "Accept"))}
                        {act(Variant::Ghost, "rank-decline", t.s("decline-challenge", "Decline challenge"))}
                    }
                    .into_any(),
                    ("accepted", _) => report().into_any(),
                    (_, true) => report().into_any(),
                    _ => ().into_any(),
                };
                view! {
                    <li class="ar-row" data-id=c.id.clone()>
                        {face(&c.user, 40)}
                        <span class="ar-who">
                            <strong dir="auto">{c.user.called()}</strong>
                            <span class="ar-note">{name(&c.game)}" · "{c.status.clone()}</span>
                        </span>
                        <span class="ar-acts">{actions}</span>
                    </li>
                }
                .into_any()
            })
            .collect()
    };

    let mine = if signed_in {
        let friendly: Friendly = answers.found(3)?;
        let lists = lists(answers)?;
        let ratings = overview
            .ratings
            .iter()
            .map(|r| {
                view! {
                    <li class="ar-stat">
                        <span class="ar-figure">{r.rating}</span>
                        <span>{name(&r.game)}</span>
                        <span class="ar-note">
                            {r.tier.as_ref().map(|t| [&tier_name(&t.key, &t.label), " · "].concat())}
                            {record(r.wins, r.losses, r.draws)}
                        </span>
                    </li>
                }
            })
            .collect_view();
        let challenge = t.s("challenge-a-player", "Challenge a player");
        view! {
            <section class="ar-panel ar-panel--wide" aria-labelledby="ar-challenge">
                <h2 id="ar-challenge" class="ar-h">{challenge}</h2>
                <form class="ar-form" data-form="ranked" novalidate>
                    {select("game", challenge, &overview.games, &chosen)}
                    {handle_field(t.s("field-handle", "Handle"), t.s("handle-placeholder", "@handle"))}
                    {submit(t.s("challenge-btn", "Challenge"), false)}
                </form>
                <datalist id="ar-handles"></datalist>
            </section>
            {(!overview.ratings.is_empty()).then(|| view! {
                <section class="ar-panel ar-panel--wide">
                    <h2 class="ar-h">{t.s("your-ratings", "Your ratings")}</h2>
                    <ul class="ar-stats">{ratings}</ul>
                </section>
            })}
            {(!overview.incoming.is_empty()).then(|| view! {
                <section class="ar-panel">
                    <h2 class="ar-h">{t.s("challenges-for-you", "Challenges for you")}</h2>
                    <ul>{challenges(&overview.incoming, true)}</ul>
                </section>
            })}
            {(!overview.outgoing.is_empty()).then(|| view! {
                <section class="ar-panel">
                    <h2 class="ar-h">{t.s("your-challenges", "Your challenges")}</h2>
                    <ul>{challenges(&overview.outgoing, false)}</ul>
                </section>
            })}
            {standing(answers.found(2)?)}
            {friendlies(friendly, &lists, &chosen)}
        }
        .into_any()
    } else {
        let s = use_t("ranked-standing");
        view! {
            <section class="ar-panel">
                <h2 class="ar-h">{s.s("heading", "Your season")}</h2>
                <p class="ar-note">{s.s("signed-out", "Sign in to see your standing this season.")}</p>
            </section>
        }
        .into_any()
    };

    let title = t.s("leaderboard", "Leaderboard");
    let rows = board
        .leaderboard
        .iter()
        .map(|r| {
            view! {
                <li class="ar-rank">
                    <span class="ar-place">{r.rank}</span>
                    {face(&r.user, 40)}
                    <span class="ar-who">
                        <strong dir="auto">{r.user.called()}</strong>
                        <span class="ar-note">
                            {r.tier.as_ref().map(|t| [&tier_name(&t.key, &t.label), " · "].concat())}
                            {record(r.wins, r.losses, r.draws)}
                        </span>
                    </span>
                    <span class="ar-score">{r.rating}</span>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <div class="ar-split">
                <div class="ar-main">
                    <section class="ar-panel ar-panel--board" aria-labelledby="ar-ladder">
                        <div class="ar-bar">
                            <h2 id="ar-ladder" class="ar-h">{title}</h2>
                            <form data-form="ladder">{select("ladder", title, &overview.games, &chosen)}</form>
                        </div>
                        {board.leaderboard.is_empty().then(|| view! {
                            <div class="ar-vacant-say">
                                <p class="ar-big">{t.s("ladder-open", "First place is open")}</p>
                                <p>{t.s("no-ranked-players", "No ranked players yet.")}</p>
                                <div class="ar-acts">
                                    {if signed_in {
                                        onward("#ar-challenge", t.s("challenge-a-player", "Challenge a player")).into_any()
                                    } else {
                                        sign_in("/compete").into_any()
                                    }}
                                </div>
                            </div>
                        })}
                        <ol class="ar-ladder">{rows}{open_places(board.leaderboard.len() + 1)}</ol>
                    </section>
                </div>
                <div class="ar-side">{mine}</div>
            </div>
        }
        .into_any(),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    season: i64,
    ends_at: String,
    progress: f64,
    games: Vec<StandingGame>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StandingGame {
    name: String,
    played: bool,
    rating: Option<i64>,
    tier: Option<String>,
    tier_id: Option<String>,
    placements_left: i64,
    wins: i64,
    losses: i64,
    draws: i64,
    place: Option<i64>,
    #[serde(default)]
    beyond_cap: bool,
    of: Option<i64>,
    #[serde(default)]
    shed: f64,
    #[serde(default)]
    idle_days: f64,
}

/// `PLACE_SCAN_CAP` (`lib/ranked/standing.ts`).
const PLACE_CAP: i64 = 5000;

fn standing(data: Standing) -> impl IntoView {
    let t = use_t("ranked-standing");
    let percent = (data.progress.clamp(0.0, 1.0) * 100.0).round();
    let ends = Moment::read(&data.ends_at).map(|at| at.day(Day::Medium)).unwrap_or_default();
    let (played, unplayed): (Vec<_>, Vec<_>) = data.games.into_iter().partition(|g| g.played);
    let season = t.with("season-ends", "Season {{season}} ends {{date}}", &[("season", &data.season), ("date", &ends)]);
    let rest = unplayed.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(", ");
    let rows = played
        .into_iter()
        .map(|g| {
            let t = use_t("ranked-standing");
            let shown = match g.rating {
                None => t
                    .count(
                        "placement-left",
                        "Placement: {{count}} match left",
                        "Placement: {{count}} matches left",
                        g.placements_left.max(0) as usize,
                    )
                    .into_owned(),
                Some(rating) => {
                    let mut shown = rating.to_string();
                    if let Some(tier) = &g.tier {
                        shown += " ";
                        shown += &tier_name(g.tier_id.as_deref().unwrap_or_default(), tier);
                    }
                    shown
                }
            };
            let place = match (g.beyond_cap, g.place, g.of) {
                (true, ..) => t.with("beyond-cap", "Outside the top {{top}}", &[("top", &PLACE_CAP)]).into_owned(),
                (_, Some(place), Some(total)) => t
                    .with("place-of", "Place {{place}} of {{total}}", &[("place", &place), ("total", &total)])
                    .into_owned(),
                (_, Some(place), None) => t.with("place", "Place {{place}}", &[("place", &place)]).into_owned(),
                _ => t.s("off-ladder", "Not on the ladder").to_owned(),
            };
            let decay = (g.shed > 0.0).then(|| {
                let (points, days) = (g.shed.round() as usize, g.idle_days.max(0.0).floor() as i64);
                let key_one = "Down {{count}} point: no ranked match in {{days}} days";
                let key_other = "Down {{count}} points: no ranked match in {{days}} days";
                t.count("decay", key_one, key_other, points).replace("{{days}}", &days.to_string())
            });
            view! {
                <li class="ar-row ar-row--stack">
                    <span class="ar-bar"><strong>{g.name}</strong><span>{shown}</span></span>
                    <span class="ar-note">{record(g.wins, g.losses, g.draws)}" · "{place}</span>
                    {decay.map(|d| view! { <span class="ar-note">{d}</span> })}
                </li>
            }
        })
        .collect_view();
    let none = rows.is_empty();
    view! {
        <section class="ar-panel" aria-labelledby="ar-season">
            <h2 id="ar-season" class="ar-h">{t.s("heading", "Your season")}</h2>
            <p class="ar-note">{season.into_owned()}</p>
            <div class="ar-progress" role="progressbar" aria-label=t.s("season-progress", "Season progress")
                aria-valuemin="0" aria-valuemax="100" aria-valuenow=percent.to_string()>
                <i style=format!("transform:scaleX({})", percent / 100.0)></i>
            </div>
            {none.then(|| empty(t.s("empty", "No ranked matches this season")))}
            <ul>{rows}</ul>
            {(!rest.is_empty()).then(|| {
                view! { <p class="ar-note">{t.with("not-played", "Not played this season: {{games}}", &[("games", &rest)]).into_owned()}</p> }
            })}
        </section>
    }
}

#[derive(Deserialize)]
struct Friendly {
    #[serde(default)]
    challenges: Vec<Friend>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Friend {
    id: String,
    game: String,
    status: String,
    incoming: bool,
    other: Who,
    handicap: Option<Handicap>,
    #[serde(default)]
    rating_gap: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Handicap {
    amount: i64,
    mine: bool,
    launch_url: Option<String>,
}

fn friendlies(friendly: Friendly, lists: &Lists, chosen: &str) -> impl IntoView + use<> {
    let t = use_t("f-competitive");
    let title = t.s("fr-title", "Friendly challenge");
    let hooks = lists.handicap.join(" ");
    let rows = friendly
        .challenges
        .into_iter()
        .map(|r| {
            let game = lists.ranked.iter().find(|g| g.id == r.game).map_or(r.game.clone(), |g| g.name.clone());
            let pending = r.status == "pending";
            let state = if pending { t.s("fr-pending", "Pending") } else { t.s("fr-accepted", "In play") };
            let handicap = r.handicap.as_ref().map(|h| {
                let (key, english) = if h.mine {
                    ("fr-hp-you", "Handicap: you start with +{{n}} max HP (rating gap {{gap}}).")
                } else {
                    ("fr-hp-them", "Handicap: they start with +{{n}} max HP (rating gap {{gap}}).")
                };
                t.with(key, english, &[("n", &h.amount), ("gap", &r.rating_gap)]).into_owned()
            });
            let play = r.handicap.and_then(|h| h.launch_url).filter(|u| u.starts_with('/') && !pending);
            view! {
                <li class="ar-row ar-row--stack" data-id=r.id>
                    <span class="ar-bar">
                        <span><strong>{game}</strong>" · "<bdi>{r.other.called()}</bdi></span>
                        <span class="ar-note">{state}</span>
                    </span>
                    {handicap.map(|h| view! { <span class="ar-note">{h}</span> })}
                    <span class="ar-acts">
                        {(pending && r.incoming).then(|| view! {
                            {act(Variant::Primary, "friend-accept", t.s("fr-accept", "Accept"))}
                            {act(Variant::Default, "friend-decline", t.s("fr-decline", "Decline"))}
                        })}
                        {(!pending).then(|| view! {
                            {play.map(|url| link_button(url, t.s("fr-play-hc", "Play with handicap")))}
                            {act(Variant::Default, "friend-win", t.s("fr-won", "I won"))}
                            {act(Variant::Default, "friend-loss", t.s("fr-lost", "I lost"))}
                        })}
                    </span>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="ar-panel" aria-labelledby="ar-friendly">
            <h2 id="ar-friendly" class="ar-h">{title}</h2>
            <p class="ar-note">{t.s("fr-blurb", "Unranked: no rating changes. Where a game supports it, the lower-rated player gets a head start.")}</p>
            <form class="ar-form" data-form="friendly" data-hooks=hooks novalidate>
                {select("game", t.s("fr-game", "Game"), &lists.ranked, chosen)}
                <input data-slot="input" class="ar-field ar-field--grow" name="opponent" autocomplete="off"
                    list="ar-handles" aria-label=t.s("fr-opponent", "Handle") placeholder=t.s("fr-opponent", "Handle") />
                <label class="ar-check" hidden=!lists.handicap.iter().any(|h| h == chosen)>
                    <input type="checkbox" name="handicap" checked />
                    {t.s("fr-handicap", "Handicap by rating gap")}
                </label>
                {submit(t.s("fr-send", "Send"), false)}
            </form>
            <ul>{rows}</ul>
        </section>
    }
}

#[derive(Deserialize)]
struct Tournaments {
    tournaments: Vec<Tourney>,
    #[serde(default, rename = "nextCursor")]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tourney {
    id: String,
    name: String,
    game_id: String,
    game_title: Option<String>,
    format: String,
    status: String,
    #[serde(default)]
    prize_pool_coins: i64,
    player_count: i64,
    #[serde(default)]
    max_players: i64,
    #[serde(default)]
    hosted: bool,
    #[serde(default)]
    entered: bool,
    placement: Option<i64>,
    prize_coins: Option<i64>,
}

fn format_name(format: &str) -> &'static str {
    match format {
        "SWISS" => use_t("f-competitive").s("swiss-short", "Swiss"),
        "DOUBLE_ELIM" => use_t("double-elimination").s("double-elim-label", "Double elim"),
        "ROUND_ROBIN" => use_t("c-tournaments").s("round-robin", "Round robin"),
        _ => use_t("c-tournaments").s("single-elim-tournaments-index", "Single elim"),
    }
}

/// "1st of 16": English ordinals through the four keys React uses.
fn place_of(place: i64, total: i64) -> String {
    let t = use_t("tournament-prizes");
    let (key, english) = match (place % 10, place % 100) {
        (1, n) if n != 11 => ("yours-place-one", "{{n}}st of {{total}}"),
        (2, n) if n != 12 => ("yours-place-two", "{{n}}nd of {{total}}"),
        (3, n) if n != 13 => ("yours-place-few", "{{n}}rd of {{total}}"),
        _ => ("yours-place-other", "{{n}}th of {{total}}"),
    };
    t.with(key, english, &[("n", &place), ("total", &total)]).into_owned()
}

fn tournament_card(tourney: Tourney, yours: bool) -> impl IntoView {
    let t = use_t("c-tournaments");
    let game = tourney.game_title.clone().unwrap_or(tourney.game_id.clone());
    let state = match tourney.status.as_str() {
        "REGISTRATION" => yours.then(|| t.s("registering", "Registering")),
        "LIVE" => Some(t.s("live", "Live")),
        "CANCELLED" => Some(t.s("status-cancelled", "Cancelled")),
        _ => Some(if yours { t.s("done-tournaments-id", "Finished") } else { t.s("done", "Done") }),
    };
    let to = ["/tournaments/", &segment(&tourney.id)].concat();
    let extra = if yours {
        let p = use_t("tournament-prizes");
        view! {
            {tourney.hosted.then(|| view! { <span>{p.s("yours-host", "Host")}</span> })}
            {tourney.entered.then(|| view! {
                <span>{tourney.placement.map_or_else(
                    || p.s("yours-entered", "Entered").to_owned(),
                    |place| place_of(place, tourney.player_count),
                )}</span>
            })}
            {tourney.prize_coins.map(|n| view! {
                <span>{p.count("yours-won", "Won {{n}} coin", "Won {{n}} coins", n.max(0) as usize).replace("{{n}}", &n.to_string())}</span>
            })}
        }
        .into_any()
    } else {
        let prize = t.with("prize", "{{n}} prize", &[("n", &apart(tourney.prize_pool_coins))]).into_owned();
        view! {
            <span class="ar-pot">{prize}</span>
            <span>{tourney.player_count}"/"{tourney.max_players}</span>
        }
        .into_any()
    };
    view! {
        <li>
            <a class="ar-card" href=to>
                <span class="ar-bar">
                    <strong class="ar-name" dir="auto">{tourney.name}</strong>
                    {state.map(|s| view! { <span class="ar-badge">{s}</span> })}
                </span>
                <span class="ar-note">{game}" · "{format_name(&tourney.format)}</span>
                <span class="ar-meta">{extra}</span>
            </a>
        </li>
    }
}

fn tournaments(address: &Address, answers: &Answers, signed_in: bool) -> Option<AnyView> {
    let t = use_t("c-tournaments");
    let current = status(address);
    // The tab is a member's.
    if current == "YOURS" && !signed_in {
        return Some(way_in("/compete?tab=tournaments&status=yours"));
    }
    let yours = current == "YOURS";
    let found: Tournaments = answers.found(0)?;
    let base = "/compete?tab=tournaments";
    let mut tabs = vec![
        ("REGISTRATION", t.s("tab-open", "Open"), base.to_owned()),
        ("LIVE", t.s("tab-live", "Live"), [base, "&status=live"].concat()),
        ("COMPLETE", t.s("tab-done", "Finished"), [base, "&status=done"].concat()),
    ];
    if signed_in {
        tabs.push(("YOURS", use_t("tournament-prizes").s("tab-yours", "Yours"), [base, "&status=yours"].concat()));
    }
    let tabs = tabs
        .into_iter()
        .map(|(id, label, to)| Tab { label: label.to_owned(), to, current: id == current })
        .collect::<Vec<_>>();
    let host = if signed_in { Some(host_template(lists(answers)?)) } else { None };
    let none = found.tournaments.is_empty();
    let one = found.tournaments.len() == 1;
    let more = found.next_cursor.filter(|_| yours);
    let cards = found.tournaments.into_iter().map(|x| tournament_card(x, yours)).collect_view();
    let next = move || {
        if signed_in {
            view! {
                {act(Variant::Primary, "host", use_t("c-tournaments").s("host-tournaments-index", "Host"))}
                {yours.then(|| link_button(base.to_owned(), use_t("c-tournaments").s("see-open", "See open brackets")))}
            }
            .into_any()
        } else {
            sign_in(base).into_any()
        }
    };
    let heading = if yours {
        t.s("vacant-yours", "Your bracket starts here")
    } else {
        t.s("vacant-title", "The bracket is open")
    };
    let nothing = if yours {
        use_t("tournament-prizes").s("yours-empty", "You have not entered or hosted a tournament yet.")
    } else {
        t.s("empty", "No tournaments here yet. Host one and set the prize!")
    };
    Some(
        view! {
            <div class="ar-bar ar-intro">
                <p class="ar-note">{t.s("description", "Join open brackets, follow live matches, or host your own competition.")}</p>
                {(signed_in && !none).then(|| act(Variant::Primary, "host", t.s("host-tournaments-index", "Host")))}
            </div>
            <PageTabs label=t.s("title", "Tournaments") tabs=tabs />
            {none.then(|| vacant(heading, nothing, next(), bracket()))}
            <ul class="ar-grid">{cards}</ul>
            {one.then(|| view! { <div class="ar-vacant">{bracket()}</div> })}
            {more.map(|cursor| view! {
                <p class="ar-more" data-cursor=cursor>
                    {act(Variant::Default, "yours-more", use_t("tournament-prizes").s("yours-more", "Show more"))}
                </p>
            })}
            {host}
        }
        .into_any(),
    )
}

fn field(label: &'static str, control: impl IntoView + 'static) -> impl IntoView {
    view! {
        <label class="ar-label"><span>{label}</span>{control}</label>
    }
}

fn dialog_head(title: &'static str, text: &'static str) -> impl IntoView {
    view! {
        <div class="ar-dialog-head">
            <h2 data-dialog-title class="t-heading">{title}</h2>
            <p data-dialog-description class="t-body text-site-text-muted">{text}</p>
        </div>
    }
}

fn number(name: &'static str, min: i64, value: i64) -> impl IntoView {
    view! {
        <input data-slot="input" class="ar-field" type="number" inputmode="numeric" name=name min=min.to_string()
            value=value.to_string() />
    }
}

fn options(list: &[(&str, &'static str)]) -> impl IntoView + use<> {
    list.iter().map(|(value, label)| view! { <option value=(*value).to_owned()>{*label}</option> }).collect_view()
}

fn choose(name: &'static str, list: &[(&str, &'static str)]) -> impl IntoView + use<> {
    view! { <select data-slot="select" class="ar-field" name=name>{options(list)}</select> }
}

/// "Host a tournament" (`CreateTournamentDialog.tsx`), which the browser puts in a dialog.
fn host_template(lists: Lists) -> impl IntoView {
    let t = use_t("c-tournaments");
    let c = use_t("tournament-checkin");
    let m = use_t("match-scheduling");
    let s = use_t("tournament-seeding");
    let ranked: Vec<&str> = lists.ranked.iter().map(|g| g.id.as_str()).collect();
    let games = lists
        .wager
        .iter()
        .map(|g| view! {
            <option value=g.id.clone() data-ranked=ranked.contains(&g.id.as_str()).then_some("")>{g.title.clone()}</option>
        })
        .collect_view();
    let sizes = [4, 8, 16, 32]
        .into_iter()
        .map(|n| {
            let words = t.count("players-count", "{{count}} player", "{{count}} players", n);
            view! { <option value=n.to_string() selected=n == 8>{words.into_owned()}</option> }
        })
        .collect_view();
    let seeding = [
        (
            "join",
            s.s("method-join", "By sign-up order"),
            s.s("help-join", "Players are seeded in the order they joined."),
        ),
        (
            "rating",
            s.s("method-rating", "By rating"),
            s.s("help-rating", "The highest rating for this game is seed 1. Players without a rating count as 1000."),
        ),
        (
            "random",
            s.s("method-random", "Random"),
            s.s("help-random", "Seeds are drawn at random when the tournament starts."),
        ),
        (
            "manual",
            s.s("method-manual", "Set by hand"),
            s.s(
                "help-manual",
                "The host orders the players before the start. Anyone left out follows in sign-up order.",
            ),
        ),
    ]
    .into_iter()
    .map(|(id, label, help)| view! { <option value=id data-help=help>{label}</option> })
    .collect_view();
    view! {
        <template class="ar-tpl-host">
            <form class="ar-dialog" data-form="host" novalidate>
                {dialog_head(
                    t.s("create-title", "Host a tournament"),
                    t.s("create-desc", "Entry fees form the prize pool. Add a seed prize to guarantee a payout."),
                )}
                {field(t.s("name", "Name"), view! {
                    <input data-slot="input" class="ar-field" name="name" maxlength="120"
                        placeholder=t.s("name-ph", "Friday Night Showdown") />
                })}
                <div class="ar-two">
                    {field(t.s("game", "Game"), view! { <select data-slot="select" class="ar-field" name="gameId">{games}</select> })}
                    {field(t.s("format", "Format"), choose("format", &[
                        ("SINGLE_ELIM", t.s("single-elim", "Single elimination")),
                        ("DOUBLE_ELIM", use_t("double-elimination").s("double-elim", "Double elimination")),
                        ("ROUND_ROBIN", t.s("round-robin", "Round robin")),
                        ("SWISS", use_t("f-competitive").s("swiss-format", "Swiss (everyone plays every round)")),
                    ]))}
                </div>
                <p class="ar-note" data-show="DOUBLE_ELIM" hidden>
                    {use_t("double-elimination").s("double-elim-help", "A player is out after a second loss. Needs at least 4 players. Pick'em is for single elimination only.")}
                </p>
                <div class="ar-two">
                    {field(t.s("entry-fee", "Entry fee"), number("entryFeeCoins", 0, 0))}
                    {field(t.s("seed-prize", "Seed prize"), number("seedPoolCoins", 0, 0))}
                </div>
                {field(t.s("max-players", "Bracket size"), view! {
                    <select data-slot="select" class="ar-field" name="maxPlayers">{sizes}</select>
                })}
                <div class="ar-two">
                    {field(c.s("starts-at", "Start time (optional)"), view! {
                        <input data-slot="input" class="ar-field" type="datetime-local" name="startsAt" />
                    })}
                    {field(c.s("window-label", "Check-in window"), view! {
                        <select data-slot="select" class="ar-field" name="checkInMinutes" disabled>
                            <option value="">{c.s("window-off", "Off")}</option>
                            {[10, 15, 30, 60].into_iter().map(|n: usize| view! {
                                <option value=n.to_string()>{c.count("window-minutes", "{{count}} minute before the start", "{{count}} minutes before the start", n).into_owned()}</option>
                            }).collect_view()}
                        </select>
                    })}
                </div>
                {field(m.s("deadline-label", "Each match must be played within"), choose("matchDeadlineHours", &[
                    ("", m.s("deadline-none", "No deadline")),
                    ("24", m.s("deadline-24", "24 hours")),
                    ("48", m.s("deadline-48", "48 hours")),
                    ("72", m.s("deadline-72", "72 hours")),
                    ("168", m.s("deadline-168", "7 days")),
                ]))}
                {field(s.s("field-label", "Seeding"), view! {
                    <select data-slot="select" class="ar-field" name="seeding">{seeding}</select>
                })}
                <p class="ar-note" data-seed-help>{s.s("help-join", "Players are seeded in the order they joined.")}</p>
                <p class="ar-note" data-no-rating hidden>{s.s("rating-unavailable", "Rating seeding is only available for ranked games.")}</p>
                <div class="ar-acts ar-acts--end">{submit(t.s("create", "Create"), true)}</div>
            </form>
        </template>
    }
}

#[derive(Deserialize)]
struct Wagers {
    wagers: Vec<Wager>,
}

#[derive(Deserialize)]
struct One {
    wager: Wager,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wager {
    id: String,
    game_id: String,
    game_title: Option<String>,
    game_href: Option<String>,
    #[serde(default)]
    authoritative: bool,
    stake_coins: i64,
    #[serde(default)]
    pot_coins: i64,
    status: String,
    challenger: Option<Who>,
    opponent: Option<Who>,
    winner_id: Option<String>,
    #[serde(default)]
    viewer_reported: bool,
}

fn side(who: Option<&Who>, won: bool, big: bool) -> AnyView {
    let t = use_t("c-wager");
    let size = if big { 72 } else { 32 };
    match who {
        Some(who) => view! {
            <span class="ar-player" data-won=won.then_some("")>
                {face(who, size)}
                <bdi>{who.called()}</bdi>
                {won.then(|| view! { <span aria-hidden="true">"★"</span> })}
            </span>
        }
        .into_any(),
        None => view! { <span class="ar-player ar-player--open">{t.s("open-seat", "Open seat")}</span> }.into_any(),
    }
}

/// One match as a duel: who, the pot, and what the viewer may do about it.
fn duel(wager: Wager, viewer: Option<&str>, big: bool) -> impl IntoView + use<> {
    let t = use_t("c-wager");
    let is = |who: &Option<Who>| viewer.is_some() && who.as_ref().is_some_and(|w| Some(w.id.as_str()) == viewer);
    let challenger = is(&wager.challenger);
    let participant = challenger || is(&wager.opponent);
    let state = match wager.status.as_str() {
        "OPEN" => t.s("status-open", "Open").to_owned(),
        "ACCEPTED" | "LIVE" => t.s("status-live", "In progress").to_owned(),
        "DISPUTED" => t.s("status-disputed", "Disputed").to_owned(),
        "SETTLED" => t.s("status-settled", "Settled").to_owned(),
        other => other.to_owned(),
    };
    let won = |who: &Option<Who>| {
        wager.status == "SETTLED" && who.as_ref().is_some_and(|w| Some(&w.id) == wager.winner_id.as_ref())
    };
    let pot = if wager.pot_coins > 0 { wager.pot_coins } else { wager.stake_coins * 2 };
    let pot_words = t.with("pot", "{{pot}} coin pot", &[("pot", &pot)]).into_owned();
    let each = t.with("stake-each", "{{stake}} each", &[("stake", &wager.stake_coins)]).into_owned();
    let title = wager.game_title.clone().unwrap_or(wager.game_id.clone());
    let live = matches!(wager.status.as_str(), "ACCEPTED" | "LIVE") && participant;
    let accept = wager.status == "OPEN" && !challenger && viewer.is_some();
    let cancel = wager.status == "OPEN" && challenger;
    let winners = [&wager.challenger, &wager.opponent]
        .into_iter()
        .filter_map(|who| who.as_ref())
        .map(|who| {
            view! {
                <button type="button" data-slot="button" data-variant="default" data-size="sm"
                    class=Variant::Default.class(Size::Sm) data-act="wager-report" data-winner=who.id.clone()>
                    <span data-slot="button-label" class="contents"><bdi>{who.called()}</bdi></span>
                </button>
            }
        })
        .collect_view();
    let verified = t.s("authoritative", "Server-verified result");
    let to = ["/wager/", &segment(&wager.id)].concat();
    view! {
        <article class="ar-duel" data-id=wager.id.clone() data-stake=wager.stake_coins.to_string()>
            <p class="ar-bar">
                {if big {
                    view! { <strong class="ar-name">{title}</strong> }.into_any()
                } else {
                    view! { <a class="ar-name" href=to>{title}</a> }.into_any()
                }}
                <span class="ar-badge">{state}</span>
            </p>
            {wager.authoritative.then(|| view! { <p class="ar-note">"✓ "{verified}</p> })}
            <div class="ar-versus">
                {side(wager.challenger.as_ref(), won(&wager.challenger), big)}
                <span class="ar-vs">{t.s("vs", "vs")}</span>
                {side(wager.opponent.as_ref(), won(&wager.opponent), big)}
            </div>
            <p class="ar-stakes"><span class="ar-pot">{pot_words}</span>" · "<span>{each}</span></p>
            <div class="ar-acts">
                {accept.then(|| act(Variant::Primary, "wager-accept", [
                    t.s("accept", "Accept"), " · ", &wager.stake_coins.to_string(), " ●",
                ].concat()))}
                {cancel.then(|| act(Variant::Default, "wager-cancel", t.s("cancel-refund", "Cancel & refund")))}
                {live.then(|| {
                    let play = wager.game_href.clone().filter(|h| h.starts_with('/'));
                    view! {
                        {play.map(|href| link_button(href, t.s("play", "Play")))}
                        {if wager.viewer_reported {
                            view! { <span class="ar-note">{t.s("awaiting-opponent", "Waiting on the other player to confirm…")}</span> }.into_any()
                        } else {
                            view! { <span class="ar-note">{t.s("who-won", "Who won?")}</span>{winners} }.into_any()
                        }}
                    }
                })}
            </div>
        </article>
    }
}

fn wagers(address: &Address, answers: &Answers, viewer: Option<&str>) -> Option<AnyView> {
    let t = use_t("c-wager");
    let current = wager_view(address);
    if current == "mine" && viewer.is_none() {
        return Some(way_in("/compete?tab=wagers&view=mine"));
    }
    let found: Wagers = answers.found(0)?;
    let mut tabs = vec![("open", t.s("tab-open", "Open challenges"), "/compete?tab=wagers")];
    if viewer.is_some() {
        tabs.push(("mine", t.s("tab-mine", "My matches"), "/compete?tab=wagers&view=mine"));
    }
    let tabs = tabs
        .into_iter()
        .map(|(id, label, to)| Tab { label: label.to_owned(), to: to.to_owned(), current: id == current })
        .collect::<Vec<_>>();
    let none = found.wagers.is_empty();
    let nothing = if current == "open" {
        t.s("empty-open", "No open challenges right now. Post one and stake some coins!")
    } else {
        t.s("empty-mine", "You haven't played any wager matches yet.")
    };
    let create = if viewer.is_some() { Some(wager_template(lists(answers)?)) } else { None };
    let signed_in = viewer.is_some();
    let heading =
        if current == "open" { t.s("vacant-open", "The pot is empty") } else { t.s("vacant-mine", "No matches yet") };
    let vacancy = none.then(|| {
        let next = if signed_in {
            act(Variant::Primary, "new-wager", t.s("new-challenge", "New challenge")).into_any()
        } else {
            sign_in("/compete?tab=wagers").into_any()
        };
        let table = view! {
            <div class="ar-table" aria-hidden="true">
                <div class="ar-versus">
                    {side(None, false, true)}
                    <span class="ar-vs">{t.s("vs", "vs")}</span>
                    {side(None, false, true)}
                </div>
                <p class="ar-kitty">"? ●"</p>
            </div>
        };
        vacant(heading, nothing, next, table)
    });
    let rows = found.wagers.into_iter().map(|w| view! { <li>{duel(w, viewer, false)}</li> }).collect_view();
    Some(
        view! {
            <div class="ar-bar ar-intro">
                <p class="ar-note">{t.s("compete-description", "Challenge anyone to a coin-staked head-to-head match on any skill game.")}</p>
                {(signed_in && !none).then(|| act(Variant::Primary, "new-wager", t.s("new-challenge", "New challenge")))}
            </div>
            <PageTabs label=t.s("title", "Wager Matches") tabs=tabs />
            {vacancy}
            <ul class="ar-grid">{rows}</ul>
            {create}
        }
        .into_any(),
    )
}

fn wager_template(lists: Lists) -> impl IntoView {
    let t = use_t("c-wager");
    let games = lists
        .wager
        .iter()
        .map(|g| {
            let shown = if g.authoritative { [&g.title, " ✓"].concat() } else { g.title.clone() };
            view! { <option value=g.id.clone()>{shown}</option> }
        })
        .collect_view();
    view! {
        <template class="ar-tpl-wager">
            <form class="ar-dialog" data-form="wager" novalidate>
                {dialog_head(
                    t.s("challenge-title-open", "Post an open challenge"),
                    t.s("challenge-desc", "Stake coins on a head-to-head match. Both stakes are escrowed and paid to the winner."),
                )}
                {field(t.s("game", "Game"), view! { <select data-slot="select" class="ar-field" name="gameId">{games}</select> })}
                <p class="ar-note">{t.s("authoritative-hint", "✓ games report a server-verified winner. Others settle when both players agree (or an admin decides).")}</p>
                {field(t.s("stake", "Stake (coins)"), view! {
                    <input data-slot="input" class="ar-field" type="number" inputmode="numeric" name="stakeCoins"
                        min=lists.min_stake.to_string() max=lists.max_stake.to_string() value="25" />
                })}
                <div class="ar-acts ar-acts--end">{submit(t.s("create", "Create challenge"), false)}</div>
            </form>
        </template>
    }
}

// --- /compete?tab=leaderboard ---

#[derive(Deserialize)]
struct Board {
    entries: Vec<Entry>,
    nearby: Option<Vec<Entry>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: i64,
    xp: i64,
    level: i64,
    coins: i64,
    #[serde(default)]
    is_viewer: bool,
    user: Who,
}

fn player(e: &Entry) -> impl IntoView + use<> {
    let t = use_t("feed");
    let level = t.with("leaderboard-level", "Lv {{n}}", &[("n", &e.level)]).into_owned();
    view! {
        <li class="ar-rank" data-me=e.is_viewer.then_some("")>
            <span class="ar-place">{e.rank}</span>
            {face(&e.user, 40)}
            <span class="ar-who">
                <strong dir="auto">{e.user.called()}</strong>
                <span class="ar-note">{level}" · "{e.xp}" "{t.s("leaderboard-xp", "XP")}</span>
            </span>
            <span class="ar-score">{e.coins}" ●"</span>
        </li>
    }
}

fn players(address: &Address, answers: &Answers, signed_in: bool) -> Option<AnyView> {
    let t = use_t("feed");
    let current = scope(address);
    if current == "friends" && !signed_in {
        return Some(way_in("/compete?tab=leaderboard&scope=friends"));
    }
    let board: Board = answers.found(0)?;
    let mut tabs = vec![("global", t.s("leaderboard-global", "Global"), "/compete?tab=leaderboard")];
    if signed_in {
        tabs.push(("friends", t.s("leaderboard-friends", "Friends"), "/compete?tab=leaderboard&scope=friends"));
    }
    let tabs = tabs
        .into_iter()
        .map(|(id, label, to)| Tab { label: label.to_owned(), to: to.to_owned(), current: id == current })
        .collect::<Vec<_>>();
    let none = board.entries.is_empty();
    let near = board.nearby.filter(|n| current == "global" && !n.is_empty());
    Some(
        view! {
            <PageTabs label=t.s("leaderboard-scope-aria", "Leaderboard scope") tabs=tabs />
            <p class="ar-note">{t.s("leaderboard-subtitle", "Ranked by lifetime XP. Earn XP by posting, playing, studying, and more.")}</p>
            {(none && current == "friends").then(|| view! {
                <div class="ar-vacant-say">
                    <p class="ar-big">{t.s("leaderboard-friends-open", "Your friends go here")}</p>
                    <p>{t.s("leaderboard-empty-friends", "Follow some people to see how you stack up.")}</p>
                    <div class="ar-acts">{onward("/explore?q=&tab=top", t.s("leaderboard-find-people", "Find people"))}</div>
                </div>
            })}
            {(none && current != "friends").then(|| view! {
                <div class="ar-vacant-say">
                    <p class="ar-big">{t.s("ladder-open", "First place is open")}</p>
                    <p>{t.s("leaderboard-empty", "No ranked players yet.")}</p>
                    <div class="ar-acts">
                        {if signed_in {
                            onward("/games", t.s("leaderboard-play", "Play a game")).into_any()
                        } else {
                            sign_in("/compete?tab=leaderboard").into_any()
                        }}
                    </div>
                </div>
            })}
            <ol class="ar-ladder ar-ladder--all">
                {board.entries.iter().map(player).collect_view()}
                {open_places(board.entries.len() + 1)}
            </ol>
            {near.map(|near| view! {
                <section aria-labelledby="ar-near">
                    <h3 id="ar-near" class="ar-h">{t.s("leaderboard-near-you", "Around your rank")}</h3>
                    <ol class="ar-ladder">{near.iter().map(player).collect_view()}</ol>
                </section>
            })}
        }
        .into_any(),
    )
}

// --- /wager/:id ---

pub(super) fn wager_asks(address: &Address) -> Vec<String> {
    vec![["/api/wager/", &segment(address.param("id"))].concat()]
}

pub(super) fn wager_page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let viewer = viewer();
    if viewer.user.is_some() {
        if let Some(until) = exclusion::until(answers, 1)? {
            return excluded_match(until);
        }
    }
    let t = use_t("c-wager");
    let found: Said<One> = answers.said(0)?;
    let user = viewer.user.as_ref().map(|u| u.id.clone());
    let (body, status) = match found {
        Said::Found(one) => (duel(one.wager, user.as_deref(), true).into_any(), 200),
        Said::Missing => (empty(t.s("not-found", "This match no longer exists.")).into_any(), 404),
    };
    drawn(view! {
        <div data-slot="site-main-column" class="ar-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <p><a class="ar-back" href="/compete?tab=wagers">"← "{t.s("back", "Back to wagers")}</a></p>
            {head(t.s("detail-title", "Wager Match").to_owned())}
            <div class="ar-live ar-solo" data-signed=user.is_some().then_some("")>{body}</div>
        </div>
    })
    .map(|d| d.with_status(status))
}

pub(super) fn wager_member_asks(_: &Address) -> Vec<String> {
    vec![exclusion::ASK.to_owned()]
}

/// `ExcludedWagerPage`: the frame, the way back to the arena, and the notice. The match is not drawn.
fn excluded_match(until: Moment) -> Option<Drawn> {
    let t = use_t("exclusion-hides");
    let date = until.day(Day::Long);
    let heading = t.with("excluded-title", "You excluded yourself from staking until {{date}}", &[("date", &date)]);
    drawn(view! {
        <div data-slot="site-main-column" class="ar-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <p><a class="ar-back" href="/compete">"← "{t.s("wager-back", "Back to compete")}</a></p>
            {head(t.s("wager-title", "Wager Match").to_owned())}
            <div class="ar-live ar-solo">
                <div class="ar-empty" data-slot="empty-state">
                    <p>{heading.into_owned()}</p>
                    <p>{t.s("excluded-body", "Coin games are hidden from menus and search while it lasts. Nothing else on the site changed.")}</p>
                    {link_button("/settings/privacy".to_owned(), t.s("excluded-settings", "Play limits"))}
                </div>
            </div>
        </div>
    })
}
