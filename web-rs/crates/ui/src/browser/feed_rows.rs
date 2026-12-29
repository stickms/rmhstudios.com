//! What the home feed's rows (`ui/feed`) do that a card does not: the "Read more" cue, Enter on a focused row, and
//! pictures that fade in. Likes, the menu and the rest are `post.rs`'s.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlImageElement, KeyboardEvent};

use leptos::prelude::document;

use super::dom::{all, find};
use super::listen;
use crate::i18n::use_t;

const WAITING: &str = ".feed-media__tile img.opacity-0";

/// What is done to each row under `root`, once.
pub fn added(root: &Element) {
    // Only a long post says it goes on: measured once the text is laid out.
    for body in all::<Element>(root, ".lq-post p.line-clamp-5") {
        if body.scroll_height() - body.client_height() > 1
            && let Ok(cue) = document().create_element("span")
        {
            let _ = cue.set_attribute("class", "lq-post__more-text");
            cue.set_text_content(Some(use_t("feed").s("read-more", "Read more")));
            let _ = body.after_with_node_1(&cue);
        }
    }
    for img in all::<HtmlImageElement>(root, WAITING) {
        if img.complete() && img.natural_width() > 0 {
            show(&img);
        }
    }
}

pub fn attach() {
    if let Some(page) = document().document_element() {
        added(&page);
    }
    listen(&document(), "load", true, |event| {
        if let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            && img.matches(WAITING).unwrap_or(false)
        {
            show(&img);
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
fn show(img: &Element) {
    let _ = img.class_list().remove_1("opacity-0");
    let _ = img.class_list().add_1("opacity-100");
    let Some(holder) = img.parent_element() else { return };
    for held in all::<Element>(&holder, "[aria-hidden='true']") {
        held.remove();
    }
}
