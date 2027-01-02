//! /blog/$slug (`app/routes/_site/blog/$slug.tsx`, `ArticleContent.tsx`, `ArticleBody.tsx`): one Log, opened as an entry
//! in the studio's log book. The title stands huge on a slab of the page's colour, the words run down one column, and
//! the contents and the AI's summary keep to the margin. The reading tools are the news story's (`news_story.rs`,
//! `browser/story/`); `browser/blog.rs` works the copied link, the summary, the follows and the discussion. A draft or a
//! scheduled Log is an admin's to see: the app decides that, and the page is kept by nobody.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::news_story::{self, Section, Term};
use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, href, segment};
use crate::avatar::UserAvatar;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::feed::{Images, first_picture};
use crate::ui::history::{switch_class, thumb_class};
use crate::ui::{Badges, Post, PostCard, RelativeTime, Size, Variant, ad};
use crate::viewer::{User, use_user};

const SITE: &str = "https://rmhstudios.com";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    title: String,
    date: String,
    description: String,
    /// The Markdown, with picture sizes written on.
    content: String,
    glossary: Vec<Term>,
    /// `published`, or what only an admin is shown: `draft` or `scheduled`.
    status: String,
    tags: Vec<String>,
    announcement: bool,
    business_name: Option<String>,
    cover: Option<String>,
    image: Share,
    json_ld: Value,
}

#[derive(Deserialize)]
struct Share {
    url: String,
    card: bool,
}

#[derive(Deserialize)]
struct Comments {
    comments: Vec<Comment>,
    total: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    content: String,
    created_at: String,
    can_delete: bool,
    user: Author,
}

#[derive(Deserialize)]
struct Author {
    id: String,
    name: Option<String>,
    username: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
struct Related {
    items: Vec<Post>,
}

#[derive(Deserialize, Default)]
struct Art {
    badges: Badges,
    images: Images,
    /// The widget of the island build that anchors highlights and reads aloud; none in a build without its islands.
    tools: Option<String>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let slug = segment(address.param("slug"));
    ["/page", "/comments", "/related"].map(|rest| ["/api/blog/", &slug, rest].concat()).into()
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A 404 goes on to the app, and the site's own "not found" page is sent for it.
    let log: Log = answers.found(0)?;
    let slug = address.param("slug").to_owned();
    let art: Art = answers.found(3).unwrap_or_default();
    // Only a published announcement has a discussion and related posts: the others answer 404.
    let talk: Option<Comments> = answers.found(1).filter(|_| log.announcement);
    let related: Vec<Post> =
        answers.found::<Related>(2).filter(|_| log.announcement).map(|r| r.items).unwrap_or_default();

    let head = Head {
        title: format!("{} | RMH Studios Devlog", log.title),
        description: log.description.clone(),
        path: format!("/blog/{slug}"),
        kind: "article",
        image: Some(Image {
            url: log.image.url.clone(),
            size: log.image.card.then_some((1200, 630)),
            alt: Some(if log.image.card {
                format!("{} — a devlog post on RMH Studios.", log.title)
            } else {
                log.title.clone()
            }),
        }),
        feed: Some(("RMH Studios — Blog".to_owned(), "/blog/rss.xml".to_owned())),
        json_ld: vec![log.json_ld.clone()],
        unkept: log.status != "published",
        ..Head::default()
    };
    let now = Moment::from_ms(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64));
    provide_context(Arc::new(art.badges));
    let related: Vec<Post> = related.into_iter().filter(|post| post.can_draw()).collect();
    let cover = log.cover.as_deref().map(|src| first_picture(&art.images, src, 1280, 85));
    provide_context(Arc::new(art.images));
    let tools = art.tools.unwrap_or_default();
    Some(drawn(view(log, slug, cover, tools, talk, related, now))?.with_head(head))
}

fn view(
    log: Log,
    slug: String,
    cover: Option<(String, Option<String>)>,
    tools: String,
    talk: Option<Comments>,
    related: Vec<Post>,
    now: Moment,
) -> impl IntoView {
    let t = use_t("pages");
    let me = use_user();
    let (html, sections) = news_story::article(&log.content, &log.glossary);
    let size = match log.title.chars().count() {
        0..=32 => "bl-title bl-title--xl",
        33..=64 => "bl-title bl-title--l",
        _ => "bl-title bl-title--m",
    };
    let minutes = news_story::minutes(&log.content);
    let minutes = (minutes > 0)
        .then(|| t.with("blog-reading-time", "{{minutes}} min read", &[("minutes", &minutes.to_string())]));
    let banner = (log.status != "published").then(|| {
        let t = use_t("log-drafts");
        if log.status == "scheduled" {
            t.s("blog-scheduled-banner", "Scheduled — only admins can see this until it publishes")
        } else {
            t.s("blog-draft-banner", "Draft — only admins can see this")
        }
    });
    let link = [SITE, "/blog/", &slug].concat();
    let copy = use_t("c-blog").s("copy-link", "Copy Link");
    let doc = ["blog:", &slug].concat();
    let contents = (sections.len() >= 3).then(|| contents(&sections));
    let follow = me.is_some().then(|| follows(&log.tags));
    let title = log.title.clone();
    view! {
        <div data-slot="site-main-column" class="bl-page w-full min-w-0 pb-dock" data-blog=slug.clone()>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <article class="orbit-article bl pb-12">
                <header class="bl-open">
                    <a class="bl-back" href="/library">
                        {icon(Icon::ArrowLeft, "size-4 rtl:-scale-x-100")}
                        {t.s("back-to-logs", "Back to Logs")}
                    </a>
                    <h1 class=size dir="auto">
                        {title.clone()}
                    </h1>
                    <p class="bl-stand" dir="auto">{log.description}</p>
                    {banner.map(|words| view! { <p role="status" class="bl-banner">{words}</p> })}
                    <div class="bl-meta" style=format!("view-transition-name:liquid-blog-{slug}")>
                        {log
                            .business_name
                            .map(|name| {
                                view! {
                                    <span>{name} " · " {t.s("blog-announcement-label", "Announcement")}</span>
                                }
                            })}
                        <span class="bl-date">{log.date}</span>
                        {minutes.map(|words| view! { <span>{words.into_owned()}</span> })}
                        {log.tags.into_iter().map(|tag| view! { <span class="bl-tag">"#" {tag}</span> }).collect_view()}
                        <span class="bl-acts">
                        {follow}
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="ghost"
                            data-size="icon-sm"
                            class=format!("{} bl-copy", Variant::Ghost.class(Size::IconSm))
                            data-copy=link
                            aria-label=copy
                            title=copy
                        >
                            {icon(Icon::Share2, "")}
                            <span class="sr-only" role="status" aria-live="polite"></span>
                        </button>
                        </span>
                    </div>
                </header>
                {cover
                    .map(|(src, srcset)| {
                        view! {
                            <div class="orbit-figure bl-cover">
                                <img
                                    src=src
                                    sizes=srcset.is_some().then_some("100vw")
                                    srcset=srcset
                                    alt=title
                                    fetchpriority="high"
                                    loading="eager"
                                    decoding="sync"
                                />
                            </div>
                        }
                    })}
                <div class="bl-cols">
                    <aside class="bl-side">{takeaways()} {contents}</aside>
                    <div class="bl-read">
                        <div data-rf-tools=tools>
                            {toolbar()}
                            <div class="rf-article spine break-words" data-rf-doc=doc data-sidenotes="off" inner_html=html></div>
                            <div data-reading-tools=""></div>
                        </div>
                        {ad("article-end", "border-b border-site-border")}
                        <p class="t-meta bl-end">{t.s("end-of-log", "End of Log")}</p>
                        {talk.map(|talk| discussion(talk, &slug, me.as_ref()))}
                        {related_posts(related, &slug, now)}
                    </div>
                </div>
            </article>
        </div>
    }
}

/// A member's follows (`FollowButton`, `FollowTagMenu`), off until `browser/blog.rs` knows what they follow.
fn follows(tags: &[String]) -> impl IntoView + use<> {
    let t = use_t("subscriptions");
    let class = Variant::Default.class(Size::Sm);
    let tags = (!tags.is_empty()).then(|| serde_json::to_string(tags).unwrap_or_default());
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="default"
            data-size="sm"
            class=class
            data-follow=""
            aria-pressed="false"
            aria-label=t.s("follow-blog", "Follow the Logs")
            aria-busy="true"
            disabled=""
        >
            {icon(Icon::Bell, "")}
            {t.s("follow", "Follow")}
        </button>
        {tags
            .map(|tags| {
                view! {
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=class
                        data-follow-tags=tags
                        aria-haspopup="menu"
                        aria-expanded="false"
                        disabled=""
                    >
                        {icon(Icon::Tag, "")}
                        {t.s("follow-a-tag", "Follow a tag")}
                    </button>
                }
            })}
    }
}

fn contents(outline: &[Section]) -> impl IntoView + use<> {
    let title = use_t("f-reading").s("outline-title", "Contents");
    let count = outline.len();
    let items = outline
        .iter()
        .map(|item| {
            view! {
                <li>
                    <a href=["#", &item.id].concat() class:bl-sub={item.level == 3}>
                        {item.text.clone()}
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <details data-rf-skip="" class="bl-contents" open="">
            <summary>
                {icon(Icon::ListTree, "size-4 text-site-text-muted")} {title} <span class="text-site-text-muted">"(" {count} ")"</span>
            </summary>
            <nav aria-label=title>
                <ol>{items}</ol>
            </nav>
        </details>
    }
}

/// The summary's place; the browser fills it, or takes it away.
fn takeaways() -> impl IntoView {
    let t = use_t("c-blog");
    let title = t.s("takeaways-title", "Key takeaways");
    let bar = |width: &'static str| view! { <div class="bl-bar" style=format!("inline-size:{width}")></div> };
    view! {
        <aside class="bl-take" data-takeaways="" aria-label=title aria-busy="true">
            <h2 class="bl-take__title">{icon(Icon::Sparkles, "size-4 text-site-accent")} {title}</h2>
            <ul data-lines>
                <li>{bar("96%")} {bar("70%")}</li>
                <li>{bar("90%")} {bar("55%")}</li>
                <li>{bar("84%")}</li>
            </ul>
            <p class="bl-take__said">{t.s("takeaways-disclaimer", "Summarized by AI from this post.")}</p>
        </aside>
    }
}

/// The reading ruler, Listen and the way to one's highlights. `browser/story/` works all three.
fn toolbar() -> impl IntoView {
    let t = use_t("f-reading");
    view! {
        <div data-rf-skip="" class="bl-tools">
            <span class="bl-tools__run">
                <span class="bl-ruler">
                    <button
                        type="button"
                        role="switch"
                        aria-checked="false"
                        data-state="unchecked"
                        aria-labelledby="rf-ruler-label"
                        aria-describedby="rf-ruler-hint"
                        data-ruler=""
                        data-slot="switch"
                        class=switch_class(false)
                    >
                        <span data-slot="switch-thumb" data-state="unchecked" class=thumb_class(false)></span>
                    </button>
                    <span id="rf-ruler-label">{t.s("ruler-label", "Reading ruler")}</span>
                    <span id="rf-ruler-hint" class="sr-only">
                        {t.s(
                            "ruler-hint",
                            "Dims everything except a line of text. Move it with the up and down arrow keys.",
                        )}
                    </span>
                </span>
                <span data-listen=""></span>
            </span>
            <a href=href("/library", &[("view", Some("reading")), ("tab", Some("highlights"))]) class="bl-mine">
                {t.s("my-highlights-link", "My highlights")}
            </a>
        </div>
    }
}

/// The discussion (`AnnouncementDiscussion`). `browser/blog.rs` posts, deletes and reports.
fn discussion(talk: Comments, slug: &str, me: Option<&User>) -> impl IntoView + use<> {
    let t = use_t("feed");
    let id = ["discussion-", slug].concat();
    let labelled = id.clone();
    let login = href("/login", &[("callbackURL", Some(&["/blog/", slug].concat()))]);
    let empty = talk.comments.is_empty();
    let rows = talk
        .comments
        .into_iter()
        .map(|comment| {
            let name = comment.user.name.or(comment.user.username).unwrap_or_default();
            let at = Moment::read(&comment.created_at);
            let others = me.is_some_and(|me| me.id != comment.user.id);
            let act = |name: &str, glyph: Icon, label: &'static str| {
                view! {
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="ghost"
                        data-size="icon-sm"
                        class=Variant::Ghost.class(Size::IconSm)
                        data-act=[name, ":", &comment.id].concat()
                        aria-label=label
                        title=label
                    >
                        {icon(glyph, "")}
                    </button>
                }
            };
            let report = others.then(|| {
                let label = use_t("member-text-reports").s("report-blog-comment", "Report comment");
                act("report", Icon::Flag, label)
            });
            let delete =
                comment.can_delete.then(|| act("delete", Icon::Trash2, t.s("discussion-delete", "Delete comment")));
            view! {
                <li class="bl-comment">
                    <UserAvatar src=comment.user.image fallback_name=name.clone() />
                    <div class="min-w-0 flex-1">
                        <div class="bl-comment__who">
                            <span class="t-label truncate text-site-text">{name}</span>
                            {at.map(|at| view! { <span class="t-meta"><RelativeTime at=at /></span> })}
                            <span class="ms-auto -my-2 flex shrink-0">{report} {delete}</span>
                        </div>
                        <p dir="auto" class="t-post mt-1 break-words whitespace-pre-wrap">{comment.content}</p>
                    </div>
                </li>
            }
        })
        .collect_view();
    let ask = t.s("discussion-composer-placeholder", "Add a comment");
    let foot = if me.is_some() {
        view! {
            <form class="flex flex-col gap-3">
                <textarea
                    data-slot="textarea"
                    class="textarea-autosize bl-compose"
                    maxlength="2000"
                    rows="3"
                    aria-label=t.s("discussion-composer-label", "Add a comment")
                    placeholder=ask
                ></textarea>
                <button
                    type="submit"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=[Variant::Default.class(Size::Default), " self-end"].concat()
                    data-failed=t.s("discussion-post-error", "Your comment could not be posted.")
                    data-kept=t.s("discussion-delete-error", "The comment could not be deleted.")
                    disabled=""
                >
                    {t.s("discussion-post", "Post")}
                </button>
            </form>
        }
        .into_any()
    } else {
        view! {
            <a href=login class="t-body font-medium text-site-text underline underline-offset-4">
                {t.s("discussion-sign-in", "Sign in to join the discussion")}
            </a>
        }
        .into_any()
    };
    view! {
        <section aria-labelledby=labelled class="bl-talk" data-talk="">
            <h2 id=id class="t-heading">
                {t.s("discussion-heading", "Discussion")}
                <span class="t-meta ms-2" data-count="">{talk.total}</span>
            </h2>
            <p class="t-body py-4 text-site-text-muted" data-empty="" hidden=(!empty).then_some("")>
                {t.s("discussion-empty", "No comments yet.")}
            </p>
            <ul class="mt-2" data-comments="">{rows}</ul>
            <div class="pt-4">{foot}</div>
        </section>
    }
}

fn related_posts(items: Vec<Post>, slug: &str, now: Moment) -> Option<impl IntoView + use<>> {
    let title = use_t("feed").s("related-posts", "Related posts");
    let id = ["related-", slug].concat();
    let labelled = id.clone();
    let count = items.len();
    (count > 0).then(|| {
        let cards = items.iter().map(|post| view! { <PostCard post=post now=now /> }).collect_view();
        view! {
            <section aria-labelledby=labelled class="bl-talk">
                <h2 id=id class="t-heading">
                    {title}
                    <span class="t-meta ms-2">{count}</span>
                </h2>
                <div class="spine mt-2">{cards}</div>
            </section>
        }
    })
}
