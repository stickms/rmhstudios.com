//! Shake to report, on phones (`components/access/AccessMount.tsx`). No Rust page is a game, where React leaves it off.

use std::cell::RefCell;

use leptos::prelude::*;
use serde_json::Value;

use super::{field, lazy, storage};
use crate::calc::upkeep::Shake;

pub fn attach() {
    let wanted = storage::read_json::<Value>("rmh-access").is_none_or(|prefs| prefs["shake"] != false);
    if !wanted || !super::motion::media("(pointer: coarse) and (hover: none)") {
        return;
    }
    let kind = field(&window(), "DeviceMotionEvent");
    // Where the system asks, settings asked for it and left a note.
    let gated = !kind.is_undefined() && field(&kind, "requestPermission").is_function();
    if kind.is_undefined() || (gated && storage::read("rmh-shake-ok").as_deref() != Some("1")) {
        return;
    }
    let shake = RefCell::new(Shake::default());
    // The listener lasts as long as the page.
    let _ = window_event_listener_untyped("devicemotion", move |event| {
        let mut push = field(&event, "acceleration");
        if push.is_null() || push.is_undefined() {
            push = field(&event, "accelerationIncludingGravity");
        }
        let axis = |name: &str| if push.is_object() { field(&push, name).as_f64().unwrap_or(0.0) } else { 0.0 };
        let now = field(&event, "timeStamp").as_f64().unwrap_or(0.0);
        if shake.borrow_mut().feed(axis("x"), axis("y"), now) {
            super::fetch(lazy::feedback());
        }
    });
}
