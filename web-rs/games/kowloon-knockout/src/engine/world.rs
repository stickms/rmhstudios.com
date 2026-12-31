//! `game/config.ts` and `game/world.ts`: the match, and one fixed step of it.

use serde::{Deserialize, Serialize};

use super::ai;
use super::combat::{
    COUNTER_STRIKE_DISPLAY, combo_hit_scale, counter_strike, detect_combo, hit_index_in_combo, stale_multiplier,
};
use super::fighter::{ARENA_RADIUS, FIGHTER_RADIUS, Fighter, HIT_ARC_COS, Input, Make, RANGE_SCALE, State, apply_hit};
use super::maths::{cos, hypot, number, sin};
use super::{Class, fighter_def, punch_def};

const COUNTDOWN_FRAMES: i32 = 240;
const ROUND_END_FRAMES: i32 = 180;
pub const TEAM_COLORS: [&str; 2] = ["#33ccff", "#ff3366"];

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Ffa,
    Teams,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum SeatKind {
    HumanLocal,
    Ai,
    Remote,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    pub seat: u8,
    pub class_name: Class,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    pub team: u8,
    pub kind: SeatKind,
    pub display_name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub mode: Mode,
    pub max_rounds: u32,
    pub ai_difficulty: f64,
    pub seats: Vec<Seat>,
}

/// Where each fighter begins.
pub fn spawns(count: usize) -> Vec<(f64, f64)> {
    let r = ARENA_RADIUS * 0.62;
    if count == 2 {
        return vec![(-r, 0.0), (r, 0.0)];
    }
    let spawn = |i: usize| {
        let a = -std::f64::consts::PI / 2.0 + (i as f64 / count as f64) * std::f64::consts::PI * 2.0;
        (cos(a) * r, sin(a) * r)
    };
    (0..count).map(spawn).collect()
}

pub fn default_seat_name(seat: u8, class: Class, kind: SeatKind) -> String {
    if kind == SeatKind::Ai { format!("CPU {}", seat + 1) } else { fighter_def(class).name.0.to_owned() }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Menu,
    Select,
    Lobby,
    Fight,
    #[default]
    Countdown,
    RoundEnd,
    Result,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ko,
    Tko,
    Decision,
}

/// What happened in one tick, for the picture and the screen.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase", from = "Flat")]
pub enum Event {
    Hit {
        seat: u8,
        #[serde(rename = "targetSeat")]
        target_seat: u8,
        #[serde(serialize_with = "number")]
        x: f64,
        y: f64,
        #[serde(serialize_with = "number")]
        z: f64,
        color: String,
        power: f64,
    },
    Block {
        seat: u8,
        #[serde(serialize_with = "number")]
        x: f64,
        y: f64,
        #[serde(serialize_with = "number")]
        z: f64,
    },
    Ko {
        seat: u8,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        z: f64,
    },
    Combo {
        seat: u8,
        text: String,
    },
}

/// An event as it is read back: the kit's JSON does not read a tagged enum.
#[derive(Deserialize)]
struct Flat {
    kind: String,
    seat: u8,
    #[serde(default, rename = "targetSeat")]
    target_seat: u8,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    z: f64,
    #[serde(default)]
    color: String,
    #[serde(default)]
    power: f64,
    #[serde(default)]
    text: String,
}

impl From<Flat> for Event {
    fn from(f: Flat) -> Self {
        let Flat { seat, x, y, z, .. } = f;
        match f.kind.as_str() {
            "hit" => Self::Hit { seat, target_seat: f.target_seat, x, y, z, color: f.color, power: f.power },
            "block" => Self::Block { seat, x, y, z },
            "ko" => Self::Ko { seat, x, z },
            _ => Self::Combo { seat, text: f.text },
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    pub fighters: Vec<Fighter>,
    pub mode: Mode,
    pub round: u32,
    pub max_rounds: u32,
    pub round_time: i32,
    pub max_round_time: i32,
    pub phase: Phase,
    pub phase_frame: i32,
    pub countdown_value: i32,
    pub round_end_timer: i32,
    pub round_end_text: String,
    pub result: Option<Outcome>,
    pub winner_seat: Option<u8>,
    pub events: Vec<Event>,
    pub frame: u32,
    #[serde(serialize_with = "number")]
    pub screen_shake: f64,
    pub ai_difficulty: f64,
}

/// What a tick is told by the world outside: `Date.now()` and `Math.random()`.
pub struct Outside<'a> {
    pub now: f64,
    pub rand: &'a mut dyn FnMut() -> f64,
}

impl World {
    pub fn new(config: &Config) -> Self {
        let at = spawns(config.seats.len());
        let fighters = config.seats.iter().zip(at).map(|(seat, at)| {
            Fighter::new(&Make {
                seat: seat.seat,
                class: seat.class_name,
                team: if config.mode == Mode::Teams { seat.team } else { seat.seat },
                is_ai: seat.kind == SeatKind::Ai,
                is_local: seat.kind == SeatKind::HumanLocal,
                at,
                name: &seat.display_name,
            })
        });
        Self {
            fighters: fighters.collect(),
            mode: config.mode,
            round: 1,
            max_rounds: config.max_rounds,
            round_time: 60 * 60,
            max_round_time: 60 * 60,
            phase: Phase::Countdown,
            phase_frame: 0,
            countdown_value: 3,
            round_end_timer: 0,
            round_end_text: String::new(),
            result: None,
            winner_seat: None,
            events: Vec::new(),
            frame: 0,
            screen_shake: 0.0,
            ai_difficulty: config.ai_difficulty,
        }
    }

    /// The nearest living fighter of another team.
    fn nearest_opponent(&self, of: usize) -> Option<usize> {
        let f = &self.fighters[of];
        let mut best = None;
        let mut best_d = f64::INFINITY;
        for (i, o) in self.fighters.iter().enumerate() {
            if i == of || !o.alive || o.team == f.team {
                continue;
            }
            let d = (o.x - f.x).powi(2) + (o.z - f.z).powi(2);
            if d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    fn face_nearest(&mut self, i: usize) {
        if let Some(t) = self.nearest_opponent(i) {
            let (x, z) = (self.fighters[t].x, self.fighters[t].z);
            self.fighters[i].face_toward(x, z);
        }
    }

    fn update_fighters(&mut self, now: f64) {
        for f in &mut self.fighters {
            f.update(now);
        }
    }

    /// One fixed step. `inputs` are the commands of the seats a person plays.
    pub fn step(&mut self, inputs: &[(u8, Input)], outside: &mut Outside) {
        self.events.clear();
        self.frame += 1;
        if self.screen_shake > 0.0 {
            self.screen_shake *= 0.85;
            if self.screen_shake < 0.4 {
                self.screen_shake = 0.0;
            }
        }
        match self.phase {
            Phase::Countdown => {
                self.phase_frame += 1;
                self.countdown_value = (3 - self.phase_frame / 60).max(0);
                for i in 0..self.fighters.len() {
                    self.face_nearest(i);
                }
                if self.phase_frame >= COUNTDOWN_FRAMES {
                    self.phase = Phase::Fight;
                    self.phase_frame = 0;
                }
            }
            Phase::RoundEnd => {
                self.phase_frame += 1;
                self.round_end_timer -= 1;
                self.update_fighters(outside.now);
                if self.round_end_timer <= 0 {
                    self.finish_round_end();
                }
            }
            Phase::Fight => self.run_fight(inputs, outside),
            _ => {}
        }
    }

    fn run_fight(&mut self, inputs: &[(u8, Input)], outside: &mut Outside) {
        self.round_time -= 1;
        if self.round_time <= 0 {
            self.end_round_by_decision();
            return;
        }

        // Movement, facing, block, punch.
        for i in 0..self.fighters.len() {
            if !self.fighters[i].alive {
                self.fighters[i].update(outside.now);
                continue;
            }
            let target = self.nearest_opponent(i).map(|t| {
                let t = &self.fighters[t];
                (t.x, t.z, t.state)
            });
            let difficulty = self.ai_difficulty;
            let f = &mut self.fighters[i];
            if let Some((x, z, _)) = target {
                f.face_toward(x, z);
            }
            let cmd = if f.is_ai {
                ai::command(f, target, difficulty, outside.rand)
            } else {
                inputs.iter().rev().find(|(seat, _)| *seat == f.seat).map(|(_, cmd)| *cmd).unwrap_or_default()
            };
            f.integrate_movement(&cmd);
            f.set_blocking(cmd.block);
            if let Some(punch) = cmd.punch {
                if f.state.free() {
                    f.start_punch(punch);
                } else if f.state == State::Punching {
                    // Held for the frame this one's window ends.
                    f.buffered_punch = Some(punch);
                }
            }
        }

        for attacker in 0..self.fighters.len() {
            let atk = &self.fighters[attacker];
            if !atk.alive || !atk.is_hit_frame() {
                continue;
            }
            if let Some(victim) = self.pick_hit_target(attacker) {
                self.resolve_hit(attacker, victim, outside.now);
            }
        }

        self.separate();
        self.update_fighters(outside.now);
        self.check_round_over();
    }

    /// The closest opponent in front and in reach.
    fn pick_hit_target(&self, attacker: usize) -> Option<usize> {
        let atk = &self.fighters[attacker];
        let reach = punch_def(atk.current_punch?).range * RANGE_SCALE + FIGHTER_RADIUS * 2.0;
        let (fx, fz) = atk.forward();
        let mut best = None;
        let mut best_d = f64::INFINITY;
        for (i, t) in self.fighters.iter().enumerate() {
            if i == attacker || !t.alive || t.team == atk.team {
                continue;
            }
            let (dx, dz) = (t.x - atk.x, t.z - atk.z);
            let dist = hypot(dx, dz);
            if dist > reach || dist < 1e-4 || (fx * dx + fz * dz) / dist < HIT_ARC_COS {
                continue;
            }
            if dist < best_d {
                best_d = dist;
                best = Some(i);
            }
        }
        best
    }

    fn resolve_hit(&mut self, attacker: usize, victim: usize, now: f64) {
        self.fighters[attacker].record_punch_connected(now);
        let atk = self.fighters[attacker].clone();
        let combo = detect_combo(&atk.combo_history, now, atk.class_name);
        let combo_mult = combo.map_or(1.0, |combo| combo.bonus_damage_multiplier);
        let scale = combo_hit_scale(hit_index_in_combo(&atk.combo_history, now));
        let stale = atk.current_punch.map_or(1.0, |punch| stale_multiplier(&atk.combo_history, punch));
        let (counter, countered) = counter_strike(&self.fighters[victim], now);
        let multiplier = (combo_mult * scale * stale * counter).min(2.5);

        let target = &mut self.fighters[victim];
        let landed = apply_hit(target, &atk, multiplier);
        if landed.damage <= 0.0 {
            return;
        }
        let (seat, x, z) = (target.seat, target.x, target.z);
        if landed.blocked {
            self.events.push(Event::Block { seat, x, y: 1.1, z });
            self.screen_shake = self.screen_shake.max(2.0);
            return;
        }
        let color = atk.sprite_accent_color.clone();
        self.events.push(Event::Hit { seat: atk.seat, target_seat: seat, x, y: 1.1, z, color, power: landed.damage });
        self.screen_shake = self.screen_shake.max(landed.damage * 0.5).min(14.0);
        if let Some(combo) = combo {
            self.events.push(Event::Combo { seat: atk.seat, text: combo.display_name.0.to_owned() });
            if target.state == State::Hit {
                target.state = State::Stunned;
                target.state_frame = 0;
            }
        } else if countered {
            self.events.push(Event::Combo { seat: atk.seat, text: COUNTER_STRIKE_DISPLAY.to_owned() });
        }
        if landed.ko {
            self.events.push(Event::Ko { seat, x, z });
        }
    }

    /// Pushes overlapping fighters apart. A fighter that is punching does not give.
    fn separate(&mut self) {
        let min = FIGHTER_RADIUS * 2.0;
        for i in 0..self.fighters.len() {
            for j in i + 1..self.fighters.len() {
                let (head, tail) = self.fighters.split_at_mut(j);
                let (a, b) = (&mut head[i], &mut tail[0]);
                if !a.alive || !b.alive {
                    continue;
                }
                let (mut dx, mut dz) = (b.x - a.x, b.z - a.z);
                let mut dist = hypot(dx, dz);
                if dist >= min {
                    continue;
                }
                if dist < 1e-4 {
                    (dx, dz, dist) = (1.0, 0.0, 1.0);
                }
                let overlap = (min - dist) / 2.0;
                let (nx, nz) = (dx / dist, dz / dist);
                let a_fixed = a.state == State::Punching;
                let b_fixed = b.state == State::Punching;
                let a_share = if b_fixed {
                    1.0
                } else if a_fixed {
                    0.0
                } else {
                    0.5
                };
                let b_share = if a_fixed {
                    1.0
                } else if b_fixed {
                    0.0
                } else {
                    0.5
                };
                a.x -= nx * overlap * 2.0 * a_share;
                a.z -= nz * overlap * 2.0 * a_share;
                b.x += nx * overlap * 2.0 * b_share;
                b.z += nz * overlap * 2.0 * b_share;
            }
        }
    }

    fn check_round_over(&mut self) {
        let mut alive = self.fighters.iter().filter(|f| f.alive).map(|f| f.team);
        let first = alive.next();
        if alive.all(|team| Some(team) == first) {
            self.credit_round(first, true);
        }
    }

    /// Time is up: the team with the most health left.
    fn end_round_by_decision(&mut self) {
        let mut totals: Vec<(u8, f64)> = Vec::new();
        for f in &self.fighters {
            match totals.iter_mut().find(|(team, _)| *team == f.team) {
                Some(total) => total.1 += f.health.max(0.0),
                None => totals.push((f.team, f.health.max(0.0))),
            }
        }
        let (mut winner, mut best, mut tie) = (None, -1.0, false);
        for (team, hp) in totals {
            if hp > best {
                (best, winner, tie) = (hp, Some(team), false);
            } else if hp == best {
                tie = true;
            }
        }
        self.credit_round(if tie { None } else { winner }, false);
    }

    fn credit_round(&mut self, winner: Option<u8>, knockout: bool) {
        match winner {
            None => {
                self.round_end_text = "DRAW".to_owned();
                self.winner_seat = None;
                self.result = Some(Outcome::Decision);
            }
            Some(team) => {
                for f in self.fighters.iter_mut().filter(|f| f.team == team) {
                    f.round_wins += 1;
                }
                // The first of the team still standing, else its first.
                let champ = self
                    .fighters
                    .iter()
                    .find(|f| f.team == team && f.alive)
                    .or_else(|| self.fighters.iter().find(|f| f.team == team));
                self.winner_seat = if self.mode == Mode::Teams { Some(team) } else { champ.map(|f| f.seat) };
                self.result = Some(if knockout { Outcome::Ko } else { Outcome::Decision });
                self.round_end_text = match champ {
                    _ if knockout => "K.O.".to_owned(),
                    Some(champ) => format!("{} WINS", champ.display_name),
                    None => "DECISION".to_owned(),
                };
            }
        }
        self.phase = Phase::RoundEnd;
        self.phase_frame = 0;
        self.round_end_timer = ROUND_END_FRAMES;
    }

    fn finish_round_end(&mut self) {
        // The first of those with the most rounds, as a stable sort puts it.
        let mut top: Option<&Fighter> = None;
        for f in &self.fighters {
            if top.is_none_or(|top| f.round_wins > top.round_wins) {
                top = Some(f);
            }
        }
        let won = top.is_some_and(|top| top.round_wins >= self.max_rounds.div_ceil(2));
        if won || self.round >= self.max_rounds {
            self.winner_seat = top.map(|top| if self.mode == Mode::Teams { top.team } else { top.seat });
            self.result = Some(if self.result == Some(Outcome::Ko) { Outcome::Ko } else { Outcome::Decision });
            self.phase = Phase::Result;
            return;
        }
        self.round += 1;
        self.round_time = self.max_round_time;
        let at = spawns(self.fighters.len());
        for (f, (x, z)) in self.fighters.iter_mut().zip(at) {
            f.reset(x, z);
        }
        self.phase = Phase::Countdown;
        self.phase_frame = 0;
        self.countdown_value = 3;
        self.result = None;
    }
}
