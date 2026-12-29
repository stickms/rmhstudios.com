//! "Unlock for N coins" on a paid post (`PostLockedCard.tsx`). The server draws what takes the lock's place.

use leptos::prelude::{document, window};
use leptos::task::spawn_local;
use web_sys::Element;

use super::dom::{all, find, set_attr};
use super::post::prompt_sign_in;
use super::{api, member};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast;

pub fn press(button: &Element, id: String) {
    let t = use_t("feed");
    let sign_in = t.s("sign-in-to-unlock", "Sign in to unlock this post.");
    if member().is_none() {
        prompt_sign_in(sign_in);
        return;
    }
    // Disabled while it is paid for: a second press buys nothing.
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(button, "disabled", Some(""));
    let label = button.inner_html();
    button.set_inner_html(&markup(Icon::LoaderCircle, "h-4 w-4 animate-spin"));
    let button = button.clone();
    spawn_local(async move {
        let url = ["/api/rmharks/", &id, "/unlock"].concat();
        match api::send::<serde::de::IgnoredAny>("POST", &url, &()).await {
            Ok(_) => {
                show(&id).await;
                toast::success(use_t("feed").s("unlocked", "Unlocked!"));
                return;
            }
            Err(error) if error.status == 401 => prompt_sign_in(sign_in),
            Err(error) => {
                _ = toast::error(match error.message.as_deref() {
                    Some("Not enough coins") => use_t("errors").s("coinsNotEnough", "Not enough coins").into(),
                    Some(said) if !said.is_empty() => said.to_owned(),
                    _ => use_t("feed").s("could-not-unlock", "Could not unlock").into(),
                })
            }
        }
        button.set_inner_html(&label);
        set_attr(&button, "disabled", None);
    });
}

/// Puts the paid-for post in the place of every lock of it on the page.
async fn show(id: &str) {
    let Some(page) = document().document_element() else { return };
    for card in all::<Element>(&page, super::post::CARD) {
        if card.get_attribute("data-post").as_deref() != Some(id) {
            continue;
        }
        let Some(lock) = find::<Element>(&card, "[data-locked]") else { continue };
        let focal = if card.has_attribute("data-focal") { "&focal=1" } else { "" };
        let path = ["/api/rs/post-unlocked?id=", id, focal].concat();
        let Ok(html) = api::part(&path).await else {
            // Paid for, and only the whole page can draw it (an app, a ballot).
            let _ = window().location().reload();
            return;
        };
        let Some(rows) = lock.parent_element() else { continue };
        let _ = lock.insert_adjacent_html("afterend", &html);
        lock.remove();
        super::post_page::rows_added(&rows);
    }
}
