//! What a message does besides changing the game.

use std::borrow::Cow;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::json;
use crate::sound::Sound;
use crate::tape::{Command, Music, Samples};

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
    /// The buttons held on each controller, by the standard mapping's numbers: for a game that reads them.
    pub pads: Vec<Vec<u32>>,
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
    /// The address's path.
    pub(crate) path: String,
    /// What follows the address's `?`.
    pub(crate) query: String,
    pub(crate) hub: Option<Hub>,
    pub(crate) assets: String,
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

    /// The address of a file of `public/`, which a CDN may serve: `path` begins with `/`.
    pub fn asset(&self, path: &str) -> String {
        [&self.assets, path].concat()
    }

    /// The path of the page's address: for a page of one thing (`/slice-it/edit/<song>`).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// In a test: the page at `path`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn at(mut self, path: &str) -> Self {
        path.clone_into(&mut self.path);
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
    Focus(Cow<'static, str>),
    Vibrate(u32),
    Join(String, Hear<M>, Open),
    /// The recorded sound.
    Tape(Command),
    /// Sends the form a selector finds, files and all, as the browser would.
    Submit {
        method: &'static str,
        path: String,
        form: &'static str,
        then: Then<M>,
    },
    Emit(String, String),
    Leave,
    /// Plays (at this volume, 0 to 1) or pauses the `audio` or `video` a selector finds.
    Media(&'static str, Option<f64>),
    /// The address's query (no `?`), in place of the one there: no new entry in the history.
    Address(String),
    /// Writes the page's own address with this query (no `?`) to the clipboard.
    Copy(String),
}

pub struct Cx<M> {
    /// Milliseconds since the page began (`performance.now()`): for what is measured.
    pub now: f64,
    /// Milliseconds since 1970 (`Date.now()`): for a seed, a day.
    pub clock: f64,
    pub(crate) effects: Vec<Effect<M>>,
    dice: i32,
    pub hands: Hands,
    /// Where the recorded sound is, as this message or frame begins.
    pub music: Music,
    pub(crate) samples: Option<Box<dyn Fn() -> Option<Samples>>>,
    /// When the press or release that sent this message happened, on `now`'s clock (`event.timeStamp`). None for any
    /// other message. It is earlier than `now` by however long the page took to hear of it.
    pub pressed: Option<f64>,
}

impl<M> Cx<M> {
    pub fn new(now: f64, clock: f64, dice: i32) -> Self {
        let (hands, music) = (Hands::default(), Music::default());
        Self { now, clock, effects: Vec::new(), dice, hands, music, samples: None, pressed: None }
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

    /// [`Cx::send`] with a body that is JSON already.
    pub fn send_json(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<String>,
        then: impl FnOnce(Answer) -> M + 'static,
    ) {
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

    /// The decoded track, copied out: large, so asked for once. None until it is ready.
    pub fn samples(&self) -> Option<Samples> {
        self.samples.as_ref().and_then(|read| read())
    }

    pub fn tape(&mut self, command: Command) {
        self.effects.push(Effect::Tape(command));
    }

    /// Sends the form `form` selects, with the files the reader chose in it, as `multipart/form-data`.
    pub fn submit(
        &mut self,
        method: &'static str,
        path: &str,
        form: &'static str,
        then: impl FnOnce(Answer) -> M + 'static,
    ) {
        self.effects.push(Effect::Submit { method, path: path.into(), form, then: Box::new(then) });
    }

    /// Writes `query` (no `?`) into the address, as `history.replaceState` does.
    pub fn address(&mut self, query: &str) {
        self.effects.push(Effect::Address(query.into()));
    }

    /// Puts a link to this page with `query` (no `?`) on the clipboard: for an invite.
    pub fn copy_link(&mut self, query: &str) {
        self.effects.push(Effect::Copy(query.into()));
    }

    pub fn go(&mut self, url: &str) {
        self.effects.push(Effect::Go(url.into()));
    }

    pub fn focus(&mut self, selector: impl Into<Cow<'static, str>>) {
        self.effects.push(Effect::Focus(selector.into()));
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

    /// Once the page shows it: plays the `audio` or `video` that `selector` finds at `volume`, or pauses it where that
    /// is None. For what is heard from its own element, not from [`Cx::tape`]: a preview the browser fetches in parts.
    pub fn media(&mut self, selector: &'static str, volume: Option<f64>) {
        self.effects.push(Effect::Media(selector, volume));
    }

    pub fn vibrate(&mut self, ms: u32) {
        self.effects.push(Effect::Vibrate(ms));
    }
}

/// A finger, a pen or the mouse's button, on an element that carries `data-touch`. Each is followed on its own, so
/// that two hands play at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    /// What `data-touch` says.
    pub on: String,
    pub id: i32,
    /// Lifted, or taken away by the browser; wherever the finger is by then.
    pub up: bool,
}

/// What a pointer does on an element that carries `data-pointer`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pointing {
    /// A button went down, or a finger touched. The pointer then stays with the element until it is lifted.
    #[default]
    Down,
    Move,
    /// Lifted, or taken away by the browser.
    Up,
    Leave,
    Wheel,
}

/// The mouse, or the first finger, on an element that carries `data-pointer`: for a surface that is dragged on. Its
/// context menu does not open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointer {
    /// What `data-pointer` says.
    pub on: String,
    pub what: Pointing,
    /// From the element's corner, in CSS pixels.
    pub x: f64,
    pub y: f64,
    /// The element's size.
    pub width: f64,
    pub height: f64,
    /// 0 is the main button, 2 the other.
    pub button: i16,
    pub shift: bool,
    /// Ctrl, or Meta.
    pub ctrl: bool,
    /// How far the wheel turned, in pixels: down is more. 0 for any other.
    pub wheel: f64,
}

/// A key that went down. With Ctrl, Alt or Meta held it is the browser's, unless the game has [`crate::Game::KEYBOARD`].
#[derive(Clone, Debug, Default)]
pub struct Key {
    /// `KeyboardEvent.key`.
    pub key: String,
    /// `KeyboardEvent.code`: the place on the keyboard, for movement.
    pub code: String,
    pub repeat: bool,
    /// A dialog is open.
    pub dialog: bool,
    pub shift: bool,
    /// Ctrl or Meta, which mean the same. Only with [`crate::Game::KEYBOARD`].
    pub ctrl: bool,
    pub alt: bool,
    /// What `data-keys` says on the element that has the keyboard, or on the nearest around it: empty where none does.
    pub at: String,
}
