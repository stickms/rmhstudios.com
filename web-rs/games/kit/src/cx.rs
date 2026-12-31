//! What a message does besides changing the game.

#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::json;
use crate::sound::Sound;

/// The hub the site's games play each other on (`VITE_SOCKET_URL`), and the version of the events it expects.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Hub {
    pub url: String,
    pub protocol: String,
}

/// What comes from the hub.
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    /// Joined, the first time or `again`: the hub has forgotten which room this player was in.
    Connected { again: bool },
    /// Gone. It is dialled again by itself.
    Lost,
    /// Its name, and what came with it as JSON.
    Event(String, String),
}

/// What a `Live` becomes in the game.
pub type Hear<M> = Box<dyn Fn(Live) -> M>;
/// A connection that events go out on.
pub trait Line {
    fn emit(&self, name: &str, data: &str);
    fn leave(&self);
}
/// Connects to the hub. A function's address, so that only a game that joins has the client in it.
pub(crate) type Open = fn(&Hub, &str, Box<dyn Fn(Live)>) -> Box<dyn Line>;

/// The reader's hands: keys held down, and the finger or mouse over the canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hands {
    /// By `KeyboardEvent.code`: the place on the keyboard.
    pub keys: Vec<String>,
    /// From the canvas's corner, in CSS pixels. None until there was one.
    pub at: Option<(f64, f64)>,
    pub down: bool,
}

impl Hands {
    pub fn holds(&self, code: &str) -> bool {
        self.keys.iter().any(|key| key == code)
    }
}

/// The reader, as the page was drawn for them (`#play-seed`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
}

/// What a game knows when it begins.
#[derive(Default)]
pub struct Start {
    pub user: Option<User>,
    /// This device's storage, in a test.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) kept: BTreeMap<String, String>,
    /// What follows the address's `?`.
    pub(crate) query: String,
    /// The address's path, for an app whose pages are each a document of its own.
    pub(crate) path: String,
    pub(crate) hub: Option<Hub>,
    /// The CDN, on a build that has one.
    pub(crate) assets: crate::asset::Assets,
}

impl Start {
    pub fn read(&self, key: &str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return crate::browser::kept(key);
        #[cfg(not(target_arch = "wasm32"))]
        self.kept.get(key).cloned()
    }

    /// A stored value that is not of this shape reads as none.
    pub fn read_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        json::read(&self.read(key)?)
    }

    /// The address's path (`/strategies/puzzles`).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The same start at another address, in a test.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn at(mut self, path: &str) -> Self {
        self.path = path.to_owned();
        self
    }

    /// `?name=` of the address, as it is written there.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
    }

    /// Whether there is a hub to join. Without one a game offers nothing that needs others.
    pub fn has_hub(&self) -> bool {
        self.hub.is_some()
    }

    /// What this tab has kept (`sessionStorage`). In a test, `session:<key>` of what is stored.
    pub fn session(&self, key: &str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return crate::browser::page::session(key);
        #[cfg(not(target_arch = "wasm32"))]
        self.kept.get(&["session:", key].concat()).cloned()
    }

    /// What the site left under a name in the history's state, as JSON. In a test, `history:<name>`.
    pub fn history(&self, name: &str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return crate::browser::page::history_state(name);
        #[cfg(not(target_arch = "wasm32"))]
        self.kept.get(&["history:", name].concat()).cloned()
    }

    /// The address of a file of `public/` (`/music/…`, `/sprites/…`), as the site's `asset()` gives it.
    pub fn asset(&self, path: &str) -> String {
        self.assets.of(path)
    }

    /// A path of this site as a whole address.
    pub fn address_of(path: &str) -> String {
        #[cfg(target_arch = "wasm32")]
        return crate::browser::page::address_of(path);
        #[cfg(not(target_arch = "wasm32"))]
        ["https://rmh.test", path].concat()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn with(user: Option<User>, kept: &[(&str, &str)]) -> Self {
        let kept = kept.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        Self { user, kept, ..Self::default() }
    }
}

// What goes out and comes in is text, and is read into the type that wants it.

/// What the site answered.
#[derive(Clone, Debug)]
pub struct Answer {
    /// 0 when nobody answered.
    pub status: u16,
    pub text: String,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The answer, if it is one and of this shape.
    pub fn found<T: DeserializeOwned>(self) -> Option<T> {
        if self.ok() { json::read(&self.text) } else { None }
    }
}

pub type Then<M> = Box<dyn FnOnce(Answer) -> M>;

pub enum Effect<M> {
    /// A message after so many milliseconds.
    Later(f64, M),
    Ask {
        method: &'static str,
        path: String,
        body: Option<String>,
        then: Option<Then<M>>,
    },
    Store(String, Option<String>),
    Sound(Vec<Sound>),
    /// Leaves for a page of the site.
    Go(String),
    /// Puts the keyboard on the first element a selector finds.
    Focus(&'static str),
    Vibrate(u32),
    Join(String, Hear<M>, Open),
    Emit(String, String),
    Leave,
    /// Puts text on the clipboard, and says whether it could.
    Copy(String, Box<dyn FnOnce(bool) -> M>),
    /// Writes the address bar anew.
    Address(String),
    /// As `Store`, for what lasts as long as the tab.
    Session(String, Option<String>),
    /// Scrolls the element a selector finds to its end.
    ToEnd(&'static str),
}

pub struct Cx<M> {
    /// Milliseconds since the page began (`performance.now()`): for what is measured.
    pub now: f64,
    /// Milliseconds since 1970 (`Date.now()`): for a seed, a day.
    pub clock: f64,
    pub(crate) effects: Vec<Effect<M>>,
    dice: i32,
    pub hands: Hands,
}

impl<M> Cx<M> {
    pub fn new(now: f64, clock: f64, dice: i32) -> Self {
        Self { now, clock, effects: Vec::new(), dice, hands: Hands::default() }
    }

    /// `Math.random()`, for what no save has to repeat.
    pub fn random(&mut self) -> f64 {
        crate::js::mulberry32(&mut self.dice)
    }

    /// Sends the game `msg` after `ms`. It cannot be taken back: a game that has moved on ignores it.
    pub fn later(&mut self, ms: f64, msg: M) {
        self.effects.push(Effect::Later(ms, msg));
    }

    /// `GET` of the site's API.
    pub fn get(&mut self, path: &str, then: impl FnOnce(Answer) -> M + 'static) {
        self.effects.push(Effect::Ask { method: "GET", path: path.into(), body: None, then: Some(Box::new(then)) });
    }

    pub fn send(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<&impl Serialize>,
        then: impl FnOnce(Answer) -> M + 'static,
    ) {
        let body = body.and_then(|body| json::write(body));
        self.effects.push(Effect::Ask { method, path: path.into(), body, then: Some(Box::new(then)) });
    }

    /// Sends and does not wait to hear.
    pub fn tell(&mut self, method: &'static str, path: &str, body: Option<&impl Serialize>) {
        let body = body.and_then(|body| json::write(body));
        self.effects.push(Effect::Ask { method, path: path.into(), body, then: None });
    }

    pub fn store(&mut self, key: &str, value: &str) {
        self.effects.push(Effect::Store(key.into(), Some(value.into())));
    }

    pub fn store_json(&mut self, key: &str, value: &impl Serialize) {
        if let Some(text) = json::write(value) {
            self.store(key, &text);
        }
    }

    pub fn forget(&mut self, key: &str) {
        self.effects.push(Effect::Store(key.into(), None));
    }

    pub fn play(&mut self, sounds: Vec<Sound>) {
        self.effects.push(Effect::Sound(sounds));
    }

    pub fn go(&mut self, url: &str) {
        self.effects.push(Effect::Go(url.into()));
    }

    pub fn focus(&mut self, selector: &'static str) {
        self.effects.push(Effect::Focus(selector));
    }

    /// Connects to the site's hub under `path` (`/socket/`), as the member who is signed in or as a guest, and stays
    /// connected. A second one takes the place of the first.
    pub fn join(&mut self, path: &str, hear: impl Fn(Live) -> M + 'static) {
        #[cfg(target_arch = "wasm32")]
        let open = crate::browser::hub::open;
        #[cfg(not(target_arch = "wasm32"))]
        let open = crate::headless::open;
        self.effects.push(Effect::Join(path.into(), Box::new(hear), open));
    }

    /// Sends an event to the hub. One sent while the connection is gone is lost: `Live::Connected` says when to say it
    /// again.
    pub fn emit(&mut self, name: &str, data: &impl Serialize) {
        if let Some(data) = json::write(data) {
            self.effects.push(Effect::Emit(name.into(), data));
        }
    }

    pub fn leave(&mut self) {
        self.effects.push(Effect::Leave);
    }

    pub fn copy(&mut self, text: &str, then: impl FnOnce(bool) -> M + 'static) {
        self.effects.push(Effect::Copy(text.into(), Box::new(then)));
    }

    pub fn address(&mut self, url: &str) {
        self.effects.push(Effect::Address(url.into()));
    }

    /// What this tab keeps until it is closed (`sessionStorage`); None forgets it.
    pub fn session(&mut self, key: &str, value: Option<&str>) {
        self.effects.push(Effect::Session(key.into(), value.map(str::to_owned)));
    }

    pub fn to_end(&mut self, selector: &'static str) {
        self.effects.push(Effect::ToEnd(selector));
    }

    pub fn vibrate(&mut self, ms: u32) {
        self.effects.push(Effect::Vibrate(ms));
    }
}

/// A key that went down, with no Ctrl, Alt or Meta held.
pub struct Key {
    /// `KeyboardEvent.key`.
    pub key: String,
    /// `KeyboardEvent.code`: the place on the keyboard, for movement.
    pub code: String,
    pub repeat: bool,
    /// A dialog is open.
    pub dialog: bool,
}
