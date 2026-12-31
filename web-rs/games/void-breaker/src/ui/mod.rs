//! The screens and what happens between them. The rules are `engine`'s; this keeps the run, the Forge, the settings,
//! the input, the sounds and what is sent to the site.

pub mod cloud;
pub mod pads;
mod sfx;
pub mod view;

#[cfg(target_arch = "wasm32")]
mod art;
#[cfg(target_arch = "wasm32")]
mod flat;
mod hud;
mod menu;
pub mod scene;

use kit::json::Raw;
use kit::{Answer, Cx, Game as Page, Html, Key, Start, html, number, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::assist::{Flags, Profile};
use crate::engine::consts::{CANVAS_HEIGHT, CANVAS_WIDTH};
use crate::engine::data;
use crate::engine::game::{Game, RunStats};
use crate::engine::meta::{award, combine};
use crate::engine::save::{self, OLD_SAVE_KEY, RUSH_KEY, SAVE_KEY};
use crate::engine::state::{Input, Phase};
use crate::engine::tables::{AbilityDef, CharacterId, ModifierId, NodeId, UpgradeId, WeaponId};

pub const NS: &str = "c-void-breaker";
const MUSIC: &str = "/music/VoidBreaker/cold%20coffee%20-%20lofi%20rap%20beat%20(FREE%20FOR%20PROFIT%20USE).mp3";
const MASTER_VOLUME: f64 = 0.75;
/// The simulation's step. The screen may be any pace: the game is the same.
pub const STEP: f64 = 1.0 / 60.0;
const RUSH_BOARD: &str = "/api/games/void-breaker-boss-rush/leaderboard?limit=5";
const RUSH_SCORE: &str = "/api/games/void-breaker-boss-rush/score";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Panel {
    Settings,
    Forge,
    Help,
    Lore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Playing,
    Over,
}

/// A key's `KeyboardEvent.code`.
#[derive(Clone, Copy)]
pub struct Code(pub &'static str);

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Play,
    PlayRush,
    Resume,
    Continue,
    ClearSave,
    ToMenu,
    Open(Panel),
    Close,
    Mute,
    MusicVolume(String),
    SfxVolume(String),
    Renderer(bool),
    ReducedFx(bool),
    Character(CharacterId),
    Weapon(WeaponId),
    Modifier(ModifierId),
    Buy(NodeId),
    Pick(UpgradeId),
    PauseButton,
    SaveQuit,
    AssistContinue,
    Keep(bool),
    Login,
    Share,
    CloseShare,
    CopyLink,
    DismissMoment,
    /// A key that went down, by the place on the keyboard.
    #[serde(skip)]
    Down(Code),
    #[serde(skip)]
    Away,
    #[serde(skip)]
    Assist(Answer),
    #[serde(skip)]
    Assists(Answer),
    #[serde(skip)]
    Cloud(Answer),
    #[serde(skip)]
    Board(Answer),
    #[serde(skip)]
    RushBoard(Answer),
    #[serde(skip)]
    Scored(Answer),
    #[serde(skip)]
    RushScored(Answer),
    #[serde(skip)]
    Shared(Answer),
    #[serde(skip)]
    Fade(u32),
    #[serde(skip)]
    HideIntro(u32),
    #[serde(skip)]
    HideUnlock(u32),
}

/// What waits for the server's assist profile before the run begins.
enum Pending {
    New { rush: bool },
    Saved(Box<save::State>),
}

/// The run that waits on the menu.
pub struct SaveInfo {
    pub wave: f64,
    pub score: f64,
    pub saved_at: f64,
    state: Box<save::State>,
}

impl SaveInfo {
    /// None for a save that says nothing to go on with.
    fn read(text: &str) -> Option<Self> {
        let save::Stored { wave, score, saved_at, state_json, .. } = save::read_stored(text)?;
        Some(Self { wave, score, saved_at, state: Box::new(state_json?) })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub username: String,
    pub high_score: f64,
}

#[derive(Deserialize)]
pub struct RushRow {
    pub rank: f64,
    pub username: String,
    pub score: f64,
}

#[derive(Deserialize)]
struct RushBoardBody {
    entries: Vec<RushRow>,
}

#[derive(Clone, Deserialize)]
pub struct Moment {
    pub kind: String,
    pub score: f64,
    #[serde(default)]
    pub previous: Option<f64>,
    #[serde(default)]
    pub rank: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Scored {
    ranked: Option<bool>,
    moment: Option<Raw>,
}

#[derive(Deserialize)]
struct Made {
    id: String,
    url: String,
}

/// The share dialog of a personal best.
pub enum Share {
    Making,
    Made { id: String, url: String },
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Assists {
    hold_to_press: bool,
    speed_floor: Option<f64>,
    calm_visuals: bool,
    color_safe: bool,
    no_timed_input: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AssistsBody {
    assists: Assists,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ProfileBody {
    profile: Option<Profile>,
}

#[derive(Default)]
pub struct Prefs {
    pub muted: bool,
    pub music: u32,
    pub sfx: u32,
    pub three: bool,
    pub reduced: bool,
    pub mods: Vec<ModifierId>,
}

/// How the end of a run stands with the site.
#[derive(Default)]
pub struct Sent {
    pub submitted: bool,
    pub ranked: Option<bool>,
    pub moment: Option<Moment>,
    /// The Boss Rush board's answer: taken or not.
    pub rush: Option<bool>,
}

pub struct Breaker {
    pub signed_in: bool,
    name: String,
    /// Extra max HP of a friendly challenge: the run earns no cores and is not sent.
    handicap: f64,
    query: String,
    pub screen: Screen,
    pub panel: Option<Panel>,
    pub game: Game,
    /// The run a step ago, to draw between the two.
    pub before: Option<Box<Game>>,
    pub forge: cloud::Forge,
    pub prefs: Prefs,
    pub character: CharacterId,
    pub weapon: WeaponId,
    pub save: Option<SaveInfo>,
    pub stats: Option<RunStats>,
    pub earned: f64,
    core_mult: f64,
    pub paused: bool,
    pending: Option<Pending>,
    pub assists_on: bool,
    pub board: Vec<Row>,
    pub rush_board: Vec<RushRow>,
    pub rush_unlocked: bool,
    pub sent: Sent,
    pub share: Option<Share>,
    pub intro: Option<(&'static str, u8)>,
    boss_was: bool,
    intro_count: u32,
    pub unlock: Option<&'static AbilityDef>,
    unlock_count: u32,
    /// When the breather began.
    pub break_since: Option<f64>,
    pub now: f64,
    /// Time not yet simulated.
    pub acc: f64,
    last: Option<f64>,
    tapped: Vec<&'static str>,
    aim: (f64, f64),
    hand_at: Option<(f64, f64)>,
    aimed: f64,
    /// The canvas as the page shows it.
    pub size: (f64, f64),
    /// Pixels of the 3D picture for one of CSS, as many as the machine keeps up with.
    pub sharp: f64,
    pub touch: bool,
    played: Vec<(&'static str, f64)>,
    music_on: bool,
    music_now: f64,
    fade: (u32, bool),
    pub camera: view::Chase,
    #[cfg(target_arch = "wasm32")]
    art: art::Art,
}

/// The code of a key the game knows.
fn known(code: &str, key: &str) -> Option<&'static str> {
    const CODES: [&str; 19] = [
        "KeyW",
        "ArrowUp",
        "KeyS",
        "ArrowDown",
        "KeyA",
        "ArrowLeft",
        "KeyD",
        "ArrowRight",
        "Space",
        "ShiftLeft",
        "ShiftRight",
        "KeyF",
        "Escape",
        "KeyQ",
        "KeyE",
        "KeyR",
        "KeyT",
        "Enter",
        "NumpadEnter",
    ];
    if let Some(found) = CODES.iter().find(|c| **c == code) {
        return Some(found);
    }
    match key {
        "Escape" => Some("Escape"),
        "Enter" => Some("Enter"),
        "1" => Some("Digit1"),
        "2" => Some("Digit2"),
        "3" => Some("Digit3"),
        _ => None,
    }
}

/// `?handicap=hp:N`: extra max HP, three at most.
fn handicap(start: &Start) -> f64 {
    let Some(raw) = start.query("handicap") else { return 0.0 };
    let raw = raw.replace("%3A", ":").replace("%3a", ":");
    let mut parts = raw.split(':');
    let (kind, amount) = (parts.next(), parts.next().and_then(|n| n.parse::<f64>().ok()));
    match amount.map(f64::trunc) {
        Some(n) if kind == Some("hp") && n >= 1.0 => n.min(3.0),
        _ => 0.0,
    }
}

fn percent(stored: Option<String>, or: u32) -> u32 {
    stored.and_then(|v| v.parse::<u32>().ok()).filter(|v| *v <= 100).unwrap_or(or)
}

impl Page for Breaker {
    const ID: &'static str = "void-breaker";
    const NAME: &'static str = "Void Breaker";
    type Msg = Msg;
    const CANVAS: bool = true;

    fn cover() -> Html {
        html! { div translate="no" class="vb-page notranslate" {} }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let signed_in = start.user.is_some();
        let name = start
            .user
            .as_ref()
            .and_then(|u| u.name.clone().filter(|n| !n.is_empty()).or_else(|| u.handle.clone()))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Killer".into());
        #[cfg(target_arch = "wasm32")]
        let (touch, weak) = (art::touch(), art::low_end(start));
        #[cfg(not(target_arch = "wasm32"))]
        let (touch, weak) = (false, false);
        let prefs = Prefs {
            muted: start.read("vb-muted").as_deref() == Some("true"),
            music: percent(start.read("vb-music-volume"), 70),
            sfx: percent(start.read("vb-sfx-volume"), 85),
            three: start.read("vb-render-3d").as_deref() != Some("false"),
            reduced: start.read("vb-reduced-fx").map_or(weak, |v| v == "true"),
            mods: start
                .read_json::<Vec<Raw>>("vb-mods")
                .unwrap_or_default()
                .iter()
                .filter_map(|raw| kit::json::read::<ModifierId>(&raw.0))
                .collect(),
        };
        let word = |key: &str| start.read(key).map(|v| ["\"", &v, "\""].concat());
        let character = word("vb-character").and_then(|w| kit::json::read(&w)).unwrap_or(CharacterId::Striker);
        let weapon = word("vb-weapon").and_then(|w| kit::json::read(&w)).unwrap_or(WeaponId::Pulse);
        let forge = cloud::Forge::new(start, cx);
        cx.get("/api/void-breaker/leaderboard", Msg::Board);
        if signed_in {
            cx.get("/api/settings/game-assists", Msg::Assists);
        }
        let rush_unlocked = start.read(RUSH_KEY).as_deref() == Some("1");
        if rush_unlocked {
            cx.get(RUSH_BOARD, Msg::RushBoard);
        }
        let save = match start.read(SAVE_KEY) {
            Some(raw) => match SaveInfo::read(&raw) {
                Some(info) => Some(info),
                // A broken save, or another version's, is thrown away, as there.
                None => {
                    cx.forget(SAVE_KEY);
                    cx.forget(OLD_SAVE_KEY);
                    None
                }
            },
            None => None,
        };
        Self {
            signed_in,
            name,
            handicap: handicap(start),
            query: start.query("handicap").map(|h| ["?handicap=", h].concat()).unwrap_or_default(),
            screen: Screen::Menu,
            panel: None,
            game: Game::new((cx.random() * 4_294_967_296.0) as u32 as i32),
            before: None,
            forge,
            prefs,
            character,
            weapon,
            save,
            stats: None,
            earned: 0.0,
            core_mult: 1.0,
            paused: false,
            pending: None,
            assists_on: false,
            board: Vec::new(),
            rush_board: Vec::new(),
            rush_unlocked,
            sent: Sent::default(),
            share: None,
            intro: None,
            boss_was: false,
            intro_count: 0,
            unlock: None,
            unlock_count: 0,
            break_since: None,
            now: 0.0,
            acc: 0.0,
            last: None,
            tapped: Vec::new(),
            aim: (800.0, 500.0),
            hand_at: None,
            aimed: 0.0,
            size: (CANVAS_WIDTH, CANVAS_HEIGHT),
            sharp: 2.0,
            touch,
            played: Vec::new(),
            music_on: false,
            music_now: 0.0,
            fade: (0, false),
            camera: view::Chase::default(),
            #[cfg(target_arch = "wasm32")]
            art: art::Art::default(),
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.now = cx.now;
        match msg {
            Msg::Play => self.begin(Pending::New { rush: false }, cx),
            Msg::PlayRush => {
                if self.rush_unlocked {
                    self.begin(Pending::New { rush: true }, cx);
                }
            }
            Msg::Continue => {
                if let Some(state) = self.save.as_ref().map(|save| save.state.clone()) {
                    self.begin(Pending::Saved(state), cx);
                }
            }
            Msg::Assist(answer) => {
                let profile = answer.found::<ProfileBody>().and_then(|body| body.profile);
                let flags = profile.map_or_else(Flags::default, |p| Flags::of(&p));
                if let Some(pending) = self.pending.take() {
                    self.launch(pending, flags, cx);
                }
            }
            Msg::Assists(answer) => {
                let a = answer.found::<AssistsBody>().unwrap_or_default().assists;
                self.assists_on = a.hold_to_press
                    || a.speed_floor.is_some_and(|floor| floor < 1.0)
                    || a.calm_visuals
                    || a.color_safe
                    || a.no_timed_input;
            }
            Msg::ClearSave => {
                cx.forget(SAVE_KEY);
                cx.forget(OLD_SAVE_KEY);
                self.save = None;
            }
            Msg::Resume => self.unpause(cx),
            Msg::PauseButton => {
                if self.game.state == Phase::Paused {
                    self.unpause(cx);
                } else {
                    self.pause(cx);
                }
            }
            Msg::Down(Code(code)) => self.down(code, cx),
            Msg::Away => {
                self.tapped.clear();
                pads::clear();
                self.pause(cx);
            }
            Msg::SaveQuit => self.save_and_quit(cx),
            Msg::ToMenu => {
                self.screen = Screen::Menu;
                self.panel = None;
                self.moment_gone();
                self.fade_to(true, cx);
                self.boards(cx);
            }
            Msg::Open(panel) => self.panel = Some(panel),
            Msg::Close => self.panel = None,
            Msg::Mute => {
                self.prefs.muted = !self.prefs.muted;
                cx.store("vb-muted", if self.prefs.muted { "true" } else { "false" });
                self.volume(cx);
            }
            Msg::MusicVolume(v) => {
                self.prefs.music = percent(Some(v), self.prefs.music);
                cx.store("vb-music-volume", &self.prefs.music.to_string());
                self.volume(cx);
            }
            Msg::SfxVolume(v) => {
                self.prefs.sfx = percent(Some(v), self.prefs.sfx);
                cx.store("vb-sfx-volume", &self.prefs.sfx.to_string());
                // A blip, so that the new level is heard.
                self.click(cx);
            }
            Msg::Renderer(three) => {
                cx.store("vb-render-3d", if three { "true" } else { "false" });
                self.prefs.three = three;
                cx.go(&["/void-breaker", &self.query].concat());
            }
            Msg::ReducedFx(on) => {
                self.prefs.reduced = on;
                cx.store("vb-reduced-fx", if on { "true" } else { "false" });
            }
            Msg::Modifier(id) => {
                self.click(cx);
                match self.prefs.mods.iter().position(|m| *m == id) {
                    Some(at) => drop(self.prefs.mods.remove(at)),
                    None => self.prefs.mods.push(id),
                }
                cx.store_json("vb-mods", &self.prefs.mods);
            }
            Msg::Character(id) => {
                if self.forge.meta.has_character(id) {
                    self.click(cx);
                } else if self.forge.ready() && self.forge.meta.unlock_character(id) {
                    self.forge.persist(cx);
                    self.sfx("unlock", 1.0, 1.0, cx);
                } else {
                    return;
                }
                self.character = id;
                cx.store("vb-character", id.word());
            }
            Msg::Weapon(id) => {
                if self.forge.meta.has_weapon(id) {
                    self.click(cx);
                } else if self.forge.ready() && self.forge.meta.unlock_weapon(id) {
                    self.forge.persist(cx);
                    self.sfx("unlock", 1.0, 1.0, cx);
                } else {
                    return;
                }
                self.weapon = id;
                cx.store("vb-weapon", id.word());
            }
            Msg::Buy(id) => {
                self.click(cx);
                if self.forge.ready() && self.forge.meta.buy(id) {
                    self.forge.persist(cx);
                }
            }
            Msg::Pick(id) => self.pick(id, cx),
            Msg::AssistContinue => self.game.assist_continue(),
            Msg::Keep(local) => self.forge.choose(local, cx),
            Msg::Login => cx.go("/login"),
            Msg::Cloud(answer) => self.forge.answered(answer, cx),
            Msg::Board(answer) => {
                if let Some(board) = answer.found() {
                    self.board = board;
                }
            }
            Msg::RushBoard(answer) => {
                if let Some(body) = answer.found::<RushBoardBody>() {
                    self.rush_board = body.entries;
                }
            }
            Msg::Scored(answer) => {
                let scored = answer.found::<Scored>().unwrap_or_default();
                self.sent.ranked = scored.ranked;
                // The moment is shown over the results, not over a run begun since.
                if self.screen == Screen::Over {
                    self.sent.moment = scored
                        .moment
                        .and_then(|raw| kit::json::read::<Moment>(&raw.0))
                        .filter(|m| m.kind == "pb" || m.kind == "first-score");
                }
                cx.get("/api/void-breaker/leaderboard", Msg::Board);
            }
            Msg::RushScored(answer) => {
                self.sent.rush = Some(answer.ok());
                self.sent.ranked = answer.found::<Scored>().and_then(|s| s.ranked);
                cx.get(RUSH_BOARD, Msg::RushBoard);
            }
            Msg::Share => self.share(cx),
            Msg::Shared(answer) => {
                if self.share.is_some() {
                    self.share = answer.found::<Made>().map(|m| Share::Made { id: m.id, url: m.url });
                }
            }
            Msg::CloseShare => self.share = None,
            Msg::CopyLink =>
            {
                #[cfg(target_arch = "wasm32")]
                if let Some(Share::Made { url, .. }) = &self.share {
                    art::copy(url);
                }
            }
            Msg::DismissMoment => self.moment_gone(),
            Msg::Fade(id) => self.fade_step(id, cx),
            Msg::HideIntro(id) => {
                if id == self.intro_count {
                    self.intro = None;
                }
            }
            Msg::HideUnlock(id) => {
                if id == self.unlock_count {
                    self.unlock = None;
                }
            }
        }
    }

    fn view(&self) -> Html {
        let t = use_t(NS);
        html! {
            // Its words are its own: a translator that rewrites them would break the page's updates.
            div translate="no" class="vb-page notranslate" {
                @if let cloud::Cloud::Conflict { local, cloud } = &self.forge.cloud {
                    (self.conflict(local, cloud))
                }
                div class="app-stage-fit absolute inset-0" data-jelly-zone="playfield" {
                    div class="app-stage" style="--app-stage-ar:1280 / 720" {
                        @if self.prefs.three {
                            canvas data-key="c3d" data-canvas="3d" class="vb-canvas block h-full w-full border border-[#00f5ff]/20" role="img" aria-label=(t.of("arena-label", "Arena")) {}
                            // Colour-safe marks (assist) are drawn here, over the scene.
                            canvas data-key="marks" data-marks="" aria-hidden="true" class="pointer-events-none absolute inset-0 h-full w-full" {}
                        } @else {
                            canvas data-key="c2d" data-canvas="2d" class="vb-canvas block h-full w-full border border-[#00f5ff]/20" role="img" aria-label=(t.of("arena-label", "Arena")) {}
                        }
                    }
                }
                @if self.screen == Screen::Playing {
                    (self.hud())
                } @else if let Some(panel) = self.panel {
                    (self.panel_view(panel))
                } @else if self.screen == Screen::Menu {
                    (self.menu())
                } @else {
                    (self.over())
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let code = known(&key.code, &key.key)?;
        if key.dialog {
            return (code == "Escape" && self.paused).then_some(Msg::Resume);
        }
        if self.screen != Screen::Playing || key.repeat {
            return None;
        }
        Some(Msg::Down(Code(code)))
    }

    fn moving(&self) -> bool {
        self.screen == Screen::Playing
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.now = cx.now;
        let dt = self.last.map_or(0.0, |last| ((cx.now - last) / 1000.0).clamp(0.0, 0.25));
        self.last = Some(cx.now);
        let input = self.input(cx);
        self.acc += dt;
        let mut steps = 0;
        while self.acc >= STEP - 1e-9 && self.screen == Screen::Playing {
            // A device that cannot keep up plays slower, as the React loop's longest frame does.
            if steps == 6 {
                self.acc = 0.0;
                break;
            }
            steps += 1;
            self.acc = (self.acc - STEP).max(0.0);
            match &mut self.before {
                Some(before) => before.as_mut().clone_from(&self.game),
                None => self.before = Some(Box::new(self.game.clone())),
            }
            self.game.update(STEP, &input);
            self.tapped.clear();
            pads::used();
            self.after_step(cx);
        }
        self.camera.follow(&self.game, dt, self.prefs.reduced);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        art::draw(self, on);
    }

    fn sharpness(&self) -> f64 {
        // The React page's 3D buffer is never wider than the arena's 1280.
        if self.prefs.three { self.sharp.min(CANVAS_WIDTH / self.size.0.max(1.0)).clamp(0.4, 2.0) } else { 2.0 }
    }

    fn away(&self) -> Option<Msg> {
        (self.screen == Screen::Playing).then_some(Msg::Away)
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Playing && self.game.state != Phase::Paused
    }
}

impl Breaker {
    fn moment_gone(&mut self) {
        self.sent.moment = None;
        self.share = None;
    }

    fn begin(&mut self, pending: Pending, cx: &mut Cx<Msg>) {
        if self.pending.is_some() || !matches!(self.forge.cloud, cloud::Cloud::Ready | cloud::Cloud::Loading { .. }) {
            return;
        }
        self.click(cx);
        // The server hands out the assist profile, and records that the run is assisted, before the run begins.
        if self.signed_in {
            self.pending = Some(pending);
            cx.send("POST", "/api/games/void-breaker/assist-run", None::<&()>, Msg::Assist);
        } else {
            self.launch(pending, Flags::default(), cx);
        }
    }

    fn launch(&mut self, pending: Pending, flags: Flags, cx: &mut Cx<Msg>) {
        let meta = &self.forge.meta;
        self.game.meta_bonuses = Some(meta.bonuses());
        self.game.character = Some(data::character(self.character));
        self.game.weapon = data::weapon(self.weapon);
        let (mut modifiers, core_mult) = combine(&self.prefs.mods);
        modifiers.max_hp_delta += self.handicap;
        self.game.modifiers = modifiers;
        self.game.assist = flags;
        match pending {
            Pending::New { rush } => {
                // A handicapped run earns no cores, and Boss Rush skips the ramp the payout is for.
                self.core_mult = if self.handicap > 0.0 || rush { 0.0 } else { core_mult };
                self.game.boss_rush = rush;
                self.game.start();
            }
            Pending::Saved(state) => {
                self.core_mult = if self.handicap > 0.0 { 0.0 } else { core_mult };
                self.game.boss_rush = false;
                if !self.game.hydrate(&state) {
                    return;
                }
            }
        }
        self.screen = Screen::Playing;
        self.panel = None;
        self.stats = None;
        self.earned = 0.0;
        self.sent = Sent::default();
        self.share = None;
        self.paused = false;
        self.intro = None;
        self.boss_was = false;
        self.unlock = None;
        self.break_since = None;
        self.before = None;
        self.acc = 0.0;
        self.last = None;
        self.tapped.clear();
        pads::clear();
        self.fade.0 += 1;
        self.play_music(cx);
    }

    fn after_step(&mut self, cx: &mut Cx<Msg>) {
        for event in std::mem::take(&mut self.game.sfx) {
            self.sfx(event.name, event.pitch.unwrap_or(1.0), event.gain.unwrap_or(1.0), cx);
        }
        if let Some(boss) = self.game.enemies.iter().find(|e| e.active && e.is_boss) {
            if !self.boss_was {
                self.boss_was = true;
                self.intro = Some((self.game.boss_name, boss.boss_phase));
                self.intro_count += 1;
                cx.later(3_400.0, Msg::HideIntro(self.intro_count));
            }
        } else {
            self.boss_was = false;
        }
        if !self.game.abilities.pending.is_empty() {
            self.unlock = Some(self.game.abilities.pending.remove(0));
            self.unlock_count += 1;
            cx.later(3_500.0, Msg::HideUnlock(self.unlock_count));
        }
        match self.game.state {
            Phase::WaveBreak => {
                self.break_since.get_or_insert(cx.now);
            }
            _ => self.break_since = None,
        }
        if self.game.state == Phase::Paused {
            self.paused = true;
            self.track(0.0, cx);
        }
        if self.game.state == Phase::GameOver {
            self.over_now(cx);
        }
    }

    /// The run has ended: the cores, the unlock and the score.
    fn over_now(&mut self, cx: &mut Cx<Msg>) {
        let stats = self.game.run_stats();
        self.screen = Screen::Over;
        self.paused = false;
        pads::clear();
        self.fade_to(false, cx);
        if stats.victory && !stats.boss_rush {
            self.rush_unlocked = true;
            cx.store(RUSH_KEY, "1");
        }
        self.earned = (award(stats.score, stats.bosses_killed, stats.wave) * self.core_mult).floor();
        if self.earned > 0.0 {
            self.forge.earn(self.earned, cx);
        }
        if self.signed_in {
            if stats.boss_rush {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Rush {
                    score: f64,
                    progress: f64,
                    duration_ms: f64,
                }
                let body =
                    Rush { score: stats.score, progress: stats.bosses_killed, duration_ms: stats.time_survived_ms };
                cx.send("POST", RUSH_SCORE, Some(&body), Msg::RushScored);
            } else if self.handicap == 0.0 {
                // A handicapped friendly run never reaches the leaderboard.
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Run<'a> {
                    username: &'a str,
                    score: f64,
                    wave: i32,
                    time_ms: f64,
                }
                let body =
                    Run { username: &self.name, score: stats.score, wave: stats.wave, time_ms: stats.time_survived_ms };
                self.sent.submitted = true;
                cx.send("POST", "/api/void-breaker/score", Some(&body), Msg::Scored);
            }
        }
        self.stats = Some(stats);
        self.boards(cx);
    }

    fn boards(&mut self, cx: &mut Cx<Msg>) {
        cx.get("/api/void-breaker/leaderboard", Msg::Board);
        if self.rush_unlocked {
            cx.get(RUSH_BOARD, Msg::RushBoard);
        }
    }

    fn pause(&mut self, cx: &mut Cx<Msg>) {
        if self.screen == Screen::Playing && self.game.pause() {
            self.paused = true;
            self.track(0.0, cx);
        }
    }

    fn unpause(&mut self, cx: &mut Cx<Msg>) {
        if self.screen == Screen::Playing && self.game.state == Phase::Paused {
            self.game.resume();
            self.paused = false;
            self.tapped.clear();
            pads::clear();
            self.play_music(cx);
        }
    }

    fn save_and_quit(&mut self, cx: &mut Cx<Msg>) {
        if self.screen != Screen::Playing {
            return;
        }
        // A Boss Rush run cannot be taken up again: quitting abandons it.
        if !self.game.boss_rush
            && let Some(text) = save::write_stored(&self.game, cx.clock)
        {
            cx.store(SAVE_KEY, &text);
            self.save = SaveInfo::read(&text);
        }
        self.game.quit_to_menu();
        self.paused = false;
        self.screen = Screen::Menu;
        self.panel = None;
        self.fade_to(true, cx);
        self.boards(cx);
    }

    fn down(&mut self, code: &'static str, cx: &mut Cx<Msg>) {
        match code {
            "Escape" => {
                if self.game.state == Phase::Paused {
                    self.unpause(cx);
                } else {
                    self.pause(cx);
                }
            }
            "Enter" | "NumpadEnter" => self.game.assist_continue(),
            "Digit1" | "Digit2" | "Digit3" => {
                let at = usize::from(code.as_bytes()[5] - b'1');
                if let Some(choice) = self.game.pending_upgrades.get(at) {
                    let id = choice.id;
                    self.pick(id, cx);
                }
            }
            _ => self.tapped.push(code),
        }
    }

    fn pick(&mut self, id: UpgradeId, cx: &mut Cx<Msg>) {
        if self.screen == Screen::Playing && self.game.state == Phase::Upgrade {
            self.click(cx);
            self.game.apply_upgrade(id);
        }
    }

    /// What the player holds, as the engine hears it.
    fn input(&mut self, cx: &mut Cx<Msg>) -> Input {
        let held = |codes: &[&str], pad: &str| {
            codes.iter().any(|code| cx.hands.holds(code) || self.tapped.contains(code)) || pads::holds(pad)
        };
        let input = Input {
            up: held(&["KeyW", "ArrowUp"], "up"),
            down: held(&["KeyS", "ArrowDown"], "down"),
            left: held(&["KeyA", "ArrowLeft"], "left"),
            right: held(&["KeyD", "ArrowRight"], "right"),
            detonate: held(&["Space"], "detonate"),
            dash: held(&["ShiftLeft", "ShiftRight"], "dash"),
            focus: held(&["KeyF"], "focus"),
            void_pulse: held(&["KeyQ"], "pulse"),
            phase_shift: held(&["KeyE"], "phase"),
            reflect_shield: held(&["KeyR"], "shield"),
            ally_synergy: held(&["KeyT"], "ally"),
            pause: false,
            mouse_x: 0.0,
            mouse_y: 0.0,
        };
        if self.touch {
            // No mouse to aim with: the nearest enemy, looked for twenty times a second.
            if cx.now - self.aimed >= 50.0 && self.game.state == Phase::Playing {
                self.aimed = cx.now;
                let p = self.game.player;
                let near = self.game.enemies.iter().filter(|e| e.active).min_by(|a, b| {
                    let d = |x: f64, y: f64| (x - p.x) * (x - p.x) + (y - p.y) * (y - p.y);
                    d(a.x, a.y).total_cmp(&d(b.x, b.y))
                });
                if let Some(e) = near {
                    self.aim = (e.x, e.y);
                }
            }
        } else if cx.hands.at != self.hand_at {
            // The aim stays where the mouse last moved it, in the arena.
            self.hand_at = cx.hands.at;
            if let Some((x, y)) = cx.hands.at
                && x >= 0.0
                && y >= 0.0
                && x <= self.size.0
                && y <= self.size.1
            {
                let on = (x / self.size.0 * CANVAS_WIDTH, y / self.size.1 * CANVAS_HEIGHT);
                self.aim =
                    if self.prefs.three { self.camera.aim(on.0, on.1) } else { view::flat_aim(on.0, on.1, &self.game) };
            }
        }
        Input { mouse_x: self.aim.0, mouse_y: self.aim.1, ..input }
    }

    fn click(&mut self, cx: &mut Cx<Msg>) {
        self.sfx("uiClick", 1.0, 1.0, cx);
    }

    fn sfx(&mut self, name: &'static str, pitch: f64, gain: f64, cx: &mut Cx<Msg>) {
        let volume = f64::from(self.prefs.sfx) / 100.0 * MASTER_VOLUME;
        if self.prefs.muted || volume <= 0.0 {
            return;
        }
        let gap = sfx::gap(name);
        if gap > 0.0 {
            let now = cx.now / 1000.0;
            match self.played.iter_mut().find(|(had, _)| *had == name) {
                Some((_, last)) if now - *last < gap => return,
                Some((_, last)) => *last = now,
                None => self.played.push((name, now)),
            }
        }
        let mut sounds = sfx::of(name, pitch, gain);
        for sound in &mut sounds {
            for step in &mut sound.gain {
                step.1 = (step.1 * volume).max(0.000_05);
            }
        }
        if !sounds.is_empty() {
            cx.play(sounds);
        }
    }

    fn music_level(&self) -> f64 {
        if self.prefs.muted { 0.0 } else { f64::from(self.prefs.music) / 100.0 * MASTER_VOLUME }
    }

    fn track(&mut self, volume: f64, cx: &mut Cx<Msg>) {
        self.music_now = volume;
        self.fade.0 += 1;
        cx.tracks(&[MUSIC.to_owned()], volume);
    }

    fn play_music(&mut self, cx: &mut Cx<Msg>) {
        if !self.prefs.muted {
            self.music_on = true;
            self.track(self.music_level(), cx);
        }
    }

    /// A change of the sliders while the music is on.
    fn volume(&mut self, cx: &mut Cx<Msg>) {
        if self.music_on && self.screen != Screen::Playing {
            self.track(self.music_level(), cx);
        }
    }

    fn fade_to(&mut self, up: bool, cx: &mut Cx<Msg>) {
        if self.prefs.muted {
            return;
        }
        self.music_on = up;
        self.fade = (self.fade.0 + 1, up);
        if up {
            self.music_now = 0.0;
        }
        self.fade_step(self.fade.0, cx);
    }

    fn fade_step(&mut self, id: u32, cx: &mut Cx<Msg>) {
        if id != self.fade.0 {
            return;
        }
        let up = self.fade.1;
        let target = self.music_level();
        self.music_now = if up { (self.music_now + 0.02).min(target) } else { (self.music_now - 0.03).max(0.0) };
        cx.tracks(&[MUSIC.to_owned()], self.music_now);
        if (up && self.music_now < target) || (!up && self.music_now > 0.0) {
            cx.later(if up { 50.0 } else { 40.0 }, Msg::Fade(id));
        }
    }

    fn share(&mut self, cx: &mut Cx<Msg>) {
        let Some(moment) = &self.sent.moment else { return };
        #[derive(Serialize)]
        struct Payload<'a> {
            title: &'a str,
            value: &'a str,
            subtitle: &'a str,
        }
        #[derive(Serialize)]
        struct Body<'a> {
            kind: &'a str,
            payload: Payload<'a>,
        }
        let value = number(moment.score);
        let subtitle = self.moment_words(moment).join(" · ");
        let body =
            Body { kind: "arcade", payload: Payload { title: "Void Breaker", value: &value, subtitle: &subtitle } };
        cx.send("POST", "/api/moments", Some(&body), Msg::Shared);
        self.share = Some(Share::Making);
    }
}
