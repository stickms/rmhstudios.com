//! The two lists a moderator writes: the rules (`ModRules.tsx`) and the questions for new members
//! (`ModOnboarding.tsx`). The rows are the server's, and new ones copies of its templates.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlTemplateElement, PointerEvent};

use super::{Tool, attr, checked, closest, disable, redraw, request, set_value, value, value_of};
use crate::browser::dom::{all, find, focus, set_attr};
use crate::islands::toast;

fn copy(holder: &Element, template: &str) -> Option<Element> {
    let template = find::<HtmlTemplateElement>(holder, template)?;
    template.content().first_element_child()?.clone_node_with_deep(true).ok().map(JsCast::unchecked_into)
}

fn rows(holder: &Element) -> Vec<Element> {
    all(holder, "[data-list] > li")
}

/// The rows' numbers, their names and which can still move.
fn number(holder: &Element) {
    let rows = rows(holder);
    let count = rows.len();
    for (at, row) in rows.iter().enumerate() {
        let n = (at + 1).to_string();
        let name = |from: &str| attr(holder, from).replace("{{n}}", &n);
        if let Some(label) = find::<Element>(row, "[data-n]") {
            label.set_text_content(Some(&n));
        }
        for (selector, words) in [("[data-title]", "data-title-label"), ("[data-about]", "data-about-label")] {
            if let Some(field) = find::<Element>(row, selector) {
                set_attr(&field, "aria-label", Some(&name(words)));
            }
        }
        if let Some(delete) = find::<Element>(row, "[data-act=rule-remove]") {
            set_attr(&delete, "aria-label", Some(&name("data-delete-label")));
            set_attr(&delete, "title", Some(&name("data-delete-label")));
        }
        for (act, off) in [("[data-act=up]", at == 0), ("[data-act=down]", at + 1 == count)] {
            if let Some(button) = find::<Element>(row, act) {
                disable(&button, off);
            }
        }
    }
    let max = attr(holder, "data-max").parse::<usize>().unwrap_or(15);
    if let Some(said) = find::<Element>(holder, "[data-rule-count]") {
        let words = attr(holder, "data-counted").replace("{{count}}", &count.to_string());
        said.set_text_content(Some(&words.replace("{{max}}", &max.to_string())));
    }
    if let Some(add) = find::<Element>(holder, "[data-act=rule-add]") {
        disable(&add, count >= max);
    }
    if let Some(empty) = find::<Element>(holder, "[data-empty]") {
        set_attr(&empty, "hidden", (count > 0).then_some(""));
    }
}

/// Something was written or moved: the rules can be saved when every one has a title.
pub(super) fn changed(tool: &Tool) {
    let Some(holder) = find::<Element>(&tool.root, "[data-rules]") else { return };
    let whole = rows(&holder).iter().all(|row| !value_of(row, "[data-title]").trim().is_empty());
    if let Some(save) = find::<Element>(&holder, "[data-act=rules-save]") {
        disable(&save, !whole);
    }
}

pub(super) fn rules(tool: &Tool, button: &Element, act: &str) {
    let Some(holder) = find::<Element>(&tool.root, "[data-rules]") else { return };
    let Some(list) = find::<Element>(&holder, "[data-list]") else { return };
    let row = closest(button, "li");
    match (act, row) {
        ("up", Some(row)) => {
            if let Some(before) = row.previous_element_sibling() {
                let _ = list.insert_before(&row, Some(&before));
                focus(button);
            }
        }
        ("down", Some(row)) => {
            if let Some(after) = row.next_element_sibling() {
                let _ = list.insert_before(&after, Some(&row));
                focus(button);
            }
        }
        ("rule-remove", Some(row)) => row.remove(),
        ("rule-add", _) => {
            let Some(row) = copy(&holder, "template[data-new]") else { return };
            let _ = list.append_child(&row);
            if let Some(title) = find::<Element>(&row, "[data-title]") {
                focus(&title);
            }
        }
        ("rules-save", _) => return save_rules(tool.clone(), holder, button.clone()),
        _ => return,
    }
    number(&holder);
    changed(tool);
}

/// A rule dragged by its grip (`SortableList`). The others move around it: it stays where the pointer holds it.
pub(super) fn drag(tool: &Tool, event: &Event) {
    let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(grip) = closest(&target, "[data-grip]") else { return };
    let Some(row) = closest(&grip, "li") else { return };
    let Some(list) = row.parent_element() else { return };
    match event.type_().as_str() {
        "pointerdown" => {
            event.prevent_default();
            let _ = grip.set_pointer_capture(pointer.pointer_id());
            set_attr(&row, "data-dragged", Some(""));
        }
        "pointermove" if row.has_attribute("data-dragged") => {
            let y = f64::from(pointer.client_y());
            let middle = |other: &Element| {
                let at = other.get_bounding_client_rect();
                at.top() + at.height() / 2.0
            };
            if let Some(before) = row.previous_element_sibling().filter(|other| y < middle(other)) {
                let _ = list.insert_before(&before, row.next_sibling().as_ref());
            } else if let Some(after) = row.next_element_sibling().filter(|other| y > middle(other)) {
                let _ = list.insert_before(&after, Some(&row));
            } else {
                return;
            }
            if let Some(holder) = find::<Element>(&tool.root, "[data-rules]") {
                number(&holder);
                changed(tool);
            }
        }
        "pointerup" | "pointercancel" => set_attr(&row, "data-dragged", None),
        _ => {}
    }
}

fn save_rules(tool: Tool, holder: Element, button: Element) {
    let rules: Vec<Value> = rows(&holder)
        .iter()
        .map(|row| {
            let about = value_of(row, "[data-about]").trim().to_owned();
            let mut rule = json!({
                "title": value_of(row, "[data-title]").trim(),
                "description": (!about.is_empty()).then_some(about),
            });
            let id = attr(row, "data-rule");
            if !id.is_empty() {
                rule["id"] = id.into();
            }
            rule
        })
        .collect();
    let agree = find::<Element>(&holder, "[data-switch=agreement]").is_some_and(|s| checked(&s));
    disable(&button, true);
    spawn_local(async move {
        let body = json!({ "requireAgreement": agree, "rules": rules });
        match request("PUT", &tool.api("/rules"), Some(body)).await {
            Ok(saved) => {
                // A new rule has its id now: saving again keeps it.
                for (row, rule) in rows(&holder).iter().zip(saved["rules"].as_array().into_iter().flatten()) {
                    set_attr(row, "data-rule", rule["id"].as_str());
                }
                toast::success(attr(&holder, "data-saved"));
            }
            Err(refused) => {
                disable(&button, false);
                let words = attr(&holder, "data-fail");
                toast::error(refused.coded().map_or(words, str::to_owned));
            }
        }
    });
}

/* ── Onboarding ──────────────────────────────────────────────────────────── */

fn questions(holder: &Element) -> Vec<Element> {
    all(holder, "[data-list] > [data-question]")
}

fn options(question: &Element) -> Vec<Element> {
    all(question, "[data-options] > [data-option]")
}

/// Whether every question and option says something.
pub(super) fn onboarding_ready(tool: &Tool) {
    let Some(holder) = find::<Element>(&tool.root, "[data-onboarding]") else { return };
    let whole = questions(&holder).iter().all(|q| {
        !value_of(q, "[data-prompt]").trim().is_empty()
            && options(q).iter().all(|o| !value_of(o, "[data-label]").trim().is_empty())
    });
    if let Some(save) = find::<Element>(&holder, "[data-act=onboarding-save]") {
        disable(&save, !whole);
    }
}

fn renumber(holder: &Element) {
    let max_options = attr(holder, "data-max-options").parse::<usize>().unwrap_or(6);
    for (at, question) in questions(holder).iter().enumerate() {
        if let Some(prompt) = find::<Element>(question, "[data-prompt]") {
            let name = attr(holder, "data-question-label").replace("{{n}}", &(at + 1).to_string());
            set_attr(&prompt, "aria-label", Some(&name));
        }
        let options = options(question);
        for (k, option) in options.iter().enumerate() {
            if let Some(label) = find::<Element>(option, "[data-label]") {
                let name = attr(holder, "data-option-label").replace("{{n}}", &(k + 1).to_string());
                set_attr(&label, "aria-label", Some(&name));
            }
            if let Some(removable) = find::<Element>(option, "[data-removable]") {
                set_attr(&removable, "hidden", (options.len() <= 2).then_some(""));
            }
        }
        if let Some(add) = find::<Element>(question, "[data-act=option-add]") {
            disable(&add, options.len() >= max_options);
        }
    }
    if let Some(add) = find::<Element>(holder, "[data-act=question-add]") {
        let max = attr(holder, "data-max").parse::<usize>().unwrap_or(5);
        disable(&add, questions(holder).len() >= max);
    }
}

pub(super) fn onboarding(tool: &Tool, button: &Element, act: &str) {
    let Some(holder) = find::<Element>(&tool.root, "[data-onboarding]") else { return };
    let question = closest(button, "[data-question]");
    match (act, question) {
        ("question-add", _) => {
            let (Some(row), Some(list)) =
                (copy(&holder, "template[data-new]"), find::<Element>(&holder, "[data-list]"))
            else {
                return;
            };
            // What the template's fields hold is nothing.
            for field in all::<Element>(&row, "input") {
                set_value(&field, "");
            }
            let _ = list.append_child(&row);
            if let Some(prompt) = find::<Element>(&row, "[data-prompt]") {
                focus(&prompt);
            }
        }
        ("question-remove", Some(question)) => question.remove(),
        ("option-add", Some(question)) => {
            let (Some(option), Some(list)) =
                (copy(&holder, "template[data-new-option]"), find::<Element>(&question, "[data-options]"))
            else {
                return;
            };
            let _ = list.append_child(&option);
            if let Some(label) = find::<Element>(&option, "[data-label]") {
                focus(&label);
            }
        }
        ("option-remove", Some(_)) => {
            if let Some(option) = closest(button, "[data-option]") {
                option.remove();
            }
        }
        // Up to five flairs an answer follows.
        ("follow", Some(_)) => {
            let Some(option) = closest(button, "[data-option]") else { return };
            let on = attr(button, "aria-pressed") != "true";
            let followed = all::<Element>(&option, "[data-flair][aria-pressed=true]").len();
            if !on || followed < 5 {
                set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
            }
            return;
        }
        ("onboarding-save", _) => return save_questions(tool.clone(), holder, button.clone()),
        _ => return,
    }
    renumber(&holder);
    onboarding_ready(tool);
}

fn save_questions(tool: Tool, holder: Element, button: Element) {
    let questions: Vec<Value> = questions(&holder)
        .iter()
        .map(|question| {
            let options: Vec<Value> = options(question)
                .iter()
                .map(|option| {
                    let flairs: Vec<String> = all::<Element>(option, "[data-flair][aria-pressed=true]")
                        .iter()
                        .map(|chip| attr(chip, "data-flair"))
                        .collect();
                    let mut choice = json!({ "label": value_of(option, "[data-label]"), "flairIds": flairs });
                    let role = find::<Element>(option, "[data-role]").map(|r| value(&r)).unwrap_or_default();
                    if !role.trim().is_empty() {
                        choice["roleTag"] = role.trim().into();
                    }
                    choice
                })
                .collect();
            json!({ "prompt": value_of(question, "[data-prompt]"), "options": options })
        })
        .collect();
    disable(&button, true);
    spawn_local(async move {
        match request("PUT", &tool.api("/onboarding"), Some(json!({ "questions": questions }))).await {
            Ok(_) => {
                toast::success(attr(&holder, "data-saved"));
                redraw(&tool).await;
            }
            Err(refused) => {
                toast::error(refused.or(attr(&holder, "data-fail")));
            }
        }
        disable(&button, false);
    });
}
