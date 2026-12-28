//! RMH News (`app/routes/_site/news/`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, href, segment};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::islands::SearchField;
use crate::layout::PageLayout;
use crate::ui::{ButtonLink, EmptyState, PageTabs, RelativeTime, Tab};

/// How many headlines sit beside the lead story on the first page.
const BESIDE_LEAD: usize = 4;

/// The outlets, in the order they are credited (`NEWS_PUBLISHERS` in `lib/news-wire/sources.ts`).
const PUBLISHERS: &str = "BBC News, The Guardian, NPR, Al Jazeera, Ars Technica, The Verge, Engadget, TechCrunch, Wired, MIT Technology Review, NASA, ScienceDaily, The Conversation, Rock Paper Shotgun, ESPN, Variety";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Front {
    items: Vec<Story>,
    total: usize,
    page: usize,
    page_size: usize,
}

/// A headline, as every list of them shows it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Story {
    slug: String,
    title: String,
    description: String,
    category: String,
    image: Option<String>,
    source_publisher: String,
    published_at: String,
}

impl Front {
    /// The first page of an unsearched view opens with the newest story that has a picture.
    fn lead(&self, search: &Search) -> Option<usize> {
        let leads = self.page == 1 && search.q.is_none() && self.items.len() > BESIDE_LEAD + 1;
        self.items.iter().position(|story| leads && has_picture(story))
    }
}

/// The categories, with their names.
pub(super) fn categories(t: T) -> [(&'static str, &'static str); 12] {
    [
        ("World", t.s("cat-world", "World")),
        ("Politics", t.s("cat-politics", "Politics")),
        ("Business", t.s("cat-business", "Business")),
        ("Technology", t.s("cat-technology", "Technology")),
        ("AI", t.s("cat-ai", "AI")),
        ("Science", t.s("cat-science", "Science")),
        ("Space", t.s("cat-space", "Space")),
        ("Health", t.s("cat-health", "Health")),
        ("Climate", t.s("cat-climate", "Climate")),
        ("Gaming", t.s("cat-gaming", "Gaming")),
        ("Entertainment", t.s("cat-entertainment", "Entertainment")),
        ("Sports", t.s("cat-sports", "Sports")),
    ]
}

/// What the address asks for: a category there is, a search of at most 100 characters and a page from 2 to 50.
struct Search<'a> {
    category: Option<&'static str>,
    q: Option<&'a str>,
    page: Option<&'a str>,
}

impl<'a> Search<'a> {
    fn of(address: &'a Address) -> Self {
        let category = address.query("category");
        let names = categories(crate::i18n::Locale::ENGLISH.t("c-news"));
        Search {
            category: names.into_iter().map(|(id, _)| id).find(|id| Some(*id) == category),
            q: address.query("q").map(|q| q.char_indices().nth(100).map_or(q, |(end, _)| &q[..end])),
            page: address.query("page").filter(|page| page.parse().is_ok_and(|page: u8| (2..=50).contains(&page))),
        }
    }

    fn at(&self, path: &str, page: Option<&str>) -> String {
        href(path, &[("category", self.category), ("q", self.q), ("page", page)])
    }
}

pub fn front_asks(address: &Address) -> Vec<String> {
    let search = Search::of(address);
    vec![search.at("/api/news/front", search.page)]
}

pub fn front(address: &Address, answers: &Answers) -> Option<Drawn> {
    let front: Front = answers.found(0)?;
    let search = Search::of(address);
    let picture = front.lead(&search).and_then(|at| front.items[at].image.clone());
    let page = drawn(front_view(front, &search))?;
    let path = href("/news", &[("category", search.category)]);
    let (title, description) = match search.category {
        Some(category) => (
            format!("{category} | RMH News"),
            format!(
                "The latest {} headlines, gathered from public news feeds and updated every 20 minutes.",
                category.to_lowercase()
            ),
        ),
        None => {
            let (page, ..) = super::find("/news", None)?;
            (page.title.to_owned(), page.description.to_owned())
        }
    };
    Some(page.with_head(Head { title, description, path, picture, feed: Some(feed()), ..Head::default() }))
}

/// The lead story with four headlines beside it, when there is one; everything after is rows.
fn front_view(front: Front, search: &Search) -> impl IntoView + use<> {
    let t = use_t("c-news");
    let pages = front.total.div_ceil(front.page_size).max(1);
    let empty = front.items.is_empty();
    let lead = front.lead(search);
    let mut stories = front.items;
    let lead = lead.map(|at| stories.remove(at));
    let latest = if lead.is_some() { stories.split_off(BESIDE_LEAD) } else { std::mem::take(&mut stories) };
    let led = lead.is_some();

    let all = Tab {
        label: t.s("tab-all", "Top stories").to_owned(),
        to: "/news".to_owned(),
        current: search.category.is_none(),
    };
    let tabs: Vec<_> = std::iter::once(all)
        .chain(categories(t).into_iter().map(|(id, name)| Tab {
            label: name.to_owned(),
            to: href("/news", &[("category", Some(id))]),
            current: search.category == Some(id),
        }))
        .collect();
    let form = view! {
        <form role="search" action="/news" method="get">
            {search.category.map(|category| view! { <input type="hidden" name="category" value=category /> })}
            <SearchField
                name="q".to_owned()
                value=search.q.unwrap_or_default().to_owned()
                placeholder=t.s("search-headlines-placeholder", "Search headlines").to_owned()
                label=t.s("search-label", "Search headlines").to_owned()
            />
        </form>
    };
    let nothing = empty.then(|| match search.q {
        Some(q) => view! {
            <EmptyState
                title=t.s("empty-search-title", "No headlines match")
                description=t.with(
                    "empty-search-body",
                    "Nothing in the last three weeks matches “{{q}}”. Try fewer or different words.",
                    &[("q", &q)],
                )
            />
        },
        None => view! {
            <EmptyState
                title=t.s("empty-title", "No headlines yet")
                description=t.s("empty-body", "New headlines arrive every 20 minutes. Check back shortly.")
            />
        },
    });
    let page = |number: usize| search.at("/news", (number > 1).then(|| number.to_string()).as_deref());
    let turn = (pages > 1).then(|| {
        let newer = (front.page > 1).then(|| page(front.page - 1));
        let older = (front.page < pages).then(|| page(front.page + 1));
        let button = |to: Option<String>, label: &'static str| match to {
            Some(to) => view! { <ButtonLink to=to>{label}</ButtonLink> }.into_any(),
            None => view! { <span></span> }.into_any(),
        };
        view! {
            <nav
                aria-label=t.s("pages-label", "Pages")
                class="flex items-center justify-between gap-4 border-t border-(--lq-rule) py-4"
            >
                {button(newer, t.s("newer", "Newer"))}
                <span class="t-meta">
                    {t.with("page-of", "Page {{page}} of {{total}}", &[("page", &front.page), ("total", &pages)])}
                </span>
                {button(older, t.s("older", "Older"))}
            </nav>
        }
    });
    view! {
        <PageLayout title=t.s("rmh-news-title", "RMH News")>
            <PageTabs
                label=t.s("categories-label", "News categories")
                tabs=tabs
                search=form.into_any()
            />
            {nothing}
            {lead.map(|lead| lead_view(lead, stories))}
            {(!latest.is_empty())
                .then(|| {
                    view! {
                        <section aria-labelledby=led.then_some("news-latest") class=led.then_some("pt-6")>
                            {led
                                .then(|| {
                                    view! {
                                        <h2 id="news-latest" class="t-heading">
                                            {t.s("latest", "Latest")}
                                        </h2>
                                    }
                                })}
                            <ul>{latest.into_iter().map(|story| row(story, false)).collect_view()}</ul>
                        </section>
                    }
                })}
            {turn}
            <p class="t-meta border-t border-(--lq-rule) pt-4 pb-8">
                {t.with(
                    "attribution",
                    "Headlines, excerpts and pictures belong to their publishers: {{publishers}}. Every story links to the original. Summaries are written by AI from the original article when you open it.",
                    &[("publishers", &PUBLISHERS)],
                )}
            </p>
        </PageLayout>
    }
}

fn lead_view(lead: Story, beside: Vec<Story>) -> impl IntoView {
    let t = use_t("c-news");
    // Side by side only where the column is wide enough for both: a container query, since the shell's margin takes
    // room a viewport breakpoint would count.
    view! {
        <section aria-label=t.s("top-stories-label", "Top stories") class="@container">
            <div class="border-b border-(--lq-rule) pb-6 @3xl:grid @3xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] @3xl:gap-6">
                <a href=story_path(&lead.slug) class="group block space-y-3 pt-4 pb-6 @3xl:pb-0">
                    {picture(lead.image.clone(), "aspect-[16/9] w-full", true)} {meta(&lead)}
                    <h2 class="t-heading text-site-text group-hover:underline">{lead.title}</h2>
                    {(!lead.description.is_empty())
                        .then(|| view! { <p class="t-post text-site-text-muted">{lead.description}</p> })}
                </a>
                <ul class="border-t border-(--lq-rule) @3xl:border-t-0 @3xl:border-s @3xl:ps-6">
                    {beside.into_iter().map(|story| row(story, true)).collect_view()}
                </ul>
            </div>
        </section>
    }
}

pub(super) fn feed() -> (String, String) {
    ("RMH News".to_owned(), "/news/rss.xml".to_owned())
}

fn story_path(slug: &str) -> String {
    format!("/news/{}", segment(slug))
}

fn has_picture(story: &Story) -> bool {
    story.image.as_deref().is_some_and(|image| !image.is_empty())
}

/// One headline as a row. `compact` leaves the excerpt out.
pub(super) fn row(story: Story, compact: bool) -> impl IntoView {
    let size = if compact {
        "shrink-0 aspect-square w-16 rounded-[calc(var(--lq-media-radius,20px)*0.7)]"
    } else {
        "shrink-0 aspect-[4/3] w-24 sm:w-36"
    };
    let picture = has_picture(&story).then(|| picture(story.image.clone(), size, false));
    view! {
        <li class="border-b border-(--lq-rule) last:border-b-0">
            <a href=story_path(&story.slug) class="group flex items-start gap-4 py-4">
                <div class="min-w-0 flex-1 space-y-1">
                    {meta(&story)} <h3 class="t-heading text-site-text group-hover:underline">{story.title}</h3>
                    {(!compact && !story.description.is_empty())
                        .then(|| view! { <p class="t-body line-clamp-2 text-site-text-muted">{story.description}</p> })}
                </div>
                {picture}
            </a>
        </li>
    }
}

/// The outlet's own picture, linked and not copied. One that does not load leaves its empty frame.
fn picture(src: Option<String>, class: &'static str, eager: bool) -> impl IntoView {
    let rounded = if class.contains("rounded-") { "" } else { "rounded-(--lq-media-radius) " };
    view! {
        <div class=format!("overflow-hidden {rounded}bg-(--lq-pool-2) {class}")>
            {src
                .filter(|src| !src.is_empty())
                .map(|src| {
                    view! {
                        <img
                            src=src
                            alt=""
                            loading=if eager { "eager" } else { "lazy" }
                            decoding="async"
                            referrerpolicy="no-referrer"
                            class="block h-full w-full object-cover"
                        />
                    }
                })}
        </div>
    }
}

/// "Science · BBC News · 2h".
fn meta(story: &Story) -> impl IntoView + use<> {
    byline(&story.category, &story.source_publisher, &story.published_at)
}

pub(super) fn category_name(category: &str) -> String {
    let named = categories(use_t("c-news")).into_iter().find(|(id, _)| *id == category);
    named.map_or_else(|| category.to_owned(), |(_, name)| name.to_owned())
}

pub(super) fn byline(category: &str, publisher: &str, published_at: &str) -> impl IntoView + use<> {
    let category = category_name(category);
    let parts = [
        (!category.is_empty()).then(|| view! { <span>{category}</span> }.into_any()),
        (!publisher.is_empty()).then(|| view! { <span>{publisher.to_owned()}</span> }.into_any()),
        Moment::read(published_at).map(|at| view! { <RelativeTime at=at /> }.into_any()),
    ];
    let parts = parts.into_iter().flatten().enumerate();
    view! {
        <p class="t-meta flex flex-wrap items-center gap-x-1.5">
            {parts
                .map(|(index, part)| {
                    view! {
                        <span class="inline-flex items-center gap-x-1.5">
                            {(index > 0).then(|| view! { <span aria-hidden="true">"·"</span> })} {part}
                        </span>
                    }
                })
                .collect_view()}
        </p>
    }
}
