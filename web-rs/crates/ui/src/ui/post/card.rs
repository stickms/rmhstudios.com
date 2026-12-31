//! The card (`components/feed/RMHarkCard.tsx` and what it draws), as a signed-out reader first sees it. What it holds
//! back until asked (a warned or sensitive post) waits in a `<template>`, so no picture of it is fetched.

use std::sync::Arc;

use leptos::prelude::*;

use super::kinds;
use super::model::{Badge, Badges, Flair, Paint, Poll, Post, Reaction, User};
use super::polls;
use super::text::{EMOJI_BASE, content, emoji, emoji_file, first_url, without_link};
use crate::avatar::{UserAvatar, initials_of};
use crate::calc::count::count_of;
use crate::calc::gif::{gif_source, tenor};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::{link_state, localized};
use crate::ui::{RelativeTime, Size, Variant};
use crate::viewer::use_user;

const AUTHOR: &str = "hit-slop flex min-w-0 items-center gap-1.5 hover:underline";

pub(crate) fn path_of(user: &User) -> String {
    let name = user.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&user.id);
    ["/u/", name].concat()
}

pub(crate) fn name_of(user: &User) -> Option<&str> {
    user.name.as_deref().filter(|name| !name.is_empty())
}

fn linked(to: &str, class: &'static str, hover: bool, inner: AnyView) -> AnyView {
    let (class, status) = link_state(to, class);
    view! {
        <a
            class=class
            href=localized(to)
            data-status=status
            aria-current=status.map(|_| "page")
            data-state=hover.then_some("closed")
        >
            {inner}
        </a>
    }
    .into_any()
}

/// A paint's gradient, or else its colour.
pub(crate) fn fill(paint: Option<&Paint>) -> Option<&str> {
    paint.and_then(|p| p.gradient.as_deref().or(p.color.as_deref()))
}

pub(crate) fn face(user: &User) -> AnyView {
    let t = use_t("feed");
    let cosmetics = user.cosmetics.clone().unwrap_or_default();
    let picture = match user.image.as_deref().filter(|src| !src.is_empty()) {
        Some(src) => {
            let alt = name_of(user).unwrap_or_else(|| t.s("user-avatar-alt", "User")).to_owned();
            view! { <UserAvatar src=Some(src.to_owned()) alt=alt size=40 /> }.into_any()
        }
        None => {
            let letters = initials_of(name_of(user).unwrap_or_default());
            emoji(if letters.is_empty() { "U" } else { &letters })
        }
    };
    let inner = view! {
        <div class="w-10 h-10 text-sm rounded-full bg-site-surface-hover flex items-center justify-center text-site-text font-semibold shrink-0">
            {picture}
        </div>
    }
    .into_any();
    let inner = match fill(cosmetics.avatar_frame.as_ref()) {
        Some(paint) => view! {
            <div class="rounded-full p-0.5 shrink-0" style=["background:", paint].concat()>
                {inner}
            </div>
        }
        .into_any(),
        None => inner,
    };
    linked(
        &path_of(user),
        "hit-slop block shrink-0 rounded-full transition-[scale,opacity] duration-site-fast hover:opacity-90 active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-site-accent",
        false,
        inner,
    )
}

/// An icon that says something, with the words for it.
pub(crate) fn mark(which: Icon, words: &'static str) -> AnyView {
    view! {
        {icon(which, "size-3.5 shrink-0")}
        <span class="sr-only">{words}</span>
    }
    .into_any()
}

/// `AutomatedBadge`.
pub(crate) fn automated() -> AnyView {
    let t = use_t("f-devplatform");
    view! {
        <span role="presentation" class="inline-flex">
            <span
                role="img"
                tabindex="0"
                data-slot="automated-badge"
                aria-label=t.s("automated-hint", "Automated account")
                title=t.s("automated-label", "Automated")
                class="relative z-content inline-flex shrink-0 cursor-default rounded-site-sm text-site-text-muted after:absolute after:-inset-1 after:content-[''] pointer-coarse:after:-inset-3.5"
            >
                {icon(Icon::Bot, "size-3.5")}
            </span>
        </span>
    }
    .into_any()
}

/// The author's name, marks and handle.
pub(crate) fn byline(user: &User, full: bool) -> AnyView {
    let t = use_t("feed");
    let name = emoji(name_of(user).unwrap_or_else(|| t.s("unknown-user", "Unknown")));
    let colour = full.then(|| user.cosmetics.as_ref().and_then(|c| c.name_color.as_ref())).flatten();
    let style = colour.and_then(|paint| match (&paint.gradient, &paint.color) {
        (Some(gradient), _) => Some(
            ["background:", gradient, ";-webkit-background-clip:text;background-clip:text;color:transparent"].concat(),
        ),
        (None, Some(color)) => Some(["color:", color].concat()),
        (None, None) => None,
    });
    let bot = (full && user.is_bot).then(automated);
    let handle = user.handle.clone().filter(|h| !h.is_empty());
    let worn = full.then(|| user.cosmetics.as_ref().and_then(|c| c.badge.as_ref())).flatten().and_then(badge);
    view! {
        <span data-slot=full.then_some("author-name") class="truncate font-semibold text-site-text" style=style>
            {name}
        </span>
        {worn}
        {user.is_verified.then(|| mark(Icon::BadgeCheck, t.s("verified", "Verified")))}
        {bot}
        {user.is_admin.then(|| mark(Icon::ShieldCheck, t.s("admin-title", "Admin")))}
        {handle.map(|handle| view! { <span class="t-meta truncate"><bdi>"@" {handle}</bdi></span> })}
    }
    .into_any()
}

/// `BadgeMark`: its drawing when the catalogue has one, its emoji otherwise.
pub(crate) fn badge(badge: &Badge) -> Option<AnyView> {
    let title = use_t("feed").s("equipped-badge", "Equipped badge");
    let badges = use_context::<Arc<Badges>>();
    if let Some(art) = badge.art.as_ref().and_then(|id| badges.as_ref()?.0.get(id)) {
        // The words come first inside the drawing, as React puts them.
        let words = title.replace('&', "&amp;").replace('<', "&lt;");
        let inner = ["<title>", &words, "</title>", &art.inner].concat();
        return Some(
            view! {
                <svg
                    viewBox=art.view_box.clone()
                    width="16"
                    height="16"
                    class="shrink-0"
                    overflow="visible"
                    role="img"
                    focusable="false"
                    inner_html=inner
                ></svg>
            }
            .into_any(),
        );
    }
    let glyph = badge.emoji.clone().filter(|glyph| !glyph.is_empty())?;
    let src = emoji_file(&glyph).map(|file| [EMOJI_BASE, &file, ".svg"].concat());
    Some(
        view! {
            <span class="shrink-0" title=title>
                <img
                    src=src
                    alt=glyph
                    aria-hidden="true"
                    draggable="false"
                    loading="lazy"
                    decoding="async"
                    style="display:inline-block;width:16px;height:16px;vertical-align:-0.125em"
                />
            </span>
        }
        .into_any(),
    )
}

/// `FlairChip`: the community's label, in one of the theme's colours.
fn flair_chip(flair: &Flair) -> AnyView {
    let look = match flair.color.as_str() {
        "success" => "bg-site-success/15 text-site-success border-site-success/30",
        "warning" => "bg-site-warning/15 text-site-warning border-site-warning/30",
        "danger" => "bg-site-danger/15 text-site-danger border-site-danger/30",
        "neutral" => "bg-site-surface text-site-text-muted border-site-border",
        _ => "bg-site-bg-subtle text-site-accent border-site-accent/30",
    };
    let class = [
        "inline-flex max-w-full items-center rounded-full border px-2 py-0.5 text-rem-70 font-semibold leading-none mt-2 ",
        look,
    ]
    .concat();
    view! {
        <span class=class>
            <span class="truncate">{flair.name.clone()}</span>
        </span>
    }
    .into_any()
}

fn unknown() -> AnyView {
    let words = use_t("feed").s("unknown-user", "Unknown");
    view! { <span class="truncate font-semibold text-site-text">{words}</span> }.into_any()
}

/// `FeedMedia`: the GIF, then up to four pictures. `hero` names the first for the view transition.
/// With `row`, the home row's: nothing links out of the GIF, and a picture holds a still block until it is in. The
/// value says whether the first one is above the fold.
pub(crate) fn media(post: &Post, pictures: &[String], hero: Option<&str>, row: Option<bool>) -> AnyView {
    let t = use_t("feed");
    const FRAME: &str = "rounded-site overflow-hidden feed-media__frame feed-media__gif";
    let gif = post.gif_url.as_deref().and_then(|url| {
        let alt = post.gif_alt.as_deref().map(str::trim).filter(|alt| !alt.is_empty());
        let alt = alt.unwrap_or_else(|| use_t("gif-descriptions").s("gif-fallback-alt", "GIF")).to_owned();
        let failed = t.s("failed-to-load-image", "Failed to load image");
        let url = url.to_owned();
        if tenor(&url) {
            let place = view! {
                <div class=FRAME data-gif=url data-alt=alt data-failed=failed>
                    <div class="w-full h-48 bg-site-bg-subtle"></div>
                </div>
            };
            return Some(place.into_any());
        }
        let src = gif_source(&url)?;
        let picture =
            view! { <img src=src alt=alt loading="lazy" decoding="async" class="w-full max-h-72 object-contain" /> };
        if row.is_some() {
            let class = ["block ", FRAME].concat();
            return Some(view! { <div class=class data-failed=failed>{picture}</div> }.into_any());
        }
        let link = view! {
            <a
                href=url
                target="_blank"
                rel="noopener noreferrer"
                class=["block ", FRAME].concat()
                data-failed=failed
            >
                {picture}
            </a>
        };
        Some(link.into_any())
    });
    let count = pictures.len().min(4);
    let overflow = pictures.len() - count;
    let tiles = pictures.iter().take(count).enumerate().map(|(i, url)| {
        let stored = post.image_alts.get(i).map(|alt| alt.trim()).filter(|alt| !alt.is_empty());
        let label = match stored {
            Some(alt) => t.with("open-image-described", "Open image: {{alt}}", &[("alt", &alt)]).into_owned(),
            None => t.s("open-image", "Open image").to_owned(),
        };
        let chip = stored.map(|alt| {
            view! {
                <span
                    aria-hidden="true"
                    title=alt.to_owned()
                    class="pointer-events-auto absolute bottom-2 start-2 z-10 inline-flex h-6 items-center rounded-full bg-site-media-scrim-strong px-2 text-xs font-semibold leading-none text-site-media-ink"
                >
                    "ALT"
                </span>
            }
        });
        let more = (i + 1 == count && overflow > 0)
            .then(|| view! { <span class="feed-media__more" aria-hidden="true">"+" {overflow}</span> });
        let alt = stored.unwrap_or_default().to_owned();
        let picture = match row {
            Some(first) => crate::ui::feed::blur_image(url, alt, count == 1, first && i == 0),
            None => view! {
                <span class="block overflow-hidden absolute inset-0">
                    <img src=url.clone() alt=alt loading="lazy" decoding="async" class="object-cover h-full w-full" />
                </span>
            }
            .into_any(),
        };
        let style = hero.filter(|_| i == 0).map(|id| ["view-transition-name:vt-post-media-", id].concat());
        view! {
            <button type="button" class="feed-media__tile" style=style aria-label=label>
                {picture}
                {chip}
                {more}
            </button>
        }
    });
    let grid = (count > 0).then(|| {
        view! {
            <div class="feed-media__frame feed-media__grid" data-count=count.to_string()>
                {tiles.collect_view()}
            </div>
        }
    });
    view! { <div class=row.map(|_| "mt-4")>{gif} {grid}</div> }.into_any()
}

/// `SensitiveMedia`: covered until pressed.
fn sensitive(covered: bool, class: &'static str, inner: AnyView) -> AnyView {
    if !covered {
        return if class.is_empty() { inner } else { view! { <div class=class>{inner}</div> }.into_any() };
    }
    let t = use_t("feed");
    view! {
        <div class=class>
            <button type="button" class="feed-media__frame feed-media__frame--cover feed-media__reveal">
                {icon(Icon::EyeOff, "size-5 text-site-text-muted")}
                <span>{t.s("sensitive-content", "Sensitive content")}</span>
                <span class="text-xs text-site-text-muted">{t.s("sensitive-content-reveal", "Click to view")}</span>
            </button>
            <template>{inner}</template>
        </div>
    }
    .into_any()
}

fn reason_of(post: &Post) -> Option<&str> {
    post.content_warning.as_deref().map(str::trim).filter(|reason| !reason.is_empty() && post.is_sensitive)
}

/// `ContentWarningCover`: a post with a reason is covered whole. `inner` is drawn for whether it sits under a cover.
fn warned(post: &Post, key: &str, inner: AnyView) -> AnyView {
    let Some(reason) = reason_of(post) else { return inner };
    let t = use_t("content-warnings");
    let (said, region) = (["cw-reason-", key].concat(), ["cw-", key].concat());
    view! {
        <div class="" data-slot="cw-wrap">
            <div class="mt-1 flex items-center justify-between gap-3 border-b border-site-border pb-2">
                <p id=said.clone() class="t-body min-w-0 break-words text-site-text">
                    <span class="t-label me-2">{t.s("covered-kicker", "Content warning")}</span>
                    {emoji(reason)}
                </p>
                <button
                    data-slot="button"
                    data-variant="default"
                    data-size="sm"
                    class=Variant::Default.class(Size::Sm)
                    type="button"
                    aria-expanded="false"
                    aria-controls=region.clone()
                    aria-describedby=said
                    data-other=t.s("hide-post", "Hide")
                >
                    <span data-slot="button-label" class="contents">{t.s("show-post", "Show post")}</span>
                </button>
            </div>
            <div id=region hidden="" data-slot="cw-region">
                <template>{inner}</template>
            </div>
        </div>
    }
    .into_any()
}

/// `PollDisplay`: the options of an open one are a member's to press (`browser/post_extras.rs`), and disabled for a
/// reader who is not signed in.
pub(crate) fn poll(poll: &Poll, now: Moment) -> AnyView {
    if poll.ranked {
        return polls::ranked(poll, now);
    }
    if poll.quiz {
        return polls::quiz(poll, now);
    }
    let t = use_t("feed");
    let life = use_t("poll-lifecycle");
    let closes = poll.closes_at.as_deref().and_then(Moment::read);
    let closed = poll.ended || closes.is_some_and(|at| at.ms() <= now.ms());
    let results = closed || !poll.my_votes.is_empty();
    let member = !closed && use_user().is_some();
    let top = poll.options.iter().map(|o| o.vote_count).max().unwrap_or(0);
    let options = poll.options.iter().map(|option| {
        if !results {
            return view! {
                <button
                    type="button"
                    disabled=!member
                    data-vote-option=member.then(|| option.id.clone())
                    data-n=member.then(|| option.vote_count.to_string())
                    class="w-full text-left px-3 py-2 rounded-site-sm border border-site-border text-sm text-site-text hover:border-site-accent hover:bg-site-accent/5 transition-colors disabled:opacity-50"
                >
                    <span data-text>{emoji(&option.text)}</span>
                </button>
            }
            .into_any();
        }
        let total = poll.total_votes;
        let share = if total > 0 { (option.vote_count * 200 + total) / (total * 2) } else { 0 };
        let mine = poll.my_votes.contains(&option.id);
        let winner = closed && top > 0 && option.vote_count == top;
        let bar = if mine { "bg-site-accent/20" } else { "bg-site-surface-hover" };
        view! {
            <button
                type="button"
                disabled=!member
                data-vote-option=member.then(|| option.id.clone())
                data-n=member.then(|| option.vote_count.to_string())
                data-mine=(member && mine).then_some("")
                class="w-full text-left relative overflow-hidden rounded-site-sm border border-site-border transition-colors hover:border-site-accent/50 disabled:opacity-70"
            >
                <div
                    class=["absolute inset-0 origin-left transition-[transform,background-color] duration-site-slow ", bar]
                        .concat()
                    style=format!("transform:scaleX({})", share as f64 / 100.0)
                ></div>
                <div class="relative flex items-center justify-between px-3 py-2">
                    <span class="flex items-center gap-2 text-sm text-site-text">
                        {mine.then(|| icon(Icon::Check, "w-3.5 h-3.5 text-site-accent shrink-0"))}
                        <span data-text>{emoji(&option.text)}</span>
                        {winner.then(|| view! { <span class="t-label">{life.s("winner", "Winner")}</span> })}
                    </span>
                    <span class=[
                        "text-xs font-mono shrink-0 ",
                        if mine { "text-site-accent font-semibold" } else { "text-site-text-muted" },
                    ]
                        .concat()>{share} "%"</span>
                </div>
            </button>
        }
        .into_any()
    });
    let votes = t.count("vote-count", "{{count}} vote", "{{count}} votes", poll.total_votes as usize);
    let many = poll.multi_select.then(|| ["· ", t.s("multiple-choice", "Multiple choice")].concat());
    let when = closes.map(|at| {
        let date = at.day(Day::Short);
        let words = if closed {
            life.with("ended-on", "Ended on {{date}}", &[("date", &date)])
        } else {
            life.with("ends-on", "Ends on {{date}}", &[("date", &date)])
        };
        view! { " " "·" " " <time datetime=at.iso()>{words.into_owned()}</time> }
    });
    let extended = (poll.extended && !closed).then(|| [" · ", life.s("extended", "Extended")].concat());
    view! {
        <div
            class="relative mt-3 py-3"
            data-poll=member.then_some(if poll.multi_select { "multi" } else { "one" })
            data-total=member.then(|| poll.total_votes.to_string())
        >
            <p class="text-sm font-semibold text-site-text mb-2">{emoji(&poll.question)}</p>
            {closed.then(|| view! { <p class="t-label mb-2">{life.s("final-results", "Final results")}</p> })}
            {(poll.multi_select && (member || !results))
                .then(|| {
                    view! {
                        <p class="text-xs text-site-text-muted mb-2" data-select-note hidden=results>
                            {t.s("select-all-that-apply", "Select all that apply")}
                        </p>
                    }
                })}
            <div class="space-y-2">{options.collect_view()}</div>
            <p class="text-xs text-site-text-muted mt-2">
                <span data-votes>{votes.into_owned()}</span> " " {many} {when} {extended}
            </p>
        </div>
    }
    .into_any()
}

/// What the link preview holds until the browser has asked for it.
pub(crate) fn preview_place(url: &str) -> AnyView {
    let line = |wrap: &'static str, row: &'static str, size: &'static str| {
        view! {
            <div data-slot="skeleton-text" aria-hidden="true" class=wrap>
                <div class=row>
                    <div
                        data-slot="skeleton"
                        class="rounded-site-sm bg-site-bg-subtle h-[0.72em] max-w-full"
                        style=["inline-size:", size].concat()
                    ></div>
                </div>
            </div>
        }
    };
    view! {
        <figure
            aria-hidden="true"
            data-slot="link-preview-skeleton"
            data-preview=url.to_owned()
            class="lq-link mt-4"
        >
            <span class="lq-link__text">
                {line("", "t-meta flex h-[1lh] items-center", "30%")}
                {line("mt-0.5", "t-body flex h-[1lh] items-center", "70%")}
                {line("mt-0.5", "t-body flex h-[1lh] items-center", "90%")}
            </span>
        </figure>
    }
    .into_any()
}

fn locked(price: u64) -> AnyView {
    let t = use_t("feed");
    view! {
        <div data-locked="" class="mt-2 flex flex-col items-center gap-2 border-y border-dashed border-site-border px-4 py-6 text-center">
            <div class="rounded-full p-2">{icon(Icon::Lock, "h-5 w-5 text-site-accent")}</div>
            <p class="text-sm font-medium text-site-text">{t.s("post-locked", "This post is locked")}</p>
            <button
                type="button"
                data-act="unlock"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
            >
                <span class="inline-flex items-center gap-1">
                    {t.s("unlock-for", "Unlock for")} " "
                    <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg">
                        <circle cx="8" cy="8" r="7" fill="#F5A623" stroke="#D4920B" stroke-width="1"></circle>
                        <text
                            x="8"
                            y="11.5"
                            text-anchor="middle"
                            fill="#8B6914"
                            font-size="9"
                            font-weight="bold"
                            font-family="sans-serif"
                        >
                            "R"
                        </text>
                    </svg>
                    " "
                    {price}
                </span>
            </button>
        </div>
    }
    .into_any()
}

pub(crate) fn chips(reactions: &[Reaction]) -> Option<impl IntoView + use<>> {
    (!reactions.is_empty()).then(|| {
        let chips = reactions.iter().map(|r| {
            let look = if r.reacted_by_me {
                "border-site-accent bg-site-accent/15 text-site-text"
            } else {
                "border-site-border text-site-text-muted hover:border-site-text-muted"
            };
            view! {
                <button
                    type="button"
                    data-emoji=r.emoji.clone()
                    aria-pressed=if r.reacted_by_me { "true" } else { "false" }
                    class=["flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs transition-colors ", look]
                        .concat()
                >
                    <span class="text-sm leading-none">{emoji(&r.emoji)}</span>
                    <span class="font-mono">{r.count}</span>
                </button>
            }
        });
        view! { <div class="flex flex-wrap gap-1 mt-2">{chips.collect_view()}</div> }
    })
}

/// `FeedAction`: an icon named by `label`, with its count.
pub(crate) fn action(
    act: &'static str,
    which: Icon,
    label: &'static str,
    count: Option<u64>,
    pressed: Option<bool>,
    on: bool,
) -> AnyView {
    let (name, shapes) = which.data();
    let menu = act == "repost";
    let fills = act.ends_with("like");
    view! {
        <button
            type="button"
            data-slot="feed-action"
            data-act=act
            data-n=count
            aria-pressed=pressed.map(|p| if p { "true" } else { "false" })
            data-on=on.then_some("")
            title=label
            class="feed-action"
            aria-haspopup=menu.then_some("menu")
            aria-expanded=menu.then_some("false")
        >
            <svg
                xmlns="http://www.w3.org/2000/svg"
                width="24"
                height="24"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                class=[name, " feed-action__icon"].concat()
                data-fill=fills.then_some("")
                aria-hidden="true"
                inner_html=shapes
            ></svg>
            <span class="sr-only">{label}</span>
            {count.and_then(count_of).map(|count| view! { <span class="feed-action__count">{count}</span> })}
            {(menu && on).then(|| view! { <span class="sr-only">{use_t("feed").s("action-reposted", "Reposted")}</span> })}
        </button>
    }
    .into_any()
}

/// `RMHarkActions`. `quiet` is the viewer's "hide counts while browsing".
pub(crate) fn actions(post: &Post, quiet: bool) -> AnyView {
    let t = use_t("feed");
    let shown = |count: Option<u64>| count.filter(|_| !quiet);
    let views = shown(post.view_count).unwrap_or(0);
    let seen = match count_of(views) {
        Some(n) => {
            let words = t.count("post-views", "{{n}} view", "{{n}} views", views as usize).replace("{{n}}", &n);
            view! { <bdi class="feed-actions__views">{words}</bdi> }.into_any()
        }
        None => view! { <span class="feed-actions__views" aria-hidden="true"></span> }.into_any(),
    };
    view! {
        <div class="feed-actions">
            {action("reply", Icon::MessageCircle, t.s("reply", "Reply"), shown(post.comment_count), None, false)}
            {action("like", Icon::Heart, t.s("like", "Like"), shown(post.like_count), Some(post.liked), post.liked)}
            <div class="feed-actions__slot">
                {action("repost", Icon::Repeat2, t.s("action-repost", "Repost"), shown(post.repost_count), None, post.reposted)}
            </div>
            {seen}
            {action("share", Icon::Share, t.s("action-share", "Share"), None, None, false)}
        </div>
    }
    .into_any()
}

/// The quoted post, under a rule.
fn quoted(original: &Post, key: &str) -> AnyView {
    let by = match &original.user {
        Some(user) => linked(&path_of(user), AUTHOR, false, byline(user, false)),
        None => unknown(),
    };
    let pictures: &[String] = if original.gif_url.is_some() { &[] } else { &original.image_urls };
    let attached = (original.gif_url.is_some() || !pictures.is_empty()).then(|| {
        sensitive(original.is_sensitive && reason_of(original).is_none(), "mt-2", media(original, pictures, None, None))
    });
    let body = view! {
        {content(
            original.content.as_deref().unwrap_or_default(),
            "t-body break-words whitespace-pre-wrap text-site-text",
        )}
        {attached}
    }
    .into_any();
    let to = original.user.as_ref().map(|user| [&path_of(user), "/post/", &original.id].concat());
    view! {
        <div
            role="link"
            tabindex="0"
            class="mt-4 cursor-pointer border-s-2 border-site-border ps-3"
            data-open=to
        >
            <div class="t-body mb-1 flex items-center gap-2">{by}</div>
            {warned(original, &[key, "-o"].concat(), body)}
        </div>
    }
    .into_any()
}

/// `ContextNotesLazy` where there is no note yet: a button that opens the section, which then loads.
fn notes_chip() -> AnyView {
    view! {
        <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) data-notes-open>
            {icon(Icon::StickyNote, "")}
            {use_t("f-canvas").s("notes-open", "Context notes")}
        </button>
        <div hidden>{kinds::notes()}</div>
    }
    .into_any()
}

/// Everything between the header and the quoted post.
fn body(post: &Post, actual: &str, now: Moment, focal: bool) -> AnyView {
    let t = use_t("feed");
    if post.locked {
        return locked(post.unlock_price.unwrap_or(0));
    }
    let words = post.content.as_deref().unwrap_or_default();
    let link = (post.poll.is_none() && post.gif_url.is_none() && post.image_urls.is_empty())
        .then(|| first_url(words))
        .flatten();
    let shown = link.map_or(words, |url| without_link(words, url));
    const TEXT: &str = "t-post mt-1 break-words whitespace-pre-wrap text-site-text";
    // On its own page the post is set large, so a blank line is a paragraph's space, not an empty line.
    let text = (!shown.is_empty()).then(|| {
        if focal {
            shown.split("\n\n").filter(|p| !p.trim().is_empty()).map(|p| content(p, TEXT)).collect_view().into_any()
        } else {
            content(shown, TEXT)
        }
    });
    let thread = post.thread_reply_count.filter(|n| *n > 0).map(|n| {
        let more = t.with("thread-more", "{{n}} more", &[("n", &n)]).into_owned();
        let inner = view! {
            {t.s("show-thread", "Show this thread")}
            <span class="font-normal text-site-text-muted">"· " {more}</span>
        }
        .into_any();
        linked(
            &["/thread/", &post.id].concat(),
            "t-body mt-2 inline-flex items-center gap-1 font-semibold underline",
            false,
            inner,
        )
    });
    let under_cover = reason_of(post).is_some();
    let attached = (post.gif_url.is_some() || !post.image_urls.is_empty()).then(|| {
        let inner = media(post, &post.image_urls, Some(actual), None);
        view! {
            <div data-slot="post-media" class="mt-4">
                {sensitive(post.is_sensitive && !under_cover, "", inner)}
            </div>
        }
    });
    let inner = view! {
        {text}
        {thread}
        {post.poll.as_ref().map(|p| poll(p, now))}
        {post.is_take.then(kinds::take)}
        {post.has_embed.then(kinds::embed)}
        {post.has_vibe.then(kinds::vibe)}
        {post.has_trade.then(kinds::trade)}
        {post.has_note.then(kinds::notes)}
        {(focal && !post.has_note).then(notes_chip)}
        {(post.series_id.is_some() || post.expires_at.is_some())
            .then(|| kinds::plus(post.series_id.is_some(), post.expires_at.as_deref()))}
        {attached}
        {link.map(preview_place)}
    }
    .into_any();
    let flair = post.community_flair.as_ref().map(flair_chip);
    view! { {flair} {warned(post, &post.id, inner)} }.into_any()
}

/// What takes the lock's place once a post has been paid for. Nothing where it is still locked.
pub(crate) fn unlocked(post: &Post, now: Moment, focal: bool) -> Option<AnyView> {
    (!post.locked).then(|| body(post, &post.id, now, focal))
}

/// What "Edit" and the picture descriptions start from and the card's markup does not say plainly.
fn edit_data(post: &Post) -> Option<String> {
    let pictures: Vec<(&str, &str)> = post
        .image_urls
        .iter()
        .enumerate()
        .map(|(at, url)| (url.as_str(), post.image_alts.get(at).map_or("", String::as_str)))
        .collect();
    (post.gif_url.is_some() || post.content_warning.is_some() || !pictures.is_empty()).then(|| {
        serde_json::json!({
            "gif": post.gif_url.as_deref().unwrap_or_default(),
            "alt": post.gif_alt.as_deref().unwrap_or_default(),
            "cw": reason_of(post).unwrap_or_default(),
            "pictures": pictures,
        })
        .to_string()
    })
}

#[component]
pub fn PostCard<'a>(
    post: &'a Post,
    now: Moment,
    /// The one post of its own page (`PostArticle`): nothing opens it, and its full time is at its foot.
    #[prop(optional)]
    focal: bool,
) -> impl IntoView + use<> {
    let t = use_t("feed");
    let actual = post.actual_id.as_deref().unwrap_or(&post.id);
    let openable = post.deleted_at.is_none() && !focal;
    let to = post.user.as_ref().map_or_else(|| "/".to_owned(), |user| [&path_of(user), "/post/", actual].concat());
    let flair = fill(post.user.as_ref().and_then(|u| u.cosmetics.as_ref()).and_then(|c| c.post_flair.as_ref())).map(
        |paint| view! { <span aria-hidden="true" class="post-flair" style=["background:", paint].concat()></span> },
    );
    let pinned = (post.pinned && !focal).then(|| {
        view! {
            <p data-pinned-line="" class="t-meta mb-2 inline-flex items-center gap-1">
                {icon(Icon::Pin, "h-3 w-3")}
                {use_t("profile-pins").s("pinned-label", "Pinned")}
            </p>
        }
    });
    let reposted = post.reposted_by.as_ref().filter(|_| !focal).map(|user| {
        let name = name_of(user)
            .or(user.handle.as_deref().filter(|h| !h.is_empty()))
            .unwrap_or_else(|| t.s("someone", "Someone"));
        let words = t.with("reposted-by-label", "{{name}} reposted", &[("name", &name)]);
        view! { <p class="t-meta mb-2">{linked(&path_of(user), "hit-slop hover:underline", false, emoji(&words))}</p> }
    });
    let (avatar, author) = match &post.user {
        Some(user) => (
            view! { <span class="shrink-0 self-start" data-state="closed">{face(user)}</span> }.into_any(),
            linked(&path_of(user), AUTHOR, true, byline(user, true)),
        ),
        None => (().into_any(), unknown()),
    };
    let at = Moment::read(&post.created_at);
    let edited = || {
        (post.edited && !(focal && post.deleted_at.is_some())).then(|| {
            view! {
                <button
                    type="button"
                    data-act="history"
                    class="shrink-0 rounded-site-sm text-site-text-muted transition-colors hover:text-site-text"
                    aria-label=t.s("edit-history-open", "View edit history")
                >
                    "· "
                    {t.s("edited", "edited")}
                </button>
            }
        })
    };
    let menu = post.deleted_at.is_none().then(|| {
        let label = t.s("post-actions", "Post actions");
        view! {
            <div
                data-slot="post-menu"
                class="relative ms-auto shrink-0"
                data-by=post.user.as_ref().map(|user| user.id.clone())
                data-name=post.user.as_ref().and_then(|u| name_of(u).or(u.handle.as_deref())).map(str::to_owned)
                data-saved=post.bookmarked.then_some("")
                data-poll-open=post.poll.as_ref().is_some_and(|poll| poll.open(now)).then_some("")
                data-extend=post
                    .poll
                    .as_ref()
                    .filter(|poll| poll.open(now) && poll.closes_at.is_some())
                    .map(|poll| poll.extend_days.iter().map(u8::to_string).collect::<Vec<_>>().join(","))
                data-words=post.content.as_deref().is_some_and(|words| words.chars().count() > 8).then_some("")
                data-pinned=post.pinned.then_some("")
                data-edit=edit_data(post)
                data-community=post.community_slug.clone()
                data-via=post.reposted_by.as_ref().map(|user| user.id.clone())
                data-via-name=post
                    .reposted_by
                    .as_ref()
                    .and_then(|u| name_of(u).or(u.handle.as_deref()))
                    .map(str::to_owned)
            >
                <button
                    type="button"
                    data-slot="feed-action"
                    data-act="menu"
                    aria-label=label
                    title=label
                    class="feed-action feed-action--icon"
                    aria-haspopup="menu"
                    aria-expanded="false"
                >
                    {icon(Icon::Ellipsis, "feed-action__icon")}
                </button>
            </div>
        }
    });
    let when = focal.then(|| {
        view! {
            <p class="t-meta post-when">
                <time data-full=post.created_at.clone() datetime=post.created_at.clone()>
                    {at.map(|at| at.day(Day::Long))}
                </time>
                {edited()}
            </p>
        }
    });
    let header = (!focal).then(|| {
        view! {
            <span class="t-meta shrink-0">{at.map(|at| view! { <RelativeTime at=at /> })}</span>
            {edited()}
        }
    });
    view! {
        <article
            class="spine-item lq-card"
            class:cursor-pointer=!focal
            data-focal=focal.then_some("")
            data-to=focal.then(|| to.clone())
            data-gesture="hold"
            role=openable.then_some("link")
            data-feed-post=post.id.clone()
            data-post=actual.to_owned()
            data-open=openable.then_some(to)
            tabindex=if openable { "0" } else { "-1" }
        >
            {flair}
            {pinned}
            {reposted}
            <div data-slot="post-anatomy" class="flex gap-3">
                {avatar}
                <div data-slot="post-main" class="min-w-0 flex-1">
                    <div class="t-body flex items-center gap-2">
                        {author}
                        {header}
                        {menu}
                    </div>
                    {body(post, actual, now, focal)}
                    {post.original.as_deref().map(|original| quoted(original, &post.id))}
                    {post.deleted_at.is_none().then(|| chips(&post.reactions)).filter(|_| !focal)}
                    {when}
                    {post.deleted_at.is_none().then(|| actions(post, false))}
                </div>
            </div>
        </article>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_is_only_replaced_by_a_post_that_is_paid_for() {
        let read = |json| serde_json::from_str::<Post>(json).unwrap();
        let now = Moment::from_ms(0);
        Owner::new().with(|| {
            provide_context(crate::i18n::Locale::ENGLISH);
            let locked = read(r#"{"id":"a","createdAt":"2027-01-01T00:00:00Z","locked":true,"unlockPrice":5}"#);
            assert!(unlocked(&locked, now, false).is_none());
            let open = read(r#"{"id":"a","createdAt":"2027-01-01T00:00:00Z","content":"oranges"}"#);
            assert!(unlocked(&open, now, false).unwrap().to_html().contains("oranges"));
        });
    }
}
