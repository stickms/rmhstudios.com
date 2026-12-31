//! What the shell lays over every page (`components/site/SiteOverlays.tsx`, and the small ones of `ShellMounts.tsx`):
//! each opens only when its own condition holds, and none does anything before the browser is idle.

mod announcement;
mod delight;
mod discussion;
pub use discussion::row as comment_row;
pub(super) mod language;
mod notice;
mod playing;
mod promo;
mod shortcuts;
mod welcome;
mod whats_new;

use std::cell::Cell;

use leptos::prelude::*;

use super::{cookie, localized, storage};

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
    crate::browser::appearance::follow_device();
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
    let _ = window_event_listener_untyped("rmh:whats-new", |_| whats_new::reopen());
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

fn seen(key: &str) -> bool {
    storage::read(key).is_some_and(|v| !v.is_empty())
}
