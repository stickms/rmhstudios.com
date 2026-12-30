//! The tour: the plan keeps the reader's place, each pair of door leaves opens once, and a focused heading takes the
//! keys from door to door.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition};

use super::{all, find, listen, pressed, set_attr, viewport_height, watch};
use crate::browser::motion::motion_still;

fn number(element: &Element, name: &str) -> Option<usize> {
    element.get_attribute(name)?.parse().ok()
}

fn show(page: &Element, doors: &[Element], at: usize) {
    set_attr(page, "data-cur", Some(&(at + 1).to_string()));
    if let Some(badge) = find::<Element>(page, ".tr-badge") {
        // A new badge, so that it is stamped again.
        if let Ok(fresh) = badge.clone_node_with_deep(true) {
            let fresh: Element = fresh.unchecked_into();
            if let Some(n) = find::<Element>(&fresh, "b") {
                n.set_text_content(Some(&format!("{:02}", at + 1)));
            }
            if let Some(parent) = badge.parent_node() {
                let _ = parent.replace_child(&fresh, &badge);
            }
        }
    }
    if let Some(now) = find::<Element>(page, ".tr-now-n") {
        let words = now.get_attribute("data-words").unwrap_or_default();
        now.set_text_content(Some(&words.replace("%n%", &(at + 1).to_string())));
    }
    if let Some(name) = find::<Element>(page, ".tr-now-name") {
        let door = doors.get(at).and_then(|d| find::<Element>(d, ".tr-h2")).and_then(|h| h.text_content());
        name.set_text_content(door.as_deref());
    }
    for port in all::<Element>(page, "[data-port]") {
        let here = number(&port, "data-port") == Some(at);
        set_attr(&port, "aria-current", here.then_some("step"));
        if port.closest("svg").ok().flatten().is_some() {
            set_attr(&port, "class", Some(if here { "tr-port is-lit" } else { "tr-port" }));
        }
    }
    for (i, room) in all::<Element>(page, ".tr-room").iter().enumerate() {
        set_attr(room, "class", Some(if i == at { "tr-room is-lit" } else { "tr-room" }));
    }
}

pub fn attach(root: &Element) {
    let Some(page) = find::<Element>(root, ".tr-page") else { return };
    let doors: Rc<Vec<Element>> = Rc::new(all(&page, ".tr-door"));
    if !motion_still() {
        for door in doors.iter() {
            if door.get_bounding_client_rect().top() > viewport_height() * 0.6 {
                set_attr(door, "data-armed", Some(""));
            }
        }
    }
    let current = Rc::new(Cell::new(0));
    let (at, of, within) = (current, doors.clone(), page.clone());
    watch(&doors, "-45% 0px -45% 0px", 0.0, move |door, showing, _| {
        if let Some(i) = number(&door, "data-i").filter(|_| showing) {
            if at.replace(i) != i {
                show(&within, &of, i);
            }
        }
    });
    watch(&doors, "0px", 0.3, |door, showing, observer| {
        if showing {
            set_attr(&door, "data-open", Some(""));
            observer.unobserve(&door);
        }
    });

    let goto = {
        let doors = doors.clone();
        Rc::new(move |i: usize| {
            let Some(door) = doors.get(i.min(doors.len().saturating_sub(1))) else { return };
            let options = ScrollIntoViewOptions::new();
            options.set_behavior(if motion_still() { ScrollBehavior::Auto } else { ScrollBehavior::Smooth });
            options.set_block(ScrollLogicalPosition::Start);
            door.scroll_into_view_with_scroll_into_view_options(&options);
            if let Some(heading) = find::<HtmlElement>(door, ".tr-h2") {
                let options = web_sys::FocusOptions::new();
                options.set_prevent_scroll(true);
                let _ = heading.focus_with_options(&options);
            }
        })
    };
    let port = goto.clone();
    listen(&page, "click", false, move |event| {
        if let Some(i) = pressed(&event, "[data-port]").and_then(|p| number(&p, "data-port")) {
            event.prevent_default();
            port(i);
        }
    });
    let count = doors.len();
    listen(&page, "keydown", false, move |event| {
        let Some(e) = event.dyn_ref::<KeyboardEvent>() else { return };
        if e.alt_key() || e.ctrl_key() || e.meta_key() {
            return;
        }
        let door = pressed(&event, ".tr-h2").and_then(|h| h.closest(".tr-door").ok().flatten());
        let Some(i) = door.and_then(|d| number(&d, "data-i")) else { return };
        let next = match e.key().as_str() {
            "ArrowDown" | "PageDown" => i + 1,
            "ArrowUp" | "PageUp" => i.saturating_sub(1),
            "Home" => 0,
            "End" => count.saturating_sub(1),
            _ => return,
        };
        e.prevent_default();
        goto(next);
    });
}
