//! `game-console.ts`: one game's console. The engine with everything the games register on it, and where each command
//! runs: here, or at the server, which checks it again ([`crate::server`]).

mod binds;
mod client;
mod room;

use std::collections::BTreeSet;

use source_play::client::HudCommand;
use source_sim::Vec3;
use source_sim::game::data::STOCK_WEAPONS;
use source_sim::net::lobby::Arg;
use tf2_client::Game;
use tf2_client::cvars::{self, Cvar};
use tf2_client::settings::{Crosshair, Settings};

use crate::binds::Binds;
use crate::core::{Command, Commands, Completion, Console, Context, Level, Source};
use crate::cvar::{self, ARCHIVE, CHEAT, CLIENTDLL, Def, GAMEDLL, REPLICATED, Type};
use crate::files::{Files, Storage, cfg_name};
use crate::host::ConsoleHost;
use crate::net_graph::{Meter, Stats};
use crate::server::{self, ARG_MAX, CvarKind};
use crate::tokenize::length;
use crate::{entity_complete, settings_cvars};

/// What a game's console keeps besides the engine.
struct State {
    game: Game,
    binds: Binds,
    settings: Settings,
    cvars: Vec<Cvar>,
    /// The crosshair's shape to come back to after `crosshair 0`.
    last_style: Crosshair,
    started: bool,
    open: bool,
    forced: bool,
    touch_first: bool,
    third_person: bool,
    down: BTreeSet<String>,
    /// config.cfg is to be written again.
    dirty: bool,
}

/// The state with the game at hand, for as long as commands run.
struct On<'a> {
    state: &'a mut State,
    host: &'a mut dyn ConsoleHost,
}

pub struct GameConsole {
    console: Console,
    state: State,
    net: Meter,
}

/// What `give` knows in TF2: the pickups and every stock weapon's name.
pub fn give_items() -> Vec<String> {
    let weapons = STOCK_WEAPONS.values().flat_map(|w| w.per_class.values().map(|c| c.script_name.clone()));
    let all: BTreeSet<String> = server::PICKUPS.iter().map(|p| (*p).to_owned()).chain(weapons).collect();
    all.into_iter().collect()
}

impl State {
    fn enabled(&self) -> bool {
        self.forced || self.settings.has_console(self.touch_first)
    }

    fn set_open(&mut self, open: bool) {
        self.open = open && self.enabled();
    }

    /// The variables follow the settings record, silently.
    fn sync(&mut self, con: &mut Console) {
        if self.settings.crosshair.style != Crosshair::None {
            self.last_style = self.settings.crosshair.style;
        }
        for cv in &self.cvars {
            let value = if cv.name == "cl_crosshair_style" {
                self.last_style.word().to_owned()
            } else {
                cv.read(self.game, &self.settings)
            };
            con.set_quietly(cv.name, &value);
        }
    }

    /// A settings variable was set: the record takes it.
    fn write_setting(&mut self, con: &mut Console, name: &str) -> Option<Settings> {
        let cv = *self.cvars.iter().find(|c| c.name == name)?;
        let value = con.cvar(name)?.string().to_owned();
        let mut next = self.settings.clone();
        match name {
            "crosshair" if value == "0" => next.crosshair.style = Crosshair::None,
            "crosshair" => {
                if next.crosshair.style == Crosshair::None {
                    next.crosshair.style = self.last_style;
                }
            }
            "cl_crosshair_style" => {
                self.last_style = Crosshair::read(&value)?;
                if next.crosshair.style != Crosshair::None {
                    next.crosshair.style = self.last_style;
                }
            }
            _ => {
                cv.write(self.game, &mut next, &value);
            }
        }
        let changed = next != self.settings;
        self.settings = next;
        self.sync(con);
        changed.then(|| self.settings.clone())
    }
}

impl On<'_> {
    fn save(&mut self, settings: Settings) {
        self.state.settings = settings.clone();
        self.host.set_settings(settings);
    }

    /// Sends a server command or variable to whoever runs the match, which checks it again.
    fn forward_words(&mut self, con: &mut Console, name: &str, words: &[String]) {
        let mut bytes = name.bytes();
        let named = bytes.next().is_some_and(|c| c.is_ascii_lowercase())
            && name.len() <= 32
            && bytes.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_');
        if !named {
            return con.error(&format!("{name}: not a server command"));
        }
        if words.len() > 8 || words.iter().any(|w| length(w) > ARG_MAX) {
            return con.warn(&format!("{name}: too many or too long arguments (8 × {ARG_MAX} characters at most)"));
        }
        if !self.host.connected() {
            return con.warn(&format!("{name}: not connected to a server"));
        }
        let args = words.iter().map(|w| Arg::Str(w.clone())).collect();
        self.host.send(HudCommand::Extra { command: name.into(), args });
    }

    fn server_values(&self, name: &str, i: usize, argv: &[String]) -> Vec<String> {
        let list = |l: &[&str]| l.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let game = self.state.game;
        match name {
            "give" if i == 1 && game == Game::Tf2 => give_items(),
            "give" if i == 1 => list(server::sp_give_items(game)),
            "changelevel" | "map" if i == 1 => self.host.maps(),
            "tf_bot_add" => {
                let mut out = list(&["1", "3", "5"]);
                out.extend(list(&server::CLASS_WORDS));
                out.extend(list(&["red", "blue", "auto"]));
                out.extend(list(&server::DIFFICULTY_WORDS));
                out.push("noquota".into());
                out
            }
            "tf_bot_kick" | "tf_bot_kill" if i == 1 => {
                let mut out = list(&["all"]);
                out.extend(self.host.bot_names());
                out.extend(list(&server::CLASS_WORDS));
                out.extend(list(&["red", "blue"]));
                out
            }
            "mp_restartgame" if i == 1 => list(&["0", "5", "10"]),
            "ent_fire" if i == 1 => entity_complete::targets(self.host.entity_index().as_ref()),
            "ent_fire" if i == 2 => {
                let target = argv.get(1).map_or("", String::as_str);
                entity_complete::inputs(self.host.entity_index().as_ref(), target)
            }
            "portal_place" if i == 1 => list(&["0", "1"]),
            _ => Vec::new(),
        }
    }
}

impl Commands for On<'_> {
    fn run(&mut self, con: &mut Console, cx: &Context) {
        let name = cx.argv[0].to_lowercase();
        let game = self.state.game;
        // The client's own come first where a server command has the name for another game.
        let own = name == "impulse" || game == Game::Tf2 && matches!(name.as_str(), "changelevel" | "map");
        if let Some(spec) = server::command(&name, game).filter(|_| !own) {
            let words = &cx.argv[1..];
            // Usage errors print at once; the server checks everything again.
            if !spec.free
                && let Err(why) = server::check_args(spec, words)
            {
                return con.warn(&why);
            }
            return self.forward_words(con, spec.name, words);
        }
        if !self.bind_command(con, &name, cx) && !self.room_command(con, &name, cx) {
            self.client_command(con, &name, cx);
        }
    }

    fn complete(&mut self, con: &Console, name: &str, i: usize, argv: &[String]) -> Vec<String> {
        let name = name.to_lowercase();
        let game = self.state.game;
        let mut out = self.client_values(con, &name, i);
        if out.is_empty() && server::command(&name, game).is_some() {
            out = self.server_values(&name, i, argv);
        }
        out
    }

    fn cheats_allowed(&self, con: &Console) -> bool {
        con.cvar("sv_cheats").is_some_and(|c| c.bool())
    }

    fn forwards(&self) -> bool {
        true
    }

    fn forward(&mut self, con: &mut Console, name: &str, value: Option<&str>) {
        let words: Vec<String> = value.into_iter().map(str::to_owned).collect();
        self.forward_words(con, name, &words);
    }

    fn changed(&mut self, con: &mut Console, name: &str) {
        let Some(cv) = con.cvar(name) else { return };
        if cv.def.settings_backed {
            if let Some(next) = self.state.write_setting(con, name) {
                self.save(next);
            }
            return;
        }
        if cv.has(ARCHIVE) && !cv.has(GAMEDLL) {
            self.state.dirty = true;
        }
        if name == "fps_max" {
            let fps = cv.int();
            self.host.set_fps_max(if fps > 0 { fps.max(10) } else { 0 });
        }
    }

    fn config_lines(&self) -> Vec<String> {
        self.state.binds.config_lines()
    }
}

impl GameConsole {
    pub fn new(game: Game, storage: Box<dyn Storage>, settings: Settings, touch_first: bool) -> Self {
        let mut console = Console::new(Files::new(game.word(), storage));
        let mut state = State {
            game,
            binds: Binds::default(),
            cvars: cvars::all(game),
            last_style: if game == Game::Tf2 { Crosshair::Default } else { Crosshair::Cross },
            settings,
            started: false,
            open: false,
            forced: false,
            touch_first,
            third_person: false,
            down: BTreeSet::new(),
            dirty: false,
        };
        for cv in &state.cvars {
            console.register_cvar(settings_cvars::def(game, cv));
        }
        state.sync(&mut console);
        register_own(&mut console, game);
        register_server(&mut console, game);
        client::register(&mut console, game);
        binds::register(&mut console);
        if game == Game::Tf2 {
            room::register(&mut console);
        }
        Self { console, state, net: Meter::default() }
    }

    pub fn console(&self) -> &Console {
        &self.console
    }

    /// Runs `f` on the engine with the game at hand, then writes config.cfg if it is out of date.
    fn with<T>(&mut self, host: &mut dyn ConsoleHost, f: impl FnOnce(&mut Console, &mut On) -> T) -> T {
        let mut on = On { state: &mut self.state, host };
        let out = f(&mut self.console, &mut on);
        if on.state.dirty && on.state.started {
            on.state.dirty = false;
            self.console.write_config(&on, "config.cfg");
        }
        out
    }

    /// The game is there: takes its settings, and the first time runs config.cfg and autoexec.cfg.
    pub fn start(&mut self, host: &mut dyn ConsoleHost) {
        self.sync_settings(host.settings());
        let fps = self.cvar_int("fps_max");
        if fps > 0 {
            host.set_fps_max(fps.max(10));
        }
        self.net.reset();
        if self.state.started {
            return;
        }
        self.state.started = true;
        self.with(host, |con, on| {
            // Each goes before what is queued: asked for last, config.cfg runs first, then the player's autoexec.cfg.
            con.exec("autoexec.cfg", 0, true);
            con.exec("config.cfg", 0, true);
            con.execute(on);
        });
    }

    /// The settings changed elsewhere (the options).
    pub fn sync_settings(&mut self, settings: Settings) {
        self.state.settings = settings;
        self.state.sync(&mut self.console);
    }

    /// A line as the player typed it.
    pub fn submit(&mut self, line: &str, host: &mut dyn ConsoleHost) {
        self.with(host, |con, on| con.submit(on, line));
    }

    /// Runs text without echo, as a button does.
    pub fn run(&mut self, text: &str, host: &mut dyn ConsoleHost) {
        self.with(host, |con, on| con.run(on, text, Source::Bind));
    }

    /// Once for each frame: what `wait` held.
    pub fn frame(&mut self, host: &mut dyn ConsoleHost) {
        self.with(host, |con, on| con.frame(on));
    }

    /// A reply of the server's console; `level` as the event carries it.
    pub fn reply(&mut self, text: &str, level: i32, setang: Option<Vec3>, host: &mut dyn ConsoleHost) {
        let level = match level {
            1 => Level::Warn,
            2 => Level::Error,
            3 => Level::Success,
            _ => Level::Info,
        };
        self.console.print(text, level);
        if let Some(angles) = setang {
            host.set_view_angles(angles);
        }
    }

    /// A replicated variable of the server. No other variable is the server's to set.
    pub fn replicated(&mut self, name: &str, value: &str, host: &mut dyn ConsoleHost) {
        if !self.console.cvar(name).is_some_and(|c| c.has(GAMEDLL) && c.has(REPLICATED)) {
            return;
        }
        self.console.set_quietly(name, value);
        host.apply_replicated(name, value);
        if name == "sv_cheats" && value == "0" && self.state.third_person {
            self.state.third_person = false;
            host.set_third_person(false);
        }
    }

    pub fn print(&mut self, text: &str, level: Level) {
        self.console.print(text, level);
    }

    pub fn clear(&mut self) {
        self.console.clear();
    }

    pub fn complete(&mut self, line: &str, max: usize, host: &mut dyn ConsoleHost) -> Completion {
        let mut on = On { state: &mut self.state, host };
        self.console.complete(&mut on, line, max)
    }

    /// A key or mouse button with a console bind (not an action: those are the input's). True when it ran something.
    /// `suspended`: a menu or a chat line has the keys.
    pub fn key(&mut self, code: &str, down: bool, repeat: bool, suspended: bool, host: &mut dyn ConsoleHost) -> bool {
        let Some(command) = self.state.binds.get(code).map(str::to_owned) else { return false };
        if down {
            // One held already is swallowed.
            if repeat {
                return self.state.down.contains(code);
            }
            if self.state.open || suspended {
                return false;
            }
            self.state.down.insert(code.to_owned());
            self.run(&command, host);
            return true;
        }
        if !self.state.down.remove(code) {
            return false;
        }
        // A `+` bind runs its `-` form on release.
        if let Some(rest) = command.trim().strip_prefix('+') {
            self.run(&format!("-{rest}"), host);
        }
        true
    }

    /// Lets go of every `+` bind that is held (focus lost, console opened).
    pub fn release_keys(&mut self, host: &mut dyn ConsoleHost) {
        for code in self.state.down.clone() {
            self.key(&code, false, false, false, host);
        }
    }

    pub fn enabled(&self) -> bool {
        self.state.enabled()
    }
    pub fn is_open(&self) -> bool {
        self.state.open
    }
    pub fn set_open(&mut self, open: bool) {
        self.state.set_open(open);
    }
    pub fn toggle(&mut self) {
        self.state.set_open(!self.state.open);
    }
    /// `?console=1`: on for this visit, and open.
    pub fn force_open(&mut self) {
        self.state.forced = true;
        self.state.set_open(true);
    }
    pub fn set_touch_first(&mut self, touch: bool) {
        self.state.touch_first = touch;
    }
    pub fn third_person(&self) -> bool {
        self.state.third_person
    }
    pub fn cheats(&self) -> bool {
        self.console.cvar("sv_cheats").is_some_and(|c| c.bool())
    }
    pub fn binds(&self) -> &Binds {
        &self.state.binds
    }
    pub fn cvar_int(&self, name: &str) -> i32 {
        self.console.cvar(name).map_or(0, |c| c.int())
    }

    /// An input packet went out (`net_graph`).
    pub fn record_out(&mut self, bytes: usize) {
        self.net.record_out(bytes);
    }

    /// Call a few times a second.
    pub fn sample_net(&mut self, now: f64, host: &mut dyn ConsoleHost) -> Option<Stats> {
        self.net.sample(now, host.net_counters()?);
        self.net.stats()
    }

    pub fn read_file(&self, name: &str) -> String {
        self.console.files.read(name).unwrap_or_default()
    }

    /// The cfg editor's save.
    pub fn write_file(&mut self, name: &str, text: &str) -> bool {
        let ok = self.console.files.write(name, text);
        let shown = cfg_name(name).unwrap_or_else(|| name.into());
        if ok {
            self.console.success(&format!("Saved {shown}"));
        } else {
            self.console.error(&format!("Couldn't save {name} (storage unavailable, full or the name is invalid)"));
        }
        ok
    }
}

/// The variables of the page itself.
fn register_own(con: &mut Console, game: Game) {
    let int = |name: &str, default: &str, max: f64, flags: u32, values: &[&str], help: &str| Def {
        name: name.into(),
        kind: Type::Int,
        default: default.into(),
        min: Some(0.0),
        max: Some(max),
        flags,
        values: values.iter().map(|v| (*v).to_owned()).collect(),
        help: help.into(),
        ..Def::default()
    };
    let kept = ARCHIVE | CLIENTDLL;
    let net = "Draw the network graph: 1 fps / ping / traffic, 2 + loss and choke, 3 + frame timings, 4 + a frame-time graph.";
    con.register_cvar(int("net_graph", "0", 4.0, kept, &["0", "1", "2", "3", "4"], net));
    let fps = "Frame rate limiter (0 = the display rate).";
    con.register_cvar(int("fps_max", "0", 1000.0, kept, &["0", "30", "60", "120", "144"], fps));
    let view = int("r_drawviewmodel", "1", 1.0, kept, &[], "Draw the weapon in your hands.");
    con.register_cvar(Def { kind: Type::Bool, min: None, max: None, ..view });
    con.register_cvar(int("cl_showpos", "0", 1.0, CLIENTDLL, &[], "Draw your position, angles and speed."));
    if game != Game::Tf2 {
        let help = "Weapon selection switches at once (the only mode this game has).";
        con.register_cvar(Def { min: Some(1.0), ..int("hud_fastswitch", "1", 1.0, kept, &[], help) });
    }
}

/// The server's variables and commands, as this end knows them.
fn register_server(con: &mut Console, game: Game) {
    for spec in server::CVARS.iter().filter(|c| c.games.contains(&game)) {
        let (kind, values): (Type, &[&str]) = match spec.kind {
            CvarKind::Int => (Type::Int, &[]),
            CvarKind::Float => (Type::Float, &[]),
            CvarKind::Bool => (Type::Bool, &["0", "1"]),
            CvarKind::String(values) => (Type::String, values),
        };
        con.register_cvar(Def {
            name: spec.name.into(),
            kind,
            default: spec.default.into(),
            min: spec.range.map(|r| r.0),
            max: spec.range.map(|r| r.1),
            values: values.iter().map(|v| (*v).to_owned()).collect(),
            flags: spec.flags | cvar::GAMEDLL,
            help: spec.help.into(),
            ..Def::default()
        });
    }
    for spec in server::COMMANDS.iter().filter(|c| c.games.contains(&game)) {
        // `impulse` is the client's first (100 is the flashlight), and so is TF2's change of map.
        if spec.name == "impulse" || game == Game::Tf2 && matches!(spec.name, "changelevel" | "map") {
            continue;
        }
        let cheat = if spec.access == server::Access::Cheat { CHEAT } else { 0 };
        con.register(Command {
            name: spec.name.into(),
            help: spec.help.into(),
            flags: GAMEDLL | cheat,
            server_side: true,
        });
    }
}
