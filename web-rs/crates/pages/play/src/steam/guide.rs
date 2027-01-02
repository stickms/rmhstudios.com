//! `/games/$id/guides/$guide`: a player's guide, read (`GuideView.tsx`). React draws it for its author (the editor,
//! publishing, deleting and the history link) and draws `/guides/new`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::super::games_member::{Library, Member};
use super::super::{Answers, Drawn, Head};
use super::shelved;
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::markdown;
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Answer {
    guide: Guide,
    head: FlatHead,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    body: String,
    published: bool,
    removed: bool,
    is_author: bool,
    author: Author,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FlatHead {
    title: String,
    description: String,
    noindex: bool,
    json_ld: Vec<Value>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let guide = address.param("guideId");
    if guide == "new" {
        return Vec::new();
    }
    vec![["/api/games/guide-page/", &segment(address.param("gameId")), "/", &segment(guide)].concat()]
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = address.param("gameId");
    if address.param("guideId") == "new" {
        return None;
    }
    let answer: Answer = answers.found(0)?;
    let guide = answer.guide;
    if guide.is_author {
        return None;
    }
    let member: Option<Member> = match use_user() {
        Some(_) => answers.found::<Library>(1)?.member,
        None => None,
    };
    let t = use_t("games-hub");
    let name = guide.author.name.clone().or_else(|| guide.author.handle.clone()).unwrap_or_default();
    let face = match guide.author.image.clone().filter(|i| !i.is_empty()) {
        Some(src) => view! { <img class="tt-face" src=src alt="" width="32" height="32" /> }.into_any(),
        None => {
            let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            view! { <span class="tt-face" aria-hidden="true">{initial}</span> }.into_any()
        }
    };
    let report = (use_user().is_some() && guide.published).then(|| {
        view! {
            <button type="button" class="tt-text" data-report="game-guide" data-id=guide.id.clone()>
                {icon(Icon::Flag, "")} {use_t("game-reports").s("report", "Report")}
            </button>
        }
    });
    let gone = guide.removed.then(|| {
        view! {
            <p class="tt-note" role="status">
                {use_t("game-reports").s("removed-by-moderator", "Removed by a moderator")}
            </p>
        }
    });
    let body = view! {
        <article class="tt-pane tt-read" data-title=id.to_owned()>
            <a class="tt-up" href=localized(&["/games/", id].concat())>
                {icon(Icon::ArrowLeft, "tt-flip")} {t.s("steam-back", "Back")}
            </a>
            <h1 class="tt-head" style=crate::layout::poster(&guide.title) dir="auto">{guide.title.clone()}</h1>
            <div class="tt-byline">
                {face}
                <bdi class="tt-note">{name.clone()}</bdi>
                {(!guide.removed).then_some(report).flatten()}
            </div>
            {gone}
            <div class="tt-doc" dir="auto" inner_html=markdown::render(&guide.body)></div>
        </article>
    }
    .into_any();
    let said = answer.head;
    let head = Head {
        title: said.title,
        description: said.description,
        path: address.path.to_string(),
        kind: "article",
        hidden: said.noindex,
        no_canonical: said.noindex,
        json_ld: said.json_ld,
        ..Head::default()
    };
    let view = shelved(address, member.as_ref(), id, "tt-page", body);
    Some(Drawn { view, head: Some(head), status: 200 })
}
