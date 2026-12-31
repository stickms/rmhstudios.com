//! `MenuOverlay` and the button that opens it: the wipe and the words, focus, Escape, and the page behind out of reach.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Animation, Element, Event, HtmlElement, KeyboardEvent};

use super::finished;
use crate::browser::dom::{self, all, find};
use crate::browser::listen;
use crate::browser::motion::{Play, animate, computed};

const WIPE: &str = "cubic-bezier(0.77, 0, 0.18, 1)";
const CLOSED: &str = "inset(0% 0% 100% 0%)";
const OPEN: &str = "inset(0% 0% 0% 0%)";

struct Menu {
    root: Element,
    bar: Element,
    overlay: Element,
    toggle: HtmlElement,
    open: Cell<bool>,
    /// Counts openings and closings, so an ending that was overtaken does nothing.
    turn: Cell<u32>,
    words: (String, String),
    still: bool,
}

impl Menu {
    fn label(&self) {
        let open = self.open.get();
        if let Some(label) = find::<Element>(&self.toggle, ".nav-toggle-label") {
            // A new element, so that the swap plays again.
            let Ok(next) = document().create_element("span") else { return };
            next.set_class_name("nav-toggle-label is-swap");
            next.set_text_content(Some(if open { &self.words.1 } else { &self.words.0 }));
            let _ = label.replace_with_with_node_1(&next);
        }
    }

    fn set(self: &Rc<Self>, open: bool) {
        if self.open.replace(open) == open {
            return;
        }
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        dom::set_attr(&self.toggle, "aria-expanded", Some(if open { "true" } else { "false" }));
        self.label();
        dom::set_attr(&self.overlay, "data-open", Some(if open { "true" } else { "false" }));
        if open {
            dom::set_attr(&self.bar, "data-menu", Some(""));
            dom::set_attr(&self.bar, "data-solid", Some("true"));
            dom::set_attr(&self.bar, "data-hidden", Some("false"));
        } else {
            dom::set_attr(&self.bar, "data-menu", None);
            let y = window().scroll_y().unwrap_or_default();
            dom::set_attr(&self.bar, "data-solid", Some(if y > 80.0 { "true" } else { "false" }));
        }
        self.animate(open, turn);
        for behind in all::<Element>(&self.root, "main, footer") {
            dom::set_attr(&behind, "inert", open.then_some(""));
        }
        if let Some(body) = dom::body() {
            dom::set_style(&body, "overflow", open.then_some("hidden"));
        }
        if open {
            self.pictures();
            if let Some(first) = find::<Element>(&self.overlay, "nav a") {
                dom::focus(&first);
            }
        } else {
            dom::focus(&self.toggle);
        }
    }

    /// Where the phase ends: every style the animations held is let go.
    fn settle(&self, open: bool, playing: &[Animation]) {
        dom::set_attr(&self.overlay, "data-phase", Some(if open { "open" } else { "closed" }));
        dom::set_attr(&self.overlay, "inert", None);
        dom::set_attr(&self.overlay, "hidden", (!open).then_some(""));
        for animation in playing {
            animation.cancel();
        }
    }

    fn animate(self: &Rc<Self>, open: bool, turn: u32) {
        let fresh = self.overlay.has_attribute("hidden");
        let running: Vec<Element> = std::iter::once(self.overlay.clone())
            .chain(all(&self.overlay, ".menu-text, .menu-contact, .menu-back"))
            .collect();
        // Where everything is now, so a turn back goes on from there.
        let now: Vec<(String, String, String)> = running
            .iter()
            .map(|e| (computed(e, None, "clip-path"), computed(e, None, "transform"), computed(e, None, "opacity")))
            .collect();
        for element in &running {
            for animation in animations(element) {
                animation.cancel();
            }
        }
        if self.still {
            return self.settle(open, &[]);
        }
        dom::set_attr(&self.overlay, "hidden", None);
        dom::set_attr(&self.overlay, "data-phase", Some(if open { "opening" } else { "closing" }));
        dom::set_attr(&self.overlay, "inert", (!open).then_some(""));

        let texts = all::<Element>(&self.overlay, ".menu-text").len();
        let mut playing = Vec::with_capacity(running.len());
        let (mut text, mut extra) = (0, 0);
        for (i, (element, (clip, transform, opacity))) in running.iter().zip(&now).enumerate() {
            let is_text = element.class_list().contains("menu-text");
            let animation = if i == 0 {
                let from = if open && fresh {
                    CLOSED
                } else if clip == "none" {
                    OPEN
                } else {
                    clip
                };
                let (to, ms) = if open { (OPEN, 650.0) } else { (CLOSED, 450.0) };
                let play = Play { ms, easing: WIPE, fill: "both", ..Play::default() };
                animate(element, &[&[("clipPath", from)], &[("clipPath", to)]], play)
            } else {
                let (from, start, to, end, mut play) = match (open, is_text) {
                    (true, true) => {
                        let delay = 150.0 + 60.0 * f64::from(text);
                        let play =
                            Play { ms: 800.0, delay, easing: "cubic-bezier(0.23, 1, 0.32, 1)", ..Play::default() };
                        ("translateY(110%)", "1", "translateY(0%)", "1", play)
                    }
                    (true, false) => {
                        let delay = 450.0 + 60.0 * (texts + extra) as f64;
                        let play =
                            Play { ms: 600.0, delay, easing: "cubic-bezier(0.165, 0.84, 0.44, 1)", ..Play::default() };
                        ("translateY(24px)", "0", "none", "1", play)
                    }
                    (false, is_text) => {
                        let play =
                            Play { ms: 200.0, easing: "cubic-bezier(0.55, 0.055, 0.675, 0.19)", ..Play::default() };
                        let to = if is_text { "translateY(30%)" } else { "translateY(12px)" };
                        ("none", "1", to, "0", play)
                    }
                };
                if is_text {
                    text += 1;
                } else {
                    extra += 1;
                }
                play.fill = "both";
                let (from, start) = if open && fresh { (from, start) } else { (transform.as_str(), opacity.as_str()) };
                animate(
                    element,
                    &[&[("transform", from), ("opacity", start)], &[("transform", to), ("opacity", end)]],
                    play,
                )
            };
            playing.push(animation);
        }
        // The last to end: the words on the way in, the wipe on the way out.
        let last = if open { playing.last() } else { playing.first() };
        if let Some(last) = last.cloned() {
            let menu = self.clone();
            finished(&last, move || {
                if menu.turn.get() == turn {
                    menu.settle(open, &playing);
                }
            });
        }
    }

    /// The pictures behind the links, only on a wide screen with a fine pointer and only once the menu has opened.
    fn pictures(&self) {
        if !crate::browser::motion::media("(min-width: 900px) and (pointer: fine)")
            || find::<Element>(&self.overlay, ".menu-pics").is_some()
        {
            return;
        }
        let Ok(holder) = document().create_element("div") else { return };
        holder.set_class_name("menu-pics");
        dom::set_attr(&holder, "aria-hidden", Some("true"));
        let mut shown: Vec<(Element, Element)> = Vec::new();
        for link in all::<Element>(&self.overlay, "a[data-pic]") {
            let Ok(img) = document().create_element("img") else { continue };
            img.set_class_name("menu-pic");
            dom::set_attr(&img, "src", link.get_attribute("data-pic").as_deref());
            dom::set_attr(&img, "alt", Some(""));
            dom::set_attr(&img, "decoding", Some("async"));
            dom::set_attr(&img, "data-active", Some(if shown.is_empty() { "true" } else { "false" }));
            let _ = holder.append_child(&img);
            shown.push((link, img));
        }
        let images: Rc<Vec<Element>> = Rc::new(shown.iter().map(|(_, img)| img.clone()).collect());
        for (link, img) in shown {
            for name in ["mouseenter", "focus"] {
                let (images, img) = (images.clone(), img.clone());
                listen(&link, name, false, move |_| {
                    for other in images.iter() {
                        dom::set_attr(other, "data-active", Some(if *other == img { "true" } else { "false" }));
                    }
                });
            }
        }
        let _ = self.overlay.prepend_with_node_1(&holder);
    }
}

/// `element.getAnimations()`, which web-sys does not have.
fn animations(element: &Element) -> Vec<Animation> {
    let get = crate::browser::field(element, "getAnimations");
    let Ok(get) = get.dyn_into::<js_sys::Function>() else { return Vec::new() };
    get.call0(element)
        .map(|found| js_sys::Array::from(&found).iter().map(JsCast::unchecked_into).collect())
        .unwrap_or_default()
}

pub(super) fn attach(root: &Element, still: bool) {
    let (Some(bar), Some(overlay), Some(toggle)) = (
        find::<Element>(root, "header.nav"),
        find::<Element>(root, "#pmc-menu"),
        find::<HtmlElement>(root, ".nav-toggle"),
    ) else {
        return;
    };
    let closed = toggle.text_content().unwrap_or_default().trim().to_owned();
    let words = (closed, toggle.get_attribute("data-close").unwrap_or_default());
    let menu = Rc::new(Menu {
        root: root.clone(),
        bar,
        overlay,
        toggle,
        open: Cell::new(false),
        turn: Cell::new(0),
        words,
        still,
    });
    let held = menu.clone();
    listen(&menu.toggle, "click", false, move |_| held.set(!held.open.get()));
    let held = menu.clone();
    listen(&document(), "keydown", false, move |event: Event| {
        if held.open.get() && event.dyn_into::<KeyboardEvent>().is_ok_and(|e| e.key() == "Escape") {
            held.set(false);
        }
    });
    for link in all::<Element>(&menu.overlay, "a") {
        let held = menu.clone();
        listen(&link, "click", false, move |_| held.set(false));
    }
    // A page brought back from the back-forward cache comes back shut.
    let held = menu.clone();
    listen(&window(), "pageshow", false, move |_| held.set(false));
}
