//! Links between pages, as TanStack's `<Link>` draws them: the page they lead to marks them current.

use std::borrow::Cow;
use std::sync::Arc;

use leptos::prelude::*;

use crate::address::Address;

/// The path being drawn, without its language (`/privacy` at `/es/privacy`).
pub fn current_path() -> Arc<str> {
    expect_context::<StoredValue<Address>>().with_value(|address| address.path.clone())
}

/// Whether `path` is `href` or a page under it. `/` is only itself.
pub fn is_within(path: &str, href: &str) -> bool {
    path == href || (href != "/" && path.strip_prefix(href).is_some_and(|rest| rest.starts_with('/')))
}

/// What a link to `to` says of itself on the page being drawn: its class, and `active` for `data-status` when it leads
/// to this page or one above it. A link with a query is current only where every part of it holds.
pub fn link_state(to: &str, class: &'static str) -> (String, Option<&'static str>) {
    let (path, query) = to.split_once('?').map_or((to, None), |(path, query)| (path, Some(query)));
    let current = expect_context::<StoredValue<Address>>().with_value(|address| {
        is_within(&address.path, path)
            && query.is_none_or(|query| {
                let wanted = Address::matched("/", "/", Some(query)).unwrap_or_default();
                wanted.holds_in(address)
            })
    });
    match (current, class) {
        (false, class) => (class.to_owned(), None),
        (true, "") => ("active".to_owned(), Some("active")),
        (true, class) => (format!("{class} active"), Some("active")),
    }
}

#[component]
pub fn Link(
    #[prop(into)] to: Cow<'static, str>,
    #[prop(default = "")] class: &'static str,
    children: Children,
) -> impl IntoView {
    let (class, status) = link_state(&to, class);
    view! {
        <a class=class href=localized(&to) data-status=status aria-current=status.map(|_| "page")>
            {children()}
        </a>
    }
}

/// `to` in the address's language: a page that has a Spanish address links to Spanish pages where there is one.
pub fn localized(to: &str) -> String {
    match use_context::<AddressLocale>() {
        Some(AddressLocale(code)) if crate::pages::is_localized(to) => crate::pages::with_locale(code, to),
        _ => to.to_owned(),
    }
}

/// The language the page's address names (`es` at `/es/privacy`); not provided at an address that names none.
#[derive(Clone, Copy)]
pub struct AddressLocale(pub &'static str);

#[cfg(test)]
mod tests {
    use super::is_within;

    #[test]
    fn a_link_is_current_on_its_page_and_the_pages_under_it() {
        assert!(is_within("/", "/") && is_within("/games", "/games") && is_within("/games/altair", "/games"));
        assert!(
            !is_within("/games", "/") && !is_within("/gameshow", "/games") && !is_within("/games", "/games/altair")
        );
    }
}
