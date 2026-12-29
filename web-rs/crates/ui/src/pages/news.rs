//! RMH News (`app/routes/_site/news/`).

use leptos::prelude::*;
use serde::Deserialize;

use super::news_picture::picture;
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, href, segment};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::islands::SearchField;
use crate::layout::{Waiting, early};
use crate::ui::{ButtonLink, EmptyState, RelativeTime};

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
    let front =
        if early() { Front { items: Vec::new(), total: 0, page: 1, page_size: 1 } } else { answers.found(0)? };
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

/// Each section's ink, as a hue of `sheets/news.css`. The front page's own is the press blue.
pub(super) const INK: u16 = 262;

pub(super) fn hue(category: &str) -> u16 {
    match category {
        "World" => 232,
        "Politics" => 305,
        "Business" => 165,
        "Technology" => 252,
        "AI" => 290,
        "Science" => 200,
        "Space" => 278,
        "Health" => 15,
        "Climate" => 145,
        "Gaming" => 330,
        "Entertainment" => 355,
        "Sports" => 45,
        _ => INK,
    }
}

/// A headline is set to its length, as a sub-editor fits one: the shorter, the larger.
pub(super) fn fit(title: &str) -> &'static str {
    match title.chars().count() {
        0..=36 => "np-head np-xl",
        37..=64 => "np-head np-l",
        65..=100 => "np-head np-m",
        _ => "np-head np-s",
    }
}

/// The mark's six petals as a printer's registration target.
pub(super) fn mark() -> impl IntoView {
    const PETAL: &str = r#"<ellipse cy="-4.6" rx="2.3" ry="3.8""#;
    let petals: String =
        [0, 60, 120, 180, 240, 300].map(|turn| format!(r#"{PETAL} transform="rotate({turn})"/>"#)).concat();
    let body = format!(
        r#"<path d="M-13 0H13M0-13V13" stroke="currentColor" stroke-width=".8"/><circle r="10.5" fill="none" stroke="currentColor" stroke-width=".8"/><g fill="currentColor">{petals}</g>"#
    );
    view! { <svg class="np-mark" viewBox="-13 -13 26 26" aria-hidden="true" inner_html=body></svg> }
}

/// The lead story over a ranking of four, then everything else in columns.
fn front_view(front: Front, search: &Search) -> impl IntoView + use<> {
    let t = use_t("c-news");
    let pages = front.total.div_ceil(front.page_size).max(1);
    let empty = front.items.is_empty();
    let lead = front.lead(search);
    let mut stories = front.items;
    let lead = lead.map(|at| stories.remove(at));
    let latest = if lead.is_some() { stories.split_off(BESIDE_LEAD) } else { std::mem::take(&mut stories) };
    let led = lead.is_some();

    let fold = |label: String, to: String, ink: u16, current: bool| {
        view! {
            <a href=to style=format!("--h:{ink}") aria-current=current.then_some("page")>
                {label}
            </a>
        }
    };
    let top = fold(t.s("tab-all", "Top stories").to_owned(), "/news".to_owned(), INK, search.category.is_none());
    let folds = categories(t)
        .into_iter()
        .map(|(id, name)| {
            let to = href("/news", &[("category", Some(id))]);
            fold(name.to_owned(), to, hue(id), search.category == Some(id))
        })
        .collect_view();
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
        _ if early() => view! {
            <Waiting height="28rem" />
            <Waiting count=6 class="np-briefs" height="16rem" />
        }
        .into_any(),
        Some(q) => view! {
            <EmptyState
                title=t.s("empty-search-title", "No headlines match")
                description=t.with(
                    "empty-search-body",
                    "Nothing in the last three weeks matches “{{q}}”. Try fewer or different words.",
                    &[("q", &q)],
                )
            />
        }
        .into_any(),
        None => view! {
            <EmptyState
                title=t.s("empty-title", "No headlines yet")
                description=t.s("empty-body", "New headlines arrive every 20 minutes. Check back shortly.")
            />
        }
        .into_any(),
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
            <nav aria-label=t.s("pages-label", "Pages") class="np-turn">
                {button(newer, t.s("newer", "Newer"))}
                <span class="t-meta">
                    {t.with("page-of", "Page {{page}} of {{total}}", &[("page", &front.page), ("total", &pages)])}
                </span>
                {button(older, t.s("older", "Older"))}
            </nav>
        }
    });
    let ink = search.category.map_or(INK, hue);
    view! {
        <div data-slot="site-main-column" class="np-page w-full min-w-0 pb-dock" style=format!("--np-h:{ink}")>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header class="np-mast">
                <h1 class="np-title">{mark()} {t.s("rmh-news-title", "RMH News")}</h1>
                {form}
            </header>
            <nav aria-label=t.s("categories-label", "News categories") class="np-folds">
                {top}
                {folds}
            </nav>
            {nothing}
            {lead.map(|lead| lead_view(lead, stories))}
            {(!latest.is_empty())
                .then(|| {
                    view! {
                        <section aria-labelledby=led.then_some("news-latest")>
                            {led
                                .then(|| {
                                    view! {
                                        <h2 id="news-latest" class="np-section">
                                            {t.s("latest", "Latest")}
                                        </h2>
                                    }
                                })}
                            <ul class=if led { "np-briefs" } else { "np-briefs np-results" }>
                                {rows(latest, if led { 3 } else { 4 })}
                            </ul>
                        </section>
                    }
                })}
            {turn}
            <p class="t-meta np-credit">
                {t.with(
                    "attribution",
                    "Headlines, excerpts and pictures belong to their publishers: {{publishers}}. Every story links to the original. Summaries are written by AI from the original article when you open it.",
                    &[("publishers", &PUBLISHERS)],
                )}
            </p>
        </div>
    }
}

fn lead_view(lead: Story, beside: Vec<Story>) -> impl IntoView {
    let t = use_t("c-news");
    view! {
        <section aria-label=t.s("top-stories-label", "Top stories") class="np-top">
            <a href=story_path(&lead.slug) class="np-field np-lead">
                {meta(&lead)}
                <h2 class=fit(&lead.title) dir="auto">
                    {lead.title.clone()}
                </h2>
                <div class="np-under">
                    {(!lead.description.is_empty())
                        .then(|| view! { <p class="np-stand" dir="auto">{lead.description.clone()}</p> })}
                    {framed(lead.image.clone(), "(min-width: 1024px) 38rem, 100vw", true)}
                </div>
                <span class="np-roller" aria-hidden="true"></span>
            </a>
            <ul class="np-ranks">{rows(beside, 1)}</ul>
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

/// Headlines. The sheet ranks them by where they stand: its first `wide` lie across a column, picture over words, and
/// the rest have a small one beside them.
pub(super) fn rows(stories: Vec<Story>, wide: usize) -> impl IntoView {
    stories.into_iter().enumerate().map(|(at, story)| row(story, at < wide)).collect_view()
}

fn row(story: Story, wide: bool) -> impl IntoView {
    let sizes = if wide { "(min-width: 640px) 26rem, 100vw" } else { "6rem" };
    let shown = has_picture(&story).then(|| framed(story.image.clone(), sizes, false));
    view! {
        <li class="np-item">
            <a href=story_path(&story.slug)>
                <div class="np-item__text">
                    {meta(&story)}
                    <h3 dir="auto">{story.title}</h3>
                    {(!story.description.is_empty())
                        .then(|| view! { <p class="np-excerpt line-clamp-2" dir="auto">{story.description}</p> })}
                </div>
                {shown}
            </a>
        </li>
    }
}

/// The frame holds the picture's place, and stays, empty, for one that does not load.
fn framed(src: Option<String>, sizes: &str, eager: bool) -> impl IntoView + use<> {
    let src = src.filter(|src| !src.is_empty());
    view! { <div class="np-pic">{src.map(|src| picture(src, String::new(), sizes, eager))}</div> }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headline_is_set_to_its_length() {
        let size = |n| fit(&"a".repeat(n));
        assert_eq!(
            [size(36), size(37), size(100), size(101)],
            ["np-head np-xl", "np-head np-l", "np-head np-m", "np-head np-s"]
        );
    }

    #[test]
    fn every_category_has_an_ink_of_its_own() {
        let names = categories(crate::i18n::Locale::ENGLISH.t("c-news"));
        let mut inks: Vec<_> = names.iter().map(|(id, _)| hue(id)).chain([INK]).collect();
        inks.sort_unstable();
        inks.dedup();
        assert_eq!(inks.len(), names.len() + 1);
    }
}
