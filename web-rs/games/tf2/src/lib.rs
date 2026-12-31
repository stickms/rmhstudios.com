//! Team Fortress 2 (`/tf2/play`): a class and how hard the bots are, and the game over it. The React version answers the
//! address as long as `page.json` says `unfinished`.

mod loadout;
mod menu;
mod over;
mod play;
mod rooms;

use kit::cx::Touch;
use kit::{Cx, Game, Html, Key, Start, html};
use serde::{Deserialize, Serialize};
use source_play::{Client, Settings};
use source_shell::{Around, Shell};
use tf2_play::rooms::Session;
use tf2_play::{Room, Tf2Client};

const CLASSES: [(&str, &str); 9] = [
    ("scout", "Scout"),
    ("soldier", "Soldier"),
    ("pyro", "Pyro"),
    ("demoman", "Demoman"),
    ("heavy", "Heavy"),
    ("engineer", "Engineer"),
    ("medic", "Medic"),
    ("sniper", "Sniper"),
    ("spy", "Spy"),
];
const LEVELS: [&str; 4] = ["Easy", "Normal", "Hard", "Expert"];
const MAP: &str = "koth_viaduct";
/// Six on each side.
const PLAYERS: usize = 12;

pub fn t() -> kit::T {
    kit::use_t("c-tf2-game")
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Shell(source_shell::Msg),
    Class(String),
    Level(usize),
    Map(String),
    Set(menu::Setting),
    Go,
    Rooms(rooms::Ask),
    /// A press on what is open over the match.
    Over(over::Msg),
    Pick(loadout::Pick),
    #[serde(skip)]
    Models(String),
    #[serde(skip)]
    Items(Option<Box<loadout::Items>>),
}

impl From<source_shell::Msg> for Msg {
    fn from(msg: source_shell::Msg) -> Self {
        Self::Shell(msg)
    }
}

pub struct Tf2 {
    shell: Shell,
    choice: menu::Choice,
    items: loadout::Items,
    over: over::Over,
    /// `?map=`, until the menu has a list of them.
    /// The menu has one now: what is chosen there.
    map: String,
    name: String,
    rooms: rooms::Rooms,
}

kit::page!(Tf2);

impl Tf2 {
    fn go(&mut self, cx: &mut Cx<Msg>) {
        self.over = over::Over::default();
        let room = Room {
            map: self.map.clone(),
            players: PLAYERS,
            // A room keeps places for whoever comes.
            bots: if self.rooms.session == Session::Offline { PLAYERS - 1 } else { PLAYERS - 2 },
            difficulty: self.choice.level as i32,
            class: self.choice.class.clone(),
            player: self.name.clone(),
        };
        let room = self.settled(room);
        let (session, wire) = (self.rooms.session.clone(), self.rooms.wire.clone());
        let kit = self.kit();
        let make = move |settings: &Settings| -> Box<dyn Client> {
            Box::new(
                client(room.clone(), settings.clone()).with_kit(kit.clone()).in_room(session.clone(), wire.clone()),
            )
        };
        self.shell.play("Team Fortress 2", Box::new(make), cx);
    }
}

impl Tf2 {
    /// The scoreboard is up while its key is held, and once the match is over.
    fn scores(&self, state: &tf2_client::hud::State) -> bool {
        use tf2_client::input::{Action, Source};
        let held = |on| self.shell.input().is_some_and(|input| input.holds(on, Action::ShowScores));
        [Source::Key, Source::Pad, Source::Touch].into_iter().any(held)
            || state.round.round_state == tf2_client::hud::state::RoundState::GameOver
    }
}

#[cfg(target_arch = "wasm32")]
fn client(room: Room, settings: Settings) -> Tf2Client {
    Tf2Client::new(room, settings)
}
/// The server draws the page and never plays it.
#[cfg(not(target_arch = "wasm32"))]
fn client(room: Room, settings: Settings) -> Tf2Client {
    let device = tf2_client::quality::Device { webgl2: true, pixel_ratio: 1.0, ..Default::default() };
    let runtime = source_play::runtime::Runtime::new(tf2_client::Game::Tf2, settings, &device);
    Tf2Client::over(room, runtime, Box::new(source_play::files::Memory::default()), None, 1)
}

impl Game for Tf2 {
    const ID: &'static str = "tf2";
    const NAME: &'static str = "Team Fortress 2";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        tf2_ui::shell(html! { main class="app-viewport" {} })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut shell = Shell::new(source_play::Game::Tf2, start);
        shell.invites = Some("/tf2/play");
        shell.listens = true;
        shell.open(cx);
        let name = start.user.as_ref().and_then(|user| user.name.clone()).filter(|name| !name.is_empty());
        let name = name.unwrap_or_else(|| "Player".to_owned());
        let maps = source_play::files::maps(source_play::Game::Tf2);
        let map = start.query("map").filter(|name| maps.iter().any(|map| map.name == *name));
        let map = map.map_or_else(|| MAP.to_owned(), |name| name.to_string());
        let rooms = rooms::Rooms::new(start.user.is_some());
        let choice = menu::Choice::read(start);
        loadout::Items::ask(cx);
        let mut page =
            Self { shell, choice, items: loadout::Items::default(), over: over::Over::default(), map, name, rooms };
        page.open_hub(cx);
        if let Some(code) = start.query("lobby").filter(|_| page.rooms.member) {
            page.join(code, cx);
            // It is used up: a reload does not go back into the room.
            cx.address("/tf2/play");
        }
        page
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Shell(source_shell::Msg::Heard(what)) => {
                if let Some(msg) = tf2_ui::page::said::<Msg>(&what) {
                    self.update(msg, cx);
                }
            }
            Msg::Shell(msg) => self.shell.update(msg, cx),
            Msg::Class(class) => {
                self.choice.class = class;
                self.choice.keep(cx);
            }
            Msg::Level(level) => {
                self.choice.level = level.min(LEVELS.len() - 1);
                self.choice.keep(cx);
            }
            Msg::Map(name) => {
                if menu::maps().any(|map| map.name == name) {
                    self.map = name;
                }
            }
            Msg::Set(setting) => self.set(setting, cx),
            Msg::Over(msg) => self.on_over(msg, cx),
            Msg::Pick(pick) => self.pick(pick, cx),
            Msg::Models(names) => loadout::Items::ask_catalog(names, cx),
            Msg::Items(items) => self.items = items.map(|items| *items).unwrap_or_default(),
            Msg::Go => self.enter(Session::Offline, cx),
            Msg::Rooms(ask) => self.on_rooms(ask, cx),
        }
        self.send(cx);
    }

    fn view(&self) -> Html {
        let running = self.shell.running();
        let around = Around {
            hud: running.then(|| {
                html! {
                    @if let Some(state) = self.shell.hud() {
                        @let screen = &self.shell.device.screen;
                        (play::view(state, self.scores(state), screen.w, screen.h, play::Look {
                            settings: &self.shell.settings,
                            touch: self.shell.touches(),
                            safe: [screen.top, screen.right, screen.bottom, screen.left],
                            menu: self.over.flags(state).menu_open,
                        }))
                        @if !self.shell.is_paused() { (self.over.view(state)) }
                    }
                }
            }),
            corner: running.then(|| self.class_button()),
            ..Around::default()
        };
        tf2_ui::shell(html! {
            main class="app-viewport overflow-y-auto" { (self.menu_view()) }
            (self.shell.view(around, source_shell::say::<Msg>))
        })
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        self.over_key(key)
    }
    fn touch(&self, touch: &Touch) -> Option<Msg> {
        self.shell.touch(touch).map(Msg::Shell)
    }
    fn moving(&self) -> bool {
        self.shell.playing()
    }
    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.rooms.framed = cx.now;
        self.shell.frame(cx);
        self.over_frame(cx);
        self.send(cx);
    }
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.shell.draw(on);
    }
    fn sharpness(&self) -> f64 {
        self.shell.sharpness()
    }
    fn away(&self) -> Option<Msg> {
        self.shell.playing().then_some(Msg::Shell(source_shell::Msg::Away))
    }
    fn playing(&self) -> bool {
        self.shell.running()
    }
}
