//! `setup/votes.ts`: the casual setup votes, a pure machine, and which steps a lobby runs.

use serde::{Deserialize, Serialize};

use crate::mp::rng::{Rng, rng_seed};
use crate::mp::rulesets::{casual_vote_rulesets, trap_vote_rulesets};
use crate::mp::types::{Id, LobbyKind, QueueMode, SetupKind, SetupOption, SetupPhase, SetupView};
use crate::mp::value::Record;

pub const DEFAULT_WINDOW_MS: f64 = 15_000.0;
pub const MIN_WINDOW_MS: f64 = 5_000.0;
pub const MAX_WINDOW_MS: f64 = 120_000.0;
pub const ROLL_MS: f64 = 1_200.0;
pub const ROLL_HZ: f64 = 12.0;
pub const REVEAL_MS: f64 = 3_000.0;

pub const TRAP_OPTIONS: [&str; 2] = ["traps_on", "traps_off"];
pub const RANDOM_VOTE: &str = "random";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteState {
    pub step_id: String,
    /// `ruleset_vote` or `trap_vote`.
    pub kind: SetupKind,
    pub options: Vec<String>,
    pub voters: Vec<Id>,
    pub connected: Vec<Id>,
    /// Voter to option, hidden until the vote closes.
    pub votes: Record<String>,
    pub phase: SetupPhase,
    pub opened_at: f64,
    pub deadline: f64,
    pub closed_at: Option<f64>,
    pub result: Option<String>,
    pub rng_state: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum VoteInput {
    Cast { at: f64, from: Id, option: String },
    Presence { at: f64, connected: Vec<Id> },
    Tick { at: f64 },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteStep {
    pub state: VoteState,
    pub view: SetupView,
    pub wake_at: Option<f64>,
    /// Once the vote is `done`.
    pub result: Option<String>,
}

pub fn clamp_window(ms: Option<f64>) -> f64 {
    let v = ms.filter(|v| v.is_finite()).unwrap_or(DEFAULT_WINDOW_MS);
    (v + 0.5).floor().min(MAX_WINDOW_MS).max(MIN_WINDOW_MS)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteOpen {
    pub step_id: String,
    pub kind: SetupKind,
    pub options: Vec<String>,
    pub voters: Vec<Id>,
    #[serde(default)]
    pub connected: Option<Vec<Id>>,
    pub at: f64,
    #[serde(default)]
    pub window_ms: Option<f64>,
    /// A raw seed from the host driver.
    pub rng_state: i64,
}

pub fn open_vote(o: &VoteOpen) -> VoteState {
    let connected = o.connected.as_ref().unwrap_or(&o.voters);
    VoteState {
        step_id: o.step_id.clone(),
        kind: o.kind,
        options: o.options.clone(),
        voters: o.voters.clone(),
        connected: connected.iter().filter(|id| o.voters.contains(id)).cloned().collect(),
        votes: Record::new(),
        phase: SetupPhase::Voting,
        opened_at: o.at,
        deadline: o.at + clamp_window(o.window_ms),
        closed_at: None,
        result: None,
        rng_state: rng_seed(o.rng_state).into(),
    }
}

/// Each option's count, in the options' order.
pub fn vote_counts(options: &[String], votes: &Record<String>) -> Record<u64> {
    let mut counts: Record<u64> = Record::new();
    for o in options {
        counts.insert(o.clone(), 0);
    }
    for v in votes.values() {
        if let Some(n) = counts.get_mut(v) {
            *n += 1;
        }
    }
    counts
}

/// The lottery chance of each option.
pub fn vote_chances(options: &[String], votes: &Record<String>) -> Record<f64> {
    let counts = vote_counts(options, votes);
    let total: u64 = counts.values().sum();
    let mut out = Record::new();
    for o in options {
        let chance = if total == 0 {
            1.0 / options.len() as f64
        } else {
            counts.get(o).copied().unwrap_or(0) as f64 / total as f64
        };
        out.insert(o.clone(), chance);
    }
    out
}

/// Uniform over the tickets, or over the options when there are none.
pub fn roll_vote(options: &[String], votes: &Record<String>, rng: &mut Rng) -> Option<String> {
    if options.is_empty() {
        return None;
    }
    // In option order, so the draw does not depend on the voters' order.
    let mut tickets: Vec<&String> = Vec::new();
    for (i, o) in options.iter().enumerate() {
        if options.iter().position(|p| p == o) == Some(i) {
            tickets.extend(votes.values().filter(|v| *v == o));
        }
    }
    if tickets.is_empty() { rng.pick(options).cloned() } else { rng.pick(&tickets).map(|t| (*t).clone()) }
}

fn close(s: &mut VoteState, at: f64) {
    let mut rng = Rng::new(s.rng_state);
    s.result = roll_vote(&s.options, &s.votes, &mut rng);
    s.rng_state = rng.state().into();
    s.phase = SetupPhase::Rolling;
    s.closed_at = Some(at);
}

fn advance(s: &mut VoteState, at: f64) {
    if s.phase == SetupPhase::Voting && (at >= s.deadline || s.connected.iter().all(|id| s.votes.contains_key(id))) {
        close(s, at.min(s.deadline));
    }
    let Some(closed_at) = s.closed_at else { return };
    if s.phase == SetupPhase::Rolling && at >= closed_at + ROLL_MS {
        s.phase = SetupPhase::Reveal;
    }
    if s.phase == SetupPhase::Reveal && at >= closed_at + ROLL_MS + REVEAL_MS {
        s.phase = SetupPhase::Done;
    }
}

fn phase_end(s: &VoteState) -> Option<f64> {
    if s.phase == SetupPhase::Voting {
        return Some(s.deadline);
    }
    let closed_at = s.closed_at?;
    match s.phase {
        SetupPhase::Rolling => Some(closed_at + ROLL_MS),
        SetupPhase::Reveal => Some(closed_at + ROLL_MS + REVEAL_MS),
        _ => None,
    }
}

pub fn vote_view(s: &VoteState, at: f64) -> SetupView {
    let closed = s.phase != SetupPhase::Voting;
    let counts = vote_counts(&s.options, &s.votes);
    let chances = vote_chances(&s.options, &s.votes);
    let options = s.options.iter().map(|id| SetupOption {
        id: id.clone(),
        count: closed.then(|| counts.get(id).copied().unwrap_or(0)),
        chance: closed.then(|| chances.get(id).copied().unwrap_or(0.0)),
    });
    SetupView {
        step_id: s.step_id.clone(),
        kind: s.kind,
        phase: s.phase,
        ms_left: phase_end(s).map_or(0, |end| (end - at + 0.5).floor().max(0.0) as u64),
        options: options.collect(),
        voted: s.connected.iter().filter(|id| s.votes.contains_key(id)).count() as u64,
        voters: s.connected.len() as u64,
        result: if closed { s.result.clone() } else { None },
        draft: None,
    }
}

/// The option on screen at `at` during the roll; it lands on the result.
pub fn roll_frame(s: &VoteState, at: f64) -> Option<String> {
    let (closed_at, result) = (s.closed_at?, s.result.as_ref()?);
    if s.phase == SetupPhase::Voting {
        return None;
    }
    let elapsed = at - closed_at;
    if elapsed >= ROLL_MS {
        return Some(result.clone());
    }
    let len = s.options.len() as i64;
    if len == 0 {
        return None;
    }
    let frames = (ROLL_MS / 1000.0 * ROLL_HZ + 0.5).floor();
    let frame = (elapsed / ROLL_MS * frames).floor().max(0.0);
    let result_idx = s.options.iter().position(|o| o == result).map_or(-1, |i| i as i64);
    let idx = (result_idx - (frames as i64 - 1 - frame as i64)).rem_euclid(len);
    s.options.get(idx as usize).cloned()
}

pub fn vote_step(state: &VoteState, input: &VoteInput) -> VoteStep {
    let mut s = state.clone();
    let at = match input {
        VoteInput::Cast { at, from, option } => {
            if s.phase == SetupPhase::Voting
                && s.voters.contains(from)
                && !s.votes.contains_key(from)
                && *at < s.deadline
            {
                let option = if option == RANDOM_VOTE {
                    let mut rng = Rng::new(s.rng_state);
                    let drawn = rng.pick(&s.options).cloned();
                    s.rng_state = rng.state().into();
                    drawn
                } else {
                    Some(option.clone())
                };
                if let Some(option) = option.filter(|o| s.options.contains(o)) {
                    s.votes.insert(from.clone(), option);
                }
            }
            *at
        }
        VoteInput::Presence { at, connected } => {
            s.connected = s.voters.iter().filter(|id| connected.contains(id)).cloned().collect();
            *at
        }
        VoteInput::Tick { at } => *at,
    };
    advance(&mut s, at);
    let view = vote_view(&s, at);
    let wake_at = phase_end(&s);
    let result = if s.phase == SetupPhase::Done { s.result.clone() } else { None };
    VoteStep { state: s, view, wake_at, result }
}

/// Votes and the draft run only in casual lobbies; Small World skips the votes.
pub fn setup_plan(kind: LobbyKind, queue_mode: QueueMode) -> Vec<SetupKind> {
    if kind != LobbyKind::Casual {
        return Vec::new();
    }
    let mut steps = Vec::new();
    if queue_mode != QueueMode::PvpSmallworld {
        steps.extend([SetupKind::RulesetVote, SetupKind::TrapVote]);
    }
    steps.push(SetupKind::Draft);
    steps
}

pub fn ruleset_vote_options() -> Vec<String> {
    casual_vote_rulesets().iter().map(|r| r.0.to_owned()).collect()
}

/// Is the trap vote offered after this ruleset rolled?
pub fn trap_vote_applies(ruleset: &str) -> bool {
    trap_vote_rulesets().iter().any(|r| r.0 == ruleset)
}
