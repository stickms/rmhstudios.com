use kit::cx::Touch;
use kit::{Cx, Html, Start, html};
use serde::de::DeserializeOwned;
use source_play::{Client, ClientEvent, Connection, HudCommand};
use source_play::{LoadStage, Phase, StageState, Trouble};
use tf2_client::Game;
use tf2_client::input::{Action, key_label};
use tf2_client::settings::{self, Settings, Switch};
use tf2_net::load::STAGES;
use tf2_net::session::SeatInfo;
use tf2_net::words::Path;
use tf2_ui::{Btn, IconBtn, Kind, Size, icons};

use crate::devconsole::Dev;
use crate::files::Files;
use crate::options::{On, Options, Then};
use crate::touch::{Fingers, extra};
use crate::web::{self, Device};
use crate::{Msg, To, art, hud, t, touch};

/// Makes the game's client, again after an error.
pub type Make = Box<dyn Fn(&Settings) -> Box<dyn Client>>;

/// What may be open over the game.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pause {
    List,
    Options,
}

pub(crate) struct Run {
    pub client: Box<dyn Client>,
    make: Make,
    title: String,
    /// Which try it is: each has a canvas of its own.
    turn: u32,
    phase: Phase,
    locked: bool,
    connection: Connection,
    room: Option<String>,
    copied: bool,
    pub pause: Option<Pause>,
    /// When it last shut: Escape may come twice, as a key and as the end of the lock.
    shut: f64,
    /// A menu of the HUD has the keys or the mouse.
    busy: bool,
    menu: bool,
    /// "Turn your device" was put away.
    upright: bool,
    fingers: Fingers,
}

/// What a game's page puts into the shell. All of it may be left out.
#[derive(Default)]
pub struct Around {
    /// The game's own loading screen, for the plain one.
    pub loading: Option<Html>,
    /// Over the picture and under the controls.
    pub hud: Option<Html>,
    /// Beside the button for the full screen, while the mouse is not the game's.
    pub corner: Option<Html>,
    /// Classes for the HUD's element.
    pub theme: &'static str,
}

/// How far loading is, for a game's own loading screen.
pub struct Loading {
    pub title: String,
    /// 0 to 1.
    pub share: f64,
    /// The part that is loading now.
    pub stage: &'static str,
}

pub struct Shell {
    pub game: Game,
    pub settings: Settings,
    pub device: Device,
    pub options: Options,
    /// The game's words, once they are here.
    pub files: Option<Files>,
    /// Classes and properties of CSS that give the dialogs the game's look.
    pub skin: (String, String),
    /// Where an invitation leads (`/csgo`), for a game with rooms.
    pub invites: Option<&'static str>,
    /// The page hears what is asked for once (a key, a pad, a finger) through [`Shell::asked`].
    pub listens: bool,
    /// A menu of the page's takes the menu's key.
    pub takes_menu: bool,
    asked: Vec<Action>,
    hint: bool,
    turns: u32,
    pub(crate) run: Option<Run>,
    pub(crate) dev: Option<Dev>,
    /// `?console=1`.
    pub(crate) wants_console: bool,
}

const HINT: &str = "rmh-tf2-ctrlw-hint";

fn stage_name(stage: LoadStage) -> &'static str {
    let t = t();
    match stage {
        LoadStage::Connect => t.s("play_stage_connect", "Connecting"),
        LoadStage::Map => t.s("play_stage_map", "Map"),
        LoadStage::Textures => t.s("play_stage_textures", "Textures"),
        LoadStage::Models => t.s("play_stage_models", "Models"),
        LoadStage::Sounds => t.s("play_stage_sounds", "Sounds"),
        LoadStage::World => t.s("play_stage_world", "World"),
    }
}

fn trouble(of: Trouble) -> &'static str {
    let t = t();
    match of {
        Trouble::WebGl => {
            t.s("play_error_webgl", "This browser or device cannot run the game: WebGL 2 is not available.")
        }
        Trouble::MapMissing => t.s("play_error_map_missing", "This map has not been published yet."),
        Trouble::MapFailed => t.s("play_error_map_failed", "The map could not be loaded."),
        Trouble::Network => {
            t.s("play_error_network", "The connection failed while loading. Check your network and try again.")
        }
        Trouble::Kicked => {
            t.s("play_error_kicked", "You were removed from the server: the room closed or its match stopped.")
        }
        Trouble::Room => {
            t.s("play_error_room", "The server refused the room. It may be full, closed or unavailable.")
        }
        Trouble::HostLeft => t.s(
            "play_error_host_left_migration",
            "The host left and nobody could take the match over, so it ended.",
        ),
        Trouble::AuthRequired => t.s(
            "play_error_auth",
            "Online play needs an account. Sign in, then join again — offline practice works without one.",
        ),
        Trouble::PeerConnect => t.s(
            "play_error_p2p_connect",
            "Could not reach the host, directly or through our relay. Their network may block it, or the relay is full.",
        ),
        Trouble::WrongGame => t.s(
            "play_error_wrong_game",
            "This room belongs to a different game on this site. Open it from that game’s own page.",
        ),
        Trouble::ContextLost => {
            t.s("play_error_context", "The graphics device was reset. Reload the game to continue.")
        }
        Trouble::Unknown => t.s("play_error_unknown", "Something went wrong while running the game."),
    }
}

/// Crouching with Ctrl while W walks on would close the tab: the first of these that nothing has.
fn free_key(settings: &Settings) -> Option<&'static str> {
    let used = |key: &str| settings.keybinds.0.iter().any(|(_, keys)| keys.iter().any(|had| had == key));
    ["ShiftLeft", "KeyC", "AltLeft"].into_iter().find(|key| !used(key))
}
fn is_ctrl(key: &str) -> bool {
    matches!(key, "ControlLeft" | "ControlRight")
}

impl Shell {
    pub fn new(game: Game, start: &Start) -> Self {
        let device = web::device();
        Self {
            game,
            settings: Settings::read(start.read(&settings::key(game)).as_deref(), game),
            hint: !device.locks_keys && start.read(HINT).as_deref() != Some("1"),
            device,
            options: Options::default(),
            files: None,
            skin: Default::default(),
            invites: None,
            listens: false,
            takes_menu: false,
            asked: Vec::new(),
            turns: 0,
            run: None,
            dev: None,
            wants_console: start.query("console").is_some_and(|on| on == "1"),
        }
    }

    /// Once, as the page begins.
    pub fn open<M: From<Msg> + 'static>(&self, cx: &mut Cx<M>) {
        let game = self.game;
        cx.attach(|say| tf2_ui::page::attach(say, |_, _, _| {}), |what| Msg::Heard(what).into());
        cx.run(move |send| {
            let send: web::Send = std::rc::Rc::new(move |msg| send(msg.into()));
            web::listen(send.clone());
            web::files(game, send);
        });
    }

    /// Starts a game.
    pub fn play<M: From<Msg> + 'static>(&mut self, title: &str, make: Make, cx: &mut Cx<M>) {
        self.leave();
        self.start(title.to_owned(), make, cx);
    }

    fn start<M: From<Msg> + 'static>(&mut self, title: String, make: Make, _cx: &mut Cx<M>) {
        self.turns += 1;
        let mut client = make(&self.settings);
        client.start();
        self.run = Some(Run {
            client,
            make,
            title,
            turn: self.turns,
            phase: Phase::Loading,
            locked: false,
            connection: Connection::Connecting,
            room: None,
            copied: false,
            pause: None,
            shut: f64::NEG_INFINITY,
            busy: false,
            menu: false,
            upright: false,
            fingers: Fingers::default(),
        });
    }

    /// A game is there, loading and broken ones too: the page's `moving`.
    pub fn playing(&self) -> bool {
        self.run.is_some()
    }
    /// It runs: the page's `playing`.
    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.phase == Phase::Running)
    }
    pub fn client(&mut self) -> Option<&mut (dyn Client + 'static)> {
        self.run.as_mut().map(|run| run.client.as_mut())
    }
    pub fn input(&self) -> Option<std::cell::RefMut<'_, tf2_client::input::Input>> {
        self.run.as_ref().map(|run| run.client.input())
    }
    /// What the running game shows, for a page's own HUD.
    pub fn hud(&self) -> Option<&tf2_client::hud::State> {
        self.run.as_ref().map(|run| run.client.hud())
    }
    /// What was asked for since the page last looked.
    pub fn asked(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.asked)
    }
    /// The pause menu or the console has the keys.
    pub fn is_paused(&self) -> bool {
        self.console_open() || self.run.as_ref().is_some_and(|run| run.pause.is_some())
    }
    fn heard(&mut self, action: Action, now: f64) {
        if action == Action::Menu && !(self.takes_menu && !self.is_paused()) {
            self.menu_key(now);
        } else if self.listens {
            self.asked.push(action);
        }
    }
    pub fn sharpness(&self) -> f64 {
        self.run.as_ref().map_or(1.0, |run| run.client.sharpness())
    }

    pub fn leave(&mut self) {
        (self.takes_menu, self.asked) = (false, Vec::new());
        if let Some(mut run) = self.run.take() {
            run.client.stop();
            web::guard(false);
        }
    }

    /// The touch controls are on the screen.
    pub fn touches(&self) -> bool {
        match self.settings.touch.mode {
            Switch::On => true,
            Switch::Off => false,
            Switch::Auto => self.device.touch,
        }
    }

    fn pause(&mut self, to: Option<Pause>, now: f64) {
        let touches = self.touches();
        let Some(run) = &mut self.run else { return };
        let (was, is) = (run.pause.is_some(), to.is_some());
        if to == Some(Pause::Options) && run.pause != to {
            self.options.begin();
        }
        run.pause = to;
        if was == is {
            return;
        }
        run.client.input().suspended = is;
        run.client.command(HudCommand::Pause(is));
        if is {
            run.fingers.end(&mut run.client.input());
        } else {
            run.shut = now;
            web::key(None);
            // Where the browser wants a press for it, the game asks for one.
            if !touches {
                run.client.lock_pointer(true);
            }
        }
    }

    /// The menu's key, by whatever device.
    fn menu_key(&mut self, now: f64) {
        let Some(run) = &self.run else { return };
        if run.pause.is_some() {
            self.pause(None, now);
        } else if now - run.shut > 300.0 {
            self.pause(Some(Pause::List), now);
        }
    }

    pub(crate) fn changed<M: 'static>(&mut self, cx: &mut Cx<M>) {
        cx.store(&settings::key(self.game), &self.settings.write());
        if let Some(run) = &mut self.run {
            run.client.settings_changed(self.settings.clone());
        }
    }

    pub fn update<M: From<Msg> + DeserializeOwned + 'static>(&mut self, msg: Msg, cx: &mut Cx<M>) {
        match msg {
            Msg::Options(msg) => match self.options.update(msg, self.game, &mut self.settings) {
                Then::Nothing => {}
                Then::Changed => {
                    self.changed(cx);
                    self.tell_console();
                }
                Then::Deaf => cx.run(|_| web::key(None)),
                Then::Listen => {
                    let row = self.options.binding.as_ref().map(|(_, row)| row.clone()).unwrap_or_default();
                    cx.run(move |send| {
                        let key = Box::new(|code| Msg::Options(crate::options::Msg::Key(code)));
                        web::key(Some((row, key, std::rc::Rc::new(move |msg| send(msg.into())))));
                    });
                }
                Then::Full => cx.run(|_| web::full(true)),
            },
            Msg::Play => {
                if let Some(run) = &mut self.run {
                    run.client.lock_pointer(true);
                }
            }
            Msg::Resume => self.pause(None, cx.now),
            Msg::Settings(on) => {
                self.pause(Some(if on { Pause::Options } else { Pause::List }), cx.now);
            }
            Msg::Leave => self.leave(),
            Msg::Retry => {
                if let Some(mut run) = self.run.take() {
                    run.client.stop();
                    self.start(run.title, run.make, cx);
                }
            }
            Msg::Full => cx.run(|_| web::full(false)),
            Msg::Upright => {
                if let Some(run) = &mut self.run {
                    run.upright = true;
                }
            }
            Msg::Players => self.pause(Some(Pause::List), cx.now),
            Msg::Kick(player) => {
                if let Some(run) = &mut self.run {
                    run.client.kick(player);
                }
            }
            Msg::Invite => {
                let room = self.run.as_ref().and_then(|run| run.room.clone());
                if let Some((path, room)) = self.invites.zip(room) {
                    let to = Start::address_of(&[path, "?lobby=", &room].concat());
                    cx.copy(&to, |done| Msg::Copied(done).into());
                }
            }
            Msg::Copied(done) => {
                if let Some(run) = &mut self.run {
                    run.copied = done;
                    cx.later(2000.0, Msg::CopiedLong.into());
                }
            }
            Msg::CopiedLong => {
                if let Some(run) = &mut self.run {
                    run.copied = false;
                }
            }
            Msg::Hint(other) => {
                self.hint = false;
                cx.store(HINT, "1");
                if let Some(key) = free_key(&self.settings).filter(|_| other) {
                    let mut keys = self.settings.keybinds.keys(Action::Duck).to_vec();
                    keys.retain(|key| !is_ctrl(key));
                    keys.push(key.to_owned());
                    self.settings.keybinds.set(Action::Duck, keys);
                    self.changed(cx);
                    self.tell_console();
                }
            }
            Msg::OpenConsole => {
                self.pause(None, cx.now);
                self.open_console(cx);
            }
            Msg::Console(ask) => self.on_console(ask, cx),
            Msg::Key { code, down, repeat } => self.console_key(&code, down, repeat, cx),
            Msg::Sized => self.device = web::device(),
            Msg::Files(files) => self.files = Some(*files),
            // What stands in the markup (`data-escape`) is a message of the page.
            Msg::Heard(what) => {
                if let Some(msg) = tf2_ui::page::said(&what) {
                    cx.later(0.0, msg);
                }
            }
            Msg::Touch(touch) => self.finger(&touch, cx),
            Msg::Away => {
                // A match with others goes on.
                if matches!(self.game, Game::Hl2 | Game::Portal) && self.running() {
                    self.pause(Some(Pause::List), cx.now);
                }
            }
        }
    }

    /// The page's `touch`.
    pub fn touch(&self, touch: &Touch) -> Option<Msg> {
        self.playing().then(|| Msg::Touch(touch.clone()))
    }

    fn finger<M: 'static>(&mut self, touch: &Touch, cx: &mut Cx<M>) {
        let Some(run) = &mut self.run else { return };
        let then = run.fingers.touch(&touch.on, touch.id, touch.up, self.game, &mut run.client.input());
        if then != touch::Then::Nothing && self.settings.touch.haptics && self.device.haptics {
            cx.vibrate(8);
        }
        match then {
            touch::Then::Menu => self.heard(Action::Menu, cx.now),
            touch::Then::Asked(action) => self.heard(action, cx.now),
            _ => {}
        }
    }

    /// The page's `frame`.
    pub fn frame<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        let Some(run) = &mut self.run else { return };
        let menu = run.menu || run.pause.is_some();
        let on = (&self.settings, &self.device.screen);
        run.fingers.follow(&cx.hands.fingers, menu, self.game, on, &mut run.client.input());
        run.client.frame(cx.now);
        {
            let input = run.client.input();
            run.menu = input.menu_open;
            run.busy = input.menu_open || input.suspended || input.cursor;
        }
        let phase = run.client.phase();
        if phase != run.phase {
            run.phase = phase;
            web::guard(phase == Phase::Running);
            if phase == Phase::Running {
                self.device = web::device();
                self.start_console(cx);
            }
        }
        self.console_frame(cx);
        let events = self.run.as_mut().map(|run| run.client.events()).unwrap_or_default();
        for event in events {
            let Some(run) = &mut self.run else { return };
            match event {
                ClientEvent::Asked(action) => self.heard(action, cx.now),
                ClientEvent::Lock(on) => run.locked = on,
                ClientEvent::Connection(now) => run.connection = now,
                ClientEvent::Room(code) => run.room = Some(code),
                ClientEvent::Print(text, level) => self.console_said(&text, level),
                ClientEvent::Cvar(name, value) => self.console_heard(&name, &value, cx),
                ClientEvent::Exit => self.leave(),
                _ => {}
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&mut self, on: &kit::browser::Canvas) {
        let screen = &mut self.device.screen;
        (screen.w, screen.h) = (on.width, on.height);
        if let Some(run) = &mut self.run {
            run.client.draw(on);
        }
    }

    /// How far loading is, while it is.
    pub fn loading(&self) -> Option<Loading> {
        let run = self.run.as_ref().filter(|run| run.phase == Phase::Loading)?;
        let progress = run.client.progress();
        let title = if progress.title.is_empty() { &run.title } else { &progress.title };
        let waits =
            |stage: &&LoadStage| matches!(progress.stage(**stage).state, StageState::Pending | StageState::Active);
        let stage = STAGES.iter().find(waits).map_or("", |stage| stage_name(*stage));
        Some(Loading { title: title.clone(), share: progress.fraction(), stage })
    }

    /// The options, for a menu of the page's own.
    pub fn options_view(&self, to: To) -> Html {
        let on = On {
            game: self.game,
            settings: &self.settings,
            files: self.files.as_ref(),
            full: self.device.full,
            can_full: self.device.can_full,
        };
        self.options.view(&on, to)
    }

    /// The whole of a game that is there, in a layer over the page. Nothing without one.
    pub fn view(&self, around: Around, to: To) -> Html {
        html! { @if let Some(run) = &self.run { (self.stage(run, around, to)) } }
    }

    fn stage(&self, run: &Run, around: Around, to: To) -> Html {
        let (t, touches) = (t(), self.touches());
        let running = run.phase == Phase::Running;
        let upright = running && self.device.touch && self.device.upright && !run.upright;
        let prompt =
            !self.console_open() && running && !self.device.touch && !run.locked && !run.busy && run.pause.is_none();
        html! {
            div class="tf2g-play-layer" data-key={ "run-" (run.turn) } {
                div class="tf2g-stage relative h-full w-full overflow-hidden bg-black text-app-text" data-touch=[self.device.touch.then_some("true")]
                    data-game=(self.game.word()) data-phase=(run.phase.word()) {
                    canvas data-canvas class="absolute inset-0 block h-full w-full" role="img" aria-label=(t.s("play_canvas_label", "Game view")) {}
                    // The mouse is the client's to take and to give back; without this the kit would give it back.
                    span hidden data-look {}
                    @if running {
                        (self.over(run, &around, touches, to))
                        @if prompt { (self.prompt(run, &around, to)) }
                        @if !self.device.touch { (self.hint(to)) }
                        @if run.connection == Connection::Reconnecting {
                            div class="tf2g-play-banner" role="status" { (t.s("play_reconnecting", "Connection lost — reconnecting…")) }
                        }
                    }
                    @if upright {
                        section class="tf2g-play-screen" data-key="turn" aria-labelledby="tf2g-rotate-title" {
                            (art::icon("Smartphone", "size-10 rotate-90 text-app-accent-text"))
                            h2 id="tf2g-rotate-title" class="tf2hud-title text-2xl" { (t.s("play_rotate_title", "Turn your device")) }
                            p class="max-w-xs text-center text-sm text-app-text-muted" {
                                (t.s("play_rotate_body", "The game is laid out for landscape. Hold your phone sideways to play."))
                            }
                            button type="button" class="tf2g-play-button" data-do=(to(Msg::Upright)) { (t.s("play_rotate_dismiss", "Play in portrait anyway")) }
                        }
                    }
                    @match run.phase {
                        Phase::Loading => {
                            @match around.loading {
                                Some(own) => { div class="tf2g-load-layer" data-key="load" role="status" aria-live="polite" { (own) } }
                                None => { (self.load(run, to)) }
                            }
                        }
                        Phase::Error => { (Self::broken(run, to)) }
                        Phase::Ended => {
                            section class="tf2g-play-screen" data-key="end" aria-labelledby="tf2g-end-title" {
                                h2 id="tf2g-end-title" class="tf2hud-title text-3xl" { (t.s("play_end_title", "End of the demo")) }
                                p class="max-w-sm text-center text-sm text-app-text-muted" {
                                    (t.s("play_end_body", "That is everything this demo includes. Thanks for playing."))
                                }
                                button type="button" class="tf2g-play-button" data-do=(to(Msg::Leave)) { (t.s("play_end_back", "Back to the menu")) }
                            }
                        }
                        Phase::Running => { }
                    }
                }
            }
        }
    }

    /// The HUD's element (`GameHud.tsx`): what the game shows, the touch controls, and the pause menu on top.
    fn over(&self, run: &Run, around: &Around, touches: bool, to: To) -> Html {
        let state = run.client.hud();
        let unit = self.device.screen.unit();
        let menu_unit = if touches { unit.max(1.0) } else { unit };
        let [unit, menu_unit] = [unit, menu_unit].map(kit::js::short);
        let look = hud::Look { settings: &self.settings, screen: &self.device.screen, touch: touches };
        html! {
            div class={ "tf2g-hud app-theme tf2hud-theme " (around.theme) } style={ "--u:" (unit) "px;--u-menu:" (menu_unit) "px" } data-game=(self.game.word())
                data-calm=(self.settings.reduced_flashing) data-touch=[touches.then_some("true")] {
                div class="tf2g-safe-probe" aria-hidden="true" {}
                (hud::view(state, look))
                @if let Some(own) = &around.hud { (own) }
                @if touches && run.pause.is_none() {
                    (run.fingers.view(state, &self.settings, run.menu, self.touch_row(run, to)))
                }
                (hud::fps(state, &self.settings))
                @if let Some(graph) = self.graph() { (graph) }
                @if let Some(dev) = self.dev.as_ref().filter(|dev| dev.con.is_open()) {
                    (dev.panel.view(&dev.con, &|ask| to(Msg::Console(ask))))
                }
                @if let Some(pause) = run.pause { (self.paused(pause, to)) }
            }
        }
    }

    /// A phone has no corner to spare: the whole screen and the invitation are in the row of the touch controls.
    fn touch_row(&self, run: &Run, to: To) -> Html {
        html! {
            @if run.room.is_some() {
                (extra("invite", t().s("play_invite", "Copy the invite link"), Self::copied(run, ""), Msg::Invite, to))
            }
            @if self.device.can_full { (extra("full", self.full_name(), self.full_icon(""), Msg::Full, to)) }
        }
    }
    fn copied(run: &Run, class: &str) -> Html {
        tf2_ui::icon(if run.copied { icons::CHECK } else { icons::LINK_2 }, class)
    }
    fn full_name(&self) -> &'static str {
        if self.device.full {
            t().s("play_exit_fullscreen", "Exit full screen")
        } else {
            t().s("play_fullscreen", "Full screen")
        }
    }
    fn full_icon(&self, class: &str) -> Html {
        if self.device.full { art::icon("Shrink", class) } else { tf2_ui::icon(icons::EXPAND, class) }
    }

    fn prompt(&self, run: &Run, around: &Around, to: To) -> Html {
        let t = t();
        let invite = t.s("play_invite", "Copy the invite link");
        html! {
            button type="button" class="tf2g-play-prompt" data-key="prompt" data-do=(to(Msg::Play)) {
                (art::icon("MousePointer2", "size-6"))
                span class="tf2hud-title text-2xl" { (t.s("play_click_to_play", "Click to play")) }
                span class="tf2g-play-prompt-hint text-xs" {
                    (t.s("play_click_hint", "The mouse aims while captured. Press Esc for the menu."))
                }
            }
            div class="tf2g-play-corner" data-key="corner" {
                @if let Some(room) = &run.room {
                    button type="button" class="tf2g-play-chip tf2g-play-chip-wide" data-do=(to(Msg::Invite)) aria-label=(invite) title=(invite) {
                        (Self::copied(run, "size-4"))
                        span class="font-mono text-xs" { (room) }
                    }
                }
                @if let Some(seats) = run.client.seats() {
                    button type="button" class="tf2g-play-chip tf2g-play-chip-wide" data-key="players" data-do=(to(Msg::Players)) {
                        span class="text-xs" { (Self::players_name(&seats)) }
                    }
                }
                @if let Some(own) = &around.corner { (own) }
                button type="button" class="tf2g-play-chip" data-key="full" data-do=(to(Msg::Full)) aria-label=(self.full_name()) title=(self.full_name()) {
                    (self.full_icon("size-4"))
                }
            }
        }
    }

    /// Once, where Ctrl+W cannot be the game's (`CloseGuardHint.tsx`).
    fn hint(&self, to: To) -> Html {
        let t = t();
        let crouches = self.settings.keybinds.keys(Action::Duck).iter().any(|key| is_ctrl(key));
        html! {
            @if self.hint && crouches {
                div class="tf2g-play-hint" role="status" {
                    p {
                        (t.s("closeguard_hint", "This browser does not let games use Ctrl+W, so crouching (Ctrl) while moving forward (W) would close the tab. It will ask before closing, or you can move crouch to another key."))
                    }
                    div class="tf2g-play-hint-actions" {
                        @if let Some(key) = free_key(&self.settings) {
                            button type="button" class="tf2g-play-button" data-do=(to(Msg::Hint(true))) {
                                (t.with("closeguard_rebind", "Crouch on {{key}}", &[("key", &key_label(key))]))
                            }
                        }
                        button type="button" class="tf2g-play-button tf2g-play-button-quiet" data-do=(to(Msg::Hint(false))) {
                            (t.s("closeguard_keep", "Keep Ctrl"))
                        }
                    }
                }
            }
        }
    }

    fn load(&self, run: &Run, to: To) -> Html {
        let (t, progress) = (t(), run.client.progress());
        let title = if progress.title.is_empty() { &run.title } else { &progress.title };
        let whole = |n: f64| (n * 100.0).round() as i32;
        html! {
            div class="tf2g-play-screen" data-key="load" role="status" aria-live="polite" {
                p class="text-xs font-semibold uppercase tracking-widest text-app-text-dim" { (t.s("play_loading", "Loading")) }
                h2 class="tf2hud-title text-center text-3xl sm:text-4xl" { (title) }
                div class="tf2g-play-bar w-72 max-w-full" aria-hidden="true" { span style={ "width:" (whole(progress.fraction())) "%" } {} }
                ul class="grid w-72 max-w-full gap-1.5 text-xs" {
                    @for stage in STAGES {
                        @let at = progress.stage(stage);
                        @if at.state != StageState::Skipped {
                            @let done = at.state == StageState::Done;
                            @let n = whole(if done { 1.0 } else { at.done / at.total.max(1.0) });
                            li class="flex items-center gap-2" data-state=(at.state.word()) {
                                span class={ "w-20 shrink-0 " (if done { "text-app-text" } else { "text-app-text-muted" }) } { (stage_name(stage)) }
                                span class="tf2g-play-bar tf2g-play-bar-thin min-w-0 flex-1" aria-hidden="true" { span style={ "width:" (n) "%" } {} }
                                span class="w-9 text-end tabular-nums text-app-text-dim" { (t.with("play_percent", "{{n}}%", &[("n", &n)])) }
                            }
                        }
                    }
                }
                button type="button" class="tf2g-play-button tf2g-play-button-quiet" data-do=(to(Msg::Leave)) {
                    (tf2_ui::icon(icons::LOG_OUT, "size-4"))
                    (t.s("play_cancel", "Cancel"))
                }
            }
        }
    }

    fn broken(run: &Run, to: To) -> Html {
        let (t, error) = (t(), run.client.error());
        html! {
            @if let Some(error) = error {
                div class="tf2g-play-screen" data-key="broken" role="alertdialog" aria-labelledby="tf2g-error-title" aria-describedby="tf2g-error-body" {
                    (tf2_ui::icon(icons::ALERT_TRIANGLE, "size-10 text-app-accent-text"))
                    h2 id="tf2g-error-title" class="tf2hud-title text-3xl" { (t.s("play_error_title", "The game stopped")) }
                    p id="tf2g-error-body" class="max-w-sm text-center text-sm text-app-text-muted" { (trouble(error.code)) }
                    p class="max-w-sm break-all text-center font-mono text-[11px] text-app-text-dim" { (error.detail) }
                    div class="flex flex-wrap justify-center gap-2" {
                        @if error.retryable {
                            button type="button" class="tf2g-play-button" data-do=(to(Msg::Retry)) {
                                (tf2_ui::icon(icons::ROTATE_CCW, "size-4"))
                                (t.s("play_retry", "Try again"))
                            }
                        }
                        button type="button" class="tf2g-play-button tf2g-play-button-quiet" data-do=(to(Msg::Leave)) {
                            (tf2_ui::icon(icons::LOG_OUT, "size-4"))
                            (t.s("play_leave", "Leave"))
                        }
                    }
                }
            }
        }
    }

    /// The pause menu (`shared/PauseMenu.tsx`): a list, and the options in the same dialog.
    fn players_name(seats: &[SeatInfo]) -> String {
        t().with("p2p_players", "Players ({{n}})", &[("n", &(seats.len() + 1).to_string())]).into()
    }

    /// Who is in this page's room and how they are connected, and a way to send them away (`P2pHostPlayers.tsx`).
    fn players(seats: &[SeatInfo], to: To) -> Html {
        let t = t();
        html! {
            section class="mt-4 border-t border-app-border pt-3" aria-labelledby="pause-players" {
                h3 id="pause-players" class="text-sm text-app-text-muted" { (Self::players_name(seats)) }
                @if seats.is_empty() {
                    p class="py-2 text-sm text-app-text-dim" { (t.s("p2p_players_empty", "Nobody has joined yet. Share the invite link.")) }
                }
                ul class="grid gap-1 py-1" {
                    @for seat in seats {
                        li data-key=(seat.user_id) class="flex items-center gap-2 text-sm" {
                            span class="min-w-0 flex-1 truncate" { (seat.name) }
                            span class="text-xs text-app-text-dim" {
                                (match (seat.dropped_at, seat.path) {
                                    (Some(_), _) => t.s("p2p_seat_held", "Reconnecting"),
                                    (None, Some(Path::Relayed)) => t.s("scores_link_relayed", "Relayed"),
                                    (None, Some(Path::Turn)) => t.s("scores_link_turn", "TURN"),
                                    (None, Some(Path::Direct)) => t.s("scores_link_direct", "Direct"),
                                    (None, _) => t.s("p2p_seat_connecting", "Connecting"),
                                })
                            }
                            button type="button" class="tf2g-play-button tf2g-play-button-quiet" data-do=(to(Msg::Kick(seat.player_id)))
                                aria-label=(t.with("p2p_kick_named", "Kick {{name}}", &[("name", &seat.name)])) {
                                (t.s("p2p_kick", "Kick"))
                            }
                        }
                    }
                }
            }
        }
    }

    fn paused(&self, pause: Pause, to: To) -> Html {
        let (t, close) = (t(), to(Msg::Resume));
        let options = pause == Pause::Options;
        let title = if options { t.s("settings", "Options") } else { t.s("paused", "Paused") };
        let wide = if options { "max-w-3xl " } else { "max-w-md " };
        let words = tf2_ui::t();
        html! {
            div class="app-overlay fixed inset-0 z-50 bg-app-scrim" data-key="scrim" data-do=(close) {}
            div role="dialog" aria-modal="true" aria-labelledby="pause-title" data-key="pause" data-escape=(close) style=(self.skin.1)
                class={ "app-modal tf2hud-dialog fixed z-50 flex flex-col border border-app-border-bright bg-app-bg-subtle text-app-text shadow-app -translate-x-1/2 -translate-y-1/2 rounded-app " (wide) (self.skin.0) } {
                div class="flex items-start justify-between gap-3 border-b border-app-border px-4 py-3" {
                    @if options {
                        (IconBtn { icon: Some(icons::ARROW_LEFT), label: t.s("back", "Back"), press: to(Msg::Settings(false)), class: "-ms-1.5 rtl-flip", ..IconBtn::default() }.html())
                    }
                    div class="min-w-0 flex-1" { h2 id="pause-title" class="tf2hud-title truncate text-xl" { (title) } }
                    (IconBtn { icon: Some(icons::X), label: words.s("close", "Close"), press: close.clone(), ..IconBtn::default() }.html())
                }
                div class="min-h-0 flex-1 overflow-y-auto px-4 py-3" data-key=(if options { "options" } else { "list" }) {
                    @if options { (self.options_view(to)) } @else {
                        div class="flex flex-col gap-2" {
                            (Btn { size: Size::Md, kind: Kind::Primary, text: t.s("resume", "Resume game"), press: close.clone(), ..Btn::default() }.html())
                            (Btn { size: Size::Md, text: t.s("settings", "Options"), press: to(Msg::Settings(true)), ..Btn::default() }.html())
                            @if self.has_console() {
                                (Btn { size: Size::Md, text: t.s("console", "Console"), press: to(Msg::OpenConsole), ..Btn::default() }.html())
                            }
                            (Btn { size: Size::Md, kind: Kind::Danger, text: t.s("quit_game", "Quit game"), press: to(Msg::Leave), ..Btn::default() }.html())
                        }
                        @if let Some(seats) = self.run.as_ref().and_then(|run| run.client.seats()) { (Self::players(&seats, to)) }
                    }
                }
            }
        }
    }
}
