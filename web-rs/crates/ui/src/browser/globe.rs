//! What a member's page adds to the planet, which `lib/planet` runs (docs/design/navigation.md): the bar's Search opens
//! the command palette and its Sign out signs out, and the moon and the Inbox say what is unread.

use leptos::prelude::*;
use leptos::reactive::owner::Owner;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, MouseEvent};

use super::dom::{all, find};
use super::{inbox, listen, member};
use crate::i18n::use_t;
use crate::islands::sign_out;

pub fn attach() {
    let Some(root) = document().query_selector(".globe-nav").ok().flatten() else { return };
    listen(&root, "click", false, clicked);
    if member().is_some() {
        unread(root);
    }
}

fn clicked(event: Event) {
    let item = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest(".globe-nav__bar-item").ok()?);
    let Some(item) = item else { return };
    if item.has_attribute("data-sign-out") {
        sign_out::begin(None);
    } else if item.has_attribute("data-palette") {
        let click = event.unchecked_ref::<MouseEvent>();
        if !(click.ctrl_key() || click.meta_key() || click.shift_key() || click.alt_key()) {
            event.prevent_default();
            super::palette();
        }
    }
}

/// The dot on the moon and the count on the Inbox pin, while there is something unread.
fn unread(root: Element) {
    let count = inbox::unread();
    let owner = Owner::new();
    owner.with(|| {
        Effect::new(move |_| {
            let n = count.get();
            for old in all::<Element>(&root, ".globe-nav__dot, .globe-nav__count") {
                old.remove();
            }
            if n == 0 {
                return;
            }
            let said = use_t("feed").count("shell-unread-count", "{{count}} unread", "{{count}} unread", n);
            let span = |class: &str, text: Option<&str>| {
                let el = document().create_element("span").ok()?;
                el.set_class_name(class);
                el.set_text_content(text);
                Some(el)
            };
            let Some(dot) = span("globe-nav__dot", None) else { return };
            if let Some(words) = span("sr-only", Some(&said)) {
                let _ = dot.append_child(&words);
            }
            // Before the fallback link, as React orders the dock.
            if let Some(peek) = find::<Element>(&root, ".globe-nav__peek") {
                let _ = peek.after_with_node_1(&dot);
            }
            let inbox = find::<Element>(&root, ".globe-nav__pin[data-place='/messages']");
            let Some((pin, badge)) = inbox.zip(span("globe-nav__count", None)) else { return };
            let shown = if n > 99 { "99+".to_owned() } else { n.to_string() };
            if let Some(figure) = span("", Some(&shown)) {
                let _ = figure.remove_attribute("class");
                let _ = figure.set_attribute("aria-hidden", "true");
                let _ = badge.append_child(&figure);
            }
            if let Some(words) = span("sr-only", Some(&said)) {
                let _ = badge.append_child(&words);
            }
            let _ = pin.append_child(&badge);
        });
    });
    // It lasts as long as the page.
    std::mem::forget(owner);
}
