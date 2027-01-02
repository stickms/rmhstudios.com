//! /follows (`components/follows/FollowManager.tsx`), drawn as the door list of the profile's pass: the two counts are
//! the two sides of the door, and each person wears their own colour.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::avatar::{initials_of, proxied};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::islands::SearchField;
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::{RelativeTime, Size, Variant};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Person {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    follows_you: bool,
    you_follow: bool,
    last_active: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Counts {
    following: u64,
    followers: u64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct List {
    rows: Vec<Person>,
    next_cursor: Option<String>,
    counts: Counts,
}

const FILTERS: [&str; 3] = ["all", "not-mutual", "inactive"];
const SORTS: [&str; 3] = ["recent", "name", "active"];

struct Query {
    followers: bool,
    filter: &'static str,
    sort: &'static str,
    q: String,
}

impl Query {
    fn of(address: &Address) -> Self {
        let pick = |all: &[&'static str; 3], name: &str| {
            let given = address.query(name);
            all.iter().copied().find(|known| given == Some(known)).unwrap_or(all[0])
        };
        Query {
            followers: address.query("tab") == Some("followers"),
            filter: pick(&FILTERS, "filter"),
            sort: pick(&SORTS, "sort"),
            q: address.query("q").unwrap_or_default().chars().take(80).collect(),
        }
    }

    fn api(&self) -> String {
        let tab = if self.followers { "followers" } else { "following" };
        ["/api/follows?tab=", tab, "&filter=", self.filter, "&sort=", self.sort, "&q=", &segment(&self.q)].concat()
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![Query::of(address).api()]
}

pub fn part_asks(address: &Address) -> Vec<String> {
    let mut path = Query::of(address).api();
    if let Some(cursor) = address.query("cursor") {
        path.push_str("&cursor=");
        path.push_str(&segment(cursor));
    }
    vec![path]
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let list: List = answers.found(0)?;
    let followers = Query::of(address).followers;
    drawn(view! {
        <ul data-rows>{rows(&list.rows, followers)}</ul>
        <div
            data-following=list.counts.following.to_string()
            data-followers=list.counts.followers.to_string()
        ></div>
        {list.next_cursor.map(|cursor| view! { <div data-next=cursor></div> })}
    })
}

fn rows(people: &[Person], followers: bool) -> Vec<AnyView> {
    people.iter().map(|person| row(person, followers)).collect()
}

fn row(person: &Person, followers: bool) -> AnyView {
    let t = use_t("follows");
    let filled = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    let name = filled(&person.name)
        .or_else(|| filled(&person.username))
        .unwrap_or_else(|| t.s("unknown-member", "Unknown").to_owned());
    let handle = filled(&person.handle);
    let href = ["/u/", &segment(handle.as_deref().unwrap_or(&person.id))].concat();
    let colour = format!("--pass-own:oklch(0.55 0.19 {})", super::profile::hue(&person.id));
    let face = match filled(&person.image).filter(|i| i != "/images/social/default_avatar.png") {
        Some(image) => {
            view! { <img src=proxied(&image, 96) alt="" width="48" height="48" loading="lazy" decoding="async" /> }
                .into_any()
        }
        None => view! { <span>{initials_of(&name)}</span> }.into_any(),
    };
    let active = match person.last_active.as_deref().and_then(Moment::read) {
        Some(at) => view! {
            {t.s("last-active", "Active")}
            " "
            <RelativeTime at />
        }
        .into_any(),
        None => t.s("no-activity", "No activity yet").into_any(),
    };
    let button = |act: &'static str, variant: Variant, words: &str| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant=variant.name()
                class=variant.class(Size::Sm)
                data-act=act
            >
                {words.to_owned()}
            </button>
        }
    };
    let acts = if followers {
        view! {
            {(!person.you_follow).then(|| button("back", Variant::Default, t.s("follow-back", "Follow back")))}
            {button("remove", Variant::Ghost, t.s("remove-follower", "Remove follower"))}
        }
        .into_any()
    } else {
        button("unfollow", Variant::Default, t.s("unfollow", "Unfollow")).into_any()
    };
    let select = t.with("select-member", "Select {{name}}", &[("name", &name)]).into_owned();
    view! {
        <li class="door-row" data-id=person.id.clone() data-name=name.clone() style=colour>
            <label class="door-check">
                <input type="checkbox" data-slot="checkbox" aria-label=select />
            </label>
            <a class="door-who" href=localized(&href)>
                <span class="door-face" aria-hidden="true">{face}</span>
                <span class="door-id">
                    <b dir="auto">{name.clone()}</b>
                    <span class="t-meta door-meta">
                        {handle.map(|handle| view! { <span dir="ltr">"@" {handle}</span> })}
                        {person.follows_you.then(|| view! { <span>{t.s("follows-you", "Follows you")}</span> })}
                        {person.you_follow.then(|| view! { <span>{t.s("you-follow", "You follow")}</span> })}
                        <span>{active}</span>
                    </span>
                </span>
            </a>
            <span class="door-acts">{acts}</span>
        </li>
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("follows");
    let signed_out = !early() && answers.0.first()?.status == 401;
    let body = if early() {
        view! { <Waiting count=8 class="door-list" height="5.5rem" /> }.into_any()
    } else if signed_out {
        view! {
            <div class="door-out">
                <p>{t.s("signed-out", "Sign in to manage who you follow")}</p>
                <a
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    href=localized("/login?callbackURL=%2Ffollows")
                >
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    } else {
        manager(&Query::of(address), answers.found(0)?).into_any()
    };
    let head = Head {
        title: "Followers and following | RMH Studios".to_owned(),
        description: "Manage who you follow and who follows you.".to_owned(),
        path: "/follows".to_owned(),
        noindex: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <div data-slot="site-main-column" class="door-page" data-door>
                <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
                <h1>{t.s("title", "Followers and following")}</h1>
                {body}
            </div>
        })?
        .with_head(head),
    )
}

fn manager(query: &Query, list: List) -> impl IntoView {
    let t = use_t("follows");
    let followers = query.followers;
    let side = |current: bool, to: &str, count: u64, key: &str, words: &str| {
        view! {
            <a href=localized(to) data-side=key.to_owned() aria-current=current.then_some("page")>
                <b>{count.to_string()}</b>
                <span>{words.to_owned()}</span>
            </a>
        }
    };
    let filter_words = |id: &str| match id {
        "not-mutual" if followers => t.s("filter-not-followed-back", "You don't follow back").to_owned(),
        "not-mutual" => t.s("filter-not-following-back", "Not following you back").to_owned(),
        "inactive" => t.with("filter-inactive", "Inactive {{days}} days", &[("days", &90)]).into_owned(),
        _ => t.s("filter-all", "Everyone").to_owned(),
    };
    let sort_words = |id: &str| match id {
        "name" => t.s("sort-name", "Name").to_owned(),
        "active" => t.s("sort-active", "Last active").to_owned(),
        _ => t.s("sort-recent", "Most recent").to_owned(),
    };
    let option = |id: &'static str, chosen: &str, words: String| {
        view! { <option value=id selected=id == chosen>{words}</option> }
    };
    let filtered = query.filter != "all" || !query.q.is_empty();
    let empty = if filtered {
        t.s("empty-filtered", "Nobody matches")
    } else if followers {
        t.s("empty-followers", "Nobody follows you yet")
    } else {
        t.s("empty-following", "You aren't following anyone yet")
    };
    let none = list.rows.is_empty();
    let ui = use_t("c-ui");
    view! {
        <nav class="door-sides" aria-label=t.s("tabs-label", "Follow lists")>
            {side(!followers, "/follows", list.counts.following, "following", t.s("tab-following", "Following"))}
            {side(
                followers,
                "/follows?tab=followers",
                list.counts.followers,
                "followers",
                t.s("tab-followers", "Followers"),
            )}
        </nav>
        <p class="t-meta door-note">
            {t
                .s(
                    "not-block",
                    "Removing a follower is not blocking. They can follow you again; to stop that, block them from their profile.",
                )}
            " "
            <a href=localized("/help")>{t.s("how-to-block", "How to block")}</a>
        </p>
        <form class="door-find" action="/follows" role="search">
            {followers.then(|| view! { <input type="hidden" name="tab" value="followers" /> })}
            <SearchField
                name="q".to_owned()
                value=query.q.clone()
                placeholder=t.s("search-placeholder", "Search by name or handle").to_owned()
                label=t.s("search-label", "Search by name or handle").to_owned()
            />
            <select name="filter" data-slot="select" aria-label=t.s("filter-label", "Filter")>
                {FILTERS.map(|id| option(id, query.filter, filter_words(id)))}
            </select>
            <select name="sort" data-slot="select" aria-label=t.s("sort-label", "Sort by")>
                {SORTS.map(|id| option(id, query.sort, sort_words(id)))}
            </select>
        </form>
        <label class="door-all" hidden=none>
            <input type="checkbox" data-slot="checkbox" data-all />
            {t.s("select-page", "Select all on this page")}
        </label>
        <ul class="door-list" aria-live="polite">{rows(&list.rows, followers)}</ul>
        <p class="door-empty" data-empty hidden=!none>
            <span>{empty.to_owned()}</span>
            {filtered
                .then(|| {
                    view! {
                        <span class="t-meta">
                            {t.s("empty-filtered-description", "Change the search or the filter to see more.")}
                        </span>
                    }
                })}
        </p>
        {list
            .next_cursor
            .map(|cursor| {
                view! {
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                        data-more=cursor
                    >
                        {t.s("load-more", "Load more")}
                    </button>
                }
            })}
        <div class="door-bar" role="region" aria-label=ui.s("selection-actions", "Selection actions") hidden>
            <b data-count aria-live="polite"></b>
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                class=Variant::Ghost.class(Size::Sm)
                data-act="clear"
            >
                {ui.s("clear-selection", "Clear selection")}
            </button>
            <button
                type="button"
                data-slot="button"
                data-variant="primary"
                class=Variant::Primary.class(Size::Sm)
                data-act="bulk"
            >
                {if followers {
                    t.s("bulk-remove", "Remove selected")
                } else {
                    t.s("bulk-unfollow", "Unfollow selected")
                }}
            </button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::Query;
    use crate::address::Address;

    #[test]
    fn a_query_keeps_only_what_the_api_knows() {
        let query = Query::of(
            &Address::matched("/follows", "/follows", Some("tab=followers&filter=none&sort=name&q=a%26b")).unwrap(),
        );
        assert_eq!(query.api(), "/api/follows?tab=followers&filter=all&sort=name&q=a%26b");
    }
}
