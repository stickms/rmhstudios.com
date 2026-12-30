//! /create/builds/manage (`create_.builds.manage.tsx`): the member's own builds as a shelf of numbered takes, each with
//! what can be done to it named in words.

use leptos::prelude::*;
use serde::Deserialize;

use super::office::{button, door, frame, signed_in};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct Found {
    items: Vec<Build>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    id: String,
    slug: String,
    title: String,
    description: Option<String>,
    thumbnail_url: Option<String>,
    visibility: String,
    like_count: i64,
    view_count: i64,
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/user-builds?userId={me}&limit=50".to_owned()]
}

/// Who can see a build: a mark and the word for it.
pub(super) fn visibility(of: &str) -> (Icon, &'static str) {
    let t = use_t("c-user-builds");
    match of {
        "PUBLIC" => (Icon::Globe, t.s("visibility-public", "Public")),
        "UNLISTED" => (Icon::Link2, t.s("visibility-unlisted", "Unlisted")),
        _ => (Icon::Lock, t.s("visibility-private", "Private")),
    }
}

fn take(at: usize, build: Build) -> impl IntoView + use<> {
    let t = use_t("user-builds");
    let insights = use_t("build-insights").s("link", "Insights");
    let (mark, seen_by) = visibility(&build.visibility);
    let page = ["/builds/", &segment(&build.slug)].concat();
    let asked = t.with("delete-confirm", "Delete \"{{title}}\"? This cannot be undone.", &[("title", &build.title)]);
    let counted = |n: i64, key: &str, one: &'static str, other: &'static str| {
        t.count(key, one, other, n.unsigned_abs() as usize).into_owned()
    };
    view! {
        <li class="mb-take" data-id=build.id.clone()>
            <span class="mb-take__n" aria-hidden="true">{at + 1}</span>
            <span class="mb-take__art" style=["--h:", &super::create::hue_of(&build.slug).to_string()].concat()>
                {match build.thumbnail_url.filter(|url| !url.is_empty()) {
                    Some(url) => view! { <img src=url alt="" width="240" height="160" loading="lazy" decoding="async"/> }.into_any(),
                    None => view! { <span aria-hidden="true">{build.title.chars().next()}</span> }.into_any(),
                }}
            </span>
            <span class="mb-take__what">
                <h2><a href=page.clone() dir="auto">{build.title}</a></h2>
                {build.description.filter(|d| !d.is_empty()).map(|d| view! { <p dir="auto">{d}</p> })}
                <span class="mb-take__meta">
                    <span class="mb-stamp" data-visibility=build.visibility>{icon(mark, "")} {seen_by}</span>
                    <span dir="auto">{counted(build.like_count, "like-count", "{{count}} like", "{{count}} likes")}</span>
                    <span dir="auto">{counted(build.view_count, "view-count", "{{count}} view", "{{count}} views")}</span>
                </span>
            </span>
            <span class="mb-take__do">
                {button(page, Variant::Default, t.s("view", "View"))}
                {button(
                    localized(&["/create/builds/", &segment(&build.slug), "/insights"].concat()),
                    Variant::Default,
                    insights,
                )}
                {button(
                    [localized("/create/builds/submit"), ["?edit=", &segment(&build.id)].concat()].concat(),
                    Variant::Default,
                    t.s("edit", "Edit"),
                )}
                <button
                    type="button"
                    data-slot="button"
                    data-variant="danger"
                    class=Variant::Danger.class(Size::Default)
                    data-delete=asked.into_owned()
                >
                    {t.s("delete", "Delete")}
                </button>
            </span>
        </li>
    }
}

fn shelf(found: Found) -> AnyView {
    let t = use_t("user-builds");
    let empty = found.items.is_empty();
    view! {
        // Also what is left when the last one is deleted.
        <div class="of-none mb-none" hidden={!empty}>
            <h2>{t.s("no-builds-yet", "No builds yet")}</h2>
            <p>{use_t("builds").s("marquee-note", "Games and apps that members have published.")}</p>
            {button(localized("/create/builds/submit"), Variant::Primary, t.s("create-build", "Create Build"))}
        </div>
        <ol class="mb-shelf">
            {found.items.into_iter().enumerate().map(|(at, build)| take(at, build)).collect_view()}
        </ol>
        <p class="of-said" role="status" data-said></p>
    }
    .into_any()
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("user-builds");
    let title = t.s("my-builds", "My Builds");
    let body = if !signed_in() {
        door("/create/builds/manage", t.s("sign-in-required", "Sign In Required"), None, t.s("sign-in", "Sign In"))
    } else if early() {
        view! { <Waiting count=3 class="mb-shelf" height="7rem"/> }.into_any()
    } else {
        shelf(answers.found(0)?)
    };
    let new = signed_in().then(|| {
        button(localized("/create/builds/submit"), Variant::Primary, t.s("new-build", "New Build")).into_any()
    });
    let head = Head {
        title: "Manage builds | RMH Studios".to_owned(),
        description: "Edit, update or delete the builds you have published on RMH Studios.".to_owned(),
        path: "/create/builds/manage".to_owned(),
        noindex: true,
        ..Head::default()
    };
    let back = ("/create/builds", t.s("back-to-builds", "Back to Builds"));
    Some(drawn(frame("mb-page", title, Some(back), new, body))?.with_head(head))
}
