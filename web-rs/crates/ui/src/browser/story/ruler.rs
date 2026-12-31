//! The reading ruler (`ReadingRuler.tsx`, `lib/reading/ruler.ts`): a band that dims all but a line of text. It follows
//! the reader and never the pointer: arrows step it, and it goes to what takes focus or to a selection made with keys.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use super::super::dom::{self, Listener, capture, on, set_attr, set_style};
use super::super::{listen as hear, motion, storage};
use super::Story;
use crate::ui::history::{switch_class, thumb_class};

const KEY: &str = "rmh-reading-ruler";

pub fn stored() -> bool {
    storage::read(KEY).as_deref() == Some("1")
}

pub fn store(on: bool) {
    storage::write(KEY, if on { "1" } else { "0" });
}

struct Ruler {
    element: Element,
    top: Cell<f64>,
    line: f64,
    keyed: Cell<bool>,
}

impl Ruler {
    fn band(&self) -> f64 {
        self.line * 2.0
    }

    fn height(&self) -> f64 {
        self.element.get_bounding_client_rect().height()
    }

    fn set(&self, top: f64) {
        self.top.set(top);
        set_style(&self.element, "--rf-ruler-top", Some(&[dom::number(top), "px".to_owned()].concat()));
    }

    /// The band's middle at `y` of the window.
    fn place(&self, y: f64) {
        let inside = y - self.element.get_bounding_client_rect().top() - self.band() / 2.0;
        self.set(inside.min(self.height() - self.band()).max(0.0).round());
    }
}

thread_local!(static ON: RefCell<Option<(Rc<Ruler>, Vec<Listener>)>> = const { RefCell::new(None) });

pub fn off() {
    if let Some((ruler, _)) = ON.with(|on| on.borrow_mut().take()) {
        ruler.element.remove();
    }
}

fn line_height(article: &Element) -> f64 {
    let read = |name: &str| motion::computed(article, None, name).trim_end_matches("px").parse::<f64>().ok();
    read("line-height").or_else(|| read("font-size").map(|size| size * 1.5)).unwrap_or(28.0)
}

/// Over the window, or `within` a positioned box of the page, which it then fills.
pub fn start(article: &Element, within: Option<&Element>) {
    off();
    let line = line_height(article);
    let moves = if motion::motion_still() { "none" } else { "smooth" };
    let html = [
        r#"<div aria-hidden="true" data-rf-skip="" class="rf-ruler"#,
        if within.is_some() { " rf-ruler--contained" } else { "" },
        r#"" data-motion=""#,
        moves,
        r#""><div class="rf-ruler__dim rf-ruler__dim--top"></div><div class="rf-ruler__band"></div><div class="rf-ruler__dim rf-ruler__dim--bottom"></div></div>"#,
    ]
    .concat();
    let element = match within {
        Some(within) => dom::build(&html).filter(|element| within.append_child(element).is_ok()),
        None => dom::append(&html),
    };
    let Some(element) = element else { return };
    let ruler = Rc::new(Ruler { element, top: Cell::new(0.0), line, keyed: Cell::new(false) });
    set_style(&ruler.element, "--rf-ruler-h", Some(&[dom::number(ruler.band()), "px".to_owned()].concat()));
    ruler.set((ruler.height() * 0.4).round());

    let mut listeners = Vec::with_capacity(5);
    let held = ruler.clone();
    listeners.push(capture(&document(), "keydown", move |event| {
        let event: KeyboardEvent = event.unchecked_into();
        let key = event.key();
        let moving = matches!(key.as_str(), "ArrowUp" | "ArrowDown" | "Home" | "End" | "PageUp" | "PageDown");
        held.keyed.set(moving || event.shift_key());
        if event.default_prevented() || event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key() {
            return;
        }
        let field = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()).is_some_and(|at| {
            at.is_content_editable()
                || matches!(at.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
                || at.closest("[role=\"dialog\"]").ok().flatten().is_some()
        });
        if field || (key != "ArrowUp" && key != "ArrowDown") {
            return;
        }
        let next = held.top.get() + if key == "ArrowDown" { held.line } else { -held.line };
        let margin = held.line * 3.0;
        // Near an edge the page scrolls instead.
        if next < margin || next > held.height() - held.band() - margin {
            return;
        }
        event.prevent_default();
        held.set(next);
    }));
    let held = ruler.clone();
    listeners.push(capture(&document(), "pointerdown", move |_| held.keyed.set(false)));
    let (held, root) = (ruler.clone(), article.clone());
    listeners.push(on(&document(), "focusin", move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if root.contains(Some(&at)) {
            let rect = at.get_bounding_client_rect();
            held.place(rect.top() + rect.height() / 2.0);
        }
    }));
    let (held, root) = (ruler.clone(), article.clone());
    listeners.push(on(&document(), "selectionchange", move |_| {
        if !held.keyed.get() {
            return;
        }
        let Some(chosen) = window().get_selection().ok().flatten() else { return };
        if chosen.range_count() == 0 || !root.contains(chosen.focus_node().as_ref()) {
            return;
        }
        let Ok(range) = chosen.get_range_at(0) else { return };
        let end = range.clone_range();
        end.collapse_with_to_start(false);
        let rect = end.get_bounding_client_rect();
        if rect.height() > 0.0 || rect.top() > 0.0 {
            held.place(rect.top() + rect.height() / 2.0);
        }
    }));
    let held = ruler.clone();
    listeners.push(on(&window(), "resize", move |_| {
        held.set(held.top.get().min((held.height() - held.band()).max(0.0)));
    }));
    ON.with(|on| *on.borrow_mut() = Some((ruler, listeners)));
}

pub fn show(button: &Element, on: bool) {
    let state = if on { "checked" } else { "unchecked" };
    set_attr(button, "aria-checked", Some(if on { "true" } else { "false" }));
    set_attr(button, "data-state", Some(state));
    set_attr(button, "class", Some(&switch_class(on)));
    if let Some(thumb) = button.first_element_child() {
        set_attr(&thumb, "data-state", Some(state));
        set_attr(&thumb, "class", Some(thumb_class(on)));
    }
}

pub(super) fn attach(story: &Story) {
    let Some(button) = dom::find::<Element>(&story.holder, "[data-ruler]") else { return };
    let article = story.article.clone();
    let apply = {
        let button = button.clone();
        move || {
            let on = stored();
            show(&button, on);
            if on {
                start(&article, None);
            } else {
                off();
            }
        }
    };
    apply();
    let pressed = apply.clone();
    hear(&button.clone(), "click", false, move |_| {
        let on = button.get_attribute("aria-checked").as_deref() != Some("true");
        store(on);
        pressed();
    });
    // Switched in another tab.
    hear(&window(), "storage", false, move |_| apply());
    hear(&window(), "pagehide", false, |_| off());
}
