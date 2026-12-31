//! `setup/draft.ts`: the deck and stake draft, a pure machine.

use kit::data::Text;
use serde::{Deserialize, Serialize};

use crate::mp::rng::Rng;
use crate::mp::rulesets::RULES;
use crate::mp::types::{DraftAction, DraftTile, DraftView, Id, SetupKind, SetupPhase, SetupView, TileState};

pub const TURN_MS: f64 = 30_000.0;
pub const POOL_SIZE: usize = 9;
pub const MAX_STAKE: f64 = 8.0;

pub fn vanilla_decks() -> &'static [Text] {
    RULES.vanilla_decks.0
}

pub fn mp_decks() -> &'static [Text] {
    RULES.mp_decks.0
}

/// MP decks join the candidates only on Expanded or Small World.
pub fn draft_candidates(ruleset: &str) -> Vec<String> {
    let mp = ruleset == "ruleset_mp_expanded" || ruleset == "ruleset_mp_smallworld";
    let more: &[Text] = if mp { mp_decks() } else { &[] };
    vanilla_decks().iter().chain(more).map(|d| d.0.to_owned()).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftTurn {
    pub actor: Id,
    pub action: DraftAction,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftPick {
    pub deck: String,
    pub stake: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftState {
    pub step_id: String,
    pub players: Vec<Id>,
    pub tiles: Vec<DraftTile>,
    pub turns: Vec<DraftTurn>,
    pub turn_idx: usize,
    pub done_in_turn: u64,
    pub turn_started_at: f64,
    /// `voting` or `done`.
    pub phase: SetupPhase,
    pub result: Option<DraftPick>,
    pub rng_state: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum DraftInput {
    Choose { at: f64, from: Id, key: String },
    Tick { at: f64 },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftStep {
    pub state: DraftState,
    pub view: SetupView,
    pub wake_at: Option<f64>,
    pub result: Option<DraftPick>,
}

pub fn draft_schedule(players: &[Id], pool_size: usize, rng: &mut Rng) -> Vec<DraftTurn> {
    if players.is_empty() || pool_size <= 1 {
        return Vec::new();
    }
    let turn = |actor: &Id, action, count| DraftTurn { actor: actor.clone(), action, count };
    if let [first, second] = players
        && pool_size == POOL_SIZE
    {
        let (a, b) = if rng.int(2) == 1 { (second, first) } else { (first, second) };
        return vec![
            turn(a, DraftAction::Ban, 1),
            turn(b, DraftAction::Ban, 3),
            turn(a, DraftAction::Ban, 3),
            turn(b, DraftAction::Pick, 1),
        ];
    }
    players.iter().cycle().take(pool_size - 1).map(|p| turn(p, DraftAction::Ban, 1)).collect()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftOpen {
    pub step_id: String,
    pub players: Vec<Id>,
    pub candidates: Vec<String>,
    pub at: f64,
    /// A raw seed from the host driver.
    pub rng_state: i64,
    #[serde(default)]
    pub max_stake: Option<f64>,
}

pub fn open_draft(o: &DraftOpen) -> DraftState {
    let mut rng = Rng::from_seed(o.rng_state);
    let max_stake = o.max_stake.unwrap_or(MAX_STAKE).floor().clamp(1.0, MAX_STAKE) as i64;
    let mut unique: Vec<&String> = Vec::new();
    for c in &o.candidates {
        if !unique.contains(&c) {
            unique.push(c);
        }
    }
    let tiles: Vec<DraftTile> = rng
        .shuffle(&unique)
        .into_iter()
        .take(POOL_SIZE)
        .map(|deck| DraftTile { deck: deck.clone(), stake: rng.range(1, max_stake) as u32, state: TileState::Open })
        .collect();
    let turns = draft_schedule(&o.players, tiles.len(), &mut rng);
    let mut s = DraftState {
        step_id: o.step_id.clone(),
        players: o.players.clone(),
        tiles,
        turns,
        turn_idx: 0,
        done_in_turn: 0,
        turn_started_at: o.at,
        phase: SetupPhase::Voting,
        result: None,
        rng_state: rng.state().into(),
    };
    settle(&mut s);
    s
}

fn open(s: &DraftState) -> Vec<usize> {
    (0..s.tiles.len()).filter(|i| s.tiles[*i].state == TileState::Open).collect()
}

/// Done when the schedule is used up: the last open tile, or the picked one.
fn settle(s: &mut DraftState) {
    if s.phase == SetupPhase::Done {
        return;
    }
    let picked = s.tiles.iter().position(|t| t.state == TileState::Picked);
    let rest = open(s);
    if picked.is_some() || s.turn_idx >= s.turns.len() || rest.len() <= 1 {
        let tile = picked.or_else(|| rest.first().copied());
        if let Some(i) = tile {
            s.tiles[i].state = TileState::Picked;
        }
        s.phase = SetupPhase::Done;
        s.result = tile.map(|i| DraftPick { deck: s.tiles[i].deck.clone(), stake: s.tiles[i].stake });
    }
}

fn apply(s: &mut DraftState, tile: usize, at: f64) {
    let Some(turn) = s.turns.get(s.turn_idx) else { return };
    let (action, count) = (turn.action, turn.count);
    s.tiles[tile].state = if action == DraftAction::Pick { TileState::Picked } else { TileState::Banned };
    s.done_in_turn += 1;
    if s.done_in_turn >= count {
        s.turn_idx += 1;
        s.done_in_turn = 0;
        s.turn_started_at = at;
    }
    settle(s);
}

pub fn draft_view(s: &DraftState, at: f64) -> SetupView {
    let turn = if s.phase == SetupPhase::Voting { s.turns.get(s.turn_idx) } else { None };
    SetupView {
        step_id: s.step_id.clone(),
        kind: SetupKind::Draft,
        phase: s.phase,
        ms_left: turn.map_or(0, |_| (s.turn_started_at + TURN_MS - at + 0.5).floor().max(0.0) as u64),
        options: Vec::new(),
        voted: 0,
        voters: s.players.len() as u64,
        result: s.result.as_ref().map(|r| r.deck.clone()),
        draft: Some(DraftView {
            tiles: s.tiles.clone(),
            actor: turn.map(|t| t.actor.clone()),
            action: turn.map_or(DraftAction::Pick, |t| t.action),
            remaining: turn.map_or(0, |t| t.count.saturating_sub(s.done_in_turn)),
        }),
    }
}

pub fn draft_step(state: &DraftState, input: &DraftInput) -> DraftStep {
    let mut s = state.clone();
    let at = match input {
        DraftInput::Choose { at, .. } | DraftInput::Tick { at } => *at,
    };
    // Timeouts first: every turn whose deadline passed is completed at random.
    while s.phase == SetupPhase::Voting && at >= s.turn_started_at + TURN_MS {
        let deadline = s.turn_started_at + TURN_MS;
        let idx = s.turn_idx;
        let mut rng = Rng::new(s.rng_state);
        let mut made = false;
        while s.phase == SetupPhase::Voting && s.turn_idx == idx {
            let Some(tile) = rng.pick(&open(&s)).copied() else { break };
            apply(&mut s, tile, deadline);
            made = true;
        }
        s.rng_state = rng.state().into();
        if !made {
            break;
        }
    }
    if let DraftInput::Choose { from, key, .. } = input
        && s.phase == SetupPhase::Voting
    {
        let tile = s.tiles.iter().position(|t| t.deck == *key && t.state == TileState::Open);
        if let (Some(turn), Some(tile)) = (s.turns.get(s.turn_idx), tile)
            && turn.actor == *from
        {
            apply(&mut s, tile, at);
        }
    }
    let view = draft_view(&s, at);
    let wake_at = (s.phase == SetupPhase::Voting).then_some(s.turn_started_at + TURN_MS);
    let result = s.result.clone();
    DraftStep { state: s, view, wake_at, result }
}
