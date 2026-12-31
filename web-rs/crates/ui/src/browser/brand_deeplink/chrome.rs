//! What every Deeplink page has: the header's panels, the Menu, "On this page", the strip of sibling pages and the
//! sideways scrollers (`SiteNav.tsx`, `Wayfinding.tsx`, `pieces.tsx`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, FocusEvent, HtmlDialogElement, HtmlElement, KeyboardEvent, Node, PointerEvent};

use super::{Said, flag, sized, target, watch};
use crate::browser::dom::{all, find, focus, set_attr};
use crate::browser::listen;
use crate::calc::html::esc;

pub fn attach(root: &Element, said: &Rc<Said>) {
    primary(root);
    menu(root);
    contents(root);
    siblings(root);
    scrollers(root, said);
}

fn open(item: &Element, on: bool) {
    flag(item, "data-open", on);
    if let Some(button) = find::<Element>(item, ".dlc-nav-btn") {
        set_attr(&button, "aria-expanded", Some(if on { "true" } else { "false" }));
    }
    if let Some(panel) = find::<Element>(item, ".dlc-panel") {
        set_attr(&panel, "hidden", (!on).then_some(""));
    }
}

/// One panel open at a time, or none.
fn primary(root: &Element) {
    let Some(nav) = find::<Element>(root, ".dlc-nav") else { return };
    let items: Rc<Vec<Element>> = Rc::new(
        all::<Element>(&nav, ".dlc-nav-item")
            .into_iter()
            .filter(|li| find::<Element>(li, ".dlc-panel").is_some())
            .collect(),
    );
    let shut = {
        let items = items.clone();
        Rc::new(move |but: Option<&Element>| {
            for item in items.iter() {
                open(item, but == Some(item));
            }
        })
    };
    let pointer = Rc::new(RefCell::new(String::new()));
    for item in items.iter() {
        let Some(button) = find::<HtmlElement>(item, ".dlc-nav-btn") else { continue };
        for (name, over) in [("pointerenter", true), ("pointerleave", false)] {
            let (own, shut) = (item.clone(), shut.clone());
            listen(item, name, false, move |event| {
                if event.unchecked_ref::<PointerEvent>().pointer_type() != "mouse" {
                    return;
                }
                if over { shut(Some(&own)) } else { open(&own, false) }
            });
        }
        let (own, held) = (item.clone(), button.clone());
        listen(item, "keydown", false, move |event| {
            if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" && own.has_attribute("data-open") {
                open(&own, false);
                focus(&held);
            }
        });
        let own = item.clone();
        listen(item, "focusout", false, move |event| {
            let to = event.unchecked_ref::<FocusEvent>().related_target().and_then(|t| t.dyn_into::<Node>().ok());
            if !own.contains(to.as_ref()) {
                open(&own, false);
            }
        });
        let kind = pointer.clone();
        listen(&button, "pointerdown", false, move |event| {
            *kind.borrow_mut() = event.unchecked_ref::<PointerEvent>().pointer_type();
        });
        let (own, shut, kind) = (item.clone(), shut.clone(), pointer.clone());
        listen(&button, "click", false, move |_| {
            if *kind.borrow() == "mouse" || !own.has_attribute("data-open") {
                shut(Some(&own));
            } else {
                open(&own, false);
            }
        });
    }
    let within = nav.clone();
    listen(&document(), "pointerdown", false, move |event| {
        let at = event.target().and_then(|t| t.dyn_into::<Node>().ok());
        if !within.contains(at.as_ref()) {
            shut(None);
        }
    });
}

fn menu(root: &Element) {
    let Some(button) = find::<HtmlElement>(root, ".dlc-menu-btn") else { return };
    let Some(dialog) = find::<HtmlDialogElement>(root, "dialog.dlc-menu") else { return };
    let (shown, asked) = (dialog.clone(), button.clone());
    listen(&button, "click", false, move |_| {
        if shown.open() || shown.show_modal().is_err() {
            return;
        }
        set_attr(&asked, "aria-expanded", Some("true"));
        // The first stop is Close, not the wordmark.
        if let Some(close) = find::<Element>(&shown, ".dlc-menu-close") {
            focus(&close);
        }
    });
    let asked = button.clone();
    listen(&dialog, "close", false, move |_| set_attr(&asked, "aria-expanded", Some("false")));
    let shown = dialog.clone();
    listen(&dialog, "click", false, move |event| {
        let followed = target(&event).is_some_and(|at| at.closest("a, .dlc-menu-close").ok().flatten().is_some());
        if followed {
            shown.close();
        }
    });
}

/// "On this page", from the page's own headings.
fn contents(root: &Element) {
    let Some(aside) = find::<Element>(root, "aside.dl-toc") else { return };
    let heads: Vec<(Element, String, String)> = all::<Element>(root, "main h2[id]")
        .into_iter()
        .filter(|h| h.closest(".dl-toc, .dl-end").ok().flatten().is_none())
        .filter_map(|h| {
            let text = h.text_content().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
            let id = h.id();
            (!text.is_empty()).then_some((h, id, text))
        })
        .collect();
    if heads.len() < 2 {
        return;
    }
    let label = esc(&aside.get_attribute("aria-label").unwrap_or_default());
    let items: String = heads
        .iter()
        .map(|(_, id, text)| format!("<li><a href=\"#{}\" class=\"dl-nl\">{}</a></li>", esc(id), esc(text)))
        .collect();
    aside.set_inner_html(&format!(
        "<div class=\"dl-toc-in\"><button type=\"button\" class=\"dl-toc-btn\" aria-expanded=\"false\" \
         aria-controls=\"dl-toc-list\">{label}<i class=\"dlc-chev\" aria-hidden=\"true\"></i></button>\
         <p class=\"dl-toc-h\" aria-hidden=\"true\">{label}</p><ol id=\"dl-toc-list\" class=\"dl-toc-list\">{items}</ol></div>"
    ));
    set_attr(&aside, "data-empty", None);
    let Some(holder) = find::<Element>(&aside, ".dl-toc-in") else { return };
    let Some(button) = find::<Element>(&aside, ".dl-toc-btn") else { return };
    let set = {
        let (holder, button) = (holder.clone(), button.clone());
        Rc::new(move |on: bool| {
            flag(&holder, "data-open", on);
            set_attr(&button, "aria-expanded", Some(if on { "true" } else { "false" }));
        })
    };
    let (toggle, held) = (set.clone(), holder.clone());
    listen(&button, "click", false, move |_| toggle(!held.has_attribute("data-open")));
    listen(&holder, "click", false, move |event| {
        if target(&event).is_some_and(|at| at.closest("a").ok().flatten().is_some()) {
            set(false);
        }
    });

    let links: Vec<Element> = all(&holder, "a");
    let targets: Vec<Element> = heads.iter().map(|h| h.0.clone()).collect();
    let seen: RefCell<Vec<bool>> = RefCell::new(vec![false; targets.len()]);
    let watched = targets.clone();
    watch(&targets, "-80px 0px -60% 0px", move |changes| {
        let mut seen = seen.borrow_mut();
        for (element, on) in changes {
            if let Some(at) = watched.iter().position(|h| *h == element) {
                seen[at] = on;
            }
        }
        // Nothing in the reading band: the current heading is the last one above it.
        let current = seen
            .iter()
            .position(|&on| on)
            .or_else(|| watched.iter().rposition(|h| h.get_bounding_client_rect().top() < 0.0));
        for (at, link) in links.iter().enumerate() {
            set_attr(link, "aria-current", (current == Some(at)).then_some("location"));
        }
    });
}

/// The current page's place in the strip is brought into view.
fn siblings(root: &Element) {
    let Some(list) = find::<Element>(root, ".dl-sibs ul") else { return };
    let Some(current) = find::<Element>(&list, "[aria-current='page']") else { return };
    let by = current.get_bounding_client_rect().left() - list.get_bounding_client_rect().left() - 48.0;
    list.set_scroll_left(list.scroll_left() + by as i32);
}

/// A block wider than its column takes a tab stop and a name, so a keyboard reader can pan it.
fn scrollers(root: &Element, said: &Rc<Said>) {
    for scroller in all::<Element>(root, ".dl-scroll") {
        let Some(figure) = scroller.closest("figure").ok().flatten() else { continue };
        // An equation is named by its figure; a chart by its title.
        let label = figure.get_attribute("aria-label").unwrap_or_else(|| {
            let title = find::<Element>(&figure, ".dl-figure-title").and_then(|t| t.text_content());
            said.with("scroll", &[("title", &title.unwrap_or_default())])
        });
        let measured = scroller.clone();
        sized(&scroller, move || {
            let over = measured.scroll_width() > measured.client_width() + 1;
            flag(&measured, "data-overflow", over);
            set_attr(&measured, "tabindex", over.then_some("0"));
            set_attr(&measured, "role", over.then_some("group"));
            set_attr(&measured, "aria-label", over.then_some(label.as_str()));
        });
    }
}
