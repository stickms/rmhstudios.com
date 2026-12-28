//! What the shell lays over every page (`components/site/SiteOverlays.tsx`, and the small ones of `ShellMounts.tsx`):
//! each opens only when its own condition holds, and none does anything before the browser is idle.

mod announcement;
mod delight;
mod language;
mod notice;
mod playing;
mod promo;
mod shortcuts;
mod welcome;
mod whats_new;

use std::cell::Cell;

use leptos::prelude::*;

use super::{cookie, storage};

const LANG_KEY: &str = "rmh-lang-picked-v1";
const LANG_PICKED: &str = "rmh:lang-picked";
const WELCOME_KEY: &str = "rmh-welcome-seen-v1";

thread_local! {
    /// The announcement and What's new never share the screen.
    static ANNOUNCING: Cell<bool> = const { Cell::new(false) };
    static WHATS_NEW: Cell<bool> = const { Cell::new(false) };
}

pub fn attach() {
    let member = super::member().is_some();
    shortcuts::start(member);
    language::start();
    welcome::start(member);
    whats_new::start(member);
    announcement::start(member);
    promo::start(member);
    notice::start(member);
    delight::start(member);
    playing::start(member);
    // The listeners last as long as the page.
    let _ = window_event_listener_untyped(cookie::EVENT, move |_| {
        language::open();
        whats_new::check(member);
        announcement::check();
    });
    let _ = window_event_listener_untyped(LANG_PICKED, move |_| {
        welcome::start(member);
        announcement::check();
    });
}

/// `path` at this document's own language address, where it has one.
fn localized(path: &str) -> String {
    let code = crate::browser::page_locale().code;
    let here = window().location().pathname().unwrap_or_default();
    let prefixed =
        here.strip_prefix('/').and_then(|p| p.strip_prefix(code)).is_some_and(|p| p.is_empty() || p.starts_with('/'));
    if prefixed && crate::i18n::is_localized(path) { crate::i18n::with_locale(code, path) } else { path.to_owned() }
}

fn seen(key: &str) -> bool {
    storage::read(key).is_some_and(|v| !v.is_empty())
}
