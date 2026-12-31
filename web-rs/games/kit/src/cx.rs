//! What a message does besides changing the game.

#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;

use std::borrow::Cow;
use std::rc::Rc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::asset::Assets;
#[cfg(target_arch = "wasm32")]
use crate::browser::page;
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
pub type Hear<M, Of = Live> = Box<dyn Fn(Of) -> M>;
/// A connection that events go out on.
pub trait Line {
    fn emit(&self, name: &str, data: &str);
    /// The same, for an event the hub answers: the answer is a [`Live::Event`] of the same name.
    fn ask(&self, name: &str, data: &str) {
        self.emit(name, data);
    }
    /// An event whose one value is bytes. With `lossy` it is dropped while the connection has much still to send.
    fn emit_bytes(&self, _name: &str, _bytes: &[u8], _lossy: bool) {}
    fn leave(&self);
}

/// The bytes of an event that carried some: its data is then a string with a character for each byte.
pub fn bytes_of(data: &str) -> Option<Vec<u8>> {
    let text: String = json::read(data)?;
    text.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect()
}

/// Connects to the hub. A function's address, so that only a game that joins has the client in it.
pub(crate) type Open = fn(&Hub, &str, Box<dyn Fn(Live)>) -> Box<dyn Line>;

/// A part of the browser that one game drives by code of its own (a microphone, a MIDI keyboard, recorded sound): it
/// takes commands on a [`Line`] and says what happens as [`Live::Event`].
pub type Device = fn(Box<dyn Fn(Live)>) -> Box<dyn Line>;

/// What comes over a plain WebSocket ([`Cx::socket`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Sock {
    Open,
    /// The frames that came since the last painted frame, in order: a fast stream is drawn once a frame.
    Frames(Vec<String>),
    /// Closed, or it never opened. It is not dialled again by itself.
    Closed,
}

/// A socket that text goes out on. Dropping it closes it without a word.
pub trait Wire {
    fn write(&self, text: &str);
}
pub(crate) type Dial = fn(&str, Box<dyn Fn(Sock)>) -> Box<dyn Wire>;

/// A piece of an answer that comes in pieces ([`Cx::stream`]).
#[derive(Clone, Debug)]
pub enum Piece {
    Text(String),
    /// All of it has come.
    End,
    /// It was no answer (the status and what was said), or broke off (status 0).
    Refused(Answer),
}

/// What is written into a `textarea`, at its caret ([`Cx::edit`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Insert(String),
    Backspace,
    /// Empties it, so that undo brings the text back.
    Clear,
    /// Sets the whole text, with the caret at its end.
    End(String),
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
    /// The address's path.
    pub(crate) path: String,
    /// What follows the address's `?`.
    pub(crate) query: String,
    pub(crate) hub: Option<Hub>,
    pub(crate) assets: Assets,
    /// The window's width in CSS pixels; 0 in a test that does not say.
    pub width: f64,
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

    /// The address's path, for a game that is more than one page.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The same start on another address, with what follows its `?`, in a test.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn at(mut self, path: &str) -> Self {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        (self.path, self.query) = (path.to_owned(), query.to_owned());
        self
    }

    /// The address of a file of `public/`, which a CDN may serve, as the site's `asset()` gives it: `path` begins with
    /// `/`.
    pub fn asset(&self, path: &str) -> String {
        self.assets.of(path)
    }

    /// What [`Start::asset`] goes by, for a game that asks for files later.
    pub fn assets(&self) -> Assets {
        self.assets.clone()
    }

    /// `?name=` of the address, as it is written there.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
    }

    /// All that follows the address's `?`, as it is written there.
    pub fn search(&self) -> &str {
        &self.query
    }

    /// The same start with a hub to join, in a test: [`crate::headless::Stage::hear`] is what it says.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn hubbed(mut self) -> Self {
        self.hub = Some(Hub::default());
        self
    }

    /// What this tab has kept ([`Cx::session`]). In a test, `session:<key>` of what is stored.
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
/// Sends the game a message, whenever a job has something to say.
pub type Send<M> = Rc<dyn Fn(M)>;
/// What is done in the browser by code that only the games that ask for it carry ([`Cx::run`]).
pub type Job<M> = Box<dyn FnOnce(Send<M>)>;
/// Starts a timer that lasts until what it answers is dropped.
pub(crate) type Timer = fn(f64, Box<dyn FnMut()>) -> Box<dyn std::any::Any>;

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
    Focus(Cow<'static, str>),
    Vibrate(u32),
    Join(String, Hear<M>, Open),
    Attach(Hear<M>, Device),
    Command(String, String),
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
    /// `lossy`: rather lost than late.
    Bytes {
        name: String,
        bytes: Vec<u8>,
        lossy: bool,
    },
    /// An event the hub answers.
    Call(String, String),
    Leave,
    Db(Store, Query<M>, #[cfg(target_arch = "wasm32")] Run<M>),
    Socket(String, Hear<M, Sock>, Dial),
    Write(String),
    Shut,
    /// A request that is sent once, waits as long as it takes and may carry headers.
    Once {
        method: &'static str,
        path: String,
        body: Option<String>,
        headers: Vec<(&'static str, String)>,
        then: Then<M>,
    },
    Run(Job<M>),
    /// [`crate::Game::beat`] every so many milliseconds. None ends it.
    Metronome(Option<(f64, Timer)>),
    /// What is a job in the browser, for a test to look at.
    #[cfg(not(target_arch = "wasm32"))]
    Told(Told<M>),
}

/// What a test sees of the jobs that [`Cx`] has a name for.
#[cfg(not(target_arch = "wasm32"))]
pub enum Told<M> {
    Copy(String, Box<dyn FnOnce(bool) -> M>),
    Address(String),
    Session(String, Option<String>),
    Gzip(String, Box<dyn FnOnce(Option<String>) -> M>),
    Sample(String, f64),
    Tracks(Vec<String>, f64),
    ToEnd,
    Reveal,
    Media(&'static str, Option<f64>),
    Stream(u8, String, String, Hear<M, Piece>),
    Stop(u8),
    /// What the field holds, what is done to it, and who hears what it holds then.
    Edit(String, Edit, Box<dyn FnOnce(String) -> M>),
}

type ReadSamples = Box<dyn Fn() -> Option<Samples>>;

pub struct Cx<M> {
    /// Milliseconds since the page began (`performance.now()`): for what is measured.
    pub now: f64,
    /// Milliseconds since 1970 (`Date.now()`): for a seed, a day.
    pub clock: f64,
    pub(crate) effects: Vec<Effect<M>>,
    dice: i32,
    pub(crate) samples: Option<ReadSamples>,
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

    /// Closes the socket.
    pub fn shut(&mut self) {
        self.effects.push(Effect::Shut);
    }

    /// The decoded track, copied out: large, so asked for once. None until it is ready.
    pub fn samples(&self) -> Option<Samples> {
        self.samples.as_ref().and_then(|read| read())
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

    /// Sends an event whose one value is bytes. With `lossy` it is dropped while the connection has much still to send.
    /// One that comes is a `Live::Event` too: [`bytes_of`] reads its data.
    pub fn emit_bytes(&mut self, name: &str, bytes: Vec<u8>, lossy: bool) {
        self.effects.push(Effect::Bytes { name: name.into(), bytes, lossy });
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

    /// Starts the game's own device. It stays as long as the page; a second one takes its place.
    pub fn attach(&mut self, device: Device, hear: impl Fn(Live) -> M + 'static) {
        self.effects.push(Effect::Attach(Box::new(hear), device));
    }

    /// Tells the attached device something.
    pub fn command(&mut self, name: &str, data: &impl Serialize) {
        if let Some(data) = json::write(data) {
            self.effects.push(Effect::Command(name.into(), data));
        }
    }

    /// Does what the kit has no name for (a file, storage of the app's own, a picture), at once: still within the
    /// press that led to it. The job keeps `send` for as long as it likes. A test finds it in
    /// [`crate::headless::Stage::jobs`], not run.
    pub fn run(&mut self, job: impl FnOnce(Send<M>) + 'static) {
        self.effects.push(Effect::Run(Box::new(job)));
    }

    /// Calls [`crate::Game::beat`] every `ms` milliseconds by a worker's timer, which a browser does not slow down in
    /// a tab nobody looks at: for a game others wait on. None ends it, and a second one takes the place of the first.
    pub fn metronome(&mut self, ms: Option<f64>) {
        #[cfg(target_arch = "wasm32")]
        let timer: Timer = crate::browser::metronome::start;
        #[cfg(not(target_arch = "wasm32"))]
        let timer: Timer = |_, _| Box::new(());
        self.effects.push(Effect::Metronome(ms.map(|ms| (ms, timer))));
    }

    pub fn vibrate(&mut self, ms: u32) {
        self.effects.push(Effect::Vibrate(ms));
    }
}

/// What the page around the game does, by code that only a game which asks for it carries.
impl<M: 'static> Cx<M> {
    /// Puts text on the clipboard. `then` hears whether it could.
    pub fn copy(&mut self, text: &str, then: impl FnOnce(bool) -> M + 'static) {
        #[cfg(target_arch = "wasm32")]
        {
            let text = text.to_owned();
            self.run(move |send| {
                wasm_bindgen_futures::spawn_local(async move { send(then(page::copy(&text).await)) });
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Copy(text.into(), Box::new(then))));
    }

    /// Writes the address bar anew, without a step in the history. `?…` alone changes what is asked and keeps the path.
    pub fn address(&mut self, url: &str) {
        #[cfg(target_arch = "wasm32")]
        {
            let url = url.to_owned();
            self.run(move |_| page::replace_address(&url));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Address(url.into())));
    }

    /// Another page of this game: the address changes, and the document's title unless `title` is empty, and the game
    /// goes on. [`crate::Game::address`] hears when the reader goes back.
    pub fn push(&mut self, url: &str, title: &str) {
        #[cfg(target_arch = "wasm32")]
        {
            let (url, title) = (url.to_owned(), title.to_owned());
            self.run(move |_| page::push_address(&url, &title));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = title;
            self.effects.push(Effect::Told(Told::Address(url.into())));
        }
    }

    /// What this tab keeps until it is closed (`sessionStorage`). None forgets it.
    pub fn session(&mut self, key: &str, value: Option<&str>) {
        #[cfg(target_arch = "wasm32")]
        {
            let (key, value) = (key.to_owned(), value.map(str::to_owned));
            self.run(move |_| page::keep_session(&key, value.as_deref()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Session(key.into(), value.map(str::to_owned))));
    }

    /// `text` gzipped by the browser, as base64. None where it cannot.
    pub fn gzip(&mut self, text: String, then: impl FnOnce(Option<String>) -> M + 'static) {
        #[cfg(target_arch = "wasm32")]
        self.run(move |send| {
            wasm_bindgen_futures::spawn_local(async move { send(then(crate::browser::gzip::base64(&text).await)) });
        });
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Gzip(text, Box::new(then))));
    }

    /// Plays the recording at `url`, or at a path of `public/`, once, at `volume` from 0 to 1. A fast hand never cuts one off.
    pub fn sample(&mut self, url: &str, volume: f64) {
        #[cfg(target_arch = "wasm32")]
        {
            let url = url.to_owned();
            self.run(move |_| crate::browser::tracks::sample(&url, volume));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Sample(url.into(), volume)));
    }

    /// Plays the recordings at `urls`, or at paths of `public/`, one after the other, over and over, at `volume` from 0 to 1. At 0 they pause, and
    /// go on from there. A browser holds them back until the reader has pressed something: say it again after a press.
    pub fn tracks(&mut self, urls: &[String], volume: f64) {
        #[cfg(target_arch = "wasm32")]
        {
            let urls = urls.to_vec();
            self.run(move |_| crate::browser::tracks::play(&urls, volume));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Tracks(urls.to_vec(), volume)));
    }

    /// Scrolls the element a selector finds to its end, once the page shows what was added.
    pub fn to_end(&mut self, selector: &'static str) {
        #[cfg(target_arch = "wasm32")]
        self.run(move |_| crate::browser::after(0.0, move || page::to_end(selector)));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = selector;
            self.effects.push(Effect::Told(Told::ToEnd));
        }
    }

    /// Once the page shows it: plays the `audio` or `video` that `selector` finds at `volume`, or pauses it where that
    /// is None. For what is heard from its own element, not from [`Cx::tape`]: a preview the browser fetches in parts.
    pub fn media(&mut self, selector: &'static str, volume: Option<f64>) {
        #[cfg(target_arch = "wasm32")]
        self.run(move |_| crate::browser::after(0.0, move || crate::browser::tracks::media(selector, volume)));
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Media(selector, volume)));
    }

    /// `POST` whose answer is heard as it comes. Each `slot` has one at a time.
    pub fn stream(&mut self, slot: u8, path: &str, body: &impl Serialize, hear: impl Fn(Piece) -> M + 'static) {
        let Some(body) = json::write(body) else { return };
        let (path, hear) = (path.to_owned(), Box::new(hear));
        #[cfg(target_arch = "wasm32")]
        self.run(move |send| crate::browser::field::stream(send, slot, path, body, hear));
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Stream(slot, path, body, hear)));
    }

    /// Nothing more is heard of the slot's stream.
    pub fn stop(&mut self, slot: u8) {
        #[cfg(target_arch = "wasm32")]
        self.run(move |_| crate::browser::field::stop(slot));
        #[cfg(not(target_arch = "wasm32"))]
        self.effects.push(Effect::Told(Told::Stop(slot)));
    }

    /// Writes into the `textarea` a selector finds, which `holds` this, and says what it holds then.
    pub fn edit(
        &mut self,
        into: &'static str,
        holds: &str,
        edit: Edit,
        focus: bool,
        then: impl FnOnce(String) -> M + 'static,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = holds;
            self.run(move |send| {
                if let Some(now) = crate::browser::field::edit(into, &edit, focus) {
                    send(then(now));
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (into, focus);
            self.effects.push(Effect::Told(Told::Edit(holds.to_owned(), edit, Box::new(then))));
        }
    }

    /// Brings the element a selector finds into view, by the shortest way, if it is not.
    pub fn reveal(&mut self, selector: &'static str) {
        #[cfg(target_arch = "wasm32")]
        self.run(move |_| crate::browser::after(0.0, move || page::reveal(selector)));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = selector;
            self.effects.push(Effect::Told(Told::Reveal));
        }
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
    Down,
    #[default]
    Move,
    Up,
    /// Taken away by the browser.
    Cancel,
    Leave,
    Wheel,
}

/// The mouse, a pen or a finger on an element that carries `data-pointer`: for a surface that is dragged on. Its
/// context menu does not open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointer {
    /// What `data-pointer` says.
    pub on: String,
    pub what: Pointing,
    pub id: i32,
    /// Not a second finger.
    pub primary: bool,
    pub touch: bool,
    pub mouse: bool,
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
    /// How far the wheel turned, in pixels: down and right are more.
    pub dx: f64,
    pub dy: f64,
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
    /// The `data-at` of what has the keyboard, or of what it stands in; empty for none.
    pub at: String,
}
