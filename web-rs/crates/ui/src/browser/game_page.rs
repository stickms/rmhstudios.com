//! A title's library page (`pages/game_page.rs`) in the browser: the list's search, filters, folds and favourites, and
//! what the page's buttons do. The frame's drawer and Follow are `browser/steam.rs`'s.
//!
//! Every action is asked once and waited for. What changed is taken from the page as the server draws it then.

use std::cell::RefCell;
use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{all, find, focus, served, set_attr, set_style};
use super::{api, lazy, listen, storage};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{self, Confirm};
use crate::islands::toast;

/// A signed-out reader's favourites, kept on this device (`hooks/useLibraryCollections.ts`).
const FAVORITES: &str = "rmh-library-favorites";
const FOLDS: &str = "rmh-library-folds";
/// How long a model is waited for.
const ANSWER_MS: u32 = 60_000;

thread_local! {
    /// What is on its way, by what it acts on.
    static BUSY: RefCell<HashSet<String>> = RefCell::default();
}

fn begin(key: &str) -> bool {
    BUSY.with_borrow_mut(|busy| busy.insert(key.to_owned()))
}

fn done(key: &str) {
    BUSY.with_borrow_mut(|busy| busy.remove(key));
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn flag(element: &Element, name: &str, on: bool) {
    set_attr(element, name, Some(if on { "true" } else { "false" }));
}

fn hide(element: &Element, hidden: bool) {
    set_attr(element, "hidden", hidden.then_some(""));
}

fn value(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        String::new()
    }
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

#[derive(Clone)]
struct Here {
    root: Element,
    game: String,
    signed: bool,
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-gp-page]") else { return };
    let Some(article) = find::<Element>(&root, "[data-gp]") else { return };
    let here = Here { game: attr(&article, "data-gp"), signed: article.has_attribute("data-signed"), root };
    let root = here.root.clone();

    let at = here.clone();
    listen(&root, "click", false, move |event| click(&at, &event));
    let at = here.clone();
    listen(&root, "change", false, move |event| change(&at, &event));
    let at = here.clone();
    listen(&root, "input", false, move |event| input(&at, &event));
    let at = here.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = target(&event) else { return };
        if form.has_attribute("data-gp-new") {
            new_collection(&at, &form);
        } else if form.has_attribute("data-gp-ask") {
            ask(&at, &form);
        }
    });
    let at = here.clone();
    listen(&document(), "pointerdown", false, move |event| {
        let pressed = target(&event);
        for menu in all::<Element>(&at.root, "details[data-shut-outside][open]") {
            if !menu.contains(pressed.as_ref().map(AsRef::as_ref)) {
                set_attr(&menu, "open", None);
            }
        }
    });
    let at = here.clone();
    listen(&root, "keydown", false, move |event| keys(&at, &event));
    for name in ["pointerover", "focusin"] {
        let at = here.clone();
        listen(&root, name, false, move |event| reading(&at, &event));
    }

    system(&here);
    if !here.signed {
        let ids: Vec<String> = storage::read_json(FAVORITES).unwrap_or_default();
        for id in &ids {
            place(&here, id, true);
        }
    } else {
        import(&here);
    }
    apply(&here);
}

fn click(here: &Here, event: &Event) {
    let Some(pressed) = target(event) else { return };
    if download(here, event, &pressed) {
        return;
    }
    let Some(button) = closest(&pressed, "button[data-act]") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    let id = attr(&button, "data-id");
    match attr(&button, "data-act").as_str() {
        "gp-kind" => {
            for other in all::<Element>(&here.root, "[data-act=gp-kind]") {
                flag(&other, "aria-pressed", other == button);
            }
            apply(here);
            remember_filters(here);
        }
        "gp-clear" => {
            if let Some(menu) = closest(&button, "details") {
                for option in all::<HtmlInputElement>(&menu, "input") {
                    option.set_checked(false);
                }
            }
            apply(here);
            remember_filters(here);
        }
        "gp-fold" => fold(here, &button),
        "gp-fav" => favorite(here, &button),
        "gp-dismiss" => {
            if let Some(notice) = closest(&button, ".stm-notice") {
                notice.remove();
            }
            spawn_local(async {
                let body = json!({ "dismissNotice": true });
                let _ = api::send::<IgnoredAny>("POST", "/api/settings/playtime-privacy", &body).await;
            });
        }
        "gp-craft" => craft(here, &button),
        "gp-tricks" => {
            let open = attr(&button, "aria-expanded") != "true";
            flag(&button, "aria-expanded", open);
            redraw_part(here, "tricks");
        }
        "gp-trick-vote" => vote_trick(here, &button),
        "gp-star" => star(here, &attr(&button, "data-n")),
        "gp-review" => review(here, &button),
        "gp-sort" => {
            for other in all::<Element>(&here.root, "[data-act=gp-sort]") {
                flag(&other, "aria-pressed", other == button);
            }
            redraw_part(here, "reviews");
        }
        "gp-helpful" => helpful(&button),
        "gp-award" => award(here, &button),
        "gp-report" => {
            let entity = match attr(&button, "data-entity").as_str() {
                "game-guide" => "game-guide",
                _ => "game-review",
            };
            super::fetch(lazy::report(entity, id));
        }
        "gp-how" => {
            let open = attr(&button, "aria-expanded") != "true";
            flag(&button, "aria-expanded", open);
            if let Some(panel) = button.next_element_sibling() {
                hide(&panel, !open);
            }
        }
        "gp-hours" => {
            let status = find::<Element>(&here.root, "[data-gp-status]").map(|s| value(&s)).unwrap_or_default();
            track(here, status);
        }
        "gp-table" => {
            let on = attr(&button, "aria-pressed") != "true";
            flag(&button, "aria-pressed", on);
            button.set_text_content(Some(&attr(&button, if on { "data-chart" } else { "data-table" })));
            if let Some(figure) = closest(&button, "figure") {
                for (selector, shown) in [("[data-chart-table]", on), ("[data-chart-drawn]", !on)] {
                    if let Some(part) = find::<Element>(&figure, selector) {
                        hide(&part, !shown);
                    }
                }
            }
        }
        "gp-all" => all_records(here),
        _ => {}
    }
}

fn change(here: &Here, event: &Event) {
    let Some(changed) = target(event) else { return };
    if changed.has_attribute("data-filter-option") {
        apply(here);
        remember_filters(here);
    } else if changed.has_attribute("data-coll") {
        let Some(tick) = changed.dyn_ref::<HtmlInputElement>() else { return };
        let (name, on) = (attr(&changed, "data-coll"), tick.checked());
        let tick = tick.clone();
        collect(here, name, on, Some(tick));
    } else if changed.has_attribute("data-gp-status") {
        track(here, value(&changed));
    }
}

fn input(here: &Here, event: &Event) {
    let Some(typed) = target(event) else { return };
    if typed.has_attribute("data-gp-search") {
        apply(here);
    } else if typed.has_attribute("data-gp-hours") {
        if let Some(input) = typed.dyn_ref::<HtmlInputElement>() {
            let kept: String = input.value().chars().filter(|c| c.is_ascii_digit() || *c == '.').take(5).collect();
            if kept != input.value() {
                input.set_value(&kept);
            }
        }
    } else if typed.matches(".stm-textarea").unwrap_or_default() {
        count(here);
    } else if let Some(form) = closest(&typed, "[data-gp-new], [data-gp-ask]") {
        let least = if form.has_attribute("data-gp-ask") { 2 } else { 1 };
        if let Some(button) = find::<Element>(&form, "button[type=submit]") {
            let short = value(&typed).trim().chars().count() < least;
            set_attr(&button, "disabled", short.then_some(""));
        }
    }
}

fn keys(here: &Here, event: &Event) {
    let Some(pressed) = target(event) else { return };
    let key = event.unchecked_ref::<KeyboardEvent>().key();
    if key == "Escape" {
        if let Some(menu) = closest(&pressed, "details[data-shut-outside][open]") {
            set_attr(&menu, "open", None);
            if let Some(summary) = find::<Element>(&menu, "summary") {
                focus(&summary);
            }
        }
        return;
    }
    if pressed.tag_name() != "circle" {
        return;
    }
    let points = all::<Element>(&here.root, "[data-gp-points] circle");
    let Some(at) = points.iter().position(|p| *p == pressed) else { return };
    let last = points.len() - 1;
    let to = match key.as_str() {
        "ArrowLeft" | "ArrowUp" => at.saturating_sub(1),
        "ArrowRight" | "ArrowDown" => (at + 1).min(last),
        "Home" => 0,
        "End" => last,
        _ => return,
    };
    event.prevent_default();
    set_attr(&pressed, "tabindex", Some("-1"));
    set_attr(&points[to], "tabindex", Some("0"));
    if let Ok(focus) = super::field(&points[to], "focus").dyn_into::<js_sys::Function>() {
        let _ = focus.call0(&points[to]);
    }
}

/// The record under the pointer or the keyboard is marked and said.
fn reading(here: &Here, event: &Event) {
    let Some(point) = target(event).filter(|t| t.tag_name() == "circle") else { return };
    let Some(said) = find::<Element>(&here.root, "[data-reading]") else { return };
    for other in all::<Element>(&here.root, "[data-gp-points] circle") {
        set_attr(
            &other,
            "fill",
            Some(if other == point { "var(--chart-ink, var(--site-text))" } else { "transparent" }),
        );
    }
    said.set_text_content(point.get_attribute("aria-label").as_deref());
}

// ─── The library's list ──────────────────────────────────────────────────────

fn chosen(here: &Here, menu: &str) -> Vec<String> {
    all::<HtmlInputElement>(&here.root, &format!("[data-filter-menu={menu}] input"))
        .into_iter()
        .filter(HtmlInputElement::checked)
        .map(|option| attr(&option, "data-filter-option"))
        .collect()
}

fn kind(here: &Here) -> String {
    find::<Element>(&here.root, "[data-act=gp-kind][aria-pressed=true]")
        .map(|b| attr(&b, "data-kind"))
        .unwrap_or_default()
}

fn needle(here: &Here) -> String {
    find::<Element>(&here.root, "[data-gp-search]").map(|i| value(&i).trim().to_lowercase()).unwrap_or_default()
}

/// What the search and filters leave, and which sections are folded.
fn apply(here: &Here) {
    let (kind, needle) = (kind(here), needle(here));
    let (play, access) = (chosen(here, "play"), chosen(here, "access"));
    let filtering = !play.is_empty() || !access.is_empty();
    let folded: Vec<String> = storage::read_json(FOLDS).unwrap_or_default();
    let has = |row: &Element, name: &str, wanted: &[String]| {
        let met = attr(row, name);
        wanted.iter().all(|w| met.split(' ').any(|m| m == w))
    };
    let mut matching = HashSet::new();
    for section in all::<Element>(&here.root, "[data-sec]") {
        let mut shown = 0;
        for row in all::<Element>(&section, ".stm-row-wrap") {
            let app = row.has_attribute("data-app");
            let keeps = (kind.is_empty() || (kind == "app") == app)
                && has(&row, "data-play", &play)
                && has(&row, "data-access", &access)
                && (needle.is_empty() || attr(&row, "data-words").contains(&needle));
            hide(&row, !keeps);
            // The row's own `display` would win over `hidden`.
            set_style(&row, "display", (!keeps).then_some("none"));
            if keeps {
                shown += 1;
                matching.insert(attr(&row, "data-id"));
            }
        }
        hide(&section, shown == 0);
        let open = !needle.is_empty() || filtering || !folded.contains(&attr(&section, "data-sec"));
        if let Some(button) = find::<Element>(&section, ".stm-fold") {
            flag(&button, "aria-expanded", open);
        }
        for mark in all::<Element>(&section, "[data-fold]") {
            hide(&mark, (attr(&mark, "data-fold") == "open") != open);
        }
        if let Some(list) = find::<Element>(&section, "ul") {
            hide(&list, !open);
        }
        if let Some(count) = find::<Element>(&section, "[data-count]") {
            count.set_text_content(Some(&["(", &shown.to_string(), ")"].concat()));
        }
    }
    if let Some(empty) = find::<Element>(&here.root, "[data-gp-empty]") {
        hide(&empty, !matching.is_empty());
        empty.set_text_content(Some(&attr(&empty, if filtering { "data-filtered" } else { "data-searched" })));
    }
    if let Some(status) = find::<Element>(&here.root, "[data-matches]") {
        let said = attr(&status, "data-matches").replace("{{n}}", &matching.len().to_string());
        status.set_text_content(Some(if filtering { &said } else { "" }));
    }
    for (name, on) in [("play", play.len()), ("access", access.len())] {
        let Some(menu) = find::<Element>(&here.root, &format!("[data-filter-menu={name}]")) else { continue };
        set_attr(&menu, "data-active", (on > 0).then_some("true"));
        if let Some(count) = find::<Element>(&menu, ".stm-filtermenu-count") {
            count.set_text_content(Some(&on.to_string()));
            hide(&count, on == 0);
        }
        if let Some(clear) = find::<Element>(&menu, "[data-act=gp-clear]") {
            hide(&clear, on == 0);
        }
    }
}

/// The selection is in the address, as the library keeps it.
fn remember_filters(here: &Here) {
    let mut query = Vec::new();
    let kind = kind(here);
    if !kind.is_empty() {
        query.push(["kind=", &kind].concat());
    }
    for name in ["play", "access"] {
        let on = chosen(here, name);
        if !on.is_empty() {
            query.push([name, "=", &on.join(",")].concat());
        }
    }
    if let Ok(history) = window().history()
        && let Ok(path) = window().location().pathname()
    {
        let url = match query.is_empty() {
            true => path,
            false => [path, query.join("&")].join("?"),
        };
        let _ = history.replace_state_with_url(&history.state().unwrap_or_default(), "", Some(&url));
    }
}

fn fold(here: &Here, button: &Element) {
    let Some(section) = closest(button, "[data-sec]") else { return };
    let id = attr(&section, "data-sec");
    let mut folded: Vec<String> = storage::read_json(FOLDS).unwrap_or_default();
    match folded.iter().position(|f| *f == id) {
        Some(at) => {
            folded.remove(at);
        }
        None => folded.push(id),
    }
    storage::write_json(FOLDS, &folded);
    apply(here);
}

/// Moves a visitor's title into Favorites or back, among the titles by name.
fn place(here: &Here, id: &str, favorite: bool) {
    let Some(row) = find::<Element>(&here.root, &format!(".stm-row-wrap[data-id=\"{id}\"]")) else { return };
    if let Some(star) = find::<Element>(&row, ".stm-fav") {
        flag(&star, "aria-pressed", favorite);
        let label = attr(&star, if favorite { "data-remove" } else { "data-add" });
        set_attr(&star, "aria-label", Some(&label));
    }
    let to = match (favorite, row.has_attribute("data-app")) {
        (true, _) => "favorites",
        (false, true) => "apps",
        (false, false) => "games",
    };
    let Some(list) = find::<Element>(&here.root, &format!("[data-sec={to}] ul")) else { return };
    let name = |row: &Element| row.text_content().unwrap_or_default().trim().to_lowercase();
    let own = name(&row);
    let after = all::<Element>(&list, ".stm-row-wrap").into_iter().find(|other| *other != row && name(other) > own);
    let _ = list.insert_before(&row, after.as_ref().map(AsRef::as_ref));
}

fn favorite(here: &Here, star: &Element) {
    let Some(row) = closest(star, ".stm-row-wrap") else { return };
    let id = attr(&row, "data-id");
    let on = attr(star, "aria-pressed") != "true";
    if !here.signed {
        let mut ids: Vec<String> = storage::read_json(FAVORITES).unwrap_or_default();
        ids.retain(|other| *other != id);
        if on {
            ids.push(id.clone());
        }
        storage::write_json(FAVORITES, &ids);
        place(here, &id, on);
        apply(here);
        return;
    }
    if !begin("collections") {
        return;
    }
    flag(star, "aria-pressed", on);
    let (here, star) = (here.clone(), star.clone());
    spawn_local(async move {
        let body = json!({ "collection": "favorites", "gameId": id, "on": on });
        match api::send::<IgnoredAny>("POST", "/api/games/collections/item", &body).await {
            Ok(_) => redraw_collections(&here).await,
            Err(_) => {
                flag(&star, "aria-pressed", !on);
                toast::error("Could not update your collections.");
            }
        }
        done("collections");
    });
}

/// Favourites a member had kept in this browser move to their account, once.
fn import(here: &Here) {
    let ids: Vec<String> = storage::read_json(FAVORITES).unwrap_or_default();
    if ids.is_empty() {
        return;
    }
    let here = here.clone();
    spawn_local(async move {
        if api::send::<IgnoredAny>("POST", "/api/games/collections/import", &json!({ "ids": ids })).await.is_ok() {
            // The import is idempotent, so a failed removal only repeats it.
            storage::remove(FAVORITES);
            redraw_collections(&here).await;
        }
    });
}

/// Ticks or unticks the title in a collection. A refusal puts the box back.
fn collect(here: &Here, name: String, on: bool, tick: Option<HtmlInputElement>) {
    if !begin("collections") {
        if let Some(tick) = tick {
            tick.set_checked(!on);
        }
        return;
    }
    let here = here.clone();
    spawn_local(async move {
        let body = json!({ "collection": name, "gameId": here.game, "on": on });
        match api::send::<IgnoredAny>("POST", "/api/games/collections/item", &body).await {
            Ok(_) => redraw_collections(&here).await,
            Err(refused) => {
                if let Some(tick) = tick {
                    tick.set_checked(!on);
                }
                if let Some(words) = find::<Element>(&here.root, "[data-gp-colls]") {
                    let key = match refused.message.as_deref() {
                        Some("TOO_MANY") => "data-err-many",
                        Some("BAD_NAME") => "data-err-name",
                        _ => "data-err",
                    };
                    toast::error(attr(&words, key));
                }
            }
        }
        done("collections");
    });
}

fn new_collection(here: &Here, form: &Element) {
    let Some(input) = find::<HtmlInputElement>(form, "input") else { return };
    let name = input.value().trim().to_owned();
    if name.is_empty() {
        return;
    }
    input.set_value("");
    if let Some(button) = find::<Element>(form, "button") {
        set_attr(&button, "disabled", Some(""));
    }
    collect(here, name, true, None);
}

async fn fresh(here: &Here) -> Option<web_sys::DocumentFragment> {
    let pressed = |selector: &str| find::<Element>(&here.root, selector).is_some();
    let mut query = Vec::new();
    if pressed("[data-act=gp-sort][data-sort=recent][aria-pressed=true]") {
        query.push("sort=recent");
    }
    if pressed("[data-act=gp-tricks][aria-expanded=true]") {
        query.push("tricks=1");
    }
    let path = window().location().pathname().unwrap_or_default();
    served(&[path, query.join("&")].join("?")).await
}

/// Takes `selector`'s content from the page as it is now.
fn swap(here: &Here, page: &web_sys::DocumentFragment, selector: &str) {
    if let (Ok(Some(new)), Some(old)) = (page.query_selector(selector), find::<Element>(&here.root, selector)) {
        old.set_inner_html(&new.inner_html());
    }
}

async fn redraw_collections(here: &Here) {
    let Some(page) = fresh(here).await else {
        // What was done is done: the old list must not offer it again.
        let _ = window().location().reload();
        return;
    };
    swap(here, &page, "[data-gp-list]");
    swap(here, &page, "[data-gp-ticks]");
    apply(here);
}

fn redraw_part(here: &Here, part: &'static str) {
    let here = here.clone();
    spawn_local(async move { redraw(&here, part).await });
}

/// One section as the server draws it now. What is being written in the reviews stays.
async fn redraw(here: &Here, part: &str) {
    let page = fresh(here).await;
    let Some(page) = page else {
        let _ = window().location().reload();
        return;
    };
    let draft = find::<Element>(&here.root, ".stm-textarea").map(|a| value(&a));
    let stars = find::<Element>(&here.root, "[data-act=gp-star][aria-pressed=true]").map(|s| attr(&s, "data-n"));
    swap(here, &page, &format!("[data-gp-part={part}]"));
    if part == "reviews" {
        if let Some(area) = find::<HtmlTextAreaElement>(&here.root, ".stm-textarea")
            && let Some(draft) = draft
        {
            area.set_value(&draft);
            count(here);
        }
        if let Some(stars) = stars {
            star(here, &stars);
        }
    }
}

// ─── The title's buttons ─────────────────────────────────────────────────────

fn craft(here: &Here, button: &Element) {
    if !begin("craft") {
        return;
    }
    set_attr(button, "disabled", Some(""));
    let (here, button) = (here.clone(), button.clone());
    spawn_local(async move {
        let body = json!({ "gameId": here.game, "foil": attr(&button, "data-foil") == "true" });
        match api::send::<IgnoredAny>("POST", "/api/games/cards/craft", &body).await {
            Ok(_) => {
                toast::success(attr(&button, "data-done"));
                redraw(&here, "cards").await;
            }
            Err(_) => {
                toast::error(attr(&button, "data-failed"));
                set_attr(&button, "disabled", None);
            }
        }
        done("craft");
    });
}

fn track(here: &Here, status: String) {
    if !begin("tracker") {
        return;
    }
    let here = here.clone();
    let hours = find::<Element>(&here.root, "[data-gp-hours]").map(|i| value(&i)).unwrap_or_default();
    spawn_local(async move {
        let finished = status == "finished" || status == "completed";
        let minutes = (super::dom::parsed(&hours) * 60.0).round();
        let saved = if status.is_empty() {
            let path = format!("/api/arcade/backlog?gameId={}", here.game);
            api::act::<IgnoredAny>("DELETE", &path).await.is_ok()
        } else {
            let minutes = (finished && minutes > 0.0).then_some(minutes as i64);
            let body = json!({ "gameId": here.game, "status": status, "finishMinutes": minutes });
            api::send::<IgnoredAny>("PUT", "/api/arcade/backlog", &body).await.is_ok()
        };
        if !saved && let Some(select) = find::<Element>(&here.root, "[data-gp-status]") {
            toast::error(attr(&select, "data-failed"));
        }
        // Either way the card says what is kept.
        redraw(&here, "tracker").await;
        done("tracker");
    });
}

fn vote_trick(here: &Here, button: &Element) {
    if !begin("trick") {
        return;
    }
    let (here, button) = (here.clone(), button.clone());
    spawn_local(async move {
        let body = json!({ "trickId": attr(&button, "data-id") });
        match api::send::<IgnoredAny>("POST", "/api/nightrail/tricks/vote", &body).await {
            Ok(_) => redraw(&here, "tricks").await,
            Err(_) => {
                toast::error(attr(&button, "data-failed"));
            }
        }
        done("trick");
    });
}

fn star(here: &Here, chosen: &str) {
    let chosen: u8 = chosen.parse().unwrap_or(0);
    for star in all::<Element>(&here.root, "[data-act=gp-star]") {
        let n: u8 = attr(&star, "data-n").parse().unwrap_or(0);
        flag(&star, "data-on", n <= chosen);
        flag(&star, "aria-pressed", n == chosen);
    }
}

/// The counter, near the longest a review may be.
fn count(here: &Here) {
    let (Some(area), Some(counter)) =
        (find::<Element>(&here.root, ".stm-textarea"), find::<Element>(&here.root, "[data-gp-count]"))
    else {
        return;
    };
    let used = value(&area).encode_utf16().count();
    hide(&counter, used < 1800);
    flag(&counter, "data-full", used >= 2000);
    let words = attr(&counter, "data-words").replace("{{used}}", &used.to_string()).replace("{{max}}", "2000");
    counter.set_text_content(Some(&words));
}

fn say(here: &Here, words: &str) {
    if let Some(said) = find::<Element>(&here.root, "[data-gp-said]") {
        said.set_text_content(Some(words));
        hide(&said, words.is_empty());
    }
}

fn review(here: &Here, button: &Element) {
    let stars: u8 = find::<Element>(&here.root, "[data-act=gp-star][aria-pressed=true]")
        .and_then(|s| attr(&s, "data-n").parse().ok())
        .unwrap_or(0);
    if stars < 1 {
        say(here, &attr(button, "data-stars"));
        return;
    }
    if !begin("review") {
        return;
    }
    say(here, "");
    set_attr(button, "disabled", Some(""));
    let body = find::<Element>(&here.root, ".stm-textarea").map(|a| value(&a)).unwrap_or_default();
    let (here, button) = (here.clone(), button.clone());
    spawn_local(async move {
        let text = (!body.is_empty()).then_some(body);
        let path = format!("/api/games/{}/review", here.game);
        match api::send::<IgnoredAny>("PUT", &path, &json!({ "stars": stars, "body": text })).await {
            Ok(_) => {
                let saved = attr(&button, "data-saved");
                redraw(&here, "reviews").await;
                say(&here, &saved);
            }
            Err(_) => {
                say(&here, &attr(&button, "data-failed"));
                set_attr(&button, "disabled", None);
            }
        }
        done("review");
    });
}

/// Marked at once; a refusal is not said, as React says none.
fn helpful(button: &Element) {
    let id = attr(button, "data-id");
    let key = ["helpful:", &id].concat();
    if !begin(&key) {
        return;
    }
    let on = attr(button, "aria-pressed") != "true";
    flag(button, "aria-pressed", on);
    if let Some(count) = find::<Element>(button, "[data-n]") {
        let n: i64 = count.text_content().unwrap_or_default().parse().unwrap_or(0);
        count.set_text_content(Some(&(n + if on { 1 } else { -1 }).to_string()));
    }
    spawn_local(async move {
        let path = format!("/api/reviews/{id}/vote");
        let _ = match on {
            true => api::send::<IgnoredAny>("POST", &path, &json!({ "helpful": true })).await,
            false => api::act::<IgnoredAny>("DELETE", &path).await,
        };
        done(&key);
    });
}

/// Spends coins.
fn award(here: &Here, button: &Element) {
    if !begin("award") {
        return;
    }
    let (here, button) = (here.clone(), button.clone());
    spawn_local(async move {
        let body = json!({
            "awardId": attr(&button, "data-award"), "entityType": "review", "entityId": attr(&button, "data-id"),
        });
        let words = find::<Element>(&here.root, "[data-gp-part=reviews]");
        let word = |name: &str| words.as_ref().map(|w| attr(w, name)).unwrap_or_default();
        match api::send::<IgnoredAny>("POST", "/api/awards", &body).await {
            Ok(_) => {
                toast::success(word("data-sent"));
                redraw(&here, "reviews").await;
            }
            Err(refused) => {
                let poor = refused.message.as_deref() == Some("INSUFFICIENT_COINS");
                toast::error(word(if poor { "data-poor" } else { "data-refused" }));
            }
        }
        done("award");
    });
}

fn ask(here: &Here, form: &Element) {
    let Some(question) = find::<HtmlInputElement>(form, "input").map(|i| i.value()) else { return };
    if question.trim().chars().count() < 2 || !begin("ask") {
        return;
    }
    let (Some(busy), Some(answer), Some(button)) = (
        find::<Element>(&here.root, "[data-gp-busy]"),
        find::<Element>(&here.root, "[data-gp-answer]"),
        find::<Element>(form, "button"),
    ) else {
        return done("ask");
    };
    set_attr(&button, "disabled", Some(""));
    hide(&busy, false);
    answer.set_text_content(None);
    let (game, failed) = (here.game.clone(), attr(form, "data-failed"));
    spawn_local(async move {
        let body = json!({ "gameId": game, "question": question });
        match api::post_within::<Value>("/api/games/how-to-play", &body, ANSWER_MS).await {
            Ok(said) => answer.set_text_content(said["answer"].as_str()),
            Err(refused) => {
                toast::error(refused.message.unwrap_or(failed));
            }
        }
        hide(&busy, true);
        set_attr(&button, "disabled", None);
        done("ask");
    });
}

/// Every record, in a dialog, where the history can be cleared.
fn all_records(here: &Here) {
    let Some(template) = find::<web_sys::HtmlTemplateElement>(&here.root, "[data-gp-all]") else { return };
    let Some(open) = Dialog::open(Look::new(dialog::SM), &template.inner_html(), || {}) else { return };
    let (here, shown) = (here.clone(), open.clone());
    open.on("click", move |_, event| {
        if super::dom::act(&event).as_deref() != Some("clear") {
            return;
        }
        let Some(words) = find::<Element>(&here.root, "[data-gp-clear]") else { return };
        let (here, shown) = (here.clone(), shown.clone());
        spawn_local(async move {
            let agreed = dialogs::confirm(Confirm {
                title: attr(&words, "data-title"),
                description: Some(attr(&words, "data-description")),
                confirm_label: Some(attr(&words, "data-confirm")),
                cancel_label: Some(attr(&words, "data-cancel")),
                danger: true,
            })
            .await;
            if !agreed || !begin("bests") {
                return;
            }
            let path = format!("/api/games/{}/personal-bests", here.game);
            match api::act::<IgnoredAny>("DELETE", &path).await {
                Ok(_) => {
                    shown.close();
                    if let Some(card) = find::<Element>(&here.root, "#your-bests") {
                        card.remove();
                    }
                    toast::success(attr(&words, "data-done"));
                }
                Err(_) => {
                    toast::error(attr(&words, "data-failed"));
                }
            }
            done("bests");
        });
    });
}

// ─── A game to download ──────────────────────────────────────────────────────

/// `systemOf` (`lib/games/downloads.ts`): none for a phone, a tablet or a robot.
fn system_of(agent: &str) -> Option<&'static str> {
    let agent = agent.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| agent.contains(w));
    if has(&["android", "iphone", "ipad", "ipod", "mobile", "cros"]) {
        None
    } else if has(&["windows nt"]) {
        Some("windows")
    } else if has(&["macintosh", "mac os x"]) {
        Some("mac")
    } else {
        has(&["linux"]).then_some("linux")
    }
}

/// The button names one system and loads its newest version.
fn choose(here: &Here, system: &str) {
    let (Some(go), Some(own)) =
        (find::<Element>(&here.root, ".stm-get-go"), find::<Element>(&here.root, ".stm-get-menu [data-own]"))
    else {
        return;
    };
    let mut row = None;
    for other in all::<Element>(&here.root, ".stm-get-menu [data-system]") {
        let chosen = attr(&other, "data-system") == system;
        set_attr(&other, "aria-current", chosen.then_some("true"));
        if chosen {
            row = Some(other);
        }
    }
    let Some(row) = row else { return };
    set_attr(&go, "href", Some(&attr(&row, "href")));
    set_attr(&go, "aria-label", Some(&attr(&row, "aria-label")));
    set_attr(&go, "data-system", Some(system));
    own.set_text_content(row.text_content().as_deref().map(str::trim));
}

fn system(here: &Here) {
    if let Some(system) = window().navigator().user_agent().ok().as_deref().and_then(system_of) {
        choose(here, system);
    }
}

/// Whether the press was one of the download's.
fn download(here: &Here, event: &Event, pressed: &Element) -> bool {
    if let Some(row) = closest(pressed, ".stm-get-menu [data-system]") {
        choose(here, &attr(&row, "data-system"));
        if let Some(menu) = closest(&row, "details") {
            set_attr(&menu, "open", None);
        }
        return true;
    }
    let Some(go) = closest(pressed, ".stm-get-go") else { return false };
    // With no system of the reader's own the button opens the list.
    if !go.has_attribute("data-system")
        && let Some(menu) = find::<Element>(&here.root, ".stm-get-menu")
    {
        event.prevent_default();
        set_attr(&menu, "open", Some(""));
        if let Some(summary) = find::<Element>(&menu, "summary") {
            focus(&summary);
        }
    }
    true
}
