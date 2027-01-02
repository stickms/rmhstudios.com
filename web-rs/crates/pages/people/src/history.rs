//! /history: what this reader watched, played and read (`app/routes/_site/history.tsx`). Signed out it is empty.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::layout::PageLayout;
use crate::ui::history::{History, body};

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/history".to_owned()]
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let history = if answers.0.first()?.status == 401 { History::default() } else { answers.found(0)? };
    let html = body(&history);
    let t = use_t("c-history");
    let head = Head {
        title: "History | RMH Studios".to_owned(),
        description: "The things you watched, played and read on RMH Studios, newest first.".to_owned(),
        path: "/history".to_owned(),
        // As React's: `noindex`, no canonical address.
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <PageLayout title=t.s("title", "History")>
                <div class="pt-2 pb-12" inner_html=html></div>
            </PageLayout>
        })?
        .with_head(head),
    )
}
