//! `net/session.ts`: a match as this browser runs it. Alone and as host it steps the world (the host also takes the
//! guests' inputs and says snapshots); a guest draws the host's snapshots a little late and guesses only its own walk.
//! Nothing here touches the page: time, inputs and dice are handed in.

use std::collections::BTreeMap;

use super::protocol::{
    Decoded, Snapshot, WireInput, decode_input, decode_snapshot, encode_input, encode_snapshot, held_changed,
};
use crate::engine::combat::action_progress;
use crate::engine::fighter::{ARENA_RADIUS, FIGHTER_RADIUS, Input, MOVE_SPEED_SCALE, State};
use crate::engine::input::Controls;
use crate::engine::maths::hypot;
use crate::engine::training::Training;
use crate::engine::world::{Config, Event, Mode, Outcome, Outside, Phase, SeatKind, World};
use crate::engine::{Class, Punch, fighter_def, model};

const STEP_MS: f64 = 1000.0 / 60.0;
const INTERP_DELAY_MS: f64 = 100.0;
const SNAPSHOT_EVERY: u32 = 3;
const INPUT_KEEPALIVE_MS: f64 = 200.0;
const MAX_CATCHUP_MS: f64 = 1000.0;
const MAX_STEPS: u32 = 60;

#[derive(Clone, Debug)]
pub struct SeatInfo {
    pub seat: u8,
    pub team: u8,
    pub class: Class,
    pub name: String,
    pub model: &'static str,
}

impl SeatInfo {
    pub fn new(seat: u8, class: Class, team: u8, name: &str, model_id: &str) -> Self {
        Self { seat, team, class, name: name.to_owned(), model: &model(model_id).id }
    }
}

/// A fighter as the arena draws it.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub seat: u8,
    pub team: u8,
    pub class: Class,
    pub model: &'static str,
    pub local: bool,
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub state: State,
    pub punch: Option<Punch>,
    pub punch_frame: i32,
    pub state_frame: i32,
    pub progress: f64,
    pub hit_flash: i32,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct HudFighter {
    pub seat: u8,
    pub team: u8,
    pub class: Class,
    pub name: String,
    pub health: f64,
    pub max_health: f64,
    pub stamina: f64,
    pub max_stamina: f64,
    pub alive: bool,
    pub round_wins: u32,
    pub local: bool,
}

#[derive(Clone, Debug)]
pub struct Hud {
    pub phase: Phase,
    pub countdown: i32,
    pub round_time: i32,
    pub round: u32,
    pub round_end_text: String,
    pub result: Option<Outcome>,
    pub winner: Option<u8>,
    pub mode: Mode,
    pub shake: f64,
    pub combo: String,
    /// Whose combo it is.
    pub combo_seat: u8,
    pub fighters: Vec<HudFighter>,
}

#[derive(Default)]
struct Fx {
    queue: Vec<Event>,
    combo: String,
    seat: u8,
    timer: f64,
}

impl Fx {
    fn ingest(&mut self, events: &[Event]) {
        for event in events {
            if let Event::Combo { seat, text } = event {
                self.combo.clone_from(text);
                self.seat = *seat;
                self.timer = 90.0;
            } else {
                self.queue.push(event.clone());
            }
        }
        // Nothing drains them while no arena is drawn.
        if self.queue.len() > 64 {
            self.queue.drain(..self.queue.len() - 64);
        }
    }

    fn tick(&mut self, frames: f64) {
        if self.timer > 0.0 {
            self.timer -= frames;
            if self.timer <= 0.0 {
                self.combo.clear();
            }
        }
    }
}

struct Remote {
    cmd: Input,
    punch: Option<Punch>,
}

/// Alone, or the host of a room.
pub struct Sim {
    pub world: World,
    host: bool,
    remote: BTreeMap<u8, Remote>,
    unsent: Vec<Event>,
    counted: u32,
    acc: f64,
    pub training: Option<Training>,
}

pub struct Guest {
    mode: Mode,
    buffer: Vec<(f64, Decoded)>,
    pub latest: Option<Decoded>,
    predicted: Option<(f64, f64)>,
    speed: f64,
    wire: WireInput,
    sent: f64,
}

pub enum Kind {
    Sim(Box<Sim>),
    Guest(Box<Guest>),
}

/// What a step of the clock has to say to the others.
#[derive(Default)]
pub struct Out {
    pub snapshots: Vec<Snapshot>,
    pub input: Option<WireInput>,
}

pub struct Session {
    pub local_seat: u8,
    pub seats: Vec<SeatInfo>,
    pub kind: Kind,
    fx: Fx,
    last: f64,
    over: bool,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_angle(a: f64, b: f64, t: f64) -> f64 {
    let turn = std::f64::consts::PI * 2.0;
    let mut d = (b - a) % turn;
    if d > std::f64::consts::PI {
        d -= turn;
    }
    if d < -std::f64::consts::PI {
        d += turn;
    }
    a + d * t
}

impl Session {
    pub fn sim(config: &Config, host: bool, training: bool, now: f64) -> Self {
        let world = World::new(config);
        let seats = config.seats.iter().zip(&world.fighters).map(|(seat, fighter)| {
            let id = seat.model_id.as_deref().unwrap_or_default();
            SeatInfo::new(seat.seat, seat.class_name, fighter.team, &seat.display_name, id)
        });
        let seats = seats.collect();
        let local_seat = config.seats.iter().find(|s| s.kind == SeatKind::HumanLocal).map_or(0, |s| s.seat);
        let training = training.then(|| {
            let dummy = config.seats.iter().find(|s| s.kind != SeatKind::HumanLocal).map_or(1, |s| s.seat);
            Training::new(local_seat, dummy)
        });
        let sim = Sim { world, host, remote: BTreeMap::new(), unsent: Vec::new(), counted: 0, acc: 0.0, training };
        Self { local_seat, seats, kind: Kind::Sim(Box::new(sim)), fx: Fx::default(), last: now, over: false }
    }

    pub fn guest(seats: Vec<SeatInfo>, local_seat: u8, mode: Mode, now: f64) -> Self {
        let speed = seats.iter().find(|s| s.seat == local_seat).map_or(2.0, |s| fighter_def(s.class).stats.move_speed);
        let guest = Guest {
            mode,
            buffer: Vec::new(),
            latest: None,
            predicted: None,
            speed: speed * MOVE_SPEED_SCALE,
            wire: [0; 4],
            sent: 0.0,
        };
        Self { local_seat, seats, kind: Kind::Guest(Box::new(guest)), fx: Fx::default(), last: now, over: false }
    }

    pub fn training(&mut self) -> Option<&mut Training> {
        match &mut self.kind {
            Kind::Sim(sim) => sim.training.as_mut(),
            Kind::Guest(_) => None,
        }
    }

    /// The host hears a guest.
    pub fn input(&mut self, seat: u8, wire: &[f64]) {
        let Kind::Sim(sim) = &mut self.kind else { return };
        if !sim.host {
            return;
        }
        let cmd = decode_input(wire);
        let remote = sim.remote.entry(seat).or_insert(Remote { cmd, punch: None });
        remote.cmd = cmd;
        if cmd.punch.is_some() {
            remote.punch = cmd.punch;
        }
    }

    /// A guest hears the host.
    pub fn snapshot(&mut self, snapshot: &Snapshot, now: f64) {
        let Kind::Guest(guest) = &mut self.kind else { return };
        let decoded = decode_snapshot(snapshot);
        if guest.latest.as_ref().is_some_and(|had| decoded.frame < had.frame) {
            return;
        }
        self.fx.ingest(&decoded.events);
        if let Some(own) = decoded.fighters.iter().find(|f| f.seat == self.local_seat) {
            let (x, z) = guest.predicted.get_or_insert((own.x, own.z));
            if hypot(*x - own.x, *z - own.z) > 2.0 || !own.state.free() {
                (*x, *z) = (own.x, own.z);
            } else {
                (*x, *z) = (lerp(*x, own.x, 0.25), lerp(*z, own.z, 0.25));
            }
        }
        guest.latest = Some(decoded.clone());
        guest.buffer.push((now, decoded));
        if guest.buffer.len() > 16 {
            guest.buffer.remove(0);
        }
    }

    /// Lets the time since the last call pass. `controls` are this player's; None while they cannot be used.
    pub fn advance(&mut self, now: f64, controls: &mut Controls, held: &[String], outside: &mut Outside) -> Out {
        let mut out = Out::default();
        let elapsed = (now - self.last).max(0.0);
        self.last = now;
        match &mut self.kind {
            Kind::Sim(sim) => {
                let elapsed = elapsed.min(MAX_CATCHUP_MS);
                sim.acc += elapsed;
                let mut steps = 0;
                while sim.acc >= STEP_MS && steps < MAX_STEPS {
                    sim.step(self.local_seat, controls, held, outside, &mut self.fx, &mut out);
                    sim.acc -= STEP_MS;
                    steps += 1;
                }
                if steps >= MAX_STEPS {
                    sim.acc = 0.0;
                }
                self.fx.tick(elapsed / STEP_MS);
            }
            Kind::Guest(guest) => {
                let elapsed = elapsed.min(100.0);
                let cmd = controls.consume(held);
                let wire = encode_input(&cmd);
                if wire[3] > 0 || held_changed(&wire, &guest.wire) || now - guest.sent > INPUT_KEEPALIVE_MS {
                    out.input = Some(wire);
                    guest.wire = wire;
                    guest.sent = now;
                }
                guest.predict(self.local_seat, &cmd, elapsed);
                self.fx.tick(elapsed / STEP_MS);
            }
        }
        out
    }

    /// Once, when the match is over: the winning seat or team.
    pub fn finished(&mut self) -> Option<Option<u8>> {
        let (phase, winner) = match &self.kind {
            Kind::Sim(sim) => (sim.world.phase, sim.world.winner_seat),
            Kind::Guest(guest) => {
                let latest = guest.latest.as_ref()?;
                (latest.phase, latest.winner_seat)
            }
        };
        (phase == Phase::Result && !std::mem::replace(&mut self.over, true)).then_some(winner)
    }

    /// The hits, blocks and knockouts since they were last taken.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.fx.queue)
    }

    fn info(&self, seat: u8) -> Option<&SeatInfo> {
        self.seats.iter().find(|s| s.seat == seat)
    }

    pub fn drawn(&self, now: f64) -> Vec<Drawn> {
        let one =
            |info: &SeatInfo, at: (f64, f64, f64), state, punch, punch_frame, state_frame, hit_flash, alive| Drawn {
                seat: info.seat,
                team: info.team,
                class: info.class,
                model: info.model,
                local: info.seat == self.local_seat,
                x: at.0,
                z: at.1,
                yaw: at.2,
                state,
                punch,
                punch_frame,
                state_frame,
                progress: action_progress(state, punch, punch_frame, state_frame),
                hit_flash,
                alive,
            };
        match &self.kind {
            Kind::Sim(sim) => sim
                .world
                .fighters
                .iter()
                .filter_map(|f| {
                    let info = self.info(f.seat)?;
                    let at = (f.x, f.z, f.yaw);
                    let (punch, state) = (f.current_punch, f.state);
                    Some(one(info, at, state, punch, f.punch_frame, f.state_frame, f.hit_flash, f.alive))
                })
                .collect(),
            Kind::Guest(guest) => guest
                .latest
                .iter()
                .flat_map(|snap| &snap.fighters)
                .filter_map(|f| {
                    let info = self.info(f.seat)?;
                    let mut at = guest.interpolated(f.seat, now).unwrap_or((f.x, f.z, f.yaw));
                    if f.seat == self.local_seat
                        && f.alive
                        && f.state.free()
                        && let Some((x, z)) = guest.predicted
                    {
                        (at.0, at.1) = (x, z);
                    }
                    Some(one(info, at, f.state, f.punch, f.punch_frame, f.state_frame, f.hit_flash, f.alive))
                })
                .collect(),
        }
    }

    pub fn hud(&self) -> Hud {
        let fighter = |seat: u8, health, stamina, alive, round_wins| {
            let info = self.info(seat)?;
            let stats = fighter_def(info.class).stats;
            Some(HudFighter {
                seat,
                team: info.team,
                class: info.class,
                name: info.name.clone(),
                health,
                max_health: stats.max_health,
                stamina,
                max_stamina: stats.stamina,
                alive,
                round_wins,
                local: seat == self.local_seat,
            })
        };
        let mut hud = Hud {
            phase: Phase::Countdown,
            countdown: 3,
            round_time: 3600,
            round: 1,
            round_end_text: String::new(),
            result: None,
            winner: None,
            mode: Mode::Ffa,
            shake: 0.0,
            combo: self.fx.combo.clone(),
            combo_seat: self.fx.seat,
            fighters: Vec::new(),
        };
        match &self.kind {
            Kind::Sim(sim) => {
                let w = &sim.world;
                hud.phase = w.phase;
                hud.countdown = w.countdown_value;
                hud.round_time = w.round_time;
                hud.round = w.round;
                hud.round_end_text.clone_from(&w.round_end_text);
                hud.result = w.result;
                hud.winner = w.winner_seat;
                hud.mode = w.mode;
                hud.shake = w.screen_shake;
                let all = w.fighters.iter().filter_map(|f| fighter(f.seat, f.health, f.stamina, f.alive, f.round_wins));
                hud.fighters = all.collect();
            }
            Kind::Guest(guest) => {
                hud.mode = guest.mode;
                if let Some(s) = &guest.latest {
                    hud.phase = s.phase;
                    hud.countdown = s.countdown_value;
                    hud.round_time = s.round_time;
                    hud.round = s.round;
                    hud.round_end_text.clone_from(&s.round_end_text);
                    hud.result = s.result;
                    hud.winner = s.winner_seat;
                    hud.shake = s.screen_shake;
                    let all =
                        s.fighters.iter().filter_map(|f| fighter(f.seat, f.health, f.stamina, f.alive, f.round_wins));
                    hud.fighters = all.collect();
                }
            }
        }
        hud
    }
}

impl Sim {
    fn step(
        &mut self,
        local: u8,
        controls: &mut Controls,
        held: &[String],
        outside: &mut Outside,
        fx: &mut Fx,
        out: &mut Out,
    ) {
        let mut inputs: Vec<(u8, Input)> = Vec::new();
        if self.world.fighters.iter().any(|f| f.seat == local) {
            inputs.push((local, controls.consume(held)));
        }
        for (seat, remote) in &mut self.remote {
            inputs.push((*seat, Input { punch: remote.punch.take(), ..remote.cmd }));
        }
        let before = self.world.phase;
        if let Some(training) = &mut self.training {
            training.before_step(&mut self.world, &mut inputs);
        }
        self.world.step(&inputs, outside);
        if let Some(training) = &mut self.training {
            training.after_step(&mut self.world);
        }
        fx.ingest(&self.world.events);
        if !self.host {
            return;
        }
        self.unsent.extend(self.world.events.iter().cloned());
        self.counted += 1;
        // And one at the end, so that the guests see the result at once.
        let ended = self.world.phase == Phase::Result && before != Phase::Result;
        if self.counted >= SNAPSHOT_EVERY || ended {
            out.snapshots.push(encode_snapshot(&self.world, &self.unsent));
            self.unsent.clear();
            self.counted = 0;
        }
    }
}

impl Guest {
    fn predict(&mut self, local: u8, cmd: &Input, elapsed: f64) {
        let Some(own) = self.latest.as_ref().and_then(|s| s.fighters.iter().find(|f| f.seat == local)) else { return };
        let Some((x, z)) = &mut self.predicted else { return };
        if !own.alive || !own.state.free() {
            (*x, *z) = (own.x, own.z);
            return;
        }
        let (mut mx, mut mz) = (cmd.move_x, cmd.move_z);
        let mag = hypot(mx, mz);
        if mag > 1.0 {
            mx /= mag;
            mz /= mag;
        }
        let blocking = if own.state == State::Blocking { 0.4 } else { 1.0 };
        let step = self.speed * (elapsed / STEP_MS) * blocking;
        let (mut nx, mut nz) = (*x + mx * step, *z + mz * step);
        let r = hypot(nx, nz);
        let max = ARENA_RADIUS - FIGHTER_RADIUS;
        if r > max && r > 0.0 {
            (nx, nz) = (nx / r * max, nz / r * max);
        }
        (*x, *z) = (nx, nz);
    }

    /// Where a seat was a tenth of a second ago, between two snapshots.
    fn interpolated(&self, seat: u8, now: f64) -> Option<(f64, f64, f64)> {
        let at = now - INTERP_DELAY_MS;
        let buf = &self.buffer;
        let found = |snap: &Decoded| snap.fighters.iter().find(|f| f.seat == seat).map(|f| (f.x, f.z, f.yaw));
        if buf.len() < 2 {
            return found(&buf.first()?.1);
        }
        let pair = buf.windows(2).find(|two| two[0].0 <= at && two[1].0 >= at);
        let (older, newer) = pair.map_or((&buf[0], &buf[buf.len() - 1]), |two| (&two[0], &two[1]));
        let span = newer.0 - older.0;
        let t = ((at - older.0) / if span == 0.0 { 1.0 } else { span }).clamp(0.0, 1.0);
        match (found(&older.1), found(&newer.1)) {
            (Some(a), Some(b)) => Some((lerp(a.0, b.0, t), lerp(a.1, b.1, t), lerp_angle(a.2, b.2, t))),
            (a, b) => b.or(a),
        }
    }
}
