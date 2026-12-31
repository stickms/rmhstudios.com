//! Ids for chart rows and notes (`uuid.ts`).

use std::cell::{Cell, RefCell};

type Source = Box<dyn FnMut(&mut [u8])>;

thread_local! {
    static SOURCE: RefCell<Option<Source>> = const { RefCell::new(None) };
    static STATE: Cell<i32> = const { Cell::new(0) };
}

/// Where the random bytes come from, for a test. None puts `crypto.getRandomValues` back.
pub fn set_random_source(source: Option<Source>) {
    SOURCE.with(|held| *held.borrow_mut() = source);
}

fn random_bytes(out: &mut [u8]) {
    let done = SOURCE.with(|held| held.borrow_mut().as_mut().map(|source| source(out)).is_some());
    if done {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    if web_sys::window().and_then(|w| w.crypto().ok()).is_some_and(|c| c.get_random_values_with_u8_array(out).is_ok()) {
        return;
    }
    // Ids are row keys, not secrets.
    STATE.with(|state| {
        let mut seed = state.get();
        if seed == 0 {
            #[cfg(target_arch = "wasm32")]
            let now = js_sys::Date::now() as i64;
            #[cfg(not(target_arch = "wasm32"))]
            let now = std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as i64);
            seed = now as i32;
        }
        for byte in out {
            *byte = (kit::js::mulberry32(&mut seed) * 256.0) as u8;
        }
        state.set(seed);
    });
}

fn hex(bytes: &[u8], out: &mut String) {
    for byte in bytes {
        for digit in [byte >> 4, byte & 15] {
            out.extend(char::from_digit(u32::from(digit), 16));
        }
    }
}

/// `uuidv7(now)`, `now` being milliseconds since 1970 (`cx.clock`).
pub fn uuidv7(now: f64) -> String {
    let mut bytes = [0u8; 16];
    random_bytes(&mut bytes);
    let ms = now.floor().max(0.0) as u64;
    bytes[..6].copy_from_slice(&ms.to_be_bytes()[2..]);
    bytes[6] = (bytes[6] & 0x0f) | 0x70;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut out = String::new();
    for (i, part) in [&bytes[..4], &bytes[4..6], &bytes[6..8], &bytes[8..10], &bytes[10..]].into_iter().enumerate() {
        if i > 0 {
            out.push('-');
        }
        hex(part, &mut out);
    }
    out
}

/// A note id: short, not a UUID.
pub fn new_note_id() -> String {
    let mut bytes = [0u8; 8];
    random_bytes(&mut bytes);
    let mut out = String::from("n");
    hex(&bytes, &mut out);
    out
}
