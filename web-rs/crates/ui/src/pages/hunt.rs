//! /hunt (`components/delight/HuntPage.tsx`): the clue at size, the answer under it, the fastest beside it. The hunt
//! is asked for by the browser (`browser/hunt.rs`): the first look starts a member's clock, and a page read ahead
//! under a pointer must not.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::layout::Waiting;
use crate::ui::button::DEFAULT;
use crate::viewer::use_user;

pub(super) fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("f-delight");
    let title = t.s("hunt-title", "The hunt");
    let line = t
        .s("hunt-desc", "Clues are hidden on pages across the site. Find one, work out the answer, and enter it here.");
    let body = if use_user().is_none() {
        view! {
            <div class="hn-none">
                <p>{t.s("hunt-signed-out", "Sign in to join the hunt")}</p>
                <a data-slot="button" data-variant="default" class=format!("{DEFAULT} h-11 px-5")
                    href="/login?callbackURL=%2Fhunt">
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    } else {
        view! {
            <div class="hn-stage" data-hunt="" aria-busy="true">
                <Waiting class="hn-clue" height="22rem" />
                <Waiting class="hn-board" height="16rem" />
            </div>
        }
        .into_any()
    };
    let head = Head {
        title: "The hunt | RMH Studios".into(),
        description: "Clues are hidden on pages across the site. Find one, work out the answer and enter it here."
            .into(),
        path: "/hunt".into(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(view! {
        <div data-slot="site-main-column" class="hn-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="hn-head">
                <h1 class="hn-title" style=crate::layout::poster(title)>{title}</h1>
                <p>{line}</p>
            </header>
            {body}
        </div>
    })
    .map(|p| p.with_head(head))
}
