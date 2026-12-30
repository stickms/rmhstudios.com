//! The place field with its suggestions (`LocationSearch.tsx`), over `/api/homes/geocode`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::browser::{api, dom, listen};
use site_ui::icons::{Icon, markup};
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, Node};

use super::{after, attr, encoded, on, pressed, set_hidden, set_value, value};

#[derive(Deserialize, Clone)]
pub struct Place {
    pub label: String,
    pub lat: f64,
    pub lng: f64,
}

#[derive(Deserialize)]
struct Answer {
    results: Vec<Place>,
}

pub struct Calls {
    /// The text was changed by hand, or cleared.
    pub typed: Box<dyn Fn()>,
    pub chosen: Box<dyn Fn(&Place)>,
    /// Enter, with free text.
    pub submit: Box<dyn Fn()>,
}

#[derive(Default)]
struct State {
    results: Vec<Place>,
    list: Option<Element>,
}

fn close(state: &RefCell<State>) {
    if let Some(list) = state.borrow_mut().list.take() {
        list.remove();
    }
}

fn open(host: &Element, state: &RefCell<State>) {
    close(state);
    let results = state.borrow().results.clone();
    if results.is_empty() {
        return;
    }
    let pin = markup(Icon::MapPin, "mt-0.5 h-4 w-4 shrink-0 text-site-text-muted");
    let rows: String = results
        .iter()
        .enumerate()
        .map(|(i, place)| {
            [
                r#"<button type="button" role="option" aria-selected="false" class="flex w-full min-h-11 items-start gap-2.5 px-3 py-2 text-start text-sm text-site-text hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle" data-at=""#,
                &i.to_string(),
                "\">",
                &pin,
                r#"<span class="line-clamp-2">"#,
                &dom::esc(&place.label),
                "</span></button>",
            ]
            .concat()
        })
        .collect();
    let rect = host.get_bounding_client_rect();
    let style = format!(
        "position:fixed;left:{};top:{};width:{};z-index:90;overflow-y:auto",
        dom::px(rect.left()),
        dom::px(rect.bottom() + 6.0),
        dom::px(rect.width()),
    );
    let html = format!(
        r#"<div role="listbox" class="anchored-menu surface-overlay py-1.5 max-h-72" style="{style}">{rows}</div>"#
    );
    state.borrow_mut().list = dom::append(&html);
}

pub fn wire(host: Element, calls: Calls) {
    let (Some(input), clear) =
        (dom::find::<Element>(&host, "input"), dom::find::<Element>(&host, "[data-location-clear]"))
    else {
        return;
    };
    let calls = Rc::new(calls);
    let state = Rc::new(RefCell::new(State::default()));
    let timer: Rc<Cell<Option<TimeoutHandle>>> = Rc::default();
    let asked = Rc::new(Cell::new(0u32));

    let choose: Rc<dyn Fn(usize)> = {
        let (state, input, clear, calls) = (state.clone(), input.clone(), clear.clone(), calls.clone());
        Rc::new(move |at| {
            let Some(place) = state.borrow().results.get(at).cloned() else { return };
            set_value(&input, &place.label);
            if let Some(clear) = &clear {
                set_hidden(clear, false);
            }
            close(&state);
            (calls.chosen)(&place);
        })
    };
    {
        let (state, field, clear, calls, host, timer, asked) =
            (state.clone(), input.clone(), clear.clone(), calls.clone(), host.clone(), timer.clone(), asked.clone());
        on(&input, "input", move |_| {
            let q = value(&field).trim().to_owned();
            if let Some(clear) = &clear {
                set_hidden(clear, value(&field).is_empty());
            }
            (calls.typed)();
            if let Some(timer) = timer.take() {
                timer.clear();
            }
            asked.set(asked.get() + 1);
            if q.chars().count() < 3 {
                state.borrow_mut().results.clear();
                close(&state);
                return;
            }
            let (state, host, field, asked, mine) =
                (state.clone(), host.clone(), field.clone(), asked.clone(), asked.get());
            timer.set(after(300, move || {
                leptos::task::spawn_local(async move {
                    dom::set_attr(&field, "aria-busy", Some("true"));
                    let answer = api::get::<Answer>(&format!("/api/homes/geocode?q={}", encoded(&q))).await;
                    dom::set_attr(&field, "aria-busy", None);
                    // An error is nothing to say: the reader types again.
                    if let Ok(answer) = answer
                        && asked.get() == mine
                    {
                        state.borrow_mut().results = answer.results;
                        open(&host, &state);
                    }
                });
            }));
        });
    }
    {
        let (state, host) = (state.clone(), host.clone());
        on(&input, "focus", move |_| open(&host, &state));
    }
    {
        let (state, calls, asked) = (state.clone(), calls.clone(), asked.clone());
        on(&input, "keydown", move |event| {
            let key = event.unchecked_ref::<KeyboardEvent>().key();
            if key == "Enter" {
                event.prevent_default();
                asked.set(asked.get() + 1);
                close(&state);
                (calls.submit)();
            } else if key == "Escape" {
                close(&state);
            } else if key == "ArrowDown"
                && let Some(first) = state.borrow().list.as_ref().and_then(|l| dom::find::<Element>(l, "[data-at]"))
            {
                event.prevent_default();
                dom::focus(&first);
            }
        });
    }
    if let Some(clear) = clear {
        let (state, input, calls, button) = (state.clone(), input.clone(), calls.clone(), clear.clone());
        on(&clear, "click", move |_| {
            set_value(&input, "");
            set_hidden(&button, true);
            state.borrow_mut().results.clear();
            close(&state);
            (calls.typed)();
            dom::focus(&input);
        });
    }
    {
        let (state, choose) = (state.clone(), choose.clone());
        listen(&document(), "click", false, move |event| {
            if let Some(row) = pressed(&event, "[data-at]")
                && state.borrow().list.as_ref().is_some_and(|l| l.contains(Some(row.unchecked_ref::<Node>())))
            {
                choose(attr(&row, "data-at").parse().unwrap_or_default());
            }
        });
    }
    {
        let (state, input) = (state.clone(), input.clone());
        listen(&document(), "keydown", false, move |event| {
            let Some(row) = pressed(&event, "[data-at]") else { return };
            if !state.borrow().list.as_ref().is_some_and(|l| l.contains(Some(row.unchecked_ref::<Node>()))) {
                return;
            }
            let key = event.unchecked_ref::<KeyboardEvent>().key();
            let next = match key.as_str() {
                "ArrowDown" => row.next_element_sibling().or_else(|| row.parent_element()?.first_element_child()),
                "ArrowUp" => row.previous_element_sibling().or_else(|| row.parent_element()?.last_element_child()),
                "Escape" => Some(input.clone()),
                _ => return,
            };
            event.prevent_default();
            if let Some(next) = next {
                dom::focus(&next);
            }
            if key == "Escape" {
                close(&state);
            }
        });
    }
    listen(&document(), "mousedown", false, move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Node>().ok());
        let inside = |element: &Element| element.contains(target.as_ref());
        if !inside(&host) && !state.borrow().list.as_ref().is_some_and(inside) {
            close(&state);
        }
    });
}
