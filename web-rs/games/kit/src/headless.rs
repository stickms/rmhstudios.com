//! A game without a browser, for `cargo test`: its page is text, a press is a message found in it, and waits and
//! answers come when the test says so.

use std::path::Path;

use crate::cx::{Answer, Cx, Edit, Effect, Hands, Hear, Hub, Key, Line, Live, Piece, Start, Then};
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
    /// What the game last put on the clipboard.
    pub copied: Option<String>,
    /// Answers still coming, by slot: the path, what was sent and who hears.
    #[allow(clippy::type_complexity)]
    pub streams: std::collections::BTreeMap<u8, (String, String, Hear<G::Msg, Piece>)>,
    /// The hub's path, while the game is on it.
    pub joined: Option<String>,
    /// Events that went out, with their data as JSON.
    pub emitted: Vec<(String, String)>,
    /// What the player holds, for every message and frame from now on.
    pub hands: Hands,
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
            copied: None,
            streams: Default::default(),
            joined: None,
            emitted: Vec::new(),
            hands: Hands::default(),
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
                Effect::Copy(text, then) => {
                    self.copied = Some(text);
                    self.waits.push((self.now, then(true)));
                }
                Effect::Join(path, hear, _) => (self.joined, self.hear) = (Some(path), Some(hear)),
                Effect::Emit(name, data) => self.emitted.push((name, data)),
                Effect::Leave => (self.joined, self.hear) = (None, None),
                Effect::Stream { slot, path, body, hear } => drop(self.streams.insert(slot, (path, body, hear))),
                Effect::Stop(slot) => drop(self.streams.remove(&slot)),
                Effect::Edit { holds, edit, then, .. } => {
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
                Effect::Focus(_) | Effect::Vibrate(_) | Effect::Reveal(_) => {}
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
