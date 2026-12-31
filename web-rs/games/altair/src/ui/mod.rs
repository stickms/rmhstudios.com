//! The screens (`app/routes/altair/index.tsx`, `ui/AltairShell.tsx`, `ui/AltairHeader.tsx`). The rules are
//! `engine`'s, the pictures `render`'s; this keeps the run, the saved progress and settings, what is sent to the
//! account, and picks what is shown. Co-op is [`coop`]'s.

mod bestiary;
pub mod coop;
mod hud;
mod icons;
mod menu;
mod play;
mod runs;
mod screens;
mod session;
mod sfx;
pub mod store;
mod tables;
pub mod web;

use kit::{Answer, Cx, Game, Html, Key, Start, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::data::{self, CLASSES, META_UPGRADES};
use crate::engine::store::GamePhase;
use crate::render::Scene;
use play::Play;
pub use sfx::Sfx;
use store::{Before, META_KEY, Meta, SETTINGS_KEY, Settings};

const C: &str = "c-altair";
const R: &str = "r-altair";

#[derive(Serialize, Deserialize)]
pub enum Msg {
    // ── The menu and what it opens ──
    Menu,
    ClassSelect,
    Multiplayer,
    Shop,
    OpenSettings,
    CloseSettings,
    Bestiary,
    CloseBestiary,
    Runs,
    CloseRuns,
    PatchNotes,
    Leaderboard,
    CloseModal,
    Quit,
    /// The keyboard's choice: where it stands, and what it takes.
    Focus(usize),
    Confirm(usize),
    // ── The class screen ──
    Choose(String),
    Begin,
    Lock(Option<String>),
    Unlock(String),
    DoubleTime,
    DoubleTimeHint(bool),
    Heat(f64),
    // ── A run ──
    Pick(usize),
    Banish(usize),
    Reroll,
    Pause,
    PauseSettings,
    Abandon,
    Away,
    /// The page is left with a run under way.
    Leaving,
    TipOver(usize),
    TipTap(usize),
    TipHide,
    StickDown,
    StickUp,
    Again,
    ToShop,
    ToMenu,
    // ── The shop, the settings ──
    Buy(String),
    Rebind(String),
    Bind(String),
    ResetBinds,
    Volume(String, String),
    Zoom(String),
    ScreenShake,
    Joystick(String),
    // ── The bestiary ──
    Tab(bestiary::Tab),
    Creature(Option<String>),
    Codex(bool),
    Share(String),
    // ── Boards and runs ──
    Board(menu::Category),
    RunsTab(bool),
    More,
    Retry,
    Note(usize),
    Dismiss(u32),
    // ── What comes back ──
    #[serde(skip)]
    MetaLoaded(Answer),
    #[serde(skip)]
    PurchaseSaved(Before, bool),
    #[serde(skip)]
    Saved,
    #[serde(skip)]
    SaveNow(u32),
    #[serde(skip)]
    HeatLoaded(Answer),
    #[serde(skip)]
    Issued(u32, Answer),
    #[serde(skip)]
    IssueLate(u32),
    #[serde(skip)]
    Packed(String, Option<String>),
    #[serde(skip)]
    Handed(String, Answer),
    #[serde(skip)]
    Poll(String),
    #[serde(skip)]
    Verdict(String, Answer),
    #[serde(skip)]
    Scored,
    #[serde(skip)]
    BoardLoaded(menu::Category, Answer),
    #[serde(skip)]
    PlaceLoaded(menu::Category, Answer),
    #[serde(skip)]
    RunsLoaded(u32, Answer),
    #[serde(skip)]
    ToastOut(u32),
    #[serde(skip)]
    ToastGone(u32),
    Coop(coop::Msg),
}

impl From<coop::Msg> for Msg {
    fn from(msg: coop::Msg) -> Self {
        Self::Coop(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Menu,
    ClassSelect,
    Run,
    Shop,
}

struct Toast {
    id: u32,
    message: String,
    kind: &'static str,
    exiting: bool,
}

pub struct Altair {
    signed_in: bool,
    screen: Screen,
    /// Over the screen, as the React page's own states are.
    settings_open: bool,
    bestiary_open: bool,
    runs: Option<runs::Runs>,
    board: Option<menu::Board>,
    patch_notes: Option<Vec<usize>>,
    sign_in: bool,
    focus: usize,

    meta: Meta,
    settings: Settings,
    save_count: u32,
    /// `x-altair-fallback-run`.
    fallback_run: Option<String>,

    chosen: Option<String>,
    lock_open: Option<String>,
    double_time_hint: bool,
    heat_unlocked: f64,

    play: Option<Play>,
    pending: Vec<session::Pending>,
    /// A run is being asked of the server.
    starting: Option<(u32, &'static str, bool)>,
    start_count: u32,

    rebinding: Option<String>,
    codex_open: bool,
    bestiary_tab: bestiary::Tab,
    creature: Option<String>,

    toasts: Vec<Toast>,
    toast_count: u32,
    player: sfx::Player,
    scene: Scene,
    pointer: Option<(f64, f64)>,
    coop: Option<coop::Coop>,
}

/// What a message is, for the sound it makes (`AltairShell`).
fn pressed_sound(msg: &Msg) -> Option<Sfx> {
    use Msg as M;
    match msg {
        M::Menu | M::ClassSelect | M::Multiplayer | M::Shop | M::OpenSettings | M::CloseSettings | M::Bestiary => {
            Some(Sfx::UiClick)
        }
        M::CloseBestiary | M::Runs | M::CloseRuns | M::PatchNotes | M::Leaderboard | M::CloseModal | M::Quit => {
            Some(Sfx::UiClick)
        }
        M::Confirm(_) | M::Choose(_) | M::Begin | M::Unlock(_) | M::Heat(_) | M::Pause | M::PauseSettings => {
            Some(Sfx::UiClick)
        }
        M::Pick(_) | M::Banish(_) | M::Reroll | M::Abandon | M::Again | M::ToShop | M::ToMenu | M::Buy(_) => {
            Some(Sfx::UiClick)
        }
        M::Rebind(_) | M::ResetBinds | M::Joystick(_) | M::Tab(_) | M::Creature(_) | M::Codex(_) | M::Share(_) => {
            Some(Sfx::UiClick)
        }
        M::Board(_) | M::RunsTab(_) | M::More | M::Retry | M::Note(_) | M::DoubleTime => Some(Sfx::UiClick),
        M::Volume(..) | M::Zoom(_) | M::ScreenShake => Some(Sfx::Toggle),
        M::Coop(msg) if msg.is_press() => Some(Sfx::UiClick),
        _ => None,
    }
}

/// `useKeyboardNav`: what a key does among `count` things. `cols` 0 is a column, 1 a row, more a grid.
fn navigate(key: &Key, focus: usize, count: usize, cols: usize, numbers: bool) -> Option<Msg> {
    if count == 0 {
        return None;
    }
    let at = focus.min(count - 1);
    let k = key.key.as_str();
    let (up, down) = (matches!(k, "ArrowUp" | "w" | "W"), matches!(k, "ArrowDown" | "s" | "S"));
    let (left, right) = (matches!(k, "ArrowLeft" | "a" | "A"), matches!(k, "ArrowRight" | "d" | "D"));
    // Tab does not say whether Shift is held: it goes forward.
    let tab = k == "Tab";
    let back = (at + count - 1) % count;
    let on = (at + 1) % count;
    let next = match cols {
        1 if left => back,
        1 if right || tab => on,
        0 if up => back,
        0 if down || tab => on,
        c if c > 1 && left => back,
        c if c > 1 && (right || tab) => on,
        c if c > 1 && up => {
            if at >= c {
                at - c
            } else {
                (at % c + (count.div_ceil(c) - 1) * c).min(count - 1)
            }
        }
        c if c > 1 && down => {
            if at + c >= count {
                at % c
            } else {
                at + c
            }
        }
        _ => {
            if k == " " || k == "Enter" {
                return Some(Msg::Confirm(at));
            }
            let number: usize = k.parse().ok().filter(|_| numbers)?;
            return (1..=count.min(9)).contains(&number).then(|| Msg::Confirm(number - 1));
        }
    };
    Some(Msg::Focus(next))
}

impl Game for Altair {
    const ID: &'static str = "altair";
    const NAME: &'static str = "Altair";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            div class="altair-theme app-page" {
                div class="altair-scan flex flex-col items-center justify-center flex-1 px-4 py-8" {}
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let coop = coop::Coop::open::<Msg>(start, cx);
        let mut game = Self {
            signed_in: start.user.is_some(),
            screen: Screen::Menu,
            settings_open: false,
            bestiary_open: false,
            runs: None,
            board: None,
            patch_notes: None,
            sign_in: false,
            focus: 0,
            meta: Meta::open(start.read(META_KEY).as_deref()),
            settings: Settings::open(start.read(SETTINGS_KEY).as_deref()),
            save_count: 0,
            fallback_run: None,
            chosen: None,
            lock_open: None,
            double_time_hint: false,
            heat_unlocked: 0.0,
            play: None,
            pending: Vec::new(),
            starting: None,
            start_count: 0,
            rebinding: None,
            codex_open: false,
            bestiary_tab: bestiary::Tab::Enemies,
            creature: None,
            toasts: Vec::new(),
            toast_count: 0,
            player: sfx::Player::default(),
            scene: Scene::default(),
            pointer: None,
            coop,
        };
        web::watch(cx);
        game.music();
        // A visitor has nothing saved on the account, and is not asked for it.
        if game.signed_in {
            cx.get(web::META_PATH, Msg::MetaLoaded);
        }
        game.check_unlocks(cx);
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        if let Some(sound) = pressed_sound(&msg) {
            self.sfx(sound, 1.0, cx);
        }
        let before = (self.screen, self.phase());
        self.apply(msg, cx);
        if (self.screen, self.phase()) != before {
            self.focus = 0;
            self.check_unlocks(cx);
            self.entered(before.1, cx);
        }
    }

    fn view(&self) -> Html {
        html! {
            div class="altair-theme app-page" {
                (self.toast_view())
                @if let Some(coop) = &self.coop {
                    (coop.view())
                } @else {
                    (self.solo())
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if let Some(coop) = &self.coop {
            return coop.key(key).map(Msg::Coop);
        }
        if key.dialog {
            return (key.key == "Escape").then_some(Msg::CloseModal);
        }
        if self.bestiary_open {
            return None;
        }
        if self.settings_open {
            return self.rebinding.is_some().then(|| Msg::Bind(key.code.clone()));
        }
        match self.screen {
            Screen::Menu if self.runs.is_none() => navigate(key, self.focus, menu::ITEMS, 0, false),
            Screen::ClassSelect if key.key == "Escape" => Some(Msg::Menu),
            Screen::ClassSelect => navigate(key, self.focus, CLASSES.len(), 4, false),
            Screen::Run => self.run_key(key),
            _ => None,
        }
    }

    fn moving(&self) -> bool {
        if let Some(coop) = &self.coop {
            return coop.moving();
        }
        match self.screen {
            Screen::Menu => self.backdrop_shows(),
            Screen::Run => !self.settings_open && self.play.as_ref().is_some_and(Play::moving),
            _ => false,
        }
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.pointer = cx.hands.at;
        if let Some(coop) = &mut self.coop {
            coop.frame(cx);
            return;
        }
        if self.screen == Screen::Run {
            let before = self.phase();
            self.step(cx);
            if self.phase() != before {
                self.focus = 0;
                self.check_unlocks(cx);
                self.entered(before, cx);
            }
        }
    }

    fn beat(&mut self, cx: &mut Cx<Msg>) {
        if let Some(coop) = &mut self.coop {
            coop.beat(cx);
        }
    }

    fn address(&self, path: &str, query: &str) -> Option<Msg> {
        self.coop.as_ref().and_then(|coop| coop.address(path, query)).map(Msg::Coop)
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if let Some(coop) = &mut self.coop {
            coop.draw(on);
            return;
        }
        if self.screen == Screen::Run {
            self.draw_run(on);
        } else if self.backdrop_shows() {
            self.scene.draw_menu_backdrop(on, self.pointer);
        }
    }

    fn away(&self) -> Option<Msg> {
        if let Some(coop) = &self.coop {
            return coop.away().map(Msg::Coop);
        }
        let live = matches!(self.phase(), Some(GamePhase::Playing | GamePhase::Paused | GamePhase::Upgrading));
        if live && web::leaving() {
            return Some(Msg::Leaving);
        }
        (self.phase() == Some(GamePhase::Playing)).then_some(Msg::Away)
    }

    fn playing(&self) -> bool {
        if let Some(coop) = &self.coop {
            return coop.playing();
        }
        !self.settings_open && self.phase() == Some(GamePhase::Playing)
    }
}

impl Altair {
    fn apply(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Menu => self.go_to_menu(),
            Msg::ClassSelect => self.class_select(cx),
            Msg::Multiplayer if self.signed_in => cx.go(coop::PATH),
            Msg::Multiplayer => self.sign_in = true,
            Msg::Shop => self.screen = Screen::Shop,
            Msg::OpenSettings => {
                self.settings_open = true;
                self.rebinding = None;
            }
            Msg::CloseSettings => self.settings_open = false,
            Msg::Bestiary => {
                self.bestiary_open = true;
                (self.codex_open, self.bestiary_tab, self.creature) = (false, bestiary::Tab::Enemies, None);
            }
            Msg::CloseBestiary => self.bestiary_open = false,
            Msg::Runs => self.open_runs(cx),
            Msg::CloseRuns => self.runs = None,
            Msg::PatchNotes => self.patch_notes = Some(Vec::new()),
            Msg::Leaderboard => self.open_board(menu::Category::Gold, cx),
            Msg::CloseModal => {
                self.board = None;
                self.patch_notes = None;
                self.sign_in = false;
            }
            Msg::Quit => cx.go("/games"),
            Msg::Focus(at) => self.focus = at,
            Msg::Confirm(at) => self.confirm(at, cx),
            Msg::Choose(id) => {
                if self.meta.unlocked(&id) {
                    self.chosen = Some(id);
                }
            }
            Msg::Begin => {
                if let Some(id) = self.chosen.clone() {
                    self.begin(&id, cx);
                }
            }
            Msg::Lock(open) => self.lock_open = open,
            Msg::Unlock(id) => self.unlock(&id, cx),
            Msg::DoubleTime => {
                let on = !self.settings.double_time();
                self.settings.0.state.set("doubleTime", &on);
                self.keep_settings(cx);
            }
            Msg::DoubleTimeHint(open) => self.double_time_hint = open,
            Msg::Heat(heat) => {
                self.settings.set_heat(heat);
                self.keep_settings(cx);
            }
            Msg::HeatLoaded(answer) => {
                #[derive(Deserialize)]
                struct Body {
                    unlocked: f64,
                }
                if let Some(body) = answer.found::<Body>() {
                    self.heat_unlocked = data::clamp_heat(body.unlocked);
                }
            }
            Msg::Issued(count, answer) => self.issued(count, Some(answer), cx),
            Msg::IssueLate(count) => self.issued(count, None, cx),
            Msg::Pick(at) => self.pick(at, cx),
            Msg::Banish(at) => self.banish(at, cx),
            Msg::Reroll => self.reroll(cx),
            Msg::Pause => self.toggle_pause(cx),
            Msg::PauseSettings => self.settings_open = true,
            Msg::Abandon => {
                self.finalize(false, cx);
                self.go_to_menu();
            }
            Msg::Away => self.hidden(),
            Msg::Leaving => {
                if matches!(self.phase(), Some(GamePhase::Playing | GamePhase::Paused | GamePhase::Upgrading)) {
                    self.finalize(true, cx);
                    self.go_to_menu();
                    self.settings_open = false;
                }
            }
            Msg::TipOver(slot) => self.tip(Some(slot), false),
            Msg::TipTap(slot) => self.tip(Some(slot), true),
            Msg::TipHide => self.tip(None, false),
            Msg::StickDown => self.stick(true),
            Msg::StickUp => self.stick(false),
            Msg::Again => {
                self.finalize(false, cx);
                self.play = None;
                self.class_select(cx);
            }
            Msg::ToShop => {
                self.finalize(false, cx);
                self.play = None;
                self.screen = Screen::Shop;
            }
            Msg::ToMenu => {
                self.finalize(false, cx);
                self.go_to_menu();
            }
            Msg::Buy(id) => self.buy(&id, cx),
            Msg::Rebind(action) => {
                self.rebinding = Some(action);
                // Off the button, so that Space and Enter can be bound.
                cx.focus("#altair-settings-title");
            }
            Msg::Bind(code) => {
                if let Some(action) = self.rebinding.take() {
                    self.settings.set_bind(&action, &code);
                    self.keep_settings(cx);
                }
            }
            Msg::ResetBinds => {
                self.settings.reset_binds();
                self.keep_settings(cx);
            }
            Msg::Volume(which, value) => {
                if let Ok(value) = value.parse::<f64>()
                    && ["master", "music", "sfx"].contains(&&*which)
                    && value.is_finite()
                {
                    self.settings.set_volume(&which, (value / 100.0).clamp(0.0, 1.0));
                    self.keep_settings(cx);
                    self.music();
                }
            }
            Msg::Zoom(value) => {
                if let Ok(value) = value.parse::<f64>() {
                    self.settings.set_zoom(value);
                    self.keep_settings(cx);
                }
            }
            Msg::ScreenShake => {
                let on = !self.settings.screen_shake();
                self.settings.0.state.set("screenShake", &on);
                self.keep_settings(cx);
            }
            Msg::Joystick(side) => {
                self.settings.0.state.set("joystickSide", &side);
                self.keep_settings(cx);
            }
            Msg::Tab(tab) => (self.bestiary_tab, self.creature) = (tab, None),
            Msg::Creature(id) => self.creature = id,
            Msg::Codex(open) => self.codex_open = open,
            Msg::Share(id) => {
                if let Some(entry) = data::CODEX.iter().find(|entry| entry.id.0 == id) {
                    let t = use_t("f-worlds");
                    web::share_card(cx, entry.id.0, t.s("codex-footer", "Altair codex - rmhstudios.com/altair").into());
                }
            }
            Msg::Board(category) => self.open_board(category, cx),
            Msg::BoardLoaded(category, answer) => self.board_loaded(category, answer, cx),
            Msg::PlaceLoaded(category, answer) => self.place_loaded(category, answer),
            Msg::RunsTab(coop) => self.runs_tab(coop, cx),
            Msg::More => self.runs_more(cx),
            Msg::Retry => self.runs_retry(cx),
            Msg::RunsLoaded(count, answer) => self.runs_loaded(count, answer),
            Msg::Note(entry) => {
                if let Some(open) = &mut self.patch_notes {
                    match open.iter().position(|had| *had == entry) {
                        Some(at) => drop(open.remove(at)),
                        None => open.push(entry),
                    }
                }
            }
            Msg::Dismiss(id) => self.dismiss(id, cx),
            Msg::ToastOut(id) => self.dismiss(id, cx),
            Msg::ToastGone(id) => self.toasts.retain(|toast| toast.id != id),
            Msg::MetaLoaded(answer) => self.meta_loaded(answer, cx),
            Msg::PurchaseSaved(before, ok) => {
                if !ok {
                    self.meta.revert(&before);
                    self.store_meta(cx);
                }
            }
            Msg::SaveNow(count) => {
                if count == self.save_count {
                    self.send_meta(false, cx);
                }
            }
            Msg::Saved | Msg::Scored => {}
            Msg::Packed(run, data) => self.packed(&run, data, cx),
            Msg::Handed(run, answer) => self.handed(&run, answer, cx),
            Msg::Poll(run) => self.poll(&run, cx),
            Msg::Verdict(run, answer) => self.verdict(&run, answer, cx),
            Msg::Coop(msg) => {
                if let Some(coop) = &mut self.coop {
                    coop.update(msg, cx);
                }
            }
        }
    }

    fn confirm(&mut self, at: usize, cx: &mut Cx<Msg>) {
        let next = match self.screen {
            Screen::Menu => [
                Msg::ClassSelect,
                Msg::Multiplayer,
                Msg::Shop,
                Msg::OpenSettings,
                Msg::Leaderboard,
                Msg::Bestiary,
                Msg::Runs,
                Msg::PatchNotes,
                Msg::Quit,
            ]
            .into_iter()
            .nth(at),
            Screen::ClassSelect => {
                let Some(class) = CLASSES.get(at).filter(|class| self.meta.unlocked(&class.id)) else { return };
                if self.chosen.as_deref() == Some(class.id.0) {
                    return self.begin(&class.id, cx);
                }
                Some(Msg::Choose(class.id.0.to_owned()))
            }
            Screen::Run => match self.phase() {
                Some(GamePhase::Paused) => [Msg::Pause, Msg::PauseSettings, Msg::Abandon].into_iter().nth(at),
                Some(GamePhase::Upgrading) => Some(Msg::Pick(at)),
                Some(GamePhase::Dead | GamePhase::Victory) => {
                    [Msg::Again, Msg::ToShop, Msg::ToMenu].into_iter().nth(at)
                }
                _ => None,
            },
            Screen::Shop => None,
        };
        if let Some(next) = next {
            self.apply(next, cx);
        }
    }

    fn go_to_menu(&mut self) {
        self.screen = Screen::Menu;
        self.play = None;
        self.chosen = None;
        self.starting = None;
    }

    fn class_select(&mut self, cx: &mut Cx<Msg>) {
        self.screen = Screen::ClassSelect;
        (self.chosen, self.lock_open, self.double_time_hint) = (None, None, false);
        // Signed out, offline or never won: 0, and the picker stays out of the way.
        self.heat_unlocked = 0.0;
        if self.signed_in {
            cx.get("/api/altair/heat", Msg::HeatLoaded);
        }
    }

    /// The screens `useEffect`s run on: the game over screen's sound.
    fn entered(&mut self, before: Option<GamePhase>, cx: &mut Cx<Msg>) {
        match self.phase() {
            Some(GamePhase::Dead) if before != Some(GamePhase::Dead) => self.ended(Sfx::Defeat, cx),
            Some(GamePhase::Victory) if before != Some(GamePhase::Victory) => self.ended(Sfx::Victory, cx),
            _ => {}
        }
    }

    fn backdrop_shows(&self) -> bool {
        self.screen == Screen::Menu && self.runs.is_none() && !self.bestiary_open && !self.settings_open
    }

    /// The run under way, for a test to bring to an end.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn run_mut(&mut self) -> Option<&mut crate::engine::solo_run::SoloRun> {
        self.play.as_mut()?.run.as_deref_mut()
    }

    // ── Sounds and notes ────────────────────────────────────────────────────────────────────────────────────────

    fn sfx(&mut self, event: Sfx, gain: f64, cx: &mut Cx<Msg>) {
        let volume = self.settings.volume("master") * self.settings.volume("sfx");
        let random = cx.random();
        if let Some(sounds) = self.player.play(event, gain, volume, cx.now, random) {
            cx.play(sounds);
        }
    }

    fn music(&self) {
        web::music_volume(self.settings.volume("master") * self.settings.volume("music"));
    }

    fn toast(&mut self, message: impl Into<String>, kind: &'static str, cx: &mut Cx<Msg>) {
        self.toast_count += 1;
        self.toasts.push(Toast { id: self.toast_count, message: message.into(), kind, exiting: false });
        cx.later(3_000.0, Msg::ToastOut(self.toast_count));
    }

    fn dismiss(&mut self, id: u32, cx: &mut Cx<Msg>) {
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id && !toast.exiting) {
            toast.exiting = true;
            cx.later(250.0, Msg::ToastGone(id));
        }
    }

    // ── What is kept ────────────────────────────────────────────────────────────────────────────────────────────

    fn store_meta(&mut self, cx: &mut Cx<Msg>) {
        cx.store(META_KEY, &self.meta.0.write());
    }

    /// The progress changed: written here at once, sent after a second's quiet.
    fn keep_meta(&mut self, cx: &mut Cx<Msg>) {
        self.store_meta(cx);
        self.save_count += 1;
        cx.later(1_000.0, Msg::SaveNow(self.save_count));
    }

    fn keep_settings(&mut self, cx: &mut Cx<Msg>) {
        cx.store(SETTINGS_KEY, &self.settings.0.write());
    }

    fn save_of(&self, keepalive: bool) -> web::SentSave {
        web::SentSave { body: self.meta.body(), fallback_run: self.fallback_run.clone(), keepalive }
    }

    /// Sends the progress now; what waited to be sent goes with it.
    fn send_meta(&mut self, keepalive: bool, cx: &mut Cx<Msg>) {
        self.save_count += 1;
        web::save_meta(cx, self.save_of(keepalive), |_| Msg::Saved);
    }

    /// A purchase is sent at once, and taken back if the server does not take it.
    fn send_purchase(&mut self, before: Before, cx: &mut Cx<Msg>) {
        self.store_meta(cx);
        self.save_count += 1;
        web::save_meta(cx, self.save_of(false), |ok| Msg::PurchaseSaved(before, ok));
    }

    fn meta_loaded(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        #[derive(Deserialize)]
        struct Body {
            data: Option<store::Obj>,
        }
        // Not signed in, offline or nothing saved yet: what is on this device stands.
        let Some(data) = answer.found::<Body>().and_then(|body| body.data) else { return };
        self.meta.take_server(&data);
        self.store_meta(cx);
    }

    fn check_unlocks(&mut self, cx: &mut Cx<Msg>) {
        if self.meta.check_unlocks() {
            self.keep_meta(cx);
        }
    }

    fn buy(&mut self, id: &str, cx: &mut Cx<Msg>) {
        let Some(def) = META_UPGRADES.iter().find(|def| def.id.0 == id) else { return };
        let t = use_t(C);
        match self.meta.purchase_upgrade(id) {
            Some(before) => {
                self.send_purchase(before, cx);
                let words = t.with("upgraded-name", "Upgraded {{name}}!", &[("name", &def.name)]);
                self.toast(words, "success", cx);
            }
            None => self.toast(t.s("not-enough-coins", "Not enough coins!"), "error", cx),
        }
    }

    fn unlock(&mut self, id: &str, cx: &mut Cx<Msg>) {
        let Some(class) = data::class(id) else { return };
        if class.unlock_cost <= 0.0 {
            return;
        }
        let t = use_t(C);
        match self.meta.purchase_class(id, class.unlock_cost) {
            Some(before) => {
                self.send_purchase(before, cx);
                let words = t.with("class-unlocked", "{{name}} unlocked!", &[("name", &class.name)]);
                self.toast(words, "success", cx);
                self.lock_open = None;
            }
            None => self.toast(t.s("not-enough-coins", "Not enough coins!"), "error", cx),
        }
    }

    // ── What is shown ───────────────────────────────────────────────────────────────────────────────────────────

    fn solo(&self) -> Html {
        let t = use_t(R);
        if self.bestiary_open {
            return html! {
                (self.header("menu", Some(t.s("bestiary", "Bestiary")), Some(Msg::CloseBestiary)))
                (self.bestiary_view())
            };
        }
        if self.settings_open {
            return html! {
                (self.header("settings", Some(t.s("settings", "Settings")), Some(Msg::CloseSettings)))
                (self.settings_view())
            };
        }
        match self.screen {
            Screen::Menu => html! {
                (self.header("menu", None, None))
                (self.menu_view())
                @if self.sign_in { (menu::sign_in()) }
            },
            Screen::ClassSelect => html! {
                (self.header("class_select", Some(t.s("class-select", "Class Select")), Some(Msg::Menu)))
                (self.class_view())
            },
            Screen::Shop => html! {
                (self.header("meta_shop", Some(t.s("meta-shop", "Meta Shop")), Some(Msg::Menu)))
                (self.shop_view())
            },
            Screen::Run => self.run_view(),
        }
    }

    fn header(&self, context: &str, title: Option<&str>, back: Option<Msg>) -> Html {
        let t = use_t(C);
        let coins = self.meta.coins();
        html! {
            header class="altair-scan-surface grid h-14 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 overflow-hidden border-b border-(--altair-border) bg-(--altair-bg) px-3 sm:px-4" {
                div class="flex min-w-0 items-center gap-2" {
                    @if let Some(back) = &back {
                        button type="button" data-do=(kit::act(back))
                            class="inline-flex min-h-11 min-w-11 items-center -ml-2 pl-2 text-sm font-medium text-(--altair-text-muted) hover:text-(--altair-accent) transition-colors" {
                            span class="flex items-center gap-1.5" {
                                (icons::icon("ArrowLeft", 16, "shrink-0 rtl-flip"))
                                span class="hidden xs:inline" { (t.s("back", "Back")) }
                                span class="sr-only xs:hidden" { (t.s("back", "Back")) }
                            }
                        }
                    }
                }
                h1 class="min-w-0 truncate px-2 text-center text-xl font-bold leading-tight tracking-wider text-(--altair-accent) sm:text-3xl"
                    style="font-family:var(--altair-font-display)" {
                    (title.unwrap_or("ALTAIR"))
                }
                div class="flex min-w-0 items-center justify-end gap-2" {
                    @if context == "meta_shop" {
                        span class="text-sm font-bold text-(--altair-warning)" {
                            (t.count("coins-balance", "{{count}} coin", "{{count}} coins", coins as i64))
                        }
                    }
                }
            }
        }
    }

    fn toast_view(&self) -> Html {
        html! {
            @if !self.toasts.is_empty() {
                div class="fixed top-[calc(1rem+var(--safe-top))] left-1/2 -translate-x-1/2 z-9999 flex flex-col gap-2 pointer-events-none"
                    data-key="toasts" role="status" {
                    @for toast in &self.toasts {
                        div data-key=(toast.id) data-do=(kit::act(&Msg::Dismiss(toast.id)))
                            class={
                                "pointer-events-auto px-4 py-2.5 rounded-(--altair-radius) text-sm font-medium shadow-(--altair-shadow) cursor-pointer "
                                (if toast.exiting { "altair-toast-exit" } else { "altair-toast-enter" })
                            }
                            style=(format!(
                                "background-color:var(--altair-toast-bg);border:1px solid var(--altair-{});color:var(--altair-text)",
                                match toast.kind { "error" => "danger", kind => kind }
                            )) {
                            (toast.message)
                        }
                    }
                }
            }
        }
    }
}
