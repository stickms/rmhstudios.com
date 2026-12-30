//! /feeds, /feeds/$id and /lists/$id (`components/discovery/`, `components/lists/`). A feed is a recipe: each is shown
//! as what it gathers (its tags, words and people), set large, and its own page leads with the recipe and then pours
//! out the posts. A list is the same with faces.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::avatar::{initials_of, proxied};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early, poster};
use crate::link::localized;
use crate::ui::{Badges, EmptyState, PageTabs, Post, PostCard, RelativeTime, Size, Tab, Variant};
use crate::viewer::use_user;

const TABS: [&str; 4] = ["feeds", "lists", "searches", "alerts"];

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Feed {
    id: String,
    kind: String,
    query: Option<String>,
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    keywords: Vec<String>,
    people: Vec<String>,
    people_count: usize,
    is_public: bool,
    subscriber_count: usize,
    is_owner: bool,
    subscribed: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Feeds {
    mine: Vec<Feed>,
    subscribed: Vec<Feed>,
    popular: Vec<Feed>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct List {
    id: String,
    name: String,
    bio: Option<String>,
    visibility: String,
    pinned: bool,
    member_count: usize,
    is_owner: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Lists {
    lists: Vec<List>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

impl Person {
    fn shown(&self) -> String {
        self.name.clone().filter(|n| !n.is_empty()).or_else(|| self.handle.clone()).unwrap_or_default()
    }

    fn href(&self) -> String {
        let at = self.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&self.id);
        localized(&["/u/", &segment(at)].concat())
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SavedSearch {
    id: String,
    query: String,
    alerts: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Searches {
    saved: Vec<SavedSearch>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Alert {
    id: String,
    query: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Alerts {
    alerts: Vec<Alert>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    feed: Feed,
    items: Vec<Post>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Detail {
    list: List,
    members: Vec<Person>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    #[serde(default)]
    content: String,
    created_at: String,
    author: Person,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    items: Vec<Line>,
    next_cursor: Option<String>,
}

fn tab(address: &Address) -> &'static str {
    let given = address.query("tab");
    TABS.iter().copied().find(|t| given == Some(t)).unwrap_or("feeds")
}

pub fn index_asks(address: &Address) -> Vec<String> {
    vec![
        match tab(address) {
            "lists" => "/api/lists",
            "searches" => "/api/search/saved",
            "alerts" => "/api/discovery/alerts",
            _ => "/api/feeds",
        }
        .to_owned(),
    ]
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/feeds/", &segment(address.param("id"))].concat()]
}

/// The next page of a feed's posts.
pub fn more_asks(address: &Address) -> Vec<String> {
    let path = ["/api/feeds/", &segment(address.query("id").unwrap_or_default())].concat();
    vec![[&path, "?cursor=", &segment(address.query("cursor").unwrap_or_default())].concat()]
}

pub fn list_asks(address: &Address) -> Vec<String> {
    let path = ["/api/lists/", &segment(address.param("id"))].concat();
    vec![path.clone(), path + "/feed"]
}

pub fn list_more_asks(address: &Address) -> Vec<String> {
    let path = ["/api/lists/", &segment(address.query("id").unwrap_or_default()), "/feed?cursor="].concat();
    vec![path + &segment(address.query("cursor").unwrap_or_default())]
}

fn hue(text: &str) -> u32 {
    text.bytes().fold(3u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into())) % 360
}

fn people_words(count: usize) -> String {
    use_t("f-discovery").count("feeds-people-count", "{{count}} person", "{{count}} people", count).into_owned()
}

/// What a feed gathers, each as a word of its own.
fn recipe(feed: &Feed) -> impl IntoView + use<> {
    let mut bits: Vec<(&'static str, String)> = Vec::new();
    bits.extend(feed.query.iter().filter(|q| !q.is_empty()).map(|q| ("query", q.clone())));
    bits.extend(feed.tags.iter().map(|t| ("tag", format!("#{t}"))));
    bits.extend(feed.keywords.iter().map(|k| ("word", k.clone())));
    let people = feed.people_count;
    view! {
        <span class="recipe">
            {bits
                .into_iter()
                .take(8)
                .map(|(kind, words)| view! { <span class=["bit bit-", kind].concat() dir="auto">{words}</span> })
                .collect_view()}
            {(people > 0).then(|| view! { <span class="bit bit-people">{people_words(people)}</span> })}
        </span>
    }
}

fn card(feed: &Feed) -> impl IntoView + use<> {
    let t = use_t("f-discovery");
    let count = feed.subscriber_count;
    let readers = feed
        .is_public
        .then(|| t.count("feeds-subscribers", "{{count}} subscriber", "{{count}} subscribers", count).into_owned());
    view! {
        <li class="mix" style=format!("--own:{}", hue(&feed.id))>
            <a href=localized(&["/feeds/", &segment(&feed.id)].concat())>
                {recipe(feed)}
                <b class="mix-name" dir="auto">{feed.name.clone()}</b>
                {readers.map(|words| view! { <span class="t-meta">{words}</span> })}
            </a>
        </li>
    }
}

fn button(act: &'static str, variant: Variant, glyph: Icon, words: &str) -> AnyView {
    view! {
        <button type="button" data-slot="button" data-variant=variant.name() class=variant.class(Size::Sm) data-act=act>
            {icon(glyph, "")}
            {words.to_owned()}
        </button>
    }
    .into_any()
}

/// The form of a feed: new, or one being changed (`components/discovery/FeedForm.tsx`).
/// With `open` it is the page's own blank recipe, filled where it stands.
fn form(initial: Option<&Feed>, submit: &str, open: bool) -> impl IntoView + use<> {
    let t = use_t("f-discovery");
    let field = |name: &'static str, label: String, value: String, max: Option<u32>| {
        view! {
            <label class=["f-", name].concat()>
                <span>{label}</span>
                <input name=name data-slot="input" maxlength=max.map(|m| m.to_string()) value=value />
            </label>
        }
    };
    let text =
        |key: &'static str, english: &'static str, max: u32| t.s(key, english).replace("{{max}}", &max.to_string());
    let joined = |all: Option<&Vec<String>>| all.map(|a| a.join(", ")).unwrap_or_default();
    view! {
        <form
            class="feed-form"
            class:recipe-form=open
            data-feed-form=initial.map(|f| f.id.clone()).unwrap_or_default()
            hidden=!open
        >
            {field(
                "name",
                t.s("form-name", "Feed name").to_owned(),
                initial.map(|f| f.name.clone()).unwrap_or_default(),
                Some(60),
            )}
            {field(
                "description",
                t.s("form-description", "Description (optional)").to_owned(),
                initial.and_then(|f| f.description.clone()).unwrap_or_default(),
                Some(200),
            )}
            {field(
                "tags",
                text("form-tags", "Tags, comma separated (up to {{max}})", 5),
                joined(initial.map(|f| &f.tags)),
                None,
            )}
            {field(
                "people",
                text("form-people", "People as @handles, comma separated (up to {{max}})", 10),
                joined(initial.map(|f| &f.people)),
                None,
            )}
            {field(
                "keywords",
                text("form-keywords", "Keywords, comma separated (up to {{max}}, recent posts only)", 5),
                joined(initial.map(|f| &f.keywords)),
                None,
            )}
            <label class="feed-public">
                <input type="checkbox" name="public" data-slot="checkbox" checked=initial.is_some_and(|f| f.is_public) />
                <span>{t.s("form-public", "Let others find and subscribe to this feed")}</span>
            </label>
            <div class="feed-send">
                {(!open)
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="ghost"
                                class=Variant::Ghost.class(Size::Sm)
                                data-act="cancel"
                            >
                                {t.s("cancel", "Cancel")}
                            </button>
                        }
                    })}
                <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm)>
                    {submit.to_owned()}
                </button>
            </div>
        </form>
    }
}

fn section(title: &str, items: &[Feed]) -> Option<impl IntoView + use<>> {
    (!items.is_empty()).then(|| {
        let cards = items.iter().map(card).collect_view();
        view! {
            <section>
                <h2>{title.to_owned()}</h2>
                <ul class="mixes">{cards}</ul>
            </section>
        }
    })
}

fn feeds_tab(found: Feeds) -> AnyView {
    let t = use_t("f-discovery");
    // Nothing of their own yet: the blank recipe is the page, and others' feeds follow it.
    let blank = found.mine.is_empty() && found.subscribed.is_empty();
    let few = found.mine.len() + found.subscribed.len() + found.popular.len() < 3;
    let new = (!blank).then(|| {
        view! {
            <div class="tab-acts">{button("new-feed", Variant::Primary, Icon::Plus, t.s("feeds-new", "New feed"))}</div>
        }
    });
    let ask = blank.then(|| {
        view! {
            <p class="blank-ask">
                {t
                    .s(
                        "feeds-empty-body",
                        "A feed gathers posts by people, tags and words you choose. Make the first one.",
                    )}
            </p>
        }
    });
    view! {
        {new}
        {ask}
        {form(None, t.s("feeds-create", "Create feed"), blank)}
        <div class="mix-rows" class:few=few>
            {section(t.s("feeds-mine", "Your feeds"), &found.mine)}
            {section(t.s("feeds-subscribed", "Subscribed"), &found.subscribed)}
            {section(t.s("feeds-popular", "Popular feeds"), &found.popular)}
        </div>
    }
    .into_any()
}

fn list_words(list: &List) -> (String, &'static str) {
    let t = use_t("c-lists");
    let members = t.count("member-count", "{{count}} member", "{{count}} members", list.member_count).into_owned();
    let seen = if list.visibility == "UNLISTED" {
        t.s("visibility-unlisted", "Unlisted")
    } else {
        t.s("visibility-private", "Private")
    };
    (members, seen)
}

fn lists_tab(found: Lists) -> AnyView {
    let t = use_t("c-lists");
    let name = t.s("name-placeholder", "List name");
    let new = use_t("f-discovery").s("lists-new", "New list");
    let none = found.lists.is_empty();
    let mixes = found
        .lists
        .iter()
        .map(|list| {
            let (members, seen) = list_words(list);
            view! {
                <li class="mix" style=format!("--own:{}", hue(&list.id))>
                    <a href=localized(&["/lists/", &segment(&list.id)].concat())>
                        <b class="mix-n" aria-hidden="true">{list.member_count.to_string()}</b>
                        <b class="mix-name" dir="auto">{list.name.clone()}</b>
                        <span class="t-meta">
                            {members} " · " {seen} {list.pinned.then(|| view! { " · " {t.s("pinned", "Pinned")} })}
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        {(!none).then(|| view! { <div class="tab-acts">{button("new-list", Variant::Primary, Icon::Plus, new)}</div> })}
        <form class="one-field" class:blank=none data-list-new hidden=!none>
            {none
                .then(|| {
                    view! {
                        <b class="mix-n" aria-hidden="true">"0"</b>
                        <p class="blank-ask">{t.s("empty-desc", "Group accounts and read them as their own feed.")}</p>
                    }
                })}
            <input data-slot="input" maxlength="50" placeholder=name aria-label=name />
            <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>
                {t.s("create", "Create")}
            </button>
        </form>
        <ul class="mixes" class:few={found.lists.len() < 3}>{mixes}</ul>
    }
    .into_any()
}

fn icon_button(act: &'static str, glyph: Icon, words: &str, pressed: Option<bool>) -> impl IntoView + use<> {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            class=Variant::Ghost.class(Size::IconSm)
            data-act=act
            aria-label=words.to_owned()
            title=words.to_owned()
            aria-pressed=pressed.map(|p| if p { "true" } else { "false" })
        >
            {icon(glyph, "")}
        </button>
    }
}

const OPERATORS: [&str; 5] = ["from:@user", "has:media", "type:post", "before:2026-01-01", "after:2025-01-01"];

fn searches_tab(found: Searches) -> AnyView {
    let t = use_t("search");
    let none = found.saved.is_empty();
    view! {
        <div class="tab-acts">
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                class=Variant::Default.class(Size::Sm)
                data-act="operators"
                aria-expanded="false"
            >
                {t.s("operators", "Operators")}
            </button>
        </div>
        <div class="operators" data-operators hidden>
            {OPERATORS
                .map(|op| {
                    let label = t.s("operator-copy", "Copy {{operator}}").replace("{{operator}}", op);
                    view! {
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="ghost"
                            class=Variant::Ghost.class(Size::Sm)
                            data-op=op
                            aria-label=label.clone()
                            title=label
                        >
                            <code dir="ltr">{op}</code>
                        </button>
                    }
                })}
        </div>
        <ul class="kept">
            {found
                .saved
                .iter()
                .map(|s| {
                    let words = if s.alerts {
                        t.s("alerts-on", "Alerts on")
                    } else {
                        t.s("alerts-off", "Alerts off")
                    };
                    let to = ["/explore?q=", &segment(&s.query)].concat();
                    view! {
                        <li data-id=s.id.clone()>
                            <a href=localized(&to) dir="auto">{s.query.clone()}</a>
                            {icon_button("alert-toggle", if s.alerts { Icon::Bell } else { Icon::BellOff }, words, Some(s.alerts))}
                            {icon_button("remove-search", Icon::X, t.s("remove", "Remove"), None)}
                        </li>
                    }
                })
                .collect_view()}
        </ul>
        <div class="blank" data-none hidden=!none>
            <span aria-hidden="true">{icon(Icon::Search, "")}</span>
            <p class="blank-ask">{t.s("saved-empty-title", "No saved searches")}</p>
            <p>{t.s("saved-empty-desc", "Search on Explore and choose Save to keep a search here.")}</p>
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=localized("/explore")>
                {use_t("c-saves").s("empty-explore", "Explore")}
            </a>
        </div>
    }
    .into_any()
}

fn alerts_tab(found: Alerts) -> AnyView {
    let t = use_t("f-discovery");
    let input = t.s("alerts-input", "New alert");
    let help = t
        .count(
            "alerts-desc",
            "Get a notification when someone posts a word or phrase. Use quotes for phrases, -word to exclude, #tag for tags. Up to {{max}} alert.",
            "Get a notification when someone posts a word or phrase. Use quotes for phrases, -word to exclude, #tag for tags. Up to {{max}} alerts.",
            10,
        )
        .replace("{{max}}", "10");
    let remove = t.s("alerts-remove", "Remove alert");
    view! {
        <h2>{t.s("alerts-title", "Keyword alerts")}</h2>
        <p class="feeds-help">{help}</p>
        <form
            class="one-field"
            class:blank={found.alerts.is_empty()}
            data-alert-new
            data-full=(found.alerts.len() >= 10).to_string()
        >
            <input
                data-slot="input"
                maxlength="80"
                aria-label=input
                placeholder=t.s("alerts-placeholder", "\"slice it\" charts -leak")
            />
            <button
                type="submit"
                data-slot="button"
                data-variant="primary"
                class=Variant::Primary.class(Size::Default)
                disabled
            >
                {t.s("alerts-add", "Add")}
            </button>
        </form>
        <ul class="kept" data-alerts data-remove=remove>
            {found
                .alerts
                .iter()
                .map(|a| {
                    view! {
                        <li data-id=a.id.clone()>
                            <span dir="auto">{a.query.clone()}</span>
                            {icon_button("remove-alert", Icon::X, remove, None)}
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any()
}

pub fn index(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-discovery");
    let title = t.s("feeds-hub-title", "Feeds").to_owned();
    let width = poster(&title);
    let tab = tab(address);
    let signed_out = !early() && answers.0.first()?.status == 401;
    let body = if early() {
        view! { <Waiting count=6 class="mixes" height="11rem" /> }.into_any()
    } else if signed_out {
        view! {
            <div class="blank">
                <p class="recipe" aria-hidden="true">
                    <span class="bit">"#"</span>
                    <span class="bit">"@"</span>
                    <span class="bit bit-word">"abc"</span>
                </p>
                <p class="blank-ask">{t.s("feeds-signin", "Sign in to build and follow feeds")}</p>
                <a
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    href=localized("/login?callbackURL=%2Ffeeds")
                >
                    {t.s("feeds-signin-cta", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    } else {
        match tab {
            "lists" => lists_tab(answers.found(0)?),
            "searches" => searches_tab(answers.found(0)?),
            "alerts" => alerts_tab(answers.found(0)?),
            _ => feeds_tab(answers.found(0)?),
        }
    };
    let words = [
        ("feeds-tab-feeds", "Feeds"),
        ("feeds-tab-lists", "Lists"),
        ("feeds-tab-searches", "Searches"),
        ("feeds-tab-alerts", "Alerts"),
    ];
    let tabs = TABS
        .iter()
        .zip(words)
        .map(|(id, (key, english))| Tab {
            label: t.s(key, english).to_owned(),
            to: if *id == "feeds" { "/feeds".to_owned() } else { ["/feeds?tab=", id].concat() },
            current: *id == tab,
        })
        .collect::<Vec<_>>();
    let head = Head {
        title: "Feeds | RMH Studios".to_owned(),
        description:
            "Feeds that gather posts by the people, tags and words you choose. Make one or follow someone else's."
                .to_owned(),
        path: "/feeds".to_owned(),
        hidden: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <div data-slot="site-main-column" class="feeds-page" data-feeds>
                <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
                <h1 class="feeds-title" style=width>{title.clone()}</h1>
                {(!signed_out).then(|| view! { <PageTabs label=title tabs=tabs /> })}
                {body}
            </div>
        })?
        .with_head(head),
    )
}

fn gone(title: &str, said: &str, path: String, back: &'static str) -> Option<Drawn> {
    let head = Head {
        title: format!("{title} not found | RMH Studios"),
        description: said.to_owned(),
        path,
        noindex: true,
        ..Head::default()
    };
    let view = view! {
        <div data-slot="site-main-column" class="feeds-page">
            <h1 class="feeds-title" style=poster(title)>{title.to_owned()}</h1>
            <EmptyState title=said.to_owned()>
                <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=localized(back)>
                    {use_t("feed").s("back", "Back")}
                </a>
            </EmptyState>
        </div>
    };
    Some(drawn(view)?.with_head(head).with_status(404))
}

fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// Posts as cards; one that only React draws is a way to its own page.
fn cards(items: &[Post]) -> Vec<AnyView> {
    let now = now();
    let reader = use_user().map(|user| user.id);
    items
        .iter()
        .map(|post| {
            let card = match (post.can_draw(reader.as_deref(), now), &post.user) {
                (true, _) => view! { <PostCard post=post now=now /> }.into_any(),
                (false, user) => {
                    let who =
                        user.as_ref().map(|u| u.handle.clone().unwrap_or_else(|| u.id.clone())).unwrap_or_default();
                    let id = post.actual_id.as_deref().unwrap_or(&post.id);
                    let to = localized(&["/u/", &who, "/post/", id].concat());
                    view! { <a class="post-away" href=to><bdi>"@"{who}</bdi></a> }.into_any()
                }
            };
            view! { <li>{card}</li> }.into_any()
        })
        .collect()
}

fn badges(answers: &Answers, index: usize) {
    let badges: Badges = answers.found(index).unwrap_or_default();
    provide_context(Arc::new(badges));
}

fn more_button(words: &str, id: &str, cursor: Option<String>) -> Option<impl IntoView + use<>> {
    let words = words.to_owned();
    let id = id.to_owned();
    cursor.map(move |cursor| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                class=["feeds-more ", Variant::Default.class(Size::Default)].concat()
                data-more=cursor
                data-of=id
            >
                {words}
            </button>
        }
    })
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-discovery");
    let path = ["/feeds/", &segment(address.param("id"))].concat();
    let found: View = match answers.said(0)? {
        Said::Found(found) => found,
        Said::Missing => {
            let said = t.s("feed-missing", "This feed does not exist or is private");
            return gone(t.s("feed-title", "Feed"), said, path, "/feeds");
        }
    };
    badges(answers, 1);
    let View { feed, items, next_cursor } = found;
    let owner = feed.is_owner;
    let member = use_user().is_some();
    let described = feed.description.clone().filter(|d| !d.is_empty());
    let head = Head {
        title: format!("{} | Feed | RMH Studios", feed.name),
        description: described.clone().unwrap_or_else(|| format!("{}: a feed of posts on RMH Studios.", feed.name)),
        path: path.clone(),
        hidden: true,
        ..Head::default()
    };
    let acts = if owner {
        view! {
            {(feed.kind == "feed").then(|| button("edit", Variant::Default, Icon::Pencil, t.s("feed-edit", "Edit")))}
            {(feed.kind == "list")
                .then(|| {
                    view! {
                        <a
                            data-slot="button"
                            data-variant="default"
                            class=Variant::Default.class(Size::Sm)
                            href=localized(&["/lists/", &segment(&feed.id)].concat())
                        >
                            {icon(Icon::Pencil, "")}
                            {t.s("feed-manage-list", "Manage members")}
                        </a>
                    }
                })}
            {feed
                .query
                .clone()
                .filter(|q| feed.kind == "search" && !q.is_empty())
                .map(|q| {
                    view! {
                        <a
                            data-slot="button"
                            data-variant="default"
                            class=Variant::Default.class(Size::Sm)
                            href=localized(&["/explore?q=", &segment(&q)].concat())
                        >
                            {icon(Icon::Search, "")}
                            {t.s("feed-run-search", "Run search")}
                        </a>
                    }
                })}
            {button("delete-feed", Variant::Ghost, Icon::Trash2, t.s("feed-delete", "Delete"))}
        }
        .into_any()
    } else if member {
        if feed.subscribed {
            button("unsubscribe", Variant::Default, Icon::BellOff, t.s("feed-subscribed", "Subscribed"))
        } else {
            button("subscribe", Variant::Primary, Icon::BellPlus, t.s("feed-subscribe", "Subscribe"))
        }
    } else {
        let to = ["/login?callbackURL=", &segment(&path)].concat();
        view! {
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm) href=localized(&to)>
                {t.s("feeds-signin-cta", "Sign in")}
            </a>
        }
        .into_any()
    };
    let posts = if feed.kind == "search" {
        ().into_any()
    } else if items.is_empty() {
        view! { <div class="blank"><p class="blank-ask">{t.s("feed-empty", "No matching posts yet")}</p></div> }
            .into_any()
    } else {
        view! { <ul class="posts">{cards(&items)}</ul> }.into_any()
    };
    let width = poster(&feed.name);
    let more = more_button(t.s("feed-more", "Load more"), &feed.id, next_cursor);
    let view = view! {
        <div
            data-slot="site-main-column"
            class="feeds-page feed-one"
            data-feeds
            data-feed=feed.id.clone()
            style=format!("--own:{}", hue(&feed.id))
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <a class="feeds-back" href=localized("/feeds")>
                {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                <span>{t.s("feeds-hub-title", "Feeds")}</span>
            </a>
            <header class="feed-head">
                <h1 class="feeds-title" style=width dir="auto">{feed.name.clone()}</h1>
                {described.map(|d| view! { <p class="feeds-help" dir="auto">{d}</p> })}
                {recipe(&feed)}
                <div class="feed-acts">{acts}</div>
            </header>
            {(owner && feed.kind == "feed").then(|| form(Some(&feed), t.s("feed-save", "Save"), false))}
            {posts}
            {more}
        </div>
    };
    Some(drawn(view)?.with_head(head))
}

pub fn more(address: &Address, answers: &Answers) -> Option<Drawn> {
    let found: View = answers.found(0)?;
    badges(answers, 1);
    let _ = address;
    drawn(view! {
        <ul data-rows>{cards(&found.items)}</ul>
        {found.next_cursor.map(|cursor| view! { <div data-next=cursor></div> })}
    })
}

fn face(person: &Person) -> AnyView {
    match person.image.as_deref().filter(|i| !i.is_empty() && *i != "/images/social/default_avatar.png") {
        Some(image) => {
            view! { <img src=proxied(image, 96) alt="" width="40" height="40" loading="lazy" decoding="async" /> }
                .into_any()
        }
        None => view! { <span>{initials_of(&person.shown())}</span> }.into_any(),
    }
}

fn lines(items: &[Line]) -> Vec<AnyView> {
    items
        .iter()
        .map(|line| {
            let at = Moment::read(&line.created_at);
            view! {
                <li>
                    <a href=localized(&["/thread/", &segment(&line.id)].concat())>
                        <span class="line-head">
                            <span class="face" aria-hidden="true">{face(&line.author)}</span>
                            <b dir="auto">{line.author.shown()}</b>
                            {at.map(|at| view! { <span class="t-meta"><RelativeTime at /></span> })}
                        </span>
                        <span class="line-words" dir="auto">{line.content.clone()}</span>
                    </a>
                </li>
            }
            .into_any()
        })
        .collect()
}

pub fn list(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("c-lists");
    let path = ["/lists/", &segment(address.param("id"))].concat();
    let found: Detail = match answers.said(0)? {
        Said::Found(found) => found,
        Said::Missing => {
            let title = use_t("f-discovery").s("feeds-tab-lists", "Lists");
            return gone(title, "This list does not exist or is private.", path, "/feeds?tab=lists");
        }
    };
    let timeline: Timeline = answers.found(1)?;
    let Detail { list, members } = found;
    let (count, seen) = list_words(&list);
    let bio = list.bio.clone().filter(|b| !b.is_empty());
    let head = Head {
        title: format!("{} | List | RMH Studios", list.name),
        description: bio.clone().unwrap_or_else(|| format!("{}: a list of accounts on RMH Studios.", list.name)),
        path,
        noindex: true,
        ..Head::default()
    };
    let pin = if list.pinned { t.s("pinned", "Pinned") } else { t.s("pin", "Pin") };
    let pinned = if list.pinned { "true" } else { "false" };
    let width = poster(&list.name);
    let posts = if timeline.items.is_empty() {
        view! {
            <div class="blank">
                <p class="blank-ask">{t.s("feed-empty-title", "No posts yet")}</p>
                <p>{t.s("feed-empty-desc", "Posts from this list show up here.")}</p>
            </div>
        }
        .into_any()
    } else {
        view! { <ul class="lines">{lines(&timeline.items)}</ul> }.into_any()
    };
    let more = more_button(t.s("load-more", "Load more"), &list.id, timeline.next_cursor);
    let view = view! {
        <div
            data-slot="site-main-column"
            class="feeds-page feed-one"
            data-feeds
            data-list=list.id.clone()
            style=format!("--own:{}", hue(&list.id))
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <a class="feeds-back" href=localized("/feeds?tab=lists")>
                {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                <span>{use_t("f-discovery").s("feeds-tab-lists", "Lists")}</span>
            </a>
            <header class="feed-head">
                <h1 class="feeds-title" style=width dir="auto">{list.name.clone()}</h1>
                {bio.map(|b| view! { <p class="feeds-help" dir="auto">{b}</p> })}
                <button type="button" class="faces" data-act="members" aria-haspopup="dialog">
                    <span class="faces-row" aria-hidden="true">
                        {members
                            .iter()
                            .take(12)
                            .map(|m| view! { <span class="face">{face(m)}</span> })
                            .collect_view()}
                    </span>
                    <span>{count} " · " {seen}</span>
                </button>
                {list
                    .is_owner
                    .then(|| {
                        view! {
                            <div class="feed-acts">
                                <button
                                    type="button"
                                    data-slot="button"
                                    data-variant="default"
                                    class=Variant::Default.class(Size::Sm)
                                    data-act="pin"
                                    aria-pressed=pinned
                                >
                                    {icon(Icon::Pin, "")}
                                    <span data-pin-words>{pin}</span>
                                </button>
                                {icon_button("delete-list", Icon::Trash2, t.s("delete-list", "Delete list"), None)}
                            </div>
                        }
                    })}
            </header>
            <template data-members data-title=t.s("members-title", "People on this list")>
                <ul class="member-rows">
                    {members
                        .iter()
                        .map(|m| {
                            view! {
                                <li>
                                    <a href=m.href()>
                                        <span class="face" aria-hidden="true">{face(m)}</span>
                                        <span>
                                            <b dir="auto">{m.shown()}</b>
                                            {m
                                                .handle
                                                .clone()
                                                .filter(|h| !h.is_empty())
                                                .map(|h| view! { <span class="t-meta" dir="ltr">"@" {h}</span> })}
                                        </span>
                                    </a>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </template>
            {posts}
            {more}
        </div>
    };
    Some(drawn(view)?.with_head(head))
}

pub fn list_more(_: &Address, answers: &Answers) -> Option<Drawn> {
    let timeline: Timeline = answers.found(0)?;
    drawn(view! {
        <ul data-rows>{lines(&timeline.items)}</ul>
        {timeline.next_cursor.map(|cursor| view! { <div data-next=cursor></div> })}
    })
}
