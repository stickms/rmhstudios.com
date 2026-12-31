//! The developer console of whatever game runs (`console/Console.tsx`, its half that is not drawn): it is made with the
//! first game of a page, and lends itself the game, the options and the keys.

use kit::cx::Cx;
use source_console::files::Storage;
use source_console::game::GameConsole;
use source_console::host::{Admin, Authority, ConsoleHost, Position};
use source_play::{Client, HudCommand, PrintLevel};
use source_sim::Vec3;
use tf2_client::Game;
use tf2_client::input::{Action, Source};
use tf2_client::settings::Settings;

use crate::console::{INPUT, Msg as Ask, Panel, Then};
use crate::run::Shell;
use crate::{Msg, web};

/// What the console asked of the page while it ran.
#[derive(Default)]
struct Wanted {
    settings: bool,
    edit: Option<String>,
    join: Option<String>,
    retry: bool,
}

struct Lend<'a> {
    game: Game,
    client: Option<&'a mut Box<dyn Client>>,
    settings: &'a mut Settings,
    wanted: &'a mut Wanted,
    rooms: bool,
    can_retry: bool,
}

impl ConsoleHost for Lend<'_> {
    fn connected(&self) -> bool {
        self.client.is_some()
    }
    fn send(&mut self, command: HudCommand) {
        if let Some(client) = &mut self.client {
            client.command(command);
        }
    }
    fn authority(&self) -> Authority {
        if matches!(self.game, Game::Hl2 | Game::Portal) {
            Authority::Single
        } else if self.client.as_ref().is_none_or(|client| client.is_authority()) {
            Authority::Listen
        } else {
            Authority::Remote
        }
    }
    fn settings(&self) -> Settings {
        self.settings.clone()
    }
    fn set_settings(&mut self, settings: Settings) {
        *self.settings = settings;
        self.wanted.settings = true;
    }
    fn hold(&mut self, action: Action, down: bool) {
        if let Some(client) = &self.client {
            client.input().hold(Source::Key, action, down);
        }
    }
    fn impulse(&mut self, action: Action) {
        if let Some(client) = &self.client {
            client.input().push(action, false);
        }
    }
    fn edit_file(&mut self, name: &str) {
        self.wanted.edit = Some(name.to_owned());
    }
    fn stats(&self) -> Option<source_play::client::Stats> {
        self.client.as_ref().map(|client| client.stats())
    }
    fn position(&self) -> Option<Position> {
        let [origin, angles, velocity] = self.client.as_ref()?.position()?;
        Some(Position { origin, angles, velocity })
    }
    fn set_third_person(&mut self, on: bool) {
        if let Some(client) = &mut self.client {
            client.third_person(on);
        }
    }
    fn set_view_angles(&mut self, angles: Vec3) {
        if let Some(client) = &mut self.client {
            client.look(angles);
        }
    }
    fn maps(&self) -> Vec<String> {
        source_play::files::maps(self.game).iter().map(|map| map.name.to_owned()).collect()
    }
    fn change_level(&mut self, map: &str) -> bool {
        self.client.as_mut().is_some_and(|client| client.change_level(map))
    }
    fn connect(&mut self, code: &str) {
        if self.rooms {
            self.wanted.join = Some(code.to_owned());
        }
    }
    fn retry(&mut self) -> bool {
        self.wanted.retry = self.can_retry;
        self.can_retry
    }
    /// Doors, passwords and a word of the server's have no place in the room's half yet.
    fn admin(&mut self, action: Admin) -> bool {
        match (action, &mut self.client) {
            (Admin::Kick(player), Some(client)) if client.seats().is_some() => {
                client.kick(player);
                true
            }
            _ => false,
        }
    }
    fn is_admin(&self) -> bool {
        self.client.as_ref().is_some_and(|client| client.seats().is_some())
    }
    fn players(&self) -> Vec<(i32, String)> {
        let seats = self.client.as_ref().and_then(|client| client.seats()).unwrap_or_default();
        seats.into_iter().map(|seat| (seat.player_id, seat.name)).collect()
    }
    fn bot_names(&self) -> Vec<String> {
        let rows = self.client.as_ref().map(|client| client.hud().scoreboard.clone()).unwrap_or_default();
        rows.into_iter().filter(|row| row.bot).map(|row| row.name).collect()
    }
    fn local_team(&self) -> Option<i32> {
        self.client.as_ref()?.hud().local.as_ref().map(|local| local.team)
    }
}

/// The browser's, which may be full or forbidden.
struct Kept;

impl Storage for Kept {
    fn get(&self, key: &str) -> Option<String> {
        web::kept(key)
    }
    fn set(&mut self, key: &str, value: &str) -> bool {
        web::keep(key, value)
    }
    fn remove(&mut self, key: &str) {
        web::forget(key);
    }
}

pub(crate) struct Dev {
    pub con: GameConsole,
    pub panel: Panel,
    /// How it was when the game last heard.
    was_open: bool,
}

impl Dev {
    pub fn new(game: Game, settings: &Settings, touch: bool, forced: bool) -> Self {
        let mut con = GameConsole::new(game, Box::new(Kept), settings.clone(), touch);
        let mut panel = Panel::default();
        panel.attach(&mut con);
        if forced {
            con.force_open();
        }
        Self { con, panel, was_open: false }
    }
}

impl Shell {
    /// Runs `f` with the console and what it is lent, then does what it asked of the page.
    fn with_console<M: From<Msg> + 'static, T>(
        &mut self,
        cx: &mut Cx<M>,
        f: impl FnOnce(&mut Dev, &mut dyn ConsoleHost) -> T,
    ) -> Option<T> {
        let mut wanted = Wanted::default();
        let dev = self.dev.as_mut()?;
        let mut lend = Lend {
            game: self.game,
            can_retry: self.run.is_some(),
            client: self.run.as_mut().map(|run| &mut run.client),
            settings: &mut self.settings,
            wanted: &mut wanted,
            rooms: self.invites.is_some(),
        };
        let out = f(dev, &mut lend);
        if let Some(file) = &wanted.edit {
            dev.panel.edit(file, &mut dev.con);
        }
        web::bound(dev.con.binds().entries().into_iter().map(|(code, _)| code.to_owned()).collect());
        if wanted.settings {
            self.changed(cx);
        }
        self.follow_console(cx);
        if wanted.retry {
            cx.later(0.0, Msg::Retry.into());
        }
        if let Some((path, code)) = self.invites.zip(wanted.join) {
            self.leave();
            cx.go(&[path, "?lobby=", &code].concat());
        }
        Some(out)
    }

    /// The game has the keys and the mouse, or the console has.
    fn follow_console<M: 'static>(&mut self, cx: &mut Cx<M>) {
        let (touches, alone) = (self.touches(), matches!(self.game, Game::Hl2 | Game::Portal));
        let (Some(dev), Some(run)) = (&mut self.dev, &mut self.run) else { return };
        let open = dev.con.is_open();
        if open == std::mem::replace(&mut dev.was_open, open) {
            return;
        }
        let paused = run.pause.is_some();
        run.client.input().suspended = open || paused;
        if alone {
            run.client.command(HudCommand::Pause(open || paused));
        }
        if open {
            run.client.input().release_all();
            run.client.lock_pointer(false);
            cx.focus(INPUT);
        } else {
            dev.panel.closed();
            if !paused && !touches {
                run.client.lock_pointer(true);
            }
        }
    }

    pub(crate) fn console_open(&self) -> bool {
        self.dev.as_ref().is_some_and(|dev| dev.con.is_open()) && self.run.is_some()
    }

    /// The game runs for the first time, or again.
    pub(crate) fn start_console<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        if self.dev.is_none() {
            self.dev = Some(Dev::new(self.game, &self.settings, self.device.touch, self.wants_console));
        }
        self.with_console(cx, |dev, host| dev.con.start(host));
    }

    pub(crate) fn console_frame<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        if self.dev.as_ref().is_some_and(|dev| dev.con.console().pending() > 0) {
            self.with_console(cx, |dev, host| dev.con.frame(host));
        }
    }

    /// The game said a line, or that a variable of its half is another.
    pub(crate) fn console_said(&mut self, text: &str, level: PrintLevel) {
        use source_console::core::Level;
        let level = match level {
            PrintLevel::Info => Level::Info,
            PrintLevel::Warn => Level::Warn,
            PrintLevel::Error => Level::Error,
            PrintLevel::Success => Level::Success,
        };
        if let Some(dev) = &mut self.dev {
            dev.con.print(text, level);
        }
    }
    pub(crate) fn console_heard<M: From<Msg> + 'static>(&mut self, name: &str, value: &str, cx: &mut Cx<M>) {
        self.with_console(cx, |dev, host| dev.con.replicated(name, value, host));
    }

    /// A key that the console has something for.
    pub(crate) fn console_key<M: From<Msg> + 'static>(&mut self, code: &str, down: bool, repeat: bool, cx: &mut Cx<M>) {
        let suspended = self.run.as_ref().is_none_or(|run| run.client.input().suspended);
        if code != "Backquote" {
            self.with_console(cx, |dev, host| dev.con.key(code, down, repeat, suspended, host));
            return;
        }
        if !down || repeat || !self.running() {
            return;
        }
        self.with_console(cx, |dev, host| {
            // The pause menu or a line of chat has the keys: it waits, but can always shut.
            if dev.con.enabled() && (dev.con.is_open() || !suspended) {
                dev.con.release_keys(host);
                dev.con.toggle();
            }
        });
    }

    /// From the pause menu.
    pub(crate) fn open_console<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        self.with_console(cx, |dev, _| dev.con.set_open(true));
    }
    pub(crate) fn has_console(&self) -> bool {
        self.dev.as_ref().is_some_and(|dev| dev.con.enabled())
    }

    pub(crate) fn on_console<M: From<Msg> + 'static>(&mut self, ask: Ask, cx: &mut Cx<M>) {
        let then = self.with_console(cx, |dev, host| dev.panel.update(ask, &mut dev.con, host));
        match then {
            Some(Then::Copy(text)) => cx.copy(&text, |done| Msg::Console(Ask::Copied(done)).into()),
            Some(Then::Nothing | Then::Closed) | None => {}
        }
    }

    /// `net_graph` and `cl_showpos`, for the HUD's element.
    pub(crate) fn graph(&self) -> Option<kit::Html> {
        let (dev, run) = (self.dev.as_ref()?, self.run.as_ref()?);
        let level = dev.con.cvar_int("net_graph");
        let shown = dev.con.cvar_int("cl_showpos") > 0;
        if level <= 0 && !shown {
            return None;
        }
        let at = run.client.position().filter(|_| shown);
        let position = at.map(|[origin, angles, velocity]| Position { origin, angles, velocity });
        let stats = run.client.stats();
        crate::console::graph(&crate::console::Graph { level, position, stats: Some(&stats), ..Default::default() })
    }

    /// The options changed, not by the console.
    pub(crate) fn tell_console(&mut self) {
        if let Some(dev) = &mut self.dev {
            dev.con.sync_settings(self.settings.clone());
        }
    }
}
