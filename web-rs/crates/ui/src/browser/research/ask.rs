//! The search field (`paper/AskField.tsx`): suggestions under the line, "/" to reach it, and on a phone the head's
//! word puts the field across the head.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::super::dom::{all, find, focus, set_attr};
use super::super::{api, go, listen};
use crate::address::href;
use crate::calc::research::{author_href, paper_href};

#[derive(Deserialize, Default)]
struct Suggestion {
    kind: String,
    id: String,
    label: String,
    hint: Option<String>,
}

#[derive(Deserialize, Default)]
struct Suggestions {
    suggestions: Vec<Suggestion>,
}

#[derive(Default)]
struct State {
    turn: u32,
    active: Option<usize>,
    hrefs: Vec<String>,
}

fn narrow() -> bool {
    window().match_media("(max-width: 640px)").ok().flatten().is_some_and(|q| q.matches())
}

pub fn attach(root: &Element) {
    for wrap in all::<Element>(root, "[data-rr-ask]") {
        one(wrap);
    }
    slash(root.clone());
}

/// "/" puts the caret in the first field, from anywhere that is not a text field.
fn slash(root: Element) {
    listen(&window(), "keydown", false, move |event: Event| {
        let Ok(key) = event.dyn_into::<KeyboardEvent>() else { return };
        if key.key() != "/" || key.meta_key() || key.ctrl_key() || key.alt_key() || key.default_prevented() {
            return;
        }
        let typing = key.target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|el| {
            el.matches("input, textarea, select, [contenteditable]:not([contenteditable=\"false\"])").unwrap_or(false)
        });
        let Some(input) = find::<HtmlElement>(&root, "[data-ask-input]") else { return };
        if typing {
            return;
        }
        key.prevent_default();
        if narrow()
            && let Some(head) = input.closest(".pp-head").ok().flatten()
        {
            set_attr(&head, "data-asking", Some(""));
        }
        focus(&input);
    });
}

fn one(wrap: Element) {
    let (Some(input), Some(list)) =
        (find::<HtmlInputElement>(&wrap, "[data-ask-input]"), find::<Element>(&wrap, "[role=listbox]"))
    else {
        return;
    };
    let head = wrap.closest(".pp-head").ok().flatten();
    let state = Rc::new(RefCell::new(State::default()));
    let close = {
        let (input, list, state) = (input.clone(), list.clone(), state.clone());
        move || {
            let mut state = state.borrow_mut();
            state.turn += 1;
            state.active = None;
            state.hrefs.clear();
            list.set_inner_html("");
            set_attr(&list, "hidden", Some(""));
            set_attr(&input, "aria-expanded", Some("false"));
            set_attr(&input, "aria-activedescendant", None);
        }
    };
    let close = Rc::new(close);
    let open_word = find::<Element>(&wrap, ".pp-ask-open");
    if let (Some(word), Some(head), field) = (open_word, head.clone(), input.clone()) {
        listen(&word, "click", false, move |event| {
            if narrow() {
                event.prevent_default();
                set_attr(&head, "data-asking", Some(""));
                focus(&field);
            }
        });
    }
    {
        let (field, list, state, close) = (input.clone(), list.clone(), state.clone(), close.clone());
        listen(&input, "input", false, move |_| {
            let text = field.value().trim().to_owned();
            if text.chars().count() < 2 {
                return close();
            }
            let turn = {
                let mut state = state.borrow_mut();
                state.turn += 1;
                state.turn
            };
            let (field, list, state) = (field.clone(), list.clone(), state.clone());
            spawn_local(async move {
                super::wait(180).await;
                if state.borrow().turn != turn {
                    return;
                }
                let path = href("/api/research/suggest", &[("q", Some(&text))]);
                let Ok(found) = api::get::<Suggestions>(&path).await else { return };
                if state.borrow().turn != turn {
                    return;
                }
                draw(&field, &list, &mut state.borrow_mut(), found.suggestions);
            });
        });
    }
    {
        let (field, close, head) = (input.clone(), close.clone(), head.clone());
        listen(&input, "blur", false, move |_| {
            let (field, close, head) = (field.clone(), close.clone(), head.clone());
            spawn_local(async move {
                super::wait(120).await;
                close();
                if field.value().trim().is_empty()
                    && let Some(head) = head
                {
                    set_attr(&head, "data-asking", None);
                }
            });
        });
    }
    {
        let (field, list, state, close) = (input.clone(), list.clone(), state.clone(), close.clone());
        listen(&input, "keydown", false, move |event: Event| {
            let Ok(key) = event.dyn_into::<KeyboardEvent>() else { return };
            let many = state.borrow().hrefs.len();
            match key.key().as_str() {
                "ArrowDown" | "ArrowUp" if many > 0 => {
                    key.prevent_default();
                    let down = key.key() == "ArrowDown";
                    let next = match state.borrow().active {
                        Some(at) if down => (at + 1) % many,
                        Some(at) if at > 0 => at - 1,
                        _ if down => 0,
                        _ => many - 1,
                    };
                    active(&field, &list, &mut state.borrow_mut(), next);
                }
                "Enter" => {
                    let to = {
                        let state = state.borrow();
                        state.active.and_then(|at| state.hrefs.get(at).cloned())
                    };
                    // Else the form is sent as it is, to the search.
                    if let Some(to) = to {
                        key.prevent_default();
                        close();
                        go(&to);
                    }
                }
                "Escape" => {
                    if many > 0 {
                        key.stop_propagation();
                        close();
                    } else if !field.value().is_empty() {
                        key.stop_propagation();
                        field.set_value("");
                    } else if let Some(head) = &head {
                        set_attr(head, "data-asking", None);
                    }
                }
                _ => {}
            }
        });
    }
    let held = list.clone();
    listen(&list, "mousedown", false, move |event: Event| {
        event.prevent_default();
        let option = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let to = option.and_then(|o| o.closest("[data-to]").ok().flatten()).and_then(|o| o.get_attribute("data-to"));
        if let Some(to) = to {
            close();
            let _ = &held;
            go(&to);
        }
    });
}

fn active(input: &HtmlInputElement, list: &Element, state: &mut State, at: usize) {
    state.active = Some(at);
    for (i, option) in all::<Element>(list, "[role=option]").iter().enumerate() {
        set_attr(option, "aria-selected", Some(if i == at { "true" } else { "false" }));
        if i == at {
            set_attr(input, "aria-activedescendant", Some(&option.id()));
        }
    }
}

fn draw(input: &HtmlInputElement, list: &Element, state: &mut State, found: Vec<Suggestion>) {
    let person = list.get_attribute("data-person").unwrap_or_default();
    let paper = list.get_attribute("data-paper").unwrap_or_default();
    let mut html = String::new();
    state.hrefs.clear();
    state.active = None;
    for s in found {
        let author = s.kind == "author";
        let to = if author { Some(author_href(&s.id)) } else { paper_href(&s.id, None) };
        let Some(mut to) = to else { continue };
        // Where a picked researcher opens to, when the field's place says (`data-rr-ask-hash`).
        if author
            && let Some(hash) = input.closest("[data-rr-ask-hash]").ok().flatten()
        {
            to.push('#');
            to.push_str(&hash.get_attribute("data-rr-ask-hash").unwrap_or_default());
        }
        let id = [&list.id(), "-", &state.hrefs.len().to_string()].concat();
        let hint = s.hint.filter(|h| !h.is_empty());
        let hint = hint.map(|h| ["<bdi dir=\"auto\" class=\"pp-ask-hint\">", &super::esc(&h), "</bdi>"].concat());
        html.push_str(
            &[
                "<li role=\"option\" aria-selected=\"false\" id=\"",
                &id,
                "\" data-to=\"",
                &super::esc(&to),
                "\"><span class=\"pp-ask-kind\">",
                &super::esc(if author { &person } else { &paper }),
                "</span><span><bdi dir=\"auto\">",
                &super::esc(&s.label),
                "</bdi>",
                &hint.unwrap_or_default(),
                "</span></li>",
            ]
            .concat(),
        );
        state.hrefs.push(to);
    }
    list.set_inner_html(&html);
    let empty = state.hrefs.is_empty();
    set_attr(list, "hidden", empty.then_some(""));
    set_attr(input, "aria-expanded", Some(if empty { "false" } else { "true" }));
}
