//! A picture that did not load gives way to the default avatar, or to the name's initials (`data-initials`). One
//! listener for every face on the page, islands' included.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlImageElement};

use crate::avatar::DEFAULT_AVATAR;

const FACES: &str = "img[data-slot='avatar']";

pub fn attach() {
    // `error` does not bubble, so it is caught on the way down. The listener lasts as long as the page.
    super::listen(&document(), "error", true, |event| {
        if let Some(target) = event.target() {
            replace(target.unchecked_into());
        }
    });
    // Those that failed before this ran.
    let Ok(faces) = document().query_selector_all(FACES) else { return };
    for i in 0..faces.length() {
        let Some(img) = faces.item(i).map(JsCast::unchecked_into::<HtmlImageElement>) else { continue };
        if img.complete() && img.natural_width() == 0 {
            replace(img.unchecked_into());
        }
    }
}

fn replace(img: Element) {
    if !img.matches(FACES).unwrap_or(false) {
        return;
    }
    if let Some(letters) = img.get_attribute("data-initials") {
        // The image stays, hidden: an island may still hold it.
        let _ = img.remove_attribute("data-initials");
        let Ok(span) = document().create_element("span") else { return };
        let _ = span.set_attribute("data-slot", "avatar");
        let _ = span.set_attribute("aria-hidden", "true");
        span.set_class_name("lq-initials");
        let size = img.get_attribute("height").and_then(|h| h.parse::<u32>().ok()).unwrap_or(32);
        let size = if img.has_attribute("srcset") { size / 2 } else { size };
        let font = (size * 38 + 50) / 100;
        let style = img.get_attribute("style").unwrap_or_default();
        let _ = span.set_attribute("style", &[&style, ";font-size:", &font.to_string(), "px"].concat());
        span.set_text_content(Some(&letters));
        let _ = img.before_with_node_1(&span);
        let _ = img.set_attribute("hidden", "");
        return;
    }
    if img.get_attribute("src").as_deref() != Some(DEFAULT_AVATAR) {
        // A proxied picture names twice the slot's size; the default is drawn at the slot's own, on no ground.
        if img.remove_attribute("srcset").is_ok() && img.has_attribute("sizes") {
            for side in ["width", "height"] {
                if let Some(size) = img.get_attribute(side).and_then(|s| s.parse::<u32>().ok()) {
                    let _ = img.set_attribute(side, &(size / 2).to_string());
                }
            }
            let _ = img.class_list().remove_1("bg-site-bg-subtle");
        }
        let _ = img.remove_attribute("sizes");
        let _ = img.set_attribute("src", DEFAULT_AVATAR);
    }
}
