//! Counter-Strike: Global Offensive (`/csgo`): the menu in the shape of the game's own, and the game over it, offline
//! against bots, in a room of this page's own, or in somebody else's (`components/csgo-game/CsPlayPage.tsx`). The React
//! version has the same words and answers when Rust is turned off.

pub mod hud;
pub mod menu;
pub mod tables;
pub mod wheel;

use cs_client::GAME;
use cs_client::client::{CsClient, Look, Room, Session};
use kit::cx::Touch;
use kit::{Cx, Game, Html, Key, Live, Start, html};
use menu::{How, LEVELS, MAP, Menu, Mode, Panel};
use serde::{Deserialize, Serialize};
use source_play::online::{Heard, Wire};
use source_play::{Client, HudCommand, Settings};
use source_shell::{Around, Shell};
use source_sim::net::lobby::Arg;
use std::cell::RefCell;
use std::rc::Rc;
use tf2_client::menus::source::Index;
use tf2_net::hub::{Hub, Say};
use wheel::{Act, FOCUS, Open, slices};

pub static ART: tables::Art = {
    use kit::data::{List, Text};
    use tables::{Art, Icon};
    kit::table!("art")
};

/// Five on each side: bots fill the places offline.
const OFFLINE_BOTS: usize = 9;
const ROOM_PLAYERS: usize = 10;
/// How often a room looks after itself while the page is in the background.
const BEAT_MS: f64 = 100.0;
/// The most that a room's name has.
const ROOM_NAME: usize = 40;

pub fn t() -> kit::T {
    kit::use_t("c-tf2-game")
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Shell(source_shell::Msg),
    /// Opens a panel, or shuts it.
    Panel(Panel),
    Mode(Mode),
    How(How),
    Level(String),
    Go,
    Join(String),
    Refresh,
    Code(String),
    /// Joins by the code that was typed.
    Enter,
    Hud(Act),
    #[serde(skip)]
    Beat,
    #[serde(skip)]
    Hub(Live),
    #[serde(skip)]
    Index(Option<Box<Index>>),
}

impl From<source_shell::Msg> for Msg {
    fn from(msg: source_shell::Msg) -> Self {
        Self::Shell(msg)
    }
}

pub struct Csgo {
    pub(crate) shell: Shell,
    pub(crate) menu: Menu,
    pub(crate) open: Open,
    /// What the running game shows.
    pub look: Rc<RefCell<Look>>,
    pub(crate) member: bool,
    name: String,
    pub session: Option<Session>,
    hub: Hub,
    has_hub: bool,
    /// Between the hub and a room.
    pub wire: Rc<RefCell<Wire>>,
    /// The page's clock at the last frame.
    framed: f64,
}

kit::page!(Csgo);

impl Csgo {
    fn start(&mut self, session: Session, cx: &mut Cx<Msg>) {
        self.open = Open::default();
        *self.look.borrow_mut() = Look::default();
        self.session = Some(session.clone());
        if !matches!(session, Session::Offline(_)) {
            self.open_hub(cx);
            cx.later(BEAT_MS, Msg::Beat);
        }
        let (look, wire) = (self.look.clone(), self.wire.clone());
        let title = t().s("csgo_title", "Counter-Strike: Global Offensive");
        let make = move |settings: &Settings| -> Box<dyn Client> {
            Box::new(CsClient::new(session.clone(), settings.clone(), look.clone(), wire.clone()))
        };
        self.shell.play(title, Box::new(make), cx);
    }

    pub(crate) fn mode_label(&self) -> &'static str {
        match &self.session {
            Some(Session::Offline(room) | Session::Host(room)) if room.mode == "dm" => Mode::Dm.label(),
            Some(Session::Offline(_) | Session::Host(_)) => Mode::De.label(),
            _ => t().s("play_joining", "Joining server"),
        }
    }

    fn go(&mut self, cx: &mut Cx<Msg>) {
        let host = match self.menu.how {
            How::Offline => false,
            // The hub refuses anybody else too.
            How::Host if self.member => true,
            _ => return,
        };
        let name = if host {
            let name = t().with("play_room_default_name", "{{name}}’s server", &[("name", &self.name)]);
            name.chars().take(ROOM_NAME).collect()
        } else {
            "Offline".to_owned()
        };
        let room = Room {
            map: MAP.to_owned(),
            mode: self.menu.mode.word().to_owned(),
            name,
            players: if host { ROOM_PLAYERS } else { OFFLINE_BOTS + 1 },
            bots: if host { ROOM_PLAYERS - 2 } else { OFFLINE_BOTS },
            difficulty: self.menu.level as i32,
            player: self.name.clone(),
        };
        self.start(if host { Session::Host(room) } else { Session::Offline(room) }, cx);
    }

    fn join(&mut self, code: &str, cx: &mut Cx<Msg>) {
        if let Some(code) = menu::code(code).filter(|_| self.member) {
            self.start(Session::Join { code, player: self.name.clone() }, cx);
        }
    }

    fn open_hub(&mut self, cx: &mut Cx<Msg>) {
        if !self.has_hub {
            self.has_hub = true;
            cx.join("/socket/", Msg::Hub);
        }
    }

    fn in_room(&self) -> bool {
        self.shell.playing() && !matches!(self.session, None | Some(Session::Offline(_)))
    }

    /// What the room has for the hub.
    fn send(&mut self, cx: &mut Cx<Msg>) {
        for emit in std::mem::take(&mut self.wire.borrow_mut().asks) {
            if let Ok(data) = serde_json::from_str::<serde_json::Value>(&emit.data) {
                cx.emit(emit.event, &data);
            }
        }
        for (packet, reliable) in std::mem::take(&mut self.wire.borrow_mut().relayed) {
            cx.emit_bytes("tf2:p2p:relay", packet, !reliable);
        }
    }

    fn ask_rooms(&mut self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        struct Ask {
            offset: u32,
            game: &'static str,
        }
        if self.hub.is_connected() {
            cx.emit("tf2:rooms:list", &Ask { offset: 0, game: GAME });
        }
    }

    fn on_hub(&mut self, what: Live, cx: &mut Cx<Msg>) {
        let said = match &what {
            Live::Connected { .. } => Heard::Up,
            Live::Lost => Heard::Lost,
            Live::Event(name, data) => Heard::Event(name.clone(), data.clone()),
        };
        self.wire.borrow_mut().hear(said, self.in_room());
        match what {
            Live::Connected { .. } => {
                self.hub.connected(self.member);
                self.ask_rooms(cx);
            }
            Live::Lost => {
                self.hub.lost();
                // Without the hub there is nobody to join, and practice is still to be had.
                self.menu.rooms.list.get_or_insert_default();
            }
            Live::Event(name, data) => {
                let Ok(data) = serde_json::from_str(&data) else { return };
                if let Some(Say::Rooms(page)) = self.hub.on_hub(&name, &data, cx.now) {
                    self.menu.rooms.take(page.rooms);
                }
            }
        }
    }

    fn on_hud(&mut self, what: Act, cx: &mut Cx<Msg>) {
        match what {
            Act::Buy(on) => {
                self.open = Open { buy: on && self.may_buy(), scores: self.open.scores, ..Open::default() };
                self.hold_cursor();
                // Shut by the player it is the game's mouse again: a key and a press may take it.
                if !on && let Some(client) = self.shell.client() {
                    client.lock_pointer(true);
                }
            }
            Act::Pick(key) => {
                let Some(slice) = self.slices().into_iter().find(|slice| slice.key == key && !slice.off) else {
                    return;
                };
                if let Some(group) = slice.group {
                    self.turn_to(Some(group), cx);
                } else if let Some(client) = self.shell.client() {
                    client.command(HudCommand::Extra { command: "buy".into(), args: vec![Arg::Str(slice.command)] });
                }
            }
            Act::Over(at) => self.open.over = at,
            Act::Step(by) => {
                let n = self.slices().len().min(FOCUS.len()) as i32;
                if n > 0 {
                    let first = if by > 0 { 0 } else { n - 1 };
                    let at = self.open.over.map_or(first, |at| (at as i32 + by).rem_euclid(n)) as usize;
                    (self.open.over, self.open.focused) = (Some(at), true);
                    cx.focus(FOCUS[at]);
                }
            }
            Act::Back => self.turn_to(None, cx),
            Act::Scores(on) => self.open.scores = on,
        }
    }

    fn slices(&self) -> Vec<wheel::Slice> {
        let look = self.look.borrow();
        slices(&look, look.state.local.as_ref().map_or(0, |local| local.team), self.open.group)
    }

    /// Another wheel. The keyboard, where it is on one, goes to its first slice.
    fn turn_to(&mut self, group: Option<cs_client::buy::Group>, cx: &mut Cx<Msg>) {
        self.open.group = group;
        self.open.over = self.open.focused.then_some(0);
        if self.open.focused {
            cx.focus(FOCUS[0]);
        }
    }

    /// The wheel is used with the pointer, and the number keys choose in it.
    fn hold_cursor(&mut self) {
        let buys = self.buys();
        if let Some(client) = self.shell.client() {
            let mut input = client.input();
            (input.cursor, input.menu_open) = (buys, buys);
        }
    }
}

impl Game for Csgo {
    const ID: &'static str = "csgo";
    const NAME: &'static str = "Counter-Strike: Global Offensive";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        tf2_ui::shell(html! { main class="app-viewport" { div class="pano-root" {} } })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut shell = Shell::new(source_play::Game::Csgo, start);
        shell.invites = Some("/csgo");
        shell.skin = ("pano-vars pano-skin".to_owned(), String::new());
        shell.open(cx);
        cx.get("/api/csgo-game/assets/menu/index.json", |answer| Msg::Index(answer.found().map(Box::new)));
        let name = start.user.as_ref().and_then(|user| user.name.clone()).filter(|name| !name.is_empty());
        let mut page = Self {
            shell,
            menu: Menu::default(),
            open: Open::default(),
            look: Rc::default(),
            member: start.user.is_some(),
            name: name.unwrap_or_else(|| "Player".to_owned()),
            session: None,
            hub: Hub::default(),
            has_hub: false,
            wire: Rc::default(),
            framed: 0.0,
        };
        if let Some(code) = start.query("lobby").filter(|_| page.member) {
            page.join(code, cx);
            // It is used up: a reload does not go back into the room.
            cx.address("/csgo");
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
            Msg::Panel(panel) => {
                self.menu.panel = if self.menu.panel == Some(panel) { None } else { Some(panel) };
                self.shell.options.begin();
            }
            Msg::Mode(mode) => self.menu.mode = mode,
            Msg::How(how) => {
                if how == How::Browse && self.menu.how != how {
                    if self.has_hub {
                        self.ask_rooms(cx);
                    }
                    self.open_hub(cx);
                }
                self.menu.how = how;
            }
            Msg::Level(word) => {
                self.menu.level = LEVELS.iter().position(|level| *level == word).unwrap_or(self.menu.level);
            }
            Msg::Go => self.go(cx),
            Msg::Join(code) => self.join(&code, cx),
            Msg::Refresh => self.ask_rooms(cx),
            Msg::Code(text) => self.menu.rooms.code = text.to_uppercase(),
            Msg::Enter => {
                let code = self.menu.rooms.code.clone();
                self.join(&code, cx);
            }
            Msg::Hud(what) => self.on_hud(what, cx),
            Msg::Hub(what) => self.on_hub(what, cx),
            Msg::Beat if self.in_room() => {
                // A page in the background has no frames, and the others play on.
                if cx.now - self.framed > 2.0 * BEAT_MS {
                    self.shell.frame(cx);
                }
                cx.later(BEAT_MS, Msg::Beat);
            }
            Msg::Beat => {}
            Msg::Index(index) => self.menu.index = index.map(|index| *index),
        }
        self.send(cx);
    }

    fn view(&self) -> Html {
        let around = Around {
            loading: self.shell.loading().map(|load| self.loading_view(&load)),
            hud: self.shell.running().then(|| hud::view(&self.open, &self.look.borrow())),
            ..Around::default()
        };
        tf2_ui::shell(html! {
            main class="app-viewport" {
                h1 class="sr-only" { (t().s("csgo_title", "Counter-Strike: Global Offensive")) }
                (self.menu_view())
            }
            (self.shell.view(around, source_shell::say::<Msg>))
        })
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if !self.shell.running() || key.dialog {
            return None;
        }
        self.open.key(key, self.buys(), self.may_buy()).map(Msg::Hud)
    }
    fn key_up(&self, key: &Key) -> Option<Msg> {
        (key.code == "Tab" && self.open.scores).then_some(Msg::Hud(Act::Scores(false)))
    }
    fn touch(&self, touch: &Touch) -> Option<Msg> {
        self.shell.touch(touch).map(Msg::Shell)
    }

    fn moving(&self) -> bool {
        self.shell.playing()
    }
    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.framed = cx.now;
        self.shell.frame(cx);
        self.send(cx);
        // The wheel shuts by itself when the time is up, out of the zone, or dead; and stays shut.
        if self.open.buy && !self.buys() {
            self.open = Open { scores: self.open.scores, ..Open::default() };
            self.hold_cursor();
        }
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
