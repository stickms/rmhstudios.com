//! A HUD and a loadout in a list.

use kit::{Html, act, html, number, use_t};
use tf2_loadout::catalog::Index;
use tf2_ui::icons;
use tf2_ui::{Hue, Icon, IconBtn, encode, icon, pill, t};

use crate::Msg;
use crate::feed::{Author, Hud, Loadout, Origin, Seen};
use crate::lists::CLASSES;

/// As many of its items as a card shows.
const ITEMS: usize = 8;

const CARD: &str = "arrive relative flex flex-col gap-2 rounded-app border border-app-border bg-app-bg-subtle p-4 hover:border-app-border-bright";
/// It covers the card, so that a press anywhere opens it.
const TITLE: &str =
    "block truncate hover:underline after:absolute after:inset-0 after:content-[''] focus-visible:after:rounded-app";
const PLAIN: &str = "inline-flex h-7 items-center rounded-app-sm border border-app-border-bright px-2 text-xs font-semibold text-app-text hover:bg-app-surface-hover pointer-coarse:h-11";
const FILLED: &str = "inline-flex h-7 items-center rounded-app-sm bg-app-accent px-2 text-xs font-semibold text-app-accent-fg hover:bg-app-accent-hover pointer-coarse:h-11";

fn seen(removed: bool, by: Seen) -> Html {
    let t = t();
    html! {
        @if removed {
            (pill(Hue::Danger, use_t("workshop-reports").s("removed-pill", "Removed by a moderator")))
        } @else if by == Seen::Private {
            (pill(Hue::Warning, t.s("private", "Private")))
        } @else if by == Seen::Unlisted {
            (pill(Hue::Info, t.s("unlisted", "Unlisted")))
        }
    }
}

fn by(author: Option<&Author>, of: Option<&Origin>) -> Html {
    let t = t();
    html! {
        p class="text-xs text-app-text-dim" {
            @if let Some(author) = author { (t.with("by", "by {{name}}", &[("name", &author.name)])) }
            @if let Some(of) = of { " · " (t.with("fork-of", "fork of {{title}}", &[("title", &of.title)])) }
        }
    }
}

fn count(shape: Icon, name: &str, of: f64) -> Html {
    html! {
        span class="inline-flex items-center gap-1" title=(name) {
            (icon(shape, "size-3.5")) span class="sr-only" { (name) " " } (number(of))
        }
    }
}

fn remove(id: &str, label: &str) -> Html {
    IconBtn {
        icon: Some(icons::TRASH_2),
        small: true,
        label,
        press: act(&Msg::Remove(id.into())),
        ..IconBtn::default()
    }
    .html()
}

pub fn hud(hud: &Hud, mine: bool) -> Html {
    let t = t();
    html! {
        article class=(CARD) {
            div class="flex items-start justify-between gap-2" {
                h2 class="tf2hud-title min-w-0 truncate text-xl" { a href={ "/tf2/hud-editor/h/" (encode(&hud.slug)) } class=(TITLE) dir="auto" { (hud.title) } }
                (seen(hud.removed, hud.visibility))
            }
            (by(hud.author.as_ref(), hud.fork_of.as_ref()))
            @if !hud.description.is_empty() { p dir="auto" class="line-clamp-2 text-sm text-app-text-muted" { (hud.description) } }
            @if !hud.tags.is_empty() {
                ul class="flex flex-wrap gap-1" aria-label=(t.s("tags-label", "Tags")) {
                    @for tag in &hud.tags { li { (pill(Hue::Neutral, tag)) } }
                }
            }
            div class="mt-auto flex items-center justify-between gap-2 pt-1" {
                span class="flex items-center gap-3 text-xs text-app-text-muted" {
                    (count(icons::HEART, t.s("likes", "Likes"), hud.like_count))
                    (count(icons::GIT_FORK, t.s("forks", "Forks"), hud.fork_count))
                    (count(icons::DOWNLOAD, t.s("downloads", "Downloads"), hud.download_count))
                }
                div class="relative z-10 flex items-center gap-1" {
                    @if mine {
                        (remove(&hud.id, &t.with("delete-hud", "Delete {{name}}", &[("name", &hud.title)])))
                        a href={ "/tf2/hud-editor/editor?hud=" (encode(&hud.id)) } class=(FILLED) { (t.s("open", "Open")) }
                    } @else {
                        a href={ "/tf2/hud-editor/editor?fork=" (encode(&hud.id)) } class=(PLAIN) { (t.s("edit-copy", "Edit a copy")) }
                    }
                }
            }
        }
    }
}

pub fn loadout(set: &Loadout, catalog: Option<&Index>, mine: bool) -> Html {
    let t = t();
    let class = CLASSES
        .iter()
        .find(|(id, ..)| *id == set.tf_class)
        .map_or(set.tf_class.as_str(), |&(_, key, name)| t.s(key, name));
    let shown: Vec<_> = catalog
        .iter()
        .flat_map(|catalog| {
            set.slots.iter().filter_map(|(_, worn)| {
                Some((catalog.item(worn.item)?, worn.paint.and_then(|paint| catalog.paint(paint))))
            })
        })
        .take(ITEMS)
        .collect();
    let to = ["/tf2/loadout/l/", &encode(&set.slug)].concat();
    html! {
        article class=(CARD) {
            div class="flex items-start justify-between gap-2" {
                h2 class="tf2hud-title min-w-0 truncate text-xl" { a href=(to) class=(TITLE) dir="auto" { (set.title) } }
                div class="flex shrink-0 items-center gap-1" { (pill(Hue::Accent, class)) (seen(set.removed, set.visibility)) }
            }
            (by(set.author.as_ref(), set.fork_of.as_ref()))
            @if !shown.is_empty() {
                ul class="grid grid-cols-4 gap-1.5" aria-label=(t.s("items", "Items")) {
                    @for (item, paint) in shown { li { (tf2_ui::tile(item, paint)) } }
                }
            }
            @if !set.description.is_empty() { p dir="auto" class="line-clamp-2 text-sm text-app-text-muted" { (set.description) } }
            div class="mt-auto flex items-center justify-between gap-2 pt-1" {
                span class="flex items-center gap-3 text-xs text-app-text-muted" {
                    (count(icons::HEART, t.s("likes", "Likes"), set.like_count))
                    (count(icons::GIT_FORK, t.s("forks", "Forks"), set.fork_count))
                }
                div class="relative z-10 flex items-center gap-1" {
                    @if mine {
                        (remove(&set.id, &t.with("delete-loadout", "Delete {{name}}", &[("name", &set.title)])))
                        a href={ "/tf2/loadout?id=" (encode(&set.id)) } class=(FILLED) { (t.s("edit", "Edit")) }
                    } @else {
                        a href=(to) class=(PLAIN) { (t.s("open", "Open")) }
                    }
                }
            }
        }
    }
}
