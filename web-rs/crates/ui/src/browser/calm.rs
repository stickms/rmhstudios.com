//! Waiting for the page (`components/shell/calm.ts`): a move begun while a page is still loading shows its first frames,
//! stands still and jumps on. So it is held at its first frame until frames come steadily.

use std::cell::RefCell;

use leptos::prelude::*;
use web_sys::{Animation, AnimationPlayState};

/// Frames in a row that must come on time.
const STEADY: u32 = 3;
/// A frame on time, ms: up to two at 60Hz.
const ON_TIME: f64 = 36.0;
/// The longest wait, ms: on a machine that is never steady the move is made anyway.
const LIMIT: f64 = 900.0;

#[derive(Default)]
struct Waiting {
    moves: Vec<Box<dyn FnOnce()>>,
    began: f64,
    last: f64,
    steady: u32,
}

thread_local!(static WAITING: RefCell<Waiting> = RefCell::default());

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/// A turn between pages is still running.
fn turning() -> bool {
    // A browser without the selector has no turn to wait for.
    document().document_element().is_some_and(|html| html.matches(":active-view-transition").unwrap_or(false))
}

fn look() {
    let now = now();
    let ready = WAITING.with_borrow_mut(|w| {
        w.steady = if w.last > 0.0 && now - w.last <= ON_TIME && !turning() { w.steady + 1 } else { 0 };
        w.last = now;
        (w.steady >= STEADY || now - w.began >= LIMIT).then(|| std::mem::take(&mut w.moves))
    });
    match ready {
        Some(moves) => moves.into_iter().for_each(|go| go()),
        None => request_animation_frame(look),
    }
}

/// Runs `go` once the page has settled, with everything else that waits, in one frame.
pub fn when_calm(go: impl FnOnce() + 'static) {
    let first = WAITING.with_borrow_mut(|w| {
        let first = w.moves.is_empty();
        if first {
            (w.began, w.last, w.steady) = (now(), 0.0, 0);
        }
        w.moves.push(Box::new(go));
        first
    });
    if first {
        request_animation_frame(look);
    }
}

/// Holds a move at its first frame until the page has settled. One cancelled or landed meanwhile stays so.
pub fn hold_until_calm(animation: &Animation) {
    let _ = animation.pause();
    let animation = animation.clone();
    when_calm(move || {
        if animation.play_state() == AnimationPlayState::Paused {
            let _ = animation.play();
        }
    });
}
