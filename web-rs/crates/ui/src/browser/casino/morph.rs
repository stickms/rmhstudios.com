//! Makes what is on screen say what a new drawing says, keeping the elements that stay: a button keeps its focus, a
//! field its caret, and a card that is already turned does not turn again. An element is told apart by `data-key`, or a
//! button by what it is for; what is inside `data-own` is drawn once and left to its own code.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, Node};

use crate::browser::document;

fn key(node: &Node) -> Option<String> {
    let element = node.dyn_ref::<Element>()?;
    element.get_attribute("data-key").or_else(|| element.get_attribute("data-press"))
}

fn alike(old: &Node, new: &Node) -> bool {
    old.node_type() == new.node_type() && old.node_name() == new.node_name() && key(old) == key(new)
}

/// Gives `host` the content `html` describes.
pub fn morph(host: &Element, html: &str) {
    let Some(wanted) =
        document().create_element_ns(host.namespace_uri().as_deref(), &host.tag_name().to_lowercase()).ok()
    else {
        return;
    };
    wanted.set_inner_html(html);
    children(host, &wanted);
}

fn children(old: &Node, new: &Node) {
    let mut at = 0;
    let wanted = new.child_nodes();
    // The new nodes are moved out as they are taken, so they are listed first.
    let wanted: Vec<Node> = (0..wanted.length()).filter_map(|i| wanted.get(i)).collect();
    for next in wanted {
        let here = old.child_nodes();
        let found = (at..here.length()).filter_map(|i| here.get(i)).find(|node| alike(node, &next));
        match found {
            Some(node) => {
                if here.get(at).as_ref() != Some(&node) {
                    let _ = old.insert_before(&node, here.get(at).as_ref());
                }
                same(&node, &next);
            }
            None => {
                let _ = old.insert_before(&next, old.child_nodes().get(at).as_ref());
            }
        }
        at += 1;
    }
    while old.child_nodes().length() > at {
        let Some(extra) = old.child_nodes().get(at) else { break };
        let _ = old.remove_child(&extra);
    }
}

fn same(old: &Node, new: &Node) {
    let (Some(mine), Some(theirs)) = (old.dyn_ref::<Element>(), new.dyn_ref::<Element>()) else {
        if old.text_content() != new.text_content() {
            old.set_text_content(new.text_content().as_deref());
        }
        return;
    };
    if mine.has_attribute("data-own") {
        return;
    }
    let names = mine.get_attribute_names();
    for name in names.iter().filter_map(|name| name.as_string()) {
        if !theirs.has_attribute(&name) {
            let _ = mine.remove_attribute(&name);
        }
    }
    for name in theirs.get_attribute_names().iter().filter_map(|name| name.as_string()) {
        let value = theirs.get_attribute(&name);
        if mine.get_attribute(&name) != value {
            let _ = mine.set_attribute(&name, value.as_deref().unwrap_or_default());
        }
    }
    let focused = document().active_element().as_ref() == Some(mine);
    children(old, new);
    if let Some(input) = mine.dyn_ref::<HtmlInputElement>() {
        let value = theirs.get_attribute("value").unwrap_or_default();
        // What is being typed stays as typed; only the join code is rewritten, in capitals.
        if input.value() != value && (!focused || input.get_attribute("data-field").as_deref() == Some("code")) {
            input.set_value(&value);
        }
    }
    if let Some(select) = mine.dyn_ref::<HtmlSelectElement>()
        && let Ok(Some(chosen)) = theirs.query_selector("option[selected]")
    {
        select.set_value(&chosen.get_attribute("value").unwrap_or_default());
    }
}
