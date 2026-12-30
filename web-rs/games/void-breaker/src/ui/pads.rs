//! The fingers on the touch controls. The kit hears one held button at a time; a game of two thumbs hears its own.

use std::cell::RefCell;

#[derive(Default)]
struct Pads {
    held: Vec<(i32, String)>,
    /// Pressed since the last step: a tap between two frames is not lost.
    tapped: Vec<String>,
}

thread_local! {
    static PADS: RefCell<Pads> = RefCell::default();
}

pub fn down(finger: i32, pad: &str) {
    PADS.with_borrow_mut(|pads| {
        pads.held.push((finger, pad.to_owned()));
        pads.tapped.push(pad.to_owned());
    });
}

pub fn up(finger: i32) {
    PADS.with_borrow_mut(|pads| pads.held.retain(|(had, _)| *had != finger));
}

pub fn clear() {
    PADS.with_borrow_mut(|pads| *pads = Pads::default());
}

/// Whether a pad is held, or was tapped since [`used`].
pub fn holds(pad: &str) -> bool {
    PADS.with_borrow(|pads| {
        pads.held.iter().any(|(_, had)| had == pad) || pads.tapped.iter().any(|had| had == pad)
    })
}

/// A step has seen the taps.
pub fn used() {
    PADS.with_borrow_mut(|pads| pads.tapped.clear());
}
