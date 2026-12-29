//! `/c/:slug` for a reader without a session (`app/routes/_site/c.$slug.tsx`, `CommunityColumn.tsx`,
//! `CommunityPlusBody.tsx`): its head, announcements, rules, wiki row, pinned posts and posts, and the tabs a visitor
//! reads. Each tab is a page of its own (`?tab=`). A member's page is React's, and so is a community with anything
//! here that this does not draw: flairs, related communities, the public mod log, alt-text rule, a challenge, a census,
//! a read-along, or listed events once that tab is asked for.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::patch;
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{Badges, EmptyState, PageTabs, Post, PostCard, RelativeTime, Tab};

const TABS: [&str; 6] = ["posts", "events", "fame", "challenge", "census", "top"];

fn tab(address: &Address) -> &'static str {
    let asked = address.query("tab").unwrap_or_default();
    TABS.into_iter().find(|tab| *tab == asked).unwrap_or("posts")
}

pub fn asks(address: &Address) -> Vec<String> {
    let slug = segment(address.param("slug"));
    let of = |rest: &str| ["/api/communities/", &slug, rest].concat();
    let mut asks: Vec<String> = ["", "/extras", "/feed", "/challenge", "/census", "/read-alongs"].map(of).into();
    asks.push(["/api/community-pages?communitySlug=", &slug].concat());
    match tab(address) {
        "events" => asks.extend(["/events", "/events?when=past"].map(of)),
        "fame" => asks.push(of("/starboard")),
        "top" => asks.push(of("/contributors")),
        _ => {}
    }
    asks
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    is_private: bool,
    member_count: usize,
    #[serde(default)]
    post_count: usize,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    announcements: Vec<Announcement>,
    game: Option<Game>,
}

#[derive(Deserialize)]
struct Game {
    id: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    body: String,
    created_at: String,
    author: Person,
}

#[derive(Deserialize)]
struct Person {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Extras {
    flairs: Vec<Value>,
    sisters: Vec<Value>,
    rules: Vec<Rule>,
    public_mod_log: bool,
    require_image_alt: bool,
}

#[derive(Deserialize)]
struct Rule {
    title: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Feed {
    items: Vec<Post>,
    #[serde(default)]
    pinned: Vec<Post>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Starred {
    items: Vec<Post>,
    has_more: bool,
}

#[derive(Deserialize)]
struct Contributor {
    #[serde(default)]
    user: Option<Person>,
    #[serde(default)]
    stars: usize,
    #[serde(default)]
    wins: usize,
}

/// Whether the answer's `key` holds nothing.
fn none_of(answers: &Answers, at: usize, key: &str) -> Option<bool> {
    let answer: Value = answers.found(at)?;
    Some(match answer.get(key) {
        Some(Value::Array(list)) => list.is_empty(),
        other => other.is_none_or(Value::is_null),
    })
}

fn posts(items: &[Post], now: Moment) -> Option<AnyView> {
    if !items.iter().all(|post| post.can_draw(None, now)) {
        return None;
    }
    let cards = items.iter().map(|post| view! { <div class="feed-card-cv"><PostCard post=post now=now /></div> });
    Some(cards.collect_view().into_any())
}

fn name_of(t: T, person: Option<&Person>) -> String {
    person
        .and_then(|p| p.name.clone().or_else(|| p.handle.as_ref().map(|handle| ["@", handle].concat())))
        .unwrap_or_else(|| t.s("someone", "Someone").to_owned())
}

fn empty(title: &str, description: &str) -> AnyView {
    view! { <EmptyState title=title.to_owned() description=description.to_owned() /> }.into_any()
}

pub fn community(address: &Address, answers: &Answers) -> Option<Drawn> {
    let community: Community = answers.found(0)?;
    if community.locked {
        let head = head(&community);
        return drawn(locked(community)).map(|page| page.with_head(head));
    }
    let extras: Extras = answers.found(1)?;
    if !extras.flairs.is_empty()
        || !extras.sisters.is_empty()
        || extras.public_mod_log
        || extras.require_image_alt
        || !none_of(answers, 3, "challenge")?
        || !none_of(answers, 4, "census")?
        || !none_of(answers, 5, "readAlongs")?
    {
        return None;
    }
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let badges: Badges = answers.found(answers.0.len().checked_sub(1)?).unwrap_or_default();
    provide_context(Arc::new(badges));
    let plus = use_t("f-communities-plus");
    let tab = tab(address);
    let panel = match tab {
        "posts" => {
            let feed: Feed = answers.found(2)?;
            let pinned = posts(&feed.pinned, now)?;
            let list = posts(&feed.items, now)?;
            let nothing = feed.items.is_empty() && feed.pinned.is_empty();
            view! {
                {(!feed.pinned.is_empty())
                    .then(|| {
                        view! {
                            <section class="cp-pinned">
                                <h2 class="t-label">{use_t("community-pins").s("block-title", "Pinned")}</h2>
                                {pinned}
                            </section>
                        }
                    })}
                {match nothing {
                    true => {
                        let words = use_t("f-communities-plus").s("no-posts-yet", "No posts yet. Be the first!");
                        view! { <EmptyState description=words.to_owned() /> }.into_any()
                    }
                    false => list,
                }}
            }
            .into_any()
        }
        "events" => {
            if !none_of(answers, 7, "events")? || !none_of(answers, 8, "events")? {
                return None;
            }
            let t = use_t("community-events");
            empty(
                t.s("empty-title", "No events yet"),
                t.s("empty-member", "When a moderator hosts an event, it will be listed here."),
            )
        }
        "fame" => {
            let starred: Starred = answers.found(7)?;
            if starred.has_more {
                return None;
            }
            match starred.items.is_empty() {
                true => empty(
                    plus.s("fame-empty", "No hall of fame posts yet"),
                    plus.s("fame-empty-desc", "React with ⭐ on a great post to help it get here."),
                ),
                false => posts(&starred.items, now)?,
            }
        }
        "challenge" => empty(
            plus.s("challenge-none", "No challenge right now"),
            plus.s("challenge-none-desc", "When the mods post a prompt, you can enter and vote here."),
        ),
        "census" => empty(
            plus.s("census-none", "No census yet"),
            plus.s("census-none-desc", "When the mods run a community survey, it appears here."),
        ),
        _ => {
            #[derive(Deserialize)]
            struct Top {
                contributors: Vec<Contributor>,
            }
            let top: Top = answers.found(7)?;
            if top.contributors.is_empty() {
                empty(
                    plus.s("top-empty", "No top contributors yet"),
                    plus.s("top-empty-desc", "Hall of fame posts and challenge wins earn a place here. Updated daily."),
                )
            } else {
                let rows = top
                    .contributors
                    .iter()
                    .map(|c| {
                        let stats = plus.with(
                            "top-stats",
                            "{{stars}} hall of fame posts · {{wins}} challenge wins",
                            &[("stars", &c.stars.to_string()), ("wins", &c.wins.to_string())],
                        );
                        view! {
                            <li>
                                <bdi>{name_of(use_t("feed"), c.user.as_ref())}</bdi>
                                <span class="t-meta">{stats.into_owned()}</span>
                            </li>
                        }
                    })
                    .collect_view();
                let hint = plus
                    .s("top-hint", "Ranked by hall of fame posts and challenge wins, not post counts. Updated daily.");
                view! { <p class="t-meta">{hint}</p><ol class="cp-top">{rows}</ol> }.into_any()
            }
        }
    };
    let pages =
        answers.found::<Value>(6).and_then(|v| v.get("pages").and_then(Value::as_array).map(Vec::len)).unwrap_or(0);
    let head = head(&community);
    drawn(view(community, extras.rules, pages, tab, panel)).map(|page| page.with_head(head))
}

/// `head()` of the route.
fn head(c: &Community) -> Head {
    let path = ["/c/", &segment(&c.slug)].concat();
    let title = [c.name.as_str(), " — community | RMH Studios"].concat();
    let ground = Some(patch::ground(c.color.as_deref(), &c.name));
    if c.is_private {
        return Head {
            title: [c.name.as_str(), " | Communities"].concat(),
            path,
            hidden: true,
            ground,
            ..Head::default()
        };
    }
    let counted = |n: usize, word: &str| [n.to_string().as_str(), " ", word, if n == 1 { "" } else { "s" }].concat();
    let description = c.description.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| {
        let (members, posts) = (counted(c.member_count, "member"), counted(c.post_count, "post"));
        let counts = [members.as_str(), " and ", &posts].concat();
        [&c.name, " on RMH Studios — ", &counts, "."].concat()
    });
    let feed = Some(([c.name.as_str(), " — RMH Studios"].concat(), [&path, "/rss.xml"].concat()));
    Head { title, description, path, feed, ground, ..Head::default() }
}

/// The community's quilt, five blocks wide, its mark on it.
fn band(c: &Community) -> AnyView {
    let art = patch::svg(&c.name);
    let mark = c
        .icon
        .clone()
        .filter(|icon| !icon.is_empty())
        .unwrap_or_else(|| c.name.trim().chars().next().into_iter().flat_map(char::to_uppercase).collect());
    view! {
        <div class="cp-band" aria-hidden="true">
            {(0..5).map(|_| view! { <span inner_html=art.clone()></span> }).collect_view()}
            <span class="cp-eye">{mark}</span>
        </div>
    }
    .into_any()
}

fn counts(t: T, members: usize, posts: Option<usize>) -> AnyView {
    let say = |key, one, other, n: usize| t.count(key, one, other, n).replace("{{formatted}}", &n.to_string());
    let members = say("members-count", "{{formatted}} member", "{{formatted}} members", members);
    let posts = posts.map(|n| say("posts-count", "{{formatted}} post", "{{formatted}} posts", n));
    view! {
        <span>{icon(Icon::Users, "h-3.5 w-3.5")} {members}</span>
        {posts.map(|posts| view! { <span>{icon(Icon::MessageSquare, "h-3.5 w-3.5")} {posts}</span> })}
    }
    .into_any()
}

fn sign_in(slug: &str) -> String {
    localized(&["/login?callbackURL=%2Fc%2F", slug].concat())
}

fn back(t: T) -> AnyView {
    view! {
        <div class="page-heading__meta py-3">
            <a class="page-heading__back" href=localized("/communities")>
                {icon(Icon::ArrowLeft, "")}
                <span>{t.s("back-to-communities", "Back to communities")}</span>
            </a>
        </div>
    }
    .into_any()
}

/// A private community, from outside: that it is there, and the way in.
fn locked(c: Community) -> impl IntoView {
    let t = use_t("feed");
    let plus = use_t("f-communities-plus");
    let style = patch::colour(c.color.as_deref(), &c.name);
    let band = band(&c);
    view! {
        <div data-slot="site-main-column" class="cp-page w-full min-w-0 pb-dock" data-locked="" style=style>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            {back(t)}
            <header class="cp-head">
                {band}
                <div class="cp-plate">
                    <h1 class="cp-title" dir="auto">{c.name}</h1>
                    <p class="cp-meta">
                        <span>{icon(Icon::Lock, "h-3.5 w-3.5")} {plus.s("locked-badge", "Private")}</span>
                        {counts(t, c.member_count, None)}
                    </p>
                    {c
                        .description
                        .filter(|d| !d.is_empty())
                        .map(|d| view! { <p class="cp-about" dir="auto">{d}</p> })}
                    <p class="cp-about">
                        {plus
                            .s(
                                "locked-explainer",
                                "This is a private community. Its posts, members and events are only visible to members.",
                            )}
                    </p>
                    <div class="cp-act">
                        <a
                            data-slot="button"
                            data-variant="primary"
                            data-size="default"
                            class=Variant::Primary.class(Size::Default)
                            href=sign_in(&c.slug)
                        >
                            {plus.s("request-signin", "Sign in to request to join")}
                        </a>
                    </div>
                </div>
            </header>
        </div>
    }
}

fn view(c: Community, rules: Vec<Rule>, pages: usize, tab: &'static str, panel: AnyView) -> impl IntoView {
    let t = use_t("feed");
    let plus = use_t("f-communities-plus");
    let base = ["/c/", &segment(&c.slug)].concat();
    let tabs = [
        ("f-communities-plus", "tab-posts", "Posts"),
        ("community-events", "tab-events", "Events"),
        ("f-communities-plus", "tab-fame", "Hall of fame"),
        ("f-communities-plus", "tab-challenge", "Challenge"),
        ("f-communities-plus", "tab-census", "Census"),
        ("f-communities-plus", "tab-top", "Top contributors"),
    ]
    .into_iter()
    .zip(TABS)
    .map(|((namespace, key, english), id)| Tab {
        label: use_t(namespace).s(key, english).to_owned(),
        to: match id {
            "posts" => base.clone(),
            _ => [&base, "?tab=", id].concat(),
        },
        current: id == tab,
    })
    .collect();
    let style = patch::colour(c.color.as_deref(), &c.name);
    let band = band(&c);
    let wiki = (pages > 0).then(|| {
        let w = use_t("community-wiki");
        let count = w.count("row-count", "{{count}} page", "{{count}} pages", pages).into_owned();
        view! {
            <a class="cp-wiki row-hover" href=localized(&[&base, "/wiki"].concat())>
                <strong>{w.s("row-title", "Wiki")}</strong>
                <span class="t-meta">{count} {icon(Icon::ChevronRight, "h-4 w-4 rtl:-scale-x-100")}</span>
            </a>
        }
    });
    let announcements = (!c.announcements.is_empty()).then(|| {
        let rows = c
            .announcements
            .iter()
            .map(|a| {
                let at = Moment::read(&a.created_at);
                view! {
                    <li>
                        <p class="t-meta">
                            <bdi>{name_of(t, Some(&a.author))}</bdi>
                            " · "
                            {at.map(|at| view! { <RelativeTime at=at /> })}
                        </p>
                        <p dir="auto">{a.body.clone()}</p>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="cp-news">
                <h2 class="t-label">{icon(Icon::Megaphone, "h-4 w-4")} {t.s("announcements", "Announcements")}</h2>
                <ul>{rows}</ul>
            </section>
        }
    });
    let ruled = (!rules.is_empty()).then(|| {
        let r = use_t("community-rules");
        let count = rules.len().to_string();
        let rows = rules
            .into_iter()
            .map(|rule| {
                view! {
                    <li>
                        <strong dir="auto">{rule.title}</strong>
                        {rule.description.map(|d| view! { <p dir="auto">{d}</p> })}
                    </li>
                }
            })
            .collect_view();
        view! {
            <details class="cp-rules">
                <summary>{r.with("rules-link", "Rules ({{count}})", &[("count", &count)]).into_owned()}</summary>
                <ol aria-label=r.s("rules-label", "Community rules")>{rows}</ol>
            </details>
        }
    });
    let game = c.game.map(|game| {
        let words = t.with("community-official-for", "Official community for {{title}}", &[("title", &game.title)]);
        view! {
            <a class="underline" href=localized(&["/games/", &game.id].concat())>
                {icon(Icon::Gamepad2, "h-3.5 w-3.5")}
                {words.into_owned()}
            </a>
        }
    });
    let rss = (!c.is_private).then(|| {
        view! {
            <a
                data-slot="button"
                data-variant="default"
                data-size="default"
                class=Variant::Default.class(Size::Default)
                href=[&base, "/rss.xml"].concat()
                data-native=""
            >
                {icon(Icon::Rss, "h-4 w-4")}
                " RSS"
            </a>
        }
    });
    view! {
        <div data-slot="site-main-column" class="cp-page w-full min-w-0 pb-dock" style=style>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            {back(t)}
            <header class="cp-head">
                {band}
                <div class="cp-plate">
                    <h1 class="cp-title" dir="auto">{c.name}</h1>
                    <p class="cp-meta">{counts(t, c.member_count, Some(c.post_count))} {game}</p>
                    {c
                        .description
                        .filter(|d| !d.is_empty())
                        .map(|d| view! { <p class="cp-about" dir="auto">{d}</p> })}
                    <div class="cp-act">
                        <a
                            data-slot="button"
                            data-variant="primary"
                            data-size="default"
                            class=Variant::Primary.class(Size::Default)
                            href=sign_in(&c.slug)
                        >
                            {icon(Icon::Plus, "h-4 w-4")}
                            " "
                            {t.s("join", "Join")}
                        </a>
                        {rss}
                    </div>
                </div>
            </header>
            <div class="cp-column">
                {wiki}
                {announcements}
                {ruled}
                <div class="cp-tabs">
                    <PageTabs label=plus.s("tabs-label", "Community sections") tabs=tabs />
                </div>
                {panel}
            </div>
        </div>
    }
}
