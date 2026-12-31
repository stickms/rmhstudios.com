//! A round (`match.ts`): the list of what falls when, which its seed decides whole and in advance, the score, and the
//! clock. The clock is the simulation's: a slow device sees the same laundry over more seconds.

use super::arena::Arena;
use super::data::{Difficulty, RULES, TICK, score_for, tuning};
use super::rng::Rng;
use super::solver::{Garment, REST_SPEED, Ray, Spawn, State, World};

pub struct Drop {
    /// Seconds from the start.
    pub at: f64,
    pub garment: Spawn,
}

/// Everything that falls in a round.
pub fn schedule(seed: u32, seconds: f64, difficulty: Difficulty) -> Vec<Drop> {
    let lerp = |a: f64, b: f64, k: f64| a + (b - a) * k;
    let mut rng = Rng::new(seed);
    let tuning = tuning(difficulty);
    let mut drops = Vec::new();
    // Time to read the bins.
    let mut t = 0.8;
    while t < seconds - 0.3 {
        let progress = (t / seconds).min(1.0);
        let wanted = lerp(tuning.start_batch, tuning.end_batch, progress);
        // A part of a garment is that chance of one.
        let more = usize::from(rng.draw() < wanted % 1.0);
        let batch = (wanted.floor() as usize + more).max(1);
        // One lane for each, so that they do not fall in one column.
        let usable = RULES.arena.half_width * 2.0 - 1.2;
        let lane_width = usable / batch as f64;
        for (b, lane) in rng.shuffled(batch).into_iter().enumerate() {
            let middle = -usable / 2.0 + lane_width * (lane as f64 + 0.5);
            let roll = rng.draw();
            let mut sum = 0.0;
            let kind = RULES.kinds.iter().find(|cut| {
                sum += cut.weight;
                roll < sum
            });
            let jitter = (lane_width * 0.3).min(0.5);
            let half_turn = std::f64::consts::PI;
            drops.push(Drop {
                at: t + b as f64 * 0.08,
                garment: Spawn {
                    kind: kind.unwrap_or(&RULES.kinds[0]).id,
                    color: rng.below(RULES.washes.len()),
                    x: middle + rng.range(-jitter, jitter),
                    z: rng.range(-0.5, 0.5),
                    roll: rng.range(-half_turn, half_turn),
                    yaw: rng.range(-1.0, 1.0),
                    vx: rng.range(-0.6, 0.6),
                    vy: rng.range(-0.5, 0.0),
                    spin: [rng.range(-2.2, 2.2), rng.range(-2.6, 2.6), rng.range(-3.4, 3.4)],
                    bow: rng.range(0.05, 0.16) * if rng.draw() < 0.5 { -1.0 } else { 1.0 },
                },
            });
        }
        t += lerp(tuning.start_interval, tuning.end_interval, progress);
    }
    drops
}

/// How much of a garment must be in a bin before it counts.
const SORT_PART: f64 = 0.62;
/// Seconds it lies still before it counts as missed.
const MISS_AFTER: f64 = 1.1;
/// Seconds one that counted is still seen.
pub const FADE: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Sorted,
    Wrong,
    Missed,
}

/// A garment that counted.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub what: What,
    pub garment: u32,
    pub bin: Option<usize>,
    pub points: i32,
    /// The streak after it.
    pub combo: i32,
    pub x: f64,
    pub color: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub score: i32,
    pub combo: i32,
    pub best_combo: i32,
    pub sorted: i32,
    pub wrong: i32,
    pub missed: i32,
}

pub struct Round {
    pub world: World,
    pub seconds: i32,
    pub difficulty: Difficulty,
    /// Alone and without a clock: the player ends it.
    pub untimed: bool,
    pub stats: Stats,
    pub finished: bool,
    /// Of the last `advance`.
    pub events: Vec<Event>,
    pub drops: Vec<Drop>,
    cursor: usize,
    /// Seconds that are not a whole tick yet.
    over: f64,
    ticks: i32,
    /// Counted in ticks: sums of sixtieths land a hair beside a second.
    all_ticks: i32,
}

impl Round {
    pub fn new(seed: u32, seconds: i32, difficulty: Difficulty, untimed: bool) -> Self {
        let dealt = if untimed { RULES.untimed_schedule_sec } else { f64::from(seconds) };
        Self {
            world: World::new(Arena::new()),
            seconds,
            difficulty,
            untimed,
            stats: Stats::default(),
            finished: false,
            events: Vec::new(),
            drops: schedule(seed, dealt, difficulty),
            cursor: 0,
            over: 0.0,
            ticks: 0,
            all_ticks: if untimed { i32::MAX } else { kit::js::round(f64::from(seconds) / TICK) },
        }
    }

    /// How far into the next tick the time is, 0 to 1: the cloth is drawn there between its last two places.
    pub fn alpha(&self) -> f64 {
        (self.over / TICK).clamp(0.0, 1.0)
    }

    /// Seconds left. None without a clock.
    pub fn remaining(&self) -> Option<f64> {
        (!self.untimed).then(|| (f64::from(self.all_ticks - self.ticks) * TICK).max(0.0))
    }

    pub fn finish(&mut self) {
        self.finished = true;
        self.world.release();
    }

    /// Lets time pass, in whole ticks. What a sleeping tab missed is left out.
    pub fn advance(&mut self, seconds: f64) {
        if self.finished {
            return;
        }
        self.events.clear();
        self.over += seconds.min(f64::from(RULES.max_ticks_per_frame) * TICK);
        let mut ticks = 0;
        while self.over >= TICK && ticks < RULES.max_ticks_per_frame && !self.finished {
            self.over -= TICK;
            ticks += 1;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.ticks += 1;
        while let Some(drop) = self.drops.get(self.cursor).filter(|drop| drop.at <= self.world.time) {
            self.cursor += 1;
            // Room is made and nothing left out, or two players would not have the same.
            if self.world.garments.len() >= RULES.max_live_garments {
                evict(&mut self.world);
            }
            self.world.spawn(&drop.garment);
        }
        self.world.step(TICK, RULES.substeps);
        self.judge();
        let now = self.world.time;
        let gone = |garment: &Garment| garment.expires.is_some_and(|at| now >= at).then_some(garment.id);
        let gone: Vec<u32> = self.world.garments.iter().filter_map(gone).collect();
        for id in gone {
            self.world.remove(id);
        }
        if self.ticks >= self.all_ticks {
            self.finish();
        }
    }

    fn judge(&mut self) {
        for i in 0..self.world.garments.len() {
            let garment = &self.world.garments[i];
            if garment.state != State::Falling {
                continue;
            }
            let bins = &self.world.arena().bins;
            let landed = bins.iter().position(|bin| World::part_inside(garment, bin) >= SORT_PART);
            let still = garment.speed < REST_SPEED && garment.resting >= MISS_AFTER;
            // How high it lies is not asked: most that misses comes to lie on a bin.
            if landed.is_none() && !still && garment.center[1] >= RULES.arena.kill_y {
                continue;
            }
            let stats = &mut self.stats;
            let (what, points) = match landed {
                Some(bin) if bin == garment.color => {
                    let points = score_for(true, stats.combo);
                    stats.combo += 1;
                    stats.best_combo = stats.best_combo.max(stats.combo);
                    stats.sorted += 1;
                    (What::Sorted, points)
                }
                Some(_) => {
                    let points = score_for(false, stats.combo);
                    stats.combo = 0;
                    stats.wrong += 1;
                    (What::Wrong, points)
                }
                None => {
                    stats.combo = 0;
                    stats.missed += 1;
                    (What::Missed, 0)
                }
            };
            stats.score = (stats.score + points).max(0);
            self.events.push(Event {
                what,
                garment: garment.id,
                bin: landed,
                points,
                combo: stats.combo,
                x: garment.center[0],
                color: garment.color,
            });
            let expires = self.world.time + FADE;
            let garment = &mut self.world.garments[i];
            garment.state = if landed.is_some() { State::Sorted } else { State::Missed };
            garment.expires = Some(expires);
        }
    }

    // ── The hand ────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn grab(&mut self, ray: &Ray) -> bool {
        !self.finished && self.world.grab(ray)
    }
}

/// Takes the one nobody will miss: one that counted already, or else the one that has lain longest.
fn evict(world: &mut World) {
    let done = world.garments.iter().find(|garment| garment.state != State::Falling);
    let mut victim = done.or(world.garments.first());
    if done.is_none() {
        for garment in &world.garments {
            if victim.is_some_and(|had| garment.resting > had.resting) {
                victim = Some(garment);
            }
        }
    }
    if let Some(id) = victim.map(|garment| garment.id) {
        world.remove(id);
    }
}
