//! `game/training.ts`: the training room around the world's step. Both fighters are kept whole, the bell is skipped,
//! the last move's frames are measured and one slot of the dummy's inputs is recorded and played again.

use serde::{Deserialize, Serialize};

use super::combat::hit_frame;
use super::fighter::{Fighter, Input, State};
use super::maths::number;
use super::world::{Event, Phase, World};
use super::{Punch, punch_def};

pub const SLOT_MAX: usize = 600;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Dummy {
    #[default]
    Idle,
    Recording,
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    Pending,
    Hit,
    Block,
    Whiff,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameData {
    pub punch: Punch,
    pub startup: i32,
    pub active: i32,
    pub recovery: i32,
    pub total: i32,
    pub result: Contact,
    /// Frames the attacker is free before the dummy. None until measured.
    pub advantage: Option<i64>,
    contact: i64,
    attacker_free: i64,
    dummy_free: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Training {
    pub player: u8,
    pub dummy_seat: u8,
    pub show_hitbox: bool,
    pub dummy: Dummy,
    slot: Vec<Input>,
    cursor: usize,
    pub frames: Option<FrameData>,
    was_punching: bool,
    pub inputs: Vec<Punch>,
    pub held: Input,
    reset: bool,
}

/// What the panel shows of the room, as `view()` says it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub show_hitbox: bool,
    pub dummy: String,
    pub slot_length: usize,
    pub frame_data: Option<FrameView>,
    pub inputs: Vec<String>,
    pub held: Held,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameView {
    #[serde(rename = "move")]
    pub punch: String,
    pub startup: i32,
    pub active: i32,
    pub recovery: i32,
    pub total: i32,
    pub result: String,
    pub advantage: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    #[serde(serialize_with = "number")]
    pub move_x: f64,
    #[serde(serialize_with = "number")]
    pub move_z: f64,
    pub block: bool,
}

/// The command for `seat`, put in place of what was there.
fn set(inputs: &mut Vec<(u8, Input)>, seat: u8, cmd: Input) {
    inputs.retain(|(had, _)| *had != seat);
    inputs.push((seat, cmd));
}

impl Training {
    pub fn new(player: u8, dummy_seat: u8) -> Self {
        Self { player, dummy_seat, ..Self::default() }
    }

    pub fn view(&self) -> View {
        let dummy = match self.dummy {
            Dummy::Idle => "idle",
            Dummy::Recording => "recording",
            Dummy::Playing => "playing",
        };
        let frame_data = self.frames.map(|fd| FrameView {
            punch: fd.punch.word().to_owned(),
            startup: fd.startup,
            active: fd.active,
            recovery: fd.recovery,
            total: fd.total,
            result: match fd.result {
                Contact::Pending => "pending",
                Contact::Hit => "hit",
                Contact::Block => "block",
                Contact::Whiff => "whiff",
            }
            .to_owned(),
            advantage: fd.advantage,
        });
        View {
            show_hitbox: self.show_hitbox,
            dummy: dummy.to_owned(),
            slot_length: self.slot.len(),
            frame_data,
            inputs: self.inputs.iter().map(|punch| punch.word().to_uppercase()).collect(),
            held: Held { move_x: self.held.move_x, move_z: self.held.move_z, block: self.held.block },
        }
    }

    pub fn slot_length(&self) -> usize {
        self.slot.len()
    }

    pub fn request_reset(&mut self) {
        self.reset = true;
    }

    pub fn record(&mut self) {
        self.slot.clear();
        self.dummy = Dummy::Recording;
    }

    pub fn play(&mut self) {
        if !self.slot.is_empty() {
            self.cursor = 0;
            self.dummy = Dummy::Playing;
        }
    }

    pub fn stop(&mut self) {
        self.dummy = Dummy::Idle;
    }

    pub fn clear(&mut self) {
        self.slot.clear();
        self.dummy = Dummy::Idle;
    }

    /// Writes this tick's inputs before the world steps.
    pub fn before_step(&mut self, world: &mut World, inputs: &mut Vec<(u8, Input)>) {
        if world.phase == Phase::Countdown {
            world.phase = Phase::Fight;
            world.phase_frame = 0;
        }
        let mine = inputs.iter().rev().find(|(seat, _)| *seat == self.player).map(|(_, cmd)| *cmd).unwrap_or_default();
        self.held = Input { punch: None, ..mine };
        if let Some(punch) = mine.punch {
            self.inputs.push(punch);
            if self.inputs.len() > 10 {
                self.inputs.remove(0);
            }
        }
        if self.dummy == Dummy::Recording {
            // The player moves the dummy while recording, and stands still.
            if self.slot.len() < SLOT_MAX {
                self.slot.push(mine);
            } else {
                self.dummy = Dummy::Idle;
            }
            set(inputs, self.dummy_seat, mine);
            set(inputs, self.player, Input::default());
        } else if self.dummy == Dummy::Playing && !self.slot.is_empty() {
            set(inputs, self.dummy_seat, self.slot[self.cursor]);
            self.cursor = (self.cursor + 1) % self.slot.len();
        } else {
            set(inputs, self.dummy_seat, Input::default());
        }
    }

    /// Keeps both whole and measures the move after the world steps.
    pub fn after_step(&mut self, world: &mut World) {
        let at = |seat| world.fighters.iter().position(|f| f.seat == seat);
        let (Some(me), Some(dummy)) = (at(self.player), at(self.dummy_seat)) else { return };
        self.measure(world, me, dummy);
        for i in [me, dummy] {
            let f = &mut world.fighters[i];
            f.health = f.stats.max_health;
            f.stamina = f.stats.stamina;
            f.alive = true;
            if f.state == State::KnockedOut {
                f.state = State::Idle;
                f.state_frame = 0;
            }
        }
        world.round_time = world.max_round_time;
        world.phase = Phase::Fight;
        if std::mem::take(&mut self.reset) {
            for (i, x) in [(me, -4.4), (dummy, 4.4)] {
                let f = &mut world.fighters[i];
                (f.x, f.z, f.vx, f.vz) = (x, 0.0, 0.0, 0.0);
            }
        }
    }

    fn measure(&mut self, world: &World, me: usize, dummy: usize) {
        let (me, dummy): (&Fighter, &Fighter) = (&world.fighters[me], &world.fighters[dummy]);
        let punching = me.state == State::Punching && me.current_punch.is_some();
        if punching
            && (!self.was_punching || me.punch_frame == 0)
            && let Some(punch) = me.current_punch
        {
            let (total, startup) = (punch_def(punch).commit, hit_frame(punch));
            self.frames = Some(FrameData {
                punch,
                startup,
                active: 1,
                recovery: total - startup - 1,
                total,
                result: Contact::Pending,
                advantage: None,
                contact: -1,
                attacker_free: -1,
                dummy_free: -1,
            });
        }
        self.was_punching = punching;
        let Some(fd) = &mut self.frames else { return };
        if fd.result == Contact::Pending {
            for event in &world.events {
                match event {
                    Event::Hit { seat, .. } if *seat == self.player => fd.result = Contact::Hit,
                    Event::Block { seat, .. } if *seat == self.dummy_seat => fd.result = Contact::Block,
                    _ => continue,
                }
                fd.contact = i64::from(world.frame);
            }
        }
        if fd.result == Contact::Pending && me.state.free() && !punching {
            fd.result = Contact::Whiff;
            return;
        }
        let frame = i64::from(world.frame);
        if fd.contact >= 0 && frame >= fd.contact {
            if fd.attacker_free < 0 && me.state.free() && frame > fd.contact {
                fd.attacker_free = frame;
            }
            if fd.dummy_free < 0 && dummy.state.free() && frame > fd.contact {
                fd.dummy_free = frame;
            }
            if fd.attacker_free >= 0 && fd.dummy_free >= 0 && fd.advantage.is_none() {
                fd.advantage = Some(fd.dummy_free - fd.attacker_free);
            }
        }
    }
}
