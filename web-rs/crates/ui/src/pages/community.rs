//! `/c/:slug` for a reader without a session (`app/routes/_site/c.$slug.tsx`, `CommunityColumn.tsx`,
//! `CommunityPlusBody.tsx`): its head, announcements, rules, wiki row, pinned posts and posts, and the tabs a visitor
//! reads. Each tab is a page of its own (`?tab=`). A member's page is React's, and so is a community with anything
//! here that this does not draw: flairs, related communities, the public mod log, alt-text rule, a challenge, a census,
//! a read-along, or listed events once that tab is asked for.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::community_member::{self, Plus};
use super::{Answers, Drawn, Head, community_mod, community_tabs, drawn};
use crate::address::{Address, segment};
use crate::calc::patch;
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{Badges, EmptyState, PageTabs, Post, PostCard, RelativeTime, Tab};
use crate::viewer::use_user;

const TABS: [&str; 7] = ["posts", "events", "fame", "challenge", "census", "top", "mod"];

fn tab(address: &Address) -> &'static str {
    let asked = address.query("tab").unwrap_or_default();
    TABS.into_iter().find(|tab| *tab == asked).unwrap_or("posts")
}

pub fn member_asks(address: &Address) -> Vec<String> {
    community_member::member_asks(address.param("slug"))
}

pub fn asks(address: &Address) -> Vec<String> {
    let slug = segment(address.param("slug"));
    let of = |rest: &str| ["/api/communities/", &slug, rest].concat();
    let mut asks: Vec<String> = ["", "/extras", "/feed", "/challenge", "/census", "/read-alongs"].map(of).into();
    if let Some(flair) = address.query("flair").filter(|_| tab(address) == "posts") {
        asks[2] = of(&["/feed?flair=", &segment(flair)].concat());
    }
    asks.push(["/api/community-pages?communitySlug=", &slug].concat());
    match tab(address) {
        "mod" => asks.extend(community_mod::asks(address)),
        tab => asks.extend(community_tabs::asks(tab, address)),
    }
    asks
}

/// What a tab of a community is told about it. Its own answers begin at [`FIRST`].
#[allow(dead_code)]
pub(super) struct Ctx {
    pub slug: String,
    pub id: String,
    pub name: String,
    pub joined: bool,
    /// `ADMIN` (the owner), `MOD` or `MEMBER`.
    pub role: Option<String>,
    pub is_private: bool,
    pub now: Moment,
    /// `GET /api/communities/:slug/extras`, as it came.
    pub extras: Value,
}

impl Ctx {
    pub fn moderates(&self) -> bool {
        matches!(self.role.as_deref(), Some("ADMIN" | "MOD"))
    }
}

/// Where a tab's own answers begin, after the ones every tab has.
pub(super) const FIRST: usize = 7;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    id: String,
    #[serde(default)]
    joined: bool,
    role: Option<String>,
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
    id: String,
    body: String,
    created_at: String,
    author: Person,
}

#[derive(Deserialize)]
pub(super) struct Person {
    pub(super) id: Option<String>,
    pub(super) image: Option<String>,
    pub(super) name: Option<String>,
    pub(super) handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Extras {
    rules: Vec<Rule>,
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

pub(super) fn posts(items: &[Post], now: Moment) -> Option<AnyView> {
    posts_of(&items.iter().collect::<Vec<_>>(), now)
}

fn posts_of(items: &[&Post], now: Moment) -> Option<AnyView> {
    if !items.iter().all(|post| post.can_draw()) {
        return None;
    }
    let cards = items.iter().map(|post| view! { <div class="feed-card-cv"><PostCard post=post now=now /></div> });
    Some(cards.collect_view().into_any())
}

pub(super) fn name_of(t: T, person: Option<&Person>) -> String {
    person
        .and_then(|p| p.name.clone().or_else(|| p.handle.as_ref().map(|handle| ["@", handle].concat())))
        .unwrap_or_else(|| t.s("someone", "Someone").to_owned())
}

pub fn community(address: &Address, answers: &Answers) -> Option<Drawn> {
    let community: Community = answers.found(0)?;
    if community.locked {
        let head = head(&community);
        return drawn(locked(community)).map(|page| page.with_head(head));
    }
    let extras: Extras = answers.found(1)?;
    let plus: Plus = answers.found(1)?;
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let badges: Badges = answers.found(answers.0.len().checked_sub(1)?).unwrap_or_default();
    provide_context(Arc::new(badges));
    let ctx = Ctx {
        slug: community.slug.clone(),
        id: community.id.clone(),
        name: community.name.clone(),
        joined: community.joined,
        role: community.role.clone(),
        is_private: community.is_private,
        now,
        extras: answers.found(1)?,
    };
    // The mod tools are only for who moderates; the address alone opens the posts.
    let tab = match tab(address) {
        "mod" if !ctx.moderates() => "posts",
        tab => tab,
    };
    let panel = match tab {
        "posts" => {
            let feed: Feed = answers.found(2)?;
            // A flair's posts stand alone; otherwise the pinned ones lead and are not said twice.
            let flair = address.query("flair");
            let held: &[Post] = if flair.is_some() { &[] } else { &feed.pinned };
            let rest: Vec<&Post> = feed.items.iter().filter(|post| !held.iter().any(|pin| pin.id == post.id)).collect();
            let pinned = posts(held, now)?;
            let list = posts_of(&rest, now)?;
            let nothing = rest.is_empty() && held.is_empty();
            let filter = community_member::filter(&plus, &ctx, flair);
            view! {
                {filter}
                {(!held.is_empty())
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
                        let t = use_t("f-communities-plus");
                        let words = match flair {
                            Some(_) => t.s("no-flair-posts", "No posts with this flair yet."),
                            None => t.s("no-posts-yet", "No posts yet. Be the first!"),
                        };
                        view! { <EmptyState description=words.to_owned() /> }.into_any()
                    }
                    false => list,
                }}
            }
            .into_any()
        }
        "events" => community_tabs::events(&ctx, answers)?,
        "fame" => community_tabs::fame(&ctx, answers)?,
        "challenge" => community_tabs::challenge(&ctx, answers)?,
        "census" => community_tabs::census(&ctx, answers)?,
        "mod" => community_mod::panel(&ctx, address, answers)?,
        _ => community_tabs::top(&ctx, answers)?,
    };
    let reading = community_tabs::reading(&ctx, answers)?;
    let pages =
        answers.found::<Value>(6).and_then(|v| v.get("pages").and_then(Value::as_array).map(Vec::len)).unwrap_or(0);
    let head = head(&community);
    let member = use_user().map(|user| {
        let under = community_member::standing(answers);
        Member {
            actions: community_member::actions(&ctx, under.as_ref().is_some_and(|u| u.banned), &user),
            standing: community_member::standing_line(under.as_ref()),
            handover: community_member::handover(answers, &ctx),
            composer: community_member::composer(&plus, &ctx, under.as_ref(), user.image.clone()),
        }
    });
    let notes = community_member::notes(&plus, &ctx);
    drawn(view(community, extras.rules, pages, tab, reading, panel, member, notes)).map(|page| page.with_head(head))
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

/// What only a member's page has.
struct Member {
    actions: AnyView,
    standing: Option<AnyView>,
    handover: Option<AnyView>,
    composer: AnyView,
}

#[allow(clippy::too_many_arguments)]
fn view(
    c: Community,
    rules: Vec<Rule>,
    pages: usize,
    tab: &'static str,
    reading: AnyView,
    panel: AnyView,
    member: Option<Member>,
    notes: AnyView,
) -> impl IntoView {
    let t = use_t("feed");
    let plus = use_t("f-communities-plus");
    let base = ["/c/", &segment(&c.slug)].concat();
    let moderates = matches!(c.role.as_deref(), Some("ADMIN" | "MOD"));
    let tabs = [
        ("f-communities-plus", "tab-posts", "Posts"),
        ("community-events", "tab-events", "Events"),
        ("f-communities-plus", "tab-fame", "Hall of fame"),
        ("f-communities-plus", "tab-challenge", "Challenge"),
        ("f-communities-plus", "tab-census", "Census"),
        ("f-communities-plus", "tab-top", "Top contributors"),
        ("f-communities-plus", "tab-mod", "Mod tools"),
    ]
    .into_iter()
    .zip(TABS)
    .filter(|(_, id)| *id != "mod" || moderates)
    .map(|((namespace, key, english), id)| Tab {
        label: use_t(namespace).s(key, english).to_owned(),
        to: match id {
            "posts" => base.clone(),
            "mod" => [&base, "?tab=mod&sub=queue#mod"].concat(),
            _ => [&base, "?tab=", id].concat(),
        },
        current: id == tab,
    })
    .collect();
    let style = patch::colour(c.color.as_deref(), &c.name);
    let band = band(&c);
    let wiki = (pages > 0 || moderates).then(|| {
        let w = use_t("community-wiki");
        let count = w.count("row-count", "{{count}} page", "{{count}} pages", pages).into_owned();
        view! {
            <a class="cp-wiki row-hover" href=localized(&[&base, "/wiki"].concat())>
                <strong>{w.s("row-title", "Wiki")}</strong>
                <span class="t-meta">{count} {icon(Icon::ChevronRight, "h-4 w-4 rtl:-scale-x-100")}</span>
            </a>
        }
    });
    let announcements = (!c.announcements.is_empty() || moderates).then(|| {
        let feed = use_t("feed");
        let rows = c
            .announcements
            .iter()
            .map(|a| {
                let at = Moment::read(&a.created_at);
                let delete = moderates.then(|| {
                    view! {
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="ghost"
                            data-size="icon-sm"
                            class=Variant::Ghost.class(Size::IconSm)
                            data-act="unannounce"
                            data-id=a.id.clone()
                            aria-label=feed.s("delete", "Delete")
                            title=feed.s("delete", "Delete")
                        >
                            {icon(Icon::X, "")}
                        </button>
                    }
                });
                view! {
                    <li class="flex items-start gap-2">
                        <div class="min-w-0 flex-1">
                            <p class="t-meta">
                                <bdi>{name_of(t, Some(&a.author))}</bdi>
                                " · "
                                {at.map(|at| view! { <RelativeTime at=at /> })}
                            </p>
                            <p class="whitespace-pre-wrap break-words" dir="auto">{a.body.clone()}</p>
                        </div>
                        {delete}
                    </li>
                }
            })
            .collect_view();
        let none = c.announcements.is_empty().then(|| {
            view! { <p class="t-meta">{t.s("no-announcements", "No announcements yet.")}</p> }
        });
        let post = moderates.then(|| {
            view! {
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="sm"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="announce"
                >
                    {icon(Icon::Megaphone, "")}
                    " "
                    {t.s("post-announcement", "Post")}
                </button>
            }
        });
        view! {
            <section class="cp-news">
                <h2 class="t-label">{icon(Icon::Megaphone, "h-4 w-4")} {t.s("announcements", "Announcements")}</h2>
                {post}
                <ul>{rows}</ul>
                {none}
            </section>
        }
    });
    let ruled = (!rules.is_empty()).then(|| {
        let r = use_t("community-rules");
        let count = rules.len();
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
                <summary>{r.count("rules-link", "Rules ({{count}})", "Rules ({{count}})", count).into_owned()}</summary>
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
    // A member's RSS is in the More menu.
    let (act, standing, handover, composer) = match member {
        Some(m) => (m.actions, m.standing, m.handover, Some(m.composer)),
        None => {
            let join = view! {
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
            };
            (view! { {join} {rss} }.into_any(), None, None, None)
        }
    };
    view! {
        <div
            data-slot="site-main-column"
            class="cp-page w-full min-w-0 pb-dock"
            style=style
            data-community-page=c.slug.clone()
            data-community-id=c.id.clone()
            data-name=c.name.clone()
            data-about=c.description.clone()
            data-rss=(!c.is_private).then(|| [&base, "/rss.xml"].concat())
            data-joined=c.joined.then_some("")
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            {back(t)}
            <header class="cp-head">
                {band}
                <div class="cp-plate">
                    <h1 class="cp-title" dir="auto">{c.name.clone()}</h1>
                    <p class="cp-meta">{counts(t, c.member_count, Some(c.post_count))} {game}</p>
                    {c
                        .description
                        .clone()
                        .filter(|d| !d.is_empty())
                        .map(|d| view! { <p class="cp-about" dir="auto">{d}</p> })}
                    <div class="cp-act">{act}</div>
                </div>
            </header>
            <div class="cp-column">
                {wiki}
                {announcements}
                {ruled}
                {standing}
                {handover}
                {notes}
                {reading}
                {composer}
                <div class="cp-tabs">
                    <PageTabs label=plus.s("tabs-label", "Community sections") tabs=tabs />
                </div>
                {panel}
            </div>
        </div>
    }
}
