//! /settings/keyboard: this browser's keys are drawn into the rows, a new one is recorded in a field, and each change
//! is kept here and, for a member, on the account (`KeyboardSettings.tsx`, `ShortcutCapture.tsx`).

use std::cell::RefCell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlSelectElement, HtmlTemplateElement, KeyboardEvent};

use super::api::{self, ApiError};
use super::dom::{all, find, set_attr};
use super::{listen, storage};
use crate::islands::toast;
use crate::ui::keys::{self, Press, Refused};

const KEY: &str = "rmh:keyboard-prefs";

thread_local! {
    /// What has been recorded for the row that is open.
    static RECORDED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn mac() -> bool {
    window().navigator().platform().is_ok_and(|p| ["Mac", "iPhone", "iPad"].iter().any(|m| p.contains(m)))
}

fn read() -> Value {
    storage::read_json(KEY).unwrap_or_else(|| json!({ "singleKeys": "on", "overrides": {} }))
}

fn overrides(prefs: &Value) -> Map<String, Value> {
    prefs["overrides"].as_object().cloned().unwrap_or_default()
}

fn word(root: &Element, name: &str) -> String {
    root.get_attribute(name).unwrap_or_default()
}

fn spoken(root: &Element, steps: &[String]) -> String {
    let joined = [" ", &word(root, "data-then"), " "].concat();
    steps.iter().map(|s| keys::caps(s, mac()).join("+")).collect::<Vec<_>>().join(&joined)
}

fn make(tag: &str, class: &str, text: &str) -> Option<Element> {
    let element = document().create_element(tag).ok()?;
    element.set_class_name(class);
    element.set_text_content(Some(text));
    Some(element)
}

fn draw(root: &Element) {
    let prefs = read();
    let mode = prefs["singleKeys"].as_str().unwrap_or("on");
    let modifier = if mac() { "Option" } else { "Alt" };
    if let Some(select) = find::<HtmlSelectElement>(root, "[data-mode]") {
        select.set_value(mode);
        if let Some(alt) = find::<Element>(&select, "[data-modifier]") {
            alt.set_text_content(Some(&word(&alt, "data-modifier").replace("%{modifier}", modifier)));
        }
    }
    if let Some(hint) = find::<Element>(root, "[data-mode-hint]") {
        let text = word(&hint, &["data-", mode].concat()).replace("%{modifier}", modifier);
        hint.set_text_content(Some(&text));
    }
    let own = overrides(&prefs);
    let bound = keys::bindings(&prefs);
    for row in all::<Element>(root, "[data-shortcut]") {
        let id = word(&row, "data-shortcut");
        let defaults = keys::SHORTCUTS.iter().find(|s| s.0 == id).map(|s| s.1);
        if let (Some(line), Some(defaults)) = (find::<Element>(&row, "[data-default]"), defaults) {
            let steps: Vec<String> = defaults.iter().map(|k| (*k).to_owned()).collect();
            line.set_text_content(Some(&word(root, "data-default").replace("%{keys}", &spoken(root, &steps))));
        }
        if let Some(holder) = find::<Element>(&row, "[data-caps]") {
            holder.set_text_content(None);
            match bound.iter().find(|b| b.0 == id) {
                Some((_, steps)) => {
                    for (i, step) in steps.iter().enumerate() {
                        let then = (i > 0).then(|| make("span", "desk-item__meta", &word(root, "data-then")));
                        let caps = keys::caps(step, mac()).into_iter().map(|cap| make("kbd", "desk-cap", &cap));
                        for element in then.into_iter().chain(caps).flatten() {
                            let _ = holder.append_child(&element);
                        }
                    }
                }
                None => {
                    if let Some(off) = make("span", "desk-item__meta", &word(root, "data-off")) {
                        let _ = holder.append_child(&off);
                    }
                }
            }
        }
        if let Some(reset) = find::<Element>(&row, "[data-reset]") {
            set_attr(&reset, "disabled", (!own.contains_key(&id)).then_some(""));
        }
    }
    if let Some(all_of) = find::<Element>(root, "[data-reset-all]") {
        set_attr(&all_of, "disabled", (mode == "on" && own.is_empty()).then_some(""));
    }
}

/// Kept on this browser at once, then on the account.
fn commit(root: &Element, at: Option<Element>, prefs: Value) {
    storage::write_json(KEY, &prefs);
    draw(root);
    // The keys the page answers to are read again.
    if let Ok(event) = Event::new("rmh:keyboard") {
        let _ = window().dispatch_event(&event);
    }
    let said = at.and_then(|row| find::<Element>(&row, "[data-said]"));
    for line in all::<Element>(root, "[data-said]") {
        line.set_text_content(None);
    }
    let tell = {
        let root = root.clone();
        move |failed: Option<ApiError>| {
            let text = match &failed {
                None => word(&root, "data-saved"),
                Some(error) => {
                    let words = word(&root, "data-failed");
                    let why = error.message.clone().unwrap_or_default();
                    [words, why].join(" ").trim().to_owned()
                }
            };
            if let Some(line) = &said {
                line.set_text_content(Some(&text));
                set_attr(line, "data-failed", failed.is_some().then_some(""));
            }
            if failed.is_some() {
                toast::error(text);
            }
        }
    };
    if !root.has_attribute("data-member") {
        return tell(None);
    }
    spawn_local(async move {
        tell(api::send::<Value>("PUT", "/api/preferences/keyboard", &prefs).await.err());
    });
}

fn close(root: &Element) {
    RECORDED.with_borrow_mut(Vec::clear);
    if let Some(open) = find::<Element>(root, "[data-capture]") {
        open.remove();
    }
    for row in all::<Element>(root, "[data-shortcut][hidden]") {
        let _ = row.remove_attribute("hidden");
    }
}

fn open(root: &Element, row: &Element) {
    close(root);
    let Some(template) = find::<HtmlTemplateElement>(root, "[data-capture-row]") else { return };
    let Some(made) = template.content().first_element_child().and_then(|c| c.clone_node_with_deep(true).ok()) else {
        return;
    };
    let made: Element = made.unchecked_into();
    set_attr(&made, "data-for", row.get_attribute("data-shortcut").as_deref());
    let _ = row.before_with_node_1(&made);
    set_attr(row, "hidden", Some(""));
    if let Some(field) = find::<HtmlElement>(&made, "[data-record]") {
        let name = word(row, "data-name");
        set_attr(&field, "aria-label", Some(&word(&field, "data-label").replace("%{name}", &name)));
        let _ = field.focus();
    }
}

/// What has been recorded, and why it cannot be kept.
fn show(root: &Element, capture: &Element) {
    let steps = RECORDED.with_borrow(Vec::clone);
    let id = word(capture, "data-for");
    let problem = (!steps.is_empty())
        .then(|| keys::check(&id, &steps, &json!(overrides(&read()))).err())
        .flatten()
        .map(|refused| match refused {
            Refused::Reserved(held) => {
                word(root, "data-reserved").replace("%{keys}", &spoken(root, std::slice::from_ref(&held)))
            }
            Refused::Taken(other) => {
                let row = find::<Element>(root, &["[data-shortcut=\"", other, "\"]"].concat());
                let name = row.map(|r| word(&r, "data-name")).unwrap_or_default();
                word(root, "data-conflict").replace("%{name}", &name)
            }
            Refused::Invalid => word(root, "data-invalid"),
        });
    if let Some(field) = find::<web_sys::HtmlInputElement>(capture, "[data-record]") {
        field.set_value(&spoken(root, &steps));
        set_attr(&field, "aria-invalid", problem.is_some().then_some("true"));
    }
    if let Some(keep) = find::<Element>(capture, "[data-keep-keys]") {
        set_attr(&keep, "disabled", (steps.is_empty() || problem.is_some()).then_some(""));
    }
    if let Some(line) = find::<Element>(capture, "[data-record-said]") {
        set_attr(&line, "data-failed", problem.is_some().then_some(""));
        let text = problem.unwrap_or_else(|| {
            if steps.is_empty() {
                word(root, "data-help")
            } else {
                word(root, "data-recorded").replace("%{keys}", &spoken(root, &steps))
            }
        });
        line.set_text_content(Some(&text));
    }
}

fn keep(root: &Element, capture: &Element) {
    let steps = RECORDED.with_borrow(Vec::clone);
    let id = word(capture, "data-for");
    let mut prefs = read();
    if steps.is_empty() || keys::check(&id, &steps, &json!(overrides(&prefs))).is_err() {
        return;
    }
    let mut own = overrides(&prefs);
    own.insert(id.clone(), json!(steps));
    prefs["overrides"] = Value::Object(own);
    close(root);
    let row = find::<Element>(root, &["[data-shortcut=\"", &id, "\"]"].concat());
    if let Some(change) = row.as_ref().and_then(|r| find::<HtmlElement>(r, "[data-change]")) {
        let _ = change.focus();
    }
    commit(root, row, prefs);
}

fn drop_capture(root: &Element, capture: &Element) {
    let id = word(capture, "data-for");
    close(root);
    if let Some(change) = find::<HtmlElement>(root, &["[data-shortcut=\"", &id, "\"] [data-change]"].concat()) {
        let _ = change.focus();
    }
}

fn keyed(root: &Element, event: &KeyboardEvent) {
    let Some(field) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(capture)) = field.closest("[data-capture]") else { return };
    let plain = !event.ctrl_key() && !event.meta_key() && !event.alt_key();
    if event.key() == "Escape" {
        event.prevent_default();
        event.stop_propagation();
        return drop_capture(root, &capture);
    }
    if !field.has_attribute("data-record") || (event.key() == "Tab" && plain) {
        return;
    }
    if event.key() == "Enter" && plain && find::<Element>(&capture, "[data-keep-keys][disabled]").is_none() {
        event.prevent_default();
        return keep(root, &capture);
    }
    let (key, code) = (event.key(), event.code());
    let press = Press {
        key: &key,
        code: &code,
        ctrl_or_meta: event.ctrl_key() || event.meta_key(),
        alt: event.alt_key(),
        shift: event.shift_key(),
    };
    let Some(stroke) = keys::stroke(&press) else { return };
    event.prevent_default();
    event.stop_propagation();
    RECORDED.with_borrow_mut(|steps| {
        if steps.len() != 1 {
            steps.clear();
        }
        steps.push(stroke);
    });
    show(root, &capture);
}

fn pressed(root: &Element, at: Element) {
    if let Ok(Some(button)) = at.closest("[data-change]") {
        if let Ok(Some(row)) = button.closest("[data-shortcut]") {
            open(root, &row);
        }
    } else if let Ok(Some(button)) = at.closest("[data-reset]") {
        let Ok(Some(row)) = button.closest("[data-shortcut]") else { return };
        let mut prefs = read();
        let mut own = overrides(&prefs);
        own.remove(&word(&row, "data-shortcut"));
        prefs["overrides"] = Value::Object(own);
        commit(root, Some(row), prefs);
    } else if at.closest("[data-reset-all]").ok().flatten().is_some() {
        close(root);
        let row = find::<Element>(root, "[data-mode]").and_then(|s| s.closest(".desk-row").ok().flatten());
        commit(root, row, json!({ "singleKeys": "on", "overrides": {} }));
    } else if let Ok(Some(button)) = at.closest("[data-keep-keys]") {
        if let Ok(Some(capture)) = button.closest("[data-capture]") {
            keep(root, &capture);
        }
    } else if let Ok(Some(button)) = at.closest("[data-drop-keys]")
        && let Ok(Some(capture)) = button.closest("[data-capture]")
    {
        drop_capture(root, &capture);
    }
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-keys]") else { return };
    // The account's choice, sent with the page, is newer than this browser's copy.
    if let Some(prefs) = root.get_attribute("data-prefs").and_then(|p| serde_json::from_str::<Value>(&p).ok()) {
        storage::write_json(KEY, &prefs);
    }
    draw(&root);
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        if let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
            pressed(&held, at);
        }
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if !select.has_attribute("data-mode") {
            return;
        }
        let mut prefs = read();
        prefs["singleKeys"] = json!(select.value());
        let row = select.closest(".desk-row").ok().flatten();
        commit(&held, row, prefs);
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| keyed(&held, event.unchecked_ref()));
}
