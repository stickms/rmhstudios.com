//! A studio release (`components/feed/FeedRelease.tsx`) and the pictures of the feed (`OptimizedImage`, `BlurImage`).

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;

use super::entries::Density;
use crate::avatar::{WIDTHS, form_encode};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::Post;

/// The pictures the build made smaller copies of (`lib/images/variants.gen.ts`).
#[derive(serde::Deserialize, Default)]
pub struct Images(pub HashMap<String, Variant>);

#[derive(serde::Deserialize)]
pub struct Variant {
    hash: String,
    widths: Vec<u32>,
}

impl Variant {
    fn url(&self, src: &str, width: u32, format: &str) -> String {
        let stem = src.strip_prefix("/images/").unwrap_or(src);
        let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
        ["/images/_variants/", stem, "-", &self.hash, "-", &width.to_string(), ".", format].concat()
    }

    fn set(&self, src: &str, format: &str) -> String {
        set(&self.widths, |width| self.url(src, width, format))
    }
}

fn set(widths: &[u32], url: impl Fn(u32) -> String) -> String {
    let list: Vec<String> = widths.iter().map(|w| [&url(*w), " ", &w.to_string(), "w"].concat()).collect();
    list.join(", ")
}

/// Our own routes that resize, and pictures from elsewhere, which the proxy resizes.
fn resizable(src: &str) -> bool {
    ["/api/admin/curated-builds/image/", "/api/feed/image/", "/api/library/cover/"].iter().any(|p| src.starts_with(p))
        || !src.starts_with('/')
}

fn resized(src: &str, width: u32, quality: u32) -> String {
    let (w, q) = (width.to_string(), quality.to_string());
    if src.starts_with('/') {
        return [src, "?w=", &w, "&q=", &q].concat();
    }
    let mut url = String::from("/api/image-proxy?url=");
    form_encode(&mut url, src);
    [&url, "&w=", &w, "&q=", &q].concat()
}

/// A picture drawn small: its smallest copy, and its candidates of `widths` where it can be resized.
pub fn sized(src: &str, widths: &[u32]) -> (String, Option<String>) {
    match widths.first().filter(|_| resizable(src)) {
        Some(least) => (resized(src, *least, 80), Some(set(widths, |w| resized(src, w, 80)))),
        None => (src.to_owned(), None),
    }
}

/// `BlurImage` in a tile of the media grid: a still block, and a tiny copy where one can be had, until the picture is in
/// and has faded in over it, by stylesheet alone (`lib/media-reveal.ts`, `browser/feed_rows.rs`). The copy is 32px wide,
/// so stretched it is a blur already: a `filter` on top is drawn again for each frame that a phone scrolls it.
/// `alone` is the only picture; `first` is above the fold.
pub fn blur_image(src: &str, alt: String, alone: bool, first: bool) -> AnyView {
    let made = resizable(src);
    let width = if alone { 800 } else { 400 };
    // Two pixels to the point are all an eye tells apart in a photograph: a phone of three asks for a third of the bytes.
    let sizes = if alone {
        "(max-width: 34rem) and (min-resolution: 3dppx) 67vw, (max-width: 34rem) 100vw, 544px"
    } else {
        "(max-width: 34rem) and (min-resolution: 3dppx) 34vw, (max-width: 34rem) 50vw, 272px"
    };
    let full = if made { resized(src, width, 80) } else { src.to_owned() };
    let small = (made && !first).then(|| {
        view! {
            <img
                src=resized(src, 32, 30)
                alt=""
                aria-hidden="true"
                draggable="false"
                loading="lazy"
                decoding="async"
                class="pointer-events-none absolute inset-0 h-full w-full object-cover"
            />
        }
    });
    view! {
        <span class="block overflow-hidden absolute inset-0">
            <span aria-hidden="true" class="absolute inset-0 bg-site-bg-subtle"></span>
            {small}
            <img
                src=full
                srcset=made.then(|| set(&WIDTHS, |w| resized(src, w, 80)))
                sizes=made.then_some(sizes)
                alt=alt
                fetchpriority=first.then_some("high")
                loading=if first { "eager" } else { "lazy" }
                decoding=if first { "sync" } else { "async" }
                class="relative object-cover h-full w-full"
            />
        </span>
    }
    .into_any()
}

/// `BlurImage` as the page's first picture: what it asks for at `width`, and its candidates (`blurImagePreload`).
pub fn first_picture(images: &Images, src: &str, width: u32, quality: u32) -> (String, Option<String>) {
    match images.0.get(src) {
        Some(v) => {
            let pick = v.widths.iter().find(|have| **have >= width).or(v.widths.last());
            (pick.map_or_else(|| src.to_owned(), |w| v.url(src, *w, "webp")), Some(v.set(src, "webp")))
        }
        None if resizable(src) => (resized(src, width, quality), Some(set(&WIDTHS, |w| resized(src, w, quality)))),
        None => (src.to_owned(), None),
    }
}

/// `OptimizedImage` with no description. `first` is on the first screen (`priority`): it is asked for at once, ahead of
/// the rest; any other waits until it is scrolled near.
fn picture(src: &str, width: u32, sizes: Option<&'static str>, first: bool) -> AnyView {
    let images = use_context::<Arc<Images>>();
    let variant = images.as_ref().and_then(|images| images.0.get(src));
    let w = width.to_string();
    let sizes = sizes.map_or_else(|| ["(max-width: ", &w, "px) 100vw, ", &w, "px"].concat(), str::to_owned);
    let (full, list) = match variant {
        Some(v) => {
            let pick = v.widths.iter().find(|have| **have >= width).or(v.widths.last());
            (pick.map_or_else(|| src.to_owned(), |w| v.url(src, *w, "webp")), Some(v.set(src, "webp")))
        }
        None if resizable(src) => (resized(src, width, 80), Some(set(&WIDTHS, |w| resized(src, w, 80)))),
        None => (src.to_owned(), None),
    };
    let image = view! {
        <img
            src=full
            sizes=list.is_some().then(|| sizes.clone())
            srcset=list
            alt=""
            width=w
            fetchpriority=first.then_some("high")
            loading=if first { "eager" } else { "lazy" }
            decoding=if first { "sync" } else { "async" }
        />
    };
    match variant {
        Some(v) => view! {
            <picture>
                <source type="image/avif" srcset=v.set(src, "avif") sizes=sizes />
                {image}
            </picture>
        }
        .into_any(),
        None => image.into_any(),
    }
}

/// Tags that say where or how a game runs, not what it is.
const NOT_GENRE: [&str; 8] = ["Valve", "Beta", "3D", "VR", "AI-Generated", "Multiplayer", "Single-player", "Daily"];

pub fn known(kind: &str) -> bool {
    matches!(kind, "game_announcement" | "app_announcement" | "news" | "blog" | "research" | "election_announcement")
}

/// `feedKickerLabel`.
fn kicker(raw: &str) -> Option<&'static str> {
    let t = use_t("feed");
    Some(match raw {
        "rmhark" => t.s("kicker.rmhark", "Rmhark"),
        "game_announcement" => t.s("kicker.game_announcement", "Game announcement"),
        "app_announcement" => t.s("kicker.app_announcement", "App announcement"),
        "news" => t.s("kicker.news", "News"),
        "blog" => t.s("kicker.blog", "Blog"),
        "research" => t.s("kicker.research", "Research"),
        "election_announcement" => t.s("kicker.election_announcement", "Election announcement"),
        _ => return None,
    })
}

/// "GAME_ANNOUNCEMENT" as "Game announcement": for a category with no words of its own.
fn humanized(raw: &str) -> String {
    let words = raw.split(['_', '-']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let words = words.trim().to_lowercase();
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// What a release is, in the catalogue's own words.
fn genre(item: &Post) -> String {
    let t = use_t("feed");
    let kind = item.kind.as_deref().unwrap_or_default();
    if matches!(kind, "game_announcement" | "app_announcement") {
        let genres: Vec<&str> =
            item.tags.iter().map(String::as_str).filter(|tag| !NOT_GENRE.contains(tag)).take(2).collect();
        if !genres.is_empty() {
            return genres.join(" · ");
        }
        return if kind == "game_announcement" {
            t.s("release-kind-game", "Game").to_owned()
        } else {
            t.s("release-kind-app", "App").to_owned()
        };
    }
    let raw = item.category.as_deref().filter(|c| !c.is_empty()).unwrap_or(kind);
    kicker(raw).map_or_else(|| humanized(raw), str::to_owned)
}

fn some(path: &Option<String>) -> Option<&str> {
    path.as_deref().filter(|path| !path.is_empty())
}

/// The catalogue's square icon, else an article's picture, else the title's first letter.
fn square(item: &Post, size: u32, class: &'static str) -> AnyView {
    let product = matches!(item.kind.as_deref(), Some("game_announcement" | "app_announcement"));
    let src = item.icon_path.as_deref().or(if product { None } else { item.image_path.as_deref() });
    match src.filter(|src| !src.is_empty()) {
        Some(src) => view! {
            <span class=class aria-hidden="true">
                {picture(src, size, (size == 72).then_some("72px").or((size == 64).then_some("64px")).or(Some("128px")), false)}
            </span>
        }
        .into_any(),
        None => {
            let letter: String = item.title.as_deref().unwrap_or("?").trim().chars().take(1).collect();
            view! {
                <span class=[class, " lq-release__icon--glyph"].concat() aria-hidden="true">
                    {letter}
                </span>
            }
            .into_any()
        }
    }
}

fn external(href: &str) -> bool {
    href.starts_with("http")
}

/// The one link a release is, named by its title and described by its lede.
fn link(href: &str, class: &'static str, by: String, described: Option<String>, inner: AnyView) -> AnyView {
    if external(href) {
        let words = use_t("feed").s("release-new-tab", "(opens in a new tab)");
        return view! {
            <a
                href=href.to_owned()
                class=class
                target="_blank"
                rel="noopener noreferrer"
                aria-labelledby=by
                aria-describedby=described
            >
                {inner}
                <span class="sr-only">{words}</span>
            </a>
        }
        .into_any();
    }
    view! {
        <a href=localized(href) class=class aria-labelledby=by aria-describedby=described>
            {inner}
        </a>
    }
    .into_any()
}

/// `first` is the feed's first row: the banner of one that leads is then the largest thing on a phone's first screen.
pub fn release(item: &Post, density: Density, first: bool) -> AnyView {
    let t = use_t("feed");
    let href = item.href.as_deref().unwrap_or("/");
    let kind = item.kind.as_deref().unwrap_or_default();
    let game = kind == "game_announcement";
    let cta = if game {
        t.s("release-play", "Play now")
    } else if kind == "app_announcement" {
        t.s("release-open", "Open")
    } else {
        t.s("release-read", "Read")
    };
    let title_id = ["hr-", &item.id, "-t"].concat();
    let title = view! {
        <span id=title_id.clone() class="lq-release__title" role="heading" {..leptos::attr::custom::custom_attribute("aria-level", "3")}>
            <bdi>{item.title.clone()}</bdi>
        </span>
    };
    let lede_id = some(&item.description).map(|_| ["hr-", &item.id, "-d"].concat());
    let lede = some(&item.description).map(|words| {
        view! {
            <span id=lede_id.clone() class="lq-release__lede" dir="auto">
                {words.to_owned()}
            </span>
        }
    });
    let go = external(href).then(|| icon(Icon::ArrowUpRight, "flip"));
    let banner = some(&item.banner_path).or(some(&item.image_path));
    let (class, body) = match density {
        Density::Lead => {
            let banner = banner.map(|src| {
                view! {
                    <span class="lq-release__banner">
                        {picture(src, 1280, Some("(max-width: 640px) 100vw, 592px"), first)}
                    </span>
                }
            });
            let body = view! {
                {banner}
                <span class="lq-release__head">
                    {square(item, 72, "lq-release__icon")}
                    <span class="min-w-0">{title}</span>
                </span>
                {lede}
                <span class="lq-release__row">
                    <span class="lq-release__cta lq-release__cta--ink">
                        {game.then(|| icon(Icon::Play, ""))}
                        {cta}
                        {go}
                    </span>
                </span>
            }
            .into_any();
            ("spine-item lq-release lq-release--lead", body)
        }
        Density::Poster => {
            let body = view! {
                <span class="lq-release__words">
                    {title}
                    {lede}
                    <span class="lq-release__row">
                        <span class="lq-release__cta">{cta} {go}</span>
                    </span>
                </span>
                <span class="lq-release__cover">
                    {picture(some(&item.image_path).unwrap_or_default(), 264, Some("132px"), false)}
                </span>
            }
            .into_any();
            ("spine-item lq-release lq-release--poster", body)
        }
        Density::Compact => {
            let body = view! {
                {square(item, 64, "lq-release__icon")}
                <span class="lq-release__words">{title} {lede}</span>
                <span class="lq-release__cta">{cta} {go}</span>
            }
            .into_any();
            ("spine-item lq-release lq-release--compact", body)
        }
    };
    view! {
        <article class=class data-feed-post=item.id.clone() tabindex="-1">
            {link(href, "lq-release__pool", title_id, lede_id, body)}
        </article>
    }
    .into_any()
}

/// `ReleaseShelf`: a run of releases in one pool, a sideways row of tiles.
pub fn shelf(items: &[Post]) -> AnyView {
    let id = items.first().map(|item| item.id.as_str()).unwrap_or_default();
    let head = ["hr-", id, "-h"].concat();
    let tiles = items.iter().map(|item| {
        let (title, kind) = (["hr-", &item.id, "-t"].concat(), ["hr-", &item.id, "-g"].concat());
        let inner = view! {
            {square(item, 128, "lq-shelf__icon")}
            <span id=title.clone() class="lq-shelf__title">
                <bdi>{item.title.clone()}</bdi>
            </span>
            <span id=kind.clone() class="lq-shelf__genre">
                {genre(item)}
            </span>
        }
        .into_any();
        view! { <li>{link(item.href.as_deref().unwrap_or("/"), "lq-shelf__tile", title, Some(kind), inner)}</li> }
    });
    view! {
        <article
            class="spine-item lq-release lq-release--shelf"
            data-dot="false"
            aria-labelledby=head.clone()
            data-feed-post=["shelf:", id].concat()
            tabindex="-1"
        >
            <div class="lq-shelf">
                <h3 id=head.clone() class="lq-shelf__head">
                    {use_t("feed").s("release-shelf-presents", "RMH Studios Presents")}
                </h3>
                <ul class="lq-shelf__list">{tiles.collect_view()}</ul>
            </div>
        </article>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_without_words_is_made_readable() {
        assert_eq!(humanized("GAME_ANNOUNCEMENT"), "Game announcement");
        assert_eq!(humanized("patch--notes"), "Patch notes");
    }

    #[test]
    fn only_the_banner_of_the_feeds_first_row_is_asked_for_at_once() {
        let item: Post = serde_json::from_value(serde_json::json!({
            "id": "r1",
            "type": "game_announcement",
            "title": "A game",
            "bannerPath": "/images/a.webp",
            "iconPath": "/images/b.webp",
        }))
        .unwrap();
        let html = Owner::new().with(|| {
            provide_context(crate::i18n::Locale::ENGLISH);
            release(&item, Density::Lead, true).to_html()
        });
        let (banner, rest) = html.split_once("lq-release__head").unwrap();
        assert!(banner.contains(r#"fetchpriority="high" loading="eager""#), "{banner}");
        assert!(!rest.contains("fetchpriority") && rest.contains(r#"loading="lazy""#), "{rest}");
    }
}
