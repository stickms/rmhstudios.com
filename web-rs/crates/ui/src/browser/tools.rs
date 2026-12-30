//! The toolbox's index in the browser (`ToolboxHub.tsx`, `use-pinned-tools.ts`): its filter, and the tools a reader
//! pins, kept on this device and, for a member, on their account.

use std::rc::Rc;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlTemplateElement, Node};

use super::dom::{all, esc, find, set_attr};
use super::{api, listen, storage};
use crate::calc::tools as calc;
use crate::islands::tooltip;

const PINS: &str = "rmh-toolbox-pins";

pub fn attach() {
    let Ok(Some(hub)) = document().query_selector("[data-toolbox]") else { return };
    let hub = Rc::new(hub);
    let page = hub.clone();
    listen(&hub, "input", false, move |_| draw(&page));
    let page = hub.clone();
    listen(&hub, "click", false, move |event| click(&page, &event));
    let page = hub.clone();
    // Enter in the filter opens the first tool it leaves.
    listen(&hub, "keydown", false, move |event| open_first(&page, &event));
    let page = hub.clone();
    // A change made in another tab.
    listen(&window(), "storage", false, move |_| draw(&page));
    // The account's pins came with the page, and are newer than this device's copy.
    if let Some(account) = hub.get_attribute("data-account") {
        storage::write(PINS, &account);
    }
    tooltip::labels(&hub);
    draw(&hub);
}

fn pins(hub: &Element) -> Vec<String> {
    calc::pins(storage::read_json(PINS).unwrap_or_default(), |slug| {
        // Only what a selector can be made of.
        slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && find::<Element>(hub, &["section:not([data-pinned]) li[data-slug='", slug, "']"].concat()).is_some()
    })
}

fn open_first(hub: &Element, event: &Event) {
    let Some(key) = event.dyn_ref::<web_sys::KeyboardEvent>() else { return };
    let typed = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
    if key.key() != "Enter" || key.is_composing() || typed.is_none_or(|field| field.value().trim().is_empty()) {
        return;
    }
    if let Some(link) = find::<web_sys::HtmlElement>(hub, "li:not([hidden]) a.tbx-tool") {
        event.prevent_default();
        link.click();
    }
}

fn click(hub: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if target.closest("[data-slot=search-field] button").ok().flatten().is_some() {
        if let Some(field) = find::<HtmlInputElement>(hub, "input") {
            field.set_value("");
            let _ = field.focus();
        }
    } else if let Some(slug) = target
        .closest("button[aria-pressed]")
        .ok()
        .flatten()
        .and_then(|button| button.closest("li").ok().flatten())
        .and_then(|li| li.get_attribute("data-slug"))
    {
        let mut pins = pins(hub);
        match pins.iter().position(|pin| *pin == slug) {
            Some(at) => drop(pins.remove(at)),
            None => pins.push(slug),
        }
        storage::write_json(PINS, &pins);
        if hub.has_attribute("data-account") {
            // Best effort, as React's: this device already shows the change.
            leptos::task::spawn_local(async move {
                let body = json!({ "toolPins": pins });
                let _ = api::send::<IgnoredAny>("PUT", "/api/preferences/layout", &body).await;
            });
        }
    } else {
        return;
    }
    draw(hub);
}

fn draw(hub: &Element) {
    let query = find::<HtmlInputElement>(hub, "input").map(|field| field.value()).unwrap_or_default();
    if let Some(clear) = find::<Element>(hub, "[data-slot=search-field] button") {
        set_attr(&clear, "hidden", query.is_empty().then_some(""));
    }
    // While filtering, every match says what it does.
    set_attr(hub, "data-filtering", (!query.trim().is_empty()).then_some(""));
    let pins = pins(hub);
    // The pinned group is copies of the rows below. It is redrawn only when the pins change, so that a press on one of
    // its buttons keeps the focus.
    if let Some(list) = find::<Element>(hub, "[data-pinned] ul") {
        let there: Vec<_> = all::<Element>(&list, "li").iter().filter_map(|li| li.get_attribute("data-slug")).collect();
        if there != pins {
            list.set_text_content(None);
            for slug in &pins {
                let selector = ["section:not([data-pinned]) li[data-slug='", slug, "']"].concat();
                let copy = find::<Element>(hub, &selector)
                    .and_then(|row| row.clone_node_with_deep(true).ok())
                    .map(JsCast::unchecked_into::<Node>);
                if let Some(copy) = copy {
                    let _ = list.append_child(&copy);
                }
            }
            sidebar(&list);
        }
    }
    let mut any = false;
    for section in all::<Element>(hub, "section") {
        let shown: Vec<_> = all::<Element>(&section, "li")
            .into_iter()
            .filter(|row| {
                let words = [row.text_content(), row.get_attribute("data-words")];
                let words = words.into_iter().flatten().collect::<Vec<_>>().join(" ");
                let shown = calc::matches(&words, &query);
                set_attr(row, "hidden", (!shown).then_some(""));
                shown
            })
            .collect();
        any |= !shown.is_empty();
        set_attr(&section, "hidden", shown.is_empty().then_some(""));
    }
    if let Some(empty) = find::<Element>(hub, "[role=status]") {
        set_attr(&empty, "hidden", any.then_some(""));
    }
    paint(hub, &pins);
}

/// The sidebar's copy of the pinned group, for a member whose sidebar has the Toolbox.
fn sidebar(pinned: &Element) {
    let Ok(Some(slot)) = document().query_selector(".site-sidebar__local") else { return };
    let rows: String = all::<Element>(pinned, "li")
        .iter()
        .filter_map(|row| {
            let link = find::<Element>(row, "a")?;
            let icon = find::<Element>(&link, "svg")?.outer_html().replacen(" size-5", "", 1);
            let name = find::<Element>(&link, "span:last-child > span")?.text_content()?;
            let href = link.get_attribute("href")?;
            Some(
                [
                    r#"<li><a class="site-sidebar__sub-link" href=""#,
                    &esc(&href),
                    r#"">"#,
                    &icon,
                    "<span>",
                    &esc(&name),
                    "</span></a></li>",
                ]
                .concat(),
            )
        })
        .collect();
    let label = slot.get_attribute("data-label").unwrap_or_default();
    slot.set_inner_html(&match rows.is_empty() {
        true => rows,
        false => [r#"<ul class="site-sidebar__sub" aria-label=""#, &esc(&label), r#"">"#, &rows, "</ul>"].concat(),
    });
}

/// Each pin button says whether its tool is pinned.
fn paint(hub: &Element, pins: &[String]) {
    let Some(template) = find::<HtmlTemplateElement>(hub, "template") else { return };
    let icons = template.content();
    for row in all::<Element>(hub, "li[data-slug]") {
        let slug = row.get_attribute("data-slug").unwrap_or_default();
        let pinned = pins.contains(&slug);
        // The cutout a pinned tool left.
        let lifted = row.closest("[data-pinned]").ok().flatten().is_some();
        set_attr(&row, "data-taken", (pinned && !lifted).then_some(""));
        let Some(button) = find::<Element>(&row, "button") else { continue };
        if button.get_attribute("aria-pressed").as_deref() == Some(if pinned { "true" } else { "false" }) {
            continue;
        }
        set_attr(&button, "aria-pressed", Some(if pinned { "true" } else { "false" }));
        let name = find::<Element>(&row, "a > span:last-child > span").and_then(|span| span.text_content());
        let words = hub.get_attribute(if pinned { "data-say-unpin" } else { "data-say-pin" }).unwrap_or_default();
        set_attr(&button, "aria-label", Some(&words.replace("%s", &name.unwrap_or_default())));
        let selector = if pinned { ".lucide-pin-off" } else { ".lucide-pin" };
        let icon = icons.query_selector(selector).ok().flatten().and_then(|svg| svg.clone_node_with_deep(true).ok());
        if let Some(icon) = icon {
            button.set_text_content(None);
            let _ = button.append_child(&icon);
        }
    }
}
