//! What Adaptive Intelligence's pages do besides reading (`components/rmhtech/`): the menu, the first sight of each
//! block, the lean of the print at the foot, the neuron of Careers, the form of Contact and the numerals of Open
//! problems. The markup is `pages/adaptive/`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Array, encode_uri_component};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    DomRect, Element, HtmlElement, HtmlInputElement, HtmlTemplateElement, HtmlTextAreaElement, IntersectionObserver,
    IntersectionObserverEntry, IntersectionObserverInit, KeyboardEvent, PointerEvent,
};

use super::dom::{all, body, find, focus, set_attr, set_style};
use super::listen;
use super::motion::{Play, TEMPO, animate, motion_still};

pub fn attach() {
    let Some(root) = document().query_selector(".tmc-root").ok().flatten() else { return };
    reveal(&root);
    menu(&root);
    lean(&root);
    neuron(&root);
    contact(&root);
    numerals(&root);
}

/// The first sight of each `[data-rise]` block, once. What is on screen is shown at once; the rest is armed and
/// released as it comes into view. Nothing is armed under Still.
fn reveal(root: &Element) {
    if motion_still() {
        return;
    }
    let seen =
        Closure::<dyn FnMut(Array, IntersectionObserver)>::new(|entries: Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if !entry.is_intersecting() {
                    continue;
                }
                let target = entry.target();
                let _ = target.class_list().add_1("is-in");
                observer.unobserve(&target);
            }
        });
    let options = IntersectionObserverInit::new();
    options.set_root_margin("0px 0px -8% 0px");
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
    for item in all::<Element>(root, "[data-rise]") {
        if item.get_bounding_client_rect().top() < height {
            let _ = item.class_list().add_1("is-in");
        } else {
            let _ = item.class_list().add_1("is-armed");
            observer.observe(&item);
        }
    }
}

/// The bar's menu: focus moves in, the page behind is inert, Tab stays inside, Escape closes and focus returns to the
/// button.
fn menu(root: &Element) {
    let Some(button) = find::<HtmlElement>(root, ".ai-bar-btn") else { return };
    let Some(sheet) = find::<HtmlElement>(root, "#ai-index") else { return };
    let Some(bar) = find::<Element>(root, ".ai-bar") else { return };
    let open = Rc::new(Cell::new(false));
    // Counts openings and closings, so that a close that is overtaken does not hide the sheet.
    let turn = Rc::new(Cell::new(0_u32));
    let set = {
        let (root, button, sheet, open) = (root.clone(), button.clone(), sheet.clone(), open.clone());
        Rc::new(move |yes: bool| {
            if open.replace(yes) == yes {
                return;
            }
            turn.set(turn.get() + 1);
            let label = button.get_attribute(if yes { "data-close-label" } else { "data-open-label" });
            set_attr(&button, "aria-expanded", Some(if yes { "true" } else { "false" }));
            set_attr(&button, "aria-label", label.as_deref());
            set_attr(&bar, "data-open", yes.then_some("true"));
            for behind in all::<Element>(&root, "main, footer") {
                set_attr(&behind, "inert", yes.then_some(""));
            }
            if let Some(body) = body() {
                set_style(&body, "overflow", yes.then_some("hidden"));
            }
            if yes {
                set_attr(&sheet, "hidden", None);
                set_attr(&sheet, "inert", None);
                set_attr(&sheet, "data-state", Some("open"));
                let first = find::<Element>(&sheet, "[aria-current=page]").or_else(|| find(&sheet, "a[href]"));
                if let Some(first) = first {
                    focus(&first);
                }
            } else {
                focus(&button);
                if motion_still() {
                    set_attr(&sheet, "data-state", Some("closed"));
                    set_attr(&sheet, "hidden", Some(""));
                    return;
                }
                // It stays shown while it folds back up under the bar.
                set_attr(&sheet, "data-state", Some("closing"));
                set_attr(&sheet, "inert", Some(""));
                let (sheet, turn, at) = (sheet.clone(), turn.clone(), turn.get());
                set_timeout(
                    move || {
                        if turn.get() == at {
                            set_attr(&sheet, "data-state", Some("closed"));
                            set_attr(&sheet, "hidden", Some(""));
                            set_attr(&sheet, "inert", None);
                        }
                    },
                    std::time::Duration::from_millis(300),
                );
            }
        })
    };
    {
        let (set, open) = (set.clone(), open.clone());
        listen(&button, "click", false, move |_| set(!open.get()));
    }
    {
        let set = set.clone();
        listen(&sheet, "click", false, move |event| {
            let link = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("a").ok()?);
            if link.is_some() {
                set(false);
            }
        });
    }
    listen(&document(), "keydown", false, move |event| {
        if !open.get() {
            return;
        }
        let key: KeyboardEvent = event.unchecked_into();
        if key.key() == "Escape" {
            set(false);
        }
        if key.key() != "Tab" {
            return;
        }
        // The bar's button is part of the loop: it sits above the menu.
        let mut list = all::<Element>(&sheet, "a[href], button");
        list.push(button.clone().into());
        let (Some(first), Some(last)) = (list.first(), list.last()) else { return };
        let active = document().active_element();
        if key.shift_key() && active.as_ref() == Some(first) {
            key.prevent_default();
            focus(last);
        } else if !key.shift_key() && active.as_ref() == Some(last) {
            key.prevent_default();
            focus(first);
        }
    });
}

/// The print at the foot turns up to 9 degrees towards a mouse over it, once a frame while the pointer moves.
fn lean(root: &Element) {
    let Some(frame) = find::<HtmlElement>(root, ".kn-band-frame") else { return };
    let at = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    let asked = Rc::new(Cell::new(false));
    let write = {
        let (frame, at, asked) = (frame.clone(), at.clone(), asked.clone());
        Rc::new(move || {
            if motion_still() || asked.replace(true) {
                return;
            }
            let (frame, at, asked) = (frame.clone(), at.clone(), asked.clone());
            request_animation_frame(move || {
                asked.set(false);
                let (x, y) = at.get();
                set_style(&frame, "--kn-rx", Some(&format!("{:.2}deg", -y * 9.0)));
                set_style(&frame, "--kn-ry", Some(&format!("{:.2}deg", x * 9.0)));
                set_style(&frame, "--kn-gx", Some(&format!("{:.1}%", 50.0 + x * 60.0)));
            });
        })
    };
    {
        let (frame_box, at, write) = (frame.clone(), at.clone(), write.clone());
        listen(&frame, "pointermove", false, move |event| {
            let pointer: PointerEvent = event.unchecked_into();
            if pointer.pointer_type() != "mouse" {
                return;
            }
            let r = frame_box.get_bounding_client_rect();
            at.set((
                (f64::from(pointer.client_x()) - r.left()) / r.width() - 0.5,
                (f64::from(pointer.client_y()) - r.top()) / r.height() - 0.5,
            ));
            write();
        });
    }
    listen(&frame, "pointerleave", false, move |_| {
        at.set((0.0, 0.0));
        write();
    });
}

/// A terminal of the Careers neuron opens its text: on focus, hover or click.
fn neuron(root: &Element) {
    let Some(arbor) = find::<Element>(root, ".cr-arbor") else { return };
    let terms = all::<Element>(&arbor, ".cr-terms > li");
    let bulbs = all::<Element>(&arbor, ".cr-bulb");
    let details = all::<Element>(root, ".cr-detail");
    let ring = find::<Element>(&arbor, ".cr-ring");
    let links: Vec<Element> = terms.iter().filter_map(|li| find(li, "a")).collect();
    let open = {
        let (arbor, links) = (arbor.clone(), links.clone());
        Rc::new(move |index: usize| {
            for (i, term) in terms.iter().enumerate() {
                let on = i == index;
                let _ = term.class_list().toggle_with_force("is-on", on);
                if let Some(link) = links.get(i) {
                    set_attr(link, "aria-current", on.then_some("true"));
                }
                if let Some(bulb) = bulbs.get(i) {
                    let _ = bulb.class_list().toggle_with_force("is-on", on);
                    if on
                        && let Some(ring) = &ring
                        && ring.parent_element().as_ref() != Some(bulb)
                    {
                        let dot = bulb.first_element_child();
                        if let Some(dot) = &dot {
                            set_attr(ring, "cx", dot.get_attribute("cx").as_deref());
                            set_attr(ring, "cy", dot.get_attribute("cy").as_deref());
                        }
                        let _ = bulb.insert_before(ring, dot.as_deref());
                    }
                }
                if let Some(detail) = details.get(i) {
                    set_attr(detail, "data-active", on.then_some(""));
                }
            }
            let name = links.get(index).and_then(|a| a.get_attribute("href"));
            set_attr(&arbor, "data-active", name.as_deref().and_then(|n| n.strip_prefix("#cr-")));
        })
    };
    open(0);
    for (i, link) in links.iter().enumerate() {
        for event in ["focus", "mouseenter", "click"] {
            let open = open.clone();
            listen(link, event, false, move |event| {
                if event.type_() == "click" {
                    event.prevent_default();
                }
                open(i);
            });
        }
    }
}

fn value(field: &Element) -> String {
    match field.dyn_ref::<HtmlTextAreaElement>() {
        Some(area) => area.value(),
        None => field.unchecked_ref::<HtmlInputElement>().value(),
    }
}

/// The text of a field's label and name, and the lines the message writes for it.
fn lines(form: &Element) -> Vec<(String, String)> {
    all::<Element>(form, ".ct-field")
        .iter()
        .filter_map(|field| {
            let label = find::<Element>(field, ".ct-field-label")?.text_content()?;
            let input = find::<Element>(field, "input, textarea")?;
            Some((label, value(&input).trim().to_owned()))
        })
        .collect()
}

/// A copy of what a `<template>` holds, put at the end of `into`, once.
fn unfold(template: Option<HtmlTemplateElement>, into: &Element) {
    let Some(template) = template else { return };
    if let Some(first) = template.content().first_element_child()
        && let Ok(copy) = first.clone_node_with_deep(true)
    {
        let _ = into.append_child(&copy);
        template.remove();
    }
}

/// The Contact form: its preview follows the fields, and sending opens the reader's mail app. Nothing leaves the page.
fn contact(root: &Element) {
    let Some(form) = find::<Element>(root, ".ct-form") else { return };
    let Some(envelope) = find::<Element>(root, ".ct-envelope") else { return };
    let Some(window_box) = find::<Element>(&envelope, ".ct-window") else { return };
    let empty = find::<Element>(&window_box, ".ct-win-empty");
    let preview = {
        let form = form.clone();
        Rc::new(move || {
            for old in all::<Element>(&window_box, ".ct-win-line") {
                old.remove();
            }
            let written: Vec<String> = lines(&form)
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .take(4)
                .map(|(label, value)| format!("{label}: {value}"))
                .collect();
            if written.is_empty() {
                if let Some(empty) = &empty {
                    let _ = window_box.append_child(empty);
                }
                return;
            }
            for line in written {
                let Ok(p) = document().create_element("p") else { continue };
                p.set_class_name("ct-win-line");
                set_attr(&p, "dir", Some("auto"));
                p.set_text_content(Some(&line));
                let _ = window_box.append_child(&p);
            }
        })
    };
    // A browser may bring back what was typed before the script ran.
    preview();
    listen(&form, "input", false, move |_| preview());
    let sent = RefCell::new(form.clone());
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let form = sent.borrow();
        let mail = form.get_attribute("data-mail").unwrap_or_default();
        let subject = form.get_attribute("data-subject").unwrap_or_default();
        let mut text = vec![
            "Hi Adaptive Intelligence team,".to_owned(),
            String::new(),
            "I'd like early access to the Emulator.".to_owned(),
            String::new(),
        ];
        text.extend(lines(&form).into_iter().map(|(label, value)| format!("{label}: {value}")));
        text.push(String::new());
        let encoded = |text: &str| String::from(encode_uri_component(text));
        let url = format!("mailto:{mail}?subject={}&body={}", encoded(&subject), encoded(&text.join("\r\n")));
        let _ = window().location().set_href(&url);
        unfold(find(&form, "template[data-done]"), &form);
        set_attr(&envelope, "data-sent", Some(""));
        if let Some(head) = find::<Element>(&envelope, ".ct-env-head") {
            unfold(find(&head, "template[data-stamp]"), &head);
        }
    });
}

/// The numerals of Open problems: one marks its tile, and sets the works that bear on it first with the rest quieter.
fn numerals(root: &Element) {
    let tiles = all::<Element>(root, ".op-problem");
    let Some(list) = find::<Element>(root, ".op-refs") else { return };
    let Some(status) = find::<Element>(root, ".op-status") else { return };
    let works = all::<Element>(&list, "[data-ref]");
    let chosen = Rc::new(Cell::new(None::<usize>));
    let choose = {
        let (tiles, chosen) = (tiles.clone(), chosen.clone());
        let status = status.clone();
        Rc::new(move |index: Option<usize>| {
            let before: Vec<DomRect> = works.iter().map(Element::get_bounding_client_rect).collect();
            chosen.set(index);
            for (i, tile) in tiles.iter().enumerate() {
                let on = index == Some(i);
                let _ = tile.class_list().toggle_with_force("is-on", on);
                set_attr(tile, "data-tone", on.then_some("stage"));
                if let Some(button) = find::<Element>(tile, ".op-num") {
                    set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
                }
                if let Some(tag) = find::<Element>(tile, ".op-num-tag") {
                    tag.remove();
                }
                if on
                    && let Some(eyebrow) = find::<Element>(tile, ".ai-tile-eyebrow")
                    && let Ok(tag) = document().create_element("span")
                {
                    tag.set_class_name("op-num-tag");
                    tag.set_text_content(tile.get_attribute("data-selected").as_deref());
                    let _ = eyebrow.append_child(&tag);
                }
            }
            let problem = index.map(|i| (i + 1).to_string());
            let bears = |work: &Element| {
                let named = work.get_attribute("data-problems").unwrap_or_default();
                problem.as_deref().is_some_and(|p| named.split(' ').any(|one| one == p))
            };
            let mark = index.and_then(|i| tiles.get(i)?.get_attribute("data-mark"));
            for work in &works {
                if let Some(old) = find::<Element>(work, "[data-part=mark]") {
                    old.remove();
                }
                set_attr(work, "data-dim", (index.is_some() && !bears(work)).then_some(""));
                if bears(work)
                    && let Ok(span) = document().create_element("span")
                {
                    set_attr(&span, "data-part", Some("mark"));
                    span.set_text_content(mark.as_deref());
                    let _ = work.insert_before(&span, work.first_child().as_ref());
                }
            }
            // The works that bear on it first, each group in the list's own order.
            for work in works.iter().filter(|w| bears(w)).chain(works.iter().filter(|w| !bears(w))) {
                let _ = list.append_child(work);
            }
            status.set_text_content(None);
            if let Some(i) = index
                && let Some(said) = tiles.get(i).and_then(|t| t.get_attribute("data-status"))
                && let Ok(span) = document().create_element("span")
                && let Ok(clear) = document().create_element("button")
            {
                span.set_text_content(Some(&said));
                set_attr(&clear, "type", Some("button"));
                clear.set_class_name("op-clear");
                clear.set_text_content(status.get_attribute("data-all").as_deref());
                let _ = status.append_child(&span);
                let _ = status.append_child(&clear);
            }
            if motion_still() {
                return;
            }
            for (work, was) in works.iter().zip(before) {
                let dy = was.top() - work.get_bounding_client_rect().top();
                if dy.abs() >= 1.0 {
                    let from = format!("translateY({dy}px)");
                    animate(
                        work,
                        &[&[("transform", &from)], &[("transform", "none")]],
                        Play {
                            ms: 400.0 * TEMPO,
                            delay: 0.0,
                            easing: "cubic-bezier(0.22, 1, 0.36, 1)",
                            fill: "none",
                            pseudo: None,
                        },
                    );
                }
            }
        })
    };
    for (i, tile) in tiles.iter().enumerate() {
        let Some(button) = find::<Element>(tile, ".op-num") else { continue };
        let (choose, chosen) = (choose.clone(), chosen.clone());
        listen(&button, "click", false, move |_| choose((chosen.get() != Some(i)).then_some(i)));
    }
    listen(&status, "click", false, move |event| {
        let clear = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest(".op-clear").ok()?);
        if clear.is_some() {
            choose(None);
        }
    });
}
