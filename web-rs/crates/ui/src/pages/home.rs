//! `/` (`app/routes/_site/index.tsx`, `components/feed/HomeFeed.tsx`): the title, "What's new" and the feed under its
//! tabs, and `/api/rs/feed`, the posts alone: the next page, the other tab, a post that has just arrived.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::home_mine::{self, Unfinished};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href, segment};
use crate::calc::count::count_of;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::layout::{self, Waiting, early};
use crate::link::localized;
use crate::ui::feed::{self, Announcement, Images, Reader};
use crate::ui::home_updates::{self, Updates};
use crate::ui::markdown::escape as esc;
use crate::ui::{Badges, ComposerRow, Post};
use crate::viewer::use_user;

/// The size of a page after the first, which the feed store asks for.
const NEXT_PAGE: &str = "/api/rmharks?limit=20";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    items: Vec<Post>,
    has_more: bool,
    #[serde(default)]
    next_cursor: Option<String>,
    #[serde(default)]
    muted_words: Vec<String>,
}

#[derive(Deserialize)]
struct Notice {
    announcement: Option<Announcement>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    show_content_warnings: bool,
    hide_counts_in_feed: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Explore {
    trending_tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    count: u64,
}

/// What the build lists for this page (`scripts/web-rs/data.ts`, `feed`).
#[derive(Deserialize, Default)]
struct Art {
    badges: Badges,
    images: Images,
}

pub fn asks(_: &Address) -> Vec<String> {
    // The first page is the size React's loader asks for.
    ["/api/rmharks?limit=15", "/api/sitewide-announcement", "/api/home/updates", "/api/explore"]
        .map(str::to_owned)
        .into()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    ["/api/settings/content-warnings", "/api/settings/quiet-counts"].map(str::to_owned).into()
}

/// The page's own: what a part of the feed asks for, and what the reader left unfinished.
pub fn own_asks(address: &Address) -> Vec<String> {
    let mut asks = member_asks(address);
    asks.push("/api/history/resume".to_owned());
    asks
}

pub fn part_asks(address: &Address) -> Vec<String> {
    // One post alone: it has just arrived, or been edited.
    if let Some(id) = address.query("post") {
        return vec![["/api/rmharks/", &segment(id)].concat()];
    }
    let mut path = NEXT_PAGE.to_owned();
    path.push_str(if address.query("filter") == Some("friends") {
        "&filter=friends&feed=following"
    } else {
        "&filter=all"
    });
    if let Some(cursor) = address.query("cursor") {
        path.push_str("&cursor=");
        path.push_str(&segment(cursor));
    }
    vec![path]
}

fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// Gives the rows what they read: the build's list, which comes after every ask, and the reader's two settings,
/// which are the two answers at `settings`.
fn reader(answers: &Answers, settings: usize) -> Option<Reader> {
    let art: Art = answers.found(answers.0.len().checked_sub(1)?).unwrap_or_default();
    provide_context(Arc::new(art.badges));
    provide_context(Arc::new(art.images));
    use_user().map(|user| {
        // Until a setting is read, warned posts are covered and counts are shown, as in React.
        let warnings: Settings = answers.found(settings).unwrap_or_default();
        let quiet: Settings = answers.found(settings + 1).unwrap_or_default();
        Reader { id: user.id, show_warned: warnings.show_content_warnings, hide_counts: quiet.hide_counts_in_feed }
    })
}

/// One page of posts and what follows it: the mark the next page is asked for by, or the end. `releases` is how many
/// the pages above showed.
fn posts(mut timeline: Timeline, reader: Option<&Reader>, releases: usize, following: bool, first: bool) -> AnyView {
    // One the server cannot draw is left out rather than stopping the feed there.
    timeline.items.retain(feed::can_draw);
    let cursor = timeline.next_cursor.filter(|_| timeline.has_more);
    if timeline.items.is_empty() && cursor.is_none() {
        return if first { feed::empty(following) } else { feed::end() };
    }
    let Ok(rows) = feed::rows(&timeline.items, reader, releases, None, now()) else { return feed::end() };
    let label = use_t("feed").s("feed", "Feed");
    let after = match cursor {
        Some(cursor) => view! {
            <div aria-hidden="true" data-feed-more=cursor data-releases=rows.releases.to_string()></div>
        }
        .into_any(),
        None => feed::end(),
    };
    view! {
        <div role="feed" aria-label=label class="lq-stream arrive">
            {rows.view}
        </div>
        {after}
    }
    .into_any()
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let timeline: Timeline = match address.query("post") {
        Some(_) => {
            Timeline { items: vec![answers.found(0)?], has_more: false, next_cursor: None, muted_words: Vec::new() }
        }
        None => answers.found(0)?,
    };
    let reader = reader(answers, 1);
    let releases = address.query("releases").and_then(|n| n.parse().ok()).unwrap_or(0);
    let following = address.query("filter") == Some("friends");
    let first = address.query("cursor").is_none();
    if address.query("post").is_some() {
        let rows = feed::rows(&timeline.items, reader.as_ref(), releases, None, now()).ok()?;
        return drawn(view! { <div role="feed">{rows.view}</div> });
    }
    drawn(posts(timeline, reader.as_ref(), releases, following, first))
}

pub fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let early = early();
    let timeline = if early { Timeline::default() } else { answers.found(0)? };
    let reader = reader(answers, 4);
    // Each of these is left out when it does not come; the posts are the page.
    let updates: Updates = answers.found(2).unwrap_or_default();
    let in_card = updates.items.iter().any(|item| item.live);
    let notice = answers
        .found::<Notice>(1)
        .filter(|_| !in_card)
        .and_then(|said| said.announcement)
        .and_then(|said| feed::announcement(&said, now()));
    let tags = answers.found::<Explore>(3).unwrap_or_default().trending_tags;
    let t = use_t("feed");
    let lines = [t.s("home-hero-presents-a", "RMH Studios"), t.s("home-hero-presents-b", "Presents")];
    let user = use_user();
    let member = user.is_some();
    // After the four of everybody's and the two settings.
    let unfinished: Unfinished = if member { answers.found(6).unwrap_or_default() } else { Unfinished::default() };
    let composer = match user {
        Some(user) => view! { <ComposerRow image=user.image /> }.into_any(),
        None => signed_out(),
    };
    let muted = timeline.muted_words.join("\n");
    drawn(view! {
        <section data-slot="site-main-column" class="home-orbit">
            <h1 class="home-title" data-slot="home-title">
                <span class="sr-only">{lines.join(" ")}</span>
                <span class="home-title__art" aria-hidden="true" inner_html=title(&lines)></span>
            </h1>
            <div class="home-scroll">
                {if early { view! { <Waiting height="19rem" /> }.into_any() } else { home_updates::card(updates).into_any() }}
                {notice}
                <section id="home-feed" class="home-feed" aria-labelledby="home-feed-h" data-slot="home-feed">
                    <div class="home-feed__head">
                        <h2 id="home-feed-h" class="home-h2">
                            {t.s("home-feed-title", "Feed")}
                        </h2>
                    </div>
                    {member.then(tabs)}
                    <div
                        role=member.then_some("tabpanel")
                        id="home-panel-all"
                        aria-labelledby=member.then_some("home-tab-all")
                    >
                        <div class="spine">
                            {composer}
                            {chips(tags)}
                            {home_mine::resume(unfinished)}
                            // The posts are everything after this mark.
                            <template data-home-posts="" data-muted=muted></template>
                            {if early {
                                view! { <Waiting count=5 class="lq-stream" height="8.5rem" /> }.into_any()
                            } else {
                                posts(timeline, reader.as_ref(), 0, false, true)
                            }}
                        </div>
                    </div>
                </section>
            </div>
            {waiting()}
            // React remembers a visit for a member alone.
            {member.then(|| view! { <template data-feed-wait="caught">{feed::caught_up()}</template> })}
        </section>
    })
}

/// The title's lines, each as wide as the column and a letter at a time (`components/home/home-orbit.css` brings them out
/// of one point). A script whose letters join (Arabic, Hindi) comes as one piece.
fn title(lines: &[&str]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (order, text) in lines.iter().enumerate() {
        let joined = layout::joined(text);
        let letters: Vec<String> =
            if joined { vec![(*text).to_owned()] } else { text.chars().map(String::from).collect() };
        let ems = layout::title_ems(text);
        let _ =
            write!(out, r#"<span class="home-title__line" style="--w:{ems:.2};--n:{};--l:{order}">"#, letters.len());
        for (i, letter) in letters.iter().enumerate() {
            let letter = if letter == " " { "&nbsp;".to_owned() } else { esc(letter) };
            let _ = write!(out, r#"<span style="--i:{i}">{letter}</span>"#);
        }
        out.push_str("</span>");
    }
    out
}

/// The one line a signed-out reader gets for a composer.
fn signed_out() -> AnyView {
    view! {
        <div class="spine-item home-composer" data-dot="false" data-slot="home-composer">
            <div class="home-composer__row">
                <a class="home-composer__prompt" href=localized("/login")>
                    {use_t("feed").s("sign-in-prompt", "Sign in to post RMHarks")}
                </a>
            </div>
        </div>
    }
    .into_any()
}

/// Trending, for where the margin is folded away. Drawn here: added later it pushed the feed down.
fn chips(tags: Vec<Tag>) -> Option<impl IntoView> {
    if tags.is_empty() {
        return None;
    }
    let chips = tags
        .into_iter()
        .take(8)
        .map(|Tag { tag, count }| {
            view! {
                <li>
                    <a href=href(&["/tag/", &segment(&tag)].concat(), &[]) class="lq-chip">
                        <bdi class="lq-chip__tag">{["#", &tag].concat()}</bdi>
                        <span class="lq-chip__count">{count_of(count)}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    Some(view! {
        <nav class="lq-chips xl:hidden" aria-label=use_t("feed").s("trending", "Trending")>
            <ul class="lq-chips__list">{chips}</ul>
        </nav>
    })
}

/// For you and Following (`components/ui/tabs.tsx`); `browser/home.rs` switches them.
fn tabs() -> impl IntoView {
    let t = use_t("feed");
    let tab = |id: &str, label: &str, on: bool| {
        [
            r#"<button id="home-tab-"#,
            id,
            r#"" type="button" role="tab" aria-selected=""#,
            if on { "true" } else { "false" },
            r#"" aria-controls="home-panel-"#,
            id,
            r#"" tabindex=""#,
            if on { "0" } else { "-1" },
            r#"" data-tab-active=""#,
            if on { "true" } else { "false" },
            r#"" class=""#,
            &crate::ui::history::tab_class(on),
            r#""><span class="liquid-tabs__label relative z-1">"#,
            &esc(label),
            "</span></button>",
        ]
        .concat()
    };
    let strip = [
        r#"<span aria-hidden="true" data-tab-indicator=""><span data-tab-indicator-slice="start"></span><span data-tab-indicator-slice="mid"></span><span data-tab-indicator-slice="end"></span></span>"#,
        &tab("all", t.s("feed-for-you", "For you"), true),
        &tab("friends", t.s("feed-following", "Following"), false),
    ]
    .concat();
    view! {
        <div
            role="tablist"
            aria-label=t.s("feed-view-heading-rewrite", "Choose your feed")
            data-slot="liquid-tabs"
            data-tab-size="default"
            data-tab-fit="content"
            data-tab-appearance="rule"
            data-fade-start="false"
            data-fade-end="false"
            class="relative w-full min-w-0 home-feed__tabs"
            style="--tab-i:0;--tab-n:2"
            inner_html=strip
        ></div>
    }
}

/// What the browser shows while it waits for posts or has failed to get them: copied from here, drawn once.
fn waiting() -> impl IntoView {
    let t = use_t("feed");
    let loading = esc(t.s("loading-feed", "Loading feed"));
    let next =
        [r#"<div role="status" aria-busy="true" aria-label=""#, &loading, r#"">"#, &skeleton(2), "</div>"].concat();
    let all = [
        r#"<div role="status" aria-busy="true" aria-label=""#,
        &loading,
        r#"" class="contents">"#,
        &skeleton(3),
        &skeleton(2),
        &skeleton(3),
        &skeleton(2),
        "</div>",
    ]
    .concat();
    let t = use_t("f-feed-plus");
    let failed = [
        r#"<div class="lq-caught lq-caught--state" role="alert"><span class="lq-ripple" data-rings="1" data-dashed="true" aria-hidden="true"><i></i><b></b></span><span class="lq-caught__title">"#,
        &esc(t.s("feed-error-title", "The feed didn't load")),
        r#"</span><p class="lq-caught__line">"#,
        &esc(t.s("feed-error-line", "Check your connection, then try again.")),
        r#"</p><button data-slot="button" data-variant="default" data-size="sm" class=""#,
        crate::ui::Variant::Default.class(crate::ui::Size::Sm),
        r#"" type="button" data-feed-retry>"#,
        &esc(t.s("feed-retry", "Try again")),
        "</button></div>",
    ]
    .concat();
    view! {
        <template data-feed-wait="next" inner_html=next></template>
        <template data-feed-wait="all" inner_html=all></template>
        <template data-feed-wait="failed" inner_html=failed></template>
    }
}

/// `FeedRowSkeleton`.
fn skeleton(lines: usize) -> String {
    let bar = |class: &str| [r#"<div data-slot="skeleton" class=""#, class, r#" bg-site-bg-subtle"></div>"#].concat();
    let line = |variant: &str, width: &str| {
        [
            r#"<div class=""#,
            variant,
            r#" flex h-[1lh] items-center"><div data-slot="skeleton" class="rounded-site-sm bg-site-bg-subtle h-[0.72em] max-w-full" style="inline-size: "#,
            width,
            r#""></div></div>"#,
        ]
        .concat()
    };
    let body: String =
        (0..lines).map(|i| line("t-post", if i + 1 == lines { "64%" } else { ["100%", "92%"][i % 2] })).collect();
    let count = bar("rounded-site-sm h-4 w-9");
    [
        r#"<div class="spine-item lq-post" aria-hidden="true" data-slot="feed-row-skeleton"><div class="lq-post__link"><span class="lq-post__ava">"#,
        &bar("size-10 rounded-full"),
        r#"</span><div class="lq-post__main"><span class="lq-post__by"><div data-slot="skeleton-text" aria-hidden="true">"#,
        &line("t-body", "9rem"),
        r#"</div></span><div data-slot="skeleton-text" aria-hidden="true" class="lq-post__body">"#,
        &body,
        r#"</div></div></div><div class="lq-post__tail"><div class="feed-actions">"#,
        &count,
        &count,
        &count,
        "</div></div></div>",
    ]
    .concat()
}
