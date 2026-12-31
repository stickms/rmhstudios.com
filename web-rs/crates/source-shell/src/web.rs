//! What the shell asks of the browser. Where there is none it has a window of 1280 by 720 and hears nothing.

use crate::Msg;
use crate::hud::Screen;

/// Hears of the shell's own messages.
pub type Send = std::rc::Rc<dyn Fn(Msg)>;

/// What a key becomes. None is Escape.
pub type Then = Box<dyn Fn(Option<String>) -> Msg>;
/// Who waits for a key: the row of the list it is for, what it becomes, and who hears of it.
pub type Wait = (String, Then, Send);

#[derive(Clone, Debug, Default)]
pub struct Device {
    pub screen: Screen,
    /// A phone or a tablet without a mouse.
    pub touch: bool,
    /// A phone held upright.
    pub upright: bool,
    pub full: bool,
    pub can_full: bool,
    /// Ctrl+W can be the game's (Chromium's Keyboard Lock).
    pub locks_keys: bool,
    /// The member's own switch for vibration, for all of the site.
    pub haptics: bool,
}

#[cfg(not(target_arch = "wasm32"))]
mod none {
    use super::{Device, Send, Wait};
    use tf2_client::Game;

    pub fn device() -> Device {
        Device { locks_keys: true, can_full: true, haptics: true, ..Device::default() }
    }
    pub fn listen(_: Send) {}
    pub fn files(_: Game, _: Send) {}
    pub fn guard(_: bool) {}
    pub fn full(_: bool) {}
    pub fn key(_: Option<Wait>) {}
    pub fn bound(_: Vec<String>) {}
    pub fn kept(_: &str) -> Option<String> {
        None
    }
    pub fn keep(_: &str, _: &str) -> bool {
        false
    }
    pub fn forget(_: &str) {}
}
#[cfg(not(target_arch = "wasm32"))]
pub use none::*;

#[cfg(target_arch = "wasm32")]
mod real;
#[cfg(target_arch = "wasm32")]
pub use real::*;
