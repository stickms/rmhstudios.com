//! One news article (`app/routes/_site/news/$slug.tsx`), from the wire or written for the site (`news_story.rs`).
//! `browser/reading.rs` works its controls, and `browser/story.rs` a written one's reading tools.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::news::{Story, byline, categories, category_name, feed, fit, hue, rows};
use super::news_picture::picture;
use super::news_story::{self, Term};
use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::{ButtonLink, Size, Variant, ad};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Article {
    origin: String,
    content: String,
    glossary: Vec<Term>,
    source_title: String,
    date: String,
    title: String,
    description: String,
    category: String,
    image: Option<String>,
    source_url: String,
    source_publisher: String,
    published_at: String,
    summary: Option<Summary>,
    story: Option<StoryRef>,
    related: Vec<Story>,
    discussion: Discussion,
}

#[derive(Deserialize)]
struct Summary {
    tldr: String,
    points: Vec<String>,
}

#[derive(Deserialize)]
struct StoryRef {
    slug: String,
    title: String,
    count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Discussion {
    post_href: Option<String>,
    comment_count: usize,
    repost_count: usize,
    reposted: bool,
    closed: bool,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![format!("/api/news/article/{}", segment(address.param("slug")))]
}

pub fn article(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A 404 (no such story, or not published and the reader no admin) goes to React, which says it is gone.
    let article: Article = answers.found(0)?;
    let slug = address.param("slug");
    let written = article.origin != "WIRE";
    // A written story's reading tools run the widget of the island build. A build without its islands names none: the
    // story is drawn all the same, and the tools that need the widget are not offered.
    let tools = if written { answers.found::<Tools>(1)?.src.unwrap_or_default() } else { String::new() };
    let described = article
        .summary
        .as_ref()
        .map(|summary| summary.tldr.clone())
        .filter(|tldr| !tldr.is_empty())
        .or_else(|| Some(article.description.clone()).filter(|text| !text.is_empty()))
        .unwrap_or_else(|| format!("{} — via {}.", article.title, article.source_publisher));
    let picture = article.image.clone().filter(|image| !image.is_empty());
    let head = Head {
        title: format!("{} | RMH News", article.title),
        description: described,
        path: format!("/news/{slug}"),
        kind: "article",
        // The root's 1200 by 630 stays on React's page, whatever the outlet's picture measures.
        image: picture.clone().map(|url| Image { url, size: Some((1200, 630)), alt: None }),
        hidden: !written,
        picture,
        feed: Some(feed()),
        json_ld: if written { vec![schema(&article, slug)] } else { Vec::new() },
        ..Head::default()
    };
    Some(drawn(view(article, slug.to_owned(), tools))?.with_head(head))
}

#[derive(Deserialize)]
struct Tools {
    src: Option<String>,
}

/// `articleSchema` (`lib/schema.ts`) as the React route calls it.
fn schema(article: &Article, slug: &str) -> Value {
    const SITE: &str = "https://rmhstudios.com";
    let url = format!("{SITE}/news/{slug}");
    let organization = json!({ "@type": "Organization", "name": "RMH Studios" });
    let mut node = json!({
        "@context": "https://schema.org",
        "@type": "NewsArticle",
        "headline": article.title,
        "image": format!("{SITE}/images/og/default.png"),
        "mainEntityOfPage": { "@type": "WebPage", "@id": url },
        "url": url,
        "author": organization,
        "publisher": organization,
    });
    node["author"]["url"] = SITE.into();
    node["publisher"]["logo"] = json!({ "@type": "ImageObject", "url": format!("{SITE}/favicon.svg") });
    for (key, value) in
        [("description", &article.description), ("datePublished", &article.date), ("articleSection", &article.category)]
    {
        if !value.is_empty() {
            node[key] = value.as_str().into();
        }
    }
    node
}

fn view(article: Article, slug: String, tools: String) -> impl IntoView {
    let t = use_t("c-news");
    let pages = use_t("pages");
    let written = article.origin != "WIRE";
    let minutes = if written { news_story::minutes(&article.content) } else { 0 };
    let copy = use_t("c-blog").s("copy-link", "Copy Link");
    let publisher = article.source_publisher.clone();
    let known = categories(t).iter().any(|(id, _)| *id == article.category);
    let all = href("/news", &[("category", known.then_some(article.category.as_str()))]);
    let in_category = category_name(&article.category);
    let title = article.title.clone();
    let ink = hue(&article.category);
    view! {
        <div data-slot="site-main-column" class="np-page np-read w-full min-w-0 pb-dock" style=format!("--np-h:{ink}")>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <article class="orbit-article pb-12">
                <header class="np-field np-open">
                    <a class="np-back" href="/news">
                        {icon(Icon::ArrowLeft, "size-4")}
                        {t.s("back-to-rmh-news", "Back to RMH News")}
                    </a>
                    <h1 class=fit(&article.title) dir="auto">
                        {article.title.clone()}
                    </h1>
                    <div class="np-meta" style=format!("view-transition-name:liquid-news-{slug}")>
                        {byline(&article.category, &publisher, &article.published_at)}
                        {(minutes > 0)
                            .then(|| {
                                let text = pages
                                    .with("blog-reading-time", "{{minutes}} min read", &[("minutes", &minutes)]);
                                view! { <span class="np-minutes">{text}</span> }
                            })}
                        <button
                            data-slot="button"
                            data-variant="ghost"
                            data-size="icon-sm"
                            class=format!("{} np-share ms-auto", Variant::Ghost.class(Size::IconSm))
                            type="button"
                            aria-label=copy
                            title=copy
                        >
                            {icon(Icon::Share2, "")}
                            <span class="sr-only" role="status" aria-live="polite"></span>
                        </button>
                    </div>
                    <span class="np-roller" aria-hidden="true"></span>
                </header>
                {article
                    .image
                    .filter(|src| !src.is_empty())
                    .map(|src| {
                        view! {
                            <div class="np-shot">{picture(src, title, "(min-width: 1024px) 60rem, 100vw", true)}</div>
                        }
                    })}
                <div class="np-col space-y-8">
                    {article.story.map(banner)}
                    {summary(article.summary, &publisher)}
                    {if written {
                        let original = (!article.source_url.is_empty())
                            .then(|| {
                                let title = Some(article.source_title)
                                    .filter(|t| !t.is_empty())
                                    .unwrap_or(article.title);
                                original(article.source_url.clone(), title)
                            });
                        view! {
                            {original}
                            {news_story::body(&slug, &article.content, &article.glossary, tools)}
                        }
                            .into_any()
                    } else {
                        excerpt(&publisher, article.description, article.source_url).into_any()
                    }}
                    {discussion(article.discussion, &slug)}
                </div>
                {ad("article-end", "border-b border-site-border")}
                {(!article.related.is_empty())
                    .then(|| {
                        view! {
                            <section aria-labelledby="news-related-heading">
                                <div class="np-section np-section--link">
                                    <h2 id="news-related-heading">
                                        {t.with(
                                            "more-in-category",
                                            "More in {{category}}",
                                            &[("category", &in_category)],
                                        )}
                                    </h2>
                                    <a href=all class="t-body text-site-text-muted underline">
                                        {t.s("see-all", "See all")}
                                    </a>
                                </div>
                                <ul class="np-briefs">
                                    {rows(article.related, 3)}
                                </ul>
                            </section>
                        }
                    })}
            </article>
        </div>
    }
}

/// What the feed gave of a wire article, and the way to the whole of it.
fn excerpt(publisher: &str, description: String, source_url: String) -> impl IntoView + use<> {
    let t = use_t("c-news");
    view! {
        <section aria-labelledby="news-excerpt-heading" class="np-part space-y-3">
            <h2 id="news-excerpt-heading" class="t-label">
                {t.with("excerpt-heading", "From {{publisher}}", &[("publisher", &publisher)])}
            </h2>
            {(!description.is_empty())
                .then(|| view! { <p class="t-prose text-site-text" dir="auto">{description}</p> })}
            <a
                href=source_url
                target="_blank"
                rel="noopener noreferrer"
                data-slot="button"
                data-variant="primary"
                data-size="default"
                class=Variant::Primary.class(Size::Default)
            >
                {t.with("read-at-publisher", "Read at {{publisher}}", &[("publisher", &publisher)])}
                {icon(Icon::ExternalLink, "size-4")}
            </a>
        </section>
    }
}

/// Where a written story came from.
fn original(source_url: String, title: String) -> impl IntoView {
    let t = use_t("pages");
    view! {
        <div class="np-part">
            <p class="t-label">{t.s("original-source", "Original Source")}</p>
            <p class="t-heading mt-1" dir="auto">{title}</p>
            <a
                href=source_url
                target="_blank"
                rel="noopener noreferrer"
                class="t-body mt-2 inline-flex min-h-11 items-center gap-2 font-medium underline"
            >
                {t.s("read-original-article", "Read Original Article")}
                {icon(Icon::ExternalLink, "size-4")}
            </a>
        </div>
    }
}

/// "Part of …", with the follow button a member gets (`StoryBanner.tsx`).
fn banner(story: StoryRef) -> impl IntoView {
    let t = use_t("news-stories");
    view! {
        <div class="np-banner">
            <a
                href=format!("/news/stories/{}", segment(&story.slug))
                class="row-hover inline-flex min-w-0 flex-1 items-center gap-2 px-3 py-2 text-sm text-site-text"
            >
                {icon(Icon::Layers, "size-4 shrink-0 text-site-accent")}
                <span class="min-w-0 truncate">
                    <span class="text-site-text-muted">{t.s("part-of", "Part of")}</span>
                    " "
                    <bdi class="font-semibold">{story.title}</bdi>
                </span>
                <span class="shrink-0 text-site-text-muted">
                    {t.count("story-count", "{{count}} article", "{{count}} articles", story.count)}
                </span>
            </a>
            {super::news_stories::follow_button("me-3")}
        </div>
    }
}

/// The stored summary, or its shape while the browser asks for one (`NewsSummary.tsx`).
fn summary(summary: Option<Summary>, publisher: &str) -> impl IntoView + use<> {
    let t = use_t("c-news");
    let waiting = summary.is_none();
    let line = |variant: &'static str, widths: &'static [&'static str]| {
        view! {
            <div data-slot="skeleton-text" aria-hidden="true">
                {widths
                    .iter()
                    .map(|width| {
                        view! {
                            <div class=format!("{variant} flex h-[1lh] items-center")>
                                <div
                                    data-slot="skeleton"
                                    class="rounded-site-sm bg-site-bg-subtle h-[0.72em] max-w-full"
                                    style=format!("inline-size:{width}")
                                ></div>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        }
    };
    let body = match summary {
        Some(summary) => view! {
            <div>
                <p class="t-prose text-site-text">{summary.tldr}</p>
                <ul class="t-post mt-3 list-disc space-y-1.5 ps-5 text-site-text">
                    {summary.points.into_iter().map(|point| view! { <li>{point}</li> }).collect_view()}
                </ul>
            </div>
        }
        .into_any(),
        None => view! {
            <div role="status">
                <span class="sr-only">{t.s("summary-loading", "Writing the summary")}</span>
                <div aria-hidden="true">
                    {line("t-prose", &["100%", "70%"])}
                    <div class="mt-3 space-y-1.5 ps-5">
                        {line("t-post", &["92%"])} {line("t-post", &["80%"])} {line("t-post", &["88%"])}
                        {line("t-post", &["64%"])}
                    </div>
                </div>
            </div>
        }
        .into_any(),
    };
    view! {
        <section
            aria-labelledby="news-summary-heading"
            aria-busy=if waiting { "true" } else { "false" }
            class="np-part space-y-3"
        >
            <div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                <h2 id="news-summary-heading" class="t-heading">
                    {t.s("summary-heading", "Summary")}
                </h2>
                <p class="t-meta">
                    {t.with(
                        "summary-source",
                        "Written by AI from the {{publisher}} article",
                        &[("publisher", &publisher)],
                    )}
                </p>
            </div>
            {body}
        </section>
    }
}

/// A button's label beside the spinner it shows while busy (`Button` with `loading`).
fn busy_content(label: impl IntoView) -> impl IntoView {
    const CELL: &str = "col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]";
    view! {
        <span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]">
            <span class=CELL>{label}</span>
            <span class=format!("{CELL} invisible") aria-hidden="true">
                {icon(Icon::LoaderCircle, "")}
            </span>
        </span>
    }
}

/// Comments and reposts (`NewsDiscussion.tsx`). Signed out, both lead to sign-in and back.
fn discussion(state: Discussion, slug: &str) -> impl IntoView + use<> {
    let t = use_t("c-news");
    let comments = t.count("discussion-comments", "{{count}} comment", "{{count}} comments", state.comment_count);
    let reposts = t.count("discussion-reposts", "{{count}} repost", "{{count}} reposts", state.repost_count);
    let comment = t.s("comment", "Comment");
    let comment_label = move || view! { {icon(Icon::MessageCircle, "size-4")} {comment} };
    let repost_icon = move || icon(Icon::Repeat2, "size-4");
    let class = Variant::Default.class(Size::Default);
    let body = if state.closed {
        view! {
            <p class="t-body text-site-text-muted">
                {t.s("discussion-closed", "Comments are closed for this story.")}
            </p>
        }
        .into_any()
    } else {
        let read = state.post_href.clone().filter(|_| state.comment_count > 0);
        let controls = if use_user().is_none() {
            let login = href("/login", &[("callbackURL", Some(&format!("/news/{slug}")))]);
            view! {
                <ButtonLink to=login.clone()>{comment_label()}</ButtonLink>
                <ButtonLink to=login>{repost_icon()} {t.s("repost", "Repost")}</ButtonLink>
            }
            .into_any()
        } else {
            let first = match state.post_href {
                Some(to) => view! {
                    <a data-slot="button" data-variant="default" data-size="default" class=class href=to>
                        {comment_label()}
                    </a>
                }
                .into_any(),
                None => view! {
                    <button data-slot="button" data-variant="default" data-size="default" class=class>
                        {busy_content(comment_label())}
                    </button>
                }
                .into_any(),
            };
            let label = if state.reposted { t.s("reposted-label", "Reposted") } else { t.s("repost", "Repost") };
            view! {
                {first}
                <button
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=class
                    aria-pressed=if state.reposted { "true" } else { "false" }
                >
                    {busy_content(view! { {repost_icon()} {label} })}
                </button>
            }
            .into_any()
        };
        view! {
            <div class="flex flex-wrap items-center gap-2">
                {controls}
                {read
                    .map(|to| {
                        view! {
                            <a href=to class="t-body ms-auto text-site-text-muted underline">
                                {t.s("read-comments", "Read the comments")}
                            </a>
                        }
                    })}
            </div>
        }
        .into_any()
    };
    view! {
        <section aria-labelledby="news-discussion-heading" class="np-part space-y-3">
            <div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                <h2 id="news-discussion-heading" class="t-heading">
                    {t.s("discussion-heading", "Discussion")}
                </h2>
                <p class="t-meta">{format!("{comments} · {reposts}")}</p>
            </div>
            {body}
        </section>
    }
}
