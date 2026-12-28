//! The cookie notice's buttons (`components/site/CookieConsent.tsx`); the server draws it (`shell/cookie.rs`). Its
//! choice is `rmh-cookie-consent` in storage, told to the page by the `rmh:cookie-consent` event.

use leptos::prelude::*;
use web_sys::{CustomEvent, CustomEventInit};

use super::{dom, storage};

const KEY: &str = "rmh-cookie-consent";
pub const EVENT: &str = "rmh:cookie-consent";

/// Whether this browser has chosen.
pub fn answered() -> bool {
    matches!(storage::read(KEY).as_deref(), Some("all" | "essential"))
}

pub fn attach() {
    let Some(notice) = document().query_selector("[data-floating=\"cookie\"]").ok().flatten() else { return };
    if answered() {
        notice.remove();
        return;
    }
    let pressed = notice.clone();
    let listener = dom::on(&notice, "click", move |event| {
        let choice = match dom::act(&event).as_deref() {
            Some("all") => "all",
            Some("essential") => "essential",
            _ => return,
        };
        storage::write(KEY, choice);
        pressed.remove();
        // Nothing is told when storage kept nothing.
        if answered() {
            let init = CustomEventInit::new();
            init.set_detail(&choice.into());
            if let Ok(event) = CustomEvent::new_with_event_init_dict(EVENT, &init) {
                let _ = window().dispatch_event(&event);
            }
        }
    });
    // For as long as the page.
    std::mem::forget(listener);
}
