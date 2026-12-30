//! `verify/run-log.ts`: the replayable record of a co-op run.

use kit::data::Text;
use kit::json;
use serde::{Deserialize, Serialize};

use super::data;
use super::dmath::jround;
use super::sim_version::sim_version;

pub const RUN_LOG_VERSION: f64 = 1.0;
pub const STEPS_PER_SECOND: u32 = 60;
pub const MAX_RUN_STEPS: u32 = 30 * 60 * STEPS_PER_SECOND;
pub const MAX_LOG_NUMBERS: usize = 1_200_000;
pub const MAX_LOG_PLAYERS: usize = 4;
pub const MAX_JOINS: usize = 16;
pub const EV_INPUT: f64 = 0.0;
pub const EV_PICK: f64 = 1.0;
pub const EV_JOIN: f64 = 2.0;
pub const EV_LEAVE: f64 = 3.0;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPlayer {
    pub id: String,
    pub class_id: Text,
    pub slot: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunLog {
    pub v: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sim: Option<f64>,
    pub seed: f64,
    pub double_time: bool,
    pub roster: Vec<LogPlayer>,
    pub joins: Vec<LogPlayer>,
    pub steps: f64,
    pub ev: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct RunRecorder {
    pub roster: Vec<LogPlayer>,
    pub joins: Vec<LogPlayer>,
    pub ev: Vec<f64>,
    pub next_index: usize,
    /// The log outgrew its cap: it must not be handed in.
    pub overflow: bool,
    pub index: Vec<(String, usize)>,
    pub last_tick: u32,
    /// By player index, packed.
    pub last_input: Vec<(usize, f64)>,
}

#[derive(Clone, Copy, Debug)]
pub enum DecodedEventKind {
    Input { player: usize, dx: f64, dy: f64 },
    Pick { player: usize, choice: usize },
    Join { join: usize },
    Leave { player: usize },
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedEvent {
    pub tick: u32,
    pub kind: DecodedEventKind,
}

pub fn quantise_intent(v: f64) -> f64 {
    jround(v * 100.0).clamp(-100.0, 100.0) + 0.0
}

impl RunRecorder {
    pub fn new(roster: Vec<LogPlayer>) -> Self {
        let mut recorder = Self { next_index: roster.len(), ..Self::default() };
        for (i, player) in roster.iter().enumerate() {
            recorder.name(&player.id, i);
        }
        recorder.roster = roster;
        recorder
    }

    fn name(&mut self, id: &str, at: usize) {
        match self.index.iter_mut().find(|(had, _)| had == id) {
            Some(slot) => slot.1 = at,
            None => self.index.push((id.to_string(), at)),
        }
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.index.iter().find(|(had, _)| had == id).map(|(_, at)| *at)
    }

    fn push(&mut self, tick: u32, rest: &[f64]) {
        if self.overflow {
            return;
        }
        if self.ev.len() + rest.len() + 1 > MAX_LOG_NUMBERS {
            self.overflow = true;
            return;
        }
        self.ev.push(f64::from(tick) - f64::from(self.last_tick));
        self.ev.extend_from_slice(rest);
        self.last_tick = tick;
    }

    /// An accepted intent, already quantised. Repeats are not logged.
    pub fn input(&mut self, tick: u32, player_id: &str, qx: f64, qy: f64) {
        let Some(p) = self.find(player_id) else { return };
        let packed = qx * 1000.0 + qy;
        match self.last_input.iter_mut().find(|(had, _)| *had == p) {
            Some(slot) if slot.1 == packed => return,
            Some(slot) => slot.1 = packed,
            // A new player's input is (0, 0).
            None if qx == 0.0 && qy == 0.0 => return,
            None => self.last_input.push((p, packed)),
        }
        self.push(tick, &[EV_INPUT, p as f64, qx, qy]);
    }

    pub fn pick(&mut self, tick: u32, player_id: &str, choice: usize) {
        let Some(p) = self.find(player_id) else { return };
        self.push(tick, &[EV_PICK, p as f64, choice as f64]);
    }

    pub fn join(&mut self, tick: u32, init: LogPlayer) {
        if self.joins.len() >= MAX_JOINS {
            self.overflow = true;
            return;
        }
        let join = self.joins.len();
        self.name(&init.id, self.next_index);
        self.next_index += 1;
        self.joins.push(init);
        self.push(tick, &[EV_JOIN, join as f64]);
    }

    pub fn leave(&mut self, tick: u32, player_id: &str) {
        let Some(p) = self.find(player_id) else { return };
        self.index.retain(|(had, _)| had != player_id);
        self.last_input.retain(|(had, _)| *had != p);
        self.push(tick, &[EV_LEAVE, p as f64]);
    }

    pub fn to_log(&self, steps: u32, seed: u32, double_time: bool) -> RunLog {
        RunLog {
            v: RUN_LOG_VERSION,
            sim: Some(sim_version()),
            seed: f64::from(seed),
            double_time,
            roster: self.roster.clone(),
            joins: self.joins.clone(),
            steps: f64::from(steps),
            ev: self.ev.clone(),
        }
    }
}

// ---- Checking ------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerText {
    id: String,
    class_id: String,
    slot: f64,
}

/// The fields as they were sent, each read by itself so that the reason is the TypeScript's.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct LogText {
    v: Option<json::Raw>,
    sim: Option<json::Raw>,
    seed: Option<json::Raw>,
    double_time: Option<json::Raw>,
    roster: Option<json::Raw>,
    joins: Option<json::Raw>,
    steps: Option<json::Raw>,
    ev: Option<json::Raw>,
}

fn read<T: serde::de::DeserializeOwned>(raw: &Option<json::Raw>) -> Option<T> {
    raw.as_ref().and_then(|raw| json::read(&raw.0))
}

fn int(raw: &Option<json::Raw>) -> Option<f64> {
    read::<f64>(raw).filter(|v| v.fract() == 0.0)
}

fn players(raw: &Option<json::Raw>, at_most: usize) -> Option<Vec<LogPlayer>> {
    let all: Vec<PlayerText> = read(raw)?;
    let short = |s: &str| !s.is_empty() && s.encode_utf16().count() <= 64;
    if all.len() > at_most {
        return None;
    }
    all.into_iter()
        .map(|p| {
            if !(short(&p.id) && short(&p.class_id) && p.slot.fract() == 0.0 && (0.0..=3.0).contains(&p.slot)) {
                return None;
            }
            // A class no table has stays as it came.
            let class_id = data::intern(&p.class_id).unwrap_or_else(|| Text(p.class_id.leak()));
            Some(LogPlayer { id: p.id, class_id, slot: p.slot })
        })
        .collect()
}

/// `checkRunLog`, from the JSON. Err is the TypeScript's reason.
pub fn check_run_log(raw: &str) -> Result<(RunLog, Vec<DecodedEvent>), &'static str> {
    let log: LogText = json::read(raw).ok_or("log is not an object")?;
    if read::<f64>(&log.v) != Some(RUN_LOG_VERSION) {
        return Err("unsupported log version");
    }
    let sim = match &log.sim {
        Some(_) => Some(int(&log.sim).filter(|v| (1.0..=1_000_000.0).contains(v)).ok_or("bad sim version")?),
        None => None,
    };
    let seed = int(&log.seed).filter(|v| *v >= 0.0 && *v < 4_294_967_296.0).ok_or("bad seed")?;
    let double_time: bool = read(&log.double_time).ok_or("bad doubleTime")?;
    let steps = int(&log.steps)
        .filter(|v| *v >= 1.0 && *v <= f64::from(MAX_RUN_STEPS))
        .ok_or("run length out of bounds")?;
    let roster = players(&log.roster, MAX_LOG_PLAYERS).filter(|r| !r.is_empty()).ok_or("bad roster")?;
    let joins = players(&log.joins, MAX_JOINS).ok_or("bad joins")?;
    let items: Vec<json::Raw> =
        read::<Vec<json::Raw>>(&log.ev).filter(|ev| ev.len() <= MAX_LOG_NUMBERS).ok_or("event log too long")?;
    let ev: Vec<Option<f64>> = items.iter().map(|raw| json::read::<f64>(&raw.0)).collect();
    let int = |i: usize| ev.get(i).copied().flatten().filter(|v| v.fract() == 0.0);

    let total = roster.len() + joins.len();
    let mut joined: Vec<usize> = Vec::new();
    let mut present: Vec<usize> = (0..roster.len()).collect();
    let mut events = Vec::new();
    let mut tick = 0.0;
    let mut i = 0;
    while i < ev.len() {
        let (Some(dt), Some(kind)) = (int(i).filter(|v| *v >= 0.0), int(i + 1)) else { return Err("malformed event") };
        tick += dt;
        if tick > steps {
            return Err("event after the end of the run");
        }
        let player = |v: Option<f64>| v.filter(|p| *p >= 0.0 && *p < total as f64).map(|p| p as usize);
        let (kind, length) = if kind == EV_INPUT {
            let (Some(p), Some(dx), Some(dy)) = (player(int(i + 2)), int(i + 3), int(i + 4)) else {
                return Err("bad input event");
            };
            if dx.abs() > 100.0 || dy.abs() > 100.0 || dx * dx + dy * dy > 10_200.0 {
                return Err("input outside the unit circle");
            }
            (DecodedEventKind::Input { player: p, dx: dx + 0.0, dy: dy + 0.0 }, 5)
        } else if kind == EV_PICK {
            let (Some(p), Some(choice)) = (player(int(i + 2)), int(i + 3).filter(|c| (0.0..=7.0).contains(c))) else {
                return Err("bad pick event");
            };
            (DecodedEventKind::Pick { player: p, choice: choice as usize }, 4)
        } else if kind == EV_JOIN {
            let join = int(i + 2)
                .filter(|j| *j >= 0.0 && *j < joins.len() as f64)
                .map(|j| j as usize)
                .filter(|j| !joined.contains(j))
                .ok_or("bad join event")?;
            if present.len() >= MAX_LOG_PLAYERS {
                return Err("too many players");
            }
            joined.push(join);
            present.push(roster.len() + join);
            (DecodedEventKind::Join { join }, 3)
        } else if kind == EV_LEAVE {
            let p = player(int(i + 2)).filter(|p| present.contains(p)).ok_or("bad leave event")?;
            present.retain(|had| *had != p);
            (DecodedEventKind::Leave { player: p }, 3)
        } else {
            return Err("unknown event type");
        };
        events.push(DecodedEvent { tick: tick as u32, kind });
        i += length;
    }
    if i != ev.len() {
        return Err("truncated event");
    }
    if joined.len() != joins.len() {
        return Err("announced join missing");
    }
    let ev = ev.into_iter().map(|v| v.unwrap_or(0.0)).collect();
    Ok((RunLog { v: RUN_LOG_VERSION, sim, seed, double_time, roster, joins, steps, ev }, events))
}
