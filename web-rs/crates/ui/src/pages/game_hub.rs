//! A title's Community Hub and one discussion of it (`app/routes/games/hub.*`, `components/steam/HubPage.tsx` and
//! `ThreadPage.tsx`), in the games' frame (`pages/steam.rs`). `browser/game_hub.rs` posts, replies and moderates.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::steam::{TRADES, avatar, community_nav, hidden_head, profile, refusals, shell, waiting};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href, segment};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::ui::RelativeTime;
use crate::viewer::use_user;

/// `lib/games/hub-rules.ts`.
const MAX_TITLE: &str = "120";
const MAX_THREAD_BODY: &str = "4000";
const MAX_POST: &str = "2000";
/// `EMOTE_MOTIFS` (`lib/games/customize.ts`).
const MOTIFS: [&str; 6] = ["circle", "triangle", "diamond", "hex", "star", "ring"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
    #[serde(default)]
    total_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    snippet: String,
    author: Person,
    last_post_at: String,
    reply_count: i64,
    locked: bool,
    pinned: bool,
}

#[derive(Deserialize)]
struct Built {
    slug: String,
    title: String,
    likes: i64,
    author: Person,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    id: String,
    title: String,
    published: bool,
    #[serde(default)]
    removed: bool,
    #[serde(default)]
    is_mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    stars: f64,
    body: Option<String>,
    #[serde(default)]
    removed: bool,
    #[serde(default)]
    is_mine: bool,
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
struct Hub {
    game_id: String,
    title: String,
    hue: f64,
    image: Option<String>,
    signed_in: bool,
    threads: Vec<Summary>,
    has_more: bool,
    page: u32,
    top_players: Vec<Person>,
    communities: Vec<Group>,
    guides: Vec<Written>,
    reviews: Vec<Review>,
    cards_on_sale: i64,
    my_emote_titles: Vec<String>,
    workshop: Vec<Built>,
}

pub fn hub_asks(address: &Address) -> Vec<String> {
    let page = address.query("page").and_then(|p| p.parse::<u32>().ok()).filter(|p| *p > 1 && *p < 10_000);
    let game = segment(address.param("game"));
    vec![format!("/api/games/hub/{game}?page={}", page.unwrap_or(1))]
}

/// `formatPlaytime`.
fn playtime(seconds: f64) -> String {
    if seconds <= 0.0 {
        "0 min".to_owned()
    } else if seconds < 3600.0 {
        format!("{} min", (seconds / 60.0) as u64)
    } else {
        format!("{:.1} h", seconds / 3600.0)
    }
}

fn ago(at: &str) -> Option<impl IntoView + use<>> {
    Moment::read(at).map(|at| view! { <RelativeTime at=at /> })
}

/// "Report" on what somebody else wrote (`components/steam/ReportItem.tsx`).
fn report(shown: bool, kind: &'static str, id: &str, class: &'static str) -> Option<impl IntoView + use<>> {
    let label = use_t("game-reports").s("report", "Report");
    let id = id.to_owned();
    shown.then(|| {
        view! {
            <button type="button" class=class data-g="report" data-kind=kind data-id=id>
                {icon(Icon::Flag, "size-3.5")}
                {label}
            </button>
        }
    })
}

fn removed_note() -> impl IntoView {
    view! { <p class="stm-muted" role="status">{use_t("game-reports").s("removed-by-moderator", "Removed by a moderator")}</p> }
}

/// `hueFromString`.
fn hue(text: &str) -> u32 {
    text.encode_utf16().fold(0, |hue, unit| (hue * 31 + u32::from(unit)) % 360)
}

/// One of a title's six card motifs, small, in the title's hue (`components/steam/Emote.tsx`).
fn emote(game: &str, motif: &str, size: u32) -> AnyView {
    let hue = hue(game);
    let fill = format!("hsl({hue} 70% 62%)");
    let stroke = format!("hsl({} 80% 82%)", (hue + 40) % 360);
    let polygon = |points: &'static str, width: &'static str| {
        view! { <polygon points=points fill=fill.clone() stroke=stroke.clone() stroke-width=width></polygon> }
            .into_any()
    };
    let shape = match motif {
        "circle" => {
            view! { <circle cx="12" cy="12" r="8" fill=fill.clone() stroke=stroke.clone() stroke-width="1.5"></circle> }
                .into_any()
        }
        "triangle" => polygon("12,3 21,20 3,20", "1.5"),
        "diamond" => polygon("12,2 21,12 12,22 3,12", "1.5"),
        "hex" => polygon("12,2 20,7 20,17 12,22 4,17 4,7", "1.5"),
        "star" => polygon("12,2 14.6,8.6 21.5,9 16.2,13.5 18,20.5 12,16.8 6,20.5 7.8,13.5 2.5,9 9.4,8.6", "1.2"),
        _ => view! {
            <circle cx="12" cy="12" r="8" fill="none" stroke=fill.clone() stroke-width="4"></circle>
            <circle cx="12" cy="12" r="3" fill=stroke.clone()></circle>
        }
        .into_any(),
    };
    let side = size.to_string();
    view! {
        <svg class="stm-emote" viewBox="0 0 24 24" width=side.clone() height=side role="img" aria-label=format!(":{game}-{motif}:")>
            {shape}
        </svg>
    }
    .into_any()
}

/// The emoticons a member has unlocked (`components/steam/EmotePicker.tsx`).
fn picker(titles: &[String]) -> Option<impl IntoView + use<>> {
    if titles.is_empty() {
        return None;
    }
    let rows = titles
        .iter()
        .map(|id| {
            let name = super::games::title_of(id).map_or_else(|| id.clone(), str::to_owned);
            let buttons = MOTIFS
                .iter()
                .map(|motif| {
                    let token = format!(":{id}-{motif}:");
                    view! {
                        <button type="button" class="stm-emote-btn" title=token.clone() data-g="emote" data-token=token>
                            {emote(id, motif, 22)}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="stm-emote-row">
                    <span class="stm-person-sub">{name}</span>
                    <span class="stm-emote-buttons">{buttons}</span>
                </div>
            }
        })
        .collect_view();
    Some(view! {
        <details class="stm-collmenu">
            <summary class="stm-btn">{icon(Icon::Smile, "")}{use_t("games-hub").s("steam-emotes", "Emoticons")}</summary>
            <div class="stm-collmenu-panel">{rows}</div>
        </details>
    })
}

/// A discussion's field, which offers members after `@` (`MentionTextarea`), and the line that says so.
fn field(id: &'static str, rows: &'static str, max: &'static str) -> impl IntoView {
    let hint = use_t("thread-mentions").s("composer-hint", "Type @ to mention a member. They are told once.");
    view! {
        <div class="relative">
            <textarea class="stm-textarea" name="body" rows=rows maxlength=max aria-describedby=id required="" dir="auto"
                autocomplete="off" autocapitalize="off"></textarea>
        </div>
        <p id=id class="stm-muted">{hint}</p>
    }
}

/// The words for a refusal (`components/steam/hub-errors.ts`). The extractor files these under `common`.
fn errors() -> impl IntoView {
    let t = use_t("common");
    refusals(&[
        ("BAD_INPUT", t.s("steam-hub-err-input", "Check the title and text, then try again.")),
        ("RATE_LIMITED", t.s("steam-hub-err-rate", "You are posting too fast. Try again later.")),
        ("LOCKED", t.s("steam-hub-err-locked", "This discussion is locked.")),
        ("BANNED", t.s("steam-hub-err-banned", "Your account cannot post right now.")),
        ("FORBIDDEN", t.s("steam-hub-err-forbidden", "You cannot do that.")),
        ("NOT_FOUND", t.s("steam-hub-err-gone", "That discussion no longer exists.")),
        ("", t.s("steam-hub-err", "Something went wrong. Try again.")),
    ])
}

fn card(id: &'static str, title: &'static str, count: Option<usize>, body: AnyView) -> impl IntoView {
    view! {
        <section class="stm-web-card" aria-labelledby=id>
            <h2 id=id class="stm-web-head">{title}{count.map(|n| view! { <span class="stm-count">{n}</span> })}</h2>
            {body}
        </section>
    }
}

fn empty(text: &'static str) -> AnyView {
    view! { <p class="stm-web-pad stm-muted">{text}</p> }.into_any()
}

pub fn hub(_: &Address, answers: &Answers) -> Option<Drawn> {
    let hub: Hub = answers.found(0)?;
    if use_user().is_some() != hub.signed_in {
        return None;
    }
    let t = use_t("games-hub");
    let game = hub.game_id.as_str();
    let path = format!("/games/hub/{game}");
    let pending = waiting(answers, 1);

    let start = if hub.signed_in {
        view! {
            <div class="stm-web-pad" data-new="">
                <button type="button" class="stm-btn stm-btn-blue" data-g="new">{t.s("steam-hub-new", "Start a discussion")}</button>
            </div>
            <form class="stm-hub-form" data-form="thread" hidden="">
                <label>
                    <span class="stm-subhead">{t.s("steam-hub-title", "Title")}</span>
                    <input class="stm-input" name="title" maxlength=MAX_TITLE required="" />
                </label>
                <label>
                    <span class="stm-subhead">{t.s("steam-hub-body", "Text")}</span>
                    {field("thread-body-hint", "5", MAX_THREAD_BODY)}
                </label>
                <div class="stm-write-actions">
                    <button type="submit" class="stm-btn stm-btn-blue">{t.s("steam-hub-post", "Post")}</button>
                    <button type="button" class="stm-btn" data-g="cancel">{t.s("steam-market-cancel", "Cancel")}</button>
                    {picker(&hub.my_emote_titles)}
                </div>
            </form>
        }
        .into_any()
    } else {
        view! {
            <p class="stm-web-pad stm-muted">
                <a class="stm-link" href=href("/login", &[("callbackURL", Some(&path))])>{t.s("steam-sign-in", "Sign in")}</a>
                " "
                {t.s("steam-hub-signin-hint", "to start or join a discussion.")}
            </p>
        }
        .into_any()
    };

    let threads = if hub.threads.is_empty() {
        empty(t.s("steam-hub-empty", "No discussions yet. Be the first."))
    } else {
        let rows = hub
            .threads
            .iter()
            .map(|th| {
                let name = th.author.name.clone().unwrap_or_default();
                let mark = |on: bool, glyph: Icon, label: &'static str| {
                    on.then(|| view! { <span role="img" aria-label=label>{icon(glyph, "size-3.5")}</span> })
                };
                view! {
                    <li>
                        <a href=format!("{path}/t/{}", th.id) class="stm-thread">
                            {avatar(th.author.image.as_deref(), &name)}
                            <span class="stm-thread-body">
                                <span class="stm-thread-title">
                                    {mark(th.pinned, Icon::Pin, t.s("steam-hub-pinned", "Pinned"))}
                                    {mark(th.locked, Icon::Lock, t.s("steam-hub-locked", "Locked"))}
                                    <span dir="auto">{th.title.clone()}</span>
                                </span>
                                <span class="stm-person-sub" dir="auto">{th.snippet.clone()}</span>
                                <span class="stm-person-sub"><bdi>{name.clone()}</bdi>" · "{ago(&th.last_post_at)}</span>
                            </span>
                            <span class="stm-thread-count" title=t.s("steam-hub-replies", "Replies")>
                                {icon(Icon::MessageSquare, "size-3.5")}
                                {th.reply_count}
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="stm-thread-list">{rows}</ul> }.into_any()
    };
    let pager = (hub.page > 1 || hub.has_more).then(|| {
        let at = |page: u32| if page > 1 { format!("{path}?page={page}") } else { path.clone() };
        let newer = if hub.page > 1 {
            view! { <a href=at(hub.page - 1) class="stm-link">{t.s("steam-hub-newer", "Newer")}</a> }.into_any()
        } else {
            view! { <span></span> }.into_any()
        };
        let older = hub
            .has_more
            .then(|| view! { <a href=at(hub.page + 1) class="stm-link">{t.s("steam-hub-older", "Older")}</a> });
        view! { <nav class="stm-pager" aria-label=t.s("steam-hub-pages", "Pages")>{newer}{older}</nav> }
    });

    let workshop = if hub.workshop.is_empty() {
        empty(t.s("steam-hub-workshop-empty", "Nothing here yet. Build something for this game."))
    } else {
        let rows = hub
            .workshop
            .iter()
            .map(|w| {
                let likes = t.s("steam-hub-workshop-likes", "Likes: {{n}}").replace("{{n}}", &w.likes.to_string());
                view! {
                    <li>
                        <a href=format!("/builds/{}", w.slug) class="stm-person">
                            <span class="stm-person-body">
                                <span class="stm-person-name">{w.title.clone()}</span>
                                <span class="stm-person-sub">{w.author.name.clone()}" · "{likes}</span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="stm-people">{rows}</ul> }.into_any()
    };
    let submit = hub.signed_in.then(|| {
        view! {
            <p class="stm-web-pad">
                <a class="stm-link" href=href("/create/builds/submit", &[("forGame", Some(game))])>
                    {t.s("steam-hub-workshop-submit", "Submit your own")}
                </a>
            </p>
        }
    });

    let guides = if hub.guides.is_empty() {
        empty(t.s("steam-hub-no-guides", "No guides yet."))
    } else {
        let rows = hub
            .guides
            .iter()
            .map(|g| {
                let act = if g.removed {
                    removed_note().into_any()
                } else {
                    report(hub.signed_in && !g.is_mine && g.published, "game-guide", &g.id, "stm-helpful").into_any()
                };
                view! {
                    <li>
                        <a href=format!("/games/{game}/guides/{}", g.id) class="stm-person">
                            <span class="stm-person-body"><span class="stm-person-name" dir="auto">{g.title.clone()}</span></span>
                        </a>
                        {act}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="stm-people">{rows}</ul> }.into_any()
    };

    let reviews = if hub.reviews.is_empty() {
        empty(t.s("steam-hub-no-reviews", "No reviews yet."))
    } else {
        let rows = hub
            .reviews
            .iter()
            .map(|r| {
                let stars = (1..=5)
                    .map(|n| {
                        view! { <span class="stm-star" data-on=(f64::from(n) <= r.stars).to_string()>{icon(Icon::Star, "")}</span> }
                    })
                    .collect_view();
                let body = if r.removed {
                    Some(removed_note().into_any())
                } else {
                    r.body.as_ref().filter(|b| !b.is_empty()).map(|b| {
                        let short: String = b.chars().take(90).collect();
                        view! { <span class="stm-person-sub" dir="auto">{short}</span> }.into_any()
                    })
                };
                view! {
                    <li class="stm-person">
                        <span class="stm-person-body">
                            <span class="stm-person-name"><span class="stm-stars" aria-hidden="true">{stars}</span></span>
                            {body}
                            {report(hub.signed_in && !r.is_mine, "game-review", &r.id, "stm-helpful")}
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="stm-people">{rows}</ul> }.into_any()
    };

    let players = (!hub.top_players.is_empty()).then(|| {
        let rows = hub
            .top_players
            .iter()
            .take(5)
            .map(|p| {
                let name = p.name.clone().or_else(|| p.handle.clone()).unwrap_or_default();
                let time = t.s("steam-on-record", "{{time}} on record").replace("{{time}}", &playtime(p.total_seconds));
                view! {
                    <li>
                        <a href=profile(p.handle.as_deref(), &p.user_id) class="stm-person">
                            {avatar(p.image.as_deref(), p.name.as_deref().unwrap_or("?"))}
                            <span class="stm-person-body">
                                <span class="stm-person-name">{name}</span>
                                <span class="stm-person-sub">{time}</span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        card(
            "stm-hub-top",
            t.s("steam-most-played-by", "Most played by"),
            None,
            view! { <ul class="stm-people">{rows}</ul> }.into_any(),
        )
    });
    let groups = (!hub.communities.is_empty()).then(|| {
        let rows = hub
            .communities
            .iter()
            .map(|c| {
                let mark = match c.icon.clone() {
                    Some(text) => text.into_any(),
                    None => icon(Icon::Users, "").into_any(),
                };
                let members = t.s("steam-members-n", "Members: {{n}}").replace("{{n}}", &c.member_count.to_string());
                view! {
                    <li>
                        <a href=format!("/c/{}", c.slug) class="stm-person">
                            <span class="stm-group-icon" aria-hidden="true">{mark}</span>
                            <span class="stm-person-body">
                                <span class="stm-person-name">{c.name.clone()}</span>
                                <span class="stm-person-sub">{members}</span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        card(
            "stm-hub-groups",
            t.s("steam-groups", "Groups"),
            None,
            view! { <ul class="stm-people">{rows}</ul> }.into_any(),
        )
    });

    let art = match hub.image.clone().filter(|i| !i.is_empty()) {
        Some(src) => view! { <img class="stm-art stm-art-lg" src=src alt="" width="72" height="108" /> }.into_any(),
        None => {
            let initial: String = hub.title.chars().take(1).collect();
            let style = format!("background:hsl({} 32% 22%)", hub.hue);
            view! { <span class="stm-art stm-art-tile stm-art-lg" aria-hidden="true" style=style>{initial}</span> }
                .into_any()
        }
    };
    let on_sale =
        t.s("steam-hub-cards-on-sale", "Cards for sale: {{n}}").replace("{{n}}", &hub.cards_on_sale.to_string());
    let body = view! {
        <div class="stm-web" data-hubt="" data-game=game.to_owned()>
            {community_nav(&path, pending)}
            {errors()}
            <header class="stm-group-head">
                {art}
                <div class="stm-group-title">
                    <h1>{hub.title.clone()}</h1>
                    <p class="stm-muted">{t.s("steam-hub-heading", "Community Hub")}</p>
                </div>
                <a href=format!("/games/{game}") class="stm-btn">{t.s("steam-hub-library", "Library page")}</a>
            </header>
            <div class="stm-web-cols">
                <div>
                    <section class="stm-web-card" aria-labelledby="stm-hub-disc">
                        <h2 id="stm-hub-disc" class="stm-web-head">{t.s("steam-hub-discussions", "Discussions")}</h2>
                        {start}
                        {threads}
                        {pager}
                    </section>
                </div>
                <aside>
                    <section class="stm-web-card" aria-labelledby="stm-hub-workshop">
                        <h2 id="stm-hub-workshop" class="stm-web-head">
                            {t.s("steam-hub-workshop", "Workshop")}
                            <span class="stm-count">{hub.workshop.len()}</span>
                        </h2>
                        {workshop}
                        {submit}
                    </section>
                    {card("stm-hub-guides", t.s("steam-hub-guides", "Player guides"), None, guides)}
                    {card("stm-hub-reviews", t.s("steam-latest-reviews", "Latest reviews"), None, reviews)}
                    {players}
                    {groups}
                    <section class="stm-web-card" aria-labelledby="stm-hub-market">
                        <h2 id="stm-hub-market" class="stm-web-head">{t.s("steam-market", "Community Market")}</h2>
                        <p class="stm-web-pad"><a href="/games/market" class="stm-link">{on_sale}</a></p>
                    </section>
                </aside>
            </div>
        </div>
    };
    let head = hidden_head(&format!("{} Community Hub", hub.title), "", &path);
    drawn(shell(&path, "community", pending, body.into_any())).map(|d| d.with_head(head))
}

// ─── One discussion ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Member {
    handle: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Opening {
    id: String,
    title: String,
    body: String,
    created_at: String,
    locked: bool,
    pinned: bool,
    author: Person,
    can_delete: bool,
    is_mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Post {
    id: String,
    body: String,
    created_at: String,
    author: Person,
    can_delete: bool,
    is_mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    game_id: String,
    game_title: String,
    thread: Opening,
    posts: Vec<Post>,
    signed_in: bool,
    is_admin: bool,
    author_emotes: HashMap<String, Vec<String>>,
    my_emote_titles: Vec<String>,
    mentions: HashMap<String, Member>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preference {
    mute_until: Option<String>,
}

pub fn thread_asks(address: &Address) -> Vec<String> {
    let (game, thread) = (segment(address.param("game")), segment(address.param("thread")));
    vec![format!("/api/games/hub/{game}/t/{thread}")]
}

pub fn thread_member_asks(address: &Address) -> Vec<String> {
    let scope = format!("game-thread:{}", address.param("thread"));
    vec![TRADES.to_owned(), href("/api/preferences/conversation", &[("scopeKey", Some(&scope))])]
}

enum Piece<'a> {
    Text(&'a str),
    Emote(&'a str, &'a str),
}

/// `splitEmotes`: a `:title-motif:` is drawn for a title its writer owns, and stays as typed otherwise.
fn emotes<'a>(text: &'a str, owned: &[String]) -> Vec<Piece<'a>> {
    let mut out = Vec::new();
    let (mut last, mut from) = (0, 0);
    while let Some(start) = text[from..].find(':').map(|at| from + at) {
        let inner = &text[start + 1..];
        let length =
            inner.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')).unwrap_or(inner.len());
        let token = inner[length..]
            .starts_with(':')
            .then(|| inner[..length].rsplit_once('-'))
            .flatten()
            .filter(|(game, motif)| !game.is_empty() && !game.starts_with('-') && MOTIFS.contains(motif));
        let Some((game, motif)) = token else {
            from = start + 1;
            continue;
        };
        from = start + length + 2;
        if owned.iter().any(|title| title == game) {
            out.push(Piece::Text(&text[last..start]));
            out.push(Piece::Emote(game, motif));
            last = from;
        }
    }
    out.push(Piece::Text(&text[last..]));
    out
}

/// The `@handle`s of a run of text that belong to a member, as links (`lib/games/thread-text.ts`).
fn mentions(text: &str, known: &HashMap<String, Member>, out: &mut Vec<AnyView>) {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut last = 0;
    for (at, _) in text.match_indices('@') {
        if text[..at].chars().next_back().is_some_and(|c| word(c) || c == '@') {
            continue;
        }
        let rest = &text[at + 1..];
        let length = rest.find(|c| !word(c)).unwrap_or(rest.len()).min(30);
        let handle = &rest[..length];
        let Some(member) = known.get(&handle.to_ascii_lowercase()) else { continue };
        out.push(view! { <span>{text[last..at].to_owned()}</span> }.into_any());
        out.push(
            view! {
                <a href=profile(Some(&member.handle), "") class="stm-link" title=member.name.clone()>
                    <bdi>"@"{handle.to_owned()}</bdi>
                </a>
            }
            .into_any(),
        );
        last = at + 1 + length;
    }
    if last < text.len() {
        out.push(view! { <span>{text[last..].to_owned()}</span> }.into_any());
    }
}

/// A post's text: plain, but for its writer's emoticons and the members it names (`PostText.tsx`).
fn post_text(data: &Thread, author: &str, body: &str) -> impl IntoView + use<> {
    let owned = data.author_emotes.get(author).map_or(&[][..], Vec::as_slice);
    let mut out = Vec::new();
    for piece in emotes(body, owned) {
        match piece {
            Piece::Text(text) => mentions(text, &data.mentions, &mut out),
            Piece::Emote(game, motif) => out.push(emote(game, motif, 18)),
        }
    }
    view! { <p class="stm-post-text" dir="auto">{out}</p> }
}

fn by(person: &Person, when: &str) -> impl IntoView + use<> {
    let name = person.name.clone().unwrap_or_default();
    view! {
        <div class="stm-post-author">
            <a href=profile(person.handle.as_deref(), &person.user_id) class="stm-person">
                {avatar(person.image.as_deref(), &name)}
                <span class="stm-person-body">
                    <bdi class="stm-person-name">{name.clone()}</bdi>
                    <span class="stm-person-sub">{ago(when)}</span>
                </span>
            </a>
        </div>
    }
}

/// "Mute this thread" (`components/steam/ThreadMuteButton.tsx`). Shut when the preference could not be asked.
fn mute(thread: &str, preference: Option<Preference>) -> impl IntoView + use<> {
    let t = use_t("thread-replies");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let asked = preference.is_some();
    let muted = preference.and_then(|p| p.mute_until).and_then(|at| Moment::read(&at)).is_some_and(|at| at.ms() > now);
    let failed = t.s("error", "Could not change notifications for this thread.");
    view! {
        <button type="button" class="stm-btn" data-g="mute" data-id=thread.to_owned() data-muted=muted.to_string() data-failed=failed disabled=!asked>
            <span data-when="off" hidden=muted>{icon(Icon::Bell, "size-3.5")}{t.s("mute", "Mute this thread")}</span>
            <span data-when="on" hidden=!muted>{icon(Icon::BellOff, "size-3.5")}{t.s("unmute", "Unmute this thread")}</span>
        </button>
    }
}

fn delete(kind: &'static str, id: &str, t: T) -> impl IntoView + use<> {
    let done = t.s("steam-hub-deleted", "Deleted.");
    view! {
        <button type="button" class="stm-btn" data-g="delete" data-kind=kind data-id=id.to_owned() data-done=done>
            {t.s("steam-hub-delete", "Delete")}
        </button>
    }
}

pub fn thread(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Thread = answers.found(0)?;
    if use_user().is_some() != data.signed_in {
        return None;
    }
    let t = use_t("games-hub");
    let th = &data.thread;
    let game = data.game_id.as_str();
    let hub = format!("/games/hub/{game}");
    let path = format!("{hub}/t/{}", th.id);
    let pending = waiting(answers, 1);
    let admin = data.is_admin.then(|| {
        let act = |action: &'static str, label: &'static str| {
            view! { <button type="button" class="stm-btn" data-g="moderate" data-action=action>{label}</button> }
        };
        let lock = if th.locked {
            act("unlock", t.s("steam-hub-unlock", "Unlock"))
        } else {
            act("lock", t.s("steam-hub-lock", "Lock"))
        };
        let pin = if th.pinned {
            act("unpin", t.s("steam-hub-unpin", "Unpin"))
        } else {
            act("pin", t.s("steam-hub-pin", "Pin"))
        };
        view! { {lock}{pin} }
    });
    let posts = data
        .posts
        .iter()
        .map(|p| {
            view! {
                <article id=format!("post-{}", p.id) class="stm-web-card stm-post">
                    {by(&p.author, &p.created_at)}
                    <div class="stm-post-main">
                        {post_text(&data, &p.author.user_id, &p.body)}
                        <div class="stm-post-tools">
                            {report(data.signed_in && !p.is_mine, "game-thread-post", &p.id, "stm-btn")}
                            {p.can_delete.then(|| delete("post", &p.id, t))}
                        </div>
                    </div>
                </article>
            }
        })
        .collect_view();
    let reply = if th.locked {
        view! { <p class="stm-muted">{t.s("steam-hub-locked-note", "This discussion is locked.")}</p> }.into_any()
    } else if data.signed_in {
        view! {
            <form class="stm-web-card stm-hub-form" data-form="reply">
                <label>
                    <span class="stm-subhead">{t.s("steam-hub-reply", "Reply")}</span>
                    {field("thread-reply-hint", "4", MAX_POST)}
                </label>
                <div class="stm-write-actions">
                    <button type="submit" class="stm-btn stm-btn-blue" disabled="">{t.s("steam-hub-post", "Post")}</button>
                    {picker(&data.my_emote_titles)}
                </div>
            </form>
        }
        .into_any()
    } else {
        view! {
            <p class="stm-muted">
                <a class="stm-link" href=href("/login", &[("callbackURL", Some(&path))])>{t.s("steam-sign-in", "Sign in")}</a>
                " "
                {t.s("steam-hub-signin-reply", "to reply.")}
            </p>
        }
        .into_any()
    };
    let back = t.s("steam-hub-back", "Back to {{title}} discussions").replace("{{title}}", &data.game_title);
    let replies = t.s("steam-hub-replies-n", "Replies: {{n}}").replace("{{n}}", &data.posts.len().to_string());
    let preference = data.signed_in.then(|| answers.found::<Preference>(2));
    let body = view! {
        <div class="stm-web" data-hubt="" data-game=game.to_owned() data-thread=th.id.clone()>
            {community_nav(&path, pending)}
            {errors()}
            <div class="stm-web-single">
                <p><a href=hub class="stm-link">{back}</a></p>
                <h1 class="stm-web-title">{th.title.clone()}</h1>
                <article class="stm-web-card stm-post">
                    {by(&th.author, &th.created_at)}
                    <div class="stm-post-main">
                        {post_text(&data, &th.author.user_id, &th.body)}
                        <div class="stm-post-tools">
                            {preference.map(|p| mute(&th.id, p))}
                            {report(data.signed_in && !th.is_mine, "game-thread", &th.id, "stm-btn")}
                            {th.can_delete.then(|| delete("thread", &th.id, t))}
                            {admin}
                        </div>
                    </div>
                </article>
                <h2 class="stm-subhead stm-replies-head">{replies}</h2>
                {posts}
                {reply}
            </div>
        </div>
    };
    let head = hidden_head(&th.title, "", &path);
    drawn(shell(&path, "community", pending, body.into_any())).map(|d| d.with_head(head))
}
