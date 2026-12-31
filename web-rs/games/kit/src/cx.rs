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

/// A value in the device's database (IndexedDB), as script would have put it there.
#[derive(Clone, Debug, PartialEq)]
pub enum Kept {
    /// A `Uint8Array`.
    Bytes(Vec<u8>),
    /// Anything that JSON can say, as an object and not as its text.
    Json(String),
}

/// What a read finds: each key's value, or none where there is none.
pub type Found = Vec<Option<Kept>>;
pub type Read<M> = Box<dyn FnOnce(Option<Found>) -> M>;

/// What is wanted of one store of one database. Each is one transaction.
pub enum Query<M> {
    /// The values under `keys`, in their order. None when the device keeps nothing or cannot say.
    Read { keys: Vec<String>, then: Read<M> },
    /// All of `entries` or none of them. False when they were not written.
    Write { entries: Vec<(String, Kept)>, then: Option<Box<dyn FnOnce(bool) -> M>> },
}

/// A database, at version 1, and the one store in it: made when the database is first opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Store {
    pub database: &'static str,
    pub store: &'static str,
}

/// Carries a query out. A function's address, so that only a game that keeps a database has the code for it.
#[cfg(target_arch = "wasm32")]
pub(crate) type Run<M> = fn(Store, Query<M>, Box<dyn FnOnce(M)>);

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
    Db(Store, Query<M>, #[cfg(target_arch = "wasm32")] Run<M>),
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

    /// Reads from this device's database. What `localStorage` cannot hold goes here.
    pub fn db_read(&mut self, at: Store, keys: &[&str], then: impl FnOnce(Option<Vec<Option<Kept>>>) -> M + 'static)
    where
        M: 'static,
    {
        let keys = keys.iter().map(|key| (*key).to_owned()).collect();
        self.db(at, Query::Read { keys, then: Box::new(then) });
    }

    /// Writes to this device's database, in one transaction, and does not wait to hear.
    pub fn db_write(&mut self, at: Store, entries: Vec<(&str, Kept)>)
    where
        M: 'static,
    {
        let entries = entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect();
        self.db(at, Query::Write { entries, then: None });
    }

    /// Writes, and says whether it was written: for a page that is about to leave.
    pub fn db_write_then(&mut self, at: Store, entries: Vec<(&str, Kept)>, then: impl FnOnce(bool) -> M + 'static)
    where
        M: 'static,
    {
        let entries = entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect();
        self.db(at, Query::Write { entries, then: Some(Box::new(then)) });
    }

    fn db(&mut self, at: Store, query: Query<M>)
    where
        M: 'static,
    {
        #[cfg(target_arch = "wasm32")]
        self.effects.push(Effect::Db(at, query, crate::browser::db::run::<M>));
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Db(at, query));
    }

    pub fn vibrate(&mut self, ms: u32) {
        self.effects.push(Effect::Vibrate(ms));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Move,
    Up,
    /// The browser took the finger away.
    Cancel,
    Wheel,
}

/// A finger, a pen or the mouse on the canvas, as it happens: for a canvas that is clicked, dragged and zoomed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    pub kind: PointerKind,
    pub id: i32,
    /// From the canvas's corner, in CSS pixels, and the canvas's size.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// `PointerEvent.button` and `.buttons`.
    pub button: i16,
    pub buttons: u16,
    /// Of a wheel, `deltaY`.
    pub delta: f64,
    /// It is on the canvas and not on what stands over it. A press and a wheel are always.
    pub on: bool,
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
