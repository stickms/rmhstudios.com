//! `/embed/post/$id` and `/embed/replay/$id`: one post or one replay for another site's frame, nothing around it.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Page;
use site_ui::address::{Address, segment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::pages::{Answers, Drawn, Head, PAGE, drawn};

use super::replay::{View, game_title, player};

const SITE: &str = "https://rmhstudios.com";
/// The root route's, which an embed does not replace.
const TITLE: &str = "RMH Studios — The community for making, playing, and sharing.";
const DESCRIPTION: &str =
    "A social-first home for original games, creative tools, music, learning, and the people making them.";

pub const POST: Page = Page {
    path: "/embed/post/:id",
    route: "/embed/post/:id",
    title: TITLE,
    description: DESCRIPTION,
    bare: true,
    asks: Some(|address| vec![["/api/feed/embed-post/", &segment(address.param("id"))].concat()]),
    draw: post,
    ..PAGE
};

pub const REPLAY: Page = Page {
    path: "/embed/replay/:id",
    route: "/embed/replay/:id",
    title: TITLE,
    description: DESCRIPTION,
    script: true,
    bare: true,
    parts: &["odds_shelf_replay"],
    asks: Some(|address| vec![["/api/replays/", &segment(address.param("id")), "/view"].concat()]),
    draw: replay,
    ..PAGE
};

fn head(address: &Address) -> Head {
    Head {
        title: TITLE.into(),
        description: DESCRIPTION.into(),
        path: address.path.to_string(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    }
}

#[derive(Deserialize)]
struct Answered {
    post: Option<Post>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Post {
    id: String,
    content: String,
    content_warning: Option<String>,
    like_count: Option<i64>,
    comment_count: Option<i64>,
    repost_count: Option<i64>,
    image_url: Option<String>,
    image_alt: Option<String>,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    user: User,
}

#[derive(Deserialize)]
struct User {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

fn filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

fn unavailable(words: &'static str) -> AnyView {
    view! {
        <main class="flex min-h-dvh items-center justify-center bg-site-bg p-4">
            <div class="px-5 py-4 text-sm text-site-text-muted">{words}</div>
        </main>
    }
    .into_any()
}

fn post(address: &Address, answers: &Answers) -> Option<Drawn> {
    let answered: Answered = answers.found(0)?;
    let t = use_t("pages");
    let view = match answered.post {
        None => unavailable(t.s("post-not-embeddable", "This post isn’t available to embed.")),
        Some(post) => embedded(post),
    };
    drawn(view).map(|drawn| drawn.with_head(head(address)))
}

fn embedded(post: Post) -> AnyView {
    let t = use_t("pages");
    let user = post.user;
    let handle = filled(user.handle);
    let name = filled(user.name);
    let profile = [SITE, "/u/", handle.as_deref().unwrap_or(&user.id)].concat();
    let href = [&profile, "/post/", &post.id].concat();
    let initial: String = name
        .as_deref()
        .or(handle.as_deref())
        .unwrap_or("R")
        .chars()
        .next()
        .map(|first| first.to_uppercase().collect())
        .unwrap_or_default();
    let image = filled(post.image_url);
    let gif = filled(post.gif_url).filter(|_| image.is_none());
    let gif_alt = post
        .gif_alt
        .map(|alt| alt.trim().to_owned())
        .filter(|alt| !alt.is_empty())
        .unwrap_or_else(|| use_t("gif-descriptions").s("gif-fallback-alt", "GIF").to_owned());
    let count = |icon: Icon, count: Option<i64>| {
        view! {
            <span class="inline-flex items-center gap-1.5">
                <span class="contents" inner_html=markup(icon, "size-3.5")></span>
                {count.unwrap_or_default()}
            </span>
        }
    };
    view! {
        <main class="bg-site-bg p-3">
            <article class="mx-auto max-w-xl p-4">
                <div class="flex items-center gap-3">
                    {match filled(user.image) {
                        Some(src) => view! { <img src=src alt="" class="size-11 rounded-full object-cover" /> }.into_any(),
                        None => view! {
                            <div class="flex size-11 items-center justify-center rounded-full bg-site-surface text-site-accent font-bold">
                                {initial}
                            </div>
                        }
                            .into_any(),
                    }}
                    <a href=profile target="_blank" rel="noopener noreferrer" class="min-w-0">
                        <p class="truncate text-sm font-bold text-site-text">
                            {name.unwrap_or_else(|| t.s("anonymous-user", "Someone").to_owned())}
                        </p>
                        {handle.map(|handle| view! { <p class="truncate text-xs text-site-text-muted"><bdi>"@"{handle}</bdi></p> })}
                    </a>
                </div>
                {filled(post.content_warning)
                    .map(|reason| {
                        view! {
                            <p class="mt-3 whitespace-pre-wrap break-words text-base text-site-text">
                                <span class="t-label me-2">{use_t("content-warnings").s("covered-kicker", "Content warning")}</span>
                                {reason}
                            </p>
                        }
                    })}
                {(!post.content.is_empty())
                    .then(|| view! { <p class="mt-3 whitespace-pre-wrap break-words text-base text-site-text">{post.content.clone()}</p> })}
                {image
                    .map(|src| {
                        view! { <img src=src alt=post.image_alt.unwrap_or_default() class="mt-3 max-h-80 w-full rounded-site-sm object-cover" /> }
                    })}
                {gif.map(|src| view! { <img src=src alt=gif_alt class="mt-3 max-h-80 w-full rounded-site-sm object-cover" /> })}
                <div class="mt-3 flex items-center gap-4 text-xs text-site-text-muted">
                    {post
                        .like_count
                        .is_some()
                        .then(|| {
                            view! {
                                {count(Icon::Heart, post.like_count)}
                                {count(Icon::Repeat, post.repost_count)}
                                {count(Icon::MessageCircle, post.comment_count)}
                            }
                        })}
                    <a
                        href=href
                        target="_blank"
                        rel="noopener noreferrer"
                        class="ms-auto inline-flex items-center gap-1.5 font-semibold text-site-accent hover:underline"
                    >
                        <span class="contents" inner_html=markup(Icon::ExternalLink, "size-3.5")></span>
                        {t.s("post-view-on-rmh", "View on RMH Studios")}
                    </a>
                </div>
            </article>
        </main>
    }
    .into_any()
}

fn replay(address: &Address, answers: &Answers) -> Option<Drawn> {
    let answered: View = answers.found(0)?;
    let t = use_t("site");
    // Public only: an owner sees their unlisted run on the site, never in a frame.
    let shown = answered.replay.filter(|replay| replay.visibility == "public");
    let view = match shown {
        None => unavailable(t.s("replay-not-embeddable", "This replay isn’t available to embed.")),
        Some(replay) => {
            let href = [SITE, "/replays/", &replay.id].concat();
            let by = replay.author.name.clone().unwrap_or_else(|| "Someone".to_owned());
            let score = replay.score.map(|score| format!(" · {} {score}", t.s("replay-score", "Score")));
            view! {
                <main class="bg-site-bg p-3">
                    <div class="mx-auto max-w-xl p-4">
                        <div class="mb-3 flex items-center justify-between">
                            <div class="min-w-0">
                                <p class="truncate text-sm font-bold text-site-text">{game_title(&replay.game)}</p>
                                <p class="truncate text-xs text-site-text-muted">
                                    {t.s("replay-by", "by")} " " {by} {score}
                                </p>
                            </div>
                            <a
                                href=href
                                target="_blank"
                                rel="noopener noreferrer"
                                class="inline-flex items-center gap-1.5 whitespace-nowrap text-xs font-semibold text-site-accent hover:underline"
                            >
                                <span class="contents" inner_html=markup(Icon::ExternalLink, "size-3.5")></span>
                                {t.s("replay-view-on-rmh", "View on RMH Studios")}
                            </a>
                        </div>
                        {player(&replay, answered.board.as_ref())}
                    </div>
                </main>
            }
            .into_any()
        }
    };
    drawn(view).map(|drawn| drawn.with_head(head(address)))
}
