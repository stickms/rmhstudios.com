//! /rings and /rings/$slug (`components/profile/plus/rings/`), drawn as what a webring is: a circle. In the directory
//! each ring is one, with a bead for every member. A ring's own page seats its members round one, as wide as the page.

use std::f64::consts::PI;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::avatar::{initials_of, proxied};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early, poster};
use crate::link::localized;
use crate::ui::{EmptyState, Size, Variant};
use crate::viewer::use_user;

/// Faces that sit on the circle of a ring's own page; the rest are in the list under it.
const SEATS: usize = 24;
/// Beads on a ring of the directory.
const BEADS: usize = 36;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Summary {
    slug: String,
    name: String,
    description: Option<String>,
    member_count: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Directory {
    popular: Vec<Summary>,
    mine: Vec<Summary>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Ring {
    #[serde(flatten)]
    summary: Summary,
    id: String,
    is_owner: bool,
    is_member: bool,
    members: Vec<Member>,
}

pub fn directory_asks(_: &Address) -> Vec<String> {
    vec!["/api/webrings".to_owned()]
}

pub fn ring_asks(address: &Address) -> Vec<String> {
    vec![["/api/webrings/", &segment(address.param("slug"))].concat()]
}

/// A hue that stays with a name.
fn hue(text: &str) -> u32 {
    text.bytes().fold(7u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into())) % 360
}

/// Where the `i`th of `n` stands on a circle, from the top, in percent of its width.
fn at(i: usize, n: usize) -> (f64, f64) {
    let angle = 2.0 * PI * i as f64 / n.max(1) as f64 - PI / 2.0;
    (50.0 + 50.0 * angle.cos(), 50.0 + 50.0 * angle.sin())
}

fn place(i: usize, n: usize) -> String {
    let (x, y) = at(i, n);
    format!("--x:{x:.2}%;--y:{y:.2}%")
}

fn members_words(count: usize) -> String {
    use_t("f-profile-plus").count("ring-members", "{{count}} member", "{{count}} members", count).into_owned()
}

fn hoop(ring: &Summary) -> impl IntoView + use<> {
    let beads = ring.member_count.min(BEADS);
    let href = localized(&["/rings/", &segment(&ring.slug)].concat());
    view! {
        <li class="hoop" style=format!("--own:{}", hue(&ring.slug))>
            <a href=href>
                <span class="hoop-beads" aria-hidden="true">
                    {(0..beads).map(|i| view! { <i style=place(i, beads)></i> }).collect_view()}
                </span>
                <span class="hoop-in">
                    <b dir="auto">{ring.name.clone()}</b>
                    {ring
                        .description
                        .clone()
                        .filter(|d| !d.is_empty())
                        .map(|d| view! { <span class="hoop-said" dir="auto">{d}</span> })}
                    <span class="hoop-count">{members_words(ring.member_count)}</span>
                </span>
            </a>
        </li>
    }
}

/// The way to begin: the form, or the way in for a visitor.
fn start_fields() -> AnyView {
    let t = use_t("f-profile-plus");
    let max = 3usize;
    if use_user().is_none() {
        return view! {
            <p>
                <a class="ring-in" href=localized("/login?callbackURL=%2Frings")>
                    {t.s("rings-sign-in", "Sign in")}
                </a>
                " "
                {t.s("rings-sign-in-rest", "to join or start a ring.")}
            </p>
        }
        .into_any();
    }
    let limit = t
        .count("ring-limit", "You can run up to {{max}} ring.", "You can run up to {{max}} rings.", max)
        .replace("{{max}}", &max.to_string());
    view! {
        <form data-ring-new>
            <label for="ring-name">{t.s("ring-name", "Name")}</label>
            <input
                id="ring-name"
                name="name"
                data-slot="input"
                maxlength="60"
                autocomplete="off"
                placeholder=t.s("ring-name-placeholder", "Pixel artists")
            />
            <label for="ring-description">{t.s("ring-description", "What is it about? (optional)")}</label>
            <textarea id="ring-description" name="description" data-slot="textarea" rows="2" maxlength="280"></textarea>
            <button
                type="submit"
                data-slot="button"
                data-variant="primary"
                class=Variant::Primary.class(Size::Default)
                disabled
            >
                {icon(Icon::Plus, "")}
                {t.s("ring-create", "Start ring")}
            </button>
            <p class="t-meta">{limit}</p>
        </form>
    }
    .into_any()
}

fn start() -> impl IntoView {
    let t = use_t("f-profile-plus");
    view! {
        <section class="ring-start" aria-labelledby="rings-start">
            <h2 id="rings-start">{t.s("rings-start", "Start a ring")}</h2>
            {start_fields()}
        </section>
    }
}

/// A ring nobody has started, drawn as a ring is: its first bead open, the way to begin in its middle.
fn open_ring() -> impl IntoView {
    let t = use_t("f-profile-plus");
    view! {
        <section class="ring-open" aria-labelledby="rings-start">
            <span class="ring-open-beads" aria-hidden="true">
                {(0..12).map(|i| view! { <i class:first={i == 0} style=place(i, 12)></i> }).collect_view()}
            </span>
            <div class="ring-open-in">
                <h2 id="rings-start">{t.s("rings-start", "Start a ring")}</h2>
                {start_fields()}
            </div>
        </section>
    }
}

pub fn directory(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-profile-plus");
    let found: Directory = if early() { Directory::default() } else { answers.found(0)? };
    let title = t.s("rings-page-title", "Webrings").to_owned();
    let width = poster(&title);
    let body = if early() {
        view! { <Waiting count=6 class="hoops" height="16rem" /> }.into_any()
    } else {
        // With next to nothing to show, the rings there are stand large and the open one beside them.
        let few = found.popular.len() < 2 && found.mine.len() < 2;
        let mine = (!found.mine.is_empty()).then(|| {
            view! {
                <section aria-labelledby="rings-mine">
                    <h2 id="rings-mine">{t.s("rings-mine", "Your rings")}</h2>
                    <ul class="hoops" class:few=few>{found.mine.iter().map(hoop).collect_view()}</ul>
                </section>
            }
        });
        let popular = (!found.popular.is_empty()).then(|| {
            view! {
                <section aria-labelledby="rings-popular">
                    <h2 id="rings-popular">{t.s("rings-popular", "Popular rings")}</h2>
                    <ul class="hoops hoops-all" class:few=few>{found.popular.iter().map(hoop).collect_view()}</ul>
                </section>
            }
        });
        let begin = if few { open_ring().into_any() } else { start().into_any() };
        view! {
            {mine}
            {popular}
            {begin}
        }
        .into_any()
    };
    drawn(view! {
        <div data-slot="site-main-column" class="rings-page" data-rings>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <h1 class="rings-title" style=width>{title}</h1>
            <p class="rings-intro">
                {t
                    .s(
                        "rings-intro",
                        "A webring is a small circle of members who share a thing — pixel artists, speedrunners, night owls. Join one and your profile gets a previous / next strip so people can hop around the ring.",
                    )}
            </p>
            {body}
        </div>
    })
}

fn face(member: &Member, name: &str) -> AnyView {
    match member.image.as_deref().filter(|i| !i.is_empty() && *i != "/images/social/default_avatar.png") {
        Some(image) => {
            view! { <img src=proxied(image, 96) alt="" width="48" height="48" loading="lazy" decoding="async" /> }
                .into_any()
        }
        None => view! { <span>{initials_of(name)}</span> }.into_any(),
    }
}

fn button(act: &'static str, variant: Variant, glyph: Icon, words: &str) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            class=variant.class(Size::Sm)
            data-act=act
        >
            {icon(glyph, "")}
            {words.to_owned()}
        </button>
    }
    .into_any()
}

pub fn ring(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-profile-plus");
    let slug = address.param("slug").to_owned();
    let path = ["/rings/", &segment(&slug)].concat();
    let back = view! {
        <a class="rings-back" href=localized("/rings")>
            {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
            <span>{t.s("rings-page-title", "Webrings")}</span>
        </a>
    };
    let found: Ring = match answers.said(0)? {
        Said::Found(ring) => ring,
        Said::Missing => {
            let head = Head {
                title: "Webring not found | RMH Studios".to_owned(),
                description: "This webring does not exist, or it has been closed.".to_owned(),
                path,
                noindex: true,
                ..Head::default()
            };
            let view = view! {
                <div data-slot="site-main-column" class="rings-page">
                    {back}
                    <EmptyState title=t.s("ring-missing", "That ring doesn’t exist")>
                        <a
                            data-slot="button"
                            data-variant="default"
                            class=Variant::Default.class(Size::Sm)
                            href=localized("/rings")
                        >
                            {t.s("rings-browse", "Browse rings")}
                        </a>
                    </EmptyState>
                </div>
            };
            return Some(drawn(view)?.with_head(head).with_status(404));
        }
    };
    let name = found.summary.name.clone();
    let described = found.summary.description.clone().filter(|d| !d.is_empty());
    let head = Head {
        title: format!("{name} | Webring | RMH Studios"),
        description: match &described {
            Some(words) if words.chars().count() >= 30 => words.chars().take(200).collect(),
            _ => format!("{name}: a member-run webring on RMH Studios."),
        },
        path: path.clone(),
        ..Head::default()
    };
    let seats = found.members.len().min(SEATS);
    let named = |m: &Member| m.name.clone().filter(|n| !n.is_empty()).or_else(|| m.handle.clone()).unwrap_or_default();
    let href = |m: &Member| {
        localized(&["/u/", &segment(m.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&m.id))].concat())
    };
    let signed_in = use_user().is_some();
    let join = if !signed_in {
        let to = ["/login?callbackURL=", &segment(&path)].concat();
        view! {
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm) href=localized(&to)>
                {t.s("ring-sign-in", "Sign in to join")}
            </a>
        }
        .into_any()
    } else if found.is_member {
        button("leave", Variant::Default, Icon::LogOut, t.s("ring-leave", "Leave ring"))
    } else {
        button("join", Variant::Primary, Icon::LogIn, t.s("ring-join", "Join ring"))
    };
    let other = if found.is_owner {
        Some(button("close", Variant::Ghost, Icon::Trash2, t.s("ring-close", "Close ring")))
    } else {
        signed_in.then(|| button("report", Variant::Ghost, Icon::Flag, t.s("ring-report", "Report")))
    };
    let width = poster(&name);
    let count = found.summary.member_count;
    let view = view! {
        <div
            data-slot="site-main-column"
            class="rings-page ring-page"
            data-ring=found.summary.slug.clone()
            data-ring-id=found.id.clone()
            style=format!("--own:{}", hue(&found.summary.slug))
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            {back}
            <h1 class="rings-title" style=width dir="auto">{name.clone()}</h1>
            {described.map(|words| view! { <p class="rings-intro" dir="auto">{words}</p> })}
            <div class="seats">
                <ul aria-hidden="true">
                    {(seats..8.max(seats))
                        .map(|i| view! { <li class="seat-free" style=place(i, 8.max(seats))></li> })
                        .collect_view()}
                    {found
                        .members
                        .iter()
                        .take(seats)
                        .enumerate()
                        .map(|(i, m)| {
                            view! {
                                <li style=place(i, 8.max(seats))>
                                    <a href=href(m) tabindex="-1" title=named(m)>{face(m, &named(m))}</a>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
                <div class="seats-in">
                    <b>{count.to_string()}</b>
                    <span>{members_words(count).trim_start_matches(&count.to_string()).trim().to_owned()}</span>
                    <div class="seats-acts">{join}{other}</div>
                </div>
            </div>
            <section aria-labelledby="ring-roster">
                <h2 id="ring-roster">{t.s("ring-roster", "In join order")}</h2>
                {if found.members.is_empty() {
                    view! { <p class="rings-intro">{t.s("ring-no-members", "Nobody you can see is in this ring yet.")}</p> }
                        .into_any()
                } else {
                    view! {
                        <ol class="roster">
                            {found
                                .members
                                .iter()
                                .enumerate()
                                .map(|(i, m)| {
                                    let shown = named(m);
                                    view! {
                                        <li>
                                            <a href=href(m)>
                                                <span class="roster-n">{(i + 1).to_string()}</span>
                                                <span class="roster-face" aria-hidden="true">{face(m, &shown)}</span>
                                                <span class="roster-id">
                                                    <b dir="auto">{shown}</b>
                                                    {m
                                                        .handle
                                                        .clone()
                                                        .filter(|h| !h.is_empty())
                                                        .map(|h| view! { <span class="t-meta" dir="ltr">"@" {h}</span> })}
                                                </span>
                                            </a>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ol>
                    }
                        .into_any()
                }}
            </section>
        </div>
    };
    Some(drawn(view)?.with_head(head))
}
