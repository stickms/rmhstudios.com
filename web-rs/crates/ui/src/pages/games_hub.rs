//! A title's Community Hub and one discussion in it (`HubPage.tsx`, `ThreadPage.tsx`), inside the frame the Steam-like
//! pages share. The hub is lit in the title's own hue: its name over its cover, then the discussions, with the workshop,
//! guides, reviews, players, groups and market beside them. `browser/community_pages.rs` does what is pressed.
//!
//! References (docs/design-sources.md SR1; ideas only): steamcommunity.com (a title's hub with guides and discussions
//! beside one another), letterboxd.com (a title's own colour and cover over its talk), are.na (one plain list, large).

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::steam::{Frame, SHELL_ASK, Sub, frame, pending};
use super::{Answers, Drawn, Head, Said, games, games_member as member};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::post_text::{self, Piece};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{RelativeTime, Size, Variant};

// The limits of `lib/games/hub-rules.ts`.
const MAX_TITLE: &str = "120";
const MAX_THREAD_BODY: &str = "4000";
const MAX_POST: &str = "2000";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Person {
    pub user_id: String,
    pub handle: Option<String>,
    pub name: Option<String>,
    pub image: Option<String>,
}

impl Person {
    pub fn said(&self) -> String {
        self.name.clone().or_else(|| self.handle.clone()).unwrap_or_default()
    }

    pub fn profile(&self) -> String {
        ["/games/profile/", &segment(self.handle.as_deref().unwrap_or(&self.user_id))].concat()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Group {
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
    signed_in: bool,
    threads: Vec<Summary>,
    has_more: bool,
    page: u32,
    top_players: Vec<Player>,
    communities: Vec<Group>,
    guides: Vec<Guide>,
    reviews: Vec<Review>,
    cards_on_sale: i64,
    my_emote_titles: Vec<String>,
    workshop: Vec<Build>,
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
#[serde(rename_all = "camelCase")]
struct Player {
    #[serde(flatten)]
    who: Person,
    total_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    published: bool,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    stars: u8,
    body: Option<String>,
    #[serde(default)]
    is_mine: bool,
    #[serde(default)]
    removed: bool,
}

#[derive(Deserialize)]
struct Build {
    slug: String,
    title: String,
    likes: i64,
    author: Person,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    game_id: String,
    game_title: String,
    thread: Thread,
    posts: Vec<Post>,
    signed_in: bool,
    is_admin: bool,
    author_emotes: HashMap<String, Vec<String>>,
    my_emote_titles: Vec<String>,
    mentions: HashMap<String, Mentioned>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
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
struct Mentioned {
    handle: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pref {
    mute_until: Option<String>,
}

// ---- shared with the profile ----

pub(super) fn face(image: Option<&str>, name: &str) -> AnyView {
    match image.filter(|src| !src.is_empty()) {
        Some(src) => {
            view! { <img class="hp-face" src=src.to_owned() alt="" width="40" height="40" loading="lazy" /> }.into_any()
        }
        None => {
            let first: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            view! { <span class="hp-face" aria-hidden="true">{first}</span> }.into_any()
        }
    }
}

pub(super) fn group_row(group: &Group) -> AnyView {
    let t = use_t("games-hub");
    let count = t.with("steam-members-n", "Members: {{n}}", &[("n", &group.member_count)]);
    let mark = match group.icon.clone().filter(|i| !i.is_empty()) {
        Some(mark) => view! { {mark} }.into_any(),
        None => icon(Icon::Users, "").into_any(),
    };
    view! {
        <li>
            <a class="hp-row" href=localized(&["/c/", &segment(&group.slug)].concat())>
                <span class="hp-face" aria-hidden="true">{mark}</span>
                <span class="hp-words">
                    <b dir="auto">{group.name.clone()}</b>
                    <span class="hp-sub">{count}</span>
                </span>
            </a>
        </li>
    }
    .into_any()
}

/// A title, a section's heading and what is in it.
pub(super) fn card(id: &'static str, heading: &str, count: Option<String>, body: AnyView) -> AnyView {
    let heading = heading.to_owned();
    view! {
        <section class="hp-card" aria-labelledby=id>
            <h2 id=id class="hp-head">
                {heading}
                {count.map(|count| view! { <span class="hp-count">{count}</span> })}
            </h2>
            {body}
        </section>
    }
    .into_any()
}

pub(super) fn button(variant: Variant) -> String {
    variant.class(Size::Default).to_owned()
}

/// The address a signed-out reader signs in from, back to `path`.
pub(super) fn sign_in(path: &str) -> String {
    ["/login?callbackURL=", &segment(path)].concat()
}

/// A missing title, discussion or player, inside the frame (`SteamNotFound`).
pub(super) fn gone(path: &str, name: &str, shell: u32) -> Option<Drawn> {
    let t = use_t("games-hub");
    let title = t.s("steam-not-found", "That page is not in the library.");
    let body = view! {
        <div class="hp-gone">
            <p>{t.s("steam-not-found-hint", "It may have moved, or it never existed.")}</p>
            <a data-slot="button" data-variant="primary" class=button(Variant::Primary) href=localized("/games")>
                {t.s("steam-back-to-library", "Back to the library")}
            </a>
        </div>
    };
    let view = frame(Frame { path, title: Some(title), sub: Sub::Community, pending: shell, class: "hp-page" }, body);
    let head = Head {
        title: format!("{name} | RMH Studios"),
        path: path.to_owned(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    Some(Drawn { view, head: Some(head), status: 404 })
}

fn report(entity: &'static str, id: &str, signed: bool, own: bool) -> Option<AnyView> {
    let t = use_t("game-reports");
    (signed && !own).then(|| {
        let id = id.to_owned();
        view! {
            <button type="button" data-slot="button" data-variant="ghost" class=button(Variant::Ghost)
                data-report=entity data-id=id>
                {icon(Icon::Flag, "")}
                {t.s("report", "Report")}
            </button>
        }
        .into_any()
    })
}

fn removed() -> AnyView {
    let t = use_t("game-reports");
    view! { <p class="hp-sub" role="status">{t.s("removed-by-moderator", "Removed by a moderator")}</p> }.into_any()
}

fn emote(game: &str, motif: &str, size: u32) -> String {
    let hue = post_text::hue(game);
    let fill = format!("hsl({hue} 70% 62%)");
    let stroke = format!("hsl({} 80% 82%)", (hue + 40) % 360);
    let painted = format!(r#"fill="{fill}" stroke="{stroke}" stroke-width="1.5""#);
    let shape = match motif {
        "circle" => format!(r#"<circle cx="12" cy="12" r="8" {painted}/>"#),
        "triangle" => format!(r#"<polygon points="12,3 21,20 3,20" {painted}/>"#),
        "diamond" => format!(r#"<polygon points="12,2 21,12 12,22 3,12" {painted}/>"#),
        "hex" => format!(r#"<polygon points="12,2 20,7 20,17 12,22 4,17 4,7" {painted}/>"#),
        "star" => format!(
            r#"<polygon points="12,2 14.6,8.6 21.5,9 16.2,13.5 18,20.5 12,16.8 6,20.5 7.8,13.5 2.5,9 9.4,8.6" fill="{fill}" stroke="{stroke}" stroke-width="1.2"/>"#
        ),
        _ => format!(
            r#"<circle cx="12" cy="12" r="8" fill="none" stroke="{fill}" stroke-width="4"/><circle cx="12" cy="12" r="3" fill="{stroke}"/>"#
        ),
    };
    let label = esc(&format!(":{game}-{motif}:"));
    format!(
        r#"<svg class="hp-emote" viewBox="0 0 24 24" width="{size}" height="{size}" role="img" aria-label="{label}">{shape}</svg>"#
    )
}

/// The emoticons a member has unlocked, or nothing.
fn picker(titles: &[String]) -> Option<AnyView> {
    let t = use_t("games-hub");
    (!titles.is_empty()).then(|| {
        let rows = titles
            .iter()
            .map(|id| {
                let name = games::title_of(id).map_or_else(|| id.clone(), str::to_owned);
                let keys = post_text::MOTIFS
                    .iter()
                    .map(|motif| {
                        let token = format!(":{id}-{motif}:");
                        view! {
                            <button type="button" class="hp-emote-key" title=token.clone() data-emote=token
                                inner_html=emote(id, motif, 22)></button>
                        }
                    })
                    .collect_view();
                view! {
                    <div class="hp-emote-row">
                        <span class="hp-sub">{name}</span>
                        <span>{keys}</span>
                    </div>
                }
            })
            .collect_view();
        view! {
            <details class="hp-emotes">
                <summary data-slot="button" data-variant="default" class=button(Variant::Default)>
                    {icon(Icon::Smile, "")}
                    {t.s("steam-emotes", "Emoticons")}
                </summary>
                <div class="hp-emote-panel">{rows}</div>
            </details>
        }
        .into_any()
    })
}

fn mention_hint(id: &'static str) -> AnyView {
    let t = use_t("thread-mentions");
    view! { <p id=id class="hp-sub">{t.s("composer-hint", "Type @ to mention a member. They are told once.")}</p> }
        .into_any()
}

/// A post's text: its author's emoticons drawn, the handles of members linked, the rest as typed and never markup.
fn text(body: &str, owned: &[String], mentions: &HashMap<String, Mentioned>) -> String {
    let known = |handle: &str| mentions.contains_key(&handle.to_lowercase());
    let inner: String = post_text::pieces(body, owned, &known)
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(words) => esc(words),
            Piece::Emote { game, motif } => emote(game, motif, 18),
            Piece::Mention { handle } => match mentions.get(&handle.to_lowercase()) {
                Some(member) => [
                    r#"<a href=""#,
                    &esc(&localized(&["/games/profile/", &segment(&member.handle)].concat())),
                    r#"" title=""#,
                    &esc(&member.name),
                    r#""><bdi>@"#,
                    &esc(handle),
                    "</bdi></a>",
                ]
                .concat(),
                None => esc(handle),
            },
        })
        .collect();
    [r#"<p class="hp-text" dir="auto">"#, &inner, "</p>"].concat()
}

fn summary(game: &str, thread: &Summary) -> AnyView {
    let t = use_t("games-hub");
    let name = thread.author.said();
    let to = ["/games/hub/", &segment(game), "/t/", &segment(&thread.id)].concat();
    let replies = t.s("steam-hub-replies", "Replies");
    let at = Moment::read(&thread.last_post_at);
    let mark = |which: Icon, label: &str| view! { <span class="hp-mark" role="img" aria-label=label.to_owned()>{icon(which, "")}</span> };
    view! {
        <li>
            <a class="hp-thread" href=localized(&to)>
                {face(thread.author.image.as_deref(), &name)}
                <span class="hp-words">
                    <b class="hp-thread-title">
                        {thread.pinned.then(|| mark(Icon::Pin, t.s("steam-hub-pinned", "Pinned")))}
                        {thread.locked.then(|| mark(Icon::Lock, t.s("steam-hub-locked", "Locked")))}
                        <span dir="auto">{thread.title.clone()}</span>
                    </b>
                    <span class="hp-sub" dir="auto">{thread.snippet.clone()}</span>
                    <span class="hp-sub">
                        <bdi>{name.clone()}</bdi>
                        " · "
                        {at.map(|at| view! { <RelativeTime at=at /> })}
                    </span>
                </span>
                <span class="hp-replies" title=replies>
                    <b>{thread.reply_count}</b>
                    {icon(Icon::MessageSquare, "")}
                    <span class="mq-sr">{replies}</span>
                </span>
            </a>
        </li>
    }
    .into_any()
}

fn new_thread(hub: &Hub) -> AnyView {
    let t = use_t("games-hub");
    let game = hub.game_id.clone();
    view! {
        <div class="hp-pad">
            <button type="button" data-slot="button" data-variant="primary" class=button(Variant::Primary)
                data-open="hp-new">
                {t.s("steam-hub-new", "Start a discussion")}
            </button>
        </div>
        <form id="hp-new" class="hp-form" data-new=game hidden>
            <label>
                <span>{t.s("steam-hub-title", "Title")}</span>
                <input data-slot="input" name="title" maxlength=MAX_TITLE required />
            </label>
            <label>
                <span>{t.s("steam-hub-body", "Text")}</span>
                <textarea data-slot="textarea" name="body" rows="5" maxlength=MAX_THREAD_BODY
                    aria-describedby="thread-body-hint" data-mentions required></textarea>
            </label>
            {mention_hint("thread-body-hint")}
            <div class="hp-actions">
                <button type="submit" data-slot="button" data-variant="primary" class=button(Variant::Primary)>
                    {t.s("steam-hub-post", "Post")}
                </button>
                <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
                    data-close="hp-new">
                    {t.s("steam-market-cancel", "Cancel")}
                </button>
                {picker(&hub.my_emote_titles)}
            </div>
        </form>
    }
    .into_any()
}

fn discussions(hub: &Hub) -> AnyView {
    let t = use_t("games-hub");
    let here = ["/games/hub/", &segment(&hub.game_id)].concat();
    let start = if hub.signed_in {
        new_thread(hub)
    } else {
        view! {
            <p class="hp-pad">
                <a class="hp-link" href=sign_in(&here)>{t.s("steam-sign-in", "Sign in")}</a>
                " "
                {t.s("steam-hub-signin-hint", "to start or join a discussion.")}
            </p>
        }
        .into_any()
    };
    let list = if hub.threads.is_empty() {
        // The first place in the list, open.
        view! { <p class="hp-first">{t.s("steam-hub-empty", "No discussions yet. Be the first.")}</p> }.into_any()
    } else {
        let rows = hub.threads.iter().map(|thread| summary(&hub.game_id, thread)).collect_view();
        view! { <ul class="hp-threads">{rows}</ul> }.into_any()
    };
    let pager = (hub.page > 1 || hub.has_more).then(|| {
        let at = |page: u32| localized(&[here.as_str(), "?page=", &page.to_string()].concat());
        let newer = (hub.page > 1).then(|| {
            // The first page is the address without a number.
            let to = if hub.page == 2 { localized(&here) } else { at(hub.page - 1) };
            view! { <a class="hp-link" href=to>{t.s("steam-hub-newer", "Newer")}</a> }
        });
        let older = hub
            .has_more
            .then(|| view! { <a class="hp-link" href=at(hub.page + 1)>{t.s("steam-hub-older", "Older")}</a> });
        view! {
            <nav class="hp-pager" aria-label=t.s("steam-hub-pages", "Pages")>
                {newer.map_or_else(|| view! { <span></span> }.into_any(), IntoAny::into_any)}
                {older}
            </nav>
        }
    });
    card("stm-hub-disc", t.s("steam-hub-discussions", "Discussions"), None, view! { {start} {list} {pager} }.into_any())
}

fn beside(hub: &Hub) -> AnyView {
    let t = use_t("games-hub");
    let game = segment(&hub.game_id);
    let note = |words: &str| view! { <p class="hp-pad hp-sub">{words.to_owned()}</p> }.into_any();
    let builds = if hub.workshop.is_empty() {
        note(t.s("steam-hub-workshop-empty", "Nothing here yet. Build something for this game."))
    } else {
        let rows = hub
            .workshop
            .iter()
            .map(|build| {
                let likes = t.with("steam-hub-workshop-likes", "Likes: {{n}}", &[("n", &build.likes)]).into_owned();
                view! {
                    <li>
                        <a class="hp-row" href=localized(&["/builds/", &segment(&build.slug)].concat())>
                            <span class="hp-words">
                                <b dir="auto">{build.title.clone()}</b>
                                <span class="hp-sub"><bdi>{build.author.said()}</bdi>" · "{likes}</span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    let submit = hub.signed_in.then(|| {
        view! {
            <p class="hp-pad">
                <a class="hp-link" href=localized(&["/create/builds/submit?forGame=", &game].concat())>
                    {t.s("steam-hub-workshop-submit", "Submit your own")}
                </a>
            </p>
        }
    });
    let workshop = card(
        "stm-hub-workshop",
        t.s("steam-hub-workshop", "Workshop"),
        Some(hub.workshop.len().to_string()),
        view! { {builds} {submit} }.into_any(),
    );
    let guides = if hub.guides.is_empty() {
        note(t.s("steam-hub-no-guides", "No guides yet."))
    } else {
        let rows = hub
            .guides
            .iter()
            .map(|guide| {
                let to = ["/games/", &game, "/guides/", &segment(&guide.id)].concat();
                let after = if guide.removed {
                    Some(removed())
                } else {
                    report("game-guide", &guide.id, hub.signed_in, guide.is_mine || !guide.published)
                };
                view! {
                    <li class="hp-item">
                        <a class="hp-row" href=localized(&to)>
                            <b dir="auto">{guide.title.clone()}</b>
                        </a>
                        {after}
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    let guides = card("stm-hub-guides", t.s("steam-hub-guides", "Player guides"), None, guides);
    let reviews = if hub.reviews.is_empty() {
        note(t.s("steam-hub-no-reviews", "No reviews yet."))
    } else {
        let rows = hub
            .reviews
            .iter()
            .map(|review| {
                let stars: String = (1..=5).map(|n| if n <= review.stars { '★' } else { '☆' }).collect();
                let said = format!("{}/5", review.stars);
                let words = if review.removed {
                    Some(removed())
                } else {
                    review.body.as_ref().filter(|b| !b.is_empty()).map(|body| {
                        let cut: String = body.chars().take(90).collect();
                        view! { <span class="hp-sub" dir="auto">{cut}</span> }.into_any()
                    })
                };
                view! {
                    <li class="hp-item">
                        <span class="hp-words">
                            <span class="hp-stars" aria-hidden="true">{stars}</span>
                            <span class="mq-sr">{said}</span>
                            {words}
                        </span>
                        {report("game-review", &review.id, hub.signed_in, review.is_mine)}
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    let reviews = card("stm-hub-reviews", t.s("steam-latest-reviews", "Latest reviews"), None, reviews);
    let players = (!hub.top_players.is_empty()).then(|| {
        let rows = hub
            .top_players
            .iter()
            .take(5)
            .map(|player| {
                let name = player.who.said();
                let time = member::playtime_words(player.total_seconds);
                let time = t.with("steam-on-record", "{{time}} on record", &[("time", &time)]).into_owned();
                view! {
                    <li>
                        <a class="hp-row" href=localized(&player.who.profile())>
                            {face(player.who.image.as_deref(), if name.is_empty() { "?" } else { &name })}
                            <span class="hp-words">
                                <b dir="auto">{name.clone()}</b>
                                <span class="hp-sub">{time}</span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        card("stm-hub-top", t.s("steam-most-played-by", "Most played by"), None, view! { <ul>{rows}</ul> }.into_any())
    });
    let groups = (!hub.communities.is_empty()).then(|| {
        let rows = hub.communities.iter().map(group_row).collect_view();
        card("stm-hub-groups", t.s("steam-groups", "Groups"), None, view! { <ul>{rows}</ul> }.into_any())
    });
    let on_sale = t.with("steam-hub-cards-on-sale", "Cards for sale: {{n}}", &[("n", &hub.cards_on_sale)]).into_owned();
    let market = card(
        "stm-hub-market",
        t.s("steam-market", "Community Market"),
        None,
        view! { <p class="hp-pad"><a class="hp-link" href=localized("/games/market")>{on_sale}</a></p> }.into_any(),
    );
    view! { {workshop} {guides} {reviews} {players} {groups} {market} }.into_any()
}

/// The `page` of an address, as the route takes it: a whole number over 1.
fn page_of(address: &Address) -> u32 {
    address.query("page").and_then(|p| p.parse().ok()).filter(|p| (2..10_000).contains(p)).unwrap_or(1)
}

pub fn hub_asks(address: &Address) -> Vec<String> {
    let path = ["/api/games/hub-page/", &segment(address.param("gameId"))].concat();
    vec![[path, "?page=".to_owned(), page_of(address).to_string()].concat()]
}

pub fn shell_asks(_: &Address) -> Vec<String> {
    vec![SHELL_ASK.to_owned()]
}

pub fn hub(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("games-hub");
    let here = ["/games/hub/", &segment(address.param("gameId"))].concat();
    let shell = pending(answers, 1);
    let hub: Hub = match answers.said(0)? {
        Said::Found(hub) => hub,
        Said::Missing => return gone(&here, "Community Hub", shell),
    };
    let heading = t.s("steam-hub-heading", "Community Hub");
    let hue = post_text::hue(&hub.game_id);
    let cover = games::capsule_of(&hub.game_id);
    let lit = format!("--h:{hue}");
    let title = hub.title.clone();
    let body = view! {
        <div data-hubpage="hub" style=lit>
            <header class="hp-mast">
                {cover.map(|art| view! { <span class="hp-cover" aria-hidden="true" inner_html=art></span> })}
                <div class="hp-name">
                    <p>{heading}</p>
                    <h1 style=crate::layout::poster(&title)>{title.clone()}</h1>
                </div>
                <a data-slot="button" data-variant="default" class=button(Variant::Default)
                    href=localized(&["/games/", &segment(&hub.game_id)].concat())>
                    {t.s("steam-hub-library", "Library page")}
                </a>
            </header>
            <div class="hp-cols">
                <div>{discussions(&hub)}</div>
                <aside>{beside(&hub)}</aside>
            </div>
        </div>
    };
    let view = frame(Frame { path: &here, title: None, sub: Sub::Community, pending: shell, class: "hp-page" }, body);
    let head = Head {
        title: format!("{} Community Hub | RMH Studios", hub.title),
        description: format!("Discussions, guides, reviews and players of {} on RMH Studios.", hub.title),
        path: here,
        hidden: true,
        no_canonical: true,
        ground: Some((f64::from(hue), 0.12)),
        ..Head::default()
    };
    Some(Drawn { view, head: Some(head), status: 200 })
}

// ---- one discussion ----

pub fn thread_asks(address: &Address) -> Vec<String> {
    let (game, id) = (segment(address.param("gameId")), segment(address.param("threadId")));
    vec![["/api/games/thread-page/", &game, "/", &id].concat()]
}

pub fn thread_member_asks(address: &Address) -> Vec<String> {
    let scope = ["game-thread:", address.param("threadId")].concat();
    vec![SHELL_ASK.to_owned(), ["/api/preferences/conversation?scopeKey=", &segment(&scope)].concat()]
}

fn author(person: &Person, when: &str) -> AnyView {
    let name = person.said();
    view! {
        <a class="hp-author" href=localized(&person.profile())>
            {face(person.image.as_deref(), &name)}
            <span class="hp-words">
                <bdi>{name.clone()}</bdi>
                <span class="hp-sub">{Moment::read(when).map(|at| view! { <RelativeTime at=at /> })}</span>
            </span>
        </a>
    }
    .into_any()
}

fn delete_button(kind: &'static str, id: &str) -> AnyView {
    let t = use_t("games-hub");
    let id = id.to_owned();
    view! {
        <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
            data-delete=kind data-id=id>
            {t.s("steam-hub-delete", "Delete")}
        </button>
    }
    .into_any()
}

fn moderation(action: &'static str, label: &str) -> AnyView {
    let label = label.to_owned();
    view! {
        <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default) data-mod=action>
            {label}
        </button>
    }
    .into_any()
}

/// "Mute this thread", in the state its preference is in. With none to read it waits, as React's does.
fn mute(answers: &Answers) -> AnyView {
    let t = use_t("thread-replies");
    let pref: Option<Pref> = answers.found(2);
    let now = super::wallet::now_ms();
    let muted =
        pref.as_ref().and_then(|p| p.mute_until.as_deref()).and_then(Moment::read).is_some_and(|at| at.ms() > now);
    let (mute, unmute) = (t.s("mute", "Mute this thread"), t.s("unmute", "Unmute this thread"));
    view! {
        <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
            data-mute=if muted { "on" } else { "off" } disabled=pref.is_none()>
            <span data-when="off" hidden=muted>{icon(Icon::Bell, "")}{mute}</span>
            <span data-when="on" hidden=!muted>{icon(Icon::BellOff, "")}{unmute}</span>
        </button>
    }
    .into_any()
}

pub fn thread(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("games-hub");
    let (game, id) = (segment(address.param("gameId")), segment(address.param("threadId")));
    let here = ["/games/hub/", &game, "/t/", &id].concat();
    let shell = pending(answers, 1);
    let page: Page = match answers.said(0)? {
        Said::Found(page) => page,
        Said::Missing => return gone(&here, "Discussion", shell),
    };
    let th = &page.thread;
    let owned = |user: &str| page.author_emotes.get(user).map(Vec::as_slice).unwrap_or_default();
    let back = t.with("steam-hub-back", "Back to {{title}} discussions", &[("title", &page.game_title)]).into_owned();
    let replies = t.with("steam-hub-replies-n", "Replies: {{n}}", &[("n", &page.posts.len())]).into_owned();
    let hub_path = ["/games/hub/", &segment(&page.game_id)].concat();
    let admin = page.is_admin.then(|| {
        let lock = if th.locked {
            moderation("unlock", t.s("steam-hub-unlock", "Unlock"))
        } else {
            moderation("lock", t.s("steam-hub-lock", "Lock"))
        };
        let pin = if th.pinned {
            moderation("unpin", t.s("steam-hub-unpin", "Unpin"))
        } else {
            moderation("pin", t.s("steam-hub-pin", "Pin"))
        };
        view! { {lock} {pin} }
    });
    let opening = view! {
        <article class="hp-post hp-opening">
            {author(&th.author, &th.created_at)}
            <div>
                <div inner_html=text(&th.body, owned(&th.author.user_id), &page.mentions)></div>
                <div class="hp-actions">
                    {page.signed_in.then(|| mute(answers))}
                    {report("game-thread", &th.id, page.signed_in, th.is_mine)}
                    {th.can_delete.then(|| delete_button("thread", &th.id))}
                    {admin}
                </div>
            </div>
        </article>
    };
    let posts = page
        .posts
        .iter()
        .map(|post| {
            view! {
                <article class="hp-post" id=format!("post-{}", post.id)>
                    {author(&post.author, &post.created_at)}
                    <div>
                        <div inner_html=text(&post.body, owned(&post.author.user_id), &page.mentions)></div>
                        <div class="hp-actions">
                            {report("game-thread-post", &post.id, page.signed_in, post.is_mine)}
                            {post.can_delete.then(|| delete_button("post", &post.id))}
                        </div>
                    </div>
                </article>
            }
        })
        .collect_view();
    let answer = if th.locked {
        view! { <p class="hp-first">{icon(Icon::Lock, "")}" "{t.s("steam-hub-locked-note", "This discussion is locked.")}</p> }.into_any()
    } else if page.signed_in {
        view! {
            <form class="hp-form hp-post" data-reply=th.id.clone()>
                <label>
                    <span>{t.s("steam-hub-reply", "Reply")}</span>
                    <textarea data-slot="textarea" name="body" rows="4" maxlength=MAX_POST
                        aria-describedby="thread-reply-hint" data-mentions required></textarea>
                </label>
                {mention_hint("thread-reply-hint")}
                <div class="hp-actions">
                    <button type="submit" data-slot="button" data-variant="primary" class=button(Variant::Primary)
                        data-needs-words disabled>
                        {t.s("steam-hub-post", "Post")}
                    </button>
                    {picker(&page.my_emote_titles)}
                </div>
            </form>
        }
        .into_any()
    } else {
        view! {
            <p class="hp-first">
                <a class="hp-link" href=sign_in(&here)>{t.s("steam-sign-in", "Sign in")}</a>
                " "
                {t.s("steam-hub-signin-reply", "to reply.")}
            </p>
        }
        .into_any()
    };
    let hue = post_text::hue(&page.game_id);
    let body = view! {
        <div data-hubpage="thread" data-game=page.game_id.clone() data-thread=th.id.clone() style=format!("--h:{hue}")>
            <header class="hp-mast hp-topic">
                <p><a class="hp-link" href=localized(&hub_path)>{back}</a></p>
                <h1 dir="auto" style=crate::layout::poster(&th.title)>{th.title.clone()}</h1>
            </header>
            <div class="hp-talk">
                {opening}
                <h2 class="hp-head">{replies}</h2>
                {posts}
                {answer}
            </div>
        </div>
    };
    let view = frame(Frame { path: &here, title: None, sub: Sub::Community, pending: shell, class: "hp-page" }, body);
    let head = Head {
        title: format!("{} | RMH Studios", th.title),
        description: format!("A discussion in the {} Community Hub on RMH Studios.", page.game_title),
        path: here.clone(),
        hidden: true,
        no_canonical: true,
        ground: Some((f64::from(hue), 0.1)),
        ..Head::default()
    };
    Some(Drawn { view, head: Some(head), status: 200 })
}
