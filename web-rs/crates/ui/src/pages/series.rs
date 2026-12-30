//! /series and /series/$id (`components/posts-plus/SeriesIndexPage.tsx`, `SeriesPage.tsx`), drawn as numbered volumes:
//! a series is a tall spine with its count of parts large on it, and its own page numbers each part in the margin.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early, poster};
use crate::link::localized;
use crate::ui::{Badges, EmptyState, Post, PostCard, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

impl Author {
    fn shown(&self) -> Option<String> {
        self.name.clone().filter(|n| !n.is_empty()).or_else(|| self.handle.clone().filter(|h| !h.is_empty()))
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Summary {
    id: String,
    title: String,
    post_count: usize,
    author: Option<Author>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Mine {
    mine: Vec<Summary>,
    following: Vec<Summary>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Series {
    id: String,
    title: String,
    description: Option<String>,
    total: usize,
    follow_count: usize,
    following: bool,
    is_owner: bool,
    author: Author,
}

#[derive(Deserialize)]
struct View {
    series: Series,
    items: Vec<Post>,
}

pub fn index_asks(_: &Address) -> Vec<String> {
    vec!["/api/series".to_owned()]
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/series/", &segment(address.param("id"))].concat()]
}

fn parts_words(count: usize) -> String {
    use_t("f-posts-plus").count("series-parts", "{{n}} part", "{{n}} parts", count).replace("{{n}}", &count.to_string())
}

fn hue(text: &str) -> u32 {
    text.bytes().fold(11u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into())) % 360
}

fn volume(series: &Summary) -> impl IntoView + use<> {
    let by = series.author.as_ref().and_then(Author::shown);
    let href = localized(&["/series/", &segment(&series.id)].concat());
    view! {
        <li class="vol" style=format!("--own:{}", hue(&series.id))>
            <a href=href>
                <b class="vol-n" aria-hidden="true">{series.post_count.to_string()}</b>
                <span class="vol-title" dir="auto">{series.title.clone()}</span>
                <span class="vol-meta">
                    {parts_words(series.post_count)}
                    {by.map(|by| view! { " · " <bdi>{by}</bdi> })}
                </span>
            </a>
        </li>
    }
}

pub fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-posts-plus");
    let title = t.s("series-index-title", "Series").to_owned();
    let width = poster(&title);
    let signed_out = !early() && answers.0.first()?.status == 401;
    let body = if early() {
        view! { <Waiting count=5 class="vols" height="18rem" /> }.into_any()
    } else if signed_out {
        view! {
            <ul class="vols few">
                <li class="vol vol-new">
                    <div>
                        <b class="vol-n" aria-hidden="true">"1"</b>
                        <p class="vol-ask">{t.s("series-sign-in-title", "Sign in to manage your series")}</p>
                        <a
                            data-slot="button"
                            data-variant="primary"
                            class=Variant::Primary.class(Size::Default)
                            href=localized("/login?callbackURL=%2Fseries")
                        >
                            {use_t("common").s("sign-in", "Sign in")}
                        </a>
                    </div>
                </li>
            </ul>
        }
        .into_any()
    } else {
        let found: Mine = answers.found(0)?;
        let name = t.s("series-new-placeholder", "Name a new series");
        let none = found.mine.is_empty();
        let few = found.mine.len() < 2;
        let following = (!found.following.is_empty()).then(|| {
            view! {
                <section aria-labelledby="series-following">
                    <h2 id="series-following">{t.s("series-following", "Following")}</h2>
                    <ul class="vols">{found.following.iter().map(volume).collect_view()}</ul>
                </section>
            }
        });
        view! {
            <section aria-labelledby="series-mine">
                <h2 id="series-mine">{t.s("series-mine", "Your series")}</h2>
                <ul class="vols" class:few=few>
                    {found.mine.iter().map(volume).collect_view()}
                    <li class="vol vol-new">
                        <form data-series-new>
                            <b class="vol-n" aria-hidden="true">{if none { "1" } else { "+" }}</b>
                            {none
                                .then(|| {
                                    view! {
                                        <p class="vol-ask">
                                            {t
                                                .s(
                                                    "series-first-hint",
                                                    "Name your first series, then add posts to it from the composer’s + menu.",
                                                )}
                                        </p>
                                    }
                                })}
                            <input
                                name="title"
                                data-slot="input"
                                maxlength="80"
                                autocomplete="off"
                                aria-label=name
                                placeholder=name
                            />
                            <button
                                type="submit"
                                data-slot="button"
                                data-variant="primary"
                                class=Variant::Primary.class(Size::Default)
                                disabled
                            >
                                {icon(Icon::Plus, "")}
                                {t.s("series-create", "Create")}
                            </button>
                        </form>
                    </li>
                </ul>
            </section>
            {following}
        }
        .into_any()
    };
    let head = Head {
        title: "Series | RMH Studios".to_owned(),
        description: "Group your posts into a numbered series, and follow other people's.".to_owned(),
        path: "/series".to_owned(),
        noindex: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <div data-slot="site-main-column" class="series-page" data-series-index>
                <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
                <h1 class="series-title" style=width>{title}</h1>
                <p class="series-intro">
                    {t.s("series-index-desc", "Group your posts into a numbered series, and follow other people’s.")}
                </p>
                {body}
            </div>
        })?
        .with_head(head),
    )
}

fn act(name: &'static str, variant: Variant, glyph: Icon, words: &str) -> AnyView {
    view! {
        <button type="button" data-slot="button" data-variant=variant.name() class=variant.class(Size::Sm) data-act=name>
            {icon(glyph, "")}
            {words.to_owned()}
        </button>
    }
    .into_any()
}

fn tool(name: &'static str, glyph: Icon, words: &str, off: bool) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            class=Variant::Ghost.class(Size::IconSm)
            data-act=name
            aria-label=words.to_owned()
            title=words.to_owned()
            disabled=off
        >
            {icon(glyph, "")}
        </button>
    }
    .into_any()
}

fn missing(path: String) -> Option<Drawn> {
    let t = use_t("f-posts-plus");
    let head = Head {
        title: "Series not found | RMH Studios".to_owned(),
        description: "This series does not exist, or it has been deleted.".to_owned(),
        path,
        noindex: true,
        ..Head::default()
    };
    let view = view! {
        <div data-slot="site-main-column" class="series-page">
            <h1 class="series-title" style=poster(t.s("series-page-title", "Series"))>
                {t.s("series-page-title", "Series")}
            </h1>
            <EmptyState title=t.s("series-missing", "This series does not exist")>
                <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=localized("/")>
                    {t.s("series-home", "Back to the feed")}
                </a>
            </EmptyState>
        </div>
    };
    Some(drawn(view)?.with_head(head).with_status(404))
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-posts-plus");
    let path = ["/series/", &segment(address.param("id"))].concat();
    let found: View = match answers.said(0)? {
        Said::Found(found) => found,
        Said::Missing => return missing(path),
    };
    let badges: Badges = answers.found(1).unwrap_or_default();
    provide_context(Arc::new(badges));
    let View { series, items } = found;
    let owner = series.is_owner;
    let reader = use_user().map(|user| user.id);
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let head = Head {
        title: format!("{} | Series | RMH Studios", series.title),
        description: series
            .description
            .clone()
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| format!("{}: a series of posts on RMH Studios, in order.", series.title)),
        path: path.clone(),
        hidden: true,
        ..Head::default()
    };
    let author_key = series.author.handle.clone().filter(|h| !h.is_empty()).unwrap_or_else(|| series.author.id.clone());
    let tools = if owner {
        view! {
            {act("rename", Variant::Default, Icon::Pencil, t.s("series-rename", "Rename"))}
            {act("add", Variant::Default, Icon::Plus, t.s("series-add-post", "Add a post"))}
            {act("delete", Variant::Ghost, Icon::Trash2, t.s("series-delete", "Delete"))}
        }
        .into_any()
    } else if reader.is_some() {
        let (glyph, words) = if series.following {
            (Icon::BellOff, t.s("series-unfollow", "Following"))
        } else {
            (Icon::BellPlus, t.s("series-follow", "Follow series"))
        };
        act(if series.following { "unfollow" } else { "follow" }, Variant::Primary, glyph, words)
    } else {
        let to = ["/login?callbackURL=", &segment(&path)].concat();
        view! {
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm) href=localized(&to)>
                {t.s("series-sign-in", "Sign in to follow")}
            </a>
        }
        .into_any()
    };
    let name = t.s("series-name", "Series name");
    let rename = owner.then(|| {
        view! {
            <form class="series-rename" data-series-rename hidden>
                <input name="title" data-slot="input" maxlength="80" aria-label=name value=series.title.clone() />
                <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Sm)>
                    {t.s("series-save", "Save")}
                </button>
                {tool("cancel", Icon::X, t.s("cancel", "Cancel"), false)}
            </form>
        }
    });
    let count = items.len();
    let parts = if items.is_empty() {
        let hint = if owner {
            t.s("series-empty-owner", "Add one of your public posts, or pick this series when you compose a new one.")
        } else {
            t.s("series-empty-reader", "Nothing has been added to this series yet.")
        };
        view! {
            <ol class="parts">
                <li class="part">
                    <div class="part-side">
                        <b aria-hidden="true">"1"</b>
                    </div>
                    <div class="part-blank">
                        <p class="vol-ask">{t.s("series-empty", "No parts yet")}</p>
                        <p>{hint}</p>
                        {owner.then(|| act("add", Variant::Primary, Icon::Plus, t.s("series-add-post", "Add a post")))}
                    </div>
                </li>
            </ol>
        }
        .into_any()
    } else {
        view! {
            <ol class="parts">
                {items
                    .iter()
                    .enumerate()
                    .map(|(i, post)| {
                        let k = (i + 1).to_string();
                        let id = post.actual_id.clone().unwrap_or_else(|| post.id.clone());
                        let card = match (post.can_draw(reader.as_deref(), now), &post.user) {
                            (true, _) => view! { <PostCard post=post now=now /> }.into_any(),
                            (false, user) => {
                                let who = user
                                    .as_ref()
                                    .map(|u| u.handle.clone().unwrap_or_else(|| u.id.clone()))
                                    .unwrap_or_default();
                                let to = localized(&["/u/", &who, "/post/", &id].concat());
                                view! { <a class="part-away" href=to><bdi>"@"{who}</bdi></a> }.into_any()
                            }
                        };
                        let label = t.s("series-part-label", "Part {{k}}").replace("{{k}}", &k);
                        view! {
                            <li class="part" data-post=id>
                                <div class="part-side">
                                    <b aria-hidden="true">{k}</b>
                                    <h2>{label}</h2>
                                    {owner
                                        .then(|| {
                                            view! {
                                                <span class="part-tools">
                                                    {tool("up", Icon::ArrowUp, t.s("series-move-up", "Move earlier"), i == 0)}
                                                    {tool(
                                                        "down",
                                                        Icon::ArrowDown,
                                                        t.s("series-move-down", "Move later"),
                                                        i + 1 == count,
                                                    )}
                                                    {tool(
                                                        "take",
                                                        Icon::X,
                                                        t.s("series-remove", "Take out of the series"),
                                                        false,
                                                    )}
                                                </span>
                                            }
                                        })}
                                </div>
                                <div class="part-post">{card}</div>
                            </li>
                        }
                    })
                    .collect_view()}
            </ol>
        }
        .into_any()
    };
    let by = series.author.shown().unwrap_or_default();
    let followers = t.s("series-followers", "{{n}} following").replace("{{n}}", &series.follow_count.to_string());
    let width = poster(&series.title);
    let view = view! {
        <div
            data-slot="site-main-column"
            class="series-page"
            data-series=series.id.clone()
            data-author=author_key.clone()
            style=format!("--own:{}", hue(&series.id))
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <a class="series-back" href=localized("/series")>
                {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                <span>{t.s("series-index-title", "Series")}</span>
            </a>
            <header class="series-head">
                <b class="series-total" aria-hidden="true">{series.total.to_string()}</b>
                <h1 class="series-title" style=width dir="auto">{series.title.clone()}</h1>
                {series
                    .description
                    .clone()
                    .filter(|d| !d.is_empty())
                    .map(|d| view! { <p class="series-intro" dir="auto">{d}</p> })}
                <p class="series-by">
                    {t.s("series-by", "A series by")} " "
                    <a href=localized(&["/u/", &segment(&author_key)].concat())>
                        <bdi>{by}</bdi>
                    </a>
                    " · " {parts_words(series.total)} " · " <span data-followers>{followers}</span>
                </p>
                <div class="series-acts">{tools}</div>
                {rename}
            </header>
            {parts}
        </div>
    };
    Some(drawn(view)?.with_head(head))
}
