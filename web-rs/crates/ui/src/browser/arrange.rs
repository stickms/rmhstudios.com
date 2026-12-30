//! /settings/layout: the rows are moved by their grips, by the arrow keys or by dragging, and what they then say is
//! saved (`SidebarEditMode.tsx`). The rules are [`crate::calc::arrange`].

use std::cell::RefCell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlElement, HtmlInputElement, HtmlTemplateElement, KeyboardEvent, PointerEvent};

use super::api;
use super::dom::{all, find, set_attr};
use super::{listen, storage};
use crate::calc::arrange::{self as rules, Row};
use crate::islands::toast;

const KEY: &str = "rmh-layout-sidebar";
/// The place that is in the sidebar only once pinned (`nav::TOOLBOX`, which the browser is not sent).
const PINNABLE: &str = "/tools";
/// Pixels a mouse moves before a press becomes a drag.
const SLOP: i32 = 4;
/// A finger holds this long before its row lifts; moving first scrolls the page.
const HOLD: i32 = 280;

struct Drag {
    key: String,
    pointer: i32,
    x: i32,
    y: i32,
    lifted: bool,
    timer: Option<i32>,
    /// The list as it was, for a drag given up and for a save that fails.
    before: Vec<Row>,
}

thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// What the account or this browser holds.
    static KEPT: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    static ORDER: RefCell<Value> = const { RefCell::new(Value::Null) };
}

fn word(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn list(root: &Element) -> Option<Element> {
    find(root, ".desk-arrange")
}

/// The list nobody has arranged, as the server wrote it.
fn unarranged(root: &Element) -> Vec<Row> {
    word(root, "data-default")
        .split(' ')
        .filter_map(|key| match key.split_once(':') {
            Some(("g", id)) => Some(Row::Group { id: id.to_owned(), name: String::new() }),
            Some((_, id)) => Some(Row::Place(id.to_owned())),
            None => (key == "off").then_some(Row::Off),
        })
        .collect()
}

/// What the page's rows say.
fn read(root: &Element) -> Vec<Row> {
    all::<Element>(root, ".desk-arrange > [data-row]")
        .iter()
        .filter_map(|row| {
            let key = word(row, "data-row");
            if key == "off" {
                return Some(Row::Off);
            }
            let (kind, id) = key.split_once(':')?;
            Some(match kind {
                "g" => Row::Group {
                    id: id.to_owned(),
                    name: find::<HtmlInputElement>(row, "[data-group-name]")
                        .map(|input| input.value().split_whitespace().collect::<Vec<_>>().join(" "))
                        .unwrap_or_default(),
                },
                _ => Row::Place(id.to_owned()),
            })
        })
        .collect()
}

fn row_of(root: &Element, key: &str) -> Option<Element> {
    all::<Element>(root, ".desk-arrange > [data-row]").into_iter().find(|r| word(r, "data-row") == key)
}

fn label_of(root: &Element, rows: &[Row], id: &str) -> String {
    let n = rules::starts(rows)
        .iter()
        .position(|&s| matches!(&rows[s], Row::Group { id: had, .. } if had == id))
        .unwrap_or(0);
    let name = rules::starts(rows).get(n).and_then(|&s| match &rows[s] {
        Row::Group { name, .. } => Some(name.clone()),
        _ => None,
    });
    let untitled = || {
        let words = find::<HtmlTemplateElement>(root, "[data-group-row]")
            .and_then(|t| t.content().query_selector("[data-group-name]").ok().flatten())
            .map(|input| word(&input, "data-placeholder"))
            .unwrap_or_default();
        words.replace("%{n}", &(n + 1).to_string())
    };
    name.filter(|name| !name.is_empty()).unwrap_or_else(untitled)
}

/// Draws `rows`: the elements that are there are put in order, a group there is no row for is made, one too many goes.
fn draw(root: &Element, rows: &[Row]) {
    let Some(list) = list(root) else { return };
    let starts = rules::starts(rows);
    let divider = rows.iter().position(|r| *r == Row::Off).unwrap_or(rows.len());
    let mut drawn = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let element = row_of(root, &row.key()).or_else(|| {
            let template = find::<HtmlTemplateElement>(root, "[data-group-row]")?;
            let made: Element =
                template.content().first_element_child()?.clone_node_with_deep(true).ok()?.unchecked_into();
            set_attr(&made, "data-row", Some(&row.key()));
            Some(made)
        });
        let Some(element) = element else { continue };
        let _ = list.append_child(&element);
        match row {
            Row::Group { id, name } => {
                let n = starts.iter().position(|&s| s == i).unwrap_or(0) + 1;
                let label = label_of(root, rows, id);
                for control in all::<Element>(&element, "[data-label]") {
                    let text = word(&control, "data-label").replace("%{group}", &label).replace("%{name}", &label);
                    set_attr(&control, "aria-label", Some(&text));
                }
                if let Some(input) = find::<HtmlInputElement>(&element, "[data-group-name]") {
                    input.set_placeholder(&word(&input, "data-placeholder").replace("%{n}", &n.to_string()));
                    if input.value() != *name && document().active_element().as_ref() != Some(&input) {
                        input.set_value(name);
                    }
                }
                if let Some(remove) = find::<Element>(&element, "[data-ungroup]") {
                    set_attr(&remove, "disabled", (starts.len() <= 1).then_some(""));
                }
                let empty = !matches!(rows.get(i + 1), Some(Row::Place(_)));
                set_attr(&element, "data-empty", empty.then_some(""));
            }
            Row::Off => set_attr(&element, "data-empty", (i + 1 == rows.len()).then_some("")),
            Row::Place(_) => set_attr(&element, "data-out", (i > divider).then_some("")),
        }
        drawn.push(element);
    }
    for row in all::<Element>(root, ".desk-arrange > [data-row]") {
        if !drawn.contains(&row) {
            row.remove();
        }
    }
    if let Some(add) = find::<Element>(root, "[data-group-add]") {
        set_attr(&add, "hidden", (starts.len() >= rules::MAX_GROUPS).then_some(""));
    }
}

/// Where a row now is, in words.
fn told(root: &Element, rows: &[Row], key: &str) -> Option<String> {
    let at = rows.iter().position(|r| r.key() == key)?;
    let starts = rules::starts(rows);
    match &rows[at] {
        Row::Group { id, .. } => {
            let n = starts.iter().position(|&s| s == at)? + 1;
            Some(
                word(root, "data-said-group")
                    .replace("%{group}", &label_of(root, rows, id))
                    .replace("%{n}", &n.to_string()),
            )
        }
        Row::Place(_) => {
            let name = word(&row_of(root, key)?, "data-name");
            if at > rows.iter().position(|r| *r == Row::Off)? {
                return Some(word(root, "data-said-out").replace("%{name}", &name));
            }
            let group = *starts.iter().rfind(|&&s| s < at)?;
            let Row::Group { id, .. } = &rows[group] else { return None };
            Some(
                word(root, "data-said-place")
                    .replace("%{name}", &name)
                    .replace("%{group}", &label_of(root, rows, id))
                    .replace("%{n}", &(at - group).to_string()),
            )
        }
        Row::Off => None,
    }
}

fn say(root: &Element, text: &str, failed: bool) {
    if let Some(line) = find::<Element>(root, "[data-said]") {
        line.set_text_content(Some(text));
        set_attr(&line, "data-failed", failed.then_some(""));
    }
}

fn pref(rows: &[Row]) -> Value {
    ORDER.with_borrow(|order| rules::pref(rows, order, PINNABLE))
}

/// Saves `value`; a refusal puts the list back as it was last saved.
fn save(root: &Element, rows: Vec<Row>, value: Value, moved: Option<String>) {
    let member = root.has_attribute("data-member");
    let spoken = moved.as_deref().and_then(|key| told(root, &rows, key));
    let done = word(root, if member { "data-saved" } else { "data-kept" });
    let text = match spoken {
        Some(moved) => [moved, done].join(" "),
        None => done,
    };
    let before = KEPT.replace(rows.clone());
    storage::write_json(KEY, &value);
    if !member {
        return say(root, &text, false);
    }
    let root = root.clone();
    spawn_local(async move {
        match api::send::<Value>("PUT", "/api/preferences/layout", &json!({ "sidebar": value })).await {
            Ok(_) => say(&root, &text, false),
            Err(error) => {
                // A newer change stands.
                if KEPT.with_borrow(|kept| *kept == rows) {
                    KEPT.replace(before.clone());
                    draw(&root, &before);
                    storage::write_json(KEY, &pref(&before));
                }
                let text = [word(&root, "data-failed"), error.message.unwrap_or_default()].join(" ");
                say(&root, text.trim(), true);
                toast::error(text.trim().to_owned());
            }
        }
    });
}

/// Draws `rows` and saves them, if they differ from what is saved.
fn commit(root: &Element, rows: Vec<Row>, moved: Option<String>) {
    draw(root, &rows);
    if KEPT.with_borrow(|kept| *kept != rows) {
        let value = pref(&rows);
        save(root, rows, value, moved);
    }
}

fn focus(root: &Element, key: &str, selector: &str) {
    if let Some(control) = row_of(root, key).and_then(|row| find::<HtmlElement>(&row, selector)) {
        let _ = control.focus();
    }
}

fn pressed(root: &Element, at: Element) {
    let row = at.closest("[data-row]").ok().flatten().map(|r| word(&r, "data-row"));
    let rows = read(root);
    if at.closest("[data-group-add]").ok().flatten().is_some() {
        let next = rules::add_group(&rows);
        let added = next.iter().find(|r| !rows.contains(r)).map(Row::key);
        commit(root, next, added.clone());
        if let Some(key) = added {
            focus(root, &key, "[data-group-name]");
        }
    } else if at.closest("[data-arrange-reset]").ok().flatten().is_some() {
        let next = unarranged(root);
        ORDER.replace(json!([]));
        draw(root, &next);
        save(root, next, json!({ "pinned": [], "hidden": [], "order": [] }), None);
    } else if let (Some(key), Ok(Some(_))) = (&row, at.closest("[data-ungroup]")) {
        let at = rules::starts(&rows).iter().position(|&s| rows[s].key() == *key);
        if let Some(at) = at {
            commit(root, rules::remove_group(&rows, at), None);
            if let Some(add) = find::<HtmlElement>(root, "[data-group-add]") {
                let _ = add.focus();
            }
        }
    } else if let Some(key) = &row
        && let Some(id) = key.strip_prefix("p:")
    {
        let pin = at.closest("[data-pin]").ok().flatten().is_some();
        if pin || at.closest("[data-unpin]").ok().flatten().is_some() {
            commit(root, rules::set_pinned(&rows, id, pin), Some(key.clone()));
            focus(root, key, if pin { "[data-unpin]" } else { "[data-pin]" });
        }
    }
}

/// An arrow key on a grip moves its row a step.
fn keyed(root: &Element, event: &KeyboardEvent) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
    if target.has_attribute("data-group-name") && event.key() == "Enter" {
        event.prevent_default();
        let _ = target.blur();
        return;
    }
    let down = match event.key().as_str() {
        "ArrowUp" => false,
        "ArrowDown" => true,
        _ => return,
    };
    if !target.has_attribute("data-grip") {
        return;
    }
    event.prevent_default();
    let Some(key) = target.closest("[data-row]").ok().flatten().map(|r| word(&r, "data-row")) else { return };
    let rows = read(root);
    let Some(index) = rows.iter().position(|r| r.key() == key) else { return };
    let next = if key.starts_with("g:") {
        let at = rules::starts(&rows).iter().position(|&s| s == index).unwrap_or(0);
        rules::move_group(&rows, at, if down { at + 1 } else { at.saturating_sub(1) })
    } else {
        let hidden = |row: &Row| row_of(root, &row.key()).is_some_and(|r| r.has_attribute("hidden"));
        let mut next = rules::step_place(&rows, index, down);
        // A row this reader is not shown is stepped over.
        while next != rows {
            let Some(j) = next.iter().position(|r| r.key() == key) else { break };
            let passed = if down { j.checked_sub(1) } else { Some(j + 1) };
            if !passed.and_then(|p| next.get(p)).is_some_and(hidden) {
                break;
            }
            let further = rules::step_place(&next, j, down);
            if further == next {
                break;
            }
            next = further;
        }
        next
    };
    if next != rows {
        commit(root, next, Some(key.clone()));
        focus(root, &key, "[data-grip]");
    }
}

/* ── Dragging ────────────────────────────────────────────────────────────── */

fn middle(element: &Element) -> f64 {
    let rect = element.get_bounding_client_rect();
    rect.top() + rect.height() / 2.0
}

/// The list with the dragged row where the pointer is.
fn dragged(root: &Element, rows: &[Row], key: &str, y: f64) -> Vec<Row> {
    let Some(from) = rows.iter().position(|r| r.key() == key) else { return rows.to_vec() };
    if let Row::Group { .. } = rows[from] {
        // Past the middle of another group's block, the dragged group takes its spot.
        let starts = rules::starts(rows);
        let to = starts
            .iter()
            .filter(|&&s| s != from)
            .filter(|&&s| {
                let mut end = s + 1;
                while matches!(rows.get(end), Some(Row::Place(_))) {
                    end += 1;
                }
                let top = row_of(root, &rows[s].key()).map(|r| r.get_bounding_client_rect().top());
                let bottom = row_of(root, &rows[end - 1].key()).map(|r| r.get_bounding_client_rect().bottom());
                top.zip(bottom).is_some_and(|(top, bottom)| (top + bottom) / 2.0 < y)
            })
            .count();
        let at = starts.iter().position(|&s| s == from).unwrap_or(0);
        return rules::move_group(rows, at, to);
    }
    // A place goes before the first row whose middle is below the pointer.
    let target = rows
        .iter()
        .enumerate()
        .find(|(i, r)| {
            *i != from && row_of(root, &r.key()).is_some_and(|e| !e.has_attribute("hidden") && y < middle(&e))
        })
        .map_or(rows.len(), |(i, _)| i);
    rules::move_place(rows, from, if target > from { target - 1 } else { target })
}

fn lift(root: &Element) {
    let key = DRAG.with_borrow_mut(|drag| {
        drag.as_mut().map(|drag| {
            drag.lifted = true;
            drag.key.clone()
        })
    });
    if let Some(row) = key.and_then(|key| row_of(root, &key)) {
        set_attr(&row, "data-lifted", Some(""));
    }
}

fn end(root: &Element, keep: bool) {
    let Some(drag) = DRAG.take() else { return };
    if let Some(timer) = drag.timer {
        window().clear_timeout_with_handle(timer);
    }
    if !drag.lifted {
        return;
    }
    if let Some(row) = row_of(root, &drag.key) {
        set_attr(&row, "data-lifted", None);
    }
    if keep {
        let rows = read(root);
        commit(root, rows, Some(drag.key));
    } else {
        draw(root, &drag.before);
    }
}

fn down(root: &Element, event: &PointerEvent) {
    if event.button() != 0 {
        return;
    }
    // A release the page never heard of.
    end(root, true);
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let grip = target.closest("[data-grip]").ok().flatten().is_some();
    if !grip && target.closest("button, input, select, textarea, a").ok().flatten().is_some() {
        return;
    }
    let Ok(Some(row)) = target.closest("[data-row]") else { return };
    let key = word(&row, "data-row");
    if key == "off" {
        return;
    }
    let touch = event.pointer_type() == "touch";
    let timer = touch.then(|| {
        let held = root.clone();
        let later = Closure::once_into_js(move || lift(&held));
        window().set_timeout_with_callback_and_timeout_and_arguments_0(later.unchecked_ref(), HOLD).ok()
    });
    if !touch {
        // A mouse press on the row would start a text selection the drag then sweeps.
        event.prevent_default();
    }
    DRAG.replace(Some(Drag {
        key,
        pointer: event.pointer_id(),
        x: event.client_x(),
        y: event.client_y(),
        lifted: false,
        timer: timer.flatten(),
        before: read(root),
    }));
}

fn moved(root: &Element, event: &PointerEvent) {
    let state = DRAG.with_borrow(|drag| {
        drag.as_ref()
            .filter(|d| d.pointer == event.pointer_id())
            .map(|d| (d.key.clone(), d.lifted, (event.client_x() - d.x).abs().max((event.client_y() - d.y).abs())))
    });
    let Some((key, lifted, far)) = state else { return };
    // Let go outside the window, where no release reaches the page.
    if event.pointer_type() == "mouse" && event.buttons() == 0 {
        return end(root, true);
    }
    if !lifted {
        if event.pointer_type() == "touch" {
            // Moving before the hold ends is a scroll.
            if far > SLOP * 2 {
                end(root, false);
            }
            return;
        }
        if far < SLOP {
            return;
        }
        lift(root);
    }
    let rows = read(root);
    let next = dragged(root, &rows, &key, f64::from(event.client_y()));
    if next != rows {
        draw(root, &next);
    }
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-arrange]") else { return };
    ORDER.replace(serde_json::from_str(&word(&root, "data-order")).unwrap_or_default());
    // A visitor's arrangement is only in this browser.
    let kept = (!root.has_attribute("data-member")).then(|| storage::read_json::<Value>(KEY)).flatten();
    if let Some(kept) = kept {
        ORDER.replace(kept["order"].clone());
        draw(&root, &rules::from_pref(&kept, &unarranged(&root), PINNABLE));
    }
    let rows = read(&root);
    draw(&root, &rows);
    KEPT.replace(rows);

    let held = root.clone();
    listen(&root, "click", false, move |event| {
        if let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
            pressed(&held, at);
        }
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| keyed(&held, event.unchecked_ref()));
    // A group's name is saved when the field is left, not at each key.
    let held = root.clone();
    listen(&root, "change", false, move |_| {
        let rows = read(&held);
        commit(&held, rows, None);
    });
    let held = root.clone();
    listen(&root, "pointerdown", false, move |event| down(&held, event.unchecked_ref()));
    let held = root.clone();
    listen(&window(), "pointermove", false, move |event| moved(&held, event.unchecked_ref()));
    let held = root.clone();
    listen(&window(), "pointerup", false, move |_| end(&held, true));
    let held = root.clone();
    listen(&window(), "pointercancel", false, move |_| end(&held, false));
    let held = root.clone();
    listen(&window(), "keydown", false, move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            end(&held, false);
        }
    });
    // While a row is lifted, the finger moves the row, not the page.
    let stop = Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| {
        if DRAG.with_borrow(|drag| drag.as_ref().is_some_and(|d| d.lifted)) {
            event.prevent_default();
        }
    })
    .into_js_value();
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false);
    let _ = window().add_event_listener_with_callback_and_add_event_listener_options(
        "touchmove",
        stop.unchecked_ref(),
        &options,
    );
}
