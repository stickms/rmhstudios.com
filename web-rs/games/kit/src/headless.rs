//! A game without a browser, for `cargo test`: its page is text, a press is a message found in it, and waits and
//! answers come when the test says so.

use std::path::Path;

use crate::cx::{
    Answer, Cx, Edit, Effect, Hands, Hear, Hub, Job, Kept, Key, Line, Live, Piece, Pointer, Query, Sock, Start, Store,
    Then, Told, Wire,
};
use crate::diff::{check, unescape};
use crate::sound::Sound;
use crate::tape::{Command, Music, Samples};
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
    /// Requests under way, oldest first.
    pub asked: Vec<Asked<G::Msg>>,
    pub sounds: Vec<Sound>,
    pub stored: std::collections::BTreeMap<String, String>,
    pub gone: Option<String>,
    /// What was put on the clipboard.
    pub copied: Vec<String>,
    /// The plain socket's address, while one is open or dialled, and what went out on it.
    pub socket: Option<String>,
    pub written: Vec<String>,
    hear_sock: Option<Hear<G::Msg, Sock>>,
    /// Answers still coming, by slot: the path, what was sent and who hears.
    #[allow(clippy::type_complexity)]
    pub streams: std::collections::BTreeMap<u8, (String, String, Hear<G::Msg, Piece>)>,
    /// The loaded track's samples, for [`Cx::samples`].
    pub track: Option<Samples>,
    /// Recorded sounds asked for, and how loud.
    pub samples: Vec<(String, f64)>,
    /// The music and how loud, as last asked for.
    pub tracks: Option<(Vec<String>, f64)>,
    /// What the game would have run in the browser by code of its own.
    pub jobs: Vec<Job<G::Msg>>,
    /// The time between beats, while the game has a metronome.
    pub metronome: Option<f64>,
    /// The address the game last wrote or went to.
    pub address: Option<String>,
    /// The hub's path, while the game is on it.
    pub joined: Option<String>,
    /// Events that went out, with their data as JSON.
    pub emitted: Vec<(String, String)>,
    /// What the player holds, for every message and frame from now on.
    pub hands: Hands,
    /// The device's databases, by (database, store, key). Put a save here before the game's first read is answered.
    pub kept: std::collections::BTreeMap<(&'static str, &'static str, String), Kept>,
    /// The device keeps nothing: reads and writes of a database fail.
    pub no_database: bool,
    queries: Vec<(Store, Query<G::Msg>)>,
    /// Where the recorded sound is, for every message and frame from now on.
    pub music: Music,
    /// What was asked of the recorded sound, oldest first.
    pub tape: Vec<Command>,
    hear: Option<Hear<G::Msg>>,
    /// What the game told its device, with the data as JSON.
    pub commands: Vec<(String, String)>,
    device: Option<Hear<G::Msg>>,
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
            asked: Vec::new(),
            sounds: Vec::new(),
            stored: start.kept,
            gone: None,
            copied: Vec::new(),
            socket: None,
            written: Vec::new(),
            hear_sock: None,
            streams: Default::default(),
            track: None,
            samples: Vec::new(),
            tracks: None,
            jobs: Vec::new(),
            metronome: None,
            address: None,
            joined: None,
            emitted: Vec::new(),
            hands: Hands::default(),
            kept: Default::default(),
            no_database: false,
            queries: Vec::new(),
            music: Music::default(),
            tape: Vec::new(),
            hear: None,
            commands: Vec::new(),
            device: None,
            waits: Vec::new(),
        };
        stage.after(cx);
        stage
    }

    fn after(&mut self, cx: Cx<G::Msg>) {
        for effect in cx.effects {
            match effect {
                Effect::Later(ms, msg) => self.waits.push((self.now + ms, msg)),
                Effect::Ask { method, path, body, then } => self.asked.push(Asked { method, path, body, then }),
                Effect::Store(key, Some(value)) => drop(self.stored.insert(key, value)),
                Effect::Store(key, None) => drop(self.stored.remove(&key)),
                Effect::Sound(sounds) => self.sounds.extend(sounds),
                Effect::Go(url) => self.gone = Some(url),
                Effect::Join(path, hear, _) => (self.joined, self.hear) = (Some(path), Some(hear)),
                Effect::Emit(name, data) | Effect::Call(name, data) => self.emitted.push((name, data)),
                Effect::Bytes { name, bytes, .. } => self.emitted.push((name, format!("{} bytes", bytes.len()))),
                Effect::Leave => (self.joined, self.hear) = (None, None),
                Effect::Attach(hear, _) => self.device = Some(hear),
                Effect::Command(name, data) => self.commands.push((name, data)),
                Effect::Told(told) => self.told(told),
                Effect::Socket(url, hear, _) => (self.socket, self.hear_sock) = (Some(url), Some(hear)),
                Effect::Write(text) => self.written.push(text),
                Effect::Shut => (self.socket, self.hear_sock) = (None, None),
                Effect::Once { method, path, body, headers: _, then } => {
                    self.asked.push(Asked { method, path, body, then: Some(then) });
                }
                Effect::Run(job) => self.jobs.push(job),
                Effect::Metronome(timer) => self.metronome = timer.map(|(ms, _)| ms),
                Effect::Focus(_) | Effect::Vibrate(_) => {}
                Effect::Db(at, query) => self.queries.push((at, query)),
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

    fn told(&mut self, told: Told<G::Msg>) {
        match told {
            Told::Copy(text, then) => {
                self.copied.push(text);
                self.waits.push((self.now, then(true)));
            }
            Told::Address(url) => self.address = Some(url),
            Told::Session(key, Some(value)) => drop(self.stored.insert(["session:", &key].concat(), value)),
            Told::Session(key, None) => drop(self.stored.remove(&["session:", &key].concat())),
            // The text itself stands for what a browser would make of it.
            Told::Gzip(text, then) => self.waits.push((self.now, then(Some(text)))),
            Told::Sample(url, volume) => self.samples.push((url, volume)),
            Told::Tracks(urls, volume) => self.tracks = Some((urls, volume)),
            Told::Stream(slot, path, body, hear) => drop(self.streams.insert(slot, (path, body, hear))),
            Told::Stop(slot) => drop(self.streams.remove(&slot)),
            Told::Edit(holds, edit, then) => {
                let now = match edit {
                    Edit::Insert(text) => holds + &text,
                    Edit::Backspace => {
                        let mut now = holds;
                        now.pop();
                        now
                    }
                    Edit::Clear => String::new(),
                    Edit::End(text) => text,
                };
                self.waits.push((self.now, then(now)));
            }
            Told::ToEnd | Told::Reveal | Told::Media(..) => {}
        }
    }

    fn cx(&self) -> Cx<G::Msg> {
        let mut cx = Cx::new(self.now, 1_800_000_000_000.0 + self.now, self.now as i32);
        cx.hands = self.hands.clone();
        cx.music = self.music.clone();
        let track = self.track.clone();
        cx.samples = Some(Box::new(move || track.clone()));
        cx
    }

    /// Something comes from the hub.
    pub fn hear(&mut self, what: Live) {
        let Some(hear) = &self.hear else { panic!("the game is on no hub") };
        self.send(hear(what));
    }

    /// Something comes from the game's device.
    pub fn device(&mut self, what: Live) {
        let Some(hear) = &self.device else { panic!("the game has no device") };
        self.send(hear(what));
    }

    pub fn send(&mut self, msg: G::Msg) {
        let mut cx = self.cx();
        self.game.update(msg, &mut cx);
        self.after(cx);
    }

    /// Carries out the database's queries in the order they were asked, and what they lead to.
    pub fn database(&mut self) {
        while !self.queries.is_empty() {
            let (Store { database, store }, query) = self.queries.remove(0);
            let msg = match query {
                Query::Read { keys, then } => {
                    let read = |key| self.kept.get(&(database, store, key)).cloned();
                    let found = (!self.no_database).then(|| keys.into_iter().map(read).collect());
                    Some(then(found))
                }
                Query::Write { entries, then } => {
                    if !self.no_database {
                        for (key, value) in entries {
                            self.kept.insert((database, store, key), value);
                        }
                    }
                    then.map(|then| then(!self.no_database))
                }
            };
            if let Some(msg) = msg {
                self.send(msg);
            }
        }
    }

    /// Lets time pass: what waited for it comes in order. The database's answers come first.
    pub fn wait(&mut self, ms: f64) {
        self.database();
        let until = self.now + ms;
        while let Some(i) = (0..self.waits.len())
            .filter(|&i| self.waits[i].0 <= until)
            .min_by(|&a, &b| self.waits[a].0.total_cmp(&self.waits[b].0))
        {
            let (at, msg) = self.waits.remove(i);
            self.now = self.now.max(at);
            self.send(msg);
            self.database();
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

    /// So many beats of the metronome, time passing between them. Nothing happens without one.
    pub fn beat(&mut self, times: usize) {
        for _ in 0..times {
            let Some(ms) = self.metronome else { return };
            self.wait(ms);
            let mut cx = self.cx();
            self.game.beat(&mut cx);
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
        self.key_at(key, "");
    }

    /// A key while the keyboard stands on what has `data-at`.
    pub fn key_at(&mut self, key: &str, at: &str) {
        let dialog = self.html.contains("aria-modal=\"true\"");
        self.chord(Key { key: key.into(), code: key.into(), dialog, at: at.into(), ..Key::default() });
    }

    /// The pointer does something on a `data-pointer`.
    pub fn pointer(&mut self, pointer: &Pointer) {
        if let Some(msg) = self.game.pointer(pointer) {
            self.send(msg);
        }
    }

    /// Something comes over the plain socket.
    pub fn sock(&mut self, what: Sock) {
        let Some(hear) = &self.hear_sock else { panic!("the game has no socket") };
        self.send(hear(what));
    }

    /// A piece of the answer in `slot` arrives. False if nothing is coming there.
    pub fn piece(&mut self, slot: u8, piece: Piece) -> bool {
        let Some((_, _, hear)) = self.streams.get(&slot) else { return false };
        let msg = hear(piece.clone());
        if !matches!(piece, Piece::Text(_)) {
            self.streams.remove(&slot);
        }
        self.send(msg);
        true
    }

    /// A key with what is held.
    pub fn chord(&mut self, key: Key) {
        if let Some(msg) = self.game.key(&key) {
            self.send(msg);
        }
    }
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

/// Nothing is dialled in a test: [`Stage::sock`] is what it says.
pub(crate) fn dial(_: &str, _: Box<dyn Fn(Sock)>) -> Box<dyn Wire> {
    struct Nobody;
    impl Wire for Nobody {
        fn write(&self, _: &str) {}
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
