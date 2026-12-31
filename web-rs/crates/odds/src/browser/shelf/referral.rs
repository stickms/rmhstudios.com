//! `/ref/$code`: keep a well-formed code (the claim reads it once there is a session) and send the visitor on.

use leptos::prelude::*;
use site_ui::browser::storage;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-odds-ref]") else { return };
    let code = root.get_attribute("data-odds-ref").unwrap_or_default();
    if (4..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        storage::write("rmh-ref", &code.to_ascii_lowercase());
    }
    // A member cannot be referred: home.
    let to = if root.has_attribute("data-member") { "/" } else { "/login?callbackURL=%2F" };
    let _ = window().location().replace(to);
}
