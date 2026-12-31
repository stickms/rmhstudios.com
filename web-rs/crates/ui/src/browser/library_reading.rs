//! My reading in the browser (`components/reading/{ReadingTimeSection,MyHighlightsPanel,HighlightsNotebook,
//! ShelvesPanel,ChallengePanel}.tsx`): reading time, the notebook's filters, selection, notes and export, the shelves'
//! switches and the year's goal. The server draws every list; after a change the list is asked for again.

mod cards;
mod export;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlFormElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, build, find, focus, set_attr};
use super::{api, lazy, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

/// The query goes this long after typing stops.
const TYPED_MS: u64 = 250;

struct Page {
    root: Element,
    /// The ticked highlights of the notebook.
    chosen: RefCell<HashSet<String>>,
    /// Which ask for the list is the latest: an older answer is dropped.
    asked: Cell<u32>,
}

type Held = Rc<Page>;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-reading]") else { return };
    let page = Rc::new(Page { root: root.clone(), chosen: RefCell::default(), asked: Cell::new(0) });
    let heard = page.clone();
    listen(&root, "click", false, move |event| click(&heard, &event));
    let heard = page.clone();
    listen(&root, "change", false, move |event| change(&heard, &event));
    let heard = page.clone();
    listen(&root, "submit", false, move |event| submit(&heard, &event));
    let heard = page.clone();
    listen(&root, "input", false, move |event| {
        let typed = target(&event).is_some_and(|at| at.matches("[data-filters] [name=q]").unwrap_or(false));
        if !typed {
            return;
        }
        let asked = heard.asked.get().wrapping_add(1);
        heard.asked.set(asked);
        let page = heard.clone();
        set_timeout(
            move || {
                if page.asked.get() == asked {
                    filtered(&page);
                }
            },
            Duration::from_millis(TYPED_MS),
        );
    });
    if find::<Element>(&root, "[data-time]").is_some() {
        leptos::task::spawn_local(async move { time(&page).await });
    }
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn tab(page: &Page) -> String {
    page.root.get_attribute("data-reading").unwrap_or_default()
}

/// A sentence the server wrote on the drawer.
fn word(page: &Page, name: &str) -> String {
    find::<Element>(&page.root, "[data-words]").and_then(|at| at.get_attribute(name)).unwrap_or_default()
}

fn lang() -> String {
    document().document_element().and_then(|at| at.get_attribute("lang")).unwrap_or_else(|| "en".into())
}

fn control_value(within: &Element, selector: &str) -> String {
    let Some(at) = find::<Element>(within, selector) else { return String::new() };
    if let Some(input) = at.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = at.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        at.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value).unwrap_or_default()
    }
}

/// The notebook's filters as the server and the export take them.
fn filters(page: &Page) -> Vec<(&'static str, String)> {
    let Some(form) = find::<Element>(&page.root, "[data-filters]") else { return Vec::new() };
    ["q", "kind", "hasNote", "visibility", "sort"]
        .into_iter()
        .map(|name| (name, control_value(&form, &["[name=", name, "]"].concat()).trim().to_owned()))
        .filter(|(_, value)| !value.is_empty())
        .collect()
}

fn grouped(page: &Page) -> bool {
    find::<HtmlInputElement>(&page.root, "[data-filters] [name=group]").is_some_and(|at| at.checked())
}

async fn list(page: &Page, cursor: Option<&str>) -> Option<Element> {
    let year = page.root.get_attribute("data-year").unwrap_or_default();
    let mut path = ["/api/rs/library-reading?tab=", &tab(page), "&year=", &year].concat();
    let mut with = |name: &str, value: &str| {
        path.push('&');
        path.push_str(name);
        path.push('=');
        path.push_str(&segment(value));
    };
    for (name, value) in filters(page) {
        with(name, &value);
    }
    if grouped(page) {
        with("group", "1");
    }
    if let Some(cursor) = cursor {
        with("cursor", cursor);
    }
    build(&api::part(&path).await.ok()?)
}

/// The list drawn again, in the place of the one there.
async fn redraw(page: &Held) {
    let asked = page.asked.get().wrapping_add(1);
    page.asked.set(asked);
    let new = list(page, None).await;
    if page.asked.get() != asked {
        return;
    }
    let (Some(new), Some(old)) = (new, find::<Element>(&page.root, "[data-panel]")) else { return };
    let _ = old.replace_with_with_node_1(&new);
    mark_chosen(page);
}

fn filtered(page: &Held) {
    page.chosen.borrow_mut().clear();
    let page = page.clone();
    leptos::task::spawn_local(async move { redraw(&page).await });
}

/// The next rows after those shown; a grouped row goes into its document's section.
async fn more(page: &Held, button: Element) {
    let Some(cursor) = button.get_attribute("data-cursor") else { return };
    set_attr(&button, "disabled", Some(""));
    let asked = page.asked.get();
    let new = list(page, Some(&cursor)).await;
    let (Some(new), Some(panel)) = (new, find::<Element>(&page.root, "[data-panel]")) else {
        set_attr(&button, "disabled", None);
        return;
    };
    if page.asked.get() != asked {
        return;
    }
    let into = find::<Element>(&panel, ":scope > ul, [data-list] > ul");
    let groups = all::<Element>(&new, "[data-group]");
    if groups.is_empty() {
        if let Some(into) = into {
            for row in all::<Element>(&new, "li[data-id]") {
                let _ = into.append_child(&row);
            }
        }
    } else if let Some(list) = find::<Element>(&panel, "[data-list]") {
        for group in groups {
            let id = group.get_attribute("data-group").unwrap_or_default();
            let there = all::<Element>(&list, "[data-group]")
                .into_iter()
                .find(|g| g.get_attribute("data-group") == Some(id.clone()));
            let Some(there) = there else {
                let _ = list.append_child(&group);
                continue;
            };
            if let Some(into) = find::<Element>(&there, "ul") {
                for row in all::<Element>(&group, "li[data-id]") {
                    let _ = into.append_child(&row);
                }
            }
            count_group(&there);
        }
    }
    let old = button.parent_element();
    match (find::<Element>(&new, ".lbc-more"), old) {
        (Some(next), Some(old)) => {
            let _ = old.replace_with_with_node_1(&next);
        }
        (None, Some(old)) => old.remove(),
        _ => {}
    }
    mark_chosen(page);
}

fn count_group(group: &Element) {
    let rows = all::<Element>(group, "li[data-id]").len();
    if let Some(at) = find::<Element>(group, "[data-group-count]") {
        let words = use_t("highlights").count("group-count", "{{count}} highlight", "{{count}} highlights", rows);
        at.set_text_content(Some(&words));
    }
}

/// The ticks and the bar under the list, from what is chosen.
fn mark_chosen(page: &Page) {
    let chosen = page.chosen.borrow();
    for row in all::<Element>(&page.root, "li[data-id]") {
        if let Some(tick) = find::<HtmlInputElement>(&row, "[data-pick]") {
            tick.set_checked(row.get_attribute("data-id").is_some_and(|id| chosen.contains(&id)));
        }
    }
    let Some(bar) = find::<Element>(&page.root, "[data-chosen]") else { return };
    set_attr(&bar, "hidden", chosen.is_empty().then_some(""));
    if let Some(count) = find::<Element>(&bar, "[data-count]") {
        let words = use_t("c-ui").count("selection-count", "{{count}} selected", "{{count}} selected", chosen.len());
        count.set_text_content(Some(&words));
    }
    let every = all::<Element>(&page.root, "[data-pick]").len() == chosen.len();
    if let Some(button) = find::<Element>(&bar, "[data-do=all]") {
        set_attr(&button, "disabled", every.then_some(""));
    }
}

fn source(row: &Element) -> cards::Source {
    let attr = |name: &str| row.get_attribute(name).unwrap_or_default();
    cards::Source { id: attr("data-id"), exact: attr("data-exact"), note: attr("data-note") }
}

fn click(page: &Held, event: &Event) {
    let Some(button) = target(event).and_then(|at| at.closest("button[data-do]").ok().flatten()) else { return };
    let Some(act) = button.get_attribute("data-do") else { return };
    let row = button.closest("li[data-id]").ok().flatten();
    let id = row.as_ref().and_then(|row| row.get_attribute("data-id")).unwrap_or_default();
    match act.as_str() {
        "again" => filtered(page),
        "unfilter" => {
            if let Some(form) = find::<HtmlFormElement>(&page.root, "[data-filters]") {
                form.reset();
            }
            filtered(page);
        }
        "more" => {
            let page = page.clone();
            leptos::task::spawn_local(async move { more(&page, button).await });
        }
        "forget" => forget(page, id, "data-failed"),
        "remove" => ask_then_forget(page, id),
        "edit" | "unedit" => {
            let Some(row) = row else { return };
            let editing = act == "edit";
            if let Some(form) = find::<HtmlFormElement>(&row, "[data-edit]") {
                if !editing {
                    form.reset();
                }
                set_attr(&form, "hidden", (!editing).then_some(""));
                if let Some(shown) = find::<Element>(&row, "[data-shown]") {
                    let empty = row.get_attribute("data-note").is_none_or(|note| note.is_empty());
                    set_attr(&shown, "hidden", (editing || empty).then_some(""));
                }
                let next = if editing { "textarea" } else { "[data-do=edit]" };
                if let Some(at) = find::<Element>(&row, next) {
                    focus(&at);
                }
            }
        }
        "cite" => {
            let Some(row) = row else { return };
            cite(&row);
        }
        "card" => {
            let Some(row) = row else { return };
            let page = page.clone();
            cards::open(vec![source(&row)], move || filtered(&page));
        }
        "all" => {
            let ids =
                all::<Element>(&page.root, "li[data-id]").iter().filter_map(|li| li.get_attribute("data-id")).collect();
            *page.chosen.borrow_mut() = ids;
            mark_chosen(page);
        }
        "none" => {
            page.chosen.borrow_mut().clear();
            mark_chosen(page);
        }
        "cards" => {
            let mut sources: Vec<cards::Source> = all::<Element>(&page.root, "li[data-id]")
                .iter()
                .filter(|li| li.get_attribute("data-id").is_some_and(|id| page.chosen.borrow().contains(&id)))
                .map(source)
                .collect();
            if sources.len() > cards::BATCH {
                let words = use_t("highlight-cards")
                    .s("batch-capped", "Making cards for the first {{max}} you selected.")
                    .replace("{{max}}", &cards::BATCH.to_string());
                toast::info(words);
                sources.truncate(cards::BATCH);
            }
            let page = page.clone();
            cards::open(sources, move || filtered(&page));
        }
        "export" | "export-chosen" => {
            let total = find::<Element>(&page.root, "[data-total]")
                .and_then(|at| at.get_attribute("data-total")?.parse().ok())
                .unwrap_or(0);
            let ids: Vec<String> = page.chosen.borrow().iter().cloned().collect();
            export::open(filters(page), ids, total);
        }
        "public" => publish_shelf(page, button),
        "unshelve" => {
            let Some(row) = button.closest("li[data-slug]").ok().flatten() else { return };
            let Some(slug) = row.get_attribute("data-slug") else { return };
            let page = page.clone();
            set_attr(&button, "disabled", Some(""));
            leptos::task::spawn_local(async move {
                let path = ["/api/reading/shelves?slug=", &segment(&slug)].concat();
                if api::act::<IgnoredAny>("DELETE", &path).await.is_ok() {
                    redraw(&page).await;
                } else {
                    set_attr(&button, "disabled", None);
                    toast::error(word(&page, "data-shelf-failed"));
                }
            });
        }
        "goal-edit" | "goal-cancel" => {
            let editing = act == "goal-edit";
            if let Some(form) = find::<Element>(&page.root, "[data-goal]") {
                set_attr(&form, "hidden", (!editing).then_some(""));
                if editing && let Some(field) = find::<Element>(&form, "[name=target]") {
                    focus(&field);
                }
            }
            if let Some(progress) = find::<Element>(&page.root, "[data-progress]") {
                set_attr(&progress, "hidden", editing.then_some(""));
            }
        }
        "goal-remove" => {
            let page = page.clone();
            set_attr(&button, "disabled", Some(""));
            leptos::task::spawn_local(async move {
                let year = page.root.get_attribute("data-year").unwrap_or_default();
                let path = ["/api/reading/goal?year=", &year].concat();
                if api::act::<IgnoredAny>("DELETE", &path).await.is_ok() {
                    redraw(&page).await;
                } else {
                    set_attr(&button, "disabled", None);
                    toast::error(word(&page, "data-goal-remove-failed"));
                }
            });
        }
        "track" => {
            let on = button.get_attribute("aria-checked").as_deref() != Some("true");
            save_time(page, json!({ "trackTime": on }), None);
        }
        "target-clear" => save_time(page, json!({ "weeklyMinutesTarget": null }), Some("data-saved")),
        "time-delete" => delete_time(page),
        _ => {}
    }
}

fn change(page: &Held, event: &Event) {
    let Some(at) = target(event) else { return };
    if at.matches("[data-filters] select, [data-filters] [name=group]").unwrap_or(false) {
        filtered(page);
    } else if at.has_attribute("data-pick") {
        let Some(id) = at.closest("li[data-id]").ok().flatten().and_then(|li| li.get_attribute("data-id")) else {
            return;
        };
        let on = at.unchecked_ref::<HtmlInputElement>().checked();
        if on {
            page.chosen.borrow_mut().insert(id);
        } else {
            page.chosen.borrow_mut().remove(&id);
        }
        mark_chosen(page);
    } else if at.has_attribute("data-move") {
        let Some(row) = at.closest("li[data-slug]").ok().flatten() else { return };
        let attr = |name: &str| row.get_attribute(name).unwrap_or_default();
        let select = at.unchecked_into::<HtmlSelectElement>();
        let body = json!({
            "slug": attr("data-slug"),
            "title": attr("data-title"),
            "pages": attr("data-pages").parse::<u32>().unwrap_or(0),
            "shelf": select.value(),
        });
        let was = attr("data-was");
        let page = page.clone();
        leptos::task::spawn_local(async move {
            if api::send::<IgnoredAny>("PUT", "/api/reading/shelves", &body).await.is_ok() {
                redraw(&page).await;
            } else {
                select.set_value(&was);
                toast::error(word(&page, "data-shelf-failed"));
            }
        });
    }
}

fn submit(page: &Held, event: &Event) {
    let Some(form) = event.target().and_then(|at| at.dyn_into::<HtmlFormElement>().ok()) else { return };
    event.prevent_default();
    if form.has_attribute("data-edit") {
        let Some(row) = form.closest("li[data-id]").ok().flatten() else { return };
        let id = row.get_attribute("data-id").unwrap_or_default();
        let note = control_value(&form, "textarea").trim().to_owned();
        let button = find::<Element>(&form, "button[type=submit]");
        if let Some(button) = &button {
            set_attr(button, "disabled", Some(""));
        }
        let page = page.clone();
        leptos::task::spawn_local(async move {
            let path = ["/api/reading/highlights/", &segment(&id)].concat();
            if api::send::<IgnoredAny>("PATCH", &path, &json!({ "note": note })).await.is_ok() {
                redraw(&page).await;
            } else {
                if let Some(button) = button {
                    set_attr(&button, "disabled", None);
                }
                toast::error(word(&page, "data-save-failed"));
            }
        });
    } else if form.has_attribute("data-goal") {
        let target: u32 = control_value(&form, "[name=target]").trim().parse().unwrap_or(0);
        if !(1..=100_000).contains(&target) {
            toast::error(word(page, "data-goal-bad"));
            return;
        }
        let year: i32 = page.root.get_attribute("data-year").and_then(|y| y.parse().ok()).unwrap_or(0);
        let body = json!({ "year": year, "unit": control_value(&form, "[name=unit]"), "target": target });
        let page = page.clone();
        leptos::task::spawn_local(async move {
            if api::send::<IgnoredAny>("PUT", "/api/reading/goal", &body).await.is_ok() {
                toast::success(word(&page, "data-goal-saved"));
                redraw(&page).await;
            } else {
                toast::error(word(&page, "data-goal-failed"));
            }
        });
    } else if form.has_attribute("data-target") {
        let minutes: u32 = control_value(&form, "[name=minutes]").trim().parse().unwrap_or(0);
        if !(10..=2000).contains(&minutes) {
            let invalid = find::<Element>(&page.root, "[data-time]").and_then(|at| at.get_attribute("data-invalid"));
            toast::error(invalid.unwrap_or_default());
            return;
        }
        save_time(page, json!({ "weeklyMinutesTarget": minutes }), Some("data-saved"));
    }
}

fn forget(page: &Held, id: String, failed: &'static str) {
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let path = ["/api/reading/highlights/", &segment(&id)].concat();
        if api::act::<IgnoredAny>("DELETE", &path).await.is_ok() {
            page.chosen.borrow_mut().remove(&id);
            redraw(&page).await;
        } else {
            toast::error(word(&page, failed));
        }
    });
}

fn ask_then_forget(page: &Held, id: String) {
    let question = Confirm {
        title: word(page, "data-remove-title"),
        description: Some(word(page, "data-remove-about")),
        confirm_label: Some(word(page, "data-remove")),
        danger: true,
        ..Confirm::default()
    };
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let Ok(asked) = lazy::confirm(question).await else { return };
        if asked.await {
            forget(&page, id, "data-save-failed");
        }
    });
}

/// The quote, then the document's title and its whole address (`citation`).
fn cite(row: &Element) {
    let attr = |name: &str| row.get_attribute(name).unwrap_or_default();
    let origin = window().location().origin().unwrap_or_default();
    let url = web_sys::Url::new_with_base(&attr("data-url"), &origin).map(|url| url.href()).unwrap_or_default();
    let text = ["“", &attr("data-exact"), "”\n— ", &attr("data-title"), "\n", &url].concat();
    let written = window().navigator().clipboard().write_text(&text);
    leptos::task::spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(written).await.is_ok() {
            toast::success(use_t("c-ui").s("copied", "Copied"));
        }
    });
}

fn publish_shelf(page: &Held, button: Element) {
    let Some(name) = button.get_attribute("data-shelf-pref") else { return };
    let on = button.get_attribute("aria-checked").as_deref() != Some("true");
    set_attr(&button, "disabled", Some(""));
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let mut body = serde_json::Map::new();
        body.insert(name, on.into());
        match api::send::<IgnoredAny>("PUT", "/api/reading/shelves/prefs", &body).await {
            Ok(_) => redraw(&page).await,
            Err(_) => {
                set_attr(&button, "disabled", None);
                toast::error(word(&page, "data-shelf-failed"));
            }
        }
    });
}

/// Reading time, asked for with the reader's time zone, and its days written as the reader writes them.
async fn time(page: &Page) {
    let zone = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new()).resolved_options();
    let zone = js_sys::Reflect::get(&zone, &"timeZone".into()).ok().and_then(|z| z.as_string()).unwrap_or_default();
    let lang = lang();
    let mut path = ["/api/rs/library-time?locale=", &segment(&lang)].concat();
    if !zone.is_empty() {
        path.push_str("&tz=");
        path.push_str(&segment(&zone));
    }
    let Ok(html) = api::part(&path).await else { return };
    let (Some(new), Some(old)) = (build(&html), find::<Element>(&page.root, "[data-time]")) else { return };
    let options = js_sys::Object::new();
    for (key, value) in [("weekday", "short"), ("month", "short"), ("day", "numeric"), ("timeZone", "UTC")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for day in all::<Element>(&new, "time[data-day]") {
        let Some(at) = day.get_attribute("data-day") else { continue };
        let date = js_sys::Date::new(&JsValue::from_str(&at));
        day.set_text_content(Some(&String::from(date.to_locale_date_string(&lang, &options))));
    }
    let _ = old.replace_with_with_node_1(&new);
}

fn time_word(page: &Page, name: &str) -> String {
    find::<Element>(&page.root, "[data-time]").and_then(|at| at.get_attribute(name)).unwrap_or_default()
}

fn save_time(page: &Held, body: serde_json::Value, said: Option<&'static str>) {
    let page = page.clone();
    let held = all::<Element>(&page.root, "[data-time] button");
    for button in &held {
        set_attr(button, "disabled", Some(""));
    }
    leptos::task::spawn_local(async move {
        match api::send::<IgnoredAny>("PUT", "/api/reading/time/prefs", &body).await {
            Ok(_) => {
                if let Some(said) = said {
                    toast::success(time_word(&page, said));
                }
                time(&page).await;
            }
            Err(_) => {
                for button in &held {
                    set_attr(button, "disabled", None);
                }
                toast::error(time_word(&page, "data-failed"));
            }
        }
    });
}

fn delete_time(page: &Held) {
    let question = Confirm {
        title: time_word(page, "data-delete-title"),
        description: Some(time_word(page, "data-delete-body")),
        confirm_label: Some(time_word(page, "data-delete-label")),
        danger: true,
        ..Confirm::default()
    };
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        match api::act::<IgnoredAny>("DELETE", "/api/reading/time").await {
            Ok(_) => {
                toast::success(time_word(&page, "data-deleted"));
                time(&page).await;
            }
            Err(_) => {
                toast::error(time_word(&page, "data-delete-failed"));
            }
        }
    });
}
