//! The arbor of /adaptive-intelligence/careers: a terminal chosen by pointing, focus or a press shows its card.

use web_sys::Element;

use super::super::dom::{all, find, set_attr};
use super::super::listen;

pub(super) fn attach(page: &Element) {
    let terms = all::<Element>(page, ".cr-terms a");
    for term in &terms {
        for event in ["focus", "mouseenter", "click"] {
            let (page, at) = (page.clone(), term.clone());
            listen(term, event, false, move |event| {
                if event.type_() == "click" {
                    event.prevent_default();
                }
                choose(&page, &at);
            });
        }
    }
}

fn choose(page: &Element, term: &Element) {
    let Some(href) = term.get_attribute("href") else { return };
    let Some(id) = href.strip_prefix("#cr-") else { return };
    if let Some(arbor) = find::<Element>(page, ".cr-arbor") {
        set_attr(&arbor, "data-active", Some(id));
    }
    let terms = all::<Element>(page, ".cr-terms a");
    let bulbs = all::<Element>(page, ".cr-bulb");
    let ring = find::<Element>(page, ".cr-ring");
    for (i, other) in terms.iter().enumerate() {
        let on = other == term;
        set_attr(other, "aria-current", on.then_some("true"));
        if let Some(item) = other.parent_element() {
            let _ = item.class_list().toggle_with_force("is-on", on);
        }
        if let Some(bulb) = bulbs.get(i) {
            let _ = bulb.class_list().toggle_with_force("is-on", on);
            if let (true, Some(ring), Some(dot)) = (on, &ring, find::<Element>(bulb, ".cr-dot")) {
                set_attr(ring, "cx", dot.get_attribute("cx").as_deref());
                set_attr(ring, "cy", dot.get_attribute("cy").as_deref());
                let _ = bulb.insert_before(ring, bulb.first_child().as_ref());
            }
        }
    }
    for card in all::<Element>(page, ".cr-detail") {
        set_attr(&card, "data-active", (card.id() == ["cr-", id].concat()).then_some(""));
    }
}
