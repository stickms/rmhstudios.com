//! /safety/pile-on (`PileOnPage.tsx`): the velvet rope at the door of one post. It hangs open, or is hooked closed for a
//! day, and the question is set as large as the window holds. `browser/pile_on.rs` answers it.

use leptos::prelude::*;
use serde::Deserialize;

use super::office::signed_in;
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    status: String,
    expires_at: Option<String>,
}

fn post_of(address: &Address) -> String {
    address.query("post").unwrap_or_default().chars().take(40).collect()
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    let post = post_of(address);
    if post.is_empty() {
        return Vec::new();
    }
    vec![href("/api/safety/pile-on", &[("post", Some(&post))])]
}

/// The notice, or None for a reader or a post that has none. `Err` when the answer failed.
fn state(address: &Address, answers: &Answers) -> Option<Option<State>> {
    if !signed_in() || post_of(address).is_empty() {
        return Some(None);
    }
    Some(match answers.said(0)? {
        Said::Found(state) => state,
        Said::Missing => None,
    })
}

pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(panel(state(address, answers)?, post_of(address)))
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-safety");
    let back = use_t("feed").s("back", "Back");
    let body = panel(state(address, answers)?, post_of(address));
    let head = Head {
        title: "Replies on your post | RMH Studios".to_owned(),
        description: "Limit who can reply to a post of yours that is getting a burst of replies, for one day."
            .to_owned(),
        path: "/safety/pile-on".to_owned(),
        hidden: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <div data-slot="site-main-column" class="po-page w-full min-w-0 pb-dock">
                <span hidden data-shell-margin="off" data-shell-wide=""></span>
                <header data-slot="page-header" class="po-head">
                    <a class="po-back" href=localized("/notifications")>
                        {icon(Icon::ArrowLeft, "size-4 rtl:-scale-x-100")}
                        {back}
                    </a>
                    <h1 class="po-name">{t.s("pileon-title", "Replies on your post")}</h1>
                </header>
                {body}
            </div>
        })?
        .with_head(head),
    )
}

fn rope(closed: bool) -> impl IntoView {
    // Hooked from post to post, or unhooked and hanging from the first.
    let line = if closed { "M40 74C160 190 440 190 560 74" } else { "M40 74C90 130 90 210 74 270" };
    view! {
        <svg class="po-rope" viewBox="0 0 600 300" aria-hidden="true" focusable="false" data-closed=closed.then_some("")>
            <rect class="po-post" x="28" y="60" width="24" height="220" rx="4"/>
            <rect class="po-post" x="548" y="60" width="24" height="220" rx="4"/>
            <circle class="po-knob" cx="40" cy="48" r="20"/>
            <circle class="po-knob" cx="560" cy="48" r="20"/>
            <rect class="po-foot" x="4" y="278" width="72" height="16" rx="8"/>
            <rect class="po-foot" x="524" y="278" width="72" height="16" rx="8"/>
            <path class="po-cord" d=line/>
        </svg>
    }
}

fn button(act: &'static str, variant: Variant, words: &'static str) -> impl IntoView {
    let name = if matches!(variant, Variant::Primary) { "primary" } else { "ghost" };
    view! {
        <button type="button" data-slot="button" data-variant=name class=variant.class(Size::Default) data-act=act>
            {words}
        </button>
    }
}

fn panel(state: Option<State>, post: String) -> AnyView {
    let t = use_t("f-safety");
    let Some(state) = state else {
        return view! {
            <section class="po-panel" data-pile=post>
                {rope(false)}
                <h2>{t.s("pileon-missing", "We could not find that notice.")}</h2>
            </section>
        }
        .into_any();
    };
    let status = state.status.as_str();
    let heading = match status {
        "ACTIVE" => t.s("pileon-active", "Replies are limited for 24 hours"),
        "OFFERED" => t.s("pileon-offer", "Limit who can reply?"),
        _ => t.s("pileon-done", "All set"),
    };
    let said = match status {
        "OFFERED" => view! {
            {t.s(
                "pileon-offer-body",
                "Your post is getting a burst of replies from people who do not follow you. You can limit replies to people you follow for the next 24 hours. It switches back by itself.",
            )}
        }
        .into_any(),
        "ACTIVE" => {
            let line = t.s("pileon-active-body", "Only people you follow can reply until {{time}}.");
            let (before, after) = line.split_once("{{time}}").unwrap_or((line, ""));
            let until = state.expires_at.clone().map(|at| {
                let day = Moment::read(&at).map_or_else(String::new, |m| m.day(Day::Medium));
                view! { <time datetime=at data-local><bdi>{day}</bdi></time> }
            });
            view! { {before} {until} {after} }.into_any()
        }
        "REVERTED" => view! { {t.s("pileon-reverted-body", "Replies are open again.")} }.into_any(),
        _ => view! { {t.s("pileon-dismissed-body", "Nothing was changed.")} }.into_any(),
    };
    view! {
        <section
            class="po-panel"
            data-pile=post
            data-state=state.status.clone()
            data-failed=t.s("pileon-failed", "That did not work. Try again.")
        >
            {rope(status == "ACTIVE")}
            <h2 tabindex="-1">{heading}</h2>
            <p>{said}</p>
            <span class="po-run">
                {(status == "OFFERED")
                    .then(|| {
                        view! {
                            {button("accept", Variant::Primary, t.s("pileon-accept", "Limit replies for 24h"))}
                            {button("dismiss", Variant::Ghost, t.s("pileon-dismiss", "Leave it open"))}
                        }
                    })}
                {(status == "ACTIVE")
                    .then(|| button("undo", Variant::Primary, t.s("pileon-undo", "Open replies again")))}
            </span>
        </section>
    }
    .into_any()
}
