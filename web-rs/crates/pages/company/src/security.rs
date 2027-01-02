//! /security (`components/security/SecurityPage.tsx`). The build draws the document from the React component itself;
//! `browser/security.rs` works its form.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::layout::PageLayout;

#[derive(Deserialize)]
struct Data {
    body: String,
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Data { body } = answers.found(0)?;
    drawn(view! {
        <PageLayout title="Security">
            <article class="legal-content__body flex flex-col gap-8" inner_html=body></article>
        </PageLayout>
    })
}
