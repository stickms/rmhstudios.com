//! Home's "What's new" card (`components/home/HomeUpdates.tsx`), from `GET /api/home/updates`.

use leptos::prelude::*;
use serde::Deserialize;

use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Size, Variant};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Update {
    pub kind: String,
    pub title: String,
    pub line: Option<String>,
    pub bullets: Vec<String>,
    pub date: String,
    pub href: String,
    /// The live sitewide announcement, which then needs no row of its own.
    pub live: bool,
    pub icon_path: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct Updates {
    pub items: Vec<Update>,
}

/// Nothing when there is nothing to say.
pub fn card(updates: Updates) -> Option<AnyView> {
    if updates.items.is_empty() {
        return None;
    }
    let t = use_t("feed");
    let rows = updates.items.into_iter().enumerate().map(row).collect_view();
    let all = [Variant::Ghost.class(Size::Sm), " home-updates__all"].concat();
    let view = view! {
        <section class="home-updates" aria-labelledby="home-up-h" data-slot="home-updates">
            <div class="home-updates__head">
                <h2 id="home-up-h" class="home-updates__title">{t.s("home-up-title", "What's new")}</h2>
                <a
                    data-slot="button"
                    data-variant="ghost"
                    data-size="sm"
                    class=all
                    href=[localized("/site-history").as_str(), "#changes"].concat()
                >
                    {t.s("home-up-all", "All updates")}
                </a>
            </div>
            <ol class="home-updates__list">{rows}</ol>
        </section>
    };
    Some(view.into_any())
}

fn row((at, item): (usize, Update)) -> impl IntoView {
    let t = use_t("feed");
    let (kind, mark) = match item.kind.as_str() {
        "game" => (t.s("home-up-kind-game", "New game"), Icon::Gamepad2),
        "app" => (t.s("home-up-kind-app", "New app"), Icon::AppWindow),
        "announcement" => (t.s("home-up-kind-announcement", "Announcement"), Icon::Megaphone),
        _ => (t.s("home-up-kind-patch", "Patch notes"), Icon::ScrollText),
    };
    let day = Moment::read(&item.date).map(|at| at.day(Day::Short));
    let id = ["home-up-", &at.to_string()].concat();
    let named = |end: &str| [id.as_str(), end].concat();
    let href = match item.href.split_once('#') {
        Some((path, hash)) => [localized(path).as_str(), "#", hash].concat(),
        None => localized(&item.href),
    };
    let detail = if !item.bullets.is_empty() {
        // `dir` on the text alone: the bullet stands on the page's side.
        let bullets = item.bullets.into_iter().map(|b| view! { <li><span dir="auto">{b}</span></li> }).collect_view();
        Some(view! { <ul class="home-up__bullets">{bullets}</ul> }.into_any())
    } else {
        item.line
            .filter(|line| !line.is_empty())
            .map(|line| view! { <span class="home-up__line" dir="auto">{line}</span> }.into_any())
    };
    view! {
        <li>
            <a
                href=href
                class="home-up"
                data-kind=item.kind
                aria-labelledby=named("-t")
                aria-describedby=[id.as_str(), "-m ", &id, "-d"].concat()
            >
                <span class="home-up__mark" aria-hidden="true">
                    {match item.icon_path.filter(|path| !path.is_empty()) {
                        Some(path) => {
                            view! {
                                <img src=path alt="" width="36" height="36" loading="lazy" decoding="async" />
                            }
                                .into_any()
                        }
                        None => icon(mark, "home-up__icon").into_any(),
                    }}
                </span>
                <div class="home-up__main">
                    <span id=named("-m") class="home-up__meta">
                        <span class="home-up__kind">{kind}</span>
                        <span aria-hidden="true" class="home-up__sep">"·"</span>
                        <time datetime=item.date>{day}</time>
                    </span>
                    <span id=named("-t") class="home-up__title" dir="auto">{item.title}</span>
                    <div id=named("-d") class="home-up__detail">{detail}</div>
                </div>
                {icon(Icon::ArrowUpRight, "home-up__go flip")}
            </a>
        </li>
    }
}
