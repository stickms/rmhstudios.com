//! The power page: losing the utility, and from 900px up the drawing pinned and scrubbed by the scroll.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlTemplateElement};

use super::{all, find, listen, on_media, on_scroll, set_attr, set_style, viewport_height};
use crate::browser::motion::{media, motion_still};

/// Stated delay before the generator takes the load.
const GEN_DELAY: Duration = Duration::from_millis(2400);
const WIDE: &str = "(min-width: 900px)";

pub fn attach(root: &Element) {
    let Some(scene) = find::<Element>(root, ".pw-scene") else { return };
    toggle(&scene);
    pin(&scene);
}

fn toggle(scene: &Element) {
    let Some(button) = find::<Element>(scene, ".pw-toggle") else { return };
    let live: Vec<(Element, String)> =
        all::<Element>(scene, ".pw-svg").into_iter().map(|s| (s.clone(), s.inner_html())).collect();
    let show = {
        let (scene, button) = (scene.clone(), button.clone());
        Rc::new(move |feed: &'static str| {
            let out = feed != "live";
            set_attr(&scene, "data-feed", Some(feed));
            set_attr(&button, "aria-pressed", Some(if out { "true" } else { "false" }));
            let word = button.get_attribute(if out { "data-restore" } else { "data-lose" }).unwrap_or_default();
            if let Some(symbol) = find::<Element>(&button, "svg") {
                button.set_text_content(Some(&word));
                let _ = button.insert_before(&symbol, button.first_child().as_ref());
                if let Some(path) = find::<Element>(&symbol, "path") {
                    set_attr(&path, "d", Some(if out { "M6 18L18 6" } else { "M7 7L17 17M7 17L17 7" }));
                }
            }
            let state = ["data-", feed].concat();
            for line in all::<Element>(&scene, ".pw-status li[data-live]") {
                line.set_text_content(line.get_attribute(&state).as_deref());
            }
            for (i, (sheet, at_first)) in live.iter().enumerate() {
                if !out {
                    sheet.set_inner_html(at_first);
                    continue;
                }
                let spare = format!("template[data-sheet=\"{i}\"][data-feed=\"{feed}\"]");
                let drawn = find::<HtmlTemplateElement>(&scene, &spare)
                    .and_then(|t| t.content().query_selector("svg").ok().flatten());
                if let Some(drawn) = drawn {
                    sheet.set_inner_html(&drawn.inner_html());
                }
            }
        })
    };
    let timer = Rc::new(Cell::new(None::<TimeoutHandle>));
    let scene = scene.clone();
    listen(&button, "click", false, move |_| {
        if let Some(waiting) = timer.take() {
            waiting.clear();
        }
        if scene.get_attribute("data-feed").as_deref() != Some("live") {
            return show("live");
        }
        show("lost");
        if motion_still() {
            return show("gen");
        }
        let show = show.clone();
        timer.set(set_timeout_with_handle(move || show("gen"), GEN_DELAY).ok());
    });
}

fn pin(scene: &Element) {
    let Some(track) = find::<HtmlElement>(scene, ".pw-track") else { return };
    let Some(view) = find::<Element>(scene, ".pw-view") else { return };
    let label = view.get_attribute("aria-label");
    let travel = {
        let (track, view) = (track.clone(), view.clone());
        move || f64::from(track.scroll_width() - view.client_width())
    };
    let read = {
        let (scene, travel) = (scene.clone(), travel.clone());
        Rc::new(move || {
            if scene.get_attribute("data-pin").as_deref() != Some("on") {
                return;
            }
            let rect = scene.get_bounding_client_rect();
            let p = (-rect.top() / (rect.height() - viewport_height()).max(1.0)).clamp(0.0, 1.0);
            let style = scene.unchecked_ref::<HtmlElement>();
            // The drawing is a technical sheet and runs left to right in every language.
            set_style(style, "--pw-x", Some(&[super::fixed(-p * travel().max(1.0), 2), "px".into()].concat()));
            set_style(style, "--pw-p", Some(&super::fixed(p, 4)));
        })
    };
    let measure = {
        let (scene, view, read) = (scene.clone(), view.clone(), read.clone());
        Rc::new(move || {
            let on = media(WIDE) && !motion_still();
            set_attr(&scene, "data-pin", Some(if on { "on" } else { "off" }));
            set_attr(&view, "tabindex", (!on).then_some("0"));
            set_attr(&view, "role", (!on).then_some("region"));
            set_attr(&view, "aria-label", label.as_deref().filter(|_| !on));
            if on {
                let style = scene.unchecked_ref::<HtmlElement>();
                let height = travel().max(0.0) + viewport_height();
                set_style(style, "--pw-h", Some(&crate::browser::dom::px(height)));
                let stage = view.client_height();
                if stage > 0 {
                    set_style(style, "--pw-stage-js", Some(&crate::browser::dom::px(f64::from(stage.max(380)))));
                }
                read();
            }
        })
    };
    measure();
    let again = measure.clone();
    on_media(WIDE, move || again());
    listen(&window(), "resize", false, move |_| measure());
    on_scroll(move || read());
}
