//! Links between pages, as TanStack's `<Link>` draws them: the page they lead to marks them current.

use leptos::prelude::*;

/// The path being drawn, without its language (`/privacy` at `/es/privacy`).
#[derive(Clone, Copy)]
pub struct CurrentPath(pub &'static str);

pub fn current_path() -> &'static str {
    expect_context::<CurrentPath>().0
}

/// Whether `path` is `href` or a page under it. `/` is only itself.
pub fn is_within(path: &str, href: &str) -> bool {
    path == href || (href != "/" && path.strip_prefix(href).is_some_and(|rest| rest.starts_with('/')))
}

/// What a link to `to` says of itself on the page being drawn: its class, and `active` for `data-status` when it leads
/// to this page or one above it.
pub fn link_state(to: &str, class: &'static str) -> (String, Option<&'static str>) {
    match (is_within(current_path(), to), class) {
        (false, class) => (class.to_owned(), None),
        (true, "") => ("active".to_owned(), Some("active")),
        (true, class) => (format!("{class} active"), Some("active")),
    }
}

#[component]
pub fn Link(to: &'static str, #[prop(default = "")] class: &'static str, children: Children) -> impl IntoView {
    let (class, status) = link_state(to, class);
    view! {
        <a class=class href=localized(to) data-status=status aria-current=status.map(|_| "page")>
            {children()}
        </a>
    }
}

/// `to` in the address's language: a page that has a Spanish address links to Spanish pages where there is one.
pub fn localized(to: &'static str) -> String {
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
