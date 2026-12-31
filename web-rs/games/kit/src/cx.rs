//! What a message does besides changing the game.

#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::json;
use crate::pictures::Picture;
use crate::sound::Sound;
use crate::tape::{Command, Music};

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
    /// The same, for an event the hub answers: the answer is a [`Live::Event`] of the same name.
    fn ask(&self, name: &str, data: &str) {
        self.emit(name, data);
    }
    fn leave(&self);
}
/// Connects to the hub. A function's address, so that only a game that joins has the client in it.
pub(crate) type Open = fn(&Hub, &str, Box<dyn Fn(Live)>) -> Box<dyn Line>;

/// What comes over a plain WebSocket ([`Cx::socket`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Sock {
    Open,
    /// The frames that came since the last painted frame, in order: a fast stream is drawn once a frame.
    Frames(Vec<String>),
    /// Closed, or it never opened. It is not dialled again by itself.
    Closed,
}

/// What a `Sock` becomes in the game.
pub type HearSock<M> = Box<dyn Fn(Sock) -> M>;
/// A socket that text goes out on. Dropping it closes it without a word.
pub trait Wire {
    fn write(&self, text: &str);
}
pub(crate) type Dial = fn(&str, Box<dyn Fn(Sock)>) -> Box<dyn Wire>;

/// A finger, a pen or the mouse on the canvas, and the wheel over it ([`crate::Game::pointer`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub kind: Point,
    pub id: i32,
    /// From the canvas's corner, in CSS pixels.
    pub x: f64,
    pub y: f64,
    /// How far the wheel turned.
    pub dx: f64,
    pub dy: f64,
    pub touch: bool,
    pub mouse: bool,
    pub button: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Point {
    Down,
    #[default]
    Move,
    Up,
    Cancel,
    Leave,
    Wheel,
}

/// The reader's hands: keys held down, and the finger or mouse over the canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hands {
    /// By `KeyboardEvent.code`: the place on the keyboard.
    pub keys: Vec<String>,
    /// From the canvas's corner, in CSS pixels. None until there was one.
    pub at: Option<(f64, f64)>,
    pub down: bool,
    /// The fingers (and pens, and the mouse's button) that are down on an element with `data-touch`.
    pub fingers: Vec<Finger>,
    /// How far the view was turned on an element with `data-look` since the last frame, in CSS pixels: by the mouse,
    /// which a press there locks, or by a finger that is drawn over it.
    pub turned: Turned,
    /// The buttons held on each controller, by the standard mapping's numbers: for a game that reads them.
    pub pads: Vec<Vec<u32>>,
}

/// One finger that is held down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finger {
    /// What `data-touch` says.
    pub on: String,
    pub id: i32,
    /// From the middle of that element, in CSS pixels, wherever the finger has gone since.
    pub at: (f64, f64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turned {
    pub x: f64,
    pub y: f64,
    /// The mouse is locked: it has no place, only a way.
    pub locked: bool,
    /// Its button is held, pressed since it was locked.
    pub down: bool,
    /// It was a finger that turned.
    pub finger: bool,
}

impl Hands {
    pub fn finger(&self, on: &str) -> Option<&Finger> {
        self.fingers.iter().find(|finger| finger.on == on)
    }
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
    /// The address's path, and the window's width in CSS pixels (0 in a test that does not say).
    pub path: String,
    pub width: f64,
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

    /// `?name=` of the address, as it is written there.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
    }

    /// What the site left under a name in the history's state, as JSON. In a test, `history:<name>`.
    pub fn history(&self, name: &str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return crate::browser::page::history_state(name);
        #[cfg(not(target_arch = "wasm32"))]
        self.kept.get(&["history:", name].concat()).cloned()
    }

    /// A path of this site as a whole address.
    pub fn address_of(path: &str) -> String {
        #[cfg(target_arch = "wasm32")]
        return crate::browser::page::address_of(path);
        #[cfg(not(target_arch = "wasm32"))]
        ["https://rmh.test", path].concat()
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

/// Reads a picture. A function's address, so that only a game that asks has the reader in it.
pub(crate) type Read = fn(String, u32, (u32, u32), Box<dyn FnOnce(Option<Picture>)>);
pub type Seen<M> = Box<dyn FnOnce(Option<Picture>) -> M>;

#[cfg(target_arch = "wasm32")]
fn read_picture(url: String, most: u32, blank: (u32, u32), then: Box<dyn FnOnce(Option<Picture>)>) {
    wasm_bindgen_futures::spawn_local(async move { then(crate::browser::pictures::read(url, most, blank).await) });
}
/// A test answers for itself (`headless::Stage::seen`).
#[cfg(not(target_arch = "wasm32"))]
fn read_picture(_: String, _: u32, _: (u32, u32), _: Box<dyn FnOnce(Option<Picture>)>) {}

pub enum Effect<M> {
    /// Reads the picture at an address.
    Picture {
        url: String,
        most: u32,
        blank: (u32, u32),
        then: Seen<M>,
        read: Read,
    },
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
    /// An event the hub answers.
    Call(String, String),
    Leave,
    Socket(String, HearSock<M>, Dial),
    Write(String),
    Shut,
    /// A new address for the same page, with its title.
    Push(String, String),
    /// A write that is sent once, waits as long as it takes and may carry headers.
    Once {
        method: &'static str,
        path: String,
        body: Option<String>,
        headers: Vec<(&'static str, String)>,
        then: Then<M>,
    },
    /// Puts text on the clipboard, and says whether it could.
    Copy(String, Option<Box<dyn FnOnce(bool) -> M>>),
    /// Writes the address bar anew.
    Address(String),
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
    /// When the press or release that sent this message happened, on `now`'s clock (`event.timeStamp`). None for any
    /// other message. It is earlier than `now` by however long the page took to hear of it.
    pub pressed: Option<f64>,
}

impl<M> Cx<M> {
    pub fn new(now: f64, clock: f64, dice: i32) -> Self {
        let (hands, music) = (Hands::default(), Music::default());
        Self { now, clock, effects: Vec::new(), dice, hands, music, pressed: None }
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

    /// Reads the picture at `url` (a `data:` address, or one of this site): its pixels at its own size, or at `blank`
    /// where it says none, no side over `most`. `most` 0 asks only for the size. None when it is no picture.
    pub fn picture(
        &mut self,
        url: &str,
        most: u32,
        blank: (u32, u32),
        then: impl FnOnce(Option<Picture>) -> M + 'static,
    ) {
        let effect = Effect::Picture { url: url.into(), most, blank, then: Box::new(then), read: read_picture };
        self.effects.push(effect);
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

    /// Sends an event that the hub answers (Socket.IO's acknowledgement). The answer comes as a `Live::Event` with the
    /// name of what was asked. None comes when the connection goes meanwhile: `Live::Connected` says when to ask again.
    pub fn call(&mut self, name: &str, data: &impl Serialize) {
        if let Some(data) = json::write(data) {
            self.effects.push(Effect::Call(name.into(), data));
        }
    }

    pub fn leave(&mut self) {
        self.effects.push(Effect::Leave);
    }

    /// Connects a plain WebSocket to `url`, or to a path of this site. A second one takes the place of the first.
    pub fn socket(&mut self, url: &str, hear: impl Fn(Sock) -> M + 'static) {
        #[cfg(target_arch = "wasm32")]
        let dial = crate::browser::socket::dial;
        #[cfg(not(target_arch = "wasm32"))]
        let dial = crate::headless::dial;
        self.effects.push(Effect::Socket(url.into(), Box::new(hear), dial));
    }

    /// Text on the socket. Lost when it is not open.
    pub fn write(&mut self, text: String) {
        self.effects.push(Effect::Write(text));
    }

    pub fn shut(&mut self) {
        self.effects.push(Effect::Shut);
    }

    /// For what must not be sent twice or given up on: an order, a post. No time limit and no second try, so the
    /// answer says what the server did, or that nobody answered.
    pub fn send_once(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<String>,
        headers: Vec<(&'static str, String)>,
        then: impl FnOnce(Answer) -> M + 'static,
    ) {
        self.effects.push(Effect::Once { method, path: path.into(), body, headers, then: Box::new(then) });
    }

    /// Changes the address without leaving the page; [`crate::Game::moved`] hears of the way back.
    pub fn push(&mut self, url: &str, title: &str) {
        self.effects.push(Effect::Push(url.into(), title.into()));
    }

    /// Onto the clipboard.
    pub fn copy(&mut self, text: &str) {
        self.effects.push(Effect::Copy(text.into(), None));
    }

    /// The same, and says whether it could.
    pub fn copy_then(&mut self, text: &str, then: impl FnOnce(bool) -> M + 'static) {
        self.effects.push(Effect::Copy(text.into(), Some(Box::new(then))));
    }

    /// Writes the address bar anew, with no entry in the history.
    pub fn address(&mut self, url: &str) {
        self.effects.push(Effect::Address(url.into()));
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
