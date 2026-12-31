//! /admin (`_site/admin/index.tsx`): what waits, in figures to press, the lookup box and how the site is doing. The
//! index beside it is the list of every page.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame};
use super::numbers::{self, Analytics};
use crate::address::Address;
use crate::i18n::use_t;
use crate::link::localized;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Waiting {
    reports: u64,
    appeals: u64,
    emoji_packs: u64,
    market: u64,
}

pub(in super::super) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/analytics".to_owned()])
}

/// The box that takes an id, a handle, an e-mail address or a link to /admin/lookup (`LookupField.tsx`). An e-mail
/// address or a list never goes in the address: the script hands it over.
pub(super) fn lookup_field() -> AnyView {
    let t = use_t("admin-lookup");
    let label = t.s("field-label", "Id, handle, e-mail address or link");
    view! {
        <form class="dk-lookup" role="search" data-lookup="" action=localized("/admin/lookup") method="get">
            <input
                type="search"
                name="items"
                placeholder=label
                aria-label=label
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                required=""
            />
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("field-submit", "Look up")}</button>
        </form>
    }
    .into_any()
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let waiting = answers.found::<Waiting>(0).map(|w| {
        let queues = [
            ("/admin/reports", w.reports),
            ("/admin/appeals", w.appeals),
            ("/admin/emoji-packs", w.emoji_packs),
            ("/admin/market", w.market),
        ];
        let cards = queues
            .into_iter()
            .map(|(path, n)| {
                view! {
                    <li>
                        <a href=localized(path) data-clear=(n == 0).then_some("")>
                            <b>{desk::num(n)}</b>
                            <span>{desk::name_of(path)}</span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        desk::section(
            t.s("desk-waiting", "Waiting for you"),
            view! { <ul class="dk-queues" style=desk::columns(4)>{cards}</ul> },
        )
    });
    let site = match answers.found::<Analytics>(1) {
        Some(data) => numbers::headline(&data),
        None => desk::trouble(),
    };
    let body = view! {
        {lookup_field()}
        {waiting}
        {desk::section(t.s("desk-site", "The site"), site)}
    };
    desk::page(address, answers, Frame::of("/admin").title(t.s("admin-dashboard", "Admin Dashboard")), body)
}
