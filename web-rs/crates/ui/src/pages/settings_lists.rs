//! /settings/lists (`components/settings/ListsOnSection.tsx`) and /settings/preview (`ProfilePreview.tsx`). Lists: a
//! strip a list, leaving asked about first (`browser/desk.rs`). Preview: the four audiences as four choices, all drawn
//! and one shown by the sheet, so it needs no script.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::settings::{self, module};
use super::settings_acts::{Act, acts, encoded, more, signed_out};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::viewer::use_user;

/* ── Lists you are on ────────────────────────────────────────────────────── */

#[derive(Deserialize)]
struct Owner {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListOn {
    id: String,
    name: String,
    owner: Owner,
    added_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListsOn {
    lists: Vec<ListOn>,
    next_cursor: Option<String>,
}

pub fn lists_asks(address: &Address) -> Vec<String> {
    vec![href("/api/lists/on", &[("cursor", address.query("cursor"))])]
}

fn list_row(row: ListOn) -> impl IntoView {
    let t = use_t("lists-on");
    let owner = row
        .owner
        .name
        .filter(|n| !n.is_empty())
        .or(row.owner.handle)
        .unwrap_or_else(|| t.s("someone", "a member").to_owned());
    let added = Moment::read(&row.added_at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    let added = t.with("added", "Added {{date}}", &[("date", &added)]).into_owned();
    let leave = Act {
        at: ["POST /api/lists/", &encoded(&row.id), "/leave"].concat(),
        body: Some(json!({})),
        label: t.s("leave", "Leave this list"),
        aria: Some(t.with("leave-named", "Leave {{name}}", &[("name", &row.name)]).into_owned()),
        key: ["leave-", &row.id].concat(),
        ask: Some((
            t.with("confirm-title", "Leave {{name}}?", &[("name", &row.name)]).into_owned(),
            Some(
                t.s(
                    "confirm-description",
                    "You come off the list and stay off it: the owner cannot add you again, and is not told.",
                )
                .to_owned(),
            ),
            t.s("confirm-action", "Leave this list"),
        )),
        done: Some(t.s("left", "You left the list").to_owned()),
        fail: Some(t.s("leave-failed", "Could not leave this list")),
        ..Act::default()
    };
    view! {
        <li class="desk-item">
            <span class="desk-row__text">
                <a class="desk-item__name" href=localized(&["/lists/", &encoded(&row.id)].concat())><span dir="auto">{row.name}</span></a>
                <span class="desk-item__meta">{t.s("by", "By")}" "<bdi>{owner}</bdi></span>
            </span>
            <span class="desk-item__meta">{added}</span>
            <span class="desk-item__do">{leave.view()}</span>
        </li>
    }
}

fn list_body(page: ListsOn) -> AnyView {
    let t = use_t("lists-on");
    if page.lists.is_empty() {
        return view! {
            <div data-pages="">
                <div class="desk-none desk-zero">
                    <p class="desk-zero__n" aria-hidden="true">"0"</p>
                    <p><b>{t.s("empty-title", "You are not on any public lists")}</b></p>
                    <p>{t.s("empty", "Lists that other members make public or share by link, and that include you, appear here.")}</p>
                    <p><a class="desk-item__name" href=localized("/lists")>{t.s("your-lists", "Your lists")}</a></p>
                </div>
            </div>
        }
        .into_any();
    }
    let next = page
        .next_cursor
        .map(|cursor| more(["/api/rs/desk-lists?cursor=", &encoded(&cursor)].concat(), t.s("load-more", "Load more")));
    view! {
        <div data-pages="">
            <ul class="desk-list">{page.lists.into_iter().map(list_row).collect_view()}</ul>
            {next}
        </div>
    }
    .into_any()
}

pub fn lists(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("lists-on");
    let user = use_user();
    let title = t.s("page-title", "Lists you are on");
    let body = if user.is_none() {
        signed_out(t.s("signed-out", "Sign in to see the lists you are on."), "/settings/lists").into_any()
    } else {
        let page: ListsOn = answers.found(0)?;
        let about = t.s("description", "Public and unlisted lists that include you. Leave one and the owner cannot add you again. Private lists are never shown.");
        acts(
            "/api/rs/desk-lists",
            view! {
                <p class="desk-note">{about}</p>
                <div class="desk-module">{list_body(page)}</div>
            },
        )
        .into_any()
    };
    settings::private("/settings/lists", settings::page("lists", title, body))
}

/// The list again, and the next of it.
pub fn lists_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("lists-on");
    let page: ListsOn = answers.found(0)?;
    let about = t.s("description", "Public and unlisted lists that include you. Leave one and the owner cannot add you again. Private lists are never shown.");
    drawn(view! {
        <p class="desk-note">{about}</p>
        <div class="desk-module">{list_body(page)}</div>
    })
}

/* ── Preview your profile ────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Header {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    bio: Option<String>,
    location: Option<String>,
    website: Option<String>,
    pronouns: Option<String>,
    status: Option<Status>,
    presence: Presence,
    follower_count: u64,
    following_count: u64,
    post_count: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Status {
    emoji: Option<String>,
    text: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Presence {
    state: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Post {
    kind: String,
    created_at: String,
    pinned: bool,
    author: Option<String>,
    repost: bool,
    text: Option<String>,
    content_warning: Option<String>,
    locked: bool,
    has_media: bool,
    has_poll: bool,
    counts: Option<Counts>,
    quote: Option<Quote>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Counts {
    likes: Option<u64>,
    replies: Option<u64>,
    reposts: Option<u64>,
    views: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Quote {
    state: String,
    author: Option<String>,
    text: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Row {
    id: String,
    visible: bool,
    control: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Described {
    follower: Vec<Row>,
    mutual: Vec<Row>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Preview {
    header: Header,
    sections: Vec<Row>,
    posts: Vec<Post>,
    has_more: bool,
    described: Described,
}

pub fn preview_asks(_: &Address) -> Vec<String> {
    vec!["/api/profile/preview?audience=signed-out".to_owned(), "/api/profile/preview?audience=stranger".to_owned()]
}

fn row_name(id: &str) -> &'static str {
    let t = use_t("profile-preview");
    match id {
        "posts" => t.s("row-posts", "Posts"),
        "likes" => t.s("row-likes", "Likes"),
        "achievements" => t.s("row-achievements", "Achievements"),
        "guestbook" => t.s("row-guestbook", "Guestbook"),
        "shelves" => t.s("row-shelves", "Shelves"),
        "kudos" => t.s("row-kudos", "Kudos"),
        "follow-lists" => t.s("row-follow-lists", "Follow lists"),
        "presence" => t.s("row-presence", "Online status"),
        "activity" => t.s("row-activity", "What you are playing"),
        _ => t.s("row-leaderboards", "Your place on game boards"),
    }
}

/// Each row says "Visible" or "Hidden" in words, and where the setting behind it is.
fn rows(rows: &[Row], header: &Header) -> impl IntoView + use<> {
    let t = use_t("profile-preview");
    let who = header.handle.clone().unwrap_or_else(|| header.id.clone());
    rows.iter()
        .map(|row| {
            let control = match row.control.as_str() {
                "privacy" => Some(("/settings/privacy".to_owned(), t.s("control-privacy", "Privacy settings"))),
                "reading" => Some(("/library".to_owned(), t.s("control-reading", "Shelf settings"))),
                "profile" => Some((["/u/", &encoded(&who)].concat(), t.s("control-profile", "Edit profile"))),
                _ => None,
            };
            let said = if row.visible { t.s("visible", "Visible") } else { t.s("hidden", "Hidden") };
            view! {
                <li class="desk-item">
                    <b class="desk-item__word">{row_name(&row.id)}</b>
                    <span class="desk-item__do">
                        <span>{said}</span>
                        {control.map(|(to, word)| view! { <a class="desk-item__link" href=localized(&to)>{word}</a> })}
                    </span>
                </li>
            }
        })
        .collect_view()
}

fn head_block(header: &Header) -> impl IntoView + use<> {
    let t = use_t("profile-preview");
    let name = header.name.clone().or_else(|| header.handle.clone()).unwrap_or_default();
    let presence = match header.presence.state.as_str() {
        "online" => t.s("presence-online", "Online"),
        "in_game" => t.s("presence-in-game", "Playing a game"),
        "away" => t.s("presence-away", "Away"),
        _ => t.s("presence-offline", "Offline"),
    };
    let facts = [&header.pronouns, &header.location, &header.website]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .enumerate()
        .map(|(at, part)| view! { <bdi>{(at > 0).then_some(" · ")}{part.clone()}</bdi> })
        .collect_view();
    let count = |key: &str, english: &'static str, n: u64| t.with(key, english, &[("value", &n)]).into_owned();
    let counts = [
        count("count-followers", "{{value}} followers", header.follower_count),
        count("count-following", "{{value}} following", header.following_count),
        count("count-posts", "{{value}} posts", header.post_count),
    ]
    .join(" · ");
    let line = t.with("presence-line", "Status dot: {{state}}", &[("state", &presence)]).into_owned();
    view! {
        <section class="desk-module desk-preview__head" aria-label=t.s("header-label", "Profile header")>
            <div class="desk-item">
                <crate::avatar::UserAvatar src=header.image.clone() size=56 fallback_name=name.clone() />
                <span class="desk-row__text">
                    <span class="desk-preview__name" dir="auto">{name}</span>
                    {header.handle.clone().map(|h| view! { <span class="desk-item__meta"><bdi>{["@", &h].concat()}</bdi></span> })}
                </span>
                {header.status.as_ref().map(|s| {
                    let said = match &s.emoji {
                        Some(emoji) if !emoji.is_empty() => [emoji, " ", &s.text].concat(),
                        _ => s.text.clone(),
                    };
                    view! { <p class="desk-item__text" dir="auto">{said}</p> }
                })}
                {header.bio.clone().filter(|b| !b.is_empty()).map(|bio| view! { <p class="desk-item__text" dir="auto">{bio}</p> })}
                <p class="desk-item__meta desk-item__more">{facts}</p>
                <p class="desk-item__meta desk-item__more">{counts}</p>
                <p class="desk-item__meta desk-item__more">{line}</p>
            </div>
        </section>
    }
}

fn post_row(post: &Post) -> impl IntoView + use<> {
    let t = use_t("profile-preview");
    if post.kind == "hidden" {
        return view! { <li class="desk-item"><p class="desk-item__meta">{t.s("post-hidden", "A post you can't see")}</p></li> }
            .into_any();
    }
    let pinned = post.pinned.then(|| [t.s("post-pinned", "Pinned"), " · "].concat());
    let reposted = post.author.clone().filter(|_| post.repost).map(|author| {
        view! { {t.s("post-reposted-from", "You reposted")}" "<bdi>{author}</bdi>" · " }
    });
    let date: String = post.created_at.chars().take(10).collect();
    let words = if let Some(reason) = post.content_warning.clone().filter(|r| !r.is_empty()) {
        let said = t.with("post-covered", "Content warning: {{reason}}", &[("reason", &reason)]).into_owned();
        view! { <p class="desk-item__text" dir="auto">{said}</p> }.into_any()
    } else if post.locked {
        view! { <p class="desk-item__text">{t.s("post-locked", "A paid post, locked")}</p> }.into_any()
    } else {
        view! { <p class="desk-item__text" dir="auto">{post.text.clone().unwrap_or_default()}</p> }.into_any()
    };
    let quote = post.quote.as_ref().map(|quote| {
        if quote.state == "visible" {
            view! {
                <blockquote class="desk-item__reply">
                    {quote.author.clone().map(|a| view! { <span class="desk-item__meta"><bdi>{a}</bdi></span> })}
                    <span dir="auto">{quote.text.clone()}</span>
                </blockquote>
            }
            .into_any()
        } else {
            let said = if quote.state == "deleted" {
                t.s("quote-deleted", "A quoted post that was deleted")
            } else {
                t.s("quote-hidden", "A post you can't see")
            };
            view! { <p class="desk-item__meta desk-item__more">{said}</p> }.into_any()
        }
    });
    let media = [
        post.has_media.then(|| t.s("post-media", "Includes media")),
        post.has_poll.then(|| t.s("post-poll", "Includes a poll")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let counts = match post.counts.as_ref().and_then(|c| c.likes.map(|likes| (c, likes))) {
        Some((c, likes)) => t
            .with(
                "post-counts",
                "{{likes}} likes · {{replies}} replies · {{reposts}} reposts · {{views}} views",
                &[
                    ("likes", &likes),
                    ("replies", &c.replies.unwrap_or(0)),
                    ("reposts", &c.reposts.unwrap_or(0)),
                    ("views", &c.views.unwrap_or(0)),
                ],
            )
            .into_owned(),
        None => t.s("post-counts-hidden", "Counts hidden").to_owned(),
    };
    view! {
        <li class="desk-item">
            <p class="desk-item__meta desk-item__more">
                {pinned}{reposted}<time datetime=post.created_at.clone()>{date}</time>
            </p>
            {words}
            {quote}
            {(!media.is_empty()).then(|| view! { <p class="desk-item__meta desk-item__more">{media}</p> })}
            <p class="desk-item__meta desk-item__more">{counts}</p>
        </li>
    }
    .into_any()
}

/// What an audience the site can answer for is shown.
fn computed(data: &Preview) -> impl IntoView + use<> {
    let t = use_t("profile-preview");
    let posts = if data.posts.is_empty() {
        view! { <p class="desk-empty">{t.s("no-posts", "No posts this audience can see.")}</p> }.into_any()
    } else {
        view! { <ul class="desk-list">{data.posts.iter().map(post_row).collect_view()}</ul> }.into_any()
    };
    let older = data
        .has_more
        .then(|| view! { <p class="desk-note desk-item">{t.s("more-posts", "Older posts are on your profile.")}</p> });
    view! {
        <p class="desk-note">
            {t.s("read-only", "Read only. This is what the site shows this audience today; nothing here can be changed.")}
        </p>
        {head_block(&data.header)}
        {module("sections", t.s("sections-title", "Sections"), view! { <ul class="desk-list">{rows(&data.sections, &data.header)}</ul> })}
        {module("posts", t.s("posts-title", "Posts"), view! { {posts}{older} })}
    }
}

pub fn preview(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("profile-preview");
    let user = use_user();
    let title = t.s("page-title", "See your profile as others do");
    let body = if user.is_none() {
        signed_out(t.s("signed-out", "Sign in to preview your profile."), "/settings/preview").into_any()
    } else {
        let gone: Preview = answers.found(0)?;
        let stranger: Preview = answers.found(1)?;
        let choices = [
            ("signed-out", t.s("audience-signed-out", "Signed out")),
            ("stranger", t.s("audience-stranger", "A member who doesn't follow you")),
            ("follower", t.s("audience-follower", "Your followers")),
            ("mutual", t.s("audience-mutual", "People you follow back")),
        ]
        .map(|(value, label)| {
            view! {
                <label class="desk-choice">
                    <input type="radio" name="audience" value=value checked={value == "signed-out"} />
                    <span>{label}</span>
                </label>
            }
        });
        let hint = t.s(
            "described-hint",
            "Stated from your settings. A follower is not previewed, because that would need a real account.",
        );
        let described = |id: &'static str, title: &'static str, list: &[Row]| {
            module(
                id,
                title,
                view! {
                    <p class="desk-note desk-item">{hint}</p>
                    <ul class="desk-list">{rows(list, &stranger.header)}</ul>
                },
            )
        };
        view! {
            <div class="desk-preview">
                <div class="desk-choices" role="radiogroup" aria-label=t.s("audience-label", "See your profile as")>{choices}</div>
                <div data-panel="signed-out">{computed(&gone)}</div>
                <div data-panel="stranger">{computed(&stranger)}</div>
                <div data-panel="follower">
                    {described("follower", t.s("described-follower-title", "What your followers see"), &stranger.described.follower)}
                </div>
                <div data-panel="mutual">
                    {described("mutual", t.s("described-mutual-title", "What people you follow back see"), &stranger.described.mutual)}
                </div>
            </div>
        }
        .into_any()
    };
    settings::private("/settings/preview", settings::page("preview", title, body))
}
