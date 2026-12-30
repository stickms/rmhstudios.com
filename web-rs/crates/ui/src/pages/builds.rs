//! /builds/$slug (`app/routes/_site/builds/$slug.tsx`, `components/user-builds/BuildDetail.tsx`), drawn as an opening
//! night: the build's picture as large as the page holds, what can be done with it on a programme beside it, and its
//! readme, releases and comments below. What is done there is in `browser/builds.rs`; comments and releases are drawn
//! again here after a change.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::count::count_of;
use crate::calc::store::coins;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{EmptyState, RelativeTime, markdown};
use crate::viewer::use_user;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct PageHead {
    title: String,
    description: String,
    image: Option<String>,
    image_alt: String,
    feed: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Official {
    title: String,
    long_description: String,
    status: Option<String>,
    tags: Vec<String>,
    href: String,
    is_game: bool,
    image_path: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    username: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Category {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Shot {
    url: String,
    width: u32,
    height: u32,
    description: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Release {
    id: String,
    version: String,
    changelog: Option<String>,
    commit_hash: Option<String>,
    created_at: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Build {
    id: String,
    slug: String,
    title: String,
    description: String,
    readme: Option<String>,
    thumbnail_url: Option<String>,
    thumbnail_alt: Option<String>,
    screenshots: Vec<Shot>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    price: Option<i64>,
    locked: bool,
    visibility: String,
    featured: bool,
    technologies: Vec<String>,
    like_count: u64,
    view_count: u64,
    created_at: String,
    published_at: Option<String>,
    user: Person,
    category: Option<Category>,
    tags: Vec<String>,
    versions: Vec<Release>,
    liked: bool,
    is_owner: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Comment {
    id: String,
    content: String,
    created_at: String,
    user: Person,
    reply_count: Option<u64>,
    replies: Vec<Comment>,
    edited: bool,
    state: Option<String>,
    can_edit: bool,
    can_delete: bool,
    can_hide: bool,
    can_report: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Comments {
    items: Vec<Comment>,
    next_cursor: Option<String>,
    has_more: bool,
    locked: bool,
    can_lock: bool,
    composer: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Award {
    id: String,
    name: String,
    emoji: String,
    price_coins: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Group {
    award_id: String,
    count: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Awards {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    head: PageHead,
    build: Build,
    #[serde(default)]
    comments: Comments,
    #[serde(default)]
    open_issues: u64,
    #[serde(default)]
    awards: Awards,
    #[serde(default)]
    catalog: Vec<Award>,
    watch: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind")]
enum Data {
    #[serde(rename = "official")]
    Official { head: Box<PageHead>, build: Box<Official> },
    #[serde(rename = "user-build")]
    Member(Box<Member>),
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/builds/", &segment(address.param("slug")), "/page"].concat()]
}

/// A person's address, by their handle where they have one.
fn home_of(person: &Person) -> String {
    let who = person.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&person.id);
    ["/u/", &segment(who)].concat()
}

/// An address a member typed (`safeHref`): the web's two schemes, or nowhere.
fn safe(url: &str) -> Option<&str> {
    let lower = url.trim_start().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")).then_some(url)
}

/// The site's own pictures are served as they are; another's goes through the proxy, at the column's width.
fn picture(src: &str) -> String {
    if src.starts_with('/') && !src.starts_with("//") { src.to_owned() } else { crate::avatar::proxied(src, 1280) }
}

fn day(at: &str) -> String {
    Moment::read(at).map(|at| at.day(Day::Long)).unwrap_or_default()
}

fn short(n: u64) -> String {
    count_of(n).unwrap_or_else(|| "0".to_owned())
}

/// The classes of a button drawn as the site's own.
fn press(variant: Variant, extra: &'static str) -> String {
    [variant.class(Size::Default), " ", extra].concat().trim_end().to_owned()
}

fn head_of(path: String, said: &PageHead) -> Head {
    Head {
        title: said.title.clone(),
        description: said.description.clone(),
        path,
        kind: "article",
        image: said.image.as_ref().map(|url| Image {
            url: url.clone(),
            size: Some((1200, 630)),
            alt: Some(said.image_alt.clone()),
        }),
        feed: said.feed.as_ref().map(|to| (said.title.clone(), to.clone())),
        ..Head::default()
    }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let path = ["/builds/", &segment(address.param("slug"))].concat();
    let data = match answers.said::<Data>(0)? {
        Said::Found(data) => data,
        Said::Missing => {
            let head =
                Head { title: "Build Not Found".into(), path, hidden: true, no_canonical: true, ..Head::default() };
            return Some(Drawn { view: missing().into_any(), head: Some(head), status: 404 });
        }
    };
    match data {
        Data::Official { head, build } => {
            let head = head_of(path, &head);
            drawn(official(*build)).map(|page| page.with_head(head))
        }
        Data::Member(data) => {
            let mut head = head_of(path, &data.head);
            head.picture = data.build.thumbnail_url.clone().filter(|url| url.starts_with("https://"));
            drawn(member(*data)).map(|page| page.with_head(head))
        }
    }
}

fn missing() -> impl IntoView {
    let t = use_t("c-ui");
    view! {
        <div data-slot="site-main-column" class="bd-page w-full min-w-0 pb-dock">
            <EmptyState title=t.s("not-found-title", "Page not found")>
                <a data-slot="button" class=Variant::Default.class(Size::Default) href=localized("/create/builds")>
                    {use_t("pages").s("back-to-builds", "Back to builds")}
                </a>
            </EmptyState>
        </div>
    }
}

/// The page's frame: the way back and its name at size.
fn frame(back: &'static str, back_to: &'static str, title: String, said: String, body: AnyView) -> impl IntoView {
    let style = crate::layout::poster(&title);
    view! {
        <div data-slot="site-main-column" class="bd-page w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="bd-head">
                <a class="bd-back" href=localized(back_to)>
                    {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                    <span>{back}</span>
                </a>
                <h1 class="bd-title" dir="auto" style=style>{title}</h1>
                <p class="bd-said" dir="auto">{said}</p>
            </header>
            {body}
        </div>
    }
}

fn badge(words: String, variant: &'static str) -> impl IntoView {
    view! { <span data-slot="badge" data-variant=variant class="bd-badge">{words}</span> }
}

fn official(build: Official) -> impl IntoView {
    let t = use_t("pages");
    let go = if build.is_game { t.s("official-play", "Play") } else { t.s("official-launch", "Launch") };
    let chips = (build.status.is_some() || !build.tags.is_empty()).then(|| {
        view! {
            <p class="bd-chips">
                {build.status.clone().map(|status| badge(status, "default"))}
                {build.tags.iter().map(|tag| badge(["#", tag].concat(), "default")).collect_view()}
            </p>
        }
    });
    let body = view! {
        <div class="bd-official">
            <div class="bd-stage">
                <a class="bd-go" data-slot="button" data-variant="primary" href=localized(&build.href)>
                    <span>{go}</span>
                    {icon(Icon::ExternalLink, "")}
                </a>
                {chips}
            </div>
            {build
                .image_path
                .map(|src| {
                    view! {
                        <img
                            class="bd-hero"
                            src=picture(&src)
                            alt=build.title.clone()
                            fetchpriority="high"
                        />
                    }
                })}
        </div>
    }
    .into_any();
    frame(t.s("back-to-games", "Back to games"), "/games", build.title, build.long_description, body)
}

fn member(data: Member) -> impl IntoView {
    let Member { build, comments, open_issues, awards, catalog, watch, .. } = data;
    let user = use_user();
    let signed_in = user.is_some();
    let owner = build.is_owner;
    let body = view! {
        <div class="bd-cols" data-build=build.id.clone() data-slug=build.slug.clone() data-repo=build.repo_url.clone()>
            <div class="bd-main">
                {build
                    .thumbnail_url
                    .as_ref()
                    .map(|src| {
                        view! {
                            <img
                                class="bd-hero"
                                src=picture(src)
                                alt=build.thumbnail_alt.clone().filter(|a| !a.is_empty()).unwrap_or(build.title.clone())
                                fetchpriority="high"
                            />
                        }
                    })}
                {shots(&build.screenshots)}
                {paywall(&build, signed_in)}
                {readme(&build)}
                {releases(&build.versions, build.repo_url.as_deref(), owner)}
                <p class="bd-issues">
                    <a href=localized(&["/builds/", &segment(&build.slug), "/issues"].concat())>
                        {use_t("build-issues").with("link-open", "Issues ({{open}} open)", &[("open", &open_issues)])}
                    </a>
                </p>
                <section class="bd-comments" data-comments="">
                    {comment_section(&comments, signed_in)}
                </section>
            </div>
            <aside class="bd-side">
                {programme(&build, &awards, &catalog, watch.as_deref(), signed_in, owner, user.map(|u| u.id))}
            </aside>
        </div>
    }
    .into_any();
    let back = use_t("pages").s("back-to-builds", "Back to builds");
    frame(back, "/create/builds", build.title, build.description, body)
}

fn programme(
    build: &Build,
    awards: &Awards,
    catalog: &[Award],
    watch: Option<&str>,
    signed_in: bool,
    owner: bool,
    viewer: Option<String>,
) -> impl IntoView + use<> {
    let t = use_t("c-user-builds");
    let insights = use_t("build-insights");
    let a = use_t("c-awards");
    let chips = (build.category.is_some() || build.featured || build.visibility != "PUBLIC").then(|| {
        view! {
            <p class="bd-chips">
                {build.category.as_ref().map(|c| badge(c.name.clone(), "default"))}
                {build.featured.then(|| badge(t.s("curated", "Curated").to_owned(), "warning"))}
                {(build.visibility != "PUBLIC").then(|| badge(build.visibility.clone(), "default"))}
            </p>
        }
    });
    let person = &build.user;
    let name =
        person.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| t.s("anonymous", "Anonymous").to_owned());
    let author = view! {
        <a class="bd-author" href=localized(&home_of(person))>
            <crate::avatar::UserAvatar
                src=person.image.clone()
                alt=name.clone()
                size=40
                fallback_name=person.name.clone().unwrap_or_default()
                initials=true
            />
            <span>
                <b dir="auto">{name.clone()}</b>
                {person.username.clone().map(|u| view! { <small dir="ltr">"@"{u}</small> })}
            </span>
        </a>
        <p class="bd-date">
            {icon(Icon::Calendar, "")}
            {day(build.published_at.as_deref().unwrap_or(&build.created_at))}
        </p>
    };
    let owned = owner.then(|| {
        view! {
            <div class="bd-owner">
                <a
                    data-slot="button"
                    class=Variant::Ghost.class(Size::Default)
                    href=localized(&["/create/builds/", &segment(&build.slug), "/insights"].concat())
                >
                    {icon(Icon::ChartColumn, "")}
                    {insights.s("link", "Insights")}
                </a>
                <a
                    data-slot="button"
                    class=Variant::Default.class(Size::Default)
                    href=localized(&["/create/builds/submit?edit=", &segment(&build.id)].concat())
                >
                    {icon(Icon::Edit, "")}
                    {t.s("edit", "Edit")}
                </a>
                <button
                    type="button"
                    data-slot="button"
                    class=press(Variant::Ghost, "bd-danger")
                    data-bd="delete-build"
                    data-ask=t.with("delete-confirm", "Delete \"{{title}}\"? This cannot be undone.", &[("title", &build.title)])
                >
                    {icon(Icon::Trash2, "")}
                    {t.s("delete", "Delete")}
                </button>
            </div>
        }
    });
    // Awards: what has been given, and, to anyone else signed in or not, the way to give one.
    let given = awards
        .groups
        .iter()
        .take(4)
        .filter_map(|g| {
            let def = catalog.iter().find(|d| d.id == g.award_id)?;
            Some(view! {
                <span class="bd-award" title=def.name.clone() data-award=def.id.clone()>
                    <span aria-hidden="true">{def.emoji.clone()}</span>
                    <b>{g.count.to_string()}</b>
                    <span class="sr-only">{def.name.clone()}</span>
                </span>
            })
        })
        .collect_view();
    let rest: u64 = awards.groups.iter().skip(4).map(|g| g.count).sum();
    let can_give = viewer.as_deref() != Some(build.user.id.as_str()) && !owner;
    let give = can_give.then(|| {
        let grid = catalog
            .iter()
            .map(|def| {
                view! {
                    <button type="button" class="bd-medal" data-give=def.id.clone() data-emoji=def.emoji.clone() data-name=def.name.clone()>
                        <span aria-hidden="true">{def.emoji.clone()}</span>
                        <b>{def.name.clone()}</b>
                        <small>{coins(Locale::current().code, def.price_coins)}</small>
                    </button>
                }
            })
            .collect_view();
        view! {
            <button type="button" data-slot="button" class=press(Variant::Ghost, "") data-bd="award">
                {icon(Icon::Award, "")}
                {a.s("give", "Give award")}
            </button>
            <template data-medals="">
                <h2 data-dialog-title="" class="t-heading">{a.s("give-title", "Give an award")}</h2>
                <p data-dialog-description="" class="t-meta">{a.s("give-desc", "Awards on removed content are not refunded.")}</p>
                <div class="bd-medals">{grid}</div>
                <label class="bd-anon">
                    <span>{a.s("anonymous", "Give anonymously")}</span>
                    <input type="checkbox" name="anonymous" />
                </label>
            </template>
        }
    });
    let techs = (!build.technologies.is_empty()).then(|| {
        view! {
            <p class="bd-chips">
                {build.technologies.iter().map(|tech| view! { <span class="bd-tech">{tech.clone()}</span> }).collect_view()}
            </p>
        }
    });
    let tags = (!build.tags.is_empty()).then(|| {
        view! { <p class="bd-chips">{build.tags.iter().map(|tag| badge(["#", tag].concat(), "default")).collect_view()}</p> }
    });
    let repo = build.repo_url.as_deref().and_then(safe).map(|url| {
        view! {
            <a data-slot="button" class=Variant::Default.class(Size::Default) href=url.to_owned() target="_blank" rel="noopener noreferrer">
                {icon(Icon::GitBranch, "")}
                {t.s("view-source", "View Source")}
            </a>
        }
    });
    let demo = build.demo_url.as_deref().and_then(safe).map(|url| {
        view! {
            <a data-slot="button" class=Variant::Default.class(Size::Default) href=url.to_owned() target="_blank" rel="noopener noreferrer">
                {icon(Icon::ExternalLink, "")}
                {t.s("live-demo", "Live Demo")}
            </a>
        }
    });
    let like_hint = (!signed_in).then(|| t.s("sign-in-to-like", "Sign in to like"));
    let level = watch.map(|level| {
        let d = use_t("f-discovery");
        let option = |value: &'static str, words: &'static str| {
            view! { <option value=value selected=value == level>{words}</option> }
        };
        view! {
            <label class="bd-watch">
                {icon(Icon::Eye, "")}
                <span class="sr-only">{d.s("watch-label", "Watch level")}</span>
                <select data-slot="select" data-bd-watch="" data-was=level.to_owned()>
                    {option("nothing", d.s("watch-nothing", "Not watching"))}
                    {option("important", d.s("watch-important", "Important only"))}
                    {option("all", d.s("watch-all", "Everything"))}
                </select>
            </label>
        }
    });
    let feed = (build.visibility == "PUBLIC" && build.published_at.is_some()).then(|| {
        view! {
            <a class="bd-rss" href=["/builds/", &segment(&build.slug), "/rss.xml"].concat() rel="alternate" type="application/rss+xml">
                {icon(Icon::Rss, "")}
                "RSS"
            </a>
        }
    });
    view! {
        <div class="bd-counts">
            <button
                type="button"
                class="bd-like"
                data-bd="like"
                aria-pressed=if build.liked { "true" } else { "false" }
                disabled=!signed_in
                title=like_hint
            >
                {icon(Icon::Heart, "")}
                <b data-likes="" data-n=build.like_count.to_string()>{short(build.like_count)}</b>
            </button>
            <p class="bd-views">
                {icon(Icon::Eye, "")}
                <b>{short(build.view_count)}</b>
            </p>
        </div>
        {(repo.is_some() || demo.is_some()).then(|| view! { <div class="bd-links">{repo}{demo}</div> })}
        {author}
        {owned}
        <div class="bd-awards" data-awards="">
            {given}
            {(rest > 0).then(|| view! { <span class="bd-award">"+"{rest.to_string()}</span> })}
            {give}
        </div>
        {chips}
        {techs}
        {tags}
        <div class="bd-follow">{feed}{level}</div>
    }
}

fn shots(items: &[Shot]) -> Option<impl IntoView + use<>> {
    let t = use_t("build-screenshots");
    let total = items.len();
    (total > 0).then(|| {
        let list = items
            .iter()
            .enumerate()
            .map(|(at, item)| {
                view! {
                    <li>
                        <button
                            type="button"
                            aria-haspopup="dialog"
                            data-bd="shot"
                            data-at=at.to_string()
                            data-title=t
                                .with(
                                    "viewer-title",
                                    "Screenshot {{position}} of {{total}}",
                                    &[("position", &(at + 1)), ("total", &total)],
                                )
                        >
                            <img
                                src=item.url.clone()
                                alt=item.description.clone()
                                width=item.width.to_string()
                                height=item.height.to_string()
                                loading="lazy"
                                decoding="async"
                            />
                        </button>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="bd-shots" aria-labelledby="build-screenshots-heading" data-previous=t.s("previous", "Previous") data-next=t.s("next", "Next")>
                <h2 id="build-screenshots-heading">{t.s("heading", "Screenshots")}</h2>
                <ul>{list}</ul>
            </section>
        }
    })
}

fn paywall(build: &Build, signed_in: bool) -> Option<impl IntoView + use<>> {
    let t = use_t("c-user-builds");
    build.locked.then(|| {
        let price = build.price.unwrap_or(0);
        let words = if signed_in {
            t.with("unlock-for", "Unlock for {{price}}", &[("price", &coins(Locale::current().code, price))])
                .into_owned()
        } else {
            t.s("sign-in-to-unlock", "Sign in to unlock").to_owned()
        };
        view! {
            <section class="bd-wall">
                {icon(Icon::Lock, "bd-wall__lock")}
                <h2>{t.s("premium-build", "Premium build")}</h2>
                <p>{t.s("premium-build-desc", "Unlock the README, source, and live demo for this build.")}</p>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="primary"
                    class=press(Variant::Default, "")
                    data-bd="unlock"
                    data-price=price.to_string()
                    data-words=t.s("unlock-for", "Unlock for {{price}}")
                    disabled=!signed_in
                >
                    {words}
                </button>
            </section>
        }
    })
}

fn readme(build: &Build) -> Option<impl IntoView + use<>> {
    let t = use_t("c-user-builds");
    let text = build.readme.as_deref().filter(|text| !build.locked && !text.is_empty())?;
    Some(view! {
        <section class="bd-readme">
            <h2>{t.s("readme", "README")}</h2>
            <div class="bd-prose" dir="auto" inner_html=markdown::render(text)></div>
        </section>
    })
}

/// `commitLink` (`lib/builds/releases.ts`): a GitHub repository's page for the commit.
fn commit_link(repo: Option<&str>, hash: &str) -> Option<String> {
    if !(7..=40).contains(&hash.len()) || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let url = url::Url::parse(repo?).ok()?;
    let github = matches!(url.host_str(), Some("github.com" | "www.github.com"));
    if !matches!(url.scheme(), "http" | "https") || !github {
        return None;
    }
    let mut parts = url.path_segments()?.filter(|p| !p.is_empty());
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    (!name.is_empty())
        .then(|| ["https://github.com/", owner, "/", name, "/commit/", &hash.to_ascii_lowercase()].concat())
}

/// Nobody but the owner has anything to do in an empty section.
fn releases(versions: &[Release], repo: Option<&str>, owner: bool) -> impl IntoView + use<> {
    let section = (!versions.is_empty() || owner).then(|| release_body(versions, repo, owner));
    view! { <div data-releases="">{section}</div> }
}

fn release(one: &Release, latest: bool, repo: Option<&str>, owner: bool) -> impl IntoView + use<> {
    let t = use_t("build-releases");
    let commit = one.commit_hash.as_deref().filter(|h| !h.is_empty()).map(|hash| {
        let short: String = hash.chars().take(7).collect();
        let words = match commit_link(repo, hash) {
            Some(to) => view! { <a href=to target="_blank" rel="noopener noreferrer">{short}</a> }.into_any(),
            None => short.into_any(),
        };
        view! { " · " {words} }
    });
    view! {
        <li class="bd-release">
            <div class="bd-release__head">
                <div>
                    <h3>
                        <span dir="ltr">{one.version.clone()}</span>
                        {latest.then(|| view! { <span class="bd-badge">{t.s("latest", "Latest")}</span> })}
                    </h3>
                    <p class="t-meta">
                        <time datetime=one.created_at.clone()>{day(&one.created_at)}</time>
                        {commit}
                    </p>
                </div>
                {owner
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                class="bd-icon"
                                data-bd="drop-release"
                                data-id=one.id.clone()
                                data-ask=t.with("delete-title", "Delete {{version}}?", &[("version", &one.version)])
                                aria-label=t.with("delete-release", "Delete release {{version}}", &[("version", &one.version)])
                            >
                                {icon(Icon::Trash2, "")}
                            </button>
                        }
                    })}
            </div>
            {one
                .changelog
                .as_deref()
                .filter(|c| !c.is_empty())
                .map(|text| view! { <div class="bd-prose" dir="auto" inner_html=markdown::render(text)></div> })}
        </li>
    }
}

fn release_body(versions: &[Release], repo: Option<&str>, owner: bool) -> impl IntoView + use<> {
    let t = use_t("build-releases");
    let n = versions.len().saturating_sub(1);
    let mut list = versions.iter();
    let latest = list.next().map(|one| release(one, true, repo, owner));
    let earlier: Vec<_> = list.map(|one| release(one, false, repo, owner)).collect();
    let show = t.with("earlier", "Earlier releases ({{n}})", &[("n", &n)]).into_owned();
    let hide = t.with("hide-earlier", "Hide earlier releases ({{n}})", &[("n", &n)]).into_owned();
    view! {
        <section id="releases" class="bd-releases" aria-labelledby="releases-title">
            <div class="bd-section-head">
                <h2 id="releases-title">{t.s("title", "Releases")}</h2>
                {owner
                    .then(|| {
                        view! {
                            <button type="button" data-slot="button" class=press(Variant::Default, "") data-bd="new-release">
                                {icon(Icon::Plus, "")}
                                {t.s("new-release", "New release")}
                            </button>
                        }
                    })}
            </div>
            {match latest {
                Some(latest) => view! { <ul>{latest}</ul> }.into_any(),
                None => {
                    view! {
                        <p class="bd-note">
                            {t
                                .s(
                                    "empty",
                                    "No releases yet. Publish one to tell the people who watch or bought this build.",
                                )}
                        </p>
                    }
                        .into_any()
                }
            }}
            {(!earlier.is_empty())
                .then(|| {
                    view! {
                        <button type="button" data-slot="button" class=press(Variant::Ghost, "") data-bd="earlier" aria-expanded="false" aria-controls="bd-earlier" data-hide=hide>
                            {show}
                        </button>
                        <ul id="bd-earlier" hidden="">{earlier}</ul>
                    }
                })}
            {owner.then(release_form)}
        </section>
    }
}

/// The New release dialog's body, which the browser opens.
fn release_form() -> impl IntoView + use<> {
    let t = use_t("build-releases");
    let hint = t.with("changelog-hint", "Markdown. {{length}} of {{max}}", &[("length", &"%s"), ("max", &"5000")]);
    view! {
        <template data-release-form="">
            <h2 data-dialog-title="" class="t-heading">{t.s("dialog-title", "New release")}</h2>
            <p data-dialog-description="" class="t-meta">
                {t.s("dialog-description", "Watchers and members who bought this build are told when it is public.")}
            </p>
            <form class="bd-form" data-bd-release="">
                <label>
                    <span>{t.s("version", "Version")}</span>
                    <input data-slot="input" name="version" maxlength="20" autocomplete="off" placeholder="1.1" required="" />
                </label>
                <p class="bd-error" role="alert" data-error="version" hidden=""
                    data-bad=t.s("error-version", "Use letters, digits, dots, plus and hyphens, starting with a letter or digit.")
                    data-taken=t.s("error-version-taken", "This build already has that version.")></p>
                <div class="bd-tabs" role="tablist" aria-label=t.s("changelog-mode", "Changelog view")>
                    <button type="button" role="tab" aria-selected="true" data-mode="write">{t.s("write", "Write")}</button>
                    <button type="button" role="tab" aria-selected="false" data-mode="preview">{t.s("preview", "Preview")}</button>
                </div>
                <label>
                    <span>{t.s("changelog", "What changed")}</span>
                    <textarea data-slot="textarea" name="changelog" rows="6" maxlength="5000"></textarea>
                </label>
                <div class="bd-prose" data-preview="" data-none=t.s("preview-empty", "Nothing to preview yet.") hidden=""></div>
                <p class="t-meta" data-hint="" data-words=hint.clone().into_owned()>{hint.replace("%s", "0")}</p>
                <label>
                    <span>{t.s("commit", "Commit (optional)")}</span>
                    <input data-slot="input" name="commit" maxlength="40" autocomplete="off" spellcheck="false" />
                </label>
                <p class="bd-error" role="alert" data-error="commit" hidden="">{t.s("error-commit", "A commit is 7 to 40 hexadecimal characters.")}</p>
                <div class="bd-form__foot">
                    <button type="button" data-slot="button" class=Variant::Default.class(Size::Default) data-act="dismiss">{t.s("cancel", "Cancel")}</button>
                    <button type="submit" data-slot="button" data-variant="primary" class=Variant::Default.class(Size::Default) disabled="">{t.s("publish", "Publish")}</button>
                </div>
            </form>
        </template>
    }
}

/* ── Comments ────────────────────────────────────────────────────────────── */

fn comment_section(list: &Comments, signed_in: bool) -> impl IntoView + use<> {
    let t = use_t("build-comments");
    let lock = list.can_lock.then(|| {
        let words = if list.locked {
            t.s("open-comments", "Open comments")
        } else {
            t.s("close-comments", "Close comments")
        };
        view! {
            <button type="button" data-slot="button" class=press(Variant::Default, "") data-bd="lock" data-locked=list.locked.to_string()>
                {words}
            </button>
        }
    });
    let composer = if list.composer == "signed-out" || !signed_in {
        view! {
            <p class="bd-note">
                <a href=localized("/login")>{t.s("sign-in", "Sign in")}</a>
                " "
                {t.s("to-leave-a-comment", "to leave a comment.")}
            </p>
        }
        .into_any()
    } else if list.composer == "locked" {
        view! { <p class="bd-note">{t.s("comments-closed", "Comments are closed")}</p> }.into_any()
    } else if list.composer == "restricted" {
        view! { <p class="bd-note">{t.s("cannot-comment", "You cannot comment here")}</p> }.into_any()
    } else {
        view! {
            <form class="bd-compose" data-bd-comment="">
                <p class="bd-replying" data-replying="" data-words=t.s("replying-to", "Replying to {{name}}") hidden="">
                    <span></span>
                    <button type="button" class="bd-small" data-bd="no-reply">{t.s("cancel", "Cancel")}</button>
                </p>
                <input
                    data-slot="input"
                    id="comment-input"
                    name="content"
                    dir="auto"
                    autocomplete="off"
                    maxlength="2000"
                    aria-label=t.s("write-comment", "Write a comment...")
                    placeholder=t.s("write-comment", "Write a comment...")
                    data-reply=t.s("write-reply", "Write a reply...")
                />
                <button type="submit" data-slot="button" class=press(Variant::Default, "bd-send") aria-label=t.s("post-comment", "Post comment") disabled="">
                    {icon(Icon::Send, "")}
                </button>
            </form>
        }
        .into_any()
    };
    let can_reply = list.composer == "open" && signed_in;
    let rows = if list.items.is_empty() {
        view! { <p class="bd-note bd-empty">{t.s("no-comments", "No comments yet. Be the first!")}</p> }.into_any()
    } else {
        view! { <ul class="bd-thread" data-thread="">{comments_of(&list.items, can_reply)}</ul> }.into_any()
    };
    view! {
        <div class="bd-section-head">
            <h2>{t.s("comments", "Comments")}</h2>
            {lock}
        </div>
        {composer}
        {rows}
        {more(list)}
    }
}

fn more(list: &Comments) -> Option<impl IntoView + use<>> {
    let t = use_t("build-comments");
    let cursor = list.next_cursor.clone().filter(|_| list.has_more)?;
    Some(view! {
        <button type="button" data-slot="button" class=press(Variant::Ghost, "bd-more") data-bd="more" data-cursor=cursor>
            {t.s("load-more-comments", "Load more comments")}
        </button>
    })
}

fn comments_of(items: &[Comment], can_reply: bool) -> Vec<AnyView> {
    items.iter().map(|c| comment(c, 0, can_reply)).collect()
}

fn comment(c: &Comment, depth: u8, can_reply: bool) -> AnyView {
    let t = use_t("build-comments");
    let state = c.state.clone().unwrap_or_else(|| "visible".to_owned());
    let deleted = state == "deleted";
    let folded = state == "hidden";
    let name =
        c.user.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| t.s("anonymous", "Anonymous").to_owned());
    let hidden = folded || state == "hidden-own";
    let item = |act: &'static str, words: &'static str, class: &'static str| {
        view! { <button type="button" role="menuitem" class=class data-bd=act>{words}</button> }
    };
    let menu = (c.can_edit || c.can_delete || c.can_hide || c.can_report).then(|| {
        view! {
            <details class="bd-menu">
                <summary aria-label=t
                    .with(
                        "menu-label",
                        "Actions for the comment by {{name}}",
                        &[("name", &c.user.name.clone().unwrap_or_else(|| t.s("someone", "someone").to_owned()))],
                    )>{icon(Icon::MoreHorizontal, "")}</summary>
                <div role="menu" class="surface-overlay" aria-label=t.s("menu-panel", "Comment actions")>
                    {c.can_edit.then(|| item("edit", t.s("edit", "Edit"), ""))}
                    {c.can_hide.then(|| {
                        if hidden { item("unhide", t.s("unhide", "Unhide"), "") } else { item("hide", t.s("hide", "Hide"), "") }
                    })}
                    {c.can_report.then(|| item("report", t.s("report", "Report"), ""))}
                    {c.can_delete.then(|| item("remove", t.s("delete", "Delete"), "bd-danger"))}
                </div>
            </details>
        }
    });
    let avatar = if deleted {
        view! { <span class="bd-nobody" aria-hidden="true"></span> }.into_any()
    } else {
        view! {
            <crate::avatar::UserAvatar src=c.user.image.clone() alt=name.clone() size=32 fallback_name=c.user.name.clone().unwrap_or_default() initials=true />
        }
        .into_any()
    };
    let words = if deleted {
        view! { <p class="bd-gone">{t.s("comment-deleted", "Comment deleted")}</p> }.into_any()
    } else {
        view! {
            {folded
                .then(|| {
                    view! {
                        <p class="bd-folded">
                            <span>{t.s("hidden-by-creator", "Hidden by the creator")}</span>
                            <button type="button" class="bd-small" data-bd="show" aria-expanded="false">{t.s("show", "Show")}</button>
                        </p>
                    }
                })}
            <div data-body="" hidden=folded>
                <p class="bd-words" dir="auto">{c.content.clone()}</p>
                {(state == "hidden-own").then(|| view! { <p class="t-meta">{t.s("hidden-own-note", "The creator hid this comment from others")}</p> })}
                {folded.then(|| view! { <button type="button" class="bd-small" data-bd="collapse" aria-expanded="true">{t.s("collapse", "Collapse")}</button> })}
                {can_reply.then(|| view! { <button type="button" class="bd-small" data-bd="reply">{t.s("reply", "Reply")}</button> })}
            </div>
        }
        .into_any()
    };
    let at = Moment::read(&c.created_at);
    let replies = (!c.replies.is_empty()).then(|| {
        let shown = depth == 0;
        let count = c.reply_count.unwrap_or(0);
        let toggle = (count > c.replies.len() as u64).then(|| {
            let show = t.count("show-replies", "Show {{count}} reply", "Show {{count}} replies", count as usize);
            let label = if shown { t.s("hide-replies", "Hide").to_owned() } else { show.clone().into_owned() };
            view! {
                <button type="button" class="bd-small" data-bd="replies" aria-expanded=shown.to_string() data-show=show.into_owned() data-hide=t.s("hide-replies", "Hide")>
                    {label}
                </button>
            }
        });
        let list: Vec<_> = c.replies.iter().map(|r| comment(r, depth + 1, can_reply)).collect();
        view! {
            {toggle}
            <ul class="bd-replies" hidden=!shown>{list}</ul>
        }
    });
    view! {
        <li class="bd-comment" data-comment=c.id.clone() data-name=name.clone() data-raw=c.content.clone()>
            <div class="bd-comment__row">
                {avatar}
                <div class="bd-comment__what">
                    <p class="bd-comment__by">
                        {(!deleted).then(|| view! { <bdi>{name.clone()}</bdi> })}
                        {at.map(|at| view! { <RelativeTime at=at /> })}
                        {(c.edited && !deleted).then(|| view! { <span class="t-meta">{t.s("edited", "Edited")}</span> })}
                        {menu}
                    </p>
                    {words}
                </div>
            </div>
            {replies}
        </li>
    }
    .into_any()
}

/// `/api/rs/build-comments?id=&limit=&cursor=`: the section again, or, with a cursor, the next rows.
pub fn comments_asks(address: &Address) -> Vec<String> {
    let id = segment(address.query("id").unwrap_or_default());
    let limit = address.query("limit").and_then(|n| n.parse::<u32>().ok()).unwrap_or(20).clamp(1, 50);
    let mut path = ["/api/user-builds/", &id, "/comments?limit=", &limit.to_string()].concat();
    if let Some(cursor) = address.query("cursor") {
        let from: String = url::form_urlencoded::byte_serialize(cursor.as_bytes()).collect();
        path = path + "&cursor=" + &from;
    }
    vec![path]
}

pub fn comments_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let list: Comments = answers.found(0)?;
    let signed_in = use_user().is_some();
    if address.query("cursor").is_some() {
        let can_reply = list.composer == "open" && signed_in;
        let rows = comments_of(&list.items, can_reply);
        return drawn(view! { <ul>{rows}</ul> {more(&list)} });
    }
    drawn(view! { <section>{comment_section(&list, signed_in)}</section> })
}

/// `/api/rs/build-releases?slug=`: the releases again.
pub fn releases_asks(address: &Address) -> Vec<String> {
    vec![["/api/builds/", &segment(address.query("slug").unwrap_or_default()), "/page"].concat()]
}

pub fn releases_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Data::Member(data) = answers.found::<Data>(0)? else { return None };
    let build = &data.build;
    drawn(releases(&build.versions, build.repo_url.as_deref(), build.is_owner))
}

#[cfg(test)]
mod tests {
    use super::{commit_link, safe};

    #[test]
    fn only_a_github_commit_becomes_a_link() {
        let to = commit_link(Some("https://github.com/a/b.git"), "ABCDEF1");
        assert_eq!(to.as_deref(), Some("https://github.com/a/b/commit/abcdef1"));
        assert_eq!(commit_link(Some("https://github.com.evil.example/a/b"), "abcdef1"), None);
        assert_eq!(commit_link(Some("javascript:alert(1)"), "abcdef1"), None);
        assert_eq!(commit_link(Some("https://github.com/a/b"), "nothex!"), None);
    }

    #[test]
    fn a_typed_address_is_of_the_web() {
        assert!(safe("javascript:alert(1)").is_none());
        assert!(safe("https://example.com").is_some());
    }
}
