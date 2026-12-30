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
    /// The address's path: the page that was asked for.
    pub(crate) path: String,
    pub(crate) hub: Option<Hub>,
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

    /// `?name=` of the address, as it is written there.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
    }

    /// The address's path, for a game that has several pages.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether there is a hub to join. Without one a game offers nothing that needs others.
    pub fn has_hub(&self) -> bool {
        self.hub.is_some()
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn at(mut self, path: &str, query: &str) -> Self {
        (self.path, self.query) = (path.into(), query.into());
        self
    }

    /// The same start with a hub to join, in a test: [`crate::headless::Stage::hear`] is what it says.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn hubbed(mut self) -> Self {
        self.hub = Some(Hub::default());
        self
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

/// Sends the game a message, whenever a job has something to say.
pub type Send<M> = std::rc::Rc<dyn Fn(M)>;
/// What a game does in the browser with its own hands ([`Cx::run`]).
pub type Job<M> = Box<dyn FnOnce(Send<M>)>;

pub enum Effect<M> {
    /// Browser work the kit has no name for.
    Run(Job<M>),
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
    /// Changes the address within the game, keeping the page (`history.pushState`), and names it.
    Push(String, String),
    /// Puts text on the clipboard, and says whether it could.
    Copy(String, Box<dyn FnOnce(bool) -> M>),
    /// [`crate::Game::beat`] every so many milliseconds, hidden tab or not. None ends it.
    Metronome(Option<f64>),
    /// The text gzipped, as base64; None where the browser cannot.
    Gzip(String, Box<dyn FnOnce(Option<String>) -> M>),
    /// Puts the keyboard on the first element a selector finds.
    Focus(&'static str),
    Vibrate(u32),
    Join(String, Hear<M>, Open),
    Emit(String, String),
    Leave,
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

    /// Another page of this game: the address and the document's title change and the game goes on. What was asked
    /// for comes back as [`crate::Game::address`] when the reader goes back.
    pub fn push(&mut self, url: &str, title: &str) {
        self.effects.push(Effect::Push(url.into(), title.into()));
    }

    pub fn copy(&mut self, text: &str, then: impl FnOnce(bool) -> M + 'static) {
        self.effects.push(Effect::Copy(text.into(), Box::new(then)));
    }

    /// Calls [`crate::Game::beat`] every `ms` milliseconds by a worker's timer, which a browser does not slow down in
    /// a tab nobody looks at: for a game others wait on. None ends it, and a second one takes the place of the first.
    pub fn metronome(&mut self, ms: Option<f64>) {
        self.effects.push(Effect::Metronome(ms));
    }

    /// `text` gzipped by the browser, as base64.
    pub fn gzip(&mut self, text: String, then: impl FnOnce(Option<String>) -> M + 'static) {
        self.effects.push(Effect::Gzip(text, Box::new(then)));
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

    /// Does what the kit has no effect for (a file, an audio graph, storage of the app's own, a drag), after the
    /// message. The job keeps `send` for as long as it likes. A headless test does not run it.
    pub fn run(&mut self, job: impl FnOnce(Send<M>) + 'static) {
        self.effects.push(Effect::Run(Box::new(job)));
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
