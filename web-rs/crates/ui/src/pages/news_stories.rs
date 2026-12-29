//! The news stories and one story's timeline (`components/reading/StoriesIndex.tsx`, `StoryTimeline.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::news::{INK, fit, hue, mark};
use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, href, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::Badge;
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
    image: Option<String>,
}

/// A story's dates are days (`2026-12-28`), now and then whole moments.
fn day_of(date: &str) -> Option<Moment> {
    Moment::read(date).or_else(|| Moment::read(&[date, "T00:00:00Z"].concat()))
}

/// Whole days from one day to a later one.
fn days_between(from: &str, to: &str) -> usize {
    match (day_of(from), day_of(to)) {
        (Some(from), Some(to)) => ((to.ms() - from.ms()) / 86_400_000).max(0) as usize,
        _ => 0,
    }
}

/// A day set large, with its year under it. One that cannot be read is written as it came.
fn date(raw: String) -> impl IntoView {
    let day = day_of(&raw).map_or_else(|| raw.clone(), |at| at.day(Day::Short));
    let year = raw.get(..4).map(str::to_owned);
    view! {
        <time datetime=raw class="np-date">
            <b>{day}</b>
            <span>{year}</span>
        </time>
    }
}

/// One dot for each article, so that how much was written is seen before it is read.
fn beads(count: usize) -> impl IntoView {
    view! {
        <span class="np-beads" aria-hidden="true">
            {(0..count.min(24)).map(|_| view! { <i></i> }).collect_view()}
        </span>
    }
}

fn story_row(story: Row, class: &'static str) -> impl IntoView {
    let t = use_t("news-stories");
    view! {
        <li class=class>
            <a href=format!("/news/stories/{}", segment(&story.slug))>
                {date(story.latest)}
                <div class="min-w-0">
                    <h2 class=fit(&story.title) dir="auto">
                        {story.title.clone()}
                    </h2>
                    {(!story.summary.is_empty())
                        .then(|| view! { <p class="np-stand line-clamp-2" dir="auto">{story.summary}</p> })}
                    <p class="np-count">
                        {beads(story.count)}
                        <span class="t-meta">
                            {t.count("story-count", "{{count}} article", "{{count}} articles", story.count)}
                        </span>
                    </p>
                </div>
            </a>
        </li>
    }
}

pub fn index_asks(_: &Address) -> Vec<String> {
    vec!["/api/news/stories".to_owned()]
}

pub fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(index_view(answers.found(0)?))
}

pub fn more_asks(address: &Address) -> Vec<String> {
    vec![href("/api/news/stories", &[("cursor", address.query("cursor"))])]
}

/// The rows "More stories" adds, and where the ones after them start.
pub fn more(_: &Address, answers: &Answers) -> Option<Drawn> {
    let index: Index = answers.found(0)?;
    let rows = index.stories.into_iter().map(|story| story_row(story, "arrive")).collect_view();
    let next = index.next_cursor.map(|cursor| view! { <li hidden data-next=cursor></li> });
    drawn(view! {
        {rows}
        {next}
    })
}

fn index_view(index: Index) -> impl IntoView {
    let t = use_t("news-stories");
    let empty = index.stories.is_empty();
    let rows = index
        .stories
        .into_iter()
        .enumerate()
        .map(|(at, story)| story_row(story, if at == 0 { "np-field np-first" } else { "" }))
        .collect_view();
    view! {
        <div data-slot="site-main-column" class="np-page np-index w-full min-w-0 pb-dock" style=format!("--np-h:{INK}")>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header class="np-mast np-mast--in">
                <a class="np-back" href="/news">
                    {icon(Icon::ArrowLeft, "size-4")}
                    {t.s("back-to-news", "Back to News")}
                </a>
                <h1 class="np-title">{mark()} {t.s("title", "Stories")}</h1>
                <p class="np-dek">
                    {t.s("description", "Running stories from RMH News: related articles kept together on one dated timeline.")}
                </p>
            </header>
            <div class="pb-12">
                {if empty {
                    view! { <EmptyState title=t.s("empty", "No stories yet") /> }.into_any()
                } else {
                    view! {
                        <ul class="np-stories" aria-label=t.s("list-label", "Stories, newest activity first")>
                            {rows}
                        </ul>
                    }
                        .into_any()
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
        </div>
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

/// The days that have coverage, oldest first, each with how many articles it has.
fn days(articles: &[Entry]) -> Vec<(&str, usize)> {
    let mut days: Vec<(&str, usize)> = Vec::new();
    for entry in articles {
        match days.last_mut() {
            Some((date, count)) if *date == entry.date => *count += 1,
            _ => days.push((&entry.date, 1)),
        }
    }
    days
}

fn story_view(story: Story) -> impl IntoView {
    let t = use_t("f-reading");
    let words = use_t("news-stories");
    let rss = words.s("rss", "RSS feed");
    let empty = story.articles.is_empty();
    // The shape of the story: a column of dots for each day, and a way to that day.
    let shape = days(&story.articles)
        .into_iter()
        .map(|(date, count)| {
            let day = day_of(date).map_or_else(|| date.to_owned(), |at| at.day(Day::Short));
            let said = words.count("story-count", "{{count}} article", "{{count}} articles", count);
            view! {
                <a href=format!("#day-{date}") aria-label=format!("{day}, {said}")>
                    {beads(count.min(12))}
                    <span aria-hidden="true">{day.clone()}</span>
                </a>
            }
        })
        .collect_view();
    let mut before: Option<String> = None;
    let entries = story
        .articles
        .into_iter()
        .enumerate()
        .map(|(at, entry)| {
            let opens = before.as_deref() != Some(entry.date.as_str());
            let gap = before.as_deref().filter(|_| opens).map(|from| days_between(from, &entry.date));
            before = Some(entry.date.clone());
            let later = gap.filter(|days| *days > 0).map(|days| {
                view! {
                    <p class="np-gap">
                        {words.count("days-later", "{{count}} day later", "{{count}} days later", days)}
                    </p>
                }
            });
            let shot = entry.image.filter(|src| !src.is_empty()).map(|src| {
                view! {
                    <div class="np-pic">
                        <img src=src alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" />
                    </div>
                }
            });
            let ink = hue(&entry.category);
            view! {
                <li
                    id=opens.then(|| ["day-", &entry.date].concat())
                    class=if opens { "np-opens" } else { "" }
                    style=format!("--h:{ink}")
                >
                    {later}
                    {date(entry.date.clone())}
                    <a href=format!("/news/{}", segment(&entry.slug))>
                        <div class="min-w-0">
                            <Badge class="mb-2">{entry.category}</Badge>
                            <h2 dir="auto">{entry.title}</h2>
                            <p class="np-excerpt line-clamp-3" dir="auto">
                                {(!entry.description.is_empty()).then_some(entry.description)}
                            </p>
                            {(at == 0)
                                .then(|| {
                                    view! {
                                        <span class="np-origin">{t.s("story-first", "Where the story starts")}</span>
                                    }
                                })}
                        </div>
                        {shot}
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <div data-slot="site-main-column" class="np-page np-story w-full min-w-0 pb-dock" style=format!("--np-h:{INK}")>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header class="np-field np-open">
                <a class="np-back" href="/news">
                    {icon(Icon::ArrowLeft, "size-4")}
                    {t.s("back-to-news", "Back to News")}
                </a>
                <h1 class=fit(&story.title) dir="auto">
                    {story.title.clone()}
                </h1>
                {(!story.summary.is_empty())
                    .then(|| view! { <p class="np-stand" dir="auto">{story.summary}</p> })}
                <div class="np-meta">
                    {follow_button("")}
                    <a
                        href=format!("/news/stories/{}/rss.xml", segment(&story.slug))
                        class="np-rss"
                        type="application/rss+xml"
                    >
                        {rss}
                    </a>
                </div>
                {(!empty)
                    .then(|| {
                        view! {
                            <nav class="np-days" aria-label=words.s("days-label", "Jump to a day")>
                                {shape}
                            </nav>
                        }
                    })}
                <span class="np-roller" aria-hidden="true"></span>
            </header>
            <div class="pb-12">
                {if empty {
                    view! { <EmptyState title=t.s("story-empty", "No published articles in this story yet") /> }
                        .into_any()
                } else {
                    view! {
                        <ol class="np-line" aria-label=t.s("story-timeline", "Story timeline")>
                            {entries}
                        </ol>
                    }
                        .into_any()
                }}
            </div>
        </div>
    }
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;

    #[test]
    fn the_time_between_coverage_is_counted_in_days() {
        assert_eq!(days_between("2026-12-28", "2027-01-02"), 5);
        assert_eq!(days_between("2026-12-28", "2026-12-28T23:00:00.000Z"), 0);
        assert_eq!(days_between("soon", "2026-12-28"), 0);
    }

    #[test]
    fn articles_of_one_day_stand_together() {
        let entry = |date: &str| Entry {
            slug: String::new(),
            title: String::new(),
            date: date.to_owned(),
            description: String::new(),
            category: String::new(),
            image: None,
        };
        let articles = [entry("2026-12-27"), entry("2026-12-28"), entry("2026-12-28")];
        assert_eq!(days(&articles), [("2026-12-27", 1), ("2026-12-28", 2)]);
    }
}
