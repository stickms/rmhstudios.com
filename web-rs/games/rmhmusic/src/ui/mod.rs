//! The screens. One [`App`] is the game for every address `page.json` lists; each address has one [`Screen`].
//!
//! To add a screen:
//!
//! 1. A module here (`ui/practice.rs`) with its state, its `Msg` and `impl Screen`. Only `update` and `view` must be
//!    written. `view` draws the whole page: `shell::page(shared, shell::Page { .. }, body)`.
//! 2. A variant of [`Msg`] that carries the module's messages (`Practice(practice::Msg)`), and one arm in [`open`].
//! 3. Its address in `page.json`'s `pages`, with the title its React route gives `noindexHead`.
//!
//! What every screen shares is in [`Shared`]: the profile (`learner`, loaded and saved by the shell), what the device
//! says (`devices`), the setup dialog (`setup`, opened with `Msg::Input(input::Msg::Open)`) and the on-screen keys
//! (`keys`). A screen that needs other data asks for it in [`Screen::enter`] with `cx.get`, and hears the answer as a
//! message of its own (`#[serde(skip)]` on the variant).

pub mod devices;
pub mod env;
pub mod home;
pub mod input;
pub mod keyboard;
pub mod learner;
pub mod lessons;
pub mod shell;
pub mod social;
pub mod songs;
pub mod sound;
pub mod sprint;
pub mod staff;
pub mod tuner;

use kit::{Cx, Game, Html, Key, Live, Start, html};
use serde::{Deserialize, Serialize};

use crate::device::files::Heard;
use crate::device::{self, Command, Event};

/// Where the toggle's choice is kept, as `{"dark":true}` (`lib/rmhmusic/learn/mode.ts`).
const MODE_KEY: &str = "rmhmusic-mode";

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Device(Live),
    Learner(learner::Msg),
    Input(input::Msg),
    Sound(sound::Msg),
    Keys(keyboard::Msg),
    Mode,
    /// An arrow, Home or End pressed on a tab.
    Arrow(String),
    Tuner(tuner::Msg),
    Home(home::Msg),
    Lessons(lessons::Msg),
    Sprint(sprint::Msg),
    Daily(social::daily::Msg),
    Friends(social::friends::Msg),
    Songs(songs::library::Msg),
    Song(songs::play::Msg),
    NewSong(songs::new::Msg),
    Editor(songs::editor::Msg),
    Import(songs::import::Msg),
    Transcribe(songs::transcribe::Msg),
    Result(social::result::Msg),
}

/// The screen of an address.
fn open(path: &str) -> Box<dyn Screen> {
    if let Some(id) = path.strip_prefix("/rmhmusic/lesson/") {
        return Box::new(lessons::Lessons::lesson(id));
    }
    if let Some(id) = path.strip_prefix("/rmhmusic/songs/") {
        if id == "import" {
            return Box::<songs::import::Import>::default();
        }
        if id == "transcribe" {
            return Box::<songs::transcribe::Transcribe>::default();
        }
        if id == "new" {
            return Box::<songs::new::New>::default();
        }
        if let Some(id) = id.strip_suffix("/edit") {
            return Box::new(songs::editor::Editor::new(id));
        }
        return Box::new(songs::play::Play::new(id));
    }
    match path {
        "/rmhmusic" | "/rmhmusic/" => Box::<home::landing::Landing>::default(),
        "/rmhmusic/today" => Box::<home::today::Today>::default(),
        "/rmhmusic/insights" => Box::<home::insights::InsightsPage>::default(),
        "/rmhmusic/songs" => Box::<songs::library::Library>::default(),
        "/rmhmusic/credits" => Box::new(home::credits::Credits),
        _ => Box::<tuner::Tuner>::default(),
    }
}

pub trait Screen {
    /// Once, as the page opens.
    fn enter(&mut self, _shared: &mut Shared, _cx: &mut Cx<Msg>) {}
    /// A message of the screen's own.
    fn update(&mut self, msg: Msg, shared: &mut Shared, cx: &mut Cx<Msg>);
    /// After anything that happened, the profile's loading and changes among it.
    fn settle(&mut self, _shared: &Shared, _cx: &mut Cx<Msg>) {}
    /// What the device says, after `shared.devices` has taken it.
    fn heard(&mut self, _event: &Event, _shared: &mut Shared, _cx: &mut Cx<Msg>) {}
    /// What the library script says (`device/files.rs`).
    fn files(&mut self, _heard: Heard, _cx: &mut Cx<Msg>) {}
    /// Whether it wants every poll of the microphone now.
    fn frames(&self, _shared: &Shared) -> bool {
        false
    }
    fn key(&self, _key: &Key) -> Option<Msg> {
        None
    }
    fn view(&self, shared: &Shared) -> Html;
}

#[derive(Default)]
pub struct Shared {
    pub learner: learner::Learner,
    pub devices: devices::Devices,
    pub setup: input::Setup,
    pub sound: sound::Choosing,
    pub keys: keyboard::Keys,
    pub dark: bool,
    /// The tap-the-beat lesson's tempo, as this device keeps it (`flow.ts`).
    pub tempo: Option<String>,
}

pub struct App {
    pub shared: Shared,
    screen: Box<dyn Screen>,
    frames: bool,
    started: bool,
}

#[derive(Deserialize, Serialize)]
struct Mode {
    dark: bool,
}

impl App {
    /// After anything: what follows from how things now stand.
    fn settle(&mut self, cx: &mut Cx<Msg>) {
        if !self.started && self.shared.learner.profile().is_some() {
            self.started = true;
            input::start_chosen(&self.shared, cx);
            // The on-screen keys are measured once they are there.
            cx.later(0.0, Msg::Keys(keyboard::Msg::Measure));
        }
        self.screen.settle(&self.shared, cx);
        let frames = input::meter_shown(&self.shared) || self.screen.frames(&self.shared);
        if frames != self.frames {
            self.frames = frames;
            Command::Frames(frames).send(cx);
        }
    }

    fn heard(&mut self, live: &Live, cx: &mut Cx<Msg>) {
        if let Some(heard) = Heard::of(live) {
            return self.screen.files(heard, cx);
        }
        let Some(event) = Event::of(live) else { return };
        self.shared.devices.heard(&event);
        input::heard(&mut self.shared, &event, cx);
        sound::heard(&mut self.shared, &event, cx);
        self.screen.heard(&event, &mut self.shared, cx);
    }

    /// The chooser that has just appeared is scrolled to the learner's own row.
    fn show_row(&self, cx: &mut Cx<Msg>) {
        use learner::Input;
        let input = self.shared.learner.profile().map(|p| p.input);
        if let Some(input @ (Input::Mic | Input::Midi)) = input {
            cx.later(0.0, Msg::Input(input::Msg::Row(input)));
        }
    }
}

impl Game for App {
    const ID: &'static str = "rmhmusic";
    const NAME: &'static str = "RMH Music";
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            div class="app-theme rmhmusic-theme" {
                div class="rmm-backdrop" aria-hidden="true" {}
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let stored: Option<Mode> = start.read_json(MODE_KEY);
        let mut shared = Shared { dark: stored.map_or_else(env::system_dark, |m| m.dark), ..Shared::default() };
        let weak = matches!(start.query("weak"), Some("true" | "1"));
        shared.tempo = start.read(crate::engine::learn::flow::KEY);
        // A shared result's page is anybody's: none of what a learner has is read or started.
        if let Some(token) = start.path().strip_prefix("/rmhmusic/r/") {
            let mut screen = social::result::SharedResult::new(token, start.user.is_some());
            screen.enter(&mut shared, cx);
            return Self { shared, screen: Box::new(screen), frames: false, started: false };
        }
        let mut screen: Box<dyn Screen> = match start.path() {
            "/rmhmusic/practice" => Box::new(lessons::Lessons::practice(weak)),
            "/rmhmusic/history" => Box::new(home::history::History::new(start.query("song").map(str::to_owned))),
            "/rmhmusic/sprint" => Box::new(sprint::Sprint::new(start)),
            "/rmhmusic/daily" => Box::new(social::daily::Daily::new(start.query("day") == Some("yesterday"))),
            "/rmhmusic/friends" => Box::<social::friends::Friends>::default(),
            path => open(path),
        };
        cx.attach(device::open, Msg::Device);
        shared.learner.load(cx, Msg::Learner);
        screen.enter(&mut shared, cx);
        Self { shared, screen, frames: false, started: false }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Device(live) => self.heard(&live, cx),
            Msg::Learner(msg) => {
                let loading = self.shared.learner.profile().is_none();
                self.shared.learner.update(msg, cx, Msg::Learner);
                if loading {
                    self.show_row(cx);
                }
            }
            Msg::Input(msg) => input::update(&mut self.shared, msg, cx),
            Msg::Sound(msg) => sound::update(&mut self.shared, msg, cx),
            Msg::Keys(msg) => self.shared.keys.update(msg, cx),
            Msg::Arrow(key) => {
                if let Some(picked) = env::move_tab(&key).and_then(|msg| kit::json::read::<Msg>(&msg)) {
                    self.update(picked, cx);
                }
            }
            Msg::Mode => {
                self.shared.dark = !self.shared.dark;
                cx.store_json(MODE_KEY, &Mode { dark: self.shared.dark });
                env::paint(self.shared.dark);
            }
            msg => self.screen.update(msg, &mut self.shared, cx),
        }
        self.settle(cx);
    }

    fn view(&self) -> Html {
        self.screen.view(&self.shared)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.shared.sound.open {
            return sound::key(key);
        }
        if key.dialog && key.key == "Escape" {
            // A screen's own dialog first; else the setup dialog.
            return self.screen.key(key).or(Some(Msg::Input(input::Msg::Close)));
        }
        let moves = matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End");
        if moves && env::on_tab() {
            return Some(Msg::Arrow(key.key.clone()));
        }
        self.screen.key(key)
    }
}
