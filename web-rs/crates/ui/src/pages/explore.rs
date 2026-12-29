//! `/explore?q=` (`app/routes/_site/explore.tsx`, `ExploreColumn.tsx`, `SearchHitRow.tsx`, `SavedSearches.tsx`,
//! `ExploreAsk.tsx`): what a query found, plotted on a chart and listed beside it. Without a query the page is React's:
//! its nebula and hub sections. `browser/explore.rs` searches as the reader types and keeps the saved searches.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn, explore_map};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{EmptyState, PageTabs, Tab};
use crate::viewer::use_user;

/// The views of the strip (`explore-tabs.ts`), each with what a query searches in it (`explore-search.ts`).
const VIEWS: [(&str, &str); 10] = [
    ("top", "top"),
    ("games", "games"),
    ("apps", "apps"),
    ("people", "people"),
    ("communities", ""),
    ("tags", ""),
    ("library", "library"),
    ("writing", "blog"),
    ("posts", "posts"),
    ("sections", ""),
];

fn query(address: &Address) -> &str {
    address.query("q").map(str::trim).unwrap_or_default()
}

/// The view asked for, where it can answer a query, else the overview, and the search's tab.
fn view_of(address: &Address) -> (&'static str, &'static str) {
    let asked = address.query("section").or_else(|| address.query("tab")).unwrap_or_default();
    let asked = match asked {
        "places" => "games",
        "builds" => "apps",
        "blog" => "writing",
        other => other,
    };
    VIEWS.into_iter().find(|(view, search)| *view == asked && !search.is_empty()).unwrap_or(VIEWS[0])
}

/// The view the address names, whether or not it can answer a query.
fn named(address: &Address) -> &'static str {
    let asked = address.query("section").or_else(|| address.query("tab")).unwrap_or_default();
    let asked = match asked {
        "places" => "games",
        "builds" => "apps",
        "blog" => "writing",
        other => other,
    };
    VIEWS.into_iter().find(|(view, _)| *view == asked).unwrap_or(VIEWS[0]).0
}

pub fn asks(address: &Address) -> Vec<String> {
    let q = query(address);
    if q.chars().count() < 2 {
        return explore_map::asks(named(address));
    }
    let q: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    // The second, wider pass is the browser's to ask for, once the first is on screen.
    let assist = if address.query("assist") == Some("1") { "&assist=1" } else { "" };
    vec![["/api/search?q=", &q, "&tab=", view_of(address).1, assist].concat()]
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/search/saved".to_owned()]
}

#[derive(Deserialize, Default)]
struct Found {
    top: Vec<Hit>,
    groups: std::collections::HashMap<String, Vec<Hit>>,
    meta: Meta,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Meta {
    confidence: String,
    total: usize,
    suggestion: Option<String>,
    expanded_with: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Hit {
    kind: String,
    title: String,
    subtitle: Option<String>,
    snippet: Option<String>,
    href: String,
    score: f64,
    confidence: String,
}

#[derive(Deserialize)]
struct Saved {
    saved: Vec<Search>,
}

#[derive(Deserialize)]
struct Search {
    id: String,
    query: String,
    alerts: bool,
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let q = query(address);
    let searching = q.chars().count() >= 2;
    let asked = asks(address).len();
    let member = use_user().is_some();
    let saved = (member && !early()).then(|| answers.found::<Saved>(asked)).flatten().map(|s| s.saved);
    let (view, body) = if searching {
        let found = match early() {
            true => None,
            false => Some(answers.found::<Found>(0)?),
        };
        let view = view_of(address).0;
        let ask = member.then(|| ask(use_t("feed"), q));
        let results = match found {
            Some(found) => results(q.to_owned(), view, found).into_any(),
            None => view! { <div data-results><Waiting count=6 class="ex-hits" height="4.5rem" /></div> }.into_any(),
        };
        (view, view! { {ask} {results} }.into_any())
    } else {
        let view = named(address);
        // Everything that was asked for comes before what the page's data adds after it.
        let extra = asked + usize::from(member);
        (view, explore_map::landing(view, answers, extra)?)
    };
    let head = Head { title: "Explore | RMH Studios".to_owned(), path: "/explore".to_owned(), ..Head::default() };
    drawn(shell(q.to_owned(), view, body, saved)).map(|page| page.with_head(head))
}

/// The results alone, for the browser to put in the page's place as the reader types.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let q = query(address);
    if q.chars().count() < 2 {
        return None;
    }
    let found: Found = answers.found(0)?;
    drawn(results(q.to_owned(), view_of(address).0, found))
}

pub(super) fn view_label(view: &str) -> &'static str {
    let t = use_t("site");
    match view {
        "games" => t.s("explore-index-games", "Games"),
        "apps" => t.s("explore-index-apps", "Apps"),
        "people" => t.s("explore-index-people", "People"),
        "communities" => t.s("explore-index-communities", "Communities"),
        "tags" => t.s("explore-index-tags", "Trending"),
        "library" => t.s("explore-index-library", "Library"),
        "writing" => t.s("explore-index-writing", "Writing"),
        "posts" => t.s("explore-index-posts", "Posts"),
        "sections" => use_t("feed").s("tab-everything", "Everything"),
        _ => t.s("explore-overview", "Overview"),
    }
}

/// The address of a view, keeping the query where the view can answer it.
pub(super) fn href(view: &str, search: &str, q: &str) -> String {
    let mut out = url::form_urlencoded::Serializer::new(String::new());
    if !search.is_empty() {
        out.append_pair("q", q);
    }
    if view != "top" {
        out.append_pair("tab", view);
    }
    match out.finish() {
        query if query.is_empty() => "/explore".to_owned(),
        query => ["/explore?", &query].concat(),
    }
}

fn shell(q: String, view: &'static str, body: AnyView, saved: Option<Vec<Search>>) -> impl IntoView {
    let t = use_t("feed");
    let site = use_t("site");
    let member = use_user().is_some();
    // With nothing typed and nothing saved there is no panel.
    let saved = saved.filter(|saved| !saved.is_empty() || !q.is_empty());
    let tabs = VIEWS
        .into_iter()
        .map(|(id, search)| Tab { label: view_label(id).to_owned(), to: href(id, search, &q), current: id == view })
        .collect();
    let field = t.s("search-placeholder-column", "Search people, posts, games…");
    view! {
        <div data-slot="site-main-column" class="ex-page explore-column w-full min-w-0 pb-dock" data-explore data-view=view>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="ex-head page-heading">
                <h1 class="ex-title">{site.s("explore-title", "Explore")}</h1>
            </header>
            <div class="page-controls">
                <form class="ex-search" role="search" action=localized("/explore")>
                    <div class="relative min-w-0 flex-1" data-slot="search-field">
                        {icon(
                            Icon::Search,
                            "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
                        )}
                        <input
                            type="search"
                            name="q"
                            autocomplete="off"
                            class="h-12 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-3 text-base text-site-text placeholder:text-site-text-muted"
                            placeholder=field
                            aria-label=t.s("search-input-aria-label", "Search people, posts, builds, and blog")
                            value=q.clone()
                        />
                    </div>
                    {(view != "top").then(|| view! { <input type="hidden" name="tab" value=view /> })}
                    {member
                        .then(|| {
                            let feeds = site.s("explore-feeds", "Your feeds");
                            view! {
                                <a
                                    data-slot="button"
                                    data-variant="default"
                                    data-size="icon-sm"
                                    class=Variant::Default.class(Size::IconSm)
                                    href=localized("/feeds")
                                    aria-label=feeds
                                    title=feeds
                                >
                                    {icon(Icon::Rss, "h-4 w-4")}
                                </a>
                            }
                        })}
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="icon-sm"
                        class=Variant::Default.class(Size::IconSm)
                        data-act="surprise"
                        aria-label=use_t("f-discovery").s("surprise-label", "Surprise me")
                        title=use_t("f-discovery").s("surprise-label", "Surprise me")
                    >
                        {icon(Icon::Shuffle, "h-4 w-4")}
                    </button>
                </form>
                <div class="ex-tabs">
                    <PageTabs label=site.s("explore-views-label", "Explore views") tabs=tabs />
                </div>
            </div>
            <div class="ex-body">
                <div class="ex-main">{body}</div>
                {saved.map(|saved| saved_panel(&q, saved))}
            </div>
        </div>
    }
}

/// `AskAboutQuery`.
fn ask(t: T, q: &str) -> AnyView {
    let words = t.with("ask-ai-about", "Ask AI about “{{query}}”", &[("query", &["\u{2068}", q, "\u{2069}"].concat())]);
    view! {
        <div
            class="ex-ask"
            data-ask=q.to_owned()
            data-say-label=t.s("ai-answer", "AI answer")
            data-say-working=t.s("ai-thinking", "Reading the results…")
            data-say-failed=t.s("ai-error", "Could not generate an answer. Try again.")
            data-say-retry=t.s("retry", "Try again")
            data-say-based=t.s("ai-based-on_other", "Based on {{count}} results below")
        >
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                data-act="ask"
            >
                <span class="truncate" dir="auto">{words.into_owned()}</span>
            </button>
        </div>
    }
    .into_any()
}

fn kind_label(kind: &str) -> &'static str {
    let t = use_t("feed");
    match kind {
        "person" => t.s("kind-person", "Person"),
        "post" => t.s("kind-post", "Post"),
        "build" => t.s("kind-build", "Build"),
        "blog" => t.s("kind-blog", "Blog"),
        "news" => t.s("kind-news", "News"),
        "library" => t.s("kind-library", "Book"),
        "game" => t.s("kind-game", "Game"),
        "app" => t.s("kind-app", "App"),
        _ => t.s("kind-page", "Page"),
    }
}

fn kind_heading(kind: &str) -> &'static str {
    let t = use_t("feed");
    match kind {
        "person" => t.s("tab-people", "People"),
        "post" => t.s("tab-posts", "Posts"),
        "build" => t.s("tab-builds", "Builds"),
        "blog" => t.s("tab-blog", "Blog"),
        "news" => t.s("heading-news", "News"),
        "library" => t.s("heading-library", "Library"),
        "game" => t.s("heading-games", "Games"),
        "app" => t.s("heading-apps", "Apps"),
        _ => t.s("heading-pages", "Pages"),
    }
}

/// The kinds a tab lists, in order (`SEARCH_TAB_KINDS`).
fn kinds(view: &str) -> &'static [&'static str] {
    match view {
        "games" => &["game"],
        "apps" => &["app", "build"],
        "people" => &["person"],
        "library" => &["library"],
        "writing" => &["blog", "news"],
        "posts" => &["post"],
        _ => &[],
    }
}

/// Where the hit at `index` sits on the chart: the surer it is, the nearer the middle, each a golden angle on.
fn seat(index: usize, score: f64) -> (f64, f64) {
    let angle = index as f64 * 2.399_963 - 1.2;
    let out = 34.0 + (1.0 - score.clamp(0.0, 1.0)) * 140.0 + (index % 3) as f64 * 6.0;
    let round = |n: f64| (n * 10.0).round() / 10.0;
    (round(200.0 + out * angle.cos()), round(200.0 + out * angle.sin()))
}

fn chart(hits: &[&Hit]) -> AnyView {
    let mut svg = String::from(
        r#"<svg viewBox="0 0 400 400" focusable="false"><g class="ex-grid"><circle cx="200" cy="200" r="60"/><circle cx="200" cy="200" r="125"/><circle cx="200" cy="200" r="190"/><path d="M200 4v392M4 200h392M62 62l276 276M338 62 62 338"/></g><circle class="ex-ember" cx="200" cy="200" r="7"/>"#,
    );
    for (index, hit) in hits.iter().take(24).enumerate() {
        let (x, y) = seat(index, hit.score);
        let n = (index + 1).to_string();
        let (x, y) = (x.to_string(), y.to_string());
        for part in [
            r##"<a href="#ex-"##,
            &n,
            r#"" tabindex="-1"><path class="ex-thread" d="M200 200L"#,
            &x,
            " ",
            &y,
            r#""/><circle class="ex-star" cx=""#,
            &x,
            r#"" cy=""#,
            &y,
            r#"" r="13"/><text x=""#,
            &x,
            r#"" y=""#,
            &y,
            r#"" dy=".35em">"#,
            &n,
            "</text></a>",
        ] {
            svg.push_str(part);
        }
    }
    svg.push_str("</svg>");
    view! { <div class="ex-chart" aria-hidden="true" inner_html=svg></div> }.into_any()
}

fn row(number: usize, hit: &Hit, show_kind: bool) -> AnyView {
    let external = hit.href.starts_with("http://") || hit.href.starts_with("https://");
    let to = if external { hit.href.clone() } else { localized(&hit.href) };
    let line = |class: &'static str, text: &Option<String>| {
        text.clone().filter(|t| !t.is_empty()).map(|text| view! { <span class=class><bdi>{text}</bdi></span> })
    };
    view! {
        <li id=["ex-", &number.to_string()].concat()>
            <a href=to target=external.then_some("_blank") rel=external.then_some("noopener noreferrer")>
                <span class="ex-n" aria-hidden="true">{number}</span>
                <span class="ex-hit">
                    <span class="ex-name">
                        <bdi>{hit.title.clone()}</bdi>
                        {show_kind.then(|| view! { <span class="ex-kind">{kind_label(&hit.kind)}</span> })}
                    </span>
                    {line("ex-sub", &hit.subtitle)}
                    {line("ex-snippet", &hit.snippet)}
                </span>
            </a>
        </li>
    }
    .into_any()
}

fn results(q: String, view: &'static str, found: Found) -> impl IntoView {
    let t = use_t("feed");
    let member = use_user().is_some();
    // The overview is one list by score, its doubtful tail named as such; a tab is its kinds in turn.
    let sections: Vec<(Option<&str>, Vec<&Hit>)> = if view == "top" {
        let (weak, strong): (Vec<&Hit>, Vec<&Hit>) = found.top.iter().partition(|hit| hit.confidence == "low");
        vec![(None, strong), (Some(t.s("search-less-certain", "Less certain matches")), weak)]
    } else {
        kinds(view)
            .iter()
            .map(|kind| (Some(kind_heading(kind)), found.groups.get(*kind).into_iter().flatten().collect()))
            .collect()
    };
    let sections: Vec<_> = sections.into_iter().filter(|(_, hits)| !hits.is_empty()).collect();
    // A single kind is already named by its tab.
    let many = view == "top" || sections.len() > 1;
    let all: Vec<&Hit> = sections.iter().flat_map(|(_, hits)| hits.iter().copied()).collect();
    let weak = (found.meta.confidence == "low" || found.meta.total < 3) && found.meta.expanded_with.is_none();
    let body = if all.is_empty() {
        let words = t.with("no-results", "No results for \"{{query}}\".", &[("query", &q)]).into_owned();
        view! { <div class="ex-none">{chart(&[])} <EmptyState description=words /></div> }.into_any()
    } else {
        let mut number = 0;
        let lists = sections
            .iter()
            .map(|(heading, hits)| {
                let rows = hits
                    .iter()
                    .map(|hit| {
                        number += 1;
                        row(number, hit, view == "top" || many)
                    })
                    .collect_view();
                view! {
                    {heading.filter(|_| many).map(|heading| view! { <h2 class="t-label">{heading}</h2> })}
                    <ol class="ex-hits">{rows}</ol>
                }
            })
            .collect_view();
        view! { <div class="ex-plot">{chart(&all)} <div class="ex-lists">{lists}</div></div> }.into_any()
    };
    view! {
        <div data-results data-weak=(weak && member).then_some("")>
            {(!member)
                .then(|| {
                    view! {
                        <p class="ex-note">
                            {t.s("search-signed-out-scope", "Showing games, apps and pages.")}
                            " "
                            <a class="underline" href=localized("/login?callbackURL=%2Fexplore")>
                                {t.s("search-signed-out-cta", "Sign in to search people and posts")}
                            </a>
                        </p>
                    }
                })}
            {found
                .meta
                .suggestion
                .map(|word| {
                    let to = localized(&href(view, view, &word));
                    view! {
                        <p class="ex-note">
                            {t.s("search-did-you-mean", "Did you mean")} " "
                            <a class="underline" href=to>
                                <bdi>{word}</bdi>
                            </a>
                        </p>
                    }
                })}
            {body}
        </div>
    }
}

/// `SavedSearches`, for a member.
fn saved_panel(q: &str, saved: Vec<Search>) -> AnyView {
    let t = use_t("search");
    let known = saved.iter().any(|s| s.query == q);
    let row = |id: String, query: String, alerts: bool| {
        let label = if alerts { t.s("alerts-on", "Alerts on") } else { t.s("alerts-off", "Alerts off") };
        let remove = t.s("remove", "Remove");
        let to =
            [localized("/explore"), "?q=".into(), url::form_urlencoded::byte_serialize(query.as_bytes()).collect()]
                .concat();
        view! {
            <li data-id=id>
                <a class="truncate" href=to><bdi>{query}</bdi></a>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-act="alert"
                    aria-pressed=alerts.to_string()
                    aria-label=label
                    title=label
                >
                    {icon(Icon::Bell, "h-4 w-4")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-act="forget"
                    aria-label=remove
                    title=remove
                >
                    {icon(Icon::X, "h-4 w-4")}
                </button>
            </li>
        }
    };
    let rows = saved.into_iter().map(|s| row(s.id, s.query, s.alerts)).collect_view();
    let operators = ["from:@user", "has:media", "type:post", "before:2026-01-01", "after:2025-01-01"]
        .map(|op| {
            let label = t.with("operator-copy", "Copy {{operator}}", &[("operator", &op)]).into_owned();
            view! {
                <button type="button" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm) data-act="copy" data-op=op aria-label=label>
                    <bdi>{op}</bdi>
                </button>
            }
        })
        .collect_view();
    view! {
        <aside
            class="ex-saved"
            data-saved=q.to_owned()
            data-say-saved=t.s("saved", "Search saved")
            data-say-failed=t.s("error", "Couldn't save the search")
            data-say-copied=t.s("operator-copied", "Copied {{operator}}")
            data-say-on=t.s("alerts-on", "Alerts on")
            data-say-off=t.s("alerts-off", "Alerts off")
        >
            <h2 class="t-label">{icon(Icon::Bookmark, "h-4 w-4")} {t.s("saved-searches", "Saved searches")}</h2>
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                data-act="save"
                hidden=known
            >
                {icon(Icon::BookmarkPlus, "h-4 w-4")}
                " "
                {t.s("save", "Save")}
            </button>
            <ul>{rows}</ul>
            // A row for the browser to fill when a search is saved.
            <template>{row(String::new(), String::new(), false)}</template>
            <details>
                <summary>{t.s("operators", "Operators")}</summary>
                {operators}
            </details>
        </aside>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::{href, seat};

    #[test]
    fn a_surer_hit_sits_nearer_the_middle() {
        let out = |(x, y): (f64, f64)| (x - 200.0).hypot(y - 200.0);
        assert!(out(seat(0, 1.0)) < out(seat(0, 0.2)));
    }

    #[test]
    fn a_view_that_cannot_search_leaves_the_query_behind() {
        assert_eq!(href("tags", "", "cat"), "/explore?tab=tags");
        assert_eq!(href("top", "top", "a b"), "/explore?q=a+b");
    }
}
