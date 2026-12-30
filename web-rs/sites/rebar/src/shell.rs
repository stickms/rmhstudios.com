//! The restaurant's frame around every page (`Layout.tsx`, `Chrome.tsx`, `shared.tsx`).

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::Locale;

use crate::data::{hours, intl};

/// The page inside the chrome: skip link, nav, menu, splash, `<main>`, footer. Owned by the shell's author.
pub fn framed(address: &Address, content: impl IntoView + 'static) -> AnyView {
    let _ = address;
    view! { <div class="rr-root" data-rr-tier="still"><main id="main">{content}</main></div> }.into_any()
}

/// Kronor as the reader's locale writes them (`useKronor`).
pub fn kronor(amount: i64) -> String {
    intl::kronor(Locale::current().code, amount)
}

/// A number with at most one decimal, as the reader's locale writes it.
pub fn one_decimal(value: f64) -> String {
    intl::one_decimal(Locale::current().code, value)
}

/// "Wednesday 18 March" for a date, in the reader's language (British order for English).
pub fn day_name(date: hours::Ymd) -> String {
    intl::day_name(Locale::current().code, hours::day_of_week(date), date.d, date.m)
}

/// The instant the page is drawn at, in milliseconds since the epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}
