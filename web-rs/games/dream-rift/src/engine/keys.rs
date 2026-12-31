//! The keys (`engine/keybinds.ts`, `engine/input.ts`): a key is stored as `KeyboardEvent.key`, one letter in lower
//! case, under `dr.binds`, as the React page does.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use serde::Serialize;

use super::world::Input;

pub const ACTIONS: [&str; 8] = ["up", "down", "left", "right", "shot", "bomb", "focus", "pause"];
pub const BIND_KEY: &str = "dr.binds";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bindings {
    pub up: Vec<String>,
    pub down: Vec<String>,
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub shot: Vec<String>,
    pub bomb: Vec<String>,
    pub focus: Vec<String>,
    pub pause: Vec<String>,
}

fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(|k| (*k).to_owned()).collect()
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            up: words(&["ArrowUp", "w"]),
            down: words(&["ArrowDown", "s"]),
            left: words(&["ArrowLeft", "a"]),
            right: words(&["ArrowRight", "d"]),
            shot: words(&["z", "j", " "]),
            bomb: words(&["x", "k"]),
            focus: words(&["Shift"]),
            pause: words(&["Escape", "p"]),
        }
    }
}

impl Bindings {
    /// The actions in `ACTIONS`' order.
    pub fn all(&self) -> [&Vec<String>; 8] {
        let Self { up, down, left, right, shot, bomb, focus, pause } = self;
        [up, down, left, right, shot, bomb, focus, pause]
    }

    fn all_mut(&mut self) -> [&mut Vec<String>; 8] {
        let Self { up, down, left, right, shot, bomb, focus, pause } = self;
        [up, down, left, right, shot, bomb, focus, pause]
    }

    /// What is stored, over the defaults: an action whose list is missing or empty keeps them.
    pub fn read(stored: Option<&str>) -> Self {
        let mut out = Self::default();
        let Some(stored) = stored.and_then(json::read::<BTreeMap<String, Raw>>) else { return out };
        for (action, list) in ACTIONS.iter().zip(out.all_mut()) {
            if let Some(keys) = stored.get(*action).and_then(|raw| json::read::<Vec<Raw>>(&raw.0))
                && !keys.is_empty()
            {
                *list = keys.iter().filter_map(|raw| json::read::<String>(&raw.0)).collect();
            }
        }
        out
    }

    /// `key` does `action` alone, and nothing else any more.
    pub fn rebind(&mut self, action: usize, key: &str) {
        for list in self.all_mut() {
            list.retain(|k| k != key);
        }
        if let Some(list) = self.all_mut().into_iter().nth(action) {
            *list = vec![key.to_owned()];
        }
    }

    /// Whether this key is one the game listens for.
    pub fn bound(&self, key: &str) -> bool {
        self.all().iter().any(|list| list.iter().any(|k| k == key))
    }
}

/// `toLowerCase`, by script in the browser: the library's tables of letters are large.
#[cfg(target_arch = "wasm32")]
pub fn lower(word: &str) -> String {
    js_sys::JsString::from(word).to_lower_case().into()
}
#[cfg(target_arch = "wasm32")]
pub fn upper(word: &str) -> String {
    js_sys::JsString::from(word).to_upper_case().into()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn lower(word: &str) -> String {
    word.to_lowercase()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn upper(word: &str) -> String {
    word.to_uppercase()
}

pub fn normalize(key: &str) -> String {
    if key.encode_utf16().count() == 1 { lower(key) } else { key.to_owned() }
}

pub fn label(key: &str) -> String {
    match key {
        " " => "Space",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "Escape" => "Esc",
        "Control" => "Ctrl",
        _ if key.encode_utf16().count() == 1 => return upper(key),
        _ => key,
    }
    .to_owned()
}

/// What the fingers hold on the screen's own controls, and a phone used as a pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Virtual {
    /// -1 to 1.
    pub mx: f64,
    pub my: f64,
    pub shot: bool,
    pub bomb: bool,
    pub focus: bool,
    pub pause: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Poll {
    pub frame: Input,
    pub pause_pressed: bool,
    pub advance_pressed: bool,
}

#[derive(Default)]
pub struct Keys {
    pub bindings: Bindings,
    prev_pause: bool,
}

impl Keys {
    pub fn new(bindings: Bindings) -> Self {
        Self { bindings, prev_pause: false }
    }

    pub fn poll(&mut self, held: &[String], v: Virtual) -> Poll {
        let any = |list: &[String]| list.iter().any(|k| held.contains(k));
        let b = &self.bindings;
        let dead = 0.28;
        let frame = Input {
            up: any(&b.up) || v.my < -dead,
            down: any(&b.down) || v.my > dead,
            left: any(&b.left) || v.mx < -dead,
            right: any(&b.right) || v.mx > dead,
            shot: any(&b.shot) || v.shot,
            bomb: any(&b.bomb) || v.bomb,
            focus: any(&b.focus) || v.focus,
        };
        let pause = any(&b.pause) || v.pause;
        let pause_pressed = pause && !self.prev_pause;
        self.prev_pause = pause;
        let advance_pressed = any(&b.shot) || held.iter().any(|k| k == "Enter") || v.shot;
        Poll { frame, pause_pressed, advance_pressed }
    }
}
