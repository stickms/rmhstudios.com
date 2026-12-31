//! The keyboard and the mouse, as a state that hears of events. The page has the listeners: it says what happened and
//! does what the answer says.
//!
//! Under a locked pointer Escape is the browser's. It gives the pointer back and the page never sees the key. So a lock
//! that ends while the page has the keyboard, and that the page did not end itself, is the menu key.

use super::{Action, Input, Keybinds, Source, mouse_code};

/// Where on the page a key was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    /// A field that is typed in.
    Field,
    /// No element of its own.
    Body,
    Game,
    Elsewhere,
}

#[derive(Clone, Debug)]
pub struct Keyboard {
    /// The game shares its page with other controls, whose keys are not its.
    pub shares: bool,
    /// On such a page: the last press was on the game.
    engaged: bool,
    was_locked: bool,
    /// The page ended the lock itself.
    released: bool,
    /// When Escape last came as a key, and as a lock that ended.
    escape_key: f64,
    escape_lock: f64,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            shares: false,
            engaged: true,
            was_locked: false,
            released: false,
            escape_key: f64::NEG_INFINITY,
            escape_lock: f64::NEG_INFINITY,
        }
    }
}

/// What came of an event.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// The browser is to do nothing of its own (`preventDefault`).
    pub ours: bool,
    /// What was asked for, for a HUD that wants to know at once. It is in the [`Input`] too.
    pub asked: Vec<Action>,
    /// The page is to lock the pointer.
    pub lock: bool,
}

/// Browsers that do show the page the Escape that ended a lock show it so soon before or after.
const SAME_ESCAPE_MS: f64 = 400.0;

/// The browser would scroll with these, search or go back.
fn is_the_browsers(code: &str) -> bool {
    matches!(code, "Space" | "Tab" | "Slash" | "Quote" | "Backspace")
        || matches!(code, "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight")
}

impl Keyboard {
    fn press(&self, input: &mut Input, binds: &Keybinds, code: &str, down: bool, repeat: bool) -> Heard {
        let mut out = Heard::default();
        for action in binds.actions(code) {
            out.ours = true;
            if action.is_held() {
                input.hold(Source::Key, action, down && !input.suspended);
            } else if down && !repeat && (!input.suspended || action == Action::Menu) {
                input.push(action, false);
                out.asked.push(action);
            }
        }
        out
    }

    /// `now` is in milliseconds, for this and the end of a lock.
    pub fn key_down(
        &mut self,
        input: &mut Input,
        binds: &Keybinds,
        (code, repeat, on): (&str, bool, On),
        locked: bool,
        now: f64,
    ) -> Heard {
        if code == "Escape" {
            if now - self.escape_lock < SAME_ESCAPE_MS {
                return Heard::default();
            }
            self.escape_key = now;
        }
        let has_keys = match on {
            On::Field => false,
            _ if !self.shares || locked => true,
            On::Body => self.engaged,
            On::Game => true,
            On::Elsewhere => false,
        };
        if !has_keys {
            return Heard::default();
        }
        let mut out = self.press(input, binds, code, true, repeat);
        out.ours |= is_the_browsers(code);
        out
    }
    pub fn key_up(&self, input: &mut Input, binds: &Keybinds, code: &str) {
        self.press(input, binds, code, false, false);
    }

    /// Any press on the page, before the game hears of it.
    pub fn pointer_down(&mut self, on_game: bool) {
        self.engaged = self.shares && on_game;
    }
    /// The first press takes the pointer and is no shot.
    pub fn mouse_down(&self, input: &mut Input, binds: &Keybinds, button: u32, locked: bool) -> Heard {
        if !locked {
            return Heard { lock: button == 0 && !input.suspended && !input.cursor, ..Heard::default() };
        }
        Heard { ours: true, ..self.press(input, binds, &mouse_code(button), true, false) }
    }
    pub fn mouse_up(&self, input: &mut Input, binds: &Keybinds, button: u32) {
        self.press(input, binds, &mouse_code(button), false, false);
    }
    pub fn mouse_move(&self, input: &mut Input, dx: f64, dy: f64, locked: bool) {
        if locked && !input.suspended {
            input.mouse.x += dx;
            input.mouse.y += dy;
        }
    }
    pub fn wheel(&self, input: &mut Input, binds: &Keybinds, dy: f64, locked: bool) -> Heard {
        if !locked {
            return Heard::default();
        }
        let code = if dy < 0.0 { "MWheelUp" } else { "MWheelDown" };
        let heard = if dy == 0.0 { Heard::default() } else { self.press(input, binds, code, true, false) };
        Heard { ours: true, ..heard }
    }
    /// The window lost the keyboard: a key let go in another is never heard of.
    pub fn blur(&self, input: &mut Input) {
        input.release(Source::Key);
    }

    /// The page is about to end the lock.
    pub fn releases(&mut self) {
        self.released = true;
    }
    pub fn lock_changed(&mut self, input: &mut Input, locked: bool, has_focus: bool, now: f64) -> Heard {
        if !locked {
            input.release(Source::Key);
        }
        let escape = self.was_locked
            && !locked
            && !self.released
            && has_focus
            && now - self.escape_key >= SAME_ESCAPE_MS;
        (self.was_locked, self.released) = (locked, false);
        if !escape || input.suspended || input.cursor {
            return Heard::default();
        }
        self.escape_lock = now;
        input.push(Action::Menu, false);
        Heard { asked: vec![Action::Menu], ..Heard::default() }
    }
}
