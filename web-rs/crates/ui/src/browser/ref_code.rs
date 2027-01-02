//! `/ref/:code`: saves a valid invite code under `rmh-ref` and redirects to `/` (signed in) or `/login`
//! (`app/routes/ref.$code.tsx`).

use leptos::prelude::*;

use super::{stay, storage};

const CODE_KEY: &str = "rmh-ref";

fn valid_code(code: &str) -> bool {
    (4..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-ref-code]") else { return };
    if let Some(code) = root.get_attribute("data-ref-code").filter(|c| valid_code(c)) {
        storage::write(CODE_KEY, &code.to_ascii_lowercase());
    }
    let signed_in = root.has_attribute("data-ref-signed-in");
    stay::go(if signed_in { "/" } else { "/login?callbackURL=%2F" });
}
