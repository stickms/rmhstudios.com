//! The clock, ids and the pointer: what the TypeScript asks the browser for in the middle of an action. A test sets
//! them.

use std::cell::Cell;

thread_local! {
    static NOW: Cell<Option<f64>> = const { Cell::new(None) };
    static IDS: Cell<u32> = const { Cell::new(0) };
    /// Since when a pointer is held.
    static HELD: Cell<Option<f64>> = const { Cell::new(None) };
    static RELEASES: Cell<u64> = const { Cell::new(0) };
}

/// `Date.now()`.
pub fn now() -> f64 {
    if let Some(now) = NOW.get() {
        return now;
    }
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    return 0.0;
}

/// For a test: the time is this until it is set again.
pub fn set_now(now: f64) {
    NOW.set(Some(now));
}

/// `crypto.randomUUID()`. In a test, `id-1`, `id-2`, …
pub fn new_id() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(id) = crate::audio::random_uuid() {
        return id;
    }
    let n = IDS.get() + 1;
    IDS.set(n);
    format!("id-{n}")
}

/// For a test: the next id is `id-{after + 1}`.
pub fn set_ids(after: u32) {
    IDS.set(after);
}

pub fn ids() -> u32 {
    IDS.get()
}

/// A held pointer is one gesture however long it pauses. The browser side calls these; no message is needed.
pub fn pointer_down() {
    if HELD.get().is_none() {
        HELD.set(Some(now()));
    }
}

pub fn pointer_up() {
    HELD.set(None);
    RELEASES.set(RELEASES.get() + 1);
}

pub(crate) fn held_since() -> Option<f64> {
    HELD.get()
}

/// How many gestures have ended.
pub(crate) fn releases() -> u64 {
    RELEASES.get()
}
