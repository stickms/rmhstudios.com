//! What the home feed's rows (`ui/feed`) do that a card does not: the "Read more" cue, Enter on a focused row, and
//! pictures that fade in. Likes, the menu and the rest are `post.rs`'s.

use std::time::Duration;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlImageElement, KeyboardEvent};

use leptos::prelude::{document, set_timeout};

use super::dom::{all, find};
use super::listen;
use crate::i18n::use_t;

/// A picture that still has its small copy under it (`ui/feed/release.rs`).
const HELD: &str = ".feed-media__tile [aria-hidden='true'] ~ img:not([aria-hidden])";

/// What is done to each row under `roots`, once.
pub fn added(roots: &[Element]) {
    // Only a long post says it goes on. All are measured before any is written to, so they are laid out once.
    let bodies: Vec<Element> = roots.iter().flat_map(|root| all(root, ".lq-post p.line-clamp-5")).collect();
    let long: Vec<bool> = bodies.iter().map(|body| body.scroll_height() - body.client_height() > 1).collect();
    for (body, _) in bodies.iter().zip(long).filter(|(_, long)| *long) {
        if let Ok(cue) = document().create_element("span") {
            let _ = cue.set_attribute("class", "lq-post__more-text");
            cue.set_text_content(Some(use_t("feed").s("read-more", "Read more")));
            let _ = body.after_with_node_1(&cue);
        }
    }
    for img in roots.iter().flat_map(|root| all::<HtmlImageElement>(root, HELD)) {
        if img.complete() && img.natural_width() > 0 {
            bare(&img);
        }
    }
}

pub fn attach() {
    if let Some(page) = document().document_element() {
        added(&[page]);
    }
    listen(&document(), "load", true, |event| {
        if let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            && img.matches(HELD).unwrap_or(false)
        {
            // Not before the picture has faded in over it (`lib/media-reveal.ts`).
            set_timeout(move || bare(&img), Duration::from_millis(400));
        }
    });
    listen(&document(), "keydown", false, |event| {
        if event.dyn_ref::<KeyboardEvent>().is_none_or(|key| key.key() != "Enter") {
            return;
        }
        let Some(row) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if row.matches("article[data-feed-post]").unwrap_or(false)
            && let Some(link) = find::<HtmlElement>(&row, "a.lq-post__hit, a.lq-release__pool")
        {
            event.prevent_default();
            link.click();
        }
    });
}

/// The picture is in: what held its place goes.
fn bare(img: &Element) {
    let Some(holder) = img.parent_element() else { return };
    for held in all::<Element>(&holder, "[aria-hidden='true']") {
        held.remove();
    }
}
