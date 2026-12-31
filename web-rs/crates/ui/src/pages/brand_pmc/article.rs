//! `ArticlePage.tsx`. The body is the app's own drawing of the post's markdown (react-markdown), so it is the same html.

use crate::i18n::use_t;
use leptos::prelude::*;
use serde::Deserialize;

use super::frame::frame;
use super::media;
use super::parts::{cta, still};
use crate::address::{Address, segment};
use crate::pages::{Answers, Drawn, Head, Image, drawn};

/// `PmcStatement` (`lib/rmh-pmc/posts.contract.ts`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Statement {
    title: String,
    date: String,
    description: String,
    html: String,
    canonical_path: String,
    share_image: String,
    has_picture: bool,
    json_ld: serde_json::Value,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![format!("/api/rmh-pmc/posts/{}", segment(address.param("slug")))]
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    // No such post in this newsroom goes to React, which has the microsite's own not-found page.
    let post: Statement = answers.found(0)?;
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    let alt = if post.has_picture { post.title.clone() } else { format!("{}, a statement from RMH PMC.", post.title) };
    let head = Head {
        title: format!("{} — RMH PMC", post.title),
        description: post.description.clone(),
        path: format!("/rmh-pmc/newsroom/{}", segment(address.param("slug"))),
        canonical: Some(post.canonical_path),
        kind: "article",
        // A post's own picture names no size; the card drawn for it is 1200 by 630.
        image: Some(Image { url: post.share_image, size: (!post.has_picture).then_some((1200, 630)), alt: Some(alt) }),
        json_ld: vec![post.json_ld],
        ..Head::default()
    };

    let when = post.date.clone();
    let page = view! {
        <header class="wrap article-head">
            <time class="t-small" datetime=when>
                {post.date}
            </time>
            <h1 class="t-section article-title">{post.title}</h1>
            {(!post.description.is_empty()).then(|| view! { <p class="t-lede">{post.description}</p> })}
        </header>
        {still(&media::pg_article(), false, true)}
        <article class="wrap sec article-body">
            <div class="rmhp-article" inner_html=post.html></div>
        </article>
        <div class="wrap article-foot">
            {cta(at, "/rmh-pmc/operations#statements", "line", t.s("article-back-operations", "Back to operations"))}
        </div>
    };
    Some(drawn(frame(at, page))?.with_head(head))
}
