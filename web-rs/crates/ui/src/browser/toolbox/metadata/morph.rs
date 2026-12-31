//! New markup taken into what is on the page: an element that is still wanted stays itself, so a field that is being
//! typed in keeps its focus and its caret. Rows are matched by `data-key`.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, Node};

/// Makes `old`'s children what `html` says.
pub fn morph(old: &Element, html: &str) {
    let Some(document) = old.owner_document() else { return };
    let Ok(holder) = document.create_element("template") else { return };
    holder.set_inner_html(html);
    children(old, &holder.unchecked_into::<web_sys::HtmlTemplateElement>().content());
}

fn key(node: &Node) -> Option<String> {
    node.dyn_ref::<Element>()?.get_attribute("data-key")
}

fn alike(a: &Node, b: &Node) -> bool {
    a.node_type() == b.node_type() && a.node_name() == b.node_name() && key(a) == key(b)
}

fn children(old: &Node, new: &Node) {
    let mut at = 0;
    let wanted = new.child_nodes();
    let wanted: Vec<Node> = (0..wanted.length()).filter_map(|i| wanted.get(i)).collect();
    for fresh in wanted {
        let now = old.child_nodes();
        let found = match key(&fresh) {
            Some(_) => (at..now.length()).filter_map(|i| now.get(i)).find(|n| alike(n, &fresh)),
            None => now.get(at).filter(|n| alike(n, &fresh)),
        };
        match found {
            Some(kept) => {
                if !now.get(at).is_some_and(|n| n.is_same_node(Some(&kept))) {
                    let _ = old.insert_before(&kept, now.get(at).as_ref());
                }
                patch(&kept, &fresh);
            }
            None => {
                let _ = old.insert_before(&fresh, now.get(at).as_ref());
            }
        }
        at += 1;
    }
    while let Some(extra) = old.child_nodes().get(at) {
        let _ = old.remove_child(&extra);
    }
}

fn patch(old: &Node, new: &Node) {
    let (Some(mine), Some(theirs)) = (old.dyn_ref::<Element>(), new.dyn_ref::<Element>()) else {
        if old.node_value() != new.node_value() {
            old.set_node_value(new.node_value().as_deref());
        }
        return;
    };
    for name in mine.get_attribute_names().iter().filter_map(|n| n.as_string()) {
        if !theirs.has_attribute(&name) {
            let _ = mine.remove_attribute(&name);
        }
    }
    for name in theirs.get_attribute_names().iter().filter_map(|n| n.as_string()) {
        let value = theirs.get_attribute(&name).unwrap_or_default();
        if mine.get_attribute(&name).as_deref() != Some(&value) {
            let _ = mine.set_attribute(&name, &value);
        }
    }
    if let Some(area) = mine.dyn_ref::<HtmlTextAreaElement>() {
        let value = theirs.text_content().unwrap_or_default();
        if area.value() != value {
            area.set_value(&value);
        }
        return;
    }
    if let Some(input) = mine.dyn_ref::<HtmlInputElement>() {
        match input.type_().as_str() {
            "file" => {}
            "checkbox" => input.set_checked(theirs.has_attribute("checked")),
            _ => {
                let value = theirs.get_attribute("value").unwrap_or_default();
                if input.value() != value {
                    input.set_value(&value);
                }
            }
        }
        return;
    }
    children(old, new);
    if let Some(select) = mine.dyn_ref::<HtmlSelectElement>() {
        let chosen = theirs.query_selector("option[selected]").ok().flatten();
        let chosen = chosen.or_else(|| theirs.query_selector("option").ok().flatten());
        if let Some(value) = chosen.and_then(|o| o.get_attribute("value")) {
            select.set_value(&value);
        }
    }
}
