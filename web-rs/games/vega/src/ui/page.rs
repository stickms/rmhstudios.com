//! What of the browser the kit has no word for: which pointer pressed and where, what has the keyboard, the Still motion
//! setting and the music. Outside the browser a test says what the pointer did.

use std::cell::Cell;

use crate::engine::data::{CELL, COLS, HEIGHT, ROWS, WIDTH};
use crate::engine::grid::Cell as Bench;

/// The last thing a finger or the mouse did.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    /// From the board's left and top edge, as parts of its width and height.
    pub x: f64,
    pub y: f64,
    pub mouse: bool,
    pub button: i16,
}

impl Pointer {
    /// The bench or corridor cell under it. None off the board.
    pub fn cell(&self) -> Option<Bench> {
        let (x, y) = (self.x * WIDTH, self.y * HEIGHT);
        if !(0.0..WIDTH).contains(&x) || !(0.0..HEIGHT).contains(&y) {
            return None;
        }
        Some((((x / CELL) as i32).min(COLS - 1), ((y / CELL) as i32).min(ROWS - 1)))
    }

    /// In the middle of a cell, for a test.
    pub fn over(cx: i32, cy: i32, mouse: bool) -> Self {
        Self { x: (f64::from(cx) + 0.5) * CELL / WIDTH, y: (f64::from(cy) + 0.5) * CELL / HEIGHT, mouse, button: 0 }
    }
}

thread_local! {
    static POINTER: Cell<Option<Pointer>> = const { Cell::new(None) };
    static FOCUSED: Cell<bool> = const { Cell::new(false) };
}

pub fn pointer() -> Option<Pointer> {
    POINTER.get()
}

pub fn point(at: Option<Pointer>) {
    POINTER.set(at);
}

/// Whether the board has taken the keyboard since this was last asked.
pub fn focused_board() -> bool {
    FOCUSED.replace(false)
}

#[cfg(target_arch = "wasm32")]
pub use inside::*;
#[cfg(not(target_arch = "wasm32"))]
pub use outside::*;

#[cfg(not(target_arch = "wasm32"))]
mod outside {
    pub fn listen() {}

    pub fn on_control() -> bool {
        false
    }

    pub fn still() -> bool {
        false
    }

    /// Nothing plays in a test.
    #[derive(Default)]
    pub struct Music {
        _silent: (),
    }

    impl Music {
        pub fn start(&mut self, _muted: bool) {}
        pub fn set(&mut self, _muted: bool) {}
    }
}

#[cfg(target_arch = "wasm32")]
mod inside {
    use std::cell::Cell;
    use std::rc::Rc;

    use kit::browser::{document, wasm_bindgen, web_sys, window};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::{AddEventListenerOptions, Element, Event, HtmlAudioElement, PointerEvent};

    use super::{FOCUSED, POINTER, Pointer};

    const TRACKS: u8 = 4;
    const VOLUME: f64 = 0.18;

    fn board() -> Option<Element> {
        document().query_selector("canvas[data-canvas][data-board]").ok().flatten()
    }

    /// Heard on the way down, before the kit sends what a press means.
    fn capture(kind: &str, heard: impl FnMut(Event) + 'static) {
        let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
        let options = AddEventListenerOptions::new();
        options.set_capture(true);
        options.set_passive(true);
        let _ = window().add_event_listener_with_callback_and_add_event_listener_options(
            kind,
            heard.unchecked_ref(),
            &options,
        );
    }

    fn record(event: &Event) {
        let finger: &PointerEvent = event.unchecked_ref();
        let Some(board) = board() else { return POINTER.set(None) };
        let at = board.get_bounding_client_rect();
        if at.width() <= 0.0 || at.height() <= 0.0 {
            return POINTER.set(None);
        }
        POINTER.set(Some(Pointer {
            x: (f64::from(finger.client_x()) - at.left()) / at.width(),
            y: (f64::from(finger.client_y()) - at.top()) / at.height(),
            mouse: finger.pointer_type() == "mouse",
            button: finger.button(),
        }));
    }

    pub fn listen() {
        capture("pointerdown", |event| record(&event));
        // A hover is the mouse's alone, and only over the board itself: not over a card that lies on it.
        capture("pointermove", |event| {
            if event.unchecked_ref::<PointerEvent>().pointer_type() != "mouse" {
                return;
            }
            let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            if target.is_some_and(|el| el.matches("canvas[data-board]").unwrap_or(false)) {
                record(&event);
            } else {
                POINTER.set(None);
            }
        });
        capture("focusin", |event| {
            let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            if target.is_some_and(|el| el.matches("canvas[data-board]").unwrap_or(false)) {
                FOCUSED.set(true);
            }
        });
    }

    /// The keyboard is on a button, a link or a list: the arrows, Enter and the letters are its own.
    pub fn on_control() -> bool {
        document().active_element().is_some_and(|el| el.matches("button,a,select").unwrap_or(false))
    }

    /// Globe motion: Still (`motionStill`).
    pub fn still() -> bool {
        document()
            .document_element()
            .is_some_and(|el| el.get_attribute("data-jelly-motion").as_deref() == Some("still"))
    }

    /// Four tracks, one after another. Made at the first press, so that nothing is fetched before.
    #[derive(Default)]
    pub struct Music {
        player: Option<HtmlAudioElement>,
        track: Rc<Cell<u8>>,
    }

    /// A browser may refuse to play (no press yet, no such codec): the game is silent then, and says nothing.
    fn play(player: &HtmlAudioElement) {
        if let Ok(playing) = player.play() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(playing).await;
            });
        }
    }

    fn file(track: u8) -> String {
        ["/music/vega/", &(track + 1).to_string(), ".mp3"].concat()
    }

    impl Music {
        pub fn start(&mut self, muted: bool) {
            if muted {
                return;
            }
            if self.player.is_none() {
                let Ok(player) = HtmlAudioElement::new_with_src(&file(0)) else { return };
                player.set_volume(VOLUME);
                let (track, next) = (self.track.clone(), player.clone());
                let ended = Closure::<dyn FnMut()>::new(move || {
                    track.set((track.get() + 1) % TRACKS);
                    next.set_src(&file(track.get()));
                    play(&next);
                });
                player.set_onended(Some(ended.into_js_value().unchecked_ref()));
                self.player = Some(player);
            }
            if let Some(player) = &self.player
                && player.paused()
            {
                play(player);
            }
        }

        pub fn set(&mut self, muted: bool) {
            if let Some(player) = &self.player {
                player.set_volume(if muted { 0.0 } else { VOLUME });
            }
        }
    }
}
