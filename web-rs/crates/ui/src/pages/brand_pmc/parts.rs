//! `components/rmh-pmc/shared.tsx` and `motion/`: the pieces pages are made of, as the server draws them. Data
//! attributes that React has no need of (`data-rise`, `data-lines`) tell `browser/brand_pmc/` which element is which.

use leptos::prelude::*;
use serde::Deserialize;

use super::media::Media;
use crate::i18n::T;

pub fn t() -> T {
    crate::i18n::use_t("c-rmh-pmc")
}

/// Whether TanStack's `Link` to `to` counts as current at `at`.
pub fn current(at: &str, to: &str) -> bool {
    at.strip_prefix(to).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A link with the marks TanStack's gives the current one.
pub fn link(at: &str, to: String, class: &str, body: impl IntoView + 'static) -> AnyView {
    let path = to.split(['#', '?']).next().unwrap_or_default();
    let active = !to.contains('#') && current(at, path);
    let class = if active { format!("{class} active") } else { class.to_owned() };
    view! {
        <a
            class=class
            href=to
            data-status=active.then_some("active")
            aria-current=active.then_some("page")
        >
            {body}
        </a>
    }
    .into_any()
}

/// `Cta`: `ink` is the one filled button per view; `line` the outline one.
pub fn cta(at: &str, to: &str, variant: &str, label: &'static str) -> AnyView {
    link(at, to.to_owned(), &format!("cta cta-{variant}"), view! { <span class="cta-label">{label}</span> })
}

pub fn rule() -> impl IntoView {
    view! { <hr class="rule" /> }
}

/// `ClosingBand`: the foot of a page. `heading` sets the line as an `h2`.
pub fn closing(
    line: &'static str,
    heading: bool,
    body: Option<&'static str>,
    actions: impl IntoView + 'static,
) -> AnyView {
    let line = if heading {
        view! { <h2 class="t-section">{line}</h2> }.into_any()
    } else {
        view! { <p class="t-section">{line}</p> }.into_any()
    };
    view! {
        <section class="closing">
            <div class="closing-copy wrap sec">
                {line} {body.map(|body| view! { <p class="t-lede">{body}</p> })} <div>{actions}</div>
            </div>
        </section>
    }
    .into_any()
}

/// `Lines` as a section's `h2`.
pub fn lines(text: &'static str) -> impl IntoView {
    view! {
        <h2 class="t-section" data-lines="">
            {text}
        </h2>
    }
}

/// `Rise`.
pub fn rise(class: Option<&'static str>, body: impl IntoView + 'static) -> AnyView {
    view! {
        <div class=class data-rise="">
            {body}
        </div>
    }
    .into_any()
}

fn redact_lines(text: &str) -> impl IntoView + use<> {
    text.split('\n').map(|line| view! { <span class="rx-line">{line.to_owned()}</span> }).collect_view()
}

/// `RedactReveal as="h2"`.
pub fn redact_h2(text: &str, class: &str) -> impl IntoView + use<> {
    view! { <h2 class=format!("rx {class}")>{redact_lines(text)}</h2> }
}

/// `RedactReveal as="p"`.
pub fn redact_p(text: &str, class: &str) -> impl IntoView + use<> {
    view! { <p class=format!("rx {class}")>{redact_lines(text)}</p> }
}

/// `BackgroundVideo` in its server state: the footage, its poster and the dim over both.
pub fn footage(media: &Media, priority: bool) -> impl IntoView + use<> {
    let loading = if priority { "eager" } else { "lazy" };
    let label = if media.video.is_some() { media.alt } else { media.poster_alt };
    let video = media.video.map(|src| {
        view! {
            <video
                class="bgv-video"
                src=src
                poster=media.poster
                muted=""
                loop=""
                playsinline=""
                autoplay=""
                preload="metadata"
                aria-hidden="true"
            ></video>
        }
    });
    view! {
        <div class="bgv" role="img" aria-label=label data-still-label=media.poster_alt>
            <img class="bgv-poster" src=media.poster alt="" loading=loading decoding="async" />
            {video}
            <span class="bgv-dim" style="background:rgba(0,0,0,0.55)" aria-hidden="true"></span>
        </div>
    }
}

/// `PageHero`: footage, the title and one line under it. `redact` sets the title under the redaction bars.
pub fn hero(media: &Media, title: &'static str, line: &'static str, redact: bool) -> impl IntoView + use<> {
    let title = if redact {
        view! { <h1 class="rx t-display">{redact_lines(title)}</h1> }.into_any()
    } else {
        view! {
            <h1 class="t-display" data-lines="">
                {title}
            </h1>
        }
        .into_any()
    };
    view! {
        <section class="phero" data-cursor="video">
            <div class="ap ap-fill">
                <div class="ap-in">{footage(media, true)}</div>
            </div>
            <div class="phero-inner wrap">{title} <p class="t-lede">{line}</p></div>
        </section>
    }
}

/// `Still` behind its `Aperture`: filling its parent, or a band in the flow.
pub fn still(media: &Media, fill: bool, priority: bool) -> impl IntoView + use<> {
    let (frame, figure) = if fill {
        ("ap ap-fill ap-still", "still still-fill")
    } else {
        ("ap ap-still ap-still-flow", "still still-band")
    };
    let loading = if priority { "eager" } else { "lazy" };
    view! {
        <div class=frame>
            <div class="ap-in">
                <figure class=figure>
                    <img src=media.poster alt=media.alt style=media.focus loading=loading decoding="async" />
                </figure>
            </div>
        </div>
    }
}

#[derive(Deserialize)]
pub struct Post {
    pub slug: String,
    pub title: String,
    pub date: String,
    pub description: String,
}

#[derive(Deserialize)]
pub struct Posts {
    pub posts: Vec<Post>,
}

/// `NewsroomList`.
pub fn newsroom_list(posts: Vec<Post>) -> impl IntoView {
    if posts.is_empty() {
        let empty = t().s("newsroom-empty-v2", "No statements yet. The press can wait.");
        return view! { <p class="t-lede newsroom-empty">{empty}</p> }.into_any();
    }
    let rows = posts
        .into_iter()
        .map(|post| {
            let to = format!("/rmh-pmc/newsroom/{}", crate::address::segment(&post.slug));
            let description = (!post.description.is_empty())
                .then(|| view! { <span class="t-body newsroom-desc">{post.description}</span> });
            let when = post.date.clone();
            view! {
                <li class="newsroom-row">
                    <div data-rise="">
                        <a class="newsroom-link" href=to>
                            <time class="t-small newsroom-date" datetime=when>
                                {post.date}
                            </time>
                            <span class="newsroom-text">
                                <span class="t-heading newsroom-title link-draw">{post.title}</span>
                                {description}
                            </span>
                        </a>
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { <ol class="newsroom-list">{rows}</ol> }.into_any()
}
