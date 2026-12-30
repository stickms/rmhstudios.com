//! The restaurant's frame around every page (`Layout.tsx`, `Chrome.tsx`, `shared.tsx`).

use leptos::prelude::*;
use site_ui::Address;

/// The page inside the chrome: skip link, nav, menu, splash, `<main>`, footer. Owned by the shell's author.
pub fn framed(address: &Address, content: impl IntoView + 'static) -> AnyView {
    let _ = address;
    view! { <div class="rr-root" data-rr-tier="still"><main id="main">{content}</main></div> }.into_any()
}

/// Kronor as the reader's locale writes them (`useKronor`). Owned by the shell's author.
pub fn kronor(amount: i64) -> String {
    format!("SEK {amount}")
}
