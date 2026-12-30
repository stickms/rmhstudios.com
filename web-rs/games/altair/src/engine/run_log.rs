//! `verify/run-log.ts`.

use kit::data::Text;
use serde::Serialize;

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
    /// The TypeScript's index-by-id and overflow (add fields as needed).
    pub overflow: bool,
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
    todo!()
}

impl RunRecorder {
    pub fn new(roster: Vec<LogPlayer>) -> Self {
        todo!()
    }
    pub fn input(&mut self, tick: u32, player_id: &str, qx: f64, qy: f64) {
        todo!()
    }
    pub fn pick(&mut self, tick: u32, player_id: &str, choice: usize) {
        todo!()
    }
    pub fn join(&mut self, tick: u32, init: LogPlayer) {
        todo!()
    }
    pub fn leave(&mut self, tick: u32, player_id: &str) {
        todo!()
    }
    pub fn to_log(&self, steps: u32, seed: u32, double_time: bool) -> RunLog {
        todo!()
    }
}

/// `checkRunLog`, from the JSON. Err is the TypeScript's reason.
pub fn check_run_log(raw: &str) -> Result<(RunLog, Vec<DecodedEvent>), &'static str> {
    todo!()
}
