//! The screens. [`Versecraft`] is `VersecraftGame.tsx`: it keeps the store, carries out what the store asks for
//! ([`Effect`]) and draws the screen the state names.

mod backdrop;
mod dialogue;
mod generating;
pub mod menus;
mod poem;
mod puzzle;

pub use backdrop::dusk;
pub use generating::generating;

use kit::cx::{Cx, Key, Start};
use kit::json::{self, Raw};
use kit::{Game, Html, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::generate::{client, personalize};
use crate::engine::persistence::{self, SAVE};
use crate::engine::rules;
use crate::engine::store::{Act, Effect, Store, Turn};
use crate::engine::types::Screen;

/// What a pointer dragging a line says (`kit` `data-drag`): where it is, the time, and the grip's box.
#[derive(Serialize, Deserialize)]
pub struct Dragged {
    pub phase: String,
    pub at: Vec<f64>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A message of the screens around the story.
    Menu(menus::Msg),
    /// A press that is one act of the store.
    Do(Act),
    /// A press on the story's screen: finish the line, or go on.
    Click,
    Nothing,
    /// The first poem's tutorial: a step, or done with it.
    Tutorial(Option<usize>),
    /// The arrows of a line.
    Move(i64, i64),
    Drag {
        id: String,
        drag: Dragged,
    },
    /// A word of the poem moment, its words put back, and given.
    Pick(String),
    Unpick,
    Give,
    Tick,
    /// The next letter, of the line with this number.
    Type(u32),
    /// The poem's grade, then what is said of it.
    Phase(u32, u8),
    SaveDue(u32),
    Answered {
        id: u32,
        status: u16,
        text: String,
    },
    Retry(u32),
}

/// The line on show, and how much of it has been written.
#[derive(Default)]
pub struct Line {
    /// Which line it is; empty for none.
    at: String,
    text: String,
    shown: usize,
    len: usize,
    choices: bool,
    number: u32,
    speed: f64,
}

impl Line {
    fn done(&self) -> bool {
        self.shown >= self.len
    }
}

/// A request under way.
struct Asked {
    id: u32,
    get: bool,
    url: String,
    body: Option<Raw>,
    again: bool,
}

/// The line held, and where the pointer last was.
pub struct Drag {
    id: String,
    y: f64,
}

pub struct Versecraft {
    pub store: Store,
    pub menus: menus::Local,
    line: Line,
    asked: Vec<Asked>,
    asks: u32,
    saves: u32,
    /// Where files of `public/` are.
    assets: kit::asset::Assets,
    // What a screen remembers, from when it was opened.
    tutorial: Option<usize>,
    drag: Option<Drag>,
    /// The line last moved by an arrow, and whether down: the keyboard stays with it.
    moved: Option<(String, bool)>,
    picked: Vec<String>,
    given: Option<(f64, String)>,
    phase: u8,
    visit: u32,
}

impl Versecraft {
    fn asset(&self, path: &str) -> String {
        self.assets.of(path)
    }

    /// Does an act, and what it asks for.
    fn apply(&mut self, act: Act, cx: &mut Cx<Msg>) {
        let dice = (cx.random() * 4_294_967_296.0) as u32;
        let Some(next) = self.store.after(&Turn { now: cx.clock, dice, act }) else { return };
        let before = self.store.state.screen;
        self.store = next;
        for effect in std::mem::take(&mut self.store.out) {
            match effect {
                Effect::Store { key, value } => {
                    menus::stored(&mut self.menus, &key, Some(&value.0));
                    cx.store(&key, &value.0);
                }
                Effect::Ask { method, url, body } => {
                    let get = method == "GET";
                    if !get && url == SAVE {
                        // Its answer is read by nobody.
                        cx.tell("POST", &url, body.as_ref());
                    } else {
                        self.asks += 1;
                        self.asked.push(Asked { id: self.asks, get, url, body, again: false });
                        self.send(self.asks, cx);
                    }
                }
                Effect::SaveSoon(_) => {
                    self.saves += 1;
                    cx.later(2_000.0, Msg::SaveDue(self.saves));
                }
            }
        }
        if self.store.state.screen != before {
            self.entered(cx);
        }
    }

    /// Sends the request with this number, and gives up on it in time.
    fn send(&mut self, id: u32, cx: &mut Cx<Msg>) {
        let Some(asked) = self.asked.iter().find(|a| a.id == id) else { return };
        let then = move |answer: kit::Answer| Msg::Answered { id, status: answer.status, text: answer.text };
        if asked.get {
            cx.get(&asked.url, then);
        } else {
            cx.send("POST", &asked.url, asked.body.as_ref(), then);
        }
        let wait = if asked.url == SAVE { persistence::TIMEOUT } else { client::TIMEOUT };
        cx.later(wait, Msg::Answered { id, status: 0, text: String::new() });
    }

    fn answered(&mut self, id: u32, status: u16, text: String, cx: &mut Cx<Msg>) {
        // One that has been answered or given up on is not heard again.
        let Some(at) = self.asked.iter().position(|a| a.id == id) else { return };
        let mut asked = self.asked.remove(at);
        let ok = (200..300).contains(&status);
        // As the site's API client: a GET that may do better is tried once more.
        if !ok && asked.get && !asked.again && matches!(status, 0 | 408 | 425 | 429 | 500..) {
            self.asks += 1;
            asked.id = self.asks;
            asked.again = true;
            self.asked.push(asked);
            let wait = 500.0 + cx.random() * 500.0;
            cx.later(wait, Msg::Retry(self.asks));
            return;
        }
        let local = menus::slot_text(&self.menus, 0);
        let body = asked.body.map(|b| b.0).unwrap_or_default();
        self.apply(Act::Answer { url: asked.url, body, text: ok.then_some(text), local }, cx);
    }

    /// A screen is opened: it begins anew, and the address says which it is (`?s=`).
    fn entered(&mut self, cx: &mut Cx<Msg>) {
        self.visit += 1;
        self.tutorial = Some(0);
        self.drag = None;
        self.moved = None;
        self.picked = Vec::new();
        self.given = None;
        self.phase = 0;
        if self.store.state.screen == Screen::Presentation {
            cx.later(2_000.0, Msg::Phase(self.visit, 1));
            cx.later(3_500.0, Msg::Phase(self.visit, 2));
        }
        self.address(cx);
        for act in menus::entered(&mut self.menus, &self.store, cx, Msg::Menu) {
            self.apply(act, cx);
        }
    }

    fn address(&self, cx: &mut Cx<Msg>) {
        let screen = self.store.state.screen;
        if screen == Screen::Menu {
            cx.address("");
        } else {
            let name = json::write(&screen).unwrap_or_default();
            cx.address(&["s=", name.trim_matches('"')].concat());
        }
    }

    /// The typewriter: a line that is new on the screen is written from its beginning.
    fn follow(&mut self, cx: &mut Cx<Msg>) {
        let state = &self.store.state;
        let mut now = None;
        if state.screen == Screen::Dialogue {
            let generated = state.mode == "generated";
            let node = if generated {
                self.store.node().filter(|_| state.world.is_some()).map(|(_, n)| {
                    let text = personalize::for_settings(&n.text, &state.settings);
                    (n.id.as_str(), text, n.choices.is_some(), state.current_chapter_index)
                })
            } else {
                self.store.story_node().map(|(_, n)| (n.id.0, n.text.0.to_owned(), n.choices.is_some(), 0))
            };
            now = node.map(|(id, text, choices, chapter)| {
                let n = |v: i64| crate::engine::json::number(v as f64);
                let at = [
                    &state.current_chapter,
                    &n(chapter),
                    &n(state.current_scene_index),
                    &n(state.current_dialogue_index),
                    id,
                ]
                .join(":");
                let speed = rules::text_speed(&state.settings.text_speed, generated);
                (at, text, choices, speed)
            });
        }
        let Some((at, text, choices, speed)) = now else {
            self.line.at.clear();
            return;
        };
        if at == self.line.at && text == self.line.text && speed == self.line.speed {
            return;
        }
        let same = at == self.line.at && text == self.line.text;
        let len = text.chars().count();
        let shown = if speed <= 0.0 {
            len
        } else if same {
            self.line.shown
        } else {
            0
        };
        let number = self.line.number + 1;
        self.line = Line { at, text, shown, len, choices, number, speed };
        if shown < len {
            cx.later(speed, Msg::Type(number));
        }
    }

    fn click(&mut self, cx: &mut Cx<Msg>) {
        let state = &self.store.state;
        if state.screen != Screen::Dialogue || self.line.at.is_empty() || self.line.choices {
            return;
        }
        if !self.line.done() {
            self.line.shown = self.line.len;
            return;
        }
        let act = if state.mode == "generated" { Act::Next } else { Act::StoryNext };
        self.apply(act, cx);
    }

    /// A line follows the pointer: past the grip's own row, the way it is moving, it takes the next place.
    fn drag(&mut self, id: String, drag: &Dragged, cx: &mut Cx<Msg>) {
        let [_, y, _, _, top, _, bottom, ..] = drag.at[..] else { return };
        match drag.phase.as_str() {
            "down" => self.drag = Some(Drag { id, y }),
            "up" => self.drag = None,
            _ => {
                let Some(held) = &mut self.drag else { return };
                let dy = y - std::mem::replace(&mut held.y, y);
                let step = if dy < 0.0 && y < top {
                    -1
                } else if dy > 0.0 && y > bottom {
                    1
                } else {
                    return;
                };
                let ids = &self.store.state.arranged_line_ids;
                let Some(from) = ids.iter().position(|had| *had == held.id) else { return };
                let from = from as i64;
                self.apply(Act::MoveLine { from, to: from + step }, cx);
            }
        }
    }

    fn step(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Menu(msg) => {
                for act in menus::update(&mut self.menus, msg, &self.store, cx, Msg::Menu) {
                    self.apply(act, cx);
                }
            }
            Msg::Do(act) => self.apply(act, cx),
            Msg::Click => self.click(cx),
            Msg::Nothing => {}
            Msg::Tutorial(step) => self.tutorial = step,
            Msg::Move(from, to) => {
                let id = usize::try_from(from).ok().and_then(|i| self.store.state.arranged_line_ids.get(i)).cloned();
                self.moved = id.map(|id| (id, to > from));
                self.apply(Act::MoveLine { from, to }, cx);
                cx.focus("[data-refocus]");
            }
            Msg::Drag { id, drag } => self.drag(id, &drag, cx),
            Msg::Pick(id) => rules::toggle(&mut self.picked, &id),
            Msg::Unpick => self.picked.clear(),
            Msg::Give => {
                let poem = self.store.state.current_gen_poem.as_ref();
                if let Some(poem) = poem
                    && self.picked.len() >= rules::POEM_WORDS.0
                    && self.given.is_none()
                {
                    self.given = Some(rules::poem_result(poem, &self.picked));
                    self.apply(Act::FinishPoem(self.picked.clone()), cx);
                }
            }
            Msg::Tick => {
                cx.later(1_000.0, Msg::Tick);
                self.apply(Act::Tick, cx);
            }
            Msg::Type(number) => {
                if number == self.line.number && !self.line.done() {
                    self.line.shown += 1;
                    if !self.line.done() {
                        cx.later(self.line.speed, Msg::Type(number));
                    }
                }
            }
            Msg::Phase(visit, phase) => {
                if visit == self.visit {
                    self.phase = phase;
                }
            }
            Msg::SaveDue(number) => {
                if number == self.saves {
                    self.apply(Act::SaveTimer, cx);
                }
            }
            Msg::Answered { id, status, text } => self.answered(id, status, text, cx),
            Msg::Retry(id) => self.send(id, cx),
        }
    }

    fn screen(&self) -> Html {
        let t = use_t("c-versecraft");
        match self.store.state.screen {
            Screen::Dialogue if self.store.state.mode == "generated" => dialogue::generated(self, &t),
            Screen::Dialogue => dialogue::story(self, &t),
            Screen::GenPoem => poem::moment(self),
            Screen::PuzzleWordSelect => puzzle::word_select(self, &t),
            Screen::PuzzleLineArrange => puzzle::line_arrange(self, &t),
            Screen::Presentation => poem::presentation(self, &t),
            Screen::Summary => poem::summary(self, &t),
            _ => menus::view(&self.store, &self.menus, &t),
        }
    }
}

/// The page's outermost element, around every screen.
fn page(still: bool, inside: Html) -> Html {
    html! {
        div class="vc-game relative w-full min-h-[100dvh] overflow-hidden select-none" data-reduced-motion[still]
            style="background-color:#1a1520;color:#e8e0d0;font-family:var(--site-font-body)" {
            (inside)
        }
    }
}

impl Game for Versecraft {
    const ID: &'static str = "versecraft";
    const NAME: &'static str = "Versecraft";
    type Msg = Msg;

    /// The dusk the menu stands in.
    fn cover() -> Html {
        page(false, html! { div class="vc-screen" { div class="vc-backdrop" aria-hidden="true" {} } })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut game = Self {
            store: Store::new(),
            menus: menus::Local::default(),
            line: Line::default(),
            asked: Vec::new(),
            asks: 0,
            saves: 0,
            assets: start.assets(),
            tutorial: Some(0),
            drag: None,
            moved: None,
            picked: Vec::new(),
            given: None,
            phase: 0,
            visit: 0,
        };
        menus::load(&mut game.menus, |key| start.read(key));
        game.apply(Act::SetLoggedIn(start.user.is_some()), cx);
        if let Some(screen) = start.query("s").filter(|s| *s != "menu") {
            let local = menus::slot_text(&game.menus, 0);
            game.apply(Act::Restore { screen: screen.to_owned(), local }, cx);
        }
        // A restored screen has been entered; the title has not.
        if game.store.state.screen == Screen::Menu {
            game.entered(cx);
        }
        game.follow(cx);
        cx.later(1_000.0, Msg::Tick);
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.step(msg, cx);
        self.follow(cx);
    }

    fn view(&self) -> Html {
        page(self.store.state.settings.reduced_motion == Some(true), self.screen())
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let screen = self.store.state.screen;
        if key.dialog {
            return match screen {
                Screen::PuzzleWordSelect => (key.key == "Escape").then_some(Msg::Tutorial(None)),
                _ => menus::key(&self.menus, key).map(Msg::Menu),
            };
        }
        if screen == Screen::Dialogue && matches!(key.key.as_str(), " " | "Enter") {
            return Some(Msg::Click);
        }
        // Up and down move the line the keyboard stands in.
        if screen == Screen::PuzzleLineArrange {
            let id = key.at.strip_prefix("line:")?;
            let from = self.store.state.arranged_line_ids.iter().position(|had| had == id)? as i64;
            return match key.key.as_str() {
                "ArrowUp" => Some(Msg::Move(from, from - 1)),
                "ArrowDown" => Some(Msg::Move(from, from + 1)),
                _ => None,
            };
        }
        menus::key(&self.menus, key).map(Msg::Menu)
    }

    /// The page is left or hidden: what was played is saved.
    fn away(&self) -> Option<Msg> {
        Some(Msg::Do(Act::Flush))
    }
}
