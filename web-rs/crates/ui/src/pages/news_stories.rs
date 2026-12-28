//! The news stories and one story's timeline (`components/reading/StoriesIndex.tsx`, `StoryTimeline.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Badge, PageLayout};
use crate::ui::{EmptyState, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    stories: Vec<Row>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Row {
    slug: String,
    title: String,
    summary: String,
    count: usize,
    latest: String,
}

#[derive(Deserialize)]
struct Story {
    slug: String,
    title: String,
    summary: String,
    articles: Vec<Entry>,
    /// The address of its share card.
    card: String,
}

#[derive(Deserialize)]
struct Entry {
    slug: String,
    title: String,
    date: String,
    description: String,
    category: String,
}

pub fn index_asks(_: &Address) -> Vec<String> {
    vec!["/api/news/stories".to_owned()]
}

pub fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(index_view(answers.found(0)?))
}

fn index_view(index: Index) -> impl IntoView {
    let t = use_t("news-stories");
    let empty = index.stories.is_empty();
    let rows = index
        .stories
        .into_iter()
        .map(|story| {
            view! {
                <li class="border-b border-site-border last:border-b-0">
                    <a href=format!("/news/stories/{}", segment(&story.slug)) class="group block space-y-1 py-4">
                        <h2 class="t-heading text-site-text group-hover:underline" dir="auto">
                            {story.title}
                        </h2>
                        {(!story.summary.is_empty())
                            .then(|| {
                                view! {
                                    <p class="t-body line-clamp-2 text-site-text-muted" dir="auto">
                                        {story.summary}
                                    </p>
                                }
                            })}
                        <p class="t-meta">
                            {t.count("story-count", "{{count}} article", "{{count}} articles", story.count)} " · "
                            <time datetime=story.latest.clone()>{story.latest.clone()}</time>
                        </p>
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <PageLayout
            title=t.s("title", "Stories")
            description=t
                .s("description", "Running stories from RMH News: related articles kept together on one dated timeline.")
            back_to="/news"
            back_label=t.s("back-to-news", "Back to News").to_owned()
        >
            <div class="pt-4 pb-12">
                {if empty {
                    view! { <EmptyState title=t.s("empty", "No stories yet") /> }.into_any()
                } else {
                    view! { <ul aria-label=t.s("list-label", "Stories, newest activity first")>{rows}</ul> }.into_any()
                }}
                {index
                    .next_cursor
                    .map(|cursor| {
                        view! {
                            <div class="pt-4">
                                <button
                                    data-slot="button"
                                    data-variant="default"
                                    data-size="default"
                                    class=Variant::Default.class(Size::Default)
                                    type="button"
                                    aria-busy="false"
                                    data-cursor=cursor
                                >
                                    <span data-slot="button-label" class="contents">
                                        {t.s("more", "More stories")}
                                    </span>
                                </button>
                            </div>
                        }
                    })}
            </div>
        </PageLayout>
    }
}

pub fn story_asks(address: &Address) -> Vec<String> {
    vec![format!("/api/news/stories/{}", segment(address.param("slug")))]
}

pub fn story(address: &Address, answers: &Answers) -> Option<Drawn> {
    let story: Story = answers.found(0)?;
    let slug = address.param("slug");
    let title = format!("{} | RMH News", story.title);
    let head = Head {
        title: title.clone(),
        description: Some(story.summary.clone())
            .filter(|summary| !summary.is_empty())
            .unwrap_or_else(|| "A timeline of related stories from RMH News.".to_owned()),
        path: format!("/news/stories/{slug}"),
        image: Some(Image { url: story.card.clone(), size: Some((1200, 630)), alt: None }),
        feed: Some((title, format!("/news/stories/{slug}/rss.xml"))),
        ..Head::default()
    };
    Some(drawn(story_view(story))?.with_head(head))
}

/// The follow button as a member sees it before the browser knows their answer; signed out, nothing
/// (`StoryFollowToggle.tsx`).
pub(super) fn follow_button(class: &'static str) -> impl IntoView {
    use_user().map(|_| {
        let base = Variant::Default.class(Size::Sm);
        view! {
            <button
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=format!("{base} {class}").trim_end().to_owned()
                type="button"
                aria-busy="true"
                disabled=true
                data-follow=""
            >
                {icon(Icon::Bell, "")}
                {use_t("news-stories").s("follow", "Follow")}
            </button>
        }
    })
}

fn story_view(story: Story) -> impl IntoView {
    let t = use_t("f-reading");
    let rss = use_t("news-stories").s("rss", "RSS feed");
    let empty = story.articles.is_empty();
    let entries = story
        .articles
        .into_iter()
        .enumerate()
        .map(|(at, entry)| {
            view! {
                <li class="relative">
                    <span
                        aria-hidden="true"
                        class="absolute -start-[1.95rem] top-2 size-3 rounded-full border-2 border-site-accent bg-site-bg"
                    ></span>
                    <time datetime=entry.date.clone() class="font-mono text-sm text-site-accent">
                        {entry.date.clone()}
                    </time>
                    <a href=format!("/news/{}", segment(&entry.slug)) class="row-hover mt-2 block py-3">
                        <Badge class="mb-2">{entry.category}</Badge>
                        <h2 class="text-lg font-semibold leading-snug text-site-text">{entry.title}</h2>
                        <p class="mt-2 line-clamp-3 text-sm leading-relaxed text-site-text-muted">
                            {(!entry.description.is_empty()).then_some(entry.description)}
                        </p>
                        {(at == 0)
                            .then(|| {
                                view! {
                                    <span class="mt-3 block text-xs font-semibold text-site-text-muted">
                                        {t.s("story-first", "Where the story starts")}
                                    </span>
                                }
                            })}
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <PageLayout
            title=story.title
            description=Some(story.summary).filter(|summary| !summary.is_empty()).unwrap_or_default()
            back_to="/news"
            back_label=t.s("back-to-news", "Back to News").to_owned()
        >
            <div class="pt-4 pb-12">
                <div class="mb-4 flex flex-wrap items-center gap-3">
                    {follow_button("")}
                    <a
                        href=format!("/news/stories/{}/rss.xml", segment(&story.slug))
                        class="t-meta text-site-text-muted underline"
                        type="application/rss+xml"
                    >
                        {rss}
                    </a>
                </div>
                {if empty {
                    view! { <EmptyState title=t.s("story-empty", "No published articles in this story yet") /> }
                        .into_any()
                } else {
                    view! {
                        <ol
                            class="relative space-y-[var(--site-section-gap)] border-s-2 border-site-border ps-6"
                            aria-label=t.s("story-timeline", "Story timeline")
                        >
                            {entries}
                        </ol>
                    }
                        .into_any()
                }}
            </div>
        </PageLayout>
    }
}
