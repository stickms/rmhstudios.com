//! Bingo (`components/toolbox/bingo/`): the library and one set, on the html of `calc/tool/bingo/view.rs`.

mod acts;
mod home;
mod paper;
mod set;
mod share;
mod store;

use std::collections::HashMap;

use web_sys::Element;

use super::kit;
use crate::browser::dom::{find, set_attr};

pub fn attach() {
    let Some(tool) = kit::tool("bingo") else { return };
    acts::say_what_was_left();
    match tool.root.get_attribute("data-bingo").as_deref() {
        Some("home") => home::attach(tool),
        Some("set") => set::attach(tool),
        _ => {}
    }
}

/// What the page's places hold, so that only what changed is written, and focus stays where it was.
#[derive(Default)]
struct Paint {
    held: HashMap<&'static str, String>,
    /// Take note of what would be written, and write nothing: what the server drew is it already.
    priming: bool,
}

const MARKS: [&str; 6] = ["data-act", "data-cell", "data-card", "data-value", "data-id", "data-mode"];

impl Paint {
    /// Writes `html` into `data-o="name"` if it is not what that last got.
    fn put(&mut self, root: &Element, name: &'static str, html: String) -> bool {
        if self.held.get(name) == Some(&html) {
            return false;
        }
        let Some(place) = find::<Element>(root, &["[data-o='", name, "']"].concat()) else { return false };
        if !self.priming {
            fill(&place, &html);
        }
        self.held.insert(name, html);
        true
    }

    fn forget(&mut self) {
        self.held.clear();
    }
}

/// New content for `place`; a focused control that is in the new content too keeps the focus.
fn fill(place: &Element, html: &str) {
    let page = leptos::prelude::document();
    let held = page.active_element().filter(|at| place.contains(Some(at)));
    let selector = held.map(|at| {
        let marks = MARKS.iter().filter_map(|mark| {
            Some(format!("[{mark}=\"{}\"]", at.get_attribute(mark)?.replace('\\', "\\\\").replace('"', "\\\"")))
        });
        marks.collect::<String>()
    });
    place.set_inner_html(html);
    if let Some(again) = selector.filter(|s| !s.is_empty())
        && let Some(again) = find::<Element>(place, &again)
    {
        crate::browser::dom::focus(&again);
    }
}

fn busy(element: &Element, on: bool) {
    set_attr(element, "disabled", on.then_some(""));
    set_attr(element, "aria-busy", on.then_some("true"));
}
