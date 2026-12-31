//! The screens, and what happens between them (`ui/GameCanvas.tsx` and `engine/VegaGame.ts`). The rules are `engine`'s;
//! this runs them in real time, turns presses and keys into acts, keeps the save, sends the score and picks what shows.

#[cfg(target_arch = "wasm32")]
mod art;
#[cfg(target_arch = "wasm32")]
mod board;
pub mod fx;
mod names;
pub mod page;
pub mod sfx;
mod view;

use kit::{Answer, Cx, Game, Html, Key, Start, html};
use serde::{Deserialize, Serialize};

use crate::engine::data::{COLS, EnemyType, MapId, ROWS, TOWERS, TargetMode, TowerType, tower};
use crate::engine::grid::Cell;
use crate::engine::rules::{self, Assist, Clock, Did, NO_ASSIST, Profile, Step};
use crate::engine::sim::{Event, Phase, Refused, RunSave, Sim, Stats};
use crate::engine::wave::Plan;
use fx::Effects;
use sfx::Sfx;

/// The words of the game.
const NS: &str = "c-vega";
const RUN_KEY: &str = "rmh:vega:run";
const AUDIO_KEY: &str = "rmh:vega:audio";
const SEEN_KEY: &str = "rmh:vega:catalogued";
const TUTORIAL_KEY: &str = "rmh:vega:tutorial-done";
const BOARD_PATH: &str = "/api/vega/leaderboard";

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Map(MapId),
    Begin,
    Resume,
    Tutorial,
    Manual,
    CloseManual,
    SignIn,
    Mute,
    Speed,
    Pause,
    Unpause,
    Build(TowerType),
    Start,
    Upgrade,
    Sell,
    Mode(TargetMode),
    Dismiss,
    TutorialNext,
    TutorialSkip,
    Replay,
    Quit,
    Abandon,
    Overtime,
    CloseCase,
    Again,
    Menu,
    /// A finger or the mouse went down somewhere: sound may begin.
    Gesture,
    /// It went down on the board.
    Tap,
    #[serde(skip)]
    Key(Press),
    #[serde(skip)]
    Claimed(Answer),
    #[serde(skip)]
    Board(Answer),
    #[serde(skip)]
    Assists(Answer),
    #[serde(skip)]
    Scored(Answer),
}

#[derive(Clone, Copy, Debug)]
pub enum Press {
    Escape,
    Digit(usize),
    Arrow(i32, i32),
    Enter,
    Space,
    Upgrade,
    Sell,
    Target,
    Speed,
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Play,
    End,
}

#[derive(Clone, Copy, PartialEq)]
enum Submit {
    Idle,
    Sending,
    Saved,
    Record,
    Refused,
    Offline,
    SignedOut,
}

#[derive(Clone, Copy, PartialEq)]
enum Note {
    WaveStart,
    WaveEarly,
    Boss,
    WaveClear,
    Perfect,
    Leak,
    Catalogued,
    Funds,
    Blocked,
    Sever,
    Victory,
    Resumed,
}

#[derive(Clone, Copy)]
struct Line {
    id: u32,
    note: Note,
    wave: i32,
    amount: i64,
    enemy: Option<EnemyType>,
}

impl Line {
    fn of(note: Note) -> Self {
        Self { id: 0, note, wave: 0, amount: 0, enemy: None }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    username: String,
    highest_loop: f64,
    highest_level: f64,
}

struct Ended {
    map: MapId,
    score: f64,
    cleared: i32,
    complete: bool,
    contained: bool,
    stats: Stats,
    duration_ms: f64,
    achievements: Vec<&'static str>,
}

/// A run on the board.
struct Run {
    /// Its canvas is its own.
    number: u32,
    sim: Sim,
    clock: Clock,
    assist: Assist,
    fx: Effects,
    last_frame: f64,
    /// Seconds of play, for what turns and wobbles.
    time: f64,
    kill_budget: f64,
    fire_budget: f64,
    hover: Option<Cell>,
    cursor: Option<Cell>,
    pending_touch: Option<Cell>,
    selected: Option<u32>,
    build: Option<TowerType>,
    paused: bool,
    victory: bool,
    tutorial: Step,
    log: Vec<Line>,
    lines: u32,
    dossier: Option<EnemyType>,
    /// The bench the tutorial marks.
    bench: Cell,
    /// The next wave, composed once.
    next: Plan,
}

impl Run {
    fn log(&mut self, line: Line) {
        self.lines += 1;
        self.log.insert(0, Line { id: self.lines, ..line });
        self.log.truncate(6);
    }

    fn teach(&mut self, did: Did) {
        self.tutorial = rules::tutorial(self.tutorial, did);
    }

    fn choose(&mut self, build: Option<TowerType>) {
        self.pending_touch = None;
        if build.is_some() {
            self.selected = None;
            self.teach(Did::Select);
        }
        self.build = build;
    }

    fn select(&mut self, id: Option<u32>) {
        self.selected = id;
        self.build = None;
    }

    /// The free bench with the most corridor in a Synapse's reach.
    fn suggested(sim: &Sim) -> Cell {
        let Some(grid) = sim.board() else { return (0, 0) };
        let mut best = ((0, 0), -1);
        for (x, y) in grid.benches() {
            if !sim.can_build(x, y) {
                continue;
            }
            let v = i64::from(grid.coverage(x, y, tower(TowerType::Synapse).tiers.0[0].range));
            if v > best.1 {
                best = ((x, y), v);
            }
        }
        best.0
    }
}

struct Begin {
    map: MapId,
    from: Option<RunSave>,
    tutorial: bool,
}

pub struct Vega {
    signed_in: bool,
    screen: Screen,
    map: MapId,
    save: Option<RunSave>,
    board: Option<Vec<Row>>,
    assists_on: bool,
    muted: bool,
    manual: bool,
    tutorial_done: bool,
    /// Specimens met, as stored: one this game does not know stays.
    seen: Vec<String>,
    starting: Option<Begin>,
    run: Option<Box<Run>>,
    runs: u32,
    ended: Option<Box<Ended>>,
    submit: Submit,
    ranked: Option<bool>,
    assisted: bool,
    music: page::Music,
}

#[derive(Serialize, Deserialize)]
struct Audio {
    #[serde(default)]
    muted: bool,
}

fn read_save(start: &Start) -> Option<RunSave> {
    start.read_json::<RunSave>(RUN_KEY).filter(|save| save.v == 1)
}

impl Game for Vega {
    const ID: &'static str = "vega";
    const NAME: &'static str = "Project Vega";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! { div class="vega-root" {} }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        page::listen();
        let signed_in = start.user.is_some();
        cx.get(BOARD_PATH, Msg::Board);
        if signed_in {
            cx.get("/api/settings/game-assists", Msg::Assists);
        }
        let muted = start.read_json::<Audio>(AUDIO_KEY).is_some_and(|audio| audio.muted);
        Self {
            signed_in,
            screen: Screen::Menu,
            map: MapId::Intake,
            save: read_save(start),
            board: None,
            assists_on: false,
            muted,
            manual: false,
            tutorial_done: start.read(TUTORIAL_KEY).as_deref() == Some("1"),
            seen: start.read_json(SEEN_KEY).unwrap_or_default(),
            starting: None,
            run: None,
            runs: 0,
            ended: None,
            submit: Submit::Idle,
            ranked: None,
            assisted: false,
            music: page::Music::default(),
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Map(id) => self.map = id,
            Msg::Begin => self.begin(Begin { map: self.map, from: None, tutorial: false }, cx),
            Msg::Resume => {
                if let Some(save) = self.save.clone() {
                    self.begin(Begin { map: save.map, from: Some(save), tutorial: false }, cx);
                }
            }
            Msg::Tutorial => self.begin(Begin { map: MapId::Intake, from: None, tutorial: true }, cx),
            Msg::Again => {
                if let Some(map) = self.ended.as_ref().map(|ended| ended.map) {
                    self.begin(Begin { map, from: None, tutorial: false }, cx);
                }
            }
            Msg::Claimed(answer) => self.launch(answer, cx),
            Msg::Manual => self.manual = true,
            Msg::CloseManual => self.manual = false,
            Msg::SignIn => cx.go("/login"),
            Msg::Mute => {
                self.muted = !self.muted;
                cx.store_json(AUDIO_KEY, &Audio { muted: self.muted });
                self.music.set(self.muted);
            }
            Msg::Gesture => self.wake_sound(cx),
            Msg::Speed => {
                if let Some(run) = &mut self.run {
                    run.clock.toggle();
                }
            }
            Msg::Pause => {
                if let Some(run) = &mut self.run {
                    run.paused = true;
                }
            }
            Msg::Unpause => {
                if let Some(run) = &mut self.run {
                    run.paused = false;
                }
            }
            Msg::Build(kind) => {
                if let Some(run) = &mut self.run {
                    run.choose((run.build != Some(kind)).then_some(kind));
                }
            }
            Msg::Start => {
                if let Some(run) = &mut self.run {
                    run.sim.start_wave();
                }
            }
            Msg::Upgrade => self.upgrade(cx),
            Msg::Sell => self.sell(cx),
            Msg::Mode(mode) => {
                if let Some(run) = &mut self.run
                    && let Some(id) = run.selected
                {
                    run.sim.set_mode(id, mode);
                }
            }
            Msg::Dismiss => {
                if let Some(run) = &mut self.run {
                    run.dossier = None;
                }
            }
            Msg::TutorialNext => self.tutorial_event(Did::Next, cx),
            Msg::TutorialSkip => self.tutorial_event(Did::Skip, cx),
            Msg::Replay => {
                self.manual = false;
                if let Some(run) = &mut self.run {
                    run.teach(Did::Restart);
                    run.paused = false;
                }
            }
            Msg::Quit | Msg::Menu => self.back_to_menu(),
            Msg::Abandon | Msg::CloseCase => {
                if let Some(run) = &mut self.run {
                    run.paused = false;
                }
                self.finish(false, cx);
            }
            Msg::Overtime => {
                if let Some(run) = &mut self.run {
                    run.sim.continue_overtime();
                    run.victory = false;
                }
            }
            Msg::Tap => self.tap(cx),
            Msg::Key(press) => self.press(press, cx),
            Msg::Board(answer) => self.board = Some(answer.found().unwrap_or_default()),
            Msg::Assists(answer) => {
                #[derive(Deserialize)]
                struct View {
                    assists: Settings,
                }
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Settings {
                    hold_to_press: bool,
                    speed_floor: f64,
                    calm_visuals: bool,
                    color_safe: bool,
                    no_timed_input: bool,
                }
                self.assists_on = answer.found::<View>().is_some_and(|view| {
                    let s = view.assists;
                    s.hold_to_press || s.calm_visuals || s.color_safe || s.no_timed_input || s.speed_floor < 1.0
                });
            }
            Msg::Scored(answer) => self.scored(answer, cx),
        }
    }

    fn view(&self) -> Html {
        self.draw_page()
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.manual {
            return (key.key == "Escape").then_some(Msg::CloseManual);
        }
        let run = self.run.as_ref().filter(|run| self.screen == Screen::Play && !run.victory)?;
        if key.key == "Escape" {
            return Some(Msg::Key(Press::Escape));
        }
        if run.paused && !run.assist.pause_anywhere {
            return None;
        }
        // `parseInt` of the key: a digit of the row or the pad.
        if let Some(digit) = key.key.parse::<usize>().ok().filter(|d| (1..=TOWERS.len()).contains(d)) {
            return Some(Msg::Key(Press::Digit(digit)));
        }
        let control = page::on_control();
        if !control {
            let arrow = match key.key.as_str() {
                "ArrowUp" => Some((0, -1)),
                "ArrowDown" => Some((0, 1)),
                "ArrowLeft" => Some((-1, 0)),
                "ArrowRight" => Some((1, 0)),
                _ => None,
            };
            if let Some((x, y)) = arrow {
                return Some(Msg::Key(Press::Arrow(x, y)));
            }
        }
        if control {
            return None;
        }
        Some(Msg::Key(match key.key.as_str() {
            "Enter" if run.cursor.is_some() => Press::Enter,
            " " => Press::Space,
            "u" | "U" => Press::Upgrade,
            "Delete" | "Backspace" => Press::Sell,
            "t" | "T" => Press::Target,
            "f" | "F" => Press::Speed,
            _ => return None,
        }))
    }

    fn moving(&self) -> bool {
        self.screen == Screen::Play && self.run.is_some()
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.tick(cx);
    }

    fn away(&self) -> Option<Msg> {
        self.playing().then_some(Msg::Pause)
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Play && !self.manual && self.run.as_ref().is_some_and(|run| !run.paused)
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        let still = page::still();
        let run = self.run.as_deref().filter(|_| self.screen == Screen::Play);
        board::draw(on, run.map(|run| self.scene(run, still)));
    }
}

impl Vega {
    #[cfg(target_arch = "wasm32")]
    fn scene<'a>(&self, run: &'a Run, still: bool) -> board::Scene<'a> {
        let cursor = run.cursor.or(run.pending_touch).or(run.hover).map(|(cx, cy)| board::Cursor {
            cx,
            cy,
            build: run.build,
            valid: run.build.is_none_or(|b| run.sim.can_build(cx, cy) && run.sim.serum >= tower(b).tiers.0[0].cost),
            keyboard: run.cursor.is_some(),
        });
        board::Scene {
            sim: &run.sim,
            effects: &run.fx,
            time: run.time,
            cursor,
            selected: run.selected.and_then(|id| run.sim.tower(id)),
            still,
        }
    }

    fn sound(&self, cx: &mut Cx<Msg>, name: Sfx) {
        if !self.muted {
            cx.play(sfx::of(name));
        }
    }

    /// Inside a press, where a browser lets sound begin.
    fn wake_sound(&mut self, cx: &mut Cx<Msg>) {
        cx.play(Vec::new());
        self.music.start(self.muted);
    }

    fn begin(&mut self, what: Begin, cx: &mut Cx<Msg>) {
        if self.starting.is_some() {
            return;
        }
        self.wake_sound(cx);
        self.starting = Some(what);
        if self.signed_in {
            cx.send("POST", "/api/games/vega/assist-run", None::<&()>, Msg::Claimed);
        } else {
            self.launch(Answer { status: 0, text: String::new() }, cx);
        }
    }

    /// The server's claim is in (any failure is the plain game): the board is set up.
    fn launch(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let Some(begin) = self.starting.take() else { return };
        #[derive(Deserialize)]
        struct Claim {
            profile: Profile,
        }
        let assist = answer.found::<Claim>().map_or(NO_ASSIST, |claim| rules::assist_flags(Some(&claim.profile)));
        let step =
            if !begin.tutorial && (self.tutorial_done || begin.from.is_some()) { Step::Done } else { Step::Welcome };
        let (mut sim, elapsed) = match &begin.from {
            Some(save) => (Sim::restore(save), save.elapsed_ms),
            None => (Sim::new(begin.map, (cx.random() * 2_147_483_648.0) as i64), 0.0),
        };
        sim.grid();
        self.runs += 1;
        let bench = Run::suggested(&sim);
        let next = sim.next_plan();
        let mut run = Run {
            number: self.runs,
            clock: Clock::new(elapsed, assist.min_speed),
            assist,
            fx: Effects::new(assist),
            last_frame: cx.now,
            time: 0.0,
            kill_budget: 0.0,
            fire_budget: 0.0,
            hover: None,
            cursor: None,
            pending_touch: None,
            selected: None,
            build: None,
            paused: false,
            victory: false,
            tutorial: step,
            log: Vec::new(),
            lines: 0,
            dossier: None,
            bench,
            next,
            sim,
        };
        if begin.from.is_some() {
            run.log(Line { wave: run.sim.wave, ..Line::of(Note::Resumed) });
        }
        self.submit = Submit::Idle;
        self.ranked = None;
        self.ended = None;
        self.manual = false;
        self.assisted = assist.active;
        self.map = run.sim.map;
        self.screen = Screen::Play;
        self.check_dossier(&mut run, cx);
        self.run = Some(Box::new(run));
    }

    /// Before a wave that catalogues a specimen the player has never met, show its dossier.
    fn check_dossier(&mut self, run: &mut Run, cx: &mut Cx<Msg>) {
        if run.sim.phase != Phase::Build {
            return;
        }
        let fresh: Vec<EnemyType> =
            run.next.introduces.iter().copied().filter(|t| !self.seen.iter().any(|s| s == t.word())).collect();
        let Some(&first) = fresh.first() else { return };
        run.dossier = Some(first);
        for t in fresh {
            self.seen.push(t.word().into());
            run.log(Line { enemy: Some(t), ..Line::of(Note::Catalogued) });
        }
        cx.store_json(SEEN_KEY, &self.seen);
    }

    fn keep_tutorial(&mut self, cx: &mut Cx<Msg>) {
        if !self.tutorial_done && self.run.as_ref().is_some_and(|run| run.tutorial == Step::Done) {
            self.tutorial_done = true;
            cx.store(TUTORIAL_KEY, "1");
        }
    }

    fn tutorial_event(&mut self, did: Did, cx: &mut Cx<Msg>) {
        if let Some(run) = &mut self.run {
            run.teach(did);
        }
        self.keep_tutorial(cx);
    }

    fn act_on(&mut self, cell: Cell, cx: &mut Cx<Msg>) {
        let Some(run) = &mut self.run else { return };
        if let Some(id) = run.sim.tower_at(cell.0, cell.1).map(|t| t.id) {
            run.select(Some(id));
            return;
        }
        let Some(build) = run.build else {
            run.select(None);
            return;
        };
        let sound = match run.sim.place(build, cell.0, cell.1) {
            Ok(()) => {
                run.teach(Did::Placed);
                // Kept chosen while the player can afford another.
                if run.sim.serum < tower(build).tiers.0[0].cost {
                    run.build = None;
                }
                Sfx::Place
            }
            Err(refused) => {
                run.log(Line::of(if refused == Refused::Funds { Note::Funds } else { Note::Blocked }));
                Sfx::Error
            }
        };
        self.sound(cx, sound);
    }

    fn upgrade(&mut self, cx: &mut Cx<Msg>) {
        let Some(run) = &mut self.run else { return };
        let Some(id) = run.selected else { return };
        let sound = match run.sim.upgrade(id) {
            Ok(()) => {
                run.teach(Did::Upgraded);
                Sfx::Upgrade
            }
            Err(refused) => {
                if refused == Refused::Funds {
                    run.log(Line::of(Note::Funds));
                }
                Sfx::Error
            }
        };
        self.sound(cx, sound);
    }

    fn sell(&mut self, cx: &mut Cx<Msg>) {
        let Some(run) = &mut self.run else { return };
        let Some(id) = run.selected else { return };
        let sold = run.sim.sell(id).is_ok();
        run.selected = None;
        if sold {
            self.sound(cx, Sfx::Sell);
        }
    }

    fn tap(&mut self, cx: &mut Cx<Msg>) {
        self.wake_sound(cx);
        let Some(run) = &mut self.run else { return };
        let Some(pointer) = page::pointer().filter(|p| !p.mouse || p.button == 0) else { return };
        let Some(cell) = pointer.cell() else { return };
        run.cursor = None;
        if run.paused && !run.assist.pause_anywhere {
            return;
        }
        // A finger with an instrument chosen: the first tap previews, a second on the same bench places.
        if !pointer.mouse
            && run.build.is_some()
            && run.sim.tower_at(cell.0, cell.1).is_none()
            && run.pending_touch != Some(cell)
        {
            run.pending_touch = Some(cell);
            return;
        }
        run.pending_touch = None;
        self.act_on(cell, cx);
        self.keep_tutorial(cx);
    }

    fn press(&mut self, press: Press, cx: &mut Cx<Msg>) {
        let Some(run) = &mut self.run else { return };
        match press {
            Press::Escape => {
                if run.build.is_some() || run.selected.is_some() || run.cursor.is_some() {
                    run.choose(None);
                    run.select(None);
                    run.cursor = None;
                } else {
                    run.paused = !run.paused;
                }
            }
            Press::Digit(n) => {
                let kind = TOWERS[n - 1];
                run.choose((run.build != Some(kind)).then_some(kind));
                if run.cursor.is_none() {
                    run.cursor = Some(Run::suggested(&run.sim));
                }
            }
            Press::Arrow(x, y) => {
                let from = run.cursor.unwrap_or_else(|| Run::suggested(&run.sim));
                run.cursor = Some(((from.0 + x).clamp(0, COLS - 1), (from.1 + y).clamp(0, ROWS - 1)));
            }
            Press::Enter => {
                if let Some(cell) = run.cursor {
                    self.act_on(cell, cx);
                }
            }
            Press::Space => drop(run.sim.start_wave()),
            Press::Upgrade => self.upgrade(cx),
            Press::Sell => self.sell(cx),
            Press::Target => {
                let t = run.selected.and_then(|id| run.sim.tower(id));
                if let Some((id, mode)) = t
                    .filter(|t| t.def().kind.is_some() && t.def().attack != crate::engine::data::Attack::Aura)
                    .map(|t| (t.id, t.mode))
                {
                    let next = match mode {
                        TargetMode::First => TargetMode::Strong,
                        TargetMode::Strong => TargetMode::Last,
                        TargetMode::Last => TargetMode::First,
                    };
                    run.sim.set_mode(id, next);
                }
            }
            Press::Speed => run.clock.toggle(),
        }
        self.keep_tutorial(cx);
    }

    /// One frame: the steps that are due, then what they said.
    fn tick(&mut self, cx: &mut Cx<Msg>) {
        let still = page::still();
        let Some(run) = &mut self.run else { return };
        let delta = cx.now - run.last_frame;
        run.last_frame = cx.now;
        if page::focused_board() && run.cursor.is_none() {
            run.cursor = Some(Run::suggested(&run.sim));
        }
        run.hover = page::pointer().filter(|p| p.mouse).and_then(|p| p.cell());
        run.clock.paused = run.paused || self.manual;
        let steps = run.clock.frame(delta, run.sim.phase == Phase::Wave);
        for _ in 0..steps {
            run.sim.step();
        }
        let events = run.sim.drain();
        let dt = if run.clock.paused { 0.0 } else { delta.min(100.0) / 1000.0 };
        run.time += dt;
        run.kill_budget = f64::min(4.0, run.kill_budget + dt * 8.0);
        run.fire_budget = f64::min(3.0, run.fire_budget + dt * 6.0);
        if !events.is_empty() {
            run.fx.ingest(&events, still);
        }
        let mut sounds = Vec::new();
        let (mut cleared, mut over) = (false, None);
        for event in &events {
            match *event {
                Event::WaveStart { wave, early, boss } => {
                    let note = if boss.is_some() {
                        Note::Boss
                    } else if early {
                        Note::WaveEarly
                    } else {
                        Note::WaveStart
                    };
                    run.log(Line { wave, enemy: boss, ..Line::of(note) });
                    sounds.push(if boss.is_some() { Sfx::Boss } else { Sfx::Wave });
                    run.teach(Did::WaveStart);
                    run.dossier = None;
                }
                Event::WaveClear { wave, perfect, serum, income, .. } => {
                    cleared = true;
                    let note = if perfect { Note::Perfect } else { Note::WaveClear };
                    run.log(Line { wave, amount: (serum + income) as i64, ..Line::of(note) });
                    sounds.push(Sfx::Clear);
                    run.teach(Did::WaveClear);
                }
                Event::Leak { amount, enemy, .. } => {
                    run.log(Line { amount: amount as i64, enemy: Some(enemy), ..Line::of(Note::Leak) });
                    sounds.push(Sfx::Leak);
                }
                Event::Kill { boss, .. } => {
                    if run.kill_budget >= 1.0 || boss {
                        run.kill_budget -= 1.0;
                        sounds.push(Sfx::Kill);
                    }
                }
                Event::Fire { tower, .. } => {
                    if run.fire_budget >= 1.0 && matches!(tower, TowerType::Lobotomizer | TowerType::Defibrillator) {
                        run.fire_budget -= 1.0;
                        sounds.push(Sfx::Fire);
                    }
                }
                Event::Sever { .. } => run.log(Line::of(Note::Sever)),
                Event::Victory => {
                    run.log(Line::of(Note::Victory));
                    run.victory = true;
                    sounds.push(Sfx::Victory);
                }
                Event::Over { complete } => over = Some(complete),
                _ => {}
            }
        }
        run.fx.update(dt);
        if cleared {
            run.next = run.sim.next_plan();
        }
        // A wave that was called is the manifest's no longer.
        if run.next.wave != run.sim.wave + 1 {
            run.next = run.sim.next_plan();
        }
        for name in sounds {
            self.sound(cx, name);
        }
        if let Some(complete) = over {
            self.finish(complete, cx);
        } else if cleared && let Some(mut run) = self.run.take() {
            if run.sim.phase == Phase::Build {
                self.save = run.sim.save(run.clock.elapsed_ms);
                match &self.save {
                    Some(save) => cx.store_json(RUN_KEY, save),
                    None => cx.forget(RUN_KEY),
                }
                self.check_dossier(&mut run, cx);
            }
            self.run = Some(run);
        }
        self.keep_tutorial(cx);
    }

    /// The run is over, or given up: the report is shown and filed.
    fn finish(&mut self, complete: bool, cx: &mut Cx<Msg>) {
        let Some(run) = self.run.take() else { return };
        let Run { sim, clock, .. } = *run;
        let s = &sim.stats;
        let ended = Ended {
            map: sim.map,
            score: sim.score,
            cleared: sim.cleared,
            complete,
            contained: sim.victory_shown,
            duration_ms: (clock.elapsed_ms + 0.5).floor(),
            achievements: rules::achievements(&rules::Facts {
                map: sim.map,
                cleared: sim.cleared,
                integrity_lost: s.integrity_lost,
                types_built: &s.types_built,
                max_tier: s.max_tier,
                early_calls: s.early_calls,
                bosses_killed: s.bosses_killed,
                biobank_income: s.biobank_income,
            }),
            stats: s.clone(),
        };
        self.sound(cx, if complete { Sfx::Victory } else { Sfx::Over });
        cx.forget(RUN_KEY);
        self.save = None;
        self.screen = Screen::End;
        self.submit(&ended, cx);
        self.ended = Some(Box::new(ended));
    }

    fn submit(&mut self, r: &Ended, cx: &mut Cx<Msg>) {
        if !self.signed_in {
            self.submit = Submit::SignedOut;
            return;
        }
        if r.cleared == 0 {
            self.submit = Submit::Idle;
            return;
        }
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Facts<'a> {
            integrity_lost: i64,
            types_built: &'a [TowerType],
            max_tier: usize,
            early_calls: i64,
            bosses_killed: i64,
            biobank_income: i64,
        }
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            score: i64,
            cleared: i32,
            map: MapId,
            duration_ms: i64,
            facts: Facts<'a>,
        }
        let s = &r.stats;
        let body = Body {
            score: r.score as i64,
            cleared: r.cleared,
            map: r.map,
            duration_ms: r.duration_ms as i64,
            facts: Facts {
                integrity_lost: s.integrity_lost as i64,
                types_built: &s.types_built,
                max_tier: s.max_tier,
                early_calls: s.early_calls,
                bosses_killed: s.bosses_killed,
                biobank_income: s.biobank_income as i64,
            },
        };
        self.submit = Submit::Sending;
        cx.send("POST", "/api/vega/score", Some(&body), Msg::Scored);
    }

    fn scored(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Filed {
            ranked: bool,
            is_record: bool,
        }
        let status = answer.status;
        match answer.found::<Filed>() {
            Some(filed) => {
                self.ranked = Some(filed.ranked);
                self.submit = if filed.ranked && filed.is_record { Submit::Record } else { Submit::Saved };
                // The board again, now that it has this run.
                cx.get(BOARD_PATH, Msg::Board);
            }
            None => self.submit = if status >= 300 { Submit::Refused } else { Submit::Offline },
        }
    }

    fn back_to_menu(&mut self) {
        self.run = None;
        self.ended = None;
        self.manual = false;
        self.screen = Screen::Menu;
    }
}
