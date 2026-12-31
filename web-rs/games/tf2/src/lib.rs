//! Team Fortress 2 (`/tf2/play`): a class and how hard the bots are, and the game over it. The React version answers the address as long as `page.json` says `unfinished`.

mod hud;
mod rooms;

use kit::cx::Touch;
use kit::{Cx, Game, Html, Start, html};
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
    Go,
    Rooms(rooms::Ask),
}

impl From<source_shell::Msg> for Msg {
    fn from(msg: source_shell::Msg) -> Self {
        Self::Shell(msg)
    }
}

pub struct Tf2 {
    shell: Shell,
    class: String,
    level: usize,
    /// `?map=`, until the menu has a list of them.
    map: String,
    name: String,
    rooms: rooms::Rooms,
}

kit::page!(Tf2);

impl Tf2 {
    fn go(&mut self, cx: &mut Cx<Msg>) {
        let room = Room {
            map: self.map.clone(),
            players: PLAYERS,
            // A room keeps places for whoever comes.
            bots: if self.rooms.session == Session::Offline { PLAYERS - 1 } else { PLAYERS - 2 },
            difficulty: self.level as i32,
            class: self.class.clone(),
            player: self.name.clone(),
        };
        let (session, wire) = (self.rooms.session.clone(), self.rooms.wire.clone());
        let make = move |settings: &Settings| -> Box<dyn Client> {
            Box::new(client(room.clone(), settings.clone()).in_room(session.clone(), wire.clone()))
        };
        self.shell.play("Team Fortress 2", Box::new(make), cx);
    }

    fn menu_view(&self) -> Html {
        let button = "min-h-11 rounded border px-4 py-2";
        let on = "border-amber-400 bg-amber-900 font-bold";
        let off = "border-stone-500 bg-stone-800";
        html! {
            div class="mx-auto flex max-w-xl flex-col gap-4 p-6 text-stone-100" {
                h1 class="text-3xl font-bold" { "Team Fortress 2" }
                p { "A match against bots." }
                h2 class="text-lg font-bold" { "Class" }
                div class="flex flex-wrap gap-2" {
                    @for (word, label) in CLASSES {
                        button type="button" aria-pressed=(self.class == word)
                            class={ (button) " " (if self.class == word { on } else { off }) }
                            data-do=(kit::act(&Msg::Class(word.to_owned()))) { (label) }
                    }
                }
                h2 class="text-lg font-bold" { "Bots" }
                div class="flex flex-wrap gap-2" {
                    @for (at, label) in LEVELS.iter().enumerate() {
                        button type="button" aria-pressed=(self.level == at)
                            class={ (button) " " (if self.level == at { on } else { off }) }
                            data-do=(kit::act(&Msg::Level(at))) { (label) }
                    }
                }
                button type="button" class={ (button) " " (on) " text-xl" } data-go data-do=(kit::act(&Msg::Go)) { "Play" }
                (self.rooms_view())
            }
        }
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
        shell.open(cx);
        let name = start.user.as_ref().and_then(|user| user.name.clone()).filter(|name| !name.is_empty());
        let name = name.unwrap_or_else(|| "Player".to_owned());
        let maps = source_play::files::maps(source_play::Game::Tf2);
        let map = start.query("map").filter(|name| maps.iter().any(|map| map.name == *name));
        let map = map.map_or_else(|| MAP.to_owned(), |name| name.to_string());
        let rooms = rooms::Rooms::new(start.user.is_some());
        let mut page = Self { shell, class: "soldier".to_owned(), level: 1, map, name, rooms };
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
            Msg::Class(class) => self.class = class,
            Msg::Level(level) => self.level = level.min(LEVELS.len() - 1),
            Msg::Go => self.enter(Session::Offline, cx),
            Msg::Rooms(ask) => self.on_rooms(ask, cx),
        }
        self.send(cx);
    }

    fn view(&self) -> Html {
        let around = Around {
            hud: self.shell.running().then(|| self.shell.hud().map(hud::view)).flatten(),
            ..Around::default()
        };
        tf2_ui::shell(html! {
            main class="app-viewport overflow-y-auto" { (self.menu_view()) }
            (self.shell.view(around, source_shell::say::<Msg>))
        })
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
