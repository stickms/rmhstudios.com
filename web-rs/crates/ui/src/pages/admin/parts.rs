//! Small pieces the queue and people pages share, over the desk's own.

use leptos::prelude::*;

use super::desk;
use crate::address::href;
use crate::link::localized;

/// An empty page at the size of a full one: a great nought, what would stand here and how it begins, over the ruled
/// places its rows will take.
pub(super) fn hollow(title: impl Into<String>, said: impl Into<String>, way: Option<AnyView>) -> AnyView {
    let (title, said) = (title.into(), said.into());
    view! {
        <div class="ad-none">
            <b class="ad-none__n" aria-hidden="true">"0"</b>
            <div class="ad-none__what">
                <p class="ad-none__title">{title}</p>
                {(!said.is_empty()).then(|| view! { <p class="dk-note">{said}</p> })}
                {way}
            </div>
            <i aria-hidden="true"></i>
            <i aria-hidden="true"></i>
            <i aria-hidden="true"></i>
        </div>
    }
    .into_any()
}

/// Tabs that keep the rest of the address: `(value, said)`, the first being the one left out of it.
pub(super) fn kept_tabs(
    label: impl Into<String>,
    path: &str,
    keep: &[(&str, &str)],
    name: &str,
    current: &str,
    of: Vec<(&'static str, String)>,
) -> AnyView {
    let label = label.into();
    let first = of.first().map(|t| t.0).unwrap_or_default();
    let links = of
        .into_iter()
        .map(|(value, said)| {
            let mut query: Vec<(&str, Option<&str>)> =
                keep.iter().map(|(n, v)| (*n, (!v.is_empty()).then_some(*v))).collect();
            query.push((name, (value != first).then_some(value)));
            let to = localized(&href(path, &query));
            view! { <a href=to aria-current=(value == current).then_some("page")>{said}</a> }
        })
        .collect_view();
    view! { <nav class="dk-tabs" aria-label=label>{links}</nav> }.into_any()
}

/// A button that opens a small form under itself: what a dialog asks in React.
pub(super) fn ask(label: impl Into<String>, danger: bool, form: impl IntoView + 'static) -> AnyView {
    let label = label.into();
    let class = if danger { "dk-btn dk-btn--danger" } else { "dk-btn" };
    view! {
        <details class="ad-ask">
            <summary class=class>{label}</summary>
            {form}
        </details>
    }
    .into_any()
}

/// A hidden field of a form.
pub(super) fn hidden(name: &'static str, value: impl Into<String>) -> impl IntoView {
    view! { <input type="hidden" name=name value=value.into() data-empty="" /> }
}

/// The send button of a form.
pub(super) fn send(label: impl Into<String>, danger: bool) -> impl IntoView {
    let class = if danger { "dk-btn dk-btn--danger" } else { "dk-btn dk-btn--primary" };
    view! { <button type="submit" class=class>{label.into()}</button> }
}

/// A link drawn as a button.
pub(super) fn to(href: String, label: impl Into<String>) -> AnyView {
    view! { <a class="dk-btn" href=localized(&href)>{label.into()}</a> }.into_any()
}

/// The way to the next page of a long list, and back to the first.
pub(super) fn more(
    path: &str,
    keep: &[(&str, &str)],
    next: Option<String>,
    past: bool,
    words: (&str, &str),
) -> AnyView {
    let query: Vec<(&str, Option<&str>)> = keep.iter().map(|(n, v)| (*n, (!v.is_empty()).then_some(*v))).collect();
    let first = past.then(|| to(href(path, &query), words.1));
    let next = next.map(|cursor| {
        let mut query = query.clone();
        query.push(("cursor", Some(cursor.as_str())));
        to(href(path, &query), words.0)
    });
    view! { <p class="dk-line">{first}{next}</p> }.into_any()
}

/// A name for a member who has no handle to show.
pub(super) fn handle(who: &desk::Who) -> String {
    who.handle
        .clone()
        .or_else(|| who.name.clone())
        .unwrap_or_else(|| who.id.clone().unwrap_or_default().chars().take(6).collect())
}
