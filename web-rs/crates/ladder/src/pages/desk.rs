//! The member's desk: pipeline, offers, insights and the referral board. Their behaviour is `browser/desk.rs`, which
//! works from what is drawn here: every dialog and editor is a `<template>` it clones, and after a change it asks for
//! the page again and takes the regions marked `data-lx-swap` from it.

#[cfg(test)]
#[path = "../browser/desk/body.rs"]
mod body;
mod insights;
mod kit;
mod money;
mod offers;
pub mod own_job;
mod pipeline;
mod referrals;
mod totals;

use site_ui::Page;
use site_ui::pages::Answers;
use site_ui::viewer::Viewer;

use leptos::prelude::*;

pub static PAGES: &[Page] = &[pipeline::PAGE, offers::PAGE, insights::PAGE, referrals::PAGE];

/// Every page here is for members: without one, React has the address and sends the reader to sign in.
fn member() -> Option<()> {
    use_context::<StoredValue<Viewer>>()?.with_value(|viewer| viewer.user.as_ref().map(|_| ()))
}

/// The head of a page kept out of search engines (`noindexHead`, whose description is the site's).
fn head(title: &str, path: &str) -> site_ui::pages::Head {
    site_ui::pages::Head {
        title: [title, " | RMH Studios"].concat(),
        description:
            "A social-first home for original games, creative tools, music, learning, and the people making them."
                .to_owned(),
        path: path.to_owned(),
        hidden: true,
        no_canonical: true,
        ..Default::default()
    }
}

/// The answer the page is drawn from, for a member only.
fn answer<T: serde::de::DeserializeOwned>(answers: &Answers) -> Option<T> {
    member()?;
    answers.found(0)
}
