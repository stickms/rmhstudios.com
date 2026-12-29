//! Explore with nothing typed (`ExploreColumn`, `ExploreSections`, `ExploreNebula`, `ExploreIndex`): the nebula's
//! stage, a section per hub, "Ask the feed", and the `~` modal's copy of the index. The nebula is painted by the
//! project's own TypeScript (`components/explore/nebula/widget.ts`); the server draws its links, which stand without
//! it.

use std::collections::HashSet;
use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::explore::{href, view_label};
use super::sections::SectionsList;
use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{Badges, EmptyState, Post, PostCard};
use crate::viewer::use_user;

/// The hubs, in the order of the strip.
const HUBS: [&str; 8] = ["games", "apps", "people", "communities", "tags", "library", "writing", "posts"];
/// How many of a hub's rows the overview shows.
const SAMPLE: usize = 6;
const SAMPLE_POSTS: usize = 4;

pub fn asks(view: &str) -> Vec<String> {
    let mut asks = match view {
        "sections" => return Vec::new(),
        _ => vec!["/api/explore/map".to_owned(), "/api/explore".to_owned()],
    };
    if view == "people" {
        asks.push("/api/tips/leaderboard?range=week".to_owned());
    }
    asks
}

#[derive(Deserialize)]
struct MapAnswer {
    /// Kept whole: the nebula's engine reads it as `ExploreIndexModel`.
    index: Value,
    /// What the hubs hold beyond the index (the builds and the dated writing).
    #[serde(default)]
    sidebar: Sidebar,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Sidebar {
    official_builds: Vec<Build>,
    user_builds: Vec<Build>,
    blog_posts: Vec<Writing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    title: String,
    #[serde(default)]
    href: Option<String>,
    #[serde(default)]
    slug: Option<String>,
    thumbnail_url: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

#[derive(Deserialize)]
struct Writing {
    slug: String,
    title: String,
    date: String,
}

#[derive(Deserialize)]
struct Index {
    hubs: Vec<Hub>,
    #[serde(default)]
    stats: Vec<Stat>,
    #[serde(default)]
    ties: Vec<(usize, usize)>,
}

#[derive(Deserialize)]
struct Hub {
    id: String,
    href: String,
    wide: Point,
    tall: Point,
    leaves: Vec<Leaf>,
    #[serde(default)]
    rest: Vec<Item>,
}

#[derive(Deserialize, Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct Leaf {
    #[serde(flatten)]
    item: Item,
    wide: Point,
    tall: Point,
}

#[derive(Deserialize)]
struct Item {
    title: String,
    href: String,
    image: Option<String>,
    #[serde(default)]
    round: bool,
}

#[derive(Deserialize)]
struct Stat {
    id: String,
    value: usize,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Discovery {
    trending_tags: Vec<Tag>,
    hot_posts: Vec<Post>,
    suggested_users: Vec<Person>,
    communities: Vec<Community>,
    library_docs: Vec<Doc>,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    #[serde(default)]
    follower_count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    member_count: usize,
}

#[derive(Deserialize)]
struct Doc {
    slug: String,
    title: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct Leaders {
    leaders: Vec<Leader>,
}

#[derive(Deserialize)]
struct Leader {
    user: Person,
    total: u64,
}

/// `1,284`.
fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + 4);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn link_to(to: &str) -> String {
    if to.starts_with('/') { localized(to) } else { to.to_owned() }
}

/// The landing view. `extra` is where the page's own data sits after the answers asked for.
pub fn landing(view: &'static str, answers: &Answers, extra: usize) -> Option<AnyView> {
    if view == "sections" {
        return Some(view! { <div data-results><SectionsList /></div> }.into_any());
    }
    let ask = (view == "top" || HUBS.contains(&view)).then(ask_the_feed);
    if early() {
        let class = if view == "top" { "ex-sky-wait" } else { "ex-cards" };
        let (count, height) = if view == "top" { (1, "calc(100svh - 24px)") } else { (6, "4.5rem") };
        return Some(
            view! { <div data-results>{ask} <Waiting count=count class=class height=height /></div> }.into_any(),
        );
    }
    let map: MapAnswer = answers.found(0)?;
    let index = Index::deserialize(&map.index).ok()?;
    let found: Discovery = answers.found(1)?;
    provide_context(Arc::new(Badges::default()));
    let widget = answers.found::<Value>(extra).and_then(|data| data["src"].as_str().map(str::to_owned));
    let stage = (view == "top" && !index.hubs.is_empty()).then(|| nebula(&index, &map.index, widget));
    let catalog: HashSet<&str> = index
        .hubs
        .iter()
        .filter(|hub| hub.id == "games" || hub.id == "apps")
        .flat_map(|hub| hub.leaves.iter().map(|l| l.item.href.as_str()).chain(hub.rest.iter().map(|i| i.href.as_str())))
        .collect();
    let all = view != "top";
    let sections = index
        .hubs
        .iter()
        .filter(|hub| view == "top" || hub.id == view)
        .map(|hub| section(hub, &found, &map.sidebar, &catalog, all))
        .collect_view();
    let nothing = (view != "top" && !index.hubs.iter().any(|hub| hub.id == view)).then(|| {
        let words = use_t("site").s("explore-view-empty", "There is nothing here yet.").to_owned();
        view! { <EmptyState description=words /> }
    });
    let leaders = (view == "people").then(|| answers.found::<Leaders>(2)).flatten().map(|l| top_supported(l.leaders));
    Some(
        view! { <div data-results>{ask} {stage} <div class="ex-sections">{sections} {leaders}</div> {nothing}</div> }
            .into_any(),
    )
}

fn ask_the_feed() -> Option<AnyView> {
    use_user()?;
    let t = use_t("feed");
    let words = t.s("ask-the-feed", "Ask the feed");
    Some(
        view! {
            <details
                class="ex-askfeed"
                data-say-label=t.s("ai-answer", "AI answer")
                data-say-working=t
                    .s("ai-working-feed", "Searching public posts for your question and reading up to 60 of them…")
                data-say-failed=t.s("ai-error", "Could not generate an answer. Try again.")
            >
                <summary>{words}</summary>
                <form>
                    <input
                        type="text"
                        name="question"
                        aria-label=words
                        placeholder=t.s("ask-placeholder", "What's everyone talking about?")
                        class="h-11 w-full min-w-0 flex-1 rounded-site border border-site-border bg-site-surface px-3 text-base text-site-text placeholder:text-site-text-muted"
                    />
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                    >
                        {t.s("ask-button", "Ask")}
                    </button>
                </form>
            </details>
        }
        .into_any(),
    )
}

/// Where a hub's view leads on to, for the hubs with a page of their own.
fn onward(hub: &str) -> Option<&'static str> {
    let t = use_t("site");
    Some(match hub {
        "games" => t.s("explore-onward-games", "Open the games library"),
        "apps" => t.s("explore-onward-apps", "Open the apps library"),
        "communities" => t.s("explore-onward-communities", "Browse communities"),
        "library" => t.s("explore-onward-library", "Open the library"),
        "writing" => t.s("explore-onward-writing", "Open the blog"),
        "posts" => t.s("explore-onward-posts", "Go to the feed"),
        _ => return None,
    })
}

fn section(hub: &Hub, found: &Discovery, sidebar: &Sidebar, catalog: &HashSet<&str>, all: bool) -> AnyView {
    let id = hub.id.as_str();
    let see_all = (!all).then(|| {
        let words = use_t("site").s("explore-section-see-all", "See all");
        let name = ["explore-", id, "-name"].concat();
        view! { <a class="ex-all" href=localized(&href(id, "", "")) aria-describedby=name>{words}</a> }
    });
    let on = onward(id)
        .filter(|_| all && !hub.href.starts_with("/explore"))
        .map(|words| view! { <a class="ex-all" href=localized(&hub.href)>{words}</a> });
    view! {
        <section id=["explore-", id].concat() class="ex-section" data-hub=id.to_owned() aria-labelledby=["explore-", id, "-name"].concat()>
            <div class="ex-band">
                <h2 id=["explore-", id, "-name"].concat()>{view_label(id)}</h2>
                {see_all}
                {on}
            </div>
            {cards(hub, found, sidebar, catalog, all)}
        </section>
    }
    .into_any()
}

/// A game, an app or a build: its art and its name.
fn art(to: &str, title: String, image: Option<String>, meta: Option<String>) -> AnyView {
    view! {
        <li>
            <a class="ex-art" href=link_to(to)>
                <span class="ex-pic" aria-hidden="true">
                    {image
                        .map(|src| {
                            view! { <img src=src alt="" width="160" height="160" loading="lazy" decoding="async" /> }
                        })}
                </span>
                <span class="ex-name" dir="auto">{title}</span>
                {meta.map(|meta| view! { <span class="ex-sub">{meta}</span> })}
            </a>
        </li>
    }
    .into_any()
}

/// A title over one line of small print, as one link.
fn row(to: String, lead: Option<AnyView>, title: String, line: Option<String>) -> AnyView {
    view! {
        <a class="ex-row" href=link_to(&to)>
            {lead}
            <span class="ex-hit">
                <span class="ex-name"><bdi>{title}</bdi></span>
                {line.filter(|l| !l.is_empty()).map(|line| view! { <span class="ex-sub"><bdi>{line}</bdi></span> })}
            </span>
        </a>
    }
    .into_any()
}

fn follow_button(id: String) -> AnyView {
    let t = use_t("feed");
    let words = t.s("follow", "Follow");
    if use_user().is_none() {
        return view! {
            <a
                data-slot="button"
                data-variant="default"
                class=Variant::Default.class(Size::Sm)
                href=localized("/login?callbackURL=%2Fexplore")
            >
                {words}
            </a>
        }
        .into_any();
    }
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="default"
            class=Variant::Default.class(Size::Sm)
            aria-pressed="false"
            data-follow=id
            data-say-on=t.s("following", "Following")
            data-say-off=words
        >
            {words}
        </button>
    }
    .into_any()
}

fn face(person: &Person) -> AnyView {
    view! { <UserAvatar src=person.image.clone() size=40 /> }.into_any()
}

fn person_name(person: &Person) -> String {
    person.name.clone().filter(|n| !n.is_empty()).or_else(|| person.handle.clone()).unwrap_or_default()
}

fn profile(person: &Person) -> String {
    ["/u/", person.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&person.id)].concat()
}

fn cards(hub: &Hub, found: &Discovery, sidebar: &Sidebar, catalog: &HashSet<&str>, all: bool) -> AnyView {
    let take = if all { usize::MAX } else { SAMPLE };
    // Where the discovery payload has nothing, the hub's own leaves stand in as plain links.
    let rows: Vec<AnyView> = match hub.id.as_str() {
        "games" | "apps" => {
            let apps = hub.id == "apps";
            let rest = hub.rest.iter().filter(|_| all);
            let mut tiles: Vec<AnyView> = hub
                .leaves
                .iter()
                .map(|l| &l.item)
                .chain(rest)
                .map(|item| art(&item.href, item.title.clone(), item.image.clone(), None))
                .collect();
            let t = use_t("site");
            if apps {
                for build in &sidebar.official_builds {
                    if let Some(to) = build.href.as_deref().filter(|to| !catalog.contains(to)) {
                        let meta = build
                            .status
                            .clone()
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| t.s("explore-section-official-build", "Official build").to_owned());
                        tiles.push(art(to, build.title.clone(), build.thumbnail_url.clone(), Some(meta)));
                    }
                }
                for build in &sidebar.user_builds {
                    if let Some(slug) = &build.slug {
                        let meta = t.s("explore-section-community-build", "Community build").to_owned();
                        let to = ["/builds/", slug].concat();
                        tiles.push(art(&to, build.title.clone(), build.thumbnail_url.clone(), Some(meta)));
                    }
                }
            }
            return view! { <ul class="ex-arts" data-all=all.then_some("")>{tiles}</ul> }.into_any();
        }
        "people" => found
            .suggested_users
            .iter()
            .take(take)
            .map(|person| {
                let followers = use_t("feed")
                    .count("follower-count", "{{count}} follower", "{{count}} followers", person.follower_count)
                    .into_owned();
                let link = row(profile(person), Some(face(person)), person_name(person), Some(followers));
                view! { <li>{link} {follow_button(person.id.clone())}</li> }.into_any()
            })
            .collect(),
        "communities" => found
            .communities
            .iter()
            .take(take)
            .map(|c| {
                let members = use_t("feed")
                    .count("member-count", "{{count}} member", "{{count}} members", c.member_count)
                    .into_owned();
                let line = match c.description.as_deref().filter(|d| !d.is_empty()) {
                    Some(about) => [&members, " · ", about].concat(),
                    None => members,
                };
                let mark = c.icon.clone().filter(|i| !i.is_empty()).unwrap_or_else(|| "👥".to_owned());
                let mark = view! { <span class="ex-mark" aria-hidden="true">{mark}</span> }.into_any();
                let to = ["/c/", &c.slug].concat();
                view! { <li>{row(to, Some(mark), c.name.clone(), Some(line))}</li> }.into_any()
            })
            .collect(),
        "tags" => found
            .trending_tags
            .iter()
            .take(take)
            .map(|entry| {
                let t = use_t("f-discovery");
                let asks = t.with("why-open", "Why is #{{tag}} trending?", &[("tag", &entry.tag)]).into_owned();
                let title = t.with("why-title", "Why #{{tag}} is trending", &[("tag", &entry.tag)]).into_owned();
                let to = ["/tag/", &segment(&entry.tag)].concat();
                view! {
                    <li>
                        {row(to, None, ["#", &entry.tag].concat(), Some(entry.count.to_string()))}
                        <button
                            type="button"
                            class=Variant::Ghost.class(Size::IconSm)
                            data-slot="button"
                            data-variant="ghost"
                            data-why=segment(&entry.tag)
                            data-title=title
                            data-say-failed=t.s("why-failed", "Could not load this right now.")
                            data-say-close=use_t("c-ui").s("close", "Close")
                            aria-label=asks.clone()
                            title=asks
                        >
                            {icon(Icon::Info, "h-4 w-4")}
                        </button>
                    </li>
                }
                .into_any()
            })
            .collect(),
        "library" => found
            .library_docs
            .iter()
            .take(take)
            .map(|doc| {
                let line = match doc.description.is_empty() {
                    true => use_t("feed").s("library-book", "In the library").to_owned(),
                    false => doc.description.clone(),
                };
                view! { <li>{row(["/library/", &doc.slug].concat(), None, doc.title.clone(), Some(line))}</li> }
                    .into_any()
            })
            .collect(),
        "writing" => sidebar
            .blog_posts
            .iter()
            .take(take)
            .map(|post| {
                let date = Moment::read(&post.date).map(|m| m.day(Day::Medium));
                view! { <li>{row(["/blog/", &post.slug].concat(), None, post.title.clone(), date)}</li> }.into_any()
            })
            .collect(),
        "posts" if !found.hot_posts.is_empty() => {
            let now = Moment::from_ms(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
            );
            let reader = use_user().map(|user| user.id);
            let posts = found
                .hot_posts
                .iter()
                .take(if all { usize::MAX } else { SAMPLE_POSTS })
                .map(|post| {
                    let card = match (post.can_draw(reader.as_deref(), now), &post.user) {
                        (true, _) => view! { <PostCard post=post now=now /> }.into_any(),
                        (false, user) => {
                            let who = user.as_ref().map(|u| u.handle.clone().unwrap_or_else(|| u.id.clone()));
                            let who = who.unwrap_or_default();
                            let id = post.actual_id.as_deref().unwrap_or(&post.id);
                            let to = localized(&["/u/", &who, "/post/", id].concat());
                            view! { <a class="tg-away" href=to><bdi>"@"{who}</bdi></a> }.into_any()
                        }
                    };
                    view! { <li>{card}</li> }
                })
                .collect_view();
            return view! { <ul class="tg-posts">{posts}</ul> }.into_any();
        }
        _ => Vec::new(),
    };
    let rows = if rows.is_empty() {
        hub.leaves
            .iter()
            .take(take)
            .map(|l| view! { <li>{row(l.item.href.clone(), None, l.item.title.clone(), None)}</li> }.into_any())
            .collect()
    } else {
        rows
    };
    view! { <ul class="ex-cards">{rows}</ul> }.into_any()
}

fn top_supported(leaders: Vec<Leader>) -> Option<AnyView> {
    (!leaders.is_empty()).then(|| {
        let rows = leaders
            .iter()
            .take(5)
            .map(|Leader { user, total }| {
                let link = row(profile(user), Some(face(user)), person_name(user), Some(grouped(*total)));
                view! { <li>{link}</li> }
            })
            .collect_view();
        view! {
            <section class="ex-section" aria-labelledby="explore-supported-name">
                <div class="ex-band">
                    <h2 id="explore-supported-name">
                        {use_t("feed").s("top-supported-this-week", "Top supported this week")}
                    </h2>
                </div>
                <ul class="ex-cards">{rows}</ul>
            </section>
        }
        .into_any()
    })
}

fn caption(stat: &Stat) -> String {
    let t = use_t("site");
    let text = match stat.id.as_str() {
        "people" => {
            t.count("explore-stat-people", "{{formatted}} person on RMH", "{{formatted}} people on RMH", stat.value)
        }
        "posts" => {
            t.count("explore-stat-posts", "{{formatted}} post this week", "{{formatted}} posts this week", stat.value)
        }
        _ => t.count("explore-stat-games", "{{formatted}} game or app", "{{formatted}} games and apps", stat.value),
    };
    text.replace("{{formatted}}", &grouped(stat.value as u64))
}

fn seat(wide: Point, tall: Point) -> String {
    format!("--x:{};--y:{};--tx:{};--ty:{}", wide.x, wide.y, tall.x, tall.y)
}

fn picture(class: &'static str, round: &'static str, item: &Item) -> Option<AnyView> {
    item.image.clone().map(|src| {
        let class = if item.round { round } else { class };
        view! { <img class=class src=src alt="" width="20" height="20" loading="lazy" decoding="async" /> }.into_any()
    })
}

/// `ExploreNebula`'s markup, which `host.ts` moves and paints behind.
fn nebula(index: &Index, raw: &Value, widget: Option<String>) -> AnyView {
    let t = use_t("site");
    let planets = index
        .hubs
        .iter()
        .enumerate()
        .map(|(n, hub)| {
            let moons = hub
                .leaves
                .iter()
                .enumerate()
                .map(|(j, leaf)| {
                    view! {
                        <a
                            class="xn-node xn-moon"
                            href=link_to(&leaf.item.href)
                            style=seat(leaf.wide, leaf.tall)
                            data-xn-node=format!("h{n}l{j}")
                            data-flip=(leaf.wide.x > 700.0).then_some("")
                        >
                            {picture("xn-moon__pic", "xn-moon__pic xn-moon__pic--round", &leaf.item)}
                            <span class="xn-label xn-moon__label" dir="auto">{leaf.item.title.clone()}</span>
                        </a>
                    }
                })
                .collect_view();
            view! {
                <div class="xn-cluster" data-hub=hub.id.clone() style=format!("--i:{n}")>
                    <a
                        class="xn-node xn-hub"
                        href=localized(&href(&hub.id, "", ""))
                        style=seat(hub.wide, hub.tall)
                        data-xn-node=format!("h{n}")
                        data-flip=(hub.wide.x > 780.0).then_some("")
                    >
                        <span class="xn-label xn-hub__label">{view_label(&hub.id)}</span>
                    </a>
                    {moons}
                </div>
            }
        })
        .collect_view();
    // Data, not script: `<` is escaped so that no title can close the element.
    let model = ["<script type=\"application/json\">", &raw.to_string().replace('<', "\\u003c"), "</script>"].concat();
    view! {
        <section class="xn" data-xn="" data-nebula=widget aria-labelledby="explore-index-title">
            <canvas class="xn-canvas" aria-hidden="true"></canvas>
            <h2 id="explore-index-title" class="sr-only">{t.s("explore-index-title", "Everything on RMH Studios")}</h2>
            <nav class="xn-map" aria-label=t.s("explore-index-map", "Map of the site")>
                <div class="xn-map__drift">{planets}</div>
            </nav>
            <ul class="xn-stats">
                {index.stats.iter().map(|stat| view! { <li class="xn-label xn-stat">{caption(stat)}</li> }).collect_view()}
            </ul>
            <div hidden="" inner_html=model></div>
        </section>
    }
    .into_any()
}

/// Why a tag is trending, for the dialog its button opens.
pub mod why {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Why {
        first_seen: String,
        last24h: u64,
        growth_pct: Option<f64>,
        starters: Vec<Starter>,
    }

    #[derive(Deserialize)]
    struct Starter {
        snippet: String,
        author: String,
        href: String,
    }

    pub fn asks(address: &Address) -> Vec<String> {
        vec![["/api/discovery/trending/", &segment(address.param("tag"))].concat()]
    }

    pub fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
        let why: Why = answers.found(0)?;
        let t = use_t("f-discovery");
        let first = Moment::read(&why.first_seen).map(|m| m.day(Day::Medium)).unwrap_or(why.first_seen);
        let growth = match why.growth_pct {
            None => t.s("why-new", "New").to_owned(),
            Some(pct) => format!("{}{pct}%", if pct > 0.0 { "+" } else { "" }),
        };
        let fact = |name: &'static str, value: String| {
            view! {
                <div>
                    <dt>{name}</dt>
                    <dd>{value}</dd>
                </div>
            }
        };
        let starters =
            why.starters.is_empty().then(|| view! { <p>{t.s("why-none", "No public posts to show yet.")}</p> });
        drawn(view! {
            <dl class="ex-facts">
                {fact(t.s("why-first-seen", "First seen"), first)}
                {fact(t.s("why-last-day", "Last 24h"), why.last24h.to_string())}
                {fact(t.s("why-growth", "Vs usual"), growth)}
            </dl>
            <h3 class="t-label">{t.s("why-started", "Where it started")}</h3>
            {starters}
            <ul class="ex-cards">
                {why
                    .starters
                    .into_iter()
                    .map(|s| view! { <li>{row(s.href, None, s.snippet, Some(s.author))}</li> })
                    .collect_view()}
            </ul>
        })
    }
}

/// The `~` modal's body (`ExploreModalBody` over `ExploreIndex`).
pub mod modal {
    use super::*;

    const STYLE: &str = concat!(
        "<style>",
        include_str!("../../../../../components/explore/explore-index.css"),
        include_str!("../../../../../components/explore/explore-modal.css"),
        ".xm{margin:auto;padding:0;width:min(1100px,calc(100vw - 32px));height:min(820px,calc(100svh - 32px));",
        "border:1px solid var(--site-border);border-radius:var(--lq-bead);background:var(--site-bg);color:var(--site-text)}",
        ".xm[open]{display:flex;flex-direction:column}.xm::backdrop{background:rgb(0 0 0/.55)}",
        ".xm-body{flex:1;min-height:0;overflow:auto}",
        "</style>"
    );

    pub fn asks(_: &Address) -> Vec<String> {
        vec!["/api/explore/map".to_owned()]
    }

    fn lines(index: &Index, hub: Option<&Hub>, wide: bool) -> String {
        let (class, height) = if wide { ("wide", 1000) } else { ("tall", 1500) };
        let pick = |w: Point, t: Point| if wide { w } else { t };
        let segments: Vec<(Point, Point)> = match hub {
            Some(hub) => hub.leaves.iter().map(|l| (pick(hub.wide, hub.tall), pick(l.wide, l.tall))).collect(),
            None => index
                .ties
                .iter()
                .filter_map(|(a, b)| Some((index.hubs.get(*a)?, index.hubs.get(*b)?)))
                .map(|(a, b)| (pick(a.wide, a.tall), pick(b.wide, b.tall)))
                .collect(),
        };
        let path: String = segments.iter().map(|(a, b)| format!("M{} {}L{} {}", a.x, a.y, b.x, b.y)).collect();
        let kind = if hub.is_some() { "xi-lines" } else { "xi-ties" };
        format!(
            r#"<svg class="{kind} xi-lines--{class}" viewBox="0 0 1000 {height}" preserveAspectRatio="xMidYMid meet" aria-hidden="true"><path d="{path}"/></svg>"#
        )
    }

    fn map(index: &Index) -> AnyView {
        let t = use_t("site");
        let clusters = index
            .hubs
            .iter()
            .map(|hub| {
                let leaves = hub
                    .leaves
                    .iter()
                    .map(|leaf| {
                        let pic = picture("xi-leaf__pic", "xi-leaf__pic xi-leaf__pic--round", &leaf.item);
                        let mark = match pic {
                            Some(pic) => {
                                view! { <span class="xi-leaf__box" aria-hidden="true">{pic}</span> }.into_any()
                            }
                            None => view! { <span class="xi-leaf__dot" aria-hidden="true"></span> }.into_any(),
                        };
                        view! {
                            <a
                                class="xi-node xi-leaf"
                                href=link_to(&leaf.item.href)
                                style=seat(leaf.wide, leaf.tall)
                                data-flip-wide=(leaf.wide.x > 640.0).then_some("")
                                data-flip-tall=(leaf.tall.x > 560.0).then_some("")
                            >
                                {mark}
                                <span class="xi-leaf__label" dir="auto">{leaf.item.title.clone()}</span>
                            </a>
                        }
                    })
                    .collect_view();
                let spokes = lines(index, Some(hub), true) + &lines(index, Some(hub), false);
                view! {
                    <div class="xi-cluster" data-hub=hub.id.clone()>
                        <div class="contents" inner_html=spokes></div>
                        <a
                            class="xi-node xi-hub"
                            href=localized(&href(&hub.id, "", ""))
                            style=seat(hub.wide, hub.tall)
                            data-flip-wide=(hub.wide.x > 800.0).then_some("")
                            data-flip-tall=(hub.tall.x > 600.0).then_some("")
                        >
                            <span class="xi-hub__mark" aria-hidden="true"></span>
                            <span class="xi-hub__label">{view_label(&hub.id)}</span>
                        </a>
                        {leaves}
                    </div>
                }
            })
            .collect_view();
        let ties = lines(index, None, true) + &lines(index, None, false);
        view! {
            <section class="xi" aria-labelledby="explore-modal-index">
                <h2 id="explore-modal-index" class="xi-kicker">
                    {t.s("explore-index-title", "Everything on RMH Studios")}
                </h2>
                <ol class="xi-index">
                    {index
                        .hubs
                        .iter()
                        .map(|hub| {
                            view! {
                                <li data-hub=hub.id.clone()>
                                    <a class="xi-index__row" href=localized(&href(&hub.id, "", ""))>
                                        <span>{view_label(&hub.id)}</span>
                                    </a>
                                </li>
                            }
                        })
                        .collect_view()}
                </ol>
                <nav class="xi-map" aria-label=t.s("explore-index-map", "Map of the site")>
                    <div class="contents" inner_html=ties></div>
                    {clusters}
                </nav>
                <ul class="xi-stats">
                    {index
                        .stats
                        .iter()
                        .map(|stat| {
                            view! {
                                <li class="xi-stat" data-stat=stat.id.clone()>
                                    <p class="xi-stat__caption">{caption(stat)}</p>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
        .into_any()
    }

    pub fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
        let found: MapAnswer = answers.found(0)?;
        let index = Index::deserialize(&found.index).ok()?;
        let t = use_t("site");
        let search = t.s("explore-modal-search", "Search RMH Studios");
        let close = use_t("c-ui").s("close", "Close");
        let body = if index.hubs.is_empty() {
            let words = t.s("explore-modal-empty", "Nothing to map yet. Explore has the rest.");
            view! { <p class="xm-error t-body">{words}</p> }.into_any()
        } else {
            map(&index)
        };
        drawn(view! {
            <div class="contents" inner_html=STYLE></div>
            <header class="xm-head">
                <h2 id="xm-title" class="xm-title">{t.s("explore-title", "Explore")}</h2>
                <form role="search" class="xm-search" action=localized("/explore")>
                    <input
                        type="search"
                        name="q"
                        enterkeyhint="search"
                        autofocus=""
                        aria-label=search
                        placeholder=search
                        class="h-11 w-full min-w-0 rounded-site border border-site-border bg-site-surface px-3 text-base text-site-text"
                    />
                </form>
                <a class="xm-open" href=localized("/explore")>
                    {t.s("explore-modal-open", "Open Explore")}
                    {icon(Icon::ArrowUpRight, "size-4")}
                </a>
                <kbd class="xm-key t-meta" title=use_t("feed").s("explore-shortcut", "Open or close Explore")>"~"</kbd>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-close=""
                    aria-label=close
                >
                    {icon(Icon::X, "h-4 w-4")}
                </button>
            </header>
            <div class="xm-body">{body}</div>
        })
    }
}
