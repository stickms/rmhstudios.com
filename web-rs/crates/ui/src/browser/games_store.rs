//! The Store's pages in the browser: the shelves that page sideways, the list tabs, the screenshots at full size, the
//! follow button and the reviews (`StoreCarousel.tsx`, `StoreShots.tsx`, `FollowGameButton.tsx`, `SteamReviews.tsx`).

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    Element, Event, HtmlDialogElement, HtmlElement, HtmlTextAreaElement, KeyboardEvent, ScrollBehavior, ScrollToOptions,
};

use super::dom::{all, build, find, set_attr};
use super::motion::motion_still;
use super::{api, lazy, listen};
use crate::address::segment;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".gs") else { return };
    for car in all::<Element>(&root, "[data-car]") {
        carousel(&car);
    }
    let heard = root.clone();
    let sort = Rc::new(Cell::new("helpful"));
    listen(&root, "click", false, move |event| click(&heard, &sort, &event));
    let heard = root.clone();
    listen(&root, "input", false, move |_| length(&heard));
    keys(&root);
}

fn rtl(element: &Element) -> bool {
    let style = window().get_computed_style(element).ok().flatten();
    style.and_then(|style| style.get_property_value("direction").ok()).is_some_and(|d| d == "rtl")
}

/// The dots and arrows from what the scroller has, measured again when it moves or changes size.
fn carousel(car: &Element) {
    let Some(track) = find::<HtmlElement>(car, ".gs-track") else { return };
    let (seen, own) = (track.clone(), car.clone());
    let measure = Rc::new(move || {
        let (width, whole) = (f64::from(seen.client_width()), f64::from(seen.scroll_width()));
        if width <= 0.0 {
            return;
        }
        let pages = (whole / width).round().max(1.0);
        // `scrollLeft` counts down from zero in a right-to-left page.
        let at = f64::from(seen.scroll_left()).abs();
        let page = if at >= whole - width - 2.0 { pages - 1.0 } else { (at / width).round().min(pages - 1.0) };
        for (step, off) in [("-1", page <= 0.0), ("1", page >= pages - 1.0)] {
            if let Some(arrow) = find::<Element>(&own, &["[data-step='", step, "']"].concat()) {
                set_attr(&arrow, "disabled", off.then_some(""));
            }
        }
        if let Some(dots) = find::<Element>(&own, ".gs-dots") {
            let drawn: String = (0..pages as usize)
                .filter(|_| pages > 1.0)
                .map(|i| if i == page as usize { r#"<span data-on=""></span>"# } else { "<span></span>" })
                .collect();
            dots.set_inner_html(&drawn);
        }
    });
    measure();
    let again = measure.clone();
    listen(&track, "scroll", false, move |_| again());
    let again = measure.clone();
    let observed = Closure::<dyn FnMut()>::new(move || again()).into_js_value();
    if let Ok(observer) = web_sys::ResizeObserver::new(observed.unchecked_ref()) {
        observer.observe(&track);
    }
}

fn press(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

fn click(root: &Element, sort: &Rc<Cell<&'static str>>, event: &Event) {
    if let Some(arrow) = press(event, "[data-step]") {
        step(&arrow);
    } else if let Some(tab) = press(event, "[data-tab]") {
        let chosen = tab.get_attribute("data-tab").unwrap_or_default();
        for other in all::<Element>(root, "[data-tab]") {
            let on = other.get_attribute("data-tab").is_some_and(|id| id == chosen);
            set_attr(&other, "aria-pressed", Some(if on { "true" } else { "false" }));
        }
        for panel in all::<Element>(root, "[data-panel]") {
            let on = panel.get_attribute("data-panel").is_some_and(|id| id == chosen);
            set_attr(&panel, "hidden", (!on).then_some(""));
        }
    } else if press(event, ".gs-shot-main").is_some() {
        if let Some(dialog) = find::<HtmlDialogElement>(root, "dialog.gs-view") {
            let _ = dialog.show_modal();
        }
    } else if let Some(thumb) = press(event, "[data-shot]") {
        show(root, &thumb);
    } else if let Some(arrow) = press(event, "[data-shot-step]") {
        turn(root, arrow.get_attribute("data-shot-step").as_deref() == Some("1"));
    } else if press(event, "[data-shot-close]").is_some() {
        if let Some(dialog) = find::<HtmlDialogElement>(root, "dialog.gs-view") {
            dialog.close();
        }
    } else if let Some(button) = press(event, "[data-follow]") {
        follow(button);
    } else if let Some(star) = press(event, "[data-star]") {
        rate(root, star.get_attribute("data-star").and_then(|n| n.parse().ok()).unwrap_or(0));
    } else if press(event, "[data-post]").is_some() {
        post(root, sort);
    } else if let Some(button) = press(event, "[data-sort]") {
        sort.set(if button.get_attribute("data-sort").as_deref() == Some("recent") { "recent" } else { "helpful" });
        for other in all::<Element>(root, "[data-sort]") {
            set_attr(&other, "aria-pressed", Some(if other == button { "true" } else { "false" }));
        }
        let (root, sort) = (root.clone(), sort.get());
        spawn_local(async move { refresh(&root, sort).await });
    } else if let Some(button) = press(event, "[data-vote]") {
        vote(button);
    } else if let Some(button) = press(event, "[data-report]") {
        let id = button.get_attribute("data-report").unwrap_or_default();
        spawn_local(async move {
            let _ = lazy::report("game-review", id).await;
        });
    } else if let Some(button) = press(event, "[data-award]") {
        award(root, sort.get(), &button);
    }
}

fn step(arrow: &Element) {
    let Some(track) = arrow.parent_element().and_then(|car| find::<HtmlElement>(&car, ".gs-track")) else { return };
    let mut by = f64::from(track.client_width())
        * if arrow.get_attribute("data-step").as_deref() == Some("1") { 1.0 } else { -1.0 };
    if rtl(&track) {
        by = -by;
    }
    let to = ScrollToOptions::new();
    to.set_left(by);
    to.set_behavior(if motion_still() { ScrollBehavior::Instant } else { ScrollBehavior::Smooth });
    track.scroll_by_with_scroll_to_options(&to);
}

/// Puts the thumbnail's picture on the stage and in the dialog.
fn show(root: &Element, thumb: &Element) {
    let said = |name| thumb.get_attribute(name).unwrap_or_default();
    let (src, alt) = (said("data-shot"), said("data-alt"));
    for other in all::<Element>(root, "[data-shot]") {
        set_attr(&other, "aria-current", (other == *thumb).then_some("true"));
    }
    if let Some(main) = find::<Element>(root, ".gs-shot-main") {
        set_attr(&main, "aria-label", Some(&said("data-open")));
        if let Some(picture) = find::<Element>(&main, "img") {
            set_attr(&picture, "src", Some(&src));
        }
    }
    let Some(view) = find::<Element>(root, "dialog.gs-view") else { return };
    if let Some(picture) = find::<Element>(&view, "img") {
        set_attr(&picture, "src", Some(&src));
        set_attr(&picture, "alt", Some(&alt));
    }
    for (selector, words) in [("p span", said("data-position")), ("p bdi", alt)] {
        if let Some(at) = find::<Element>(&view, selector) {
            at.set_text_content(Some(&words));
        }
    }
}

fn turn(root: &Element, forward: bool) {
    let thumbs = all::<Element>(root, "[data-shot]");
    let count = thumbs.len();
    let Some(at) = thumbs.iter().position(|t| t.has_attribute("aria-current")) else { return };
    let next = if forward { (at + 1) % count } else { (at + count - 1) % count };
    if let Some(thumb) = thumbs.get(next) {
        show(root, thumb);
    }
}

fn keys(root: &Element) {
    let Some(view) = find::<Element>(root, "dialog.gs-view") else { return };
    let (root, own) = (root.clone(), view.clone());
    listen(&view, "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        if key == "ArrowLeft" || key == "ArrowRight" {
            turn(&root, (key == "ArrowRight") != rtl(&own));
        }
    });
}

fn follow(button: Element) {
    let game = button.get_attribute("data-follow").unwrap_or_default();
    let following = button.get_attribute("aria-pressed").as_deref() == Some("true");
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        #[derive(serde::Deserialize)]
        struct State {
            following: bool,
        }
        let path = ["/api/games/", &segment(&game), "/follow"].concat();
        match api::act::<State>(if following { "DELETE" } else { "PUT" }, &path).await {
            Ok(state) => set_attr(&button, "aria-pressed", Some(if state.following { "true" } else { "false" })),
            Err(_) => {
                toast::error(button.get_attribute("data-failed").unwrap_or_default());
            }
        }
        set_attr(&button, "disabled", None);
    });
}

fn section(root: &Element) -> Option<Element> {
    find(root, "[data-reviews]")
}

fn words(root: &Element, name: &str) -> String {
    section(root).and_then(|s| s.get_attribute(name)).unwrap_or_default()
}

fn chosen(root: &Element) -> u8 {
    let stars = all::<Element>(root, "[data-star][aria-pressed='true']");
    stars.first().and_then(|s| s.get_attribute("data-star")).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn rate(root: &Element, stars: u8) {
    for star in all::<Element>(root, "[data-star]") {
        let n: u8 = star.get_attribute("data-star").and_then(|n| n.parse().ok()).unwrap_or(0);
        set_attr(&star, "aria-pressed", Some(if n == stars { "true" } else { "false" }));
        set_attr(&star, "data-on", Some(if n <= stars { "true" } else { "false" }));
    }
}

/// How much of the review is written, said once it is nearly full.
fn length(root: &Element) {
    let Some(area) = find::<HtmlTextAreaElement>(root, ".gs-write textarea") else { return };
    let Some(at) = find::<Element>(root, "[data-length]") else { return };
    let used = area.value().encode_utf16().count();
    let max = area.max_length().max(1) as usize;
    let template = at.get_attribute("data-length").unwrap_or_default();
    let said = if used * 10 >= max * 9 { template.replace("{{used}}", &used.to_string()) } else { String::new() };
    at.set_text_content(Some(&said));
    set_attr(&at, "data-full", Some(if used >= max { "true" } else { "false" }));
}

fn status(root: &Element, said: &str) {
    if let Some(at) = find::<Element>(root, "[data-status]") {
        at.set_text_content(Some(said));
    }
}

fn post(root: &Element, sort: &Rc<Cell<&'static str>>) {
    let stars = chosen(root);
    if stars < 1 {
        status(root, &words(root, "data-pick"));
        return;
    }
    let Some(button) = find::<Element>(root, "[data-post]") else { return };
    let Some(game) = section(root).and_then(|s| s.get_attribute("data-reviews")) else { return };
    let body = find::<HtmlTextAreaElement>(root, ".gs-write textarea").map(|a| a.value()).unwrap_or_default();
    set_attr(&button, "disabled", Some(""));
    status(root, "");
    let (root, sort) = (root.clone(), sort.get());
    spawn_local(async move {
        let sent = json!({ "stars": stars, "body": (!body.is_empty()).then_some(body) });
        let path = ["/api/games/", &segment(&game), "/review"].concat();
        match api::send::<IgnoredAny>("PUT", &path, &sent).await {
            Ok(_) => {
                refresh(&root, sort).await;
                status(&root, &words(&root, "data-saved"));
            }
            Err(_) => status(&root, &words(&root, "data-error")),
        }
        set_attr(&button, "disabled", None);
    });
}

/// The server draws the reviews again. What is being written stays as it is. A failure keeps the list on screen.
async fn refresh(root: &Element, sort: &'static str) {
    let Some(old) = section(root) else { return };
    let game = old.get_attribute("data-reviews").unwrap_or_default();
    let path = ["/api/rs/store-reviews?game=", &segment(&game), "&sort=", sort].concat();
    let Ok(markup) = api::part(&path).await else { return };
    let Some(new) = build(&markup) else { return };
    for selector in ["[data-count]", "[data-list]"] {
        if let (Some(from), Some(to)) = (find::<Element>(&new, selector), find::<Element>(&old, selector)) {
            to.set_inner_html(&from.inner_html());
        }
    }
    if let (Some(from), Some(to)) = (find::<Element>(&new, ".gs-sort"), find::<Element>(&old, ".gs-sort")) {
        set_attr(&to, "hidden", from.get_attribute("hidden").as_deref());
    }
    for selector in ["[data-heading]", "[data-post]"] {
        if let (Some(from), Some(to)) = (find::<Element>(&new, selector), find::<Element>(&old, selector)) {
            to.set_text_content(from.text_content().as_deref());
        }
    }
    let template = find::<web_sys::HtmlTemplateElement>(&new, "[data-new-summary]");
    let summary = template.and_then(|t| t.content().first_element_child());
    if let (Some(from), Some(to)) = (summary, find::<Element>(root, ".gs-glance [data-summary]")) {
        to.set_inner_html(&from.inner_html());
    }
}

/// Marked at once and then told; a refusal leaves it as marked, as React does.
fn vote(button: Element) {
    let id = button.get_attribute("data-vote").unwrap_or_default();
    let voted = button.get_attribute("aria-pressed").as_deref() == Some("true");
    set_attr(&button, "aria-pressed", Some(if voted { "false" } else { "true" }));
    if let Some(n) = find::<Element>(&button, "[data-n]") {
        let count: u32 = n.text_content().and_then(|c| c.trim().parse().ok()).unwrap_or(0);
        let next = if voted { count.saturating_sub(1) } else { count + 1 };
        n.set_text_content(Some(&next.to_string()));
    }
    spawn_local(async move {
        let path = ["/api/reviews/", &segment(&id), "/vote"].concat();
        if voted {
            let _ = api::act::<IgnoredAny>("DELETE", &path).await;
        } else {
            let _ = api::send::<IgnoredAny>("POST", &path, &json!({ "helpful": true })).await;
        }
    });
}

fn award(root: &Element, sort: &'static str, button: &Element) {
    let award = button.get_attribute("data-award").unwrap_or_default();
    let review = button.get_attribute("data-review").unwrap_or_default();
    let root = root.clone();
    spawn_local(async move {
        let sent = json!({ "awardId": award, "entityType": "review", "entityId": review }).to_string();
        let answer =
            api::raw("POST", "/api/awards", Some(sent.into()), &[("content-type", "application/json")], Some(15_000))
                .await;
        match answer {
            Ok(answer) if answer.ok() => {
                toast::success(words(&root, "data-awarded"));
                refresh(&root, sort).await;
            }
            Ok(answer) if answer.body["error"] == "INSUFFICIENT_COINS" => {
                toast::error(words(&root, "data-poor"));
            }
            _ => {
                toast::error(words(&root, "data-award-failed"));
            }
        }
    });
}
