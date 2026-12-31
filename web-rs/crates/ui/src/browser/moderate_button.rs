//! `AdminModerateButton` on a page that is no post (`components/moderation/moderation-ui.tsx`): a space or a persona.
//! Pressed, it opens the dialog of the post menu's part. The server takes it from a site admin alone.

use leptos::task::spawn_local;
use web_sys::Element;

use super::lazy::{self, PostAsk};
use super::{post_menu, stay};

/// `button` says what it moderates in `data-admin-moderate`, `data-id` and `data-words`; a removed one leaves for `gone`.
pub fn open(button: &Element, kind: &'static str, gone: &'static str) {
    let id = button.get_attribute("data-admin-moderate").unwrap_or_default();
    let words = button.get_attribute("data-words").unwrap_or_default();
    let subject = post_menu::Subject { kind, id, removed: false };
    let done: Box<dyn Fn(&str)> = Box::new(move |action| {
        if action == "remove" {
            stay::go(&super::localized(gone));
        } else {
            let _ = leptos::prelude::window().location().reload();
        }
    });
    spawn_local(async move {
        let _ = lazy::post_ask(PostAsk::Moderate(subject, words, done)).await;
    });
}
