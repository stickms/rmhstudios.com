//! The page: `components/daily-puzzles/globeset/GlobeSetGame.tsx`, its state and what happens to it.

mod card;
#[cfg(target_arch = "wasm32")]
mod device;
mod globe;
mod icons;
mod race;
mod view;

use daily::leaderboard::{self, Board};
use daily::persist::{self, PuzzleResult, ScoreBody, Store, shapes};
use daily::seed::{self, Day};
use daily::shell::Copying;
use daily::stats::{self, DailyStats};
use kit::cx::Key;
use kit::json;
use kit::{Answer, Cx, Game, Html, Live, Start, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::save::{self, Snapshot, Stats, Stored};
use crate::engine::{self, Card, Run, Summary};

const MODE: &str = "globeset";
const SOLVER_STEP_MS: f64 = 850.0;
const AUTOSAVE_MS: f64 = 2000.0;
const CLOCK_MS: f64 = 250.0;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Msg {
    Tab(bool),
    View,
    Shapes,
    Rules(bool),
    Toggle(Card),
    Clear,
    Hint,
    GiveUp,
    Confirm(bool),
    Escape,
    Tick(u32),
    Autosave,
    Away,
    SolveTick(u32),
    SolveApply(u32),
    Quiet(u32),
    Down,
    Pointer {
        at: usize,
        what: String,
    },
    History,
    Pick(String),
    Saved(String, u16, String),
    Synced(u16, String),
    Friends(String, u16, String),
    Posted(u16, ScoreBody),
    Repost(ScoreBody),
    Reposted(u16),
    Board(leaderboard::Msg),
    Stats(u16, String),
    Copy,
    Copied(bool),
    Uncopy(u32),
    Race(race::Msg),
    /// What `js/device.ts` says.
    Device(String),
    Gyro,
    EnterRoom,
    LeaveRoom,
}

/// `js/device.ts`'s words.
#[derive(Deserialize)]
enum Said {
    Can { ar: bool, room: bool },
    Motion { offered: bool, enabled: bool },
    Tilt(Option<[f64; 4]>),
    Denied,
    Camera(String),
    Ar(String),
    Pick(usize),
}

/// What this device can do, and the gyroscope's state.
#[derive(Default)]
pub struct Device {
    ar: bool,
    room: bool,
    tilt: bool,
    tilting: bool,
    /// Samples are coming.
    sensing: bool,
}

#[derive(Serialize)]
struct RoomState<'a> {
    board: &'a [Card],
    selected: &'a [Card],
    hinted: &'a [Card],
    shapes: bool,
}

/// What the React page's `resultJson` is: `solverFrom` is written even when there was none.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultJson<'a> {
    sizes: &'a [usize],
    misses: u32,
    hints: u32,
    solver_used: bool,
    solver_from: Option<usize>,
}

/// The board's copy of it, without `solverFrom` (`GlobeSetResults`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardJson<'a> {
    sizes: &'a [usize],
    misses: u32,
    hints: u32,
    solver_used: bool,
}

pub struct Globeset {
    today: Day,
    day: Day,
    date: String,
    signed_in: bool,
    run: Run,
    selected: Vec<Card>,
    hinted: Vec<Card>,
    solving: Vec<Card>,
    solver: bool,
    solver_places: Vec<usize>,
    solver_from: Option<usize>,
    banked: f64,
    since: Option<f64>,
    elapsed: f64,
    /// Older timers are let die.
    clock_n: u32,
    solver_n: u32,
    completed: bool,
    flat: bool,
    shapes: bool,
    race_tab: bool,
    rules: bool,
    confirm: bool,
    said: Option<(u32, String)>,
    said_n: u32,
    store: Store,
    saved: Option<PuzzleResult>,
    stats: Stats,
    server_streak: u32,
    board: Board,
    copying: Copying,
    history: bool,
    friends: Option<daily::shell::Summary>,
    globe: globe::Globe,
    race: race::Race,
    device: Device,
    /// The camera room is open, and whether its picture has come.
    camera: Option<bool>,
    /// A WebXR session is asked for, and whether the globe has been put down.
    xr: Option<bool>,
    xr_running: bool,
}

/// What `localStorage` holds under `key` now, or what it held when the page began.
fn kept(key: &str, had: impl FnOnce() -> Option<String>) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = had;
        kit::browser::kept(key)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = key;
        had()
    }
}

/// A colour-vision mode is set, so distinct shapes begin on.
fn colour_vision() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let html = kit::browser::document().document_element();
        html.and_then(|h| h.get_attribute("data-color-vision")).is_some_and(|mode| !mode.is_empty() && mode != "none")
    }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

impl Globeset {
    fn is_today(&self) -> bool {
        self.day == self.today
    }

    fn finished(&self) -> bool {
        self.run.complete()
    }

    /// No input, no clock, no autosave.
    fn locked(&self) -> bool {
        self.finished() || self.solver || self.saved.is_some()
    }

    fn read_clock(&self, now: f64) -> f64 {
        self.banked + self.since.map_or(0.0, |since| now - since)
    }

    fn stop_clock(&mut self, now: f64) {
        self.banked = self.read_clock(now);
        self.since = None;
        self.elapsed = self.banked;
    }

    fn tick_on(&mut self, cx: &mut Cx<Msg>) {
        self.clock_n += 1;
        if !self.locked() {
            cx.later(CLOCK_MS, Msg::Tick(self.clock_n));
        }
    }

    fn say(&mut self, cx: &mut Cx<Msg>, line: String) {
        self.said_n += 1;
        self.said = Some((self.said_n, line));
        cx.later(4000.0, Msg::Quiet(self.said_n));
    }

    /// The run of a day: the one stored for today, or a fresh deal.
    fn open(&mut self, day: Day, cx: &mut Cx<Msg>, start: Option<&Start>) {
        self.day = day;
        self.date = day.key();
        self.completed = false;
        self.solver_from = None;
        (self.selected, self.hinted, self.solving) = (Vec::new(), Vec::new(), Vec::new());
        self.solver = false;
        self.solver_n += 1;
        self.friends = None;
        self.copying = Copying::default();
        self.board.close();

        let stored = if day == self.today {
            let text = kept(save::RUN_KEY, || start.and_then(|s| s.read(save::RUN_KEY)));
            save::load_run(text, &self.date)
        } else {
            Stored::None
        };
        match stored {
            Stored::Run(run, elapsed) => (self.run, self.banked) = (*run, elapsed),
            other => {
                if matches!(other, Stored::Broken) {
                    cx.forget(save::RUN_KEY);
                }
                (self.run, self.banked) = (Run::new(engine::deal_for_date(&self.date)), 0.0);
            }
        }
        self.since = Some(cx.clock);
        self.elapsed = self.banked;

        self.store.refresh();
        self.saved = self.store.result(MODE, &self.date);
        if self.signed_in {
            let date = self.date.clone();
            let path = persist::result_path(MODE, &date);
            cx.get(&path, move |a| Msg::Saved(date, a.status, a.text));
            cx.get(&persist::results_path(MODE), |a| Msg::Synced(a.status, a.text));
            if day != self.today {
                let date = self.date.clone();
                let path = ["/api/daily-puzzles/following/summary?date=", &date].concat();
                cx.get(&path, move |a| Msg::Friends(date, a.status, a.text));
            }
        }
        self.tick_on(cx);
        self.settle(cx);
    }

    fn snapshot(&self, cx: &mut Cx<Msg>) {
        if self.is_today() && self.saved.is_none() && !self.finished() {
            let snapshot = Snapshot::of(&self.run, &self.date, self.read_clock(cx.clock), cx.clock);
            cx.store_json(save::RUN_KEY, &snapshot);
        }
    }

    /// The run this page finished, or the one stored for the day.
    fn summary(&self) -> Option<Summary> {
        let number = self.day.puzzle_number();
        if self.finished() {
            return Some(self.run.summary(&self.date, number, (self.elapsed / 1000.0).round()));
        }
        let saved = self.saved.as_ref()?;
        let json = shapes::GlobeSet::read(&saved.result_json);
        Some(Summary {
            date_key: self.date.clone(),
            puzzle_number: number,
            time_seconds: saved.time_seconds.unwrap_or(0.0),
            sizes: json.sizes?.iter().map(|&n| n.max(0.0) as usize).collect(),
            misses: json.misses.max(0.0) as u32,
            hints: json.hints.max(0.0) as u32,
            solver_used: json.solver_used,
        })
    }

    fn solver_from(&self) -> Option<usize> {
        match &self.saved {
            Some(saved) if !self.finished() => {
                shapes::GlobeSet::read(&saved.result_json).solver_from.map(|n| n.max(0.0) as usize)
            }
            _ => self.solver_from,
        }
    }

    fn streak(&self) -> u32 {
        self.stats.streak(&self.today.key())
    }

    /// The streak the line under the share button says.
    fn mode_streak(&self) -> u32 {
        let rows = stats::local_rows(&self.store, &[]);
        stats::mode_streak(&rows, MODE, self.today).max(self.server_streak)
    }

    /// Opens the day's board under a result.
    fn settle(&mut self, cx: &mut Cx<Msg>) {
        let Some(summary) = self.summary() else { return };
        if !self.is_today() {
            return;
        }
        let result = persist::raw(&BoardJson {
            sizes: &summary.sizes,
            misses: summary.misses,
            hints: summary.hints,
            solver_used: summary.solver_used,
        });
        let run = leaderboard::Run {
            mode: MODE.to_owned(),
            date: self.date.clone(),
            score: Some(f64::from(summary.points())),
            moves: None,
            hint_used: summary.hints > 0,
            dnf: summary.solver_used,
            result: Some(result),
            time: Some((!summary.solver_used).then_some(summary.time_seconds)),
        };
        self.board.open(cx, Msg::Board, run);
    }

    /// Lands a finished run: the record, the shared store, the server.
    fn land(&mut self, cx: &mut Cx<Msg>) {
        self.completed = true;
        self.stop_clock(cx.clock);
        cx.forget(save::RUN_KEY);
        let seconds = (self.banked / 1000.0 + 0.5).floor();
        let summary = self.run.summary(&self.date, self.day.puzzle_number(), seconds);
        let had = kept(save::STATS_KEY, || kit::json::write(&self.stats));
        self.stats = Stats::load(had).record(
            &self.date,
            summary.time_seconds as u32,
            summary.sizes.len() as u32,
            summary.solver_used,
        );
        cx.store_json(save::STATS_KEY, &self.stats);
        let result = ResultJson {
            sizes: &summary.sizes,
            misses: summary.misses,
            hints: summary.hints,
            solver_used: summary.solver_used,
            solver_from: self.solver_from,
        };
        let run = PuzzleResult::now(cx, &self.date, f64::from(summary.points()), Some(summary.time_seconds), &result);
        self.store.finish(cx, MODE, &self.date, &run, self.signed_in, Msg::Posted);
        self.saved = self.store.result(MODE, &self.date).or(Some(run));
        if self.signed_in {
            cx.get(stats::STATS_PATH, |a| Msg::Stats(a.status, a.text));
        }
        self.settle(cx);
    }

    fn toggle(&mut self, card: Card, cx: &mut Cx<Msg>) {
        if self.locked() || !self.run.board.contains(&card) {
            return;
        }
        let taken = self.run.found.len();
        self.selected = self.run.toggle(&self.selected, card, self.read_clock(cx.clock));
        if self.run.found.len() > taken {
            (self.hinted, self.solving) = (Vec::new(), Vec::new());
        }
    }

    fn solve_tick(&mut self, cx: &mut Cx<Msg>) {
        if !self.solver {
            return;
        }
        let places = if self.finished() { None } else { engine::find_smallest(&self.run.board) };
        let Some(places) = places else {
            self.solving.clear();
            self.solver = false;
            return;
        };
        self.solving = places.iter().map(|&i| self.run.board[i]).collect();
        self.solver_places = places;
        cx.later(SOLVER_STEP_MS * 0.55, Msg::SolveApply(self.solver_n));
        cx.later(SOLVER_STEP_MS, Msg::SolveTick(self.solver_n));
    }

    fn take(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Tab(race) => {
                if race != self.race_tab {
                    self.race_tab = race;
                    if race {
                        self.race.enter(cx);
                    } else {
                        self.race.exit(cx);
                    }
                }
            }
            Msg::View => {
                self.flat = !self.flat;
                cx.store(save::VIEW_KEY, if self.flat { "board" } else { "globe" });
            }
            Msg::Shapes => {
                self.shapes = !self.shapes;
                cx.store(save::SHAPES_KEY, if self.shapes { "1" } else { "0" });
            }
            Msg::Rules(open) => self.rules = open,
            Msg::Toggle(card) => {
                // A drag that happened to end on a card is a turn, not a press.
                if !self.flat && self.globe.dragged() {
                    return;
                }
                if !self.flat {
                    cx.vibrate(6);
                }
                if self.race_tab {
                    self.race.toggle(card, cx);
                } else {
                    self.toggle(card, cx);
                }
            }
            Msg::Clear => {
                if self.race_tab {
                    self.race.clear();
                } else {
                    self.selected.clear();
                }
            }
            Msg::Hint => {
                if !self.locked()
                    && !self.race_tab
                    && let Some(cards) = self.run.hint(self.hinted.len())
                {
                    let n = cards.len();
                    self.hinted = cards;
                    let line = use_t("c-daily-puzzles").with(
                        "globeset-hint-toast",
                        "Highlighted {{n}} of the cards in a GlobeSet.",
                        &[("n", &n)],
                    );
                    self.say(cx, line.into_owned());
                }
            }
            Msg::GiveUp => self.confirm = !self.locked(),
            Msg::Confirm(yes) => {
                self.confirm = false;
                if yes && !self.locked() {
                    self.stop_clock(cx.clock);
                    self.solver_from = Some(self.run.found.len());
                    (self.selected, self.hinted) = (Vec::new(), Vec::new());
                    self.solver = true;
                    self.solver_n += 1;
                    self.solve_tick(cx);
                }
            }
            Msg::Escape => {
                if self.confirm {
                    self.confirm = false;
                } else if self.rules {
                    self.rules = false;
                } else {
                    self.take(Msg::Clear, cx);
                }
            }
            Msg::Tick(n) => {
                if n == self.clock_n && !self.locked() {
                    self.elapsed = self.read_clock(cx.clock);
                    cx.later(CLOCK_MS, Msg::Tick(n));
                }
            }
            Msg::Autosave => {
                self.snapshot(cx);
                cx.later(AUTOSAVE_MS, Msg::Autosave);
            }
            Msg::Away => self.snapshot(cx),
            Msg::SolveTick(n) => {
                if n == self.solver_n {
                    self.solve_tick(cx);
                }
            }
            Msg::SolveApply(n) => {
                if n == self.solver_n && self.solver {
                    self.run.solve_step(&self.solver_places, self.banked);
                    self.solving.clear();
                    if self.finished() {
                        self.solver = false;
                    }
                }
            }
            Msg::Quiet(n) => {
                if self.said.as_ref().is_some_and(|(of, _)| *of == n) {
                    self.said = None;
                }
            }
            Msg::Down => {
                let locked = if self.race_tab { self.race.locked(cx.clock) } else { self.locked() };
                if !locked {
                    self.globe.down(cx);
                }
            }
            Msg::Pointer { at, what } => {
                if what.starts_with("focus") {
                    self.globe.face(at);
                }
            }
            Msg::History => self.history = !self.history,
            Msg::Pick(date) => {
                if let Some(day) = Day::parse(&date).filter(|&day| day != self.day && day <= self.today) {
                    self.open(day, cx, None);
                }
            }
            Msg::Saved(date, status, text) => {
                if date == self.date
                    && let Some((raw, result)) = persist::server_result(&Answer { status, text })
                {
                    self.store.keep(cx, MODE, &[(date, raw)]);
                    self.saved = Some(result);
                    self.settle(cx);
                }
            }
            Msg::Synced(status, text) => self.store.sync(cx, MODE, &Answer { status, text }),
            Msg::Friends(date, status, text) => {
                if date == self.date {
                    let answer = Answer { status, text };
                    let body = if answer.ok() { persist::Obj::read(&answer.text) } else { None };
                    let modes: Vec<daily::shell::Summary> =
                        body.and_then(|b| b.get("modes").and_then(|m| json::read(&m.0))).unwrap_or_default();
                    self.friends = modes.into_iter().find(|s| s.game_mode == MODE);
                }
            }
            Msg::Posted(status, body) => {
                if persist::worth_retry(status) {
                    cx.later(persist::RETRY_MS, Msg::Repost(body));
                }
            }
            Msg::Repost(body) => persist::post(cx, &body, Msg::Reposted),
            Msg::Reposted(_) => {}
            Msg::Board(msg) => self.board.update(msg, cx, Msg::Board),
            Msg::Stats(status, text) => {
                if let Some(all) = (Answer { status, text }).found::<DailyStats>() {
                    self.server_streak = stats::server_streak(&all, MODE);
                }
            }
            Msg::Copy => {
                if let Some(summary) = self.summary() {
                    let text = engine::share::text(&summary, Some(self.streak()), self.solver_from());
                    cx.copy(&text, Msg::Copied);
                }
            }
            Msg::Copied(ok) => {
                if let Some(n) = self.copying.done(ok) {
                    cx.later(Copying::BACK_MS, Msg::Uncopy(n));
                }
            }
            Msg::Uncopy(n) => self.copying.back(n),
            Msg::Race(msg) => {
                if let Some(line) = self.race.update(msg, cx) {
                    self.say(cx, line);
                }
            }
            Msg::Device(said) => {
                if let Some(said) = json::read::<Said>(&said) {
                    self.device_said(said, cx);
                }
            }
            Msg::Gyro => cx.command("gyro", &()),
            Msg::EnterRoom => {
                if self.device.ar {
                    self.xr = Some(false);
                    cx.command("ar", &());
                } else if self.device.room {
                    self.camera = Some(false);
                    cx.command("camera", &());
                }
            }
            Msg::LeaveRoom => {
                if self.camera.take().is_some() {
                    cx.command("close", &());
                } else {
                    cx.command("ar-end", &());
                }
            }
        }
    }

    fn device_said(&mut self, said: Said, cx: &mut Cx<Msg>) {
        let t = use_t("c-daily-puzzles");
        match said {
            Said::Can { ar, room } => (self.device.ar, self.device.room) = (ar, room),
            Said::Motion { offered, enabled } => {
                (self.device.tilt, self.device.tilting) = (offered, enabled);
                self.device.sensing &= offered && enabled;
            }
            Said::Tilt(to) => {
                self.device.sensing = to.is_some();
                self.globe.tilt(to);
            }
            Said::Denied => {
                let line = t.s("globeset-gyro-denied", "Motion access was declined — drag to turn the globe instead.");
                self.say(cx, line.to_owned());
            }
            Said::Camera(what) => {
                if self.camera.is_none() {
                    return;
                }
                if what == "live" {
                    self.camera = Some(true);
                    return;
                }
                self.camera = None;
                let line = match what.as_str() {
                    "denied" => t.s("globeset-room-denied", "Camera access was declined, so the room view has nothing to stand in front of. The globe is still on the page."),
                    "in-use" => t.s("globeset-room-busy", "Another app is using the camera. Close it and try the room view again."),
                    "unavailable" => t.s("globeset-room-unavailable", "This device would not open its camera — the globe is still on the page."),
                    _ => return,
                };
                self.say(cx, line.to_owned());
            }
            Said::Ar(what) => match what.as_str() {
                "running" => self.xr_running = true,
                "placed" => self.xr = self.xr.map(|_| true),
                _ => {
                    (self.xr, self.xr_running) = (None, false);
                    if what == "failed" {
                        let line = t
                            .s("globeset-ar-failed", "Could not start the room view — the globe is still on the page.");
                        self.say(cx, line.to_owned());
                    }
                }
            },
            Said::Pick(at) => {
                if self.xr.is_some()
                    && let Some(&card) = self.run.board.get(at)
                {
                    self.toggle(card, cx);
                }
            }
        }
    }

    /// Whether the globe is what stands on the page.
    fn globe_shown(&self) -> bool {
        if self.camera.is_some() {
            return true;
        }
        !self.flat && if self.race_tab { self.race.board_shown() } else { self.summary().is_none() }
    }
}

impl Game for Globeset {
    const ID: &'static str = "daily-puzzles";
    const NAME: &'static str = "GlobeSet";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let today = seed::today(cx.clock);
        let signed_in = start.user.is_some();
        let shapes = match start.read(save::SHAPES_KEY).as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => colour_vision(),
        };
        let mut game = Self {
            today,
            day: today,
            date: today.key(),
            signed_in,
            run: Run::new(Vec::new()),
            selected: Vec::new(),
            hinted: Vec::new(),
            solving: Vec::new(),
            solver: false,
            solver_places: Vec::new(),
            solver_from: None,
            banked: 0.0,
            since: None,
            elapsed: 0.0,
            clock_n: 0,
            solver_n: 0,
            completed: false,
            flat: start.read(save::VIEW_KEY).as_deref() == Some("board"),
            shapes,
            race_tab: false,
            rules: false,
            confirm: false,
            said: None,
            said_n: 0,
            store: Store::load(start),
            saved: None,
            stats: Stats::load(start.read(save::STATS_KEY)),
            server_streak: 0,
            board: Board::new(signed_in),
            copying: Copying::default(),
            history: false,
            friends: None,
            globe: globe::Globe::default(),
            race: race::Race::new(start),
            device: Device::default(),
            camera: None,
            xr: None,
            xr_running: false,
        };
        #[cfg(target_arch = "wasm32")]
        cx.attach(device::open, |live| match live {
            Live::Event(_, said) => Msg::Device(said),
            _ => Msg::Device(String::new()),
        });
        game.open(today, cx, Some(start));
        if signed_in && game.summary().is_some() {
            cx.get(stats::STATS_PATH, |a| Msg::Stats(a.status, a.text));
        }
        cx.later(AUTOSAVE_MS, Msg::Autosave);
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.take(msg, cx);
        if self.finished() && !self.completed {
            self.land(cx);
        }
        if self.xr.is_some() {
            cx.command(
                "ar-state",
                &RoomState {
                    board: &self.run.board,
                    selected: &self.selected,
                    hinted: &self.hinted,
                    shapes: self.shapes,
                },
            );
        }
    }

    fn view(&self) -> Html {
        view::page(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.key == "Escape" {
            return Some(Msg::Escape);
        }
        if key.dialog || self.race_tab {
            return None;
        }
        if key.key == "h" || key.key == "H" {
            return Some(Msg::Hint);
        }
        if self.flat && !self.locked() {
            let at = key.key.parse::<usize>().ok()?.checked_sub(1)?;
            return self.run.board.get(at).map(|&card| Msg::Toggle(card));
        }
        None
    }

    fn moving(&self) -> bool {
        self.globe_shown() && self.globe.moving()
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.globe.frame(cx);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.globe.draw(on);
    }

    fn away(&self) -> Option<Msg> {
        Some(Msg::Away)
    }

    fn playing(&self) -> bool {
        if self.race_tab { self.race.board_shown() } else { !self.locked() }
    }
}

impl Globeset {
    /// For the race, which shares the page's way of hearing the hub.
    fn hub(what: Live) -> Msg {
        Msg::Race(race::Msg::Hub(match what {
            Live::Connected { again } => race::Heard::Connected(again),
            Live::Lost => race::Heard::Lost,
            Live::Event(name, data) => race::Heard::Event(name, data),
        }))
    }
}
