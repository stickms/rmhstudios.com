//! The simulation (`game.ts`), function for function, in its order of draws and of floating-point sums. It advances on a
//! fixed step of 1/120 s whatever the screen's rate.

use kit::data::{List, Text};
use kit::js::mulberry32;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::assist::{self, Flags};
use super::tables::{Direction, FeatureDef, FeatureKind, Level, Spin};
use super::track::{self, rail_offset};
use super::*;

/// `Math.sign`: zero stays zero.
fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.min(max).max(min)
}

/// `Math.round`.
fn round(x: f64) -> f64 {
    let down = x.floor();
    if x - down >= 0.5 { down + 1.0 } else { down }
}

// ── State ───────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Rolling,
    Drifting,
    Airborne,
    Grinding,
    Wrecked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Countdown,
    Playing,
    Paused,
    Crashed,
    RunComplete,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ActiveTrick {
    pub direction: Direction,
    pub name: Text,
    pub points: f64,
    /// 0 to 1. Landing below 1 bails the combo.
    pub progress: f64,
    pub duration: f64,
    pub spin: Spin,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Train {
    pub s: f64,
    pub rail: u32,
    pub from_rail: u32,
    pub switch_progress: f64,
    pub lateral: f64,
    pub height: f64,
    pub vy: f64,
    pub speed: f64,
    pub mode: Mode,
    pub drift_charge: f64,
    pub drift_sign: f64,
    pub boost_time: f64,
    pub boost_meter: f64,
    pub jump_charge: f64,
    pub jump_held: bool,
    pub trick: Option<ActiveTrick>,
    pub air_tricks: Vec<Direction>,
    pub grind_balance: f64,
    pub grind_time: f64,
    pub pitch: f64,
    pub yaw: f64,
    pub roll: f64,
    pub cargo: i32,
    pub max_cargo: i32,
    pub immune_for: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Combo {
    pub pending: f64,
    pub multiplier: f64,
    pub chain: Vec<Text>,
    pub grace_left: f64,
}

fn rails_out<S: Serializer>(rails: &List<u32>, to: S) -> Result<S::Ok, S::Error> {
    to.collect_seq(rails.0.iter())
}

/// A run's own copy of a thing on the track: `consumed` changes, and freight moves.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    pub id: u32,
    pub kind: FeatureKind,
    pub s: f64,
    pub length: f64,
    #[serde(serialize_with = "rails_out")]
    pub rails: List<u32>,
    pub clearance: f64,
    pub closing_speed: f64,
    pub consumed: bool,
}

impl Feature {
    fn of(def: &FeatureDef) -> Self {
        Self {
            id: def.id,
            kind: def.kind,
            s: def.s,
            length: def.length,
            rails: def.rails,
            clearance: def.clearance,
            closing_speed: def.closing_speed,
            consumed: false,
        }
    }

    /// Whether it is on `rail`. No rails named means every one.
    pub fn covers(&self, rail: u32) -> bool {
        self.rails.is_empty() || self.rails.contains(&rail)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Particle {
    pub active: bool,
    pub s: f64,
    pub lateral: f64,
    pub height: f64,
    pub vs: f64,
    pub v_lateral: f64,
    pub vy: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: Text,
    pub size: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Popup {
    pub text: String,
    pub anchor: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: Text,
    pub emphasis: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rank {
    #[default]
    C,
    B,
    A,
    S,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub score: f64,
    pub level: u8,
    pub distance: f64,
    pub time_ms: f64,
    pub max_speed: f64,
    pub best_multiplier: f64,
    pub best_combo: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_combo_chain: Option<Vec<Text>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_combo_multiplier: Option<f64>,
    pub tricks_landed: u32,
    pub cargo_delivered: i32,
    pub cargo_start: i32,
    pub finished: bool,
    pub rank: Rank,
}

/// Something worth a sound that happened in a step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Event {
    Jump,
    Land { clean: bool },
    Trick { name: Text, points: f64 },
    Bail,
    DriftStart,
    DriftRelease { charge: f64 },
    GrindStart,
    GrindEnd { seconds: f64 },
    Charm,
    Boostpad,
    Checkpoint,
    Switch,
    Crash { cargo_left: i32 },
    Combo { points: f64, multiplier: f64 },
    Finish,
    Wrecked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub drift: bool,
    pub jump: bool,
    pub boost: bool,
    /// One-shot: the first step takes it.
    pub trick: Option<Direction>,
    pub pause: bool,
    pub restart: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub direction: Direction,
    pub left: f64,
}

/// What the picture is drawn from between two steps.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pose {
    pub s: f64,
    pub lateral: f64,
    pub height: f64,
    pub yaw: f64,
    pub roll: f64,
    pub pitch: f64,
}

fn level_out<S: Serializer>(level: &&'static Level, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_u8(level.id)
}

fn level_in<'de, D: Deserializer<'de>>(from: D) -> Result<&'static Level, D::Error> {
    super::level(u8::deserialize(from)?).ok_or_else(|| D::Error::custom("no such line"))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    #[serde(serialize_with = "level_out", deserialize_with = "level_in")]
    pub level: &'static Level,
    /// The finish line, metres.
    pub length: f64,
    pub train: Train,
    pub combo: Combo,
    pub features: Vec<Feature>,
    pub particles: Vec<Particle>,
    pub popups: Vec<Popup>,
    pub phase: Phase,
    /// What a pause goes back to.
    pub resume_phase: Phase,
    pub countdown: f64,
    /// Seconds raced, without the countdown.
    pub elapsed: f64,
    pub score: f64,
    pub stats: Stats,
    pub events: Vec<Event>,
    pub prev: Input,
    pub seed: i32,
    pub accumulator: f64,
    pub assist: Flags,
    pub pending_trick: Option<Pending>,
    pub prev_pose: Option<Pose>,
}

fn offset_of(level: &Level, rail: u32) -> f64 {
    rail_offset(rail, level.rails, RAIL_SPACING)
}

/// A run at its countdown. The seed makes even the sparks the same again.
pub fn create(level: &'static Level, seed: i32) -> Run {
    let start = level.rails / 2;
    let train = Train {
        s: 0.0,
        rail: start,
        from_rail: start,
        switch_progress: 1.0,
        lateral: offset_of(level, start),
        height: 0.0,
        vy: 0.0,
        speed: level.target_speed * 0.55,
        mode: Mode::Rolling,
        drift_charge: 0.0,
        drift_sign: 0.0,
        boost_time: 0.0,
        boost_meter: 0.35,
        jump_charge: 0.0,
        jump_held: false,
        trick: None,
        air_tricks: Vec::new(),
        grind_balance: 0.0,
        grind_time: 0.0,
        pitch: 0.0,
        yaw: 0.0,
        roll: 0.0,
        cargo: level.cargo,
        max_cargo: level.cargo,
        immune_for: 0.0,
    };
    Run {
        level,
        length: track::length(&level.segments),
        train,
        combo: Combo { pending: 0.0, multiplier: 1.0, chain: Vec::new(), grace_left: 0.0 },
        features: level.features.0.iter().map(Feature::of).collect(),
        particles: Vec::new(),
        popups: Vec::new(),
        assist: assist::NONE,
        pending_trick: None,
        phase: Phase::Countdown,
        resume_phase: Phase::Playing,
        countdown: COUNTDOWN_SECONDS,
        elapsed: 0.0,
        score: 0.0,
        stats: Stats {
            score: 0.0,
            level: level.id,
            distance: 0.0,
            time_ms: 0.0,
            max_speed: 0.0,
            best_multiplier: 1.0,
            best_combo: 0.0,
            best_combo_chain: None,
            best_combo_multiplier: None,
            tricks_landed: 0,
            cargo_delivered: 0,
            cargo_start: level.cargo,
            finished: false,
            rank: Rank::C,
        },
        events: Vec::new(),
        prev: Input::default(),
        seed,
        accumulator: 0.0,
        prev_pose: None,
    }
}

impl Run {
    fn random(&mut self) -> f64 {
        mulberry32(&mut self.seed)
    }

    fn particle(&mut self, s: f64, lateral: f64, height: f64, color: &'static str, spread: f64) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.remove(0);
        }
        let life = 0.35 + self.random() * 0.5;
        let vs = (self.random() - 0.5) * spread;
        let v_lateral = (self.random() - 0.5) * spread;
        let vy = self.random() * spread * 0.6;
        let size = 0.08 + self.random() * 0.16;
        let color = Text(color);
        let particle =
            Particle { active: true, s, lateral, height, vs, v_lateral, vy, life, max_life: life, color, size };
        self.particles.push(particle);
    }

    fn popup(&mut self, text: String, color: &'static str, emphasis: f64) {
        if self.popups.len() >= MAX_POPUPS {
            self.popups.remove(0);
        }
        let anchor = clamp(self.train.lateral / (f64::from(self.level.rails) * RAIL_SPACING * 0.5), -1.0, 1.0);
        self.popups.push(Popup { text, anchor, life: 1.3, max_life: 1.3, color: Text(color), emphasis });
    }

    // ── Combo ───────────────────────────────────────────────────────────────────────────────────────────────────

    /// Pays out what is pending and starts the chain again.
    fn bank(&mut self) {
        if self.combo.pending <= 0.0 {
            self.combo.multiplier = 1.0;
            self.combo.chain = Vec::new();
            self.combo.grace_left = 0.0;
            return;
        }
        let multiplier = self.combo.multiplier;
        let points = round(self.combo.pending * multiplier);
        self.score += points;
        if points > self.stats.best_combo {
            self.stats.best_combo = points;
            self.stats.best_combo_chain = Some(self.combo.chain.clone());
            self.stats.best_combo_multiplier = Some(multiplier);
        }
        self.events.push(Event::Combo { points, multiplier });
        let text = ["+", &kit::number(points)].concat();
        self.popup(text, "#7dd3fc", 3f64.min(multiplier / 4.0));
        self.combo.pending = 0.0;
        self.combo.multiplier = 1.0;
        self.combo.chain = Vec::new();
        self.combo.grace_left = 0.0;
    }

    /// Throws the pending combo away.
    fn drop_combo(&mut self) {
        if self.combo.pending > 0.0 {
            self.popup("BAIL".into(), "#f87171", 1.4);
        }
        self.combo.pending = 0.0;
        self.combo.multiplier = 1.0;
        self.combo.chain = Vec::new();
        self.combo.grace_left = 0.0;
    }

    // ── Crashes and the finish ──────────────────────────────────────────────────────────────────────────────────

    fn crash(&mut self) {
        let train = &mut self.train;
        if train.immune_for > 0.0 || train.mode == Mode::Wrecked {
            return;
        }
        train.cargo -= CRASH_CARGO_COST;
        train.speed *= CRASH_SPEED_KEPT;
        train.immune_for = CRASH_IMMUNITY;
        train.height = 0.0;
        train.vy = 0.0;
        train.trick = None;
        train.air_tricks = Vec::new();
        train.grind_time = 0.0;
        train.grind_balance = 0.0;
        train.drift_charge = 0.0;
        train.drift_sign = 0.0;
        train.pitch = 0.0;
        train.roll = 0.0;
        train.yaw = 0.0;
        self.drop_combo();
        for _ in 0..14 {
            self.particle(self.train.s, self.train.lateral, 1.2, "#fbbf24", 9.0);
        }
        if self.train.cargo <= 0 {
            self.train.cargo = 0;
            self.train.mode = Mode::Wrecked;
            self.phase = Phase::Crashed;
            self.events.push(Event::Wrecked);
            self.finalize(false);
            return;
        }
        self.train.mode = Mode::Rolling;
        self.events.push(Event::Crash { cargo_left: self.train.cargo });
        self.popup("CARGO LOST".into(), "#f87171", 1.6);
    }

    fn rank(&self) -> Rank {
        let [_, b, a, s] = self.level.rank_thresholds;
        if self.score >= s {
            Rank::S
        } else if self.score >= a {
            Rank::A
        } else if self.score >= b {
            Rank::B
        } else {
            Rank::C
        }
    }

    /// Closes the run and writes its figures. A wreck is scored too.
    fn finalize(&mut self, finished: bool) {
        self.bank();
        if finished {
            self.score += f64::from(self.train.cargo) * CARGO_DELIVERY_POINTS;
            if self.elapsed < self.level.par_time {
                let margin = 1.0 - self.elapsed / self.level.par_time;
                self.score += round(PAR_TIME_BONUS * margin);
            }
        }
        self.stats.score = round(self.score);
        self.stats.distance = round(self.train.s);
        self.stats.time_ms = round(self.elapsed * 1000.0);
        self.stats.cargo_delivered = self.train.cargo;
        self.stats.finished = finished;
        self.stats.rank = self.rank();
    }

    // ── Tricks ──────────────────────────────────────────────────────────────────────────────────────────────────

    fn start_trick(&mut self, direction: Direction) {
        if self.train.mode != Mode::Airborne || self.train.trick.is_some() {
            return;
        }
        let Some(def) = TRICKS.0.iter().find(|def| def.direction == direction) else { return };
        self.train.trick = Some(ActiveTrick {
            direction,
            name: def.name,
            points: def.points,
            progress: 0.0,
            duration: def.duration,
            spin: def.spin,
        });
    }

    /// Radians the trick under way still has to turn.
    fn residual(&self) -> f64 {
        self.train.trick.as_ref().map_or(0.0, |trick| {
            let total = trick.spin.pitch.abs() + trick.spin.yaw.abs() + trick.spin.roll.abs();
            total * (1.0 - trick.progress)
        })
    }

    fn complete_trick(&mut self) {
        let Some(trick) = self.train.trick else { return };
        let repeats = self.train.air_tricks.iter().filter(|done| **done == trick.direction).count();
        let points = round(trick.points * REPEAT_FALLOFF.powi(repeats as i32));
        self.combo.pending += points;
        self.combo.multiplier = MAX_MULTIPLIER.min(self.combo.multiplier + MULT_PER_TRICK);
        self.combo.chain.push(trick.name);
        self.train.air_tricks.push(trick.direction);
        self.stats.tricks_landed += 1;
        self.stats.best_multiplier = self.stats.best_multiplier.max(self.combo.multiplier);
        self.events.push(Event::Trick { name: trick.name, points });
        let text = [trick.name.0, " +", &(points as i64).to_string()].concat();
        self.popup(text, "#f0abfc", 1.0);
        self.train.trick = None;
    }

    // ── Movement ────────────────────────────────────────────────────────────────────────────────────────────────

    fn request_rail(&mut self, delta: i32) {
        let top = self.level.rails as i32 - 1;
        let target = (self.train.rail as i32 + delta).min(top).max(0) as u32;
        if target == self.train.rail {
            return;
        }
        self.train.from_rail = self.train.rail;
        self.train.rail = target;
        self.train.switch_progress = 0.0;
        self.events.push(Event::Switch);
    }

    fn update_lateral(&mut self, dt: f64) {
        let level = self.level;
        let train = &mut self.train;
        let duration =
            if matches!(train.mode, Mode::Airborne | Mode::Grinding) { AIR_SWITCH_TIME } else { SWITCH_TIME };
        train.switch_progress = 1f64.min(train.switch_progress + dt / duration);
        let t = train.switch_progress;
        let eased = t * t * (3.0 - 2.0 * t);
        let from = offset_of(level, train.from_rail);
        let to = offset_of(level, train.rail);
        train.lateral = from + (to - from) * eased;
    }

    fn launch(&mut self, velocity: f64) {
        let train = &mut self.train;
        train.mode = Mode::Airborne;
        train.vy = velocity;
        train.height = train.height.max(0.01);
        train.jump_charge = 0.0;
        train.jump_held = false;
        train.grind_time = 0.0;
        train.grind_balance = 0.0;
        self.events.push(Event::Jump);
    }

    /// Touch down: a landing with rotation left over loses the combo, and nothing else.
    fn land(&mut self) {
        let clean = self.residual() <= assist::landing_tolerance(LANDING_TOLERANCE, &self.assist);
        let train = &mut self.train;
        train.height = 0.0;
        train.vy = 0.0;
        train.mode = Mode::Rolling;
        train.air_tricks = Vec::new();
        train.pitch = 0.0;
        train.roll = 0.0;
        train.yaw = 0.0;
        train.trick = None;
        if !clean {
            train.speed *= 0.78;
            self.drop_combo();
            self.events.push(Event::Bail);
            self.events.push(Event::Land { clean: false });
            for _ in 0..8 {
                self.particle(self.train.s, self.train.lateral, 0.4, "#f87171", 6.0);
            }
            return;
        }
        self.combo.grace_left = assist::combo_grace(COMBO_GRACE, &self.assist);
        self.events.push(Event::Land { clean: true });
        for _ in 0..4 {
            self.particle(self.train.s, self.train.lateral, 0.3, "#fde68a", 4.0);
        }
    }

    // ── What is on the track ────────────────────────────────────────────────────────────────────────────────────

    fn resolve_features(&mut self, dt: f64) {
        for i in 0..self.features.len() {
            let Some(feature) = self.features.get_mut(i) else { return };
            if feature.kind == FeatureKind::Freight && !feature.consumed {
                feature.s -= feature.closing_speed * dt;
            }
            let s = self.train.s;
            if feature.s + feature.length < s - TRAIN_LENGTH || feature.s > s + TRAIN_LENGTH {
                continue;
            }
            // The train is a length that ends around `s`, not a point.
            if !(s + TRAIN_LENGTH * 0.5 > feature.s && s - TRAIN_LENGTH * 0.5 < feature.s + feature.length) {
                continue;
            }
            let on_rail = feature.covers(self.train.rail);
            let (kind, consumed, clearance, at) = (feature.kind, feature.consumed, feature.clearance, feature.s);
            // Marks it before what it does, so that one obstacle costs one crate.
            let consume = |run: &mut Self| {
                if let Some(feature) = run.features.get_mut(i) {
                    feature.consumed = true;
                }
            };
            let mode = self.train.mode;
            match kind {
                FeatureKind::Barrier | FeatureKind::Freight => {
                    if on_rail && !consumed && self.train.height < clearance {
                        consume(self);
                        self.crash();
                    }
                }
                FeatureKind::Gap => {
                    if on_rail && !consumed && mode != Mode::Airborne && mode != Mode::Grinding {
                        consume(self);
                        self.crash();
                    }
                }
                // Here the air is the hazard. A grounded train always fits.
                FeatureKind::Ceiling => {
                    if self.train.height > clearance {
                        self.crash();
                    }
                }
                FeatureKind::Grindrail => {
                    if on_rail
                        && mode == Mode::Airborne
                        && self.train.vy <= 0.0
                        && self.train.height < 1.4
                        && self.residual() <= assist::landing_tolerance(LANDING_TOLERANCE, &self.assist)
                    {
                        let train = &mut self.train;
                        train.trick = None;
                        train.mode = Mode::Grinding;
                        train.height = 0.6;
                        train.vy = 0.0;
                        train.air_tricks = Vec::new();
                        train.pitch = 0.0;
                        train.roll = 0.0;
                        train.yaw = 0.0;
                        self.events.push(Event::GrindStart);
                    }
                }
                FeatureKind::Kicker => {
                    if on_rail && mode != Mode::Airborne {
                        self.launch(JUMP_MIN_VELOCITY + KICKER_BOOST);
                    }
                }
                FeatureKind::Charm => {
                    if !consumed && on_rail && self.train.height < 3.5 {
                        consume(self);
                        self.score += CHARM_POINTS;
                        self.train.boost_meter = 1f64.min(self.train.boost_meter + CHARM_BOOST);
                        self.events.push(Event::Charm);
                        self.particle(at, self.train.lateral, 1.4, "#fcd34d", 3.0);
                    }
                }
                FeatureKind::Boostpad => {
                    if !consumed && on_rail && mode != Mode::Airborne {
                        consume(self);
                        self.train.boost_meter = 1f64.min(self.train.boost_meter + BOOSTPAD_BOOST);
                        self.events.push(Event::Boostpad);
                        self.popup("BOOST".into(), "#34d399", 1.0);
                    }
                }
                FeatureKind::Checkpoint => {
                    if !consumed {
                        consume(self);
                        self.bank();
                        self.train.cargo = self.train.max_cargo.min(self.train.cargo + CHECKPOINT_CARGO);
                        self.events.push(Event::Checkpoint);
                        self.popup("CHECKPOINT".into(), "#5eead4", 1.5);
                    }
                }
            }
            if self.phase != Phase::Playing {
                return;
            }
        }
    }

    // ── One step ────────────────────────────────────────────────────────────────────────────────────────────────

    fn physics(&mut self, input: &Input, dt: f64) {
        let prev = self.prev;
        let curve = track::sample(&self.level.segments, self.train.s);

        // Left and right move across the track, and on a grind are what keeps the train upright.
        if self.train.mode == Mode::Grinding {
            let nudge = f64::from(i8::from(input.right) - i8::from(input.left));
            let lean = self.train.grind_balance;
            // The draw is only made when there is no lean to follow.
            let toward = if lean != 0.0 { lean } else { self.random() - 0.5 };
            let away = sign(toward) * GRIND_BALANCE_DRIFT;
            self.train.grind_balance +=
                (away * (0.35 + self.train.grind_balance.abs()) - nudge * GRIND_BALANCE_CORRECT) * dt;
            if self.train.grind_balance.abs() >= 1.0 {
                let seconds = self.train.grind_time;
                self.train.mode = Mode::Rolling;
                self.train.height = 0.0;
                self.train.grind_time = 0.0;
                self.train.grind_balance = 0.0;
                self.drop_combo();
                self.events.push(Event::GrindEnd { seconds });
                self.events.push(Event::Bail);
            } else {
                self.train.grind_time += dt;
                self.combo.pending += GRIND_POINTS_PER_SECOND * dt;
                self.combo.multiplier = MAX_MULTIPLIER.min(self.combo.multiplier + MULT_PER_GRIND_SECOND * dt);
                self.stats.best_multiplier = self.stats.best_multiplier.max(self.combo.multiplier);
                if self.random() < 0.4 {
                    self.particle(self.train.s, self.train.lateral, 0.5, "#fbbf24", 5.0);
                }
            }
        } else {
            if input.left && !prev.left {
                self.request_rail(-1);
            }
            if input.right && !prev.right {
                self.request_rail(1);
            }
        }

        self.update_lateral(dt);

        // Drift.
        if self.train.mode != Mode::Airborne && self.train.mode != Mode::Grinding {
            if input.drift {
                if !prev.drift {
                    self.train.mode = Mode::Drifting;
                    self.train.drift_sign = 0.0;
                    self.events.push(Event::DriftStart);
                }
                if curve.curvature.abs() > 0.0015 {
                    let turn = sign(curve.curvature);
                    if self.train.drift_sign == 0.0 {
                        self.train.drift_sign = turn;
                    }
                    if turn == self.train.drift_sign {
                        self.train.drift_charge = 1f64.min(self.train.drift_charge + DRIFT_CHARGE_RATE * dt);
                        if self.random() < 0.5 {
                            self.particle(self.train.s, self.train.lateral, 0.3, "#38bdf8", 4.0);
                        }
                    } else {
                        self.train.speed = 0f64.max(self.train.speed - DRIFT_WRONG_WAY_PENALTY * dt);
                        self.train.drift_charge = 0f64.max(self.train.drift_charge - DRIFT_DECAY_RATE * dt);
                    }
                } else {
                    self.train.drift_charge = 0f64.max(self.train.drift_charge - DRIFT_DECAY_RATE * dt);
                }
                self.train.mode = Mode::Drifting;
            } else if prev.drift {
                // The charge becomes boost, and pays in the combo too.
                let charge = self.train.drift_charge;
                if charge >= DRIFT_MIN_PAYOUT {
                    self.train.boost_time += charge * DRIFT_BOOST_SECONDS;
                    let points = round(DRIFT_POINTS * charge);
                    self.combo.pending += points;
                    self.combo.multiplier = MAX_MULTIPLIER.min(self.combo.multiplier + MULT_PER_TRICK);
                    self.combo.grace_left = assist::combo_grace(COMBO_GRACE, &self.assist);
                    self.combo.chain.push(Text("Drift"));
                    self.stats.best_multiplier = self.stats.best_multiplier.max(self.combo.multiplier);
                    self.events.push(Event::DriftRelease { charge });
                    self.popup(["DRIFT +", &(points as i64).to_string()].concat(), "#38bdf8", 1.0 + charge);
                }
                self.train.drift_charge = 0.0;
                self.train.drift_sign = 0.0;
                self.train.mode = Mode::Rolling;
            }
        }

        // Jump.
        let grounded = self.train.mode != Mode::Airborne;
        if input.jump && grounded {
            self.train.jump_held = true;
            self.train.jump_charge = 1f64.min(self.train.jump_charge + dt / JUMP_CHARGE_TIME);
        } else if !input.jump && self.train.jump_held && grounded {
            let velocity = JUMP_MIN_VELOCITY + (JUMP_MAX_VELOCITY - JUMP_MIN_VELOCITY) * self.train.jump_charge;
            if self.train.mode == Mode::Grinding {
                self.events.push(Event::GrindEnd { seconds: self.train.grind_time });
            }
            self.launch(velocity);
        }

        // Tricks.
        if let Some(direction) = input.trick {
            if self.train.mode == Mode::Airborne {
                self.start_trick(direction);
            } else if self.assist.untimed {
                self.pending_trick = Some(Pending { direction, left: assist::trick_buffer(&self.assist) });
            }
        }
        if let Some(mut pending) = self.pending_trick {
            if self.train.mode == Mode::Airborne {
                self.start_trick(pending.direction);
                self.pending_trick = None;
            } else {
                pending.left -= dt;
                self.pending_trick = (pending.left > 0.0).then_some(pending);
            }
        }
        if let Some(trick) = &mut self.train.trick {
            trick.progress = 1f64.min(trick.progress + dt / trick.duration);
            let (p, spin) = (trick.progress, trick.spin);
            self.train.pitch = spin.pitch * p;
            self.train.yaw = spin.yaw * p;
            self.train.roll = spin.roll * p;
            if p >= 1.0 {
                self.complete_trick();
            }
        } else if self.train.mode != Mode::Grinding {
            let keep = 1.0 - 1f64.min(dt * 8.0);
            self.train.pitch *= keep;
            self.train.yaw *= keep;
            self.train.roll *= keep;
        }

        // Height.
        if self.train.mode == Mode::Airborne {
            self.train.vy -= GRAVITY * dt;
            self.train.height += self.train.vy * dt;
            if self.train.height <= 0.0 {
                self.land();
            }
        }

        // Speed.
        let spending = input.boost && self.train.boost_meter > 0.0;
        let boosting = self.train.boost_time > 0.0 || spending;
        if spending {
            self.train.boost_meter = 0f64.max(self.train.boost_meter - BOOST_DRAIN * dt);
        }
        self.train.boost_time = 0f64.max(self.train.boost_time - dt);

        let cap =
            assist::capped_speed(self.level.max_speed * if boosting { BOOST_SPEED_CAP } else { 1.0 }, &self.assist);
        let target = if boosting { cap } else { assist::capped_speed(self.level.target_speed, &self.assist) };
        let train = &mut self.train;
        if train.speed < target {
            train.speed += if boosting { BOOST_ACCEL } else { ACCEL } * dt;
        }
        train.speed -= train.speed * DRAG * dt;
        train.speed -= curve.grade * GRADE_ACCEL * dt;

        // The corner scrubs speed off a train on the rail.
        if train.mode != Mode::Airborne && train.mode != Mode::Grinding {
            let drifting = train.mode == Mode::Drifting && train.drift_sign == sign(curve.curvature);
            let relief = if drifting { DRIFT_SCRUB_RELIEF } else { 1.0 };
            train.speed -= curve.curvature.abs() * train.speed * CORNER_SCRUB * relief * dt;
        }

        train.speed = clamp(train.speed, 6f64.min(cap), cap);
        train.s += train.speed * dt;

        // The lean, which only the picture sees.
        if train.mode != Mode::Airborne && train.trick.is_none() {
            let lean = curve.curvature * train.speed * 0.35 + curve.bank;
            train.roll += (lean - train.roll) * 1f64.min(dt * 6.0);
        }

        train.immune_for = 0f64.max(train.immune_for - dt);
        if self.combo.grace_left > 0.0 && train.mode != Mode::Airborne && train.mode != Mode::Grinding {
            self.combo.grace_left -= dt;
            if self.combo.grace_left <= 0.0 {
                self.bank();
            }
        }

        self.score += self.train.speed * dt * DISTANCE_POINTS;
        self.stats.max_speed = self.stats.max_speed.max(self.train.speed);

        self.resolve_features(dt);
        if self.phase != Phase::Playing {
            return;
        }

        if self.train.s >= self.length {
            self.phase = Phase::RunComplete;
            self.events.push(Event::Finish);
            self.finalize(true);
        }
    }

    /// Sparks and popups.
    fn ephemera(&mut self, dt: f64) {
        self.particles.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.s += p.vs * dt;
            p.lateral += p.v_lateral * dt;
            p.height += p.vy * dt;
            p.vy -= GRAVITY * 0.35 * dt;
            if p.height < 0.0 {
                p.height = 0.0;
            }
            true
        });
        self.popups.retain_mut(|popup| {
            popup.life -= dt;
            popup.life > 0.0
        });
    }

    /// Pauses a run that is racing or counting down.
    pub fn pause(&mut self) -> bool {
        if !matches!(self.phase, Phase::Playing | Phase::Countdown) {
            return false;
        }
        self.resume_phase = self.phase;
        self.phase = Phase::Paused;
        true
    }

    pub fn resume(&mut self) -> bool {
        if self.phase != Phase::Paused {
            return false;
        }
        self.phase = self.resume_phase;
        true
    }

    /// Whether a run is still being ridden or counted in.
    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Crashed | Phase::RunComplete)
    }

    /// Advances by a frame of wall clock. The remainder is carried, so the steps are the same at any frame rate.
    pub fn step(&mut self, input: &Input, frame_seconds: f64) {
        let mut input = *input;
        self.events.clear();
        if self.over() || self.phase == Phase::Paused {
            self.accumulator = 0.0;
            self.prev_pose = None;
            self.ephemera(frame_seconds.min(0.05));
            return;
        }
        self.accumulator += frame_seconds.min(0.25);
        let mut steps = 0;
        while self.accumulator >= FIXED_STEP && steps < MAX_STEPS_PER_FRAME {
            self.accumulator -= FIXED_STEP;
            steps += 1;
            let t = &self.train;
            self.prev_pose =
                Some(Pose { s: t.s, lateral: t.lateral, height: t.height, yaw: t.yaw, roll: t.roll, pitch: t.pitch });
            if self.phase == Phase::Countdown {
                self.countdown -= FIXED_STEP;
                // It rolls in, so the run begins with its momentum.
                self.train.s += self.train.speed * FIXED_STEP * 0.35;
                if self.countdown <= 0.0 {
                    self.countdown = 0.0;
                    self.phase = Phase::Playing;
                }
                self.ephemera(FIXED_STEP);
                continue;
            }
            self.physics(&input, FIXED_STEP);
            self.ephemera(FIXED_STEP);
            self.elapsed += FIXED_STEP;
            self.stats.distance = round(self.train.s);
            self.stats.time_ms = round(self.elapsed * 1000.0);
            self.stats.score = round(self.score);
            // A flick fires once.
            input.trick = None;
            if self.phase != Phase::Playing {
                break;
            }
        }
        self.prev = input;
    }

    /// The train as it is drawn: between the last two steps, by how far the clock has run into the next one.
    pub fn drawn_train(&self, ahead: f64) -> Train {
        /// Further than this in one step is a respawn, not motion.
        const TELEPORT: f64 = 6.0;
        let mut t = self.train.clone();
        let Some(prev) = &self.prev_pose else { return t };
        if (t.s - prev.s).abs() > TELEPORT
            || (t.lateral - prev.lateral).abs() > TELEPORT
            || (t.height - prev.height).abs() > TELEPORT
        {
            return t;
        }
        let a = clamp((self.accumulator + ahead) / FIXED_STEP, 0.0, 1.0);
        let mix = |from: f64, to: f64| from + (to - from) * a;
        let turn = |from: f64, to: f64| from + (to - from).sin().atan2((to - from).cos()) * a;
        t.s = mix(prev.s, t.s);
        t.lateral = mix(prev.lateral, t.lateral);
        t.height = mix(prev.height, t.height);
        t.yaw = turn(prev.yaw, t.yaw);
        t.roll = turn(prev.roll, t.roll);
        t.pitch = turn(prev.pitch, t.pitch);
        t
    }

    /// How much of the track is behind, 0 to 1.
    pub fn progress(&self) -> f64 {
        clamp(self.train.s / self.length, 0.0, 1.0)
    }
}
