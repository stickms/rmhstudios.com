//! A community's other tabs (events, hall of fame, challenge, census, top contributors) and what is being read
//! together, for visitors and members.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::Answers;
use super::community::{Ctx, FIRST, Person, name_of, posts};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::ui::{EmptyState, Post};

/// What `tab` is drawn from. The answers start at `community::FIRST`.
pub(super) fn asks(tab: &str, address: &Address) -> Vec<String> {
    let of = |rest: &str| ["/api/communities/", &segment(address.param("slug")), rest].concat();
    match tab {
        "events" => ["/events", "/events?when=past"].map(of).into(),
        "fame" => vec![of("/starboard")],
        "top" => vec![of("/contributors")],
        _ => Vec::new(),
    }
}

/// Whether the answer's `key` holds nothing.
fn none_of(answers: &Answers, at: usize, key: &str) -> Option<bool> {
    let answer: Value = answers.found(at)?;
    Some(match answer.get(key) {
        Some(Value::Array(list)) => list.is_empty(),
        other => other.is_none_or(Value::is_null),
    })
}

fn empty(title: &str, description: &str) -> AnyView {
    view! { <EmptyState title=title.to_owned() description=description.to_owned() /> }.into_any()
}

/// The read-along under way, above the tabs.
pub(super) fn reading(_ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    none_of(answers, 5, "readAlongs")?.then(|| ().into_any())
}

pub(super) fn events(_ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    if !none_of(answers, FIRST, "events")? || !none_of(answers, FIRST + 1, "events")? {
        return None;
    }
    let t = use_t("community-events");
    Some(empty(
        t.s("empty-title", "No events yet"),
        t.s("empty-member", "When a moderator hosts an event, it will be listed here."),
    ))
}

pub(super) fn fame(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Starred {
        items: Vec<Post>,
        has_more: bool,
    }
    let plus = use_t("f-communities-plus");
    let starred: Starred = answers.found(FIRST)?;
    if starred.has_more {
        return None;
    }
    match starred.items.is_empty() {
        true => Some(empty(
            plus.s("fame-empty", "No hall of fame posts yet"),
            plus.s("fame-empty-desc", "React with ⭐ on a great post to help it get here."),
        )),
        false => posts(&starred.items, ctx.now),
    }
}

pub(super) fn challenge(_ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    let plus = use_t("f-communities-plus");
    none_of(answers, 3, "challenge")?.then(|| {
        empty(
            plus.s("challenge-none", "No challenge right now"),
            plus.s("challenge-none-desc", "When the mods post a prompt, you can enter and vote here."),
        )
    })
}

pub(super) fn census(_ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    let plus = use_t("f-communities-plus");
    none_of(answers, 4, "census")?.then(|| {
        empty(
            plus.s("census-none", "No census yet"),
            plus.s("census-none-desc", "When the mods run a community survey, it appears here."),
        )
    })
}

pub(super) fn top(_ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    #[derive(Deserialize)]
    struct Contributor {
        #[serde(default)]
        user: Option<Person>,
        #[serde(default)]
        stars: usize,
        #[serde(default)]
        wins: usize,
    }
    #[derive(Deserialize)]
    struct Top {
        contributors: Vec<Contributor>,
    }
    let plus = use_t("f-communities-plus");
    let top: Top = answers.found(FIRST)?;
    if top.contributors.is_empty() {
        return Some(empty(
            plus.s("top-empty", "No top contributors yet"),
            plus.s("top-empty-desc", "Hall of fame posts and challenge wins earn a place here. Updated daily."),
        ));
    }
    let rows = top
        .contributors
        .iter()
        .map(|c| {
            let stats = plus.with(
                "top-stats",
                "{{stars}} hall of fame posts · {{wins}} challenge wins",
                &[("stars", &c.stars.to_string()), ("wins", &c.wins.to_string())],
            );
            view! {
                <li>
                    <bdi>{name_of(use_t("feed"), c.user.as_ref())}</bdi>
                    <span class="t-meta">{stats.into_owned()}</span>
                </li>
            }
        })
        .collect_view();
    let hint = plus.s("top-hint", "Ranked by hall of fame posts and challenge wins, not post counts. Updated daily.");
    Some(view! { <p class="t-meta">{hint}</p><ol class="cp-top">{rows}</ol> }.into_any())
}
