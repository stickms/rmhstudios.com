//! Patch notes: the latest three on a title's page, and `/games/$id/updates` with all of them, the follower count,
//! Follow, the feed and "Load more" (`GameUpdates.tsx`, `FollowGameButton.tsx`). "Load more" is a link to the next
//! page of notes; `browser/titles.rs` brings them in under these.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::games;
use super::super::games_member::{Library, Member};
use super::super::{Answers, Drawn, Head};
use super::shelved;
use crate::address::{Address, href, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::use_user;

const SITE: &str = "https://rmhstudios.com";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    version: String,
    title: String,
    body: String,
    created_at: String,
}

#[derive(Deserialize)]
pub struct Follow {
    following: bool,
    followers: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
}

fn note(n: &Note) -> AnyView {
    let day = Moment::read(&n.created_at).map(|at| at.day(Day::Medium));
    view! {
        <article class="tt-update">
            <h3 dir="auto">{n.title.clone()}</h3>
            <p class="tt-note">
                <span>{n.version.clone()}</span>
                " · "
                <time datetime=n.created_at.clone()>{day}</time>
            </p>
            <p class="tt-words" dir="auto">{n.body.clone()}</p>
        </article>
    }
    .into_any()
}

/// The title page's section.
pub fn latest(id: &str, notes: &[Note]) -> AnyView {
    let t = use_t("game-updates");
    let body = match notes.is_empty() {
        true => {
            view! { <p class="tt-note">{t.s("no-updates-hint", "Patch notes for this game will appear here.")}</p> }
                .into_any()
        }
        false => notes.iter().map(note).collect_view().into_any(),
    };
    view! {
        <section id="updates" class="tt-block" aria-labelledby="tt-updates-h">
            <h2 id="tt-updates-h">
                {t.s("updates", "Updates")}
                <a class="tt-btn tt-end" href=localized(&["/games/", id, "/updates"].concat())>
                    {t.s("all-updates", "All updates")}
                </a>
            </h2>
            {body}
        </section>
    }
    .into_any()
}

/// Follow or Following. Drawn for a member only.
pub fn follow_button(id: &str, follow: &Follow) -> AnyView {
    let t = use_t("game-updates");
    let (mark, word) = match follow.following {
        true => (Icon::BellRing, t.s("following", "Following")),
        false => (Icon::Bell, t.s("follow", "Follow")),
    };
    view! {
        <button
            type="button"
            class="tt-btn tt-follow"
            data-follow=id.to_owned()
            data-following=t.s("following", "Following")
            data-follow-word=t.s("follow", "Follow")
            aria-pressed=follow.following.to_string()
        >
            {icon(mark, "")}
            <span>{word}</span>
        </button>
    }
    .into_any()
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = address.param("gameId");
    if games::title_of(id).is_none() {
        return Vec::new();
    }
    let base = ["/api/games/", &segment(id)].concat();
    let notes = href(&[&base, "/updates"].concat(), &[("cursor", address.query("cursor"))]);
    vec![notes, [&base, "/follow"].concat()]
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = address.param("gameId");
    let name = games::title_of(id)?;
    let notes: Notes = answers.found(0)?;
    let follow: Follow = answers.found(1)?;
    let member: Option<Member> = match use_user() {
        Some(_) => answers.found::<Library>(2)?.member,
        None => None,
    };
    let t = use_t("game-updates");
    let path = address.path.to_string();
    let latest = notes.notes.first();
    // As the route's head says it, which is in English.
    let description = match latest {
        Some(n) => format!("Every update to {name}, newest first. Latest: {}, {}.", n.version, n.title),
        None => format!("Every update to {name}, newest first, with what changed in each version."),
    };
    let crumb = |at: usize, name: &str, path: &str| json!({ "@type": "ListItem", "position": at, "name": name, "item": ([SITE, path].concat()) });
    let head = Head {
        title: format!("{name} updates and patch notes | RMH Studios"),
        description,
        path: path.clone(),
        image: None,
        feed: Some((format!("{name} updates — RMH Studios"), [&path, "/rss.xml"].concat())),
        json_ld: vec![json!([{
            "@context": "https://schema.org",
            "@type": "BreadcrumbList",
            "itemListElement": [
                crumb(1, "Games", "/games"),
                crumb(2, name, &["/games/", id].concat()),
                crumb(3, "Updates", &path),
            ],
        }])],
        ..Head::default()
    };
    let list = match notes.notes.is_empty() {
        true => view! { <p class="tt-note">{t.s("no-updates", "No updates yet.")}</p> }.into_any(),
        false => {
            view! { <div class="tt-notes" data-notes>{notes.notes.iter().map(note).collect_view()}</div> }.into_any()
        }
    };
    let more = notes.next_cursor.as_deref().map(|cursor| {
        let next = href(&localized(&path), &[("cursor", Some(cursor))]);
        view! {
            <p data-more>
                <a
                    class="tt-btn"
                    href=next
                    data-loading=t.s("loading", "Loading")
                    data-failed=t.s("load-failed", "Could not load more updates.")
                >
                    {t.s("load-more", "Load more")}
                </a>
            </p>
        }
    });
    let followers = t.with("followers", "{{n}} following", &[("n", &follow.followers)]).into_owned();
    let template = t.with("followers", "{{n}} following", &[("n", &"%s")]).into_owned();
    let page_title = t.with("page-title", "{{game}} updates", &[("game", &name)]).into_owned();
    let signed = use_user().is_some();
    let body = view! {
        <section class="tt-pane" data-title=id.to_owned()>
            <a class="tt-up" href=localized(&["/games/", id].concat())>
                {icon(Icon::ArrowLeft, "tt-flip")} {use_t("games-hub").s("steam-back", "Back")}
            </a>
            <h1 class="tt-head" style=crate::layout::poster(&page_title) dir="auto">{page_title.clone()}</h1>
            <div class="tt-row">
                <p class="tt-note" aria-live="polite" data-followers=template>{followers}</p>
                {signed.then(|| follow_button(id, &follow))}
                <a class="tt-text" href=[&path, "/rss.xml"].concat()>
                    {icon(Icon::Rss, "")} {use_t("rss-feeds").s("link", "RSS")}
                </a>
            </div>
            {list}
            {more}
        </section>
    }
    .into_any();
    let view = shelved(address, member.as_ref(), id, "tt-page", body);
    Some(Drawn { view, head: Some(head), status: 200 })
}
