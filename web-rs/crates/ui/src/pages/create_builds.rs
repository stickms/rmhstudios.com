//! /create/builds (`app/routes/_site/create/builds.tsx`, `BuildsTab.tsx`): the marquee, with the one press that puts a
//! build up, and the wall of posters under it.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    items: Vec<Build>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    slug: String,
    title: String,
    description: Option<String>,
    thumbnail_url: Option<String>,
    technologies: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    like_count: i64,
    view_count: i64,
    category: Option<Category>,
}

#[derive(Deserialize)]
struct Category {
    name: String,
}

const SORTS: [&str; 4] = ["best", "popular", "views", "recent"];

fn sorted(address: &Address) -> &'static str {
    address.query("sort").and_then(|s| SORTS.into_iter().find(|known| *known == s)).unwrap_or("best")
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    let mut ask = ["/api/user-builds?limit=24&sort=", sorted(address)].concat();
    for (name, value) in [("search", address.query("q")), ("cursor", address.query("cursor"))] {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            ask += &["&", name, "=", &segment(value.trim())].concat();
        }
    }
    vec![ask]
}

fn submit(words: &'static str) -> impl IntoView + use<> {
    view! {
        <a
            data-slot="button"
            data-variant="primary"
            class=Variant::Primary.class(Size::Default)
            href=localized("/create/builds/submit")
        >
            {words}
        </a>
    }
}

fn poster(build: Build) -> impl IntoView + use<> {
    let t = use_t("builds");
    let counted = |n: i64, key: &str, one: &'static str, other: &'static str| {
        (n > 0).then(
            || view! { <span dir="auto">{t.count(key, one, other, n.unsigned_abs() as usize).into_owned()}</span> },
        )
    };
    let likes = counted(build.like_count, "likes-count", "{{count}} like", "{{count}} likes");
    let views = counted(build.view_count, "views-count", "{{count}} view", "{{count}} views");
    let tags = build.tags.filter(|t| !t.is_empty()).or(build.technologies).unwrap_or_default();
    let art = match build.thumbnail_url.filter(|url| !url.is_empty()) {
        Some(url) => {
            view! { <img src=url alt="" width="640" height="800" loading="lazy" decoding="async"/> }.into_any()
        }
        // With no picture the title is the poster's art.
        None => {
            view! { <span class="bd-poster__letter" aria-hidden="true">{build.title.chars().next()}</span> }.into_any()
        }
    };
    view! {
        <li class="bd-poster">
            <a href=["/builds/", &segment(&build.slug)].concat()>
                <span class="bd-poster__art" style=["--h:", &super::create::hue_of(&build.slug).to_string()].concat()>
                    {art}
                </span>
                <span class="bd-poster__bill">
                    <span class="bd-poster__title" dir="auto">{build.title}</span>
                    {build
                        .description
                        .filter(|d| !d.is_empty())
                        .map(|d| view! { <span class="bd-poster__said" dir="auto">{d}</span> })}
                    <span class="bd-poster__tags">
                        {tags.into_iter().take(3).map(|tag| view! { <span dir="auto">{tag}</span> }).collect_view()}
                    </span>
                    <span class="bd-poster__meta">
                        {build.category.map(|c| view! { <span dir="auto">{c.name}</span> })}
                        {likes}
                        {views}
                    </span>
                </span>
            </a>
        </li>
    }
}

/// The posters, or the empty frames where they would hang.
fn wall(found: Found, address: &Address) -> AnyView {
    let t = use_t("builds");
    let searching = address.query("q").is_some_and(|q| !q.trim().is_empty());
    if found.items.is_empty() {
        let (key, english) = if searching {
            ("empty-user-search", "No user builds match that search.")
        } else {
            ("empty-user-no-builds", "No user builds yet — be the first to submit one.")
        };
        return view! {
            <div class="bd-none">
                <p>{t.s(key, english)}</p>
                {(!searching).then(|| submit(use_t("v").s("scene-build", "Submit a build")))}
                <ol aria-hidden="true"><li></li><li></li><li></li></ol>
            </div>
        }
        .into_any();
    }
    let lead = !searching && sorted(address) == "best" && address.query("cursor").is_none();
    view! {
        <ol class="bd-wall" data-list data-lead=lead.then_some("") data-next=found.next_cursor>
            {found.items.into_iter().map(poster).collect_view()}
        </ol>
    }
    .into_any()
}

pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(wall(answers.found(0)?, address))
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let body = if early() { None } else { Some(wall(answers.found(0)?, address)) };
    let t = use_t("builds");
    let sorts = [
        ("best", t.s("sort-best", "Best")),
        ("popular", t.s("sort-most-liked", "Most liked")),
        ("views", t.s("sort-most-viewed", "Most viewed")),
        ("recent", t.s("sort-newest", "Newest")),
    ];
    let order = sorted(address);
    drawn(view! {
        <div data-slot="site-main-column" class="cr-page st-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cr-head">
                <h1 class="cr-title" style=crate::layout::poster(use_t("feed").s("create", "Create"))>{use_t("feed").s("create", "Create")}</h1>
            </header>
            {super::create::studio_tabs("/create/builds")}
            <div class="cr-body" data-gallery="/api/rs/builds">
                <section class="bd-marquee" aria-labelledby="bd-title">
                    <h2 id="bd-title">{t.s("marquee-title", "Now showing")}</h2>
                    <p>{t.s("marquee-note", "Games and apps that members have published.")}</p>
                    {submit(use_t("v").s("scene-build", "Submit a build"))}
                    <div class="bd-find">
                        <input
                            type="search"
                            data-slot="input"
                            class="cr-search"
                            maxlength="100"
                            value=address.query("q").unwrap_or_default().to_owned()
                            placeholder=t.s("search-user-builds-placeholder", "Search user builds...")
                            aria-label=t.s("search-builds-label", "Search builds")
                        />
                        <select data-slot="select" class="cr-sort" aria-label=t.s("sort-label", "Sort")>
                            {sorts
                                .map(|(id, label)| view! { <option value=id selected={id == order}>{label}</option> })}
                        </select>
                    </div>
                </section>
                <div class="cr-found" data-busy-words=t.s("loading", "Loading…")>
                    {match body {
                        Some(list) => list,
                        None => view! { <Waiting count=4 class="bd-wall" height="20rem"/> }.into_any(),
                    }}
                </div>
                <p class="cr-more" role="status" hidden></p>
            </div>
        </div>
    })
}
