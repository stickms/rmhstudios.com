//! `net/protocol.ts`: the host's snapshots and a guest's inputs, as small numbers.

use kit::js::round;
use kit::json::{self, Raw};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Serialize, Serializer};

use crate::engine::Punch;
use crate::engine::fighter::{Input, State};
use crate::engine::world::{Event, Outcome, Phase, World};

const PUNCHES: [Punch; 4] = [Punch::Jab, Punch::Cross, Punch::Hook, Punch::Uppercut];
const STATES: [State; 7] =
    [State::Idle, State::Walking, State::Punching, State::Blocking, State::Hit, State::Stunned, State::KnockedOut];
const PHASES: [Phase; 4] = [Phase::Countdown, Phase::Fight, Phase::RoundEnd, Phase::Result];
const POS_Q: f64 = 100.0;
const ANG_Q: f64 = 1000.0;

/// `[moveX, moveZ, block, punch]`.
pub type WireInput = [i32; 4];

fn punch_number(punch: Option<Punch>) -> i32 {
    punch.map_or(0, |punch| punch as i32 + 1)
}

fn punch_of(number: f64) -> Option<Punch> {
    PUNCHES.into_iter().find(|punch| f64::from(punch_number(Some(*punch))) == number)
}

pub fn encode_input(cmd: &Input) -> WireInput {
    [round(cmd.move_x * 100.0), round(cmd.move_z * 100.0), i32::from(cmd.block), punch_number(cmd.punch)]
}

/// What another client sent: anything that is not there is nothing.
pub fn decode_input(wire: &[f64]) -> Input {
    let at = |i: usize| wire.get(i).copied().unwrap_or(0.0);
    // More than a full push either way is no faster: the step caps the length.
    let axis = |v: f64| if v.is_finite() { v / 100.0 } else { 0.0 };
    Input { move_x: axis(at(0)), move_z: axis(at(1)), block: at(2) == 1.0, punch: punch_of(at(3)) }
}

pub fn held_changed(a: &WireInput, b: &WireInput) -> bool {
    a[..3] != b[..3]
}

/// An event of a snapshot: a letter and what goes with it.
#[derive(Clone, Debug, PartialEq)]
pub enum WireEvent {
    Hit(i32, i32, i32, i32, i32, String, i32),
    Block(i32, i32, i32, i32),
    Ko(i32, i32, i32),
    Combo(i32, String),
    /// A letter this client does not know.
    Other,
}

impl Serialize for WireEvent {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut seq = to.serialize_seq(None)?;
        match self {
            Self::Hit(seat, target, x, y, z, color, power) => {
                seq.serialize_element("h")?;
                for n in [seat, target, x, y, z] {
                    seq.serialize_element(n)?;
                }
                seq.serialize_element(color)?;
                seq.serialize_element(power)?;
            }
            Self::Block(seat, x, y, z) => {
                seq.serialize_element("b")?;
                for n in [seat, x, y, z] {
                    seq.serialize_element(n)?;
                }
            }
            Self::Ko(seat, x, z) => {
                seq.serialize_element("k")?;
                for n in [seat, x, z] {
                    seq.serialize_element(n)?;
                }
            }
            Self::Combo(seat, text) => {
                seq.serialize_element("c")?;
                seq.serialize_element(seat)?;
                seq.serialize_element(text)?;
            }
            Self::Other => {}
        }
        seq.end()
    }
}

impl WireEvent {
    fn read(cells: &[Raw]) -> Self {
        let text = |i: usize| cells.get(i).and_then(|cell| json::read::<String>(&cell.0)).unwrap_or_default();
        let number = |i: usize| cells.get(i).and_then(|cell| json::read::<f64>(&cell.0)).unwrap_or(0.0) as i32;
        match text(0).as_str() {
            "h" => Self::Hit(number(1), number(2), number(3), number(4), number(5), text(6), number(7)),
            "b" => Self::Block(number(1), number(2), number(3), number(4)),
            "k" => Self::Ko(number(1), number(2), number(3)),
            "c" => Self::Combo(number(1), text(2)),
            _ => Self::Other,
        }
    }

    fn event(&self) -> Option<Event> {
        let seat = |n: i32| n.clamp(0, 255) as u8;
        let at = |n: i32| f64::from(n) / POS_Q;
        Some(match self {
            Self::Hit(s, target, x, y, z, color, power) => Event::Hit {
                seat: seat(*s),
                target_seat: seat(*target),
                x: at(*x),
                y: at(*y),
                z: at(*z),
                color: color.clone(),
                power: f64::from(*power),
            },
            Self::Block(s, x, y, z) => Event::Block { seat: seat(*s), x: at(*x), y: at(*y), z: at(*z) },
            Self::Ko(s, x, z) => Event::Ko { seat: seat(*s), x: at(*x), z: at(*z) },
            Self::Combo(s, text) => Event::Combo { seat: seat(*s), text: text.clone() },
            Self::Other => return None,
        })
    }
}

fn wire_event(event: &Event) -> WireEvent {
    let q = |v: f64| round(v * POS_Q);
    match event {
        Event::Hit { seat, target_seat, x, y, z, color, power } => {
            WireEvent::Hit((*seat).into(), (*target_seat).into(), q(*x), q(*y), q(*z), color.clone(), round(*power))
        }
        Event::Block { seat, x, y, z } => WireEvent::Block((*seat).into(), q(*x), q(*y), q(*z)),
        Event::Ko { seat, x, z } => WireEvent::Ko((*seat).into(), q(*x), q(*z)),
        Event::Combo { seat, text } => WireEvent::Combo((*seat).into(), text.clone()),
    }
}

/// The host's picture of the world, about twenty times a second. A row is `[seat, x, z, yaw, state, health, stamina,
/// alive, punch, punchFrame, stateFrame, hitFlash, roundWins]`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Snapshot {
    pub f: f64,
    pub ph: f64,
    pub cd: f64,
    pub rt: f64,
    pub rd: f64,
    pub sh: f64,
    pub ws: Option<f64>,
    pub ret: String,
    pub fs: Vec<Vec<f64>>,
    #[serde(serialize_with = "write_events", deserialize_with = "read_events")]
    pub ev: Vec<WireEvent>,
}

fn write_events<S: Serializer>(events: &[WireEvent], to: S) -> Result<S::Ok, S::Error> {
    events.serialize(to)
}

fn read_events<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<WireEvent>, D::Error> {
    Ok(Vec::<Vec<Raw>>::deserialize(from)?.iter().map(|cells| WireEvent::read(cells)).collect())
}

pub fn encode_snapshot(world: &World, events: &[Event]) -> Snapshot {
    let row = |fighter: &crate::engine::fighter::Fighter| {
        [
            fighter.seat.into(),
            round(fighter.x * POS_Q),
            round(fighter.z * POS_Q),
            round(fighter.yaw * ANG_Q),
            fighter.state as i32,
            round(fighter.health),
            round(fighter.stamina),
            i32::from(fighter.alive),
            punch_number(fighter.current_punch),
            fighter.punch_frame,
            fighter.state_frame,
            fighter.hit_flash,
            fighter.round_wins as i32,
        ]
        .map(f64::from)
        .to_vec()
    };
    Snapshot {
        f: world.frame.into(),
        ph: PHASES.iter().position(|phase| *phase == world.phase).unwrap_or(0) as f64,
        cd: world.countdown_value.into(),
        rt: world.round_time.into(),
        rd: world.round.into(),
        sh: round(world.screen_shake * 10.0).into(),
        ws: world.winner_seat.map(f64::from),
        ret: world.round_end_text.clone(),
        fs: world.fighters.iter().map(row).collect(),
        ev: events.iter().map(wire_event).collect(),
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetFighter {
    pub seat: u8,
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub state: State,
    pub health: f64,
    pub stamina: f64,
    pub alive: bool,
    pub punch: Option<Punch>,
    pub punch_frame: i32,
    pub state_frame: i32,
    pub hit_flash: i32,
    pub round_wins: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decoded {
    pub frame: f64,
    pub phase: Phase,
    pub countdown_value: i32,
    pub round_time: i32,
    pub round: u32,
    pub screen_shake: f64,
    pub winner_seat: Option<u8>,
    pub round_end_text: String,
    pub result: Option<Outcome>,
    pub fighters: Vec<NetFighter>,
    pub events: Vec<Event>,
}

pub fn decode_snapshot(s: &Snapshot) -> Decoded {
    let fighter = |row: &Vec<f64>| {
        let at = |i: usize| row.get(i).copied().unwrap_or(0.0);
        NetFighter {
            seat: at(0) as u8,
            x: at(1) / POS_Q,
            z: at(2) / POS_Q,
            yaw: at(3) / ANG_Q,
            state: STATES.get(at(4) as usize).copied().unwrap_or_default(),
            health: at(5),
            stamina: at(6),
            alive: at(7) == 1.0,
            punch: punch_of(at(8)),
            punch_frame: at(9) as i32,
            state_frame: at(10) as i32,
            hit_flash: at(11) as i32,
            round_wins: at(12) as u32,
        }
    };
    let phase = PHASES.get(s.ph as usize).copied().unwrap_or(Phase::Fight);
    let result = if s.ret == "K.O." { Outcome::Ko } else { Outcome::Decision };
    Decoded {
        frame: s.f,
        phase,
        countdown_value: s.cd as i32,
        round_time: s.rt as i32,
        round: s.rd as u32,
        screen_shake: s.sh / 10.0,
        winner_seat: s.ws.map(|seat| seat as u8),
        round_end_text: s.ret.clone(),
        result: (s.ph == 3.0).then_some(result),
        fighters: s.fs.iter().map(fighter).collect(),
        events: s.ev.iter().filter_map(WireEvent::event).collect(),
    }
}
