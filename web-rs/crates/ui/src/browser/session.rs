//! Keeps a member signed in. The page already says who they are; asking `/api/auth/get-session` is what hands the browser
//! a fresh session cookie, so every page of a member's asks once it has loaded, and again when they come back to it
//! (`lib/session/live-session.ts`).

use std::cell::Cell;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use web_sys::StorageEvent;

use super::{api, visible};

/// The key Better Auth tells other tabs under that the session changed.
const BROADCAST: &str = "better-auth.message";
/// A tab the reader comes back to asks again only after this long.
const FRESH_MS: f64 = 5000.0;

thread_local!(static ASKED: Cell<f64> = const { Cell::new(0.0) });

#[derive(Deserialize)]
struct Session {
    user: SessionUser,
}

#[derive(Deserialize)]
struct SessionUser {
    id: String,
}

/// `member` is the one the page was drawn for.
pub fn keep(member: String) {
    let ask = move || {
        ASKED.set(js_sys::Date::now());
        let member = member.clone();
        leptos::task::spawn_local(async move {
            let Ok(session) = api::get::<Option<Session>>("/api/auth/get-session").await else {
                // No answer says nothing about who is signed in.
                return;
            };
            if session.map(|s| s.user.id) != Some(member) {
                // Signed out, or someone else now: this page is not theirs.
                let _ = window().location().reload();
            }
        });
    };
    ask();
    let again = {
        let ask = ask.clone();
        move || {
            if visible() && js_sys::Date::now() - ASKED.get() >= FRESH_MS {
                ask();
            }
        }
    };
    let online = again.clone();
    // The listeners last as long as the page.
    let _ = window_event_listener_untyped("visibilitychange", move |_| again());
    let _ = window_event_listener_untyped("online", move |_| online());
    let _ = window_event_listener_untyped("storage", move |event| {
        if event.unchecked_into::<StorageEvent>().key().as_deref() == Some(BROADCAST) {
            ask();
        }
    });
}
