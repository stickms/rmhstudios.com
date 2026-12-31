//! A run from its start to its results (`ui/DreamRiftGate.tsx`, `GameStage.tsx`, `Results.tsx`): the fixed 60 Hz
//! clock, what the director says, and what is filed at the end.

use kit::cx::Cx;
use kit::json;
use serde::{Deserialize, Serialize};

use super::arcade::{self, Kind, Pending, Plan};
use super::{Msg, Rift, Screen, store};
use crate::engine::assist::{self, Settings};
use crate::engine::data::{CHAR_IDS, CharId, DIFFICULTIES, Difficulty};
use crate::engine::director::{Options, Out, Roster, Run, RunResult, Target};
use crate::engine::keys::Keys;
use crate::engine::lobby::Start as Begin;

const STEP_MS: f64 = 1000.0 / 60.0;
const MOST_CATCH_UP: u32 = 5;
/// The hub holds a seat for so long (`PEER_GRACE_MS`), and a little for the last try.
const GRACE_MS: f64 = 18_000.0;

/// What a run is started with.
#[derive(Clone, Debug)]
pub struct Info {
    pub solo: bool,
    pub is_host: bool,
    pub local_slot: usize,
    pub roster: Vec<Roster>,
    pub difficulty: Difficulty,
    pub seed: u32,
    pub run_id: Option<String>,
    pub practice: Option<Target>,
}

pub struct Playing {
    pub info: Info,
    /// None until the server has said what assists the run has.
    pub run: Option<Run>,
    pub paused: bool,
    keys: Keys,
    owed: f64,
    last: f64,
    /// How far into the next frame the screen is, for drawing between the two.
    pub alpha: f64,
    /// Time gone by since the last drawing.
    pub render_ms: f64,
    /// The dialogue box was pressed.
    pub tapped: bool,
    /// The connection is gone, and this wait will give the run up.
    pub lost: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Submit {
    #[default]
    Idle,
    Saving,
    Done,
    Error(String),
}

/// What became of a daily result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    Practice,
    Failed,
    Saved,
    Assisted,
}

pub struct Results {
    pub at: u32,
    pub result: RunResult,
    pub submit: Submit,
    /// False when the run was assisted and so kept off the board.
    pub ranked: Option<bool>,
    pub note: Option<Note>,
    pub board: Vec<arcade::Row>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Score {
    score: f64,
    difficulty: Difficulty,
    stage: usize,
    character: CharId,
    graze: u32,
    spells_captured: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoopPlayer {
    slot: usize,
    name: String,
    char_id: CharId,
    score: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Coop {
    run_id: String,
    difficulty: Difficulty,
    combined_score: f64,
    time_survived: f64,
    stage_reached: usize,
    cleared: bool,
    players: Vec<CoopPlayer>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Filed<'a> {
    kind: &'static str,
    game_id: &'static str,
    seed_key: &'a str,
    score: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Scored {
    ranked: Option<bool>,
    error: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Assists {
    profile: Option<Settings>,
    assists: Option<Settings>,
}

/// `2026-12-30`, of milliseconds since 1970 (`toISOString`).
pub fn utc_day(ms: f64) -> String {
    let z = (ms / 86_400_000.0).floor() as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let two = |n: i64| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    [year.to_string(), two(month), two(day)].join("-")
}

impl Rift {
    pub fn best(&self, character: CharId, difficulty: Difficulty) -> f64 {
        let key = store::best_key(character, difficulty);
        self.bests.get(&key).copied().unwrap_or(0.0)
    }

    pub fn read_bests(start: &kit::Start) -> std::collections::BTreeMap<String, f64> {
        let keys = CHAR_IDS.iter().flat_map(|&c| DIFFICULTIES.map(|d| store::best_key(c, d)));
        keys.filter_map(|key| {
            let value: f64 = json::read(start.read(&key)?.trim())?;
            Some((key, value))
        })
        .collect()
    }

    pub fn pick(&mut self, id: CharId, cx: &mut Cx<Msg>) {
        self.prefs.character = id;
        cx.store("dr.char", id.word());
    }

    fn name(&self) -> (String, String) {
        let user = self.user.as_ref();
        let id = user.map_or_else(|| "local".to_owned(), |u| u.id.clone());
        let name = user.and_then(|u| u.name.clone()).filter(|n| !n.is_empty());
        (id, name.unwrap_or_else(|| "Dreamer".to_owned()))
    }

    fn alone(&self, character: CharId) -> Vec<Roster> {
        let (user_id, name) = self.name();
        vec![Roster { slot: 0, user_id, name, char_id: character, is_local: true }]
    }

    fn solo_info(&self, plan: &Plan) -> Info {
        let (difficulty, character) = plan.forced.unwrap_or((self.prefs.difficulty, self.prefs.character));
        Info {
            solo: true,
            is_host: true,
            local_slot: 0,
            roster: self.alone(character),
            difficulty,
            seed: plan.seed,
            run_id: None,
            practice: None,
        }
    }

    fn random_seed(cx: &mut Cx<Msg>) -> u32 {
        let seed = (cx.random() * f64::from(0x7fff_ffff_u32)).floor() as u32;
        seed.max(1)
    }

    fn free(&self, cx: &mut Cx<Msg>) -> Plan {
        Plan {
            kind: Kind::Free,
            seed: Self::random_seed(cx),
            variant: arcade::variant_of(self.prefs.difficulty, self.prefs.character),
            forced: None,
            counted: false,
        }
    }

    /// A seed link or the daily mutator fixes the seed, and may force the difficulty and the dreamer.
    pub fn start_solo(&mut self, cx: &mut Cx<Msg>) {
        match self.pending.clone() {
            Some(Pending::Daily) => {
                let at = self.next();
                self.screen = Screen::Playing;
                self.playing = None;
                cx.send("POST", "/api/arcade/daily/start", None::<&()>, move |a| Msg::Planned(at, a.status, a.text));
            }
            Some(Pending::Seed { seed, variant }) => {
                let plan = match arcade::variant(&variant) {
                    Some(forced) => Plan { kind: Kind::Seed, seed, variant, forced: Some(forced), counted: false },
                    None => self.free(cx),
                };
                self.follow(plan, cx);
            }
            None => {
                let plan = self.free(cx);
                self.follow(plan, cx);
            }
        }
    }

    pub fn planned(&mut self, at: u32, status: u16, text: &str, cx: &mut Cx<Msg>) {
        if at != self.generation || self.screen != Screen::Playing {
            return;
        }
        let daily = (200..300).contains(&status).then(|| arcade::daily(text)).flatten();
        let plan = match daily {
            Some(plan) => plan,
            None => self.free(cx),
        };
        self.follow(plan, cx);
    }

    fn follow(&mut self, plan: Plan, cx: &mut Cx<Msg>) {
        let info = self.solo_info(&plan);
        self.plan = Some(plan);
        self.net.multi = false;
        self.begin(info, cx);
    }

    pub fn start_practice(&mut self, target: Target, cx: &mut Cx<Msg>) {
        if !self.practice.reached.contains_key(&target.id()) {
            return;
        }
        self.fx.sfx("menuSelect");
        let info = Info {
            solo: true,
            is_host: true,
            local_slot: 0,
            roster: self.alone(self.prefs.character),
            difficulty: self.prefs.difficulty,
            seed: Self::random_seed(cx),
            run_id: None,
            practice: Some(target),
        };
        self.net.multi = false;
        self.begin(info, cx);
    }

    pub fn start_multi(&mut self, begin: Begin, cx: &mut Cx<Msg>) {
        let is_host = begin.roster.iter().find(|s| s.slot == begin.your_slot).is_some_and(|s| s.is_host);
        self.host_slot = begin.roster.iter().find(|s| s.is_host).map(|s| s.slot);
        self.prefs.difficulty = begin.difficulty;
        cx.store("dr.difficulty", begin.difficulty.word());
        let roster = begin.roster.into_iter().map(|s| Roster {
            slot: s.slot,
            is_local: s.slot == begin.your_slot,
            user_id: s.user_id,
            name: s.name,
            char_id: s.char_id,
        });
        let info = Info {
            solo: false,
            is_host,
            local_slot: begin.your_slot,
            roster: roster.collect(),
            difficulty: begin.difficulty,
            seed: begin.seed as u32,
            run_id: begin.run_id,
            practice: None,
        };
        self.net.multi = true;
        self.plan = None;
        self.begin(info, cx);
    }

    fn begin(&mut self, info: Info, cx: &mut Cx<Msg>) {
        let coop = info.roster.len() > 1;
        let at = self.next();
        self.results = None;
        self.open(Screen::Playing);
        self.last_info = Some(info.clone());
        self.playing = Some(Playing {
            info,
            run: None,
            paused: false,
            keys: Keys::new(self.prefs.bindings.clone()),
            owed: 0.0,
            last: 0.0,
            alpha: 1.0,
            render_ms: 0.0,
            tapped: false,
            lost: None,
        });
        if self.user.is_none() {
            self.enter(assist::NONE, cx);
            return;
        }
        // The server hands out the profile and records the claim that keeps an assisted run off the boards. Co-op
        // starts at once, so that no guest misses the host's first messages, and takes its two visual assists later.
        if coop {
            self.enter(assist::NONE, cx);
            cx.get("/api/settings/game-assists", move |a| Msg::Assists(at, a.status, a.text));
        } else {
            let claim = "/api/games/dream-rift/assist-run";
            cx.send("POST", claim, None::<&()>, move |a| Msg::Assists(at, a.status, a.text));
        }
    }

    pub fn assisted(&mut self, at: u32, status: u16, text: &str, cx: &mut Cx<Msg>) {
        if at != self.generation {
            return;
        }
        let answer: Assists = (200..300).contains(&status).then(|| json::read(text)).flatten().unwrap_or_default();
        let Some(playing) = &mut self.playing else { return };
        match &mut playing.run {
            Some(run) => {
                if let Some(stored) = answer.assists {
                    run.set_assist(assist::coop(&stored));
                }
            }
            None => self.enter(answer.profile.map_or(assist::NONE, |p| assist::solo(&p)), cx),
        }
    }

    fn enter(&mut self, flags: assist::Flags, cx: &mut Cx<Msg>) {
        let dice = (cx.random() * 4_294_967_296.0) as u32 as i32;
        let Some(info) = self.playing.as_ref().map(|p| p.info.clone()) else { return };
        let local = info.roster.iter().find(|r| r.is_local).or_else(|| info.roster.first());
        let hi_score = local.map_or(0.0, |r| self.best(r.char_id, info.difficulty));
        let options = Options {
            difficulty: info.difficulty,
            seed: info.seed,
            roster: info.roster,
            is_host: info.is_host,
            local_slot: info.local_slot,
            hi_score,
            run_id: info.run_id,
            practice: info.practice,
            solo: info.solo,
            dice,
        };
        self.fx.begin();
        if let Some(playing) = &mut self.playing {
            playing.run = Some(Run::new(options, flags));
        }
        self.carry(cx);
    }

    /// The frames that are owed since the last picture.
    pub fn step(&mut self, cx: &mut Cx<Msg>) {
        let pad = self.fx.pad_held();
        let touch = self.fx.touch();
        let Some(playing) = &mut self.playing else { return };
        let Some(run) = &mut playing.run else { return };
        let gone = if playing.last > 0.0 { (cx.now - playing.last).min(250.0) } else { 0.0 };
        playing.last = cx.now;
        playing.owed += gone * run.assist.clock_scale;
        playing.render_ms += gone;
        let holds = |name: &str| pad.iter().any(|b| b == name);
        let mut virtual_ = touch;
        virtual_.shot |= playing.tapped || holds("a");
        virtual_.bomb |= holds("b");
        if !pad.is_empty() {
            virtual_.mx = f64::from(i8::from(holds("right")) - i8::from(holds("left")));
            virtual_.my = f64::from(i8::from(holds("down")) - i8::from(holds("up")));
        }
        let mut frames = 0;
        // Keys are taken only for a frame that runs, so that a short tap waits for one.
        let held = if playing.owed >= STEP_MS { self.fx.held(&cx.hands) } else { Vec::new() };
        while playing.owed >= STEP_MS && frames < MOST_CATCH_UP && !run.over {
            playing.owed -= STEP_MS;
            frames += 1;
            let poll = playing.keys.poll(&held, virtual_);
            run.tick(&poll, &mut playing.paused);
        }
        playing.alpha = (playing.owed / STEP_MS).clamp(0.0, 1.0);
        self.carry(cx);
    }

    /// Does what the director said.
    pub fn carry(&mut self, cx: &mut Cx<Msg>) {
        let Some(run) = self.playing.as_mut().and_then(|p| p.run.as_mut()) else { return };
        let solo = run.solo;
        for out in std::mem::take(&mut run.out) {
            match out {
                Out::Sfx(name) => self.fx.sfx(name),
                Out::Music(track) => self.fx.music(track),
                Out::Send(relay) => {
                    if !solo {
                        self.relay(&relay, cx);
                    }
                }
                Out::Comment { text, color } => self.fx.comment(text, color),
                Out::Flash(color, amount) => {
                    let calm = self.playing.as_ref().and_then(|p| p.run.as_ref()).is_some_and(|r| r.assist.calm);
                    self.fx.flash(color, if calm { amount.min(assist::CALM_FLASH_CAP) } else { amount });
                }
                Out::Stage { index, theme } => self.fx.stage(index, theme),
                Out::BossSheet(key) => self.fx.boss_sheet(key),
                Out::Reached(target) => self.practice.reach(target, cx),
                Out::Banner(_) | Out::Dialogue(_) => {}
                Out::Practiced(outcome) => {
                    self.practice.attempt(outcome, cx);
                    self.tried = Some(outcome);
                    self.stop_run(cx);
                    self.open(Screen::Practice);
                }
                Out::Finished(result) => self.finished(*result, cx),
            }
        }
    }

    fn stop_run(&mut self, cx: &mut Cx<Msg>) {
        self.playing = None;
        self.fx.stop_music();
        if self.net.pad_open {
            self.pad(false, cx);
        }
    }

    fn finished(&mut self, result: RunResult, cx: &mut Cx<Msg>) {
        self.stop_run(cx);
        let at = self.next();
        let coop = result.players.len() > 1;
        let signed_in = self.user.is_some();
        // A best is one dreamer's at one difficulty.
        if result.score > self.best(result.character, result.difficulty) {
            let key = store::best_key(result.character, result.difficulty);
            cx.store(&key, &kit::js::short(result.score));
            self.bests.insert(key, result.score);
        }
        let mut submit = Submit::Idle;
        if signed_in {
            submit = Submit::Saving;
            let body = Score {
                score: result.score.min(10_000_000.0),
                difficulty: result.difficulty,
                stage: result.stage_reached,
                character: result.character,
                graze: result.graze,
                spells_captured: result.spells_captured,
            };
            cx.send("POST", "/api/dream-rift/score", Some(&body), move |a| Msg::Submitted(at, a.status, a.text));
        }
        // The host files the squad's record, once. Without a run id the hub never recorded the game.
        if result.players.len() >= 2
            && result.is_host
            && signed_in
            && let Some(run_id) = result.run_id.clone().filter(|id| !id.is_empty())
        {
            let players = result.players.iter().map(|p| CoopPlayer {
                slot: p.slot,
                name: p.name.clone(),
                char_id: p.char_id,
                score: p.score,
            });
            let body = Coop {
                run_id,
                difficulty: result.difficulty,
                combined_score: result.combined_score.min(40_000_000.0),
                time_survived: result.time_survived,
                stage_reached: result.stage_reached,
                cleared: result.cleared,
                players: players.collect(),
            };
            cx.tell("POST", "/api/dream-rift/coop", Some(&body));
        }
        let mut note = None;
        if !coop
            && signed_in
            && let Some(plan) = &self.plan
        {
            match plan.kind {
                Kind::Free => {}
                Kind::Daily if !plan.counted => note = Some(Note::Practice),
                Kind::Daily => self.file_seed("daily", &utc_day(cx.clock), result.score, at, cx),
                Kind::Seed => {
                    let key = [&plan.seed.to_string(), ":", &plan.variant].concat();
                    self.file_seed("seed", &key, result.score, at, cx);
                }
            }
        }
        self.results = Some(Results { at, result, submit, ranked: None, note, board: Vec::new() });
        self.open(Screen::Results);
    }

    fn file_seed(&self, kind: &'static str, key: &str, score: f64, at: u32, cx: &mut Cx<Msg>) {
        let body = Filed { kind, game_id: "dream-rift", seed_key: key, score: (score + 0.5).floor() };
        cx.send("POST", "/api/arcade/runs", Some(&body), move |a| Msg::ArcadeSent(at, a.status, a.text));
    }

    pub fn submitted(&mut self, at: u32, status: u16, text: &str) {
        let Some(results) = self.results.as_mut().filter(|r| r.at == at) else { return };
        let answer: Scored = json::read(text).unwrap_or_default();
        if (200..300).contains(&status) {
            results.submit = Submit::Done;
            results.ranked = answer.ranked;
        } else {
            // The React page says these two in English only.
            results.submit = Submit::Error(match status {
                0 => "Network error saving score.".to_owned(),
                _ => answer.error.unwrap_or_else(|| "Could not save score.".to_owned()),
            });
        }
    }

    pub fn arcade_sent(&mut self, at: u32, status: u16, text: &str, cx: &mut Cx<Msg>) {
        let Some(plan) = self.plan.clone() else { return };
        let Some(results) = self.results.as_mut().filter(|r| r.at == at) else { return };
        let filed = (200..300).contains(&status).then(|| json::read::<arcade::Filed>(text)).flatten();
        if plan.kind == Kind::Daily {
            // Not counted after a counted start is an assisted run, which still used the day's one try.
            results.note = Some(match filed {
                None => Note::Failed,
                Some(filed) if filed.counted => Note::Saved,
                Some(_) => Note::Assisted,
            });
            return;
        }
        let url =
            ["/api/arcade/runs?gameId=dream-rift&seedKey=", &plan.seed.to_string(), "%3A", &plan.variant].concat();
        cx.get(&url, move |a| Msg::SeedBoard(at, a.status, a.text));
    }

    pub fn seed_board(&mut self, at: u32, status: u16, text: &str) {
        if let Some(results) = self.results.as_mut().filter(|r| r.at == at)
            && (200..300).contains(&status)
            && let Some(board) = json::read::<arcade::Board>(text)
        {
            results.board = board.board;
        }
    }

    pub fn share(&mut self, cx: &mut Cx<Msg>) {
        let Some(plan) = self.plan.clone() else { return };
        let (at, score) = self.results.as_ref().map_or((0, 0.0), |r| (r.at, r.result.score));
        if self.user.is_some() && plan.kind == Kind::Free {
            let key = [&plan.seed.to_string(), ":", &plan.variant].concat();
            self.file_seed("seed", &key, score, at, cx);
        }
        self.fx.copy(&["/dream-rift?seed=", &plan.seed.to_string(), "&v=", &plan.variant].concat());
        let t = kit::use_t("f-arcade");
        let said = t.s("link-copied", "Seed link copied").to_owned();
        self.say(said, cx, Msg::Told);
    }

    pub fn retry(&mut self, cx: &mut Cx<Msg>) {
        if self.net.multi {
            self.results = None;
            self.browse(cx);
            return;
        }
        let Some(mut info) = self.last_info.clone() else { return };
        // A seed or daily run plays its own seed again; a free one gets a fresh one.
        match &mut self.plan {
            Some(plan) if plan.kind != Kind::Free => {
                info.seed = plan.seed;
                if plan.kind == Kind::Daily {
                    plan.counted = false;
                }
            }
            plan => {
                info.seed = Self::random_seed(cx);
                if let Some(plan) = plan {
                    plan.seed = info.seed;
                }
            }
        }
        self.begin(info, cx);
    }

    pub fn exit_run(&mut self, cx: &mut Cx<Msg>) {
        let practice = self.playing.as_ref().is_some_and(|p| p.info.practice.is_some());
        self.stop_run(cx);
        self.results = None;
        self.generation += 1;
        if practice {
            self.open(Screen::Practice);
        } else if self.net.multi {
            self.leave_lobby(cx);
            self.browse(cx);
        } else {
            self.open(Screen::Title);
        }
    }

    /// The host is the only simulation there is: without one the stage never moves again.
    pub fn peer_left(&mut self, slot: usize, cx: &mut Cx<Msg>) {
        let guest = self.playing.as_ref().is_some_and(|p| !p.info.solo && !p.info.is_host);
        if guest && self.host_slot == Some(slot) {
            self.exit_run(cx);
            self.net.error = Some("The host left, so the run ended.".into());
        }
    }

    pub fn lose_run(&mut self, cx: &mut Cx<Msg>) {
        let shared = self.playing.as_ref().is_some_and(|p| !p.info.solo && p.lost.is_none());
        if shared {
            let at = self.next_wait();
            if let Some(playing) = &mut self.playing {
                playing.lost = Some(at);
            }
            cx.later(GRACE_MS, Msg::Lost(at));
        }
    }

    pub fn back_in_run(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.lost = None;
        }
    }

    pub fn lost(&mut self, cx: &mut Cx<Msg>) {
        self.exit_run(cx);
        self.net.error = Some("Connection lost, so you left the run.".into());
    }

    /// A number for a wait, which leaves what the run waits for alone.
    fn next_wait(&mut self) -> u32 {
        self.waits += 1;
        self.waits
    }
}
