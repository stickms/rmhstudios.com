//! What every game and full-screen app in Rust stands on (docs/rust-games.md).
//!
//! A game is a state, the messages that change it and a view of it: [`Game`]. The view is markup, written with
//! `maud::html!` from the state alone, so it can be drawn and pressed in a plain `cargo test` ([`headless`]). What a
//! message does besides changing the state (a sound, a request, a wait) it leaves in [`Cx`]. In the browser
//! `browser::run` carries those out and brings the page to the new markup ([`diff`]).

pub mod asset;
#[cfg(target_arch = "wasm32")]
pub mod browser;
pub mod cx;
pub mod data;
pub mod diff;
pub mod discord;
#[cfg(not(target_arch = "wasm32"))]
pub mod headless;
pub mod js;
pub mod json;
pub mod sound;
pub mod tape;
#[cfg(not(target_arch = "wasm32"))]
pub mod trace;
pub mod words;

pub use cx::{
    Answer, Cx, Edit, Effect, Finger, Hands, Kept, Key, Live, Piece, Pointer, Pointing, Query, Send, Sock, Start,
    Store, Touch, Turned,
};
pub use maud::{Html, html};
pub use words::{T, date, number, use_t};

use serde::Serialize;
use serde::de::DeserializeOwned;

pub trait Game: Sized + 'static {
    /// The catalog's id: its page, its playtime, its errors.
    const ID: &'static str;
    /// The game's name, as its error screen says it.
    const NAME: &'static str;
    /// What happens to the game. Those a view names (`data-do`) are written into the page as JSON; one that never is
    /// can be `#[serde(skip)]`.
    type Msg: Serialize + DeserializeOwned + 'static;

    /// What stands on the page before the script runs, in `cover.html` ([`headless::cover`]): the first things the
    /// view draws, so that they stay. No words: it is the same in every language.
    fn cover() -> Html {
        html! {}
    }
    fn new(start: &Start, cx: &mut Cx<Self::Msg>) -> Self;
    fn update(&mut self, msg: Self::Msg, cx: &mut Cx<Self::Msg>);
    fn view(&self) -> Html;

    /// The page is a tool that is worked by the keyboard, as an editor is: a key with Ctrl, Meta or Alt held comes to
    /// [`Game::key`] too (and stays the browser's if that returns None), the space bar is the game's even where a button
    /// has the keyboard (Enter still presses it), and a checkbox or radio keeps its keys as a text field does.
    const KEYBOARD: bool = false;
    /// A key pressed outside a text field.
    fn key(&self, _key: &Key) -> Option<Self::Msg> {
        None
    }
    /// A key let go, outside a text field: for what is held. Its `repeat` and `dialog` mean what they do in `key`.
    fn key_up(&self, _key: &Key) -> Option<Self::Msg> {
        None
    }
    /// A finger on `data-touch`, down or up. Unlike `data-down`, any number at once. The message's `cx.pressed` says
    /// when.
    fn touch(&self, _touch: &Touch) -> Option<Self::Msg> {
        None
    }
    /// The mouse or a finger on `data-pointer`. A message for [`Pointing::Wheel`] also keeps the page from scrolling.
    fn pointer(&self, _pointer: &Pointer) -> Option<Self::Msg> {
        None
    }
    /// The canvas is another size than before, or new: for a game whose view depends on it.
    fn resized(&self, _width: f64, _height: f64) -> Option<Self::Msg> {
        None
    }
    /// The window has another width. [`Start::width`] has the first.
    fn window(&self, _width: f64) -> Option<Self::Msg> {
        None
    }
    /// Work that is not saved yet: the browser then asks before the page is left.
    fn unsaved(&self) -> bool {
        false
    }
    /// Whether something moves by itself: [`Game::frame`] is then called before each frame.
    fn moving(&self) -> bool {
        false
    }
    fn frame(&mut self, _cx: &mut Cx<Self::Msg>) {}
    /// A track asked for with `Command::Load` is ready, or has failed: `cx.music.track` says which.
    fn loaded(&mut self, _cx: &mut Cx<Self::Msg>) {}
    /// Whether the view has a `canvas data-canvas`, which [`Game::draw`] draws on.
    const CANVAS: bool = false;
    /// Draws on the canvas: after each frame while something moves, and after each message. It is as large as its CSS
    /// says; what is drawn there is no part of the view, and a canvas needs words beside it for who cannot see it.
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, _on: &browser::Canvas) {}
    /// How many pixels the canvas has for one of CSS, at most. Past 2 a phone draws pixels nobody sees; a game that is
    /// too much for a device says less.
    fn sharpness(&self) -> f64 {
        2.0
    }
    /// After the page shows the view: for what only the browser can measure.
    #[cfg(target_arch = "wasm32")]
    fn shown(&mut self, _root: &browser::web_sys::Element) {}
    /// The beat of [`Cx::metronome`]. The view is not drawn after it, so a game that beats also [`Game::moving`]s.
    fn beat(&mut self, _cx: &mut Cx<Self::Msg>) {}
    /// The reader went back or forward between the game's own pages ([`Cx::push`]).
    fn address(&self, _path: &str, _query: &str) -> Option<Self::Msg> {
        None
    }
    /// The reader looks away: another tab, another app, a locked phone.
    fn away(&self) -> Option<Self::Msg> {
        None
    }
    /// A run is on: the screen stays lit.
    fn playing(&self) -> bool {
        false
    }
}

/// The value of `data-do`: what a press on the element does.
pub fn act<M: Serialize>(msg: &M) -> String {
    json::write(msg).unwrap_or_default()
}

/// `play` as a whole page: what the browser calls, and what `scripts/web-rs/games.mjs` looks for.
#[macro_export]
macro_rules! page {
    ($game:ty) => {
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            use $crate::browser::wasm_bindgen;
            #[wasm_bindgen::prelude::wasm_bindgen(start, wasm_bindgen = wasm_bindgen)]
            pub fn start() {
                $crate::browser::run::<$game>();
            }
        };
    };
}
