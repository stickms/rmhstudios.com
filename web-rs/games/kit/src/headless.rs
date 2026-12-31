//! A game without a browser, for `cargo test`: its page is text, a press is a message found in it, and waits and
//! answers come when the test says so.

use std::path::Path;

use crate::cx::{Answer, Cx, Effect, Hands, Hear, Hub, Kept, Key, Line, Live, Pointer, Query, Start, Store, Then};
use crate::diff::{check, unescape};
use crate::sound::Sound;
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
    hear: Option<Hear<G::Msg>>,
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
            joined: None,
            emitted: Vec::new(),
            hands: Hands::default(),
            kept: Default::default(),
            no_database: false,
            queries: Vec::new(),
            hear: None,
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
                Effect::Emit(name, data) => self.emitted.push((name, data)),
                Effect::Leave => (self.joined, self.hear) = (None, None),
                Effect::Focus(_) | Effect::Vibrate(_) => {}
                Effect::Db(at, query) => self.queries.push((at, query)),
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
        cx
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

    /// Lets time pass: what waited for it comes in order, the database's answers first.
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

    /// Something done on the canvas.
    pub fn point(&mut self, pointer: Pointer) {
        if let Some(msg) = self.game.pointer(&pointer) {
            self.send(msg);
        }
    }

    pub fn key(&mut self, key: &str) {
        let dialog = self.html.contains("aria-modal=\"true\"");
        let key = Key { key: key.into(), code: String::new(), repeat: false, dialog };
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
