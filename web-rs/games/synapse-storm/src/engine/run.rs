//! A run (`engine.ts`): what the two timers and the player do to the state. Time and chance come from outside, so the
//! same calls give the same run; what is to be heard or sent is left in [`Env::said`].

use kit::data::Text;
use kit::js;
use serde::{Deserialize, Serialize};

use super::deterministic;
use super::dice::Dice;
use super::generator::{self, Now};
use super::types::{Active, ActiveEffect, Category, Flags, Position, PowerKind, State, Status};

/// The clock of the hub's match, which is the wall's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub seed: i64,
    pub start_at: f64,
}

/// What a player of a match reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub score: i64,
    pub max_combo: i32,
    pub puzzles_solved: i32,
    pub puzzles_missed: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Say {
    Start,
    Spawn,
    Priority,
    Expire,
    GameOver,
    Solve,
    Combo(i32),
    Wrong,
    MusicPlay,
    MusicStop,
    /// How far a match's player is, four times a second at most.
    Score(Stats),
    /// The match is over for this player.
    Finished(Stats),
}

/// The world as one call sees it.
pub struct Env<'a> {
    pub now: f64,
    /// The reader's clock, 1 to 12.
    pub hour: i64,
    pub dice: Dice<'a>,
    pub said: Vec<Say>,
}

pub fn stats(state: &State) -> Stats {
    Stats {
        score: state.score,
        max_combo: state.max_combo,
        puzzles_solved: state.puzzles_solved,
        puzzles_missed: state.puzzles_missed,
    }
}

/// Cards' centres are this far apart, in per cent of the playfield.
const APART: f64 = 22.0;

fn free_place(dice: &mut Dice, taken: &[Position]) -> Position {
    for _ in 0..80 {
        let x = 8.0 + dice.draw() * 68.0;
        let y = 8.0 + dice.draw() * 58.0;
        let near = taken.iter().any(|p| {
            let (dx, dy) = (x - p.x, y - p.y);
            (dx * dx + dy * dy).sqrt() < APART
        });
        if !near {
            return Position { x, y };
        }
    }
    let x = 15.0 + dice.draw() * 55.0;
    Position { x, y: 15.0 + dice.draw() * 45.0 }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Run {
    pub state: State,
    #[serde(default)]
    pub mp: Option<Match>,
    /// The categories of a training storm, which is never ranked.
    #[serde(default)]
    pub custom: Option<Vec<Category>>,
    #[serde(default)]
    pub assist: Flags,
    #[serde(skip)]
    spawn_index: i64,
    #[serde(skip)]
    scored_at: f64,
    /// How many puzzles have been named: the generator's count.
    #[serde(skip)]
    pub made: u32,
}

/// The puzzle turns from shown to asked.
fn ask(puzzle: &mut Active) {
    puzzle.time_remaining = puzzle.data.input_duration.unwrap_or(0.0) / 1000.0;
    puzzle.memory_phase = Some(Text("input"));
    puzzle.instruction = "Enter the sequence:".into();
}

impl Run {
    /// `startGame` and `startCustomGame`. Alone, the first puzzle is due after what is returned.
    pub fn start(&mut self, custom: Option<Vec<Category>>, env: &mut Env) -> Option<f64> {
        self.custom = custom;
        self.spawn_index = 0;
        self.scored_at = 0.0;
        self.made = 0;
        env.said.extend([Say::Start, Say::MusicPlay]);
        let start = self.mp.map_or(env.now, |mp| mp.start_at);
        self.state = State {
            status: Status::Playing,
            start_time: start,
            last_tick_at: env.now,
            next_burst_at: env.now + 1000.0 * (45.0 + env.dice.draw() * 30.0),
            ..State::default()
        };
        self.mp.is_none().then_some(1000.0)
    }

    /// The spawn timer of a player alone. Returns when it is due again.
    pub fn spawn(&mut self, env: &mut Env) -> Option<f64> {
        if self.state.status != Status::Playing || self.mp.is_some() {
            return None;
        }
        let state = &self.state;
        if state.active_puzzles.iter().any(|p| p.live() && p.category == Category::Meta) {
            return Some(500.0);
        }
        let mult = if state.burst_active { 0.6 } else { 1.0 };
        let interval = 600f64.max(3000.0 - state.difficulty * 200.0);
        let jitter = (env.dice.draw() - 0.5) * 400.0 * mult;
        let next = (interval * mult + jitter) / self.assist.clock_scale;
        if state.active_puzzles.len() >= state.max_active_puzzles {
            return Some(next);
        }
        let now = env.now;
        let active: Vec<Category> = state.active_puzzles.iter().map(|p| p.category).collect();
        let chance = 0.07f64.min(0.03 + state.difficulty * 0.005);
        let mut power = now - state.last_powerup_spawn_at >= 20_000.0
            && env.dice.draw() < chance
            && !active.contains(&Category::Powerup);
        let allowed = self.custom.as_deref();
        if allowed.is_some_and(|allowed| !allowed.contains(&Category::Powerup)) {
            power = false;
        }
        let at = Now { state, hour: env.hour };
        let force = power.then_some(Category::Powerup);
        let mut puzzle = generator::alone(&mut env.dice, state.difficulty, &active, force, at, allowed);
        self.made += 1;
        puzzle.id = format!("puzzle-{}-{}", self.made, now as i64);
        let taken: Vec<Position> = state.active_puzzles.iter().filter(|p| p.live()).map(|p| p.position).collect();
        let position = free_place(&mut env.dice, &taken);
        let priority = puzzle.is_priority == Some(true);
        let puzzle = Active::new(puzzle, now, position);
        env.said.push(Say::Spawn);
        if priority {
            env.said.push(Say::Priority);
        }
        if power {
            self.state.last_powerup_spawn_at = now;
        }
        self.state.active_puzzles.push(puzzle);
        Some(next)
    }

    /// The tenth-of-a-second timer.
    pub fn tick(&mut self, env: &mut Env) {
        if self.state.status != Status::Playing {
            return;
        }
        let now = env.now;
        let flags = self.assist;
        let prev = &mut self.state;
        // A tab in the background wakes with seconds gathered: alone, time as good as stops. A match stays on the
        // wall's clock.
        let raw = (now - prev.last_tick_at) / 1000.0;
        let dt = if self.mp.is_some() {
            raw
        } else if flags.frozen_timers {
            0.0
        } else {
            raw.min(0.5) * flags.clock_scale
        };
        let total = (now - prev.start_time) / 1000.0;
        let by_solves = (f64::from(prev.puzzles_solved) / 80.0).min(1.0);
        let by_time = (total * flags.clock_scale / 300.0).min(1.0);
        let difficulty = 10f64.min(1.0 + by_solves.max(by_time) * 9.0);

        let meta = prev.active_puzzles.iter().any(|p| p.live() && p.category == Category::Meta);

        let mut new = Vec::new();
        if let Some(mp) = self.mp.filter(|_| !meta) {
            let live = prev.active_puzzles.iter().filter(|p| p.live()).count();
            let most = prev.max_active_puzzles.saturating_sub(live);
            while new.len() < most {
                let index = self.spawn_index;
                let at = deterministic::spawn_time(index, mp.start_at);
                if at > now {
                    break;
                }
                let elapsed = (at - mp.start_at) / 1000.0;
                let puzzle = deterministic::puzzle(mp.seed, index, deterministic::difficulty_at(elapsed, index as f64));
                new.push(Active::new(puzzle, at, deterministic::position(index)));
                self.spawn_index += 1;
                if new.len() > 5 {
                    break;
                }
            }
            if !new.is_empty() {
                env.said.push(Say::Spawn);
                if new.iter().any(Active::priority) {
                    env.said.push(Say::Priority);
                }
            }
        }

        let (mut burst, mut burst_ends, mut next_burst) = (prev.burst_active, prev.burst_ends_at, prev.next_burst_at);
        if burst && now >= burst_ends {
            burst = false;
            next_burst = now + 1000.0 * (30.0 + env.dice.draw() * 30.0);
        } else if !burst && now >= next_burst && prev.difficulty >= 2.0 {
            burst = true;
            burst_ends = now + 1000.0 * (5.0 + env.dice.draw() * 5.0);
            env.said.push(Say::Priority);
        }
        let effect = prev.active_effect.filter(|effect| now < effect.ends_at);
        let drain = if effect.is_some_and(|e| e.kind == PowerKind::TimeDilation) { 0.5 } else { 1.0 };

        let mut missed = 0;
        for p in &mut prev.active_puzzles {
            // While a question about the run is up, everything else holds still.
            if !p.live() || meta && p.category != Category::Meta {
                continue;
            }
            let left = 0f64.max(p.time_remaining - dt * drain);
            if left > 0.0 {
                p.time_remaining = left;
            } else if p.category == Category::Memory && p.showing() {
                ask(p);
            } else {
                missed += i32::from(p.category != Category::Powerup);
                env.said.push(Say::Expire);
                p.time_remaining = 0.0;
                p.expired = true;
            }
        }
        // An expired one stays a second to be seen.
        prev.active_puzzles.retain(|p| {
            if p.expired && p.time_remaining <= 0.0 {
                (now - p.spawn_time) / 1000.0 - p.time_limit < 1.0
            } else {
                !p.solved
            }
        });
        prev.active_puzzles.append(&mut new);

        let all_missed = prev.puzzles_missed + missed;
        prev.puzzles_missed = all_missed;
        prev.total_time = total;
        prev.difficulty = difficulty;
        prev.last_tick_at = now;
        if all_missed >= prev.miss_threshold {
            env.said.extend([Say::GameOver, Say::MusicStop]);
            if self.mp.is_some() {
                env.said.push(Say::Finished(stats(prev)));
            }
            prev.status = Status::Gameover;
            return;
        }
        let present = prev.active_puzzles.iter().filter(|p| !p.expired).count();
        prev.is_saturated = present >= prev.max_active_puzzles - 2;
        if missed > 0 {
            prev.combo = 0;
            prev.correct_streak = 0;
        }
        prev.burst_active = burst;
        prev.burst_ends_at = burst_ends;
        prev.next_burst_at = next_burst;
        prev.active_effect = effect;
        if self.mp.is_some() && now - self.scored_at >= 250.0 {
            self.scored_at = now;
            env.said.push(Say::Score(stats(prev)));
        }
    }

    pub fn solve(&mut self, id: &str, correct: bool, env: &mut Env) {
        let prev = &mut self.state;
        if prev.status != Status::Playing {
            return;
        }
        let Some(at) = prev.active_puzzles.iter().position(|p| p.id == id) else { return };
        if !prev.active_puzzles[at].live() {
            return;
        }
        if !correct {
            env.said.push(Say::Wrong);
            let missed = prev.puzzles_missed + 1;
            prev.puzzles_missed = missed;
            prev.active_puzzles[at].solved = true;
            if missed >= prev.miss_threshold {
                env.said.extend([Say::GameOver, Say::MusicStop]);
                if self.mp.is_some() {
                    env.said.push(Say::Finished(stats(prev)));
                }
                prev.status = Status::Gameover;
                return;
            }
            prev.combo = 0;
            prev.correct_streak = 0;
            return;
        }
        let puzzle = &mut prev.active_puzzles[at];
        puzzle.solved = true;
        let used = (env.now - puzzle.spawn_time) / 1000.0;
        let speed = 0.5f64.max(1.0 - used / puzzle.time_limit);
        let difficulty = 1.0 + (prev.difficulty - 1.0) * 0.15;
        let combo = prev.combo + 1;
        let by_combo = if combo >= 3 { 1.0 + (f64::from(combo) * 0.1).min(2.0) } else { 1.0 };
        let by_priority = if puzzle.priority() { 2.0 } else { 1.0 };
        let base = puzzle.base_points;
        let points = (f64::from(base) * difficulty * (1.0 + speed) * by_combo * by_priority + 0.5).floor() as i64;
        let power = (puzzle.category == Category::Powerup).then_some(puzzle.data.variant);
        match power.as_deref() {
            Some("timeDilation") => {
                prev.active_effect = Some(ActiveEffect { kind: PowerKind::TimeDilation, ends_at: env.now + 6000.0 });
            }
            Some("purge") => {
                let mut live: Vec<usize> =
                    (0..prev.active_puzzles.len()).filter(|&i| prev.active_puzzles[i].live()).collect();
                let count = ((live.len() as f64 * 0.4).floor() as usize).clamp(2, 6);
                // The least time left first. None is below nothing, so the bits are in order.
                js::sort_few(&mut live, |&i| prev.active_puzzles[i].time_remaining.to_bits());
                for &i in live.iter().take(count) {
                    prev.active_puzzles[i].solved = true;
                }
            }
            Some("secondChance") => prev.puzzles_missed = (prev.puzzles_missed - 2).max(0),
            _ => {}
        }
        env.said.push(Say::Solve);
        if combo >= 3 {
            env.said.push(Say::Combo(combo));
            prev.max_combo = prev.max_combo.max(combo);
        }
        prev.score += points;
        prev.combo = combo;
        prev.puzzles_solved += 1;
        prev.correct_streak += 1;
        prev.speed_bonus = points - i64::from(base);
    }

    /// The player has seen the sequence and will enter it.
    pub fn skip(&mut self, id: &str) {
        if let Some(puzzle) = self.state.active_puzzles.iter_mut().find(|p| p.id == id)
            && puzzle.category == Category::Memory
            && puzzle.showing()
        {
            ask(puzzle);
        }
    }

    /// The player ends the run: the only way one with no timers can end.
    pub fn end(&mut self, env: &mut Env) {
        if self.state.status != Status::Playing {
            return;
        }
        env.said.extend([Say::GameOver, Say::MusicStop]);
        self.state.status = Status::Gameover;
        self.state.total_time = (env.now - self.state.start_time) / 1000.0;
        self.state.last_tick_at = env.now;
    }

    pub fn menu(&mut self, env: &mut Env) {
        env.said.push(Say::MusicStop);
        self.state = State::default();
    }
}
