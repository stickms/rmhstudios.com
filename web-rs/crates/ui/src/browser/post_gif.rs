//! A Tenor page's picture, asked for when its card is near, and what a GIF that does not load says
//! (`components/feed/GifEmbed.tsx`).

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlImageElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::dom::{all, build};
use super::{api, listen};
use crate::icons::{Icon, markup};

const PLACE: &str = "div[data-gif]";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    gif_url: Option<String>,
}

pub fn attach() {
    // Errors do not bubble: caught on the way down.
    listen(&document(), "error", true, |event| {
        let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(frame)) = img.closest(".feed-media__gif[data-failed]") {
            fail(&frame);
        }
    });
    if let Some(page) = document().document_element() {
        added(&page);
    }
}

pub fn added(root: &Element) {
    // One that failed before this part had arrived said so to nobody.
    for img in all::<HtmlImageElement>(root, ".feed-media__gif[data-failed] img") {
        if img.complete()
            && img.natural_width() == 0
            && !img.current_src().is_empty()
            && let Some(frame) = img.parent_element()
        {
            fail(&frame);
        }
    }
    let places = all::<Element>(root, PLACE);
    if places.is_empty() {
        return;
    }
    let near = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    observer.unobserve(&entry.target());
                    resolve(entry.target());
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(super::ahead::ROW);
    let Ok(observer) = IntersectionObserver::new_with_options(near.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for place in places {
        observer.observe(&place);
    }
}

fn resolve(place: Element) {
    let Some(page) = place.get_attribute("data-gif") else { return };
    spawn_local(async move {
        let url = String::from(js_sys::encode_uri_component(&page));
        let found = api::get::<Found>(&["/api/oembed?url=", &url].concat()).await;
        let Some(source) = found.ok().and_then(|found| found.gif_url) else { return fail(&place) };
        let Some(link) = build(
            "<a target=\"_blank\" rel=\"noopener noreferrer\" \
             class=\"block rounded-site overflow-hidden feed-media__frame feed-media__gif arrive\">\
             <img decoding=\"async\" class=\"w-full max-h-72 object-contain\"></a>",
        ) else {
            return;
        };
        let _ = link.set_attribute("href", &page);
        if let Some(words) = place.get_attribute("data-failed") {
            let _ = link.set_attribute("data-failed", &words);
        }
        if let Some(img) = link.first_element_child() {
            let _ = img.set_attribute("alt", &place.get_attribute("data-alt").unwrap_or_default());
            let _ = img.set_attribute("src", &source);
        }
        let _ = place.replace_with_with_node_1(&link);
    });
}

fn fail(frame: &Element) {
    let html = [
        "<div class=\"overflow-hidden py-5 flex items-center justify-center gap-2 feed-media__frame feed-media__gif\">",
        &markup(Icon::ImageOff, "h-4 w-4 text-site-text-muted"),
        "<span class=\"text-xs text-site-text-muted\"></span></div>",
    ]
    .concat();
    let Some(said) = build(&html) else { return };
    if let Some(words) = said.last_element_child() {
        words.set_text_content(frame.get_attribute("data-failed").as_deref());
    }
    let _ = frame.replace_with_with_node_1(&said);
}
