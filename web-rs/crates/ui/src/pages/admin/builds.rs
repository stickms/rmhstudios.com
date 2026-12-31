//! /admin/user-builds (`user-builds.tsx`): everything everybody built.

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use super::parts::{handle, hollow, more, to};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

// ── Builds ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Builds {
    #[serde(default)]
    items: Vec<Build>,
    next_cursor: Option<String>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
struct Build {
    id: String,
    slug: String,
    title: String,
    visibility: String,
    #[serde(default)]
    featured: bool,
    #[serde(default)]
    user: Who,
    category: Option<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

pub(in super::super) fn asks(address: &Address) -> Vec<String> {
    let search = address.query("search").filter(|s| !s.is_empty());
    desk::asks([href(
        "/api/user-builds",
        &[("search", search), ("cursor", address.query("cursor")), ("limit", Some("20"))],
    )])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let search = address.query("search").unwrap_or_default().to_owned();
    let field = desk::filters(
        "/admin/user-builds",
        vec![],
        desk::field(
            t.s("search-builds-label", "Search builds"),
            view! {
                <input
                    type="search"
                    name="search"
                    value=search.clone()
                    placeholder=t.s("search-builds-placeholder", "Search by build title or description...")
                />
            },
        ),
    );
    let past = address.query("cursor").is_some();
    let body = match answers.found::<Builds>(1) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => hollow(
            t.s("no-builds-found", "No builds found matching your search."),
            "",
            Some(to("/create/builds/submit".to_owned(), t.s("desk-build", "Submit a build"))),
        ),
        Some(of) => {
            let rows = of.items.into_iter().map(build).collect_view();
            let next = more(
                "/admin/user-builds",
                &[("search", &search)],
                of.next_cursor.filter(|_| of.has_more),
                past,
                (t.s("desk-more", "Show more"), t.s("desk-newest", "Newest first")),
            );
            view! { <ul class="dk-rows">{rows}</ul> {next} }.into_any()
        }
    };
    let frame = Frame::of("/admin/user-builds").title(t.s("manage-user-builds", "Manage User Builds"));
    desk::page(address, answers, frame, view! { {field} {body} })
}

fn build(b: Build) -> impl IntoView + use<> {
    let t = use_t("admin");
    let at = localized(&["/builds/", &segment(&b.slug)].concat());
    let edit = localized(&href("/create/builds/submit", &[("edit", Some(&b.id))]));
    let owner = b.user.username.clone().filter(|_| b.user.handle.is_none());
    let owner = owner.unwrap_or_else(|| handle(&b.user));
    let owner_to = localized(&["/u/", &segment(&owner)].concat());
    let tone = match b.visibility.as_str() {
        "PUBLIC" => Tone::Good,
        "UNLISTED" => Tone::Warn,
        _ => Tone::Plain,
    };
    let category = b.category.map_or_else(|| t.s("uncategorized", "Uncategorized").to_owned(), |c| c.name);
    let curate = Act::new(
        if b.featured {
            t.s("remove-curated-badge", "Remove Curated badge")
        } else {
            t.s("add-curated-badge", "Add Curated badge")
        },
        "PATCH",
        ["/api/user-builds/", &segment(&b.id)].concat(),
    )
    .body(json!({ "featured": !b.featured }))
    .view();
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <a class="ad-title" href=at.clone() dir="auto">{b.title}</a>
                    {desk::badge(b.visibility.to_lowercase(), tone)}
                    {b.featured.then(|| desk::badge(t.s("curated-badge", "Curated"), Tone::Warn))}
                </p>
                <p class="dk-line dk-note">
                    <a href=owner_to><bdi>"@" {owner}</bdi></a>
                    <span>{category}</span>
                </p>
            </div>
            <div class="dk-rows__do">
                {curate}
                <a class="dk-btn" href=at>{t.s("view-build", "View Build")}</a>
                <a class="dk-btn" href=edit>{t.s("edit-build-as-admin", "Edit Build as Admin")}</a>
            </div>
        </li>
    }
}
