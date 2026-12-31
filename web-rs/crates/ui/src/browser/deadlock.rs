//! What a press does on the Deadlock tracker's pages (`pages/deadlock/`): look a player up, choose a hero, sort and
//! filter a table, open what is folded, show more, and write each moment in the reader's zone and words.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlFormElement, HtmlImageElement, HtmlInputElement, KeyboardEvent};

use super::dom::{all, esc, find, served, set_attr};
use super::{api, listen, stay};
use crate::calc::deadlock::{SteamId, parse_steam_id};

pub fn attach() {
    let Some(root) = document().query_selector("[data-dl]").ok().flatten() else { return };
    told(&root);
    {
        let root = root.clone();
        listen(&document(), "click", false, move |event| pressed(&root, &event));
    }
    listen(&root, "change", false, |event| {
        let chosen = at(&event, "select[data-dl-submit]").and_then(|select| select.closest("form").ok().flatten());
        if let Some(form) = chosen {
            let _ = form.unchecked_into::<HtmlFormElement>().request_submit();
        }
    });
    live(&root);
    lookup(&root);
    // A picture that does not come gives way to the initial.
    listen(&root, "error", true, |event| {
        if let Some(img) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) {
            blank(&img);
        }
    });
    for img in all::<HtmlImageElement>(&root, "img[data-dl-initial]") {
        if img.complete() && img.natural_width() == 0 {
            blank(&img);
        }
    }
}

fn at(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn blank(img: &Element) {
    let Some(initial) = img.get_attribute("data-dl-initial") else { return };
    let class = img.get_attribute("class").unwrap_or_default();
    let Ok(span) = document().create_element("span") else { return };
    let _ = span.set_attribute("class", &format!("{class} dl-avatar--blank"));
    let _ = span.set_attribute("aria-hidden", "true");
    span.set_text_content(Some(&initial));
    let _ = img.replace_with_with_node_1(&span);
}

/* Moments. */

fn lang() -> String {
    document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_else(|| "en".into())
}

/// `new Intl[name](lang, options).format(…args)`.
fn intl(name: &str, options: &[(&str, &str)], args: &js_sys::Array) -> Option<String> {
    let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let kind: js_sys::Function = js_sys::Reflect::get(&intl, &name.into()).ok()?.dyn_into().ok()?;
    let object = js_sys::Object::new();
    for (key, value) in options {
        let _ = js_sys::Reflect::set(&object, &(*key).into(), &(*value).into());
    }
    let format = js_sys::Reflect::construct(&kind, &js_sys::Array::of2(&lang().into(), &object)).ok()?;
    let method: js_sys::Function = js_sys::Reflect::get(&format, &"format".into()).ok()?.dyn_into().ok()?;
    js_sys::Reflect::apply(&method, &format, args).ok()?.as_string()
}

/// Every moment the server wrote as its UTC day, as React writes it (`useDlFormat`).
fn told(within: &Element) {
    for time in all::<Element>(within, "time[data-dl-when]") {
        let moment = js_sys::Date::new(&time.get_attribute("datetime").unwrap_or_default().into());
        if moment.get_time().is_nan() {
            continue;
        }
        let day = [("month", "short"), ("day", "numeric"), ("year", "numeric")];
        let text = match time.get_attribute("data-dl-when").as_deref() {
            Some("ago") => {
                let seconds = ((moment.get_time() - js_sys::Date::now()) / 1000.0).round();
                let (size, unit) = [
                    (31_536_000.0, "year"),
                    (2_592_000.0, "month"),
                    (86_400.0, "day"),
                    (3600.0, "hour"),
                    (60.0, "minute"),
                ]
                .into_iter()
                .find(|(size, _)| seconds.abs() >= *size)
                .unwrap_or((1.0, "second"));
                let count = JsValue::from_f64((seconds / size).round());
                intl("RelativeTimeFormat", &[("numeric", "auto")], &js_sys::Array::of2(&count, &unit.into()))
            }
            Some("time") => intl(
                "DateTimeFormat",
                &[("month", "short"), ("day", "numeric"), ("hour", "numeric"), ("minute", "2-digit")],
                &js_sys::Array::of1(&moment),
            ),
            _ => intl("DateTimeFormat", &day, &js_sys::Array::of1(&moment)),
        };
        if let Some(text) = text {
            time.set_text_content(Some(&text));
        }
    }
}

/* Presses. */

/// Marks the pressed one of a row of choices.
fn press(within: &Element, selector: &str, pressed: &Element) {
    for other in all::<Element>(within, selector) {
        set_attr(&other, "aria-pressed", Some(if &other == pressed { "true" } else { "false" }));
    }
}

fn pressed(root: &Element, event: &Event) {
    let Some(button) = at(event, "button") else { return };
    if !root.contains(Some(&button)) {
        return;
    }
    let has = |name: &str| button.has_attribute(name);
    let table = || button.closest("[data-dl-table]").ok().flatten();
    if has("data-dl-sort") {
        if let Some(table) = table() {
            press(&table, "[data-dl-sort]", &button);
            for head in all::<Element>(&table, "th") {
                set_attr(&head, "aria-sort", None);
            }
            if let Some(head) = button.closest("th").ok().flatten() {
                set_attr(&head, "aria-sort", Some(if has("data-dl-up") { "ascending" } else { "descending" }));
            }
            arrange(&table);
        }
    } else if has("data-dl-slot") {
        if let Some(table) = table() {
            press(&table, "[data-dl-slot]", &button);
            arrange(&table);
        }
    } else if has("data-dl-all") {
        if let Some(table) = table() {
            let open = button.get_attribute("aria-expanded").as_deref() == Some("true");
            set_attr(&button, "aria-expanded", Some(if open { "false" } else { "true" }));
            arrange(&table);
        }
    } else if let Some(path) = button.get_attribute("data-dl-path") {
        if let Some(section) = button.closest("[data-dl-paths]").ok().flatten() {
            press(&section, "[data-dl-path]", &button);
            for grid in all::<Element>(&section, "[data-dl-grid]") {
                set_attr(&grid, "hidden", (grid.get_attribute("data-dl-grid").as_ref() != Some(&path)).then_some(""));
            }
        }
    } else if has("data-dl-open") {
        if let Some(body) = button.parent_element().and_then(|patch| find::<Element>(&patch, ".dl-patch__body")) {
            set_attr(&body, "hidden", None);
            set_attr(&body, "tabindex", Some("-1"));
            super::dom::focus(&body);
            button.remove();
        }
    } else if let Some(other) = button.get_attribute("data-dl-fold") {
        if let Some(build) = button.parent_element() {
            let open = button.get_attribute("aria-expanded").as_deref() == Some("true");
            for phase in all::<Element>(&build, "[data-dl-extra]") {
                set_attr(&phase, "hidden", open.then_some(""));
            }
            set_attr(&button, "aria-expanded", Some(if open { "false" } else { "true" }));
            // The button's two words change places.
            set_attr(&button, "data-dl-fold", Some(&button.text_content().unwrap_or_default()));
            button.set_text_content(Some(&other));
        }
    } else if let Some(id) = button.get_attribute("data-dl-copy") {
        copy(button, id);
    } else if let Some(url) = button.get_attribute("data-dl-more") {
        more(button, url);
    } else if let Some(url) = button.get_attribute("data-dl-swap") {
        swap(button, url);
    }
}

/// A table as its pressed chips say: in the pressed column's order, of the pressed kind, cut to its cap unless all of
/// it was asked for.
fn arrange(table: &Element) {
    let Some(body) = find::<Element>(table, "tbody") else { return };
    let sorts = all::<Element>(table, "[data-dl-sort]");
    let by = sorts.iter().position(|sort| sort.get_attribute("aria-pressed").as_deref() == Some("true")).unwrap_or(0);
    let up = sorts.get(by).is_some_and(|sort| sort.has_attribute("data-dl-up"));
    let value = |row: &Element| {
        let all = row.get_attribute("data-dl-row").unwrap_or_default();
        all.split(',').nth(by).and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0)
    };
    let mut rows = all::<Element>(&body, "tr[data-dl-row]");
    rows.sort_by(|a, b| {
        let (a, b) = (value(a), value(b));
        if up { a.total_cmp(&b) } else { b.total_cmp(&a) }
    });
    let slot = find::<Element>(table, "[data-dl-slot][aria-pressed='true']")
        .and_then(|chip| chip.get_attribute("data-dl-slot"))
        .filter(|slot| slot != "all");
    let cap = table.get_attribute("data-dl-cap").and_then(|cap| cap.parse::<usize>().ok()).unwrap_or(usize::MAX);
    let more = find::<Element>(table, "[data-dl-all]");
    let open = more.as_ref().is_some_and(|more| more.get_attribute("aria-expanded").as_deref() == Some("true"));
    let mut kind = 0;
    for row in &rows {
        let _ = body.append_child(row);
        let of_kind = slot.is_none() || row.get_attribute("data-slot") == slot;
        let shown = of_kind && (open || kind < cap);
        kind += usize::from(of_kind);
        set_attr(row, "hidden", (!shown).then_some(""));
    }
    if let Some(more) = more {
        set_attr(&more, "hidden", (kind <= cap).then_some(""));
        let words = more.get_attribute(if open { "data-dl-fewer" } else { "data-dl-all" }).unwrap_or_default();
        more.set_text_content(Some(&words.replace("{{n}}", &kind.to_string())));
    }
}

fn copy(button: Element, id: String) {
    let writing = window().navigator().clipboard().write_text(&id);
    wasm_bindgen_futures::spawn_local(async move {
        let copied = wasm_bindgen_futures::JsFuture::from(writing).await.is_ok();
        let said = button.get_attribute(if copied { "data-copied" } else { "data-failed" }).unwrap_or_default();
        let before = button.text_content().unwrap_or_default();
        set_attr(&button, "aria-live", Some("polite"));
        button.set_text_content(Some(&said));
        set_timeout(move || button.set_text_content(Some(&before)), Duration::from_secs(3));
    });
}

/// The next page of a list, taken from that page as the server draws it, after the rows that are here.
fn more(button: Element, url: String) {
    set_attr(&button, "disabled", Some(""));
    wasm_bindgen_futures::spawn_local(async move {
        let list = button.closest("[data-dl-list]").ok().flatten();
        let next = served(&url).await.and_then(|page| page.query_selector("[data-dl-list]").ok().flatten());
        let (Some(list), Some(next)) = (list, next) else {
            stay::go(&url);
            return;
        };
        // The button, or the item that holds it, gives way to what follows it.
        let held = if button.parent_element().as_ref() == Some(&list) {
            button
        } else {
            button.parent_element().unwrap_or(button)
        };
        held.remove();
        let mut first = None;
        while let Some(row) = next.first_element_child() {
            let _ = list.append_child(&row);
            first.get_or_insert(row);
        }
        told(&list);
        if let Some(first) = first {
            set_attr(&first, "tabindex", Some("-1"));
            super::dom::focus(&first);
        }
    });
}

/// The results of the page at `url` in place of these.
async fn results(url: &str) -> bool {
    let here = document().query_selector("[data-dl-results]").ok().flatten();
    let there = served(url).await.and_then(|page| page.query_selector("[data-dl-results]").ok().flatten());
    let (Some(here), Some(there)) = (here, there) else { return false };
    here.set_inner_html(&there.inner_html());
    told(&here);
    true
}

fn swap(button: Element, url: String) {
    set_attr(&button, "disabled", Some(""));
    wasm_bindgen_futures::spawn_local(async move {
        if !results(&url).await {
            stay::go(&url);
        }
    });
}

/// A search that follows what is typed, after a pause, and keeps the address with it.
fn live(root: &Element) {
    let Some(form) = find::<HtmlFormElement>(root, "form[data-dl-live]") else { return };
    let typed = Rc::new(Cell::new(0_u32));
    let show = {
        let form = form.clone();
        let typed = typed.clone();
        move |wait: u64| {
            let turn = typed.get() + 1;
            typed.set(turn);
            let (form, typed) = (form.clone(), typed.clone());
            set_timeout(
                move || {
                    if typed.get() != turn {
                        return;
                    }
                    let mut url = form.get_attribute("action").unwrap_or_default();
                    let mut mark = '?';
                    for input in all::<HtmlInputElement>(&form, "input[name]") {
                        let value = input.value();
                        let value = value.trim();
                        if !value.is_empty() {
                            let value = String::from(js_sys::encode_uri_component(value));
                            url.push_str(&format!("{mark}{}={value}", input.name()));
                            mark = '&';
                        }
                    }
                    wasm_bindgen_futures::spawn_local(async move {
                        if !results(&url).await {
                            // The page at that address is not one to take rows from: go to it.
                            if typed.get() == turn {
                                stay::go(&url);
                            }
                        } else if typed.get() == turn {
                            if let Ok(history) = window().history() {
                                let state = history.state().unwrap_or(JsValue::NULL);
                                let _ = history.replace_state_with_url(&state, "", Some(&url));
                            }
                        }
                    });
                },
                Duration::from_millis(wait),
            );
        }
    };
    let on_type = show.clone();
    listen(&form, "input", false, move |_| on_type(350));
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        show(0);
    });
}

/* The lookup box (`LookupBox.tsx`). */

#[derive(Deserialize)]
struct Found {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hit {
    account_id: u32,
    name: String,
    avatar: Option<String>,
    is_stack: bool,
    #[serde(rename = "matchesLast30d")]
    matches_last_30d: Option<u32>,
}

fn player(account: u32) {
    stay::go(&format!("/deadlock/player/{account}"));
}

fn close(lookup: &Element) {
    if let Some(list) = find::<Element>(lookup, ".dl-lookup__list") {
        list.remove();
    }
}

fn list(lookup: &Element, rows: &str) {
    close(lookup);
    let label = esc(&lookup.get_attribute("data-results").unwrap_or_default());
    let html = format!(r#"<ul class="dl-lookup__list" aria-label="{label}">{rows}</ul>"#);
    let _ = lookup.insert_adjacent_html("beforeend", &html);
}

fn row(lookup: &Element, hit: &Hit) -> String {
    let word = |name: &str| lookup.get_attribute(name).unwrap_or_default();
    let initial = esc(&hit.name.chars().take(1).flat_map(char::to_uppercase).collect::<String>());
    let picture = match &hit.avatar {
        Some(src) => format!(
            r#"<img class="dl-avatar dl-avatar--sm" src="{}" alt="" loading="lazy" decoding="async" data-dl-initial="{initial}">"#,
            esc(src)
        ),
        None => {
            format!(r#"<span class="dl-avatar dl-avatar--sm dl-avatar--blank" aria-hidden="true">{initial}</span>"#)
        }
    };
    let tag = if hit.is_stack {
        format!(r#"<span class="dl-tag dl-tag--brass">{}</span>"#, esc(&word("data-stack")))
    } else {
        String::new()
    };
    let games = match hit.matches_last_30d {
        Some(n) => word("data-games").replace("{{n}}", &n.to_string()),
        None => word("data-account").replace("{{id}}", &hit.account_id.to_string()),
    };
    format!(
        r#"<li><a class="dl-lookup__hit" href="/deadlock/player/{}">{picture}<span><span>{}</span> {tag}<br><span class="dl-muted dl-num">{}</span></span></a></li>"#,
        hit.account_id,
        esc(&hit.name),
        esc(&games)
    )
}

fn lookup(root: &Element) {
    let Some(lookup) = find::<Element>(root, "[data-dl-lookup]") else { return };
    let (Some(form), Some(input)) = (find::<Element>(&lookup, "form"), find::<HtmlInputElement>(&lookup, "input"))
    else {
        return;
    };
    let asked = Rc::new(Cell::new(0_u32));
    {
        let (lookup, input) = (lookup.clone(), input.clone());
        listen(&form, "submit", false, move |event| {
            event.prevent_default();
            let typed = input.value();
            let parsed = parse_steam_id(&typed);
            match parsed {
                SteamId::Empty => {}
                SteamId::Account(account) => {
                    close(&lookup);
                    input.set_value("");
                    player(account);
                }
                SteamId::Vanity(_) | SteamId::Name => {
                    let turn = asked.get() + 1;
                    asked.set(turn);
                    set_attr(&input, "aria-busy", Some("true"));
                    let (lookup, input, asked) = (lookup.clone(), input.clone(), asked.clone());
                    let vanity = matches!(parsed, SteamId::Vanity(_));
                    wasm_bindgen_futures::spawn_local(async move {
                        let q = String::from(js_sys::encode_uri_component(typed.trim()));
                        let found = api::get::<Found>(&format!("/api/deadlock/lookup?q={q}")).await;
                        if asked.get() != turn {
                            return;
                        }
                        set_attr(&input, "aria-busy", None);
                        match found {
                            Ok(found) if vanity && found.hits.len() == 1 => {
                                close(&lookup);
                                input.set_value("");
                                player(found.hits[0].account_id);
                            }
                            Ok(found) if found.hits.is_empty() => {
                                let none = esc(&lookup.get_attribute("data-none").unwrap_or_default());
                                list(&lookup, &format!(r#"<li class="dl-lookup__note">{none}</li>"#));
                            }
                            Ok(found) => {
                                let rows: String = found.hits.iter().map(|hit| row(&lookup, hit)).collect();
                                list(&lookup, &rows);
                            }
                            Err(error) => {
                                let said = esc(&error.message.unwrap_or_default());
                                list(&lookup, &format!(r#"<li class="dl-lookup__note" role="alert">{said}</li>"#));
                            }
                        }
                    });
                }
            }
        });
    }
    {
        let lookup = lookup.clone();
        listen(&document(), "pointerdown", false, move |event| {
            let inside = event.target().and_then(|at| at.dyn_into::<web_sys::Node>().ok());
            if !lookup.contains(inside.as_ref()) {
                close(&lookup);
            }
        });
    }
    let held: Element = lookup.clone();
    listen(&lookup, "keydown", false, move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            close(&held);
            if let Some(input) = find::<HtmlElement>(&held, "input") {
                let _ = input.focus();
            }
        }
    });
}
