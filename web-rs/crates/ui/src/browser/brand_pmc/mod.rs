//! RMH PMC: behaviour on the server's markup (`pages/brand_pmc/`). A part of its own (`lazy.rs`).
//!
//! The server draws every page as the Still motion setting shows it, so nothing is hidden without this. Ports of
//! `components/rmh-pmc/shared.tsx` and `motion/`.

mod menu;
mod pointer;
mod reveal;
mod ring;
mod scroll;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlFormElement, HtmlImageElement, HtmlMediaElement};

use super::dom::{self, all, find};
use super::{field, listen, motion};

pub(super) fn attach() {
    let Ok(Some(root)) = document().query_selector(".rmhp-root") else { return };
    let still = motion::motion_still();
    let fine = motion::media("(pointer: fine)");
    menu::attach(&root, still);
    pictures(&root);
    footage(&root, still);
    form(&root);
    if fine {
        pointer::cursor(&root);
    }
    if still {
        for frame in all::<Element>(&root, ".ap") {
            let _ = frame.class_list().add_1("ap-open");
        }
    } else {
        // The ring first: the pictures on its faces have no shutter.
        ring::attach(&root);
        reveal::attach(&root);
        cards(&root);
        if fine {
            pointer::magnets(&root);
            pointer::preview(&root);
        }
    }
    scroll::attach(&root, still);
}

/// The next frame's time, in milliseconds.
async fn next_frame() -> f64 {
    let promise = js_sys::Promise::new(&mut |done, _| {
        let _ = window().request_animation_frame(&done);
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.ok().and_then(|time| time.as_f64()).unwrap_or_default()
}

/// Calls `run` once, when an animation ends.
fn finished(animation: &web_sys::Animation, run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(run);
    animation.set_onfinish(Some(run.unchecked_ref()));
}

/// A picture that is not there leaves the gunmetal behind it, never a broken element.
fn pictures(root: &Element) {
    fn lost(target: &Element) {
        let class = target.class_list();
        if class.contains("bgv-poster") {
            target.remove();
        } else if class.contains("bgv-video") {
            drop_video(target);
        } else if target.closest("figure.still").ok().flatten().is_some() {
            let Some(label) = target.get_attribute("alt") else { return };
            let Ok(fallback) = document().create_element("span") else { return };
            fallback.set_class_name("still-fallback");
            dom::set_attr(&fallback, "role", Some("img"));
            dom::set_attr(&fallback, "aria-label", Some(&label));
            let _ = target.replace_with_with_node_1(&fallback);
        }
    }
    listen(root, "error", true, |event: Event| {
        if let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
            lost(&target);
        }
    });
    // Those that failed before this was listening.
    for img in all::<HtmlImageElement>(root, "img.bgv-poster, figure.still img") {
        if img.complete() && img.natural_width() == 0 {
            lost(&img);
        }
    }
    for video in all::<Element>(root, "video.bgv-video") {
        let error = field(&video, "error");
        if !error.is_null() && !error.is_undefined() {
            drop_video(&video);
        }
    }
}

/// Only the poster is left, so the frame is named for it.
fn drop_video(video: &Element) {
    if let Some(frame) = video.closest(".bgv").ok().flatten() {
        dom::set_attr(&frame, "aria-label", frame.get_attribute("data-still-label").as_deref());
    }
    video.remove();
}

/// Footage plays while it is on screen; under Still there is none.
fn footage(root: &Element, still: bool) {
    for video in all::<HtmlMediaElement>(root, "video.bgv-video") {
        if still {
            drop_video(&video);
            continue;
        }
        video.set_muted(true);
        let Some(frame) = video.closest(".bgv").ok().flatten() else { continue };
        reveal::watch(&frame, move |shown| {
            if !shown {
                let _ = video.pause();
            } else if let Ok(playing) = video.play() {
                // A browser may refuse to start it; the poster stays then.
                leptos::task::spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(playing).await;
                });
            }
        });
    }
}

/// The inquiry form confirms and sends nothing (`handleInquirySubmit`).
fn form(root: &Element) {
    let Some(form) = find::<HtmlFormElement>(root, "#inquiry-form") else { return };
    let Some(status) = find::<HtmlElement>(root, "#form-success") else { return };
    let held = form.clone();
    listen(&form, "submit", false, move |event: Event| {
        event.prevent_default();
        if !held.report_validity() {
            return;
        }
        let _ = status.class_list().add_1("show");
        status.set_text_content(status.get_attribute("data-sent").as_deref());
        held.reset();
        if let Some(select) = find::<Element>(&held, "#inquiry-type") {
            let _ = js_sys::Reflect::set(&select, &"value".into(), &JsValue::from_str("General"));
        }
        dom::focus(&status);
    });
}

/// `UnitCard` once it may turn: a button over each card.
fn cards(root: &Element) {
    let cards = all::<Element>(root, "li.unit");
    for card in &cards {
        let Ok(button) = document().create_element("button") else { return };
        button.set_class_name("unit-flip");
        dom::set_attr(&button, "type", Some("button"));
        dom::set_attr(&button, "aria-pressed", Some("false"));
        dom::set_attr(&button, "aria-label", card.get_attribute("data-flip-label").as_deref());
        let (held, pressed) = (card.clone(), button.clone());
        listen(&button, "click", false, move |_| {
            let flipped = held.get_attribute("data-flipped").as_deref() != Some("true");
            let value = if flipped { "true" } else { "false" };
            dom::set_attr(&held, "data-flipped", Some(value));
            dom::set_attr(&pressed, "aria-pressed", Some(value));
        });
        let _ = card.append_child(&button);
        let _ = card.class_list().add_1("is-3d");
    }
    // The stacked faces became one cell each, so a unit named in the address has moved.
    if !cards.is_empty() {
        let hash = window().location().hash().unwrap_or_default();
        if let Some(target) = hash.strip_prefix('#').and_then(|id| document().get_element_by_id(id)) {
            target.scroll_into_view();
        }
    }
}
