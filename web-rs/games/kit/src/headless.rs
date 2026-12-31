//! A game without a browser, for `cargo test`: its page is text, a press is a message found in it, and waits and
//! answers come when the test says so.

use std::path::Path;

use crate::cx::{Answer, Cx, Effect, Hands, Hear, HearSock, Hub, Key, Line, Live, Sock, Start, Then, Wire};
use crate::diff::{check, unescape};
use crate::pictures::Picture;
use crate::sound::Sound;
use crate::tape::{Command, Music};
use crate::{Game, act};

pub struct Asked<M> {
    pub method: &'static str,
    pub path: String,
    pub body: Option<String>,
    then: Option<Then<M>>,
}

impl<M> Asked<M> {
    /// What was sent, or `null`.
    pub fn sent(&self) -> serde_json::Value {
        self.body.as_deref().and_then(|body| serde_json::from_str(body).ok()).unwrap_or_default()
    }
}

pub struct Stage<G: Game> {
    pub game: G,
    pub html: String,
    pub now: f64,
    /// Pictures being read, oldest first: the address, the longest side asked for, and what hears of it.
    pub pictures: Vec<(String, u32, crate::cx::Seen<G::Msg>)>,
    /// Requests under way, oldest first.
    pub asked: Vec<Asked<G::Msg>>,
    pub sounds: Vec<Sound>,
    pub stored: std::collections::BTreeMap<String, String>,
    pub gone: Option<String>,
    /// What was put on the clipboard.
    pub copied: Vec<String>,
    /// The address the game last wrote.
    pub address: Option<String>,
    /// The hub's path, while the game is on it.
    pub joined: Option<String>,
    /// Events that went out, with their data as JSON.
    pub emitted: Vec<(String, String)>,
    /// What the player holds, for every message and frame from now on.
    pub hands: Hands,
    /// The plain socket's address, while one is open or dialled, and what went out on it.
    pub socket: Option<String>,
    pub written: Vec<String>,
    /// Addresses [`Cx::push`] made.
    pub pushed: Vec<String>,
    /// Where the recorded sound is, for every message and frame from now on.
    pub music: Music,
    /// What was asked of the recorded sound, oldest first.
    pub tape: Vec<Command>,
    hear: Option<Hear<G::Msg>>,
    hear_sock: Option<HearSock<G::Msg>>,
    waits: Vec<(f64, G::Msg)>,
}

impl<G: Game> Stage<G> {
    pub fn new(start: Start) -> Self {
        let mut cx = Cx::new(0.0, 1_800_000_000_000.0, 7);
        let game = G::new(&start, &mut cx);
        let mut stage = Self {
            game,
            html: String::new(),
            now: 0.0,
            pictures: Vec::new(),
            asked: Vec::new(),
            sounds: Vec::new(),
            stored: start.kept,
            gone: None,
            copied: Vec::new(),
            address: None,
            joined: None,
            emitted: Vec::new(),
            hands: Hands::default(),
            socket: None,
            written: Vec::new(),
            pushed: Vec::new(),
            music: Music::default(),
            tape: Vec::new(),
            hear: None,
            hear_sock: None,
            waits: Vec::new(),
        };
        stage.after(cx);
        stage
    }

    fn after(&mut self, cx: Cx<G::Msg>) {
        for effect in cx.effects {
            match effect {
                Effect::Picture { url, most, then, .. } => self.pictures.push((url, most, then)),
                Effect::Later(ms, msg) => self.waits.push((self.now + ms, msg)),
                Effect::Ask { method, path, body, then } => self.asked.push(Asked { method, path, body, then }),
                Effect::Store(key, Some(value)) => drop(self.stored.insert(key, value)),
                Effect::Store(key, None) => drop(self.stored.remove(&key)),
                Effect::Sound(sounds) => self.sounds.extend(sounds),
                Effect::Go(url) => self.gone = Some(url),
                Effect::Join(path, hear, _) => (self.joined, self.hear) = (Some(path), Some(hear)),
                Effect::Emit(name, data) | Effect::Call(name, data) => self.emitted.push((name, data)),
                Effect::Leave => (self.joined, self.hear) = (None, None),
                Effect::Socket(url, hear, _) => (self.socket, self.hear_sock) = (Some(url), Some(hear)),
                Effect::Write(text) => self.written.push(text),
                Effect::Shut => (self.socket, self.hear_sock) = (None, None),
                Effect::Push(url, _) => self.pushed.push(url),
                Effect::Once { method, path, body, headers: _, then } => {
                    self.asked.push(Asked { method, path, body, then: Some(then) });
                }
                Effect::Copy(text, then) => {
                    self.copied.push(text);
                    if let Some(then) = then {
                        self.waits.push((self.now, then(true)));
                    }
                }
                Effect::Address(url) => self.address = Some(url),
                Effect::Focus(_) | Effect::Vibrate(_) => {}
                Effect::Tape(command) => self.tape.push(command),
                Effect::Submit { method, path, form: _, then } => {
                    self.asked.push(Asked { method, path, body: None, then: Some(then) });
                }
            }
        }
        self.html = self.game.view().into_string();
        if let Err(error) = check(&self.html) {
            panic!("{}: {error}", G::ID);
        }
    }

    fn cx(&self) -> Cx<G::Msg> {
        let mut cx = Cx::new(self.now, 1_800_000_000_000.0 + self.now, self.now as i32);
        cx.hands = self.hands.clone();
        cx.music = self.music.clone();
        cx
    }

    /// The oldest picture being read is read, or is none.
    pub fn seen(&mut self, picture: Option<Picture>) {
        assert!(!self.pictures.is_empty(), "no picture is being read");
        let then = self.pictures.remove(0).2;
        self.send(then(picture));
    }

    /// Something comes over the plain socket.
    pub fn sock(&mut self, what: Sock) {
        let Some(hear) = &self.hear_sock else { panic!("the game has no socket") };
        self.send(hear(what));
    }

    /// Something comes from the hub.
    pub fn hear(&mut self, what: Live) {
        let Some(hear) = &self.hear else { panic!("the game is on no hub") };
        self.send(hear(what));
    }

    pub fn send(&mut self, msg: G::Msg) {
        let mut cx = self.cx();
        self.game.update(msg, &mut cx);
        self.after(cx);
    }

    /// Lets time pass: what waited for it comes in order.
    pub fn wait(&mut self, ms: f64) {
        let until = self.now + ms;
        while let Some(i) = (0..self.waits.len())
            .filter(|&i| self.waits[i].0 <= until)
            .min_by(|&a, &b| self.waits[a].0.total_cmp(&self.waits[b].0))
        {
            let (at, msg) = self.waits.remove(i);
            self.now = self.now.max(at);
            self.send(msg);
        }
        self.now = until;
    }

    /// A frame of a game that moves by itself.
    pub fn frame(&mut self) {
        if self.game.moving() {
            let mut cx = self.cx();
            self.game.frame(&mut cx);
            self.after(cx);
        }
    }

    /// The site answers the oldest request for `path`. False if there is none.
    pub fn answer(&mut self, path: &str, status: u16, body: serde_json::Value) -> bool {
        let Some(i) = self.asked.iter().position(|asked| asked.path == path) else { return false };
        if let Some(then) = self.asked.remove(i).then {
            self.send(then(Answer { status, text: body.to_string() }));
        }
        true
    }

    /// Every press the page offers, as the message it sends: of buttons that are not disabled.
    pub fn presses(&self) -> Vec<String> {
        self.html
            .split('<')
            .filter_map(|tag| tag.split_once('>').map(|(tag, _)| tag))
            .filter(|tag| !tag.split(' ').any(|word| word == "disabled") && !tag.contains("aria-disabled=\"true\""))
            .filter_map(|tag| Some(unescape(tag.split_once(" data-do=\"")?.1.split('"').next()?)))
            .collect()
    }

    /// Presses the button that does `msg`, which must be on the page.
    pub fn press(&mut self, msg: &G::Msg) {
        let wanted = act(msg);
        assert!(self.presses().contains(&wanted), "nothing on the page does {wanted}");
        self.press_text(&wanted);
    }

    pub fn press_text(&mut self, msg: &str) {
        match crate::json::read(msg) {
            Some(msg) => self.send(msg),
            None => panic!("a press sends what is no message: {msg}"),
        }
    }

    /// A message from a press at `pressed`, which may be earlier than now.
    pub fn send_pressed(&mut self, msg: G::Msg, pressed: f64) {
        let mut cx = self.cx();
        cx.pressed = Some(pressed);
        self.game.update(msg, &mut cx);
        self.after(cx);
    }

    /// The track that was asked for is there.
    pub fn loaded(&mut self) {
        let mut cx = self.cx();
        self.game.loaded(&mut cx);
        self.after(cx);
    }

    pub fn key(&mut self, key: &str) {
        let dialog = self.html.contains("aria-modal=\"true\"");
        let key = Key { key: key.into(), code: key.into(), repeat: false, dialog };
        if let Some(msg) = self.game.key(&key) {
            self.send(msg);
        }
    }
}

/// Nothing is dialled in a test: [`Stage::sock`] is what it says.
pub(crate) fn dial(_: &str, _: Box<dyn Fn(Sock)>) -> Box<dyn Wire> {
    struct Nobody;
    impl Wire for Nobody {
        fn write(&self, _: &str) {}
    }
    Box::new(Nobody)
}

/// No hub is dialled in a test: [`Stage::hear`] is what it says.
pub(crate) fn open(_: &Hub, _: &str, _: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    struct Nobody;
    impl Line for Nobody {
        fn emit(&self, _: &str, _: &str) {}
        fn leave(&self) {}
    }
    Box::new(Nobody)
}

/// Holds `file` (the game's `cover.html`) to what the game draws, and writes it when `UPDATE` is set.
pub fn cover<G: Game>(file: &Path) {
    let now = G::cover().into_string();
    check(&now).unwrap_or_else(|error| panic!("{error}"));
    if std::env::var_os("UPDATE").is_some() {
        std::fs::write(file, &now).unwrap_or_else(|error| panic!("{error}"));
    }
    let had = std::fs::read_to_string(file).unwrap_or_default();
    assert!(had == now, "{} is not what the game draws: UPDATE=1 cargo test", file.display());
}

impl Start {
    /// The same start on a site that has a hub, in a test.
    pub fn on_hub(mut self) -> Self {
        self.hub = Some(Hub::default());
        self
    }

    /// The same start with what follows the address's `?`.
    pub fn asked(mut self, query: &str) -> Self {
        self.query = query.to_owned();
        self
    }
}
