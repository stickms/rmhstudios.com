//! The screens of Dream Rift: one state, the messages that change it (`update`) and what is drawn of it.

mod arcade;
mod boards;
mod manifest;
mod menus;
mod net;
mod run;
mod screens;
mod stage;
mod store;
mod web;

use kit::cx::{Cx, Key, Live, Start, User};
use kit::{Game, Html, html};
use serde::{Deserialize, Serialize};

pub use arcade::{Kind, Pending, Plan};
pub use boards::{Boards, Level, Metric, Mine, Tab};
pub use net::{Net, Online};
pub use run::{Note, Playing, Results, Submit, utc_day};

use crate::engine::data::{CharId, Difficulty};
use crate::engine::director::Target;
use crate::engine::keys;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Screen {
    #[default]
    Title,
    CharSelect,
    Browser,
    Room,
    Playing,
    Results,
    Leaderboard,
    Practice,
    Settings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Msg {
    // Menus.
    Single,
    Multi,
    Leaderboard,
    Settings,
    PracticeMenu,
    Back,
    Quit,
    Help(bool),
    Char(CharId),
    Level(Difficulty),
    Enter,
    Practise(usize, bool, usize),
    Key(String),
    // A run.
    Planned(u32, u16, String),
    Assists(u32, u16, String),
    Resume,
    QuitRun,
    AdvanceOff(u32),
    Advance,
    Hidden,
    PauseButton,
    Lost(u32),
    Retry,
    Menu,
    Submitted(u32, u16, String),
    ArcadeSent(u32, u16, String),
    SeedBoard(u32, u16, String),
    Share,
    // The boards.
    Board(Tab),
    BoardLevel(Difficulty),
    Metric(Metric),
    Solo(u32, u16, String),
    Coop(u32, u16, String),
    Mine(bool),
    MineMore,
    MineRetry,
    MinePage(u32, bool, u16, String),
    // Settings.
    MusicOn(String),
    SfxOn(String),
    MusicVolume(String),
    SfxVolume(String),
    Hitbox(String),
    SfxTest,
    Capture(usize),
    ResetKeys,
    // Lobbies.
    #[serde(skip)]
    Heard(Live),
    Poll(u32),
    Quickplay,
    Public(String),
    Code(String),
    Create,
    JoinCode,
    Join(String),
    Pick(CharId),
    Ready,
    HostLevel(Difficulty),
    StartRun,
    Kick(usize),
    Leave,
    CopyLink,
    Copied(u32),
    // The phone as a pad, and a passing line.
    Pad(bool),
    Told(u32),
    Manifest(u16, String),
}

pub struct Rift {
    pub screen: Screen,
    pub user: Option<User>,
    pub prefs: store::Prefs,
    pub practice: store::Practice,
    /// The last practice attempt, said on its menu.
    pub tried: Option<crate::engine::director::Outcome>,
    pub help: bool,
    pub net: Net,
    pub playing: Option<Playing>,
    pub results: Option<Results>,
    pub boards: Boards,
    pub mine: Mine,
    /// The action whose key is being waited for.
    pub capturing: Option<usize>,
    pub pending: Option<arcade::Pending>,
    pub plan: Option<Plan>,
    /// A passing line, and its number.
    pub toast: Option<(u32, String)>,
    /// Told apart from what an older screen or run asked for.
    pub generation: u32,
    pub fx: web::Fx,
    /// Personal bests, by their storage key.
    bests: std::collections::BTreeMap<String, f64>,
    /// What the last run was started with, for another try.
    last_info: Option<run::Info>,
    host_slot: Option<usize>,
    waits: u32,
}

impl Rift {
    /// The key pressed for the action that waits for one.
    fn pressed(&mut self, key: &str, cx: &mut Cx<Msg>) {
        let Some(action) = self.capturing.take() else { return };
        self.fx.capture(false);
        if key != "Escape" {
            self.prefs.bindings.rebind(action, &keys::normalize(key));
            cx.store_json(keys::BIND_KEY, &self.prefs.bindings);
            self.fx.sfx("menuSelect");
        }
    }

    fn next(&mut self) -> u32 {
        self.generation += 1;
        self.generation
    }

    pub fn say<M>(&mut self, text: String, cx: &mut Cx<M>, gone: impl FnOnce(u32) -> M) {
        let at = self.next();
        self.toast = Some((at, text));
        cx.later(5000.0, gone(at));
    }

    fn open(&mut self, screen: Screen) {
        self.screen = screen;
        self.help = false;
        self.capturing = None;
        self.fx.capture(false);
        if screen == Screen::Title {
            self.fx.music("menu");
        }
    }
}

impl Game for Rift {
    const ID: &'static str = "dream-rift";
    const NAME: &'static str = "Dream Rift";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! { div class="dr-page" { div class="dr-scroll" { div class="drm-root drm-root--title" { (menus::backdrop(false)) } } } }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let prefs = store::Prefs::read(start);
        let mut fx = web::Fx::new();
        fx.levels(&prefs);
        let mut rift = Self {
            screen: Screen::Title,
            user: start.user.clone(),
            practice: store::Practice::read(start),
            tried: None,
            help: false,
            net: Net::new(start),
            playing: None,
            results: None,
            boards: Boards::default(),
            mine: Mine::default(),
            capturing: None,
            pending: arcade::pending(start),
            plan: None,
            toast: None,
            generation: 0,
            fx,
            prefs,
            bests: Self::read_bests(start),
            last_info: None,
            host_slot: None,
            waits: 0,
        };
        rift.fx.music("menu");
        cx.get("/dream-rift/manifest.json", |a| Msg::Manifest(a.status, a.text));
        if let Some(pending) = &rift.pending {
            let t = kit::use_t("f-arcade");
            let notice = match pending {
                arcade::Pending::Daily => t.s(
                    "notice-daily",
                    "Today's mutator is loaded. Start a solo run to take your one counted attempt.",
                ),
                arcade::Pending::Seed { .. } => t.s("notice-seed", "Shared seed loaded. Start a solo run to play it."),
            };
            rift.say(notice.to_owned(), cx, Msg::Told);
        }
        // An invite link opens on the lobbies and joins the one it names.
        if let Some(code) = start.query("lobby").and_then(net::invite) {
            rift.net.invite = Some(code);
            rift.browse(cx);
        }
        rift
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Single => {
                self.fx.sfx("menuSelect");
                self.open(Screen::CharSelect);
            }
            Msg::Multi => {
                self.fx.sfx("menuSelect");
                self.browse(cx);
            }
            Msg::Leaderboard => {
                self.fx.sfx("menuMove");
                self.open(Screen::Leaderboard);
                self.load_board(cx);
            }
            Msg::Settings => {
                self.fx.sfx("menuMove");
                self.open(Screen::Settings);
            }
            Msg::PracticeMenu => {
                self.fx.sfx("menuMove");
                self.open(Screen::Practice);
            }
            Msg::Back => match self.screen {
                Screen::Browser => {
                    self.leave_lobby(cx);
                    self.net.multi = false;
                    self.open(Screen::Title);
                }
                Screen::Leaderboard if self.net.multi => self.browse(cx),
                _ => self.open(Screen::Title),
            },
            Msg::Quit => {
                self.fx.sfx("menuMove");
                self.disconnect(cx);
                cx.go("/games");
            }
            Msg::Help(open) => {
                self.fx.sfx("menuMove");
                self.help = open;
            }
            Msg::Char(id) => {
                self.fx.sfx("menuMove");
                self.pick(id, cx);
            }
            Msg::Level(level) => {
                self.prefs.difficulty = level;
                cx.store("dr.difficulty", level.word());
            }
            Msg::Enter => {
                self.fx.sfx("menuSelect");
                self.start_solo(cx);
            }
            Msg::Practise(stage, boss, card) => self.start_practice(Target { stage, boss, card }, cx),
            Msg::Key(key) => self.pressed(&key, cx),
            Msg::Planned(at, status, text) => self.planned(at, status, &text, cx),
            Msg::Assists(at, status, text) => self.assisted(at, status, &text, cx),
            Msg::Resume => {
                if let Some(playing) = &mut self.playing {
                    playing.paused = false;
                }
            }
            Msg::QuitRun => self.exit_run(cx),
            Msg::Advance => {
                if let Some(playing) = &mut self.playing {
                    playing.tapped = true;
                }
                cx.later(60.0, Msg::AdvanceOff(self.generation));
            }
            // A shared run cannot wait for one of its players.
            Msg::Hidden | Msg::PauseButton => {
                if let Some(playing) = &mut self.playing
                    && playing.info.solo
                    && !playing.paused
                {
                    playing.paused = true;
                }
            }
            Msg::AdvanceOff(_) => {
                if let Some(playing) = &mut self.playing {
                    playing.tapped = false;
                }
            }
            Msg::Lost(at) => {
                if self.playing.as_ref().is_some_and(|p| p.lost == Some(at)) {
                    self.lost(cx);
                }
            }
            Msg::Retry => self.retry(cx),
            Msg::Menu => self.exit_run(cx),
            Msg::Submitted(at, status, text) => self.submitted(at, status, &text),
            Msg::ArcadeSent(at, status, text) => self.arcade_sent(at, status, &text, cx),
            Msg::SeedBoard(at, status, text) => self.seed_board(at, status, &text),
            Msg::Share => self.share(cx),
            Msg::Board(tab) => {
                self.boards.tab = tab;
                self.load_board(cx);
            }
            Msg::BoardLevel(level) => {
                self.boards.level = boards::Level(level);
                self.load_board(cx);
            }
            Msg::Metric(metric) => {
                self.boards.metric = metric;
                self.load_board(cx);
            }
            Msg::Solo(at, status, text) => self.boards.solo_came(at, status, &text),
            Msg::Coop(at, status, text) => self.boards.coop_came(at, status, &text),
            Msg::Mine(open) => self.show_mine(open, cx),
            Msg::MineRetry => self.show_mine(true, cx),
            Msg::MineMore => self.more_mine(cx),
            Msg::MinePage(at, more, status, text) => self.mine.came(at, more, status, &text),
            Msg::MusicOn(v) => {
                self.prefs.music_on = v == "true";
                store::store_flag(cx, "dr.musicOn", self.prefs.music_on);
                self.fx.levels(&self.prefs);
            }
            Msg::SfxOn(v) => {
                self.prefs.sfx_on = v == "true";
                store::store_flag(cx, "dr.sfxOn", self.prefs.sfx_on);
                self.fx.levels(&self.prefs);
            }
            Msg::MusicVolume(v) => {
                if let Some(v) = kit::json::read::<f64>(&v) {
                    self.prefs.music_vol = v.clamp(0.0, 1.0);
                    store::store_volume(cx, "dr.musicVol", self.prefs.music_vol);
                    self.fx.levels(&self.prefs);
                }
            }
            Msg::SfxVolume(v) => {
                if let Some(v) = kit::json::read::<f64>(&v) {
                    self.prefs.sfx_vol = v.clamp(0.0, 1.0);
                    store::store_volume(cx, "dr.sfxVol", self.prefs.sfx_vol);
                    self.fx.levels(&self.prefs);
                }
            }
            Msg::SfxTest => self.fx.sfx("menuMove"),
            Msg::Hitbox(v) => {
                self.prefs.show_hitbox = v == "true";
                store::store_flag(cx, "dr.showHitbox", self.prefs.show_hitbox);
            }
            Msg::Capture(action) => {
                self.fx.sfx("menuMove");
                self.capturing = Some(action);
                self.fx.capture(true);
                // A button that had the keyboard would take Enter and Space for itself.
                cx.focus(".dr-capture");
            }
            Msg::ResetKeys => {
                self.prefs.bindings = keys::Bindings::default();
                cx.store_json(keys::BIND_KEY, &self.prefs.bindings);
                self.fx.sfx("menuMove");
            }
            Msg::Heard(live) => self.heard(live, cx),
            Msg::Poll(at) => self.poll_lobbies(at, cx),
            Msg::Quickplay => self.quickplay(cx),
            Msg::Public(v) => self.net.public = v == "true",
            Msg::Code(v) => self.net.code = keys::upper(&v).chars().take(6).collect(),
            Msg::Create => self.create(cx),
            Msg::JoinCode => {
                let code = self.net.code.clone();
                if code.chars().count() >= 4 {
                    self.join(&code, cx);
                }
            }
            Msg::Join(code) => self.join(&code, cx),
            Msg::Pick(id) => self.pick_in_lobby(id, cx),
            Msg::Ready => self.ready(cx),
            Msg::HostLevel(level) => self.host_level(level, cx),
            Msg::StartRun => self.start_lobby(cx),
            Msg::Kick(slot) => self.kick(slot, cx),
            Msg::Leave => {
                self.leave_lobby(cx);
                self.browse(cx);
            }
            Msg::CopyLink => self.copy_link(cx),
            Msg::Copied(at) => {
                if self.net.copied == Some(at) {
                    self.net.copied = None;
                }
            }
            Msg::Manifest(status, text) => {
                if status == 200 {
                    self.fx.manifest(&text);
                }
            }
            Msg::Pad(open) => self.pad(open, cx),
            Msg::Told(at) => {
                if self.toast.as_ref().is_some_and(|t| t.0 == at) {
                    self.toast = None;
                }
            }
        }
    }

    fn view(&self) -> Html {
        html! {
            div class="dr-page" {
                div class="dr-scroll" {
                    @match self.screen {
                        Screen::Title => (self.title()),
                        Screen::CharSelect => (self.char_select()),
                        Screen::Browser => (self.browser()),
                        Screen::Room => (self.room()),
                        Screen::Playing => (self.stage()),
                        Screen::Results => (self.results_view()),
                        Screen::Leaderboard => (self.leaderboard()),
                        Screen::Practice => (self.practice_menu()),
                        Screen::Settings => (self.settings()),
                    }
                }
                @if let Some((_, text)) = &self.toast { div class="dr-toast" role="status" { (text) } }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.capturing.is_some() {
            return Some(Msg::Key(key.key.clone()));
        }
        if key.key == "Escape" && self.help {
            return Some(Msg::Help(false));
        }
        if key.key == "Escape" && self.mine.open {
            return Some(Msg::Mine(false));
        }
        None
    }

    fn moving(&self) -> bool {
        self.screen == Screen::Playing && self.playing.as_ref().is_some_and(|p| p.run.is_some())
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.step(cx);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        let hitbox = self.prefs.show_hitbox;
        if let Some(playing) = &mut self.playing
            && let Some(run) = &playing.run
        {
            let dt = std::mem::take(&mut playing.render_ms);
            self.fx.draw(on, run, playing.alpha, dt, hitbox);
        }
    }

    /// A solo run waits for the player who looks away.
    fn away(&self) -> Option<Msg> {
        (self.screen == Screen::Playing).then_some(Msg::Hidden)
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Playing
    }
}
