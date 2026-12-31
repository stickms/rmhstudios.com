//! The browser's own things, and the page [`diff`](crate::diff) works on.

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    AddEventListenerOptions, Document, Element, Event, EventTarget, HtmlInputElement, HtmlOptionElement,
    HtmlSelectElement, HtmlTextAreaElement, Node, Window,
};

use crate::diff::Page;

#[allow(clippy::expect_used)]
pub fn window() -> Window {
    web_sys::window().expect("a page has a window")
}

#[allow(clippy::expect_used)]
pub fn document() -> Document {
    window().document().expect("a page has a document")
}

/// Milliseconds since the page began.
pub fn now() -> f64 {
    window().performance().map_or(0.0, |clock| clock.now())
}

pub fn visible() -> bool {
    document().visibility_state() == web_sys::VisibilityState::Visible
}

/// Hears an event for as long as the page lasts.
pub fn on(target: &EventTarget, kind: &str, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    let _ =
        target.add_event_listener_with_callback_and_add_event_listener_options(kind, heard.unchecked_ref(), &options);
}

pub fn after(ms: f64, then: impl FnOnce() + 'static) {
    let then = Closure::once_into_js(then);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(then.unchecked_ref(), ms as i32);
}

/// What this device keeps under a name. Forbidden storage is empty.
pub fn kept(key: &str) -> Option<String> {
    window().local_storage().ok()??.get_item(key).ok()?
}

/// A full or forbidden storage loses the write.
pub fn keep(key: &str, value: Option<&str>) {
    let Ok(Some(storage)) = window().local_storage() else { return };
    let _ = match value {
        Some(value) => storage.set_item(key, value),
        None => storage.remove_item(key),
    };
}

pub struct Real;

impl Page for Real {
    type Node = Node;

    fn children(&self, of: &Node) -> Vec<Node> {
        let mut all = Vec::new();
        let mut next = of.first_child();
        while let Some(node) = next {
            next = node.next_sibling();
            all.push(node);
        }
        all
    }

    fn set(&self, on: &Node, name: &str, value: &str) {
        let on: &Element = on.unchecked_ref();
        let _ = on.set_attribute(name, value);
        // A field shows what it holds, which its attribute only began.
        if let Some(field) = on.dyn_ref::<HtmlInputElement>() {
            match name {
                "value" if field.value() != value => field.set_value(value),
                "checked" => field.set_checked(true),
                _ => {}
            }
        }
        // What the reader picked is the list's own; a new pick from the game has to be set on it.
        if name == "selected"
            && let Some(option) = on.dyn_ref::<HtmlOptionElement>()
        {
            option.set_selected(true);
        }
        // What a text area or a list holds is no attribute of it: `data-value` says it.
        if name == "data-value" {
            if let Some(field) = on.dyn_ref::<HtmlTextAreaElement>() {
                if field.value() != value {
                    field.set_value(value);
                }
            } else if let Some(field) = on.dyn_ref::<HtmlSelectElement>() {
                field.set_value(value);
            }
        }
    }

    fn unset(&self, on: &Node, name: &str) {
        let on: &Element = on.unchecked_ref();
        let _ = on.remove_attribute(name);
        if let Some(field) = on.dyn_ref::<HtmlInputElement>()
            && name == "checked"
        {
            field.set_checked(false);
        }
    }

    fn text(&self, on: &Node, text: &str) {
        on.set_node_value(Some(text));
    }

    fn insert(&self, parent: &Node, html: &str, before: Option<&Node>) -> Option<Node> {
        // Read as what stands inside `parent`: an SVG's child becomes an SVG element.
        let range = document().create_range().ok()?;
        range.select_node_contents(parent).ok()?;
        let made = range.create_contextual_fragment(html).ok()?;
        let node = made.first_child()?;
        parent.insert_before(&made, before).ok()?;
        Some(node)
    }

    fn place(&self, parent: &Node, node: &Node, before: Option<&Node>) {
        let _ = parent.insert_before(node, before);
    }

    fn remove(&self, parent: &Node, node: &Node) {
        let _ = parent.remove_child(node);
    }

    fn replace(&self, root: &Node, html: &str) {
        root.unchecked_ref::<Element>().set_inner_html(html);
    }
}
