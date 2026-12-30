//! `referee/referee.ts`: `ref_step(state, input)` gives the next state, what to send, the checkpoint and when to wake.
//! The rules and their reasons are written there.

use kit::json;
use serde::{Deserialize, Serialize};

use super::manhunt::{assign_manhunt_roles, manhunt_round, manhunt_target};
use super::pairing::{PairingInput, compute_pairing};
use super::pending::{
    BlindResult, Death2p, Decision, OtherSide, TeamDecision, blind_key_ante, blind_key_slot, decide_2p_death,
    decide_team_pending,
};
use super::places::{PlaceInfo, compute_places};
use super::royale::{Scored, royale_losers, royale_targets};
use super::score::{compare_scores, max_score, parse_score, sum_scores};
use super::teams::{assign_teams, other_team, team_card_targets};
use crate::mp::rng::{Rng, hash_string, random_seed_string, rng_seed};
use crate::mp::types::{
    BlindSlot, GameEvent, Id, Pairing, PendingDeath, RefCheckpoint, RefInput, RefMsg, RefOutput, RefPlayer, RefPresence, RefStep,
    StartedMatch, Team, TeamAB, TeamLives, TeamPending, TeamScores, VoteKind, Votes,
};
use crate::mp::value::Record;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RefState {
    #[serde(rename = "match")]
    pub match_: StartedMatch,
    pub cp: RefCheckpoint,
    /// Not checkpointed: a restore takes it from who is present.
    pub away: Vec<Id>,
    /// Made by [`ref_create`] with teams and not stepped yet. TypeScript then has each player's `team` out of place, so
    /// the next step counts as a change whatever it does.
    #[serde(skip)]
    unordered: bool,
}

/// `win` is sent again this long after the first time.
pub const WIN_RESEND_MS: [f64; 2] = [3_000.0, 8_000.0];
/// A vote ends this long after the last one cast.
pub const VOTE_EXPIRY_MS: f64 = 60_000.0;
/// The seed-change vote is open this long after the start.
pub const SEED_VOTE_WINDOW_MS: f64 = 300_000.0;
pub const SPEEDRUN_WINDOW_MS: f64 = 30_000.0;
/// The Runner wins on reaching this ante.
pub const RUNNER_WIN_ANTE: u64 = 9;
pub const DEFAULT_HANDS: u32 = 4;
pub const MAX_LIVES: u32 = 100;

const ALL: &str = "*";

fn fresh_player(lives: u32, team: Option<Team>) -> RefPlayer {
    RefPlayer {
        score: "0".into(),
        highest: "0".into(),
        hands: DEFAULT_HANDS,
        lives,
        skips: 0,
        ante: 0,
        furthest: 0,
        played: 0,
        ready: 0,
        first: 0,
        blocker: 0,
        team,
        failed_blind: None,
        forfeited: 0,
        ready_at: None,
        starting_hands: DEFAULT_HANDS,
    }
}

fn fresh_checkpoint(started: &StartedMatch, at: f64, seed: i64, seq: u64) -> RefCheckpoint {
    let o = &started.options;
    let mut players = Record::new();
    let mut team_lives = TeamLives::default();
    if started.shape.manhunt {
        let roles = assign_manhunt_roles(&started.roster);
        for r in &started.roster {
            let role = roles.get(&r.id).copied();
            let lives = if role == Some(Team::Runner) { 1 } else { o.manhunt_hunter_lives };
            players.insert(r.id.clone(), fresh_player(lives, role));
        }
    } else if started.shape.team_based {
        let teams = assign_teams(&started.roster);
        for r in &started.roster {
            let team = teams.get(&r.id).map(|t| t.team());
            players.insert(r.id.clone(), fresh_player(o.starting_lives, team));
        }
        team_lives = TeamLives { a: Some(o.starting_lives), b: Some(o.starting_lives) };
    } else {
        for r in &started.roster {
            players.insert(r.id.clone(), fresh_player(o.starting_lives, None));
        }
    }
    RefCheckpoint {
        v: 1,
        run_id: started.run_id.clone(),
        seq,
        players,
        pairing: Record::new(),
        pairing_ante: 0,
        used_pairs: Vec::new(),
        last_bye: None,
        team_lives,
        team_card_targets: Record::new(),
        eliminated: Vec::new(),
        pending: Vec::new(),
        team_pending: None,
        blind_results: Record::new(),
        votes: Votes::default(),
        last_outcome: None,
        win_sent_at: Vec::new(),
        rng_state: rng_seed(seed).into(),
        started_at: at,
    }
}

/// An idle referee for `match`: the base for a takeover's `restore`.
pub fn ref_create(started: &StartedMatch) -> RefState {
    let cp = fresh_checkpoint(started, started.started_at, 1, 0);
    let unordered = cp.players.values().any(|p| p.team.is_some());
    RefState { match_: started.clone(), cp, away: Vec::new(), unordered }
}

/// A state from a checkpoint and who is present.
pub fn ref_from_checkpoint(started: &StartedMatch, checkpoint: &RefCheckpoint, present: &[Id]) -> RefState {
    let away = started.roster.iter().filter(|r| !present.contains(&r.id)).map(|r| r.id.clone()).collect();
    let mut s = RefState { match_: started.clone(), cp: checkpoint.clone(), away, unordered: false };
    normalize(&mut s);
    s
}

/// What a new host saw of a match it has no checkpoint for.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RebuildInfo {
    pub at: f64,
    pub rng_seed: i64,
    pub lives: Record<u32>,
    pub team_lives: Option<TeamLives>,
    pub blind_results: Option<Record<Record<BlindResult>>>,
    pub pending: Option<Vec<PendingDeath>>,
    pub team_pending: Option<TeamPending>,
    pub ante: Record<u64>,
    pub forfeited: Option<Vec<Id>>,
    pub eliminated: Option<Vec<Id>>,
    /// The pairing and its ante.
    #[serde(deserialize_with = "pairing_and_ante")]
    pub pairing: Option<(Pairing, u64)>,
}

/// `{ pairing, ante }`.
fn pairing_and_ante<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<(Pairing, u64)>, D::Error> {
    #[derive(Deserialize)]
    struct Both {
        pairing: Pairing,
        ante: u64,
    }
    Ok(Option::<Both>::deserialize(from)?.map(|b| (b.pairing, b.ante)))
}

/// A best-effort checkpoint, to `restore` from.
pub fn ref_rebuild(started: &StartedMatch, info: RebuildInfo) -> RefCheckpoint {
    let mut cp = fresh_checkpoint(started, info.at, info.rng_seed, 0);
    for (id, p) in cp.players.iter_mut() {
        if let Some(lives) = info.lives.get(id) {
            p.lives = MAX_LIVES.min(*lives);
        }
        if let Some(ante) = info.ante.get(id) {
            p.ante = *ante;
        }
        if info.forfeited.as_ref().is_some_and(|f| f.contains(id)) {
            p.forfeited = 1;
            p.hands = 0;
        }
    }
    if let Some(lives) = &info.team_lives
        && started.shape.team_based
    {
        cp.team_lives.a = lives.a.map(|n| MAX_LIVES.min(n)).or(cp.team_lives.a);
        cp.team_lives.b = lives.b.map(|n| MAX_LIVES.min(n)).or(cp.team_lives.b);
        let pool = cp.team_lives.clone();
        for p in cp.players.values_mut() {
            if let Some(lives) = p.team.and_then(Team::ab).and_then(|t| pool_of(&pool, t)) {
                p.lives = lives;
            }
        }
    }
    if let Some(results) = info.blind_results {
        cp.blind_results = results;
    }
    if let Some(mut pending) = info.pending {
        pending.retain(|d| cp.players.contains_key(&d.player_id));
        cp.pending = pending;
    }
    cp.team_pending = info.team_pending;
    if let Some(mut eliminated) = info.eliminated {
        eliminated.retain(|id| cp.players.contains_key(id));
        cp.eliminated = eliminated;
    }
    let mut state = RefState { match_: started.clone(), cp, away: Vec::new(), unordered: false };
    let mut ctx = Ctx::new(&mut state, info.at);
    if let Some((pairing, ante)) = info.pairing {
        ctx.s.cp.pairing = pairing;
        ctx.s.cp.pairing_ante = ante;
    } else {
        let ante = ctx.alive_ids().iter().map(|id| ctx.p(id).map_or(0, |p| p.ante)).fold(1, u64::max);
        ctx.compute_targets(ante, false);
    }
    ctx.s.cp.rng_state = ctx.rng.state().into();
    state.cp
}

fn pool_of(lives: &TeamLives, t: TeamAB) -> Option<u32> {
    match t {
        TeamAB::A => lives.a,
        TeamAB::B => lives.b,
    }
}

struct Ctx<'a> {
    s: &'a mut RefState,
    at: f64,
    out: Vec<RefOutput>,
    rng: Rng,
    /// Whose PvP-timer hand loss this step is.
    timer_loss_by: Option<Id>,
    /// TypeScript would have thrown: only a checkpoint no referee wrote does that.
    failed: bool,
}

struct Places<'c, 'a>(&'c Ctx<'a>);

impl PlaceInfo for Places<'_, '_> {
    fn alive_and_present(&self, id: &str) -> bool {
        self.0.alive(id)
    }
    fn left(&self, id: &str) -> bool {
        self.0.p(id).is_some_and(|p| p.forfeited == 1)
    }
    fn result(&self, id: &str, blind_key: &str) -> Option<BlindResult> {
        self.0.result_of(id, blind_key)
    }
}

impl<'a> Ctx<'a> {
    fn new(s: &'a mut RefState, at: f64) -> Self {
        let rng = Rng::new(s.cp.rng_state);
        Self { s, at, out: Vec::new(), rng, timer_loss_by: None, failed: false }
    }

    fn order(&self) -> Vec<Id> {
        let roster = self.s.match_.roster.iter().map(|r| &r.id);
        roster.filter(|id| self.s.cp.players.contains_key(id)).cloned().collect()
    }
    fn practice(&self) -> bool {
        self.s.match_.shape.practice == Some(true)
    }
    fn manhunt(&self) -> bool {
        !self.practice() && self.s.match_.shape.manhunt
    }
    fn teams(&self) -> bool {
        !self.practice() && !self.manhunt() && self.s.match_.shape.team_based
    }
    /// Plain resolution: neither practice, Manhunt nor Teams.
    fn plain(&self) -> bool {
        !self.practice() && !self.manhunt() && !self.teams()
    }
    fn two_p(&self) -> bool {
        self.plain() && self.order().len() == 2
    }
    fn n_shape(&self) -> bool {
        self.plain() && self.order().len() > 2
    }
    fn pairing_shape(&self) -> bool {
        self.plain() && (self.s.match_.shape.nemesis_pairing || self.two_p())
    }
    fn royale_shape(&self) -> bool {
        self.n_shape() && !self.s.match_.shape.nemesis_pairing
    }
    fn over(&self) -> bool {
        matches!(self.s.cp.last_outcome, Some(RefMsg::Win { .. } | RefMsg::PlayerWon { .. }))
    }
    fn in_pvp(&self) -> bool {
        matches!(self.s.cp.last_outcome, Some(RefMsg::StartBlind { .. }))
    }

    fn p(&self, id: &str) -> Option<&RefPlayer> {
        self.s.cp.players.get(id)
    }
    /// Changes a player, if there is one.
    fn edit(&mut self, id: &str, f: impl FnOnce(&mut RefPlayer)) {
        if let Some(p) = self.s.cp.players.get_mut(id) {
            f(p);
        }
    }
    fn lives(&self, id: &str) -> u32 {
        self.p(id).map_or(0, |p| p.lives)
    }
    fn team_of(&self, id: &str) -> Option<Team> {
        self.p(id).and_then(|p| p.team)
    }
    fn emit_to(&mut self, msg: RefMsg, to: &str) {
        self.out.push(RefOutput { to: to.to_owned(), msg });
    }
    fn emit(&mut self, msg: RefMsg) {
        self.emit_to(msg, ALL);
    }
    fn player_lives(&mut self, id: &str, lives: u32, lost: bool, to: &str) {
        self.emit_to(RefMsg::PlayerLives { player_id: id.to_owned(), lives, lost: lost.then_some(1) }, to);
    }
    fn alive(&self, id: &str) -> bool {
        self.p(id).is_some_and(|p| p.lives > 0 && p.forfeited == 0)
    }
    fn alive_ids(&self) -> Vec<Id> {
        let mut ids = self.order();
        ids.retain(|id| self.alive(id));
        ids
    }
    fn scored(&self, ids: &[Id]) -> Vec<Scored> {
        ids.iter()
            .map(|id| Scored { id: id.clone(), score: self.p(id).map_or(0.0, |p| parse_score(&p.score)) })
            .collect()
    }
    fn members(&self, team: Team) -> Vec<Id> {
        let mut ids = self.order();
        ids.retain(|id| self.team_of(id) == Some(team));
        ids
    }
    fn runner_id(&self) -> Option<Id> {
        self.order().into_iter().find(|id| self.team_of(id) == Some(Team::Runner))
    }
    fn hunters(&self) -> Vec<Id> {
        self.members(Team::Hunter)
    }
    fn alive_hunters(&self) -> Vec<Id> {
        let mut ids = self.hunters();
        ids.retain(|id| self.alive(id));
        ids
    }

    /// A player's result for a blind; being past its ante counts as beaten.
    fn result_of(&self, id: &str, key: &str) -> Option<BlindResult> {
        if let Some(r) = self.s.cp.blind_results.get(key).and_then(|slot| slot.get(id)) {
            return Some(*r);
        }
        let past = self.p(id).is_some_and(|p| p.ante as f64 > blind_key_ante(key));
        past.then_some(BlindResult::Beaten)
    }
    fn record(&mut self, id: &str, key: &str, r: BlindResult) {
        let results = &mut self.s.cp.blind_results;
        if !results.contains_key(key) {
            results.insert(key, Record::new());
        }
        let Some(slot) = results.get_mut(key) else { return };
        // A failure is final.
        if slot.get(id) != Some(&BlindResult::Failed) {
            slot.insert(id, r);
        }
    }
    fn pending_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.s.cp.pending.iter().map(|d| d.blind_key.clone()).collect();
        keys.extend(self.s.cp.team_pending.iter().map(|t| t.blind_key.clone()));
        keys
    }

    // ── Outcomes ────────────────────────────────────────────────────────────

    fn finish(&mut self, msg: RefMsg) {
        if self.over() {
            return;
        }
        let cp = &mut self.s.cp;
        cp.last_outcome = Some(msg.clone());
        cp.win_sent_at = vec![self.at];
        cp.votes = Votes::default();
        for p in cp.players.values_mut() {
            p.ready = 0;
            p.ready_at = None;
        }
        self.emit(msg);
    }

    fn win(&mut self, winner_id: Id) {
        self.finish(RefMsg::Win { winner_id: Some(winner_id), winner_team_id: None, draw: None, places: None });
    }
    fn team_win(&mut self, team: Team) {
        self.finish(RefMsg::Win { winner_id: None, winner_team_id: Some(team), draw: None, places: None });
    }
    fn draw(&mut self) {
        self.finish(RefMsg::Win { winner_id: None, winner_team_id: None, draw: Some(true), places: None });
    }

    /// At most one life per player per round; in Teams from the shared pool.
    fn lose_life(&mut self, id: &str) -> bool {
        let Some(p) = self.p(id) else { return false };
        if p.blocker == 1 {
            return false;
        }
        if self.teams() {
            let Some(t) = p.team.and_then(Team::ab) else { return false };
            let pool = pool_of(&self.s.cp.team_lives, t).unwrap_or(0);
            if pool == 0 {
                return false;
            }
            self.edit(id, |p| p.blocker = 1);
            self.set_team_pool(t, pool - 1, true);
            return true;
        }
        if p.lives == 0 {
            return false;
        }
        let lives = p.lives - 1;
        self.edit(id, |p| {
            p.lives = lives;
            p.blocker = 1;
        });
        if !self.practice() {
            self.player_lives(id, lives, true, ALL);
        }
        true
    }

    fn set_team_pool(&mut self, t: TeamAB, lives: u32, lost: bool) {
        match t {
            TeamAB::A => self.s.cp.team_lives.a = Some(lives),
            TeamAB::B => self.s.cp.team_lives.b = Some(lives),
        }
        for id in self.members(t.team()) {
            self.edit(&id, |m| m.lives = lives);
            self.player_lives(&id, lives, lost, ALL);
        }
        self.emit(RefMsg::TeamLives { team_id: t, lives });
    }

    /// The pairing, or the card targets, for an ante.
    fn compute_targets(&mut self, ante: u64, broadcast: bool) {
        if self.pairing_shape() {
            let alive = self.alive_ids();
            let two_p = self.two_p();
            let cp = &self.s.cp;
            let input = PairingInput {
                alive: &alive,
                used_pairs: &cp.used_pairs,
                last_bye: cp.last_bye.as_ref(),
                salt: hash_string(&self.s.match_.run_id).into(),
            };
            let res = compute_pairing(&input, &mut self.rng);
            let cp = &mut self.s.cp;
            cp.pairing = res.pairing;
            cp.last_bye = res.last_bye;
            cp.used_pairs = if two_p { Vec::new() } else { res.used_pairs };
            cp.pairing_ante = ante;
            if broadcast {
                let pairing = cp.pairing.clone();
                self.emit(RefMsg::NemesisPairing { pairing, ante });
            }
        } else if self.teams() {
            let order = self.order();
            let targets = team_card_targets(&order, |id| self.team_of(id), |id| self.alive(id), ante);
            let Some(targets) = targets else {
                self.failed = true;
                return;
            };
            self.s.cp.team_card_targets = targets;
            self.s.cp.pairing_ante = ante;
            if broadcast {
                let pairing = self.s.cp.team_card_targets.clone();
                self.emit(RefMsg::TeamCardTarget { pairing });
            }
        }
    }

    fn team_lives_msgs(&mut self, to: &str) {
        for t in [TeamAB::A, TeamAB::B] {
            let lives = pool_of(&self.s.cp.team_lives, t).unwrap_or(0);
            self.emit_to(RefMsg::TeamLives { team_id: t, lives }, to);
        }
    }

    /// What follows a reset.
    fn broadcast_reset(&mut self) {
        if self.practice() {
            return;
        }
        if self.manhunt() {
            for id in self.order() {
                self.player_lives(&id, self.lives(&id), false, ALL);
            }
        } else {
            self.player_lives("*all*", self.s.match_.options.starting_lives, false, ALL);
            if self.teams() {
                self.team_lives_msgs(ALL);
            }
        }
        if self.manhunt() || self.teams() {
            let roster = self.roster();
            self.emit(RefMsg::TeamRoster { roster });
        }
        self.compute_targets(1, true);
    }

    fn roster(&mut self) -> Record<Team> {
        let mut r = Record::new();
        for id in self.order() {
            match self.team_of(&id) {
                Some(team) => {
                    r.insert(id, team);
                }
                None => self.failed = true,
            }
        }
        r
    }

    /// Everything a (re)joining client needs.
    fn resync(&mut self, to: &str) {
        if self.practice() {
            return;
        }
        let ante = self.s.cp.pairing_ante;
        if self.pairing_shape() && ante > 0 {
            let pairing = self.s.cp.pairing.clone();
            self.emit_to(RefMsg::NemesisPairing { pairing, ante }, to);
        }
        if self.teams() && ante > 0 {
            let pairing = self.s.cp.team_card_targets.clone();
            self.emit_to(RefMsg::TeamCardTarget { pairing }, to);
        }
        if self.manhunt() || self.teams() {
            let roster = self.roster();
            self.emit_to(RefMsg::TeamRoster { roster }, to);
        }
        for id in self.order() {
            self.player_lives(&id, self.lives(&id), false, to);
        }
        if self.teams() {
            self.team_lives_msgs(to);
        }
        for d in self.s.cp.pending.clone() {
            let msg = RefMsg::DeathPending {
                player_id: Some(d.player_id),
                opponent_id: d.opponent_id.filter(|o| !o.is_empty()),
                team_id: None,
                blind_key: d.blind_key,
            };
            self.emit_to(msg, to);
        }
        if let Some(t) = self.s.cp.team_pending.clone() {
            let msg = RefMsg::DeathPending {
                player_id: None,
                opponent_id: None,
                team_id: Some(t.team),
                blind_key: t.blind_key,
            };
            self.emit_to(msg, to);
        }
        self.live_targets(to);
        if self.over()
            && let Some(last) = self.s.cp.last_outcome.clone()
        {
            self.emit_to(last, to);
        }
    }

    /// The targets while a PvP round runs.
    fn live_targets(&mut self, to: &str) {
        if !self.in_pvp() {
            return;
        }
        if self.royale_shape() {
            let targets = royale_targets(&self.scored(&self.alive_ids()));
            self.emit_to(RefMsg::RoyaleTarget { targets }, to);
        } else if self.manhunt() {
            let target_id = manhunt_target(&self.scored(&self.alive_hunters()));
            self.emit_to(RefMsg::ManhuntTarget { target_id }, to);
        } else if self.teams() {
            let team_scores = self.team_scores();
            self.emit_to(RefMsg::TeamScoreBoard { team_scores }, to);
        }
    }

    fn team_scores(&self) -> TeamScores {
        let sum = |t| {
            let mut ids = self.members(t);
            ids.retain(|id| self.alive(id));
            sum_scores(&ids.iter().filter_map(|id| self.p(id)).map(|p| p.score.as_str()).collect::<Vec<_>>())
        };
        TeamScores { a: sum(Team::A), b: sum(Team::B) }
    }

    // ── Round flow ──────────────────────────────────────────────────────────

    fn maybe_start_blind(&mut self) {
        if self.over() || self.in_pvp() {
            return;
        }
        let alive = self.alive_ids();
        if alive.is_empty() || !alive.iter().all(|id| self.p(id).is_some_and(|p| p.ready == 1)) {
            return;
        }
        if self.two_p() && alive.len() < 2 {
            return;
        }
        let mut first = String::new();
        if self.two_p() || self.practice() {
            first = alive.iter().find(|id| self.p(id).is_some_and(|p| p.first == 1)).cloned().unwrap_or_default();
        }
        let mut starting = Record::new();
        for id in &alive {
            self.edit(id, |p| {
                p.ready = 0;
                p.score = "0".into();
                p.hands = p.starting_hands;
                p.played = 0;
            });
            starting.insert(id.clone(), self.p(id).map_or(0, |p| p.starting_hands));
        }
        let msg = RefMsg::StartBlind { first_player: first, starting_hands: starting };
        self.s.cp.last_outcome = Some(msg.clone());
        self.emit(msg);
        self.live_targets(ALL);
    }

    fn end_pvp(&mut self, loser: &str) {
        let msg = RefMsg::EndPvp {
            loser_id: loser.to_owned(),
            pvp_timer_lost: !loser.is_empty() && self.timer_loss_by.as_deref() == Some(loser),
        };
        self.s.cp.last_outcome = Some(msg.clone());
        for p in self.s.cp.players.values_mut() {
            p.ready = 0;
            p.first = 0;
            p.ready_at = None;
        }
        self.emit(msg);
    }

    fn hands(&self, id: &str) -> u32 {
        self.p(id).map_or(0, |p| p.hands)
    }

    fn try_resolve(&mut self) {
        if !self.in_pvp() || self.over() {
            return;
        }
        if self.practice() {
            if self.order().first().is_some_and(|id| self.hands(id) < 1) {
                self.end_pvp("");
            }
            return;
        }
        if self.two_p() {
            self.resolve_2p();
            return;
        }
        let alive = self.alive_ids();
        if alive.iter().any(|id| self.hands(id) >= 1) {
            return;
        }
        if self.manhunt() {
            self.resolve_manhunt();
        } else if self.teams() {
            self.resolve_teams();
        } else if self.s.match_.shape.nemesis_pairing {
            self.resolve_nemesis(&alive);
        } else {
            for id in royale_losers(&self.scored(&alive)) {
                self.lose_life(&id);
            }
        }
        self.check_end();
        if !self.over() {
            self.end_pvp("");
        }
    }

    fn compare(&self, a: &str, b: &str) -> i8 {
        match (self.p(a), self.p(b)) {
            (Some(a), Some(b)) => compare_scores(&a.score, &b.score),
            _ => 0,
        }
    }

    fn resolve_2p(&mut self) {
        let order = self.order();
        let [a, b] = order.as_slice() else { return };
        if !self.alive(a) || !self.alive(b) {
            return;
        }
        let c = self.compare(a, b);
        let (ha, hb) = (self.hands(a), self.hands(b));
        if !((ha < 1 && c < 0) || (hb < 1 && c > 0) || (ha < 1 && hb < 1)) {
            return;
        }
        let loser = match c {
            0 => "",
            -1 => a.as_str(),
            _ => b.as_str(),
        };
        if !loser.is_empty() {
            self.lose_life(loser);
        }
        let (la, lb) = (self.lives(a), self.lives(b));
        if la == 0 || lb == 0 {
            self.win(if la > lb { a.clone() } else { b.clone() });
            return;
        }
        self.end_pvp(loser);
    }

    fn resolve_nemesis(&mut self, alive: &[Id]) {
        let mut done: Vec<Id> = Vec::new();
        let mut losers: Vec<Id> = Vec::new();
        for id in alive {
            let Some(partner) = self.s.cp.pairing.get(id) else { continue };
            if partner.is_empty() || done.contains(id) || !self.alive(partner) {
                continue;
            }
            done.push(id.clone());
            done.push(partner.clone());
            match self.compare(id, partner) {
                -1 => losers.push(id.clone()),
                1 => losers.push(partner.clone()),
                _ => {}
            }
        }
        for id in self.order() {
            if losers.contains(&id) {
                self.lose_life(&id);
            }
        }
    }

    fn resolve_manhunt(&mut self) {
        let Some(runner) = self.runner_id().filter(|r| self.alive(r)) else { return };
        let hunters = self.scored(&self.alive_hunters());
        let Some(run) = self.scored(std::slice::from_ref(&runner)).pop() else { return };
        let r = manhunt_round(&run, &hunters);
        for id in r.hunter_losers {
            self.lose_life(&id);
        }
        if r.runner_caught {
            self.lose_life(&runner);
        }
    }

    fn resolve_teams(&mut self) {
        let scores = self.team_scores();
        let c = compare_scores(&scores.a, &scores.b);
        self.emit(RefMsg::TeamScoreBoard { team_scores: scores });
        if c == 0 {
            return;
        }
        let loser = if c < 0 { TeamAB::A } else { TeamAB::B };
        let pool = pool_of(&self.s.cp.team_lives, loser).unwrap_or(0);
        if pool == 0 {
            return;
        }
        for id in self.members(loser.team()) {
            self.edit(&id, |p| p.blocker = 1);
        }
        self.set_team_pool(loser, pool - 1, true);
    }

    /// The end-of-match check for every shape but 1v1.
    fn check_end(&mut self) {
        if self.over() || self.two_p() || self.practice() {
            return;
        }
        if self.manhunt() {
            if self.s.cp.team_pending.is_some() {
                return;
            }
            if !self.runner_id().is_some_and(|r| self.alive(&r)) {
                self.team_win(Team::Hunter);
                return;
            }
            if self.alive_hunters().is_empty() {
                self.team_win(Team::Runner);
                return;
            }
            self.announce_eliminations();
            return;
        }
        if self.teams() {
            if self.s.cp.team_pending.is_some() {
                return;
            }
            for t in [TeamAB::A, TeamAB::B] {
                let out = pool_of(&self.s.cp.team_lives, t).unwrap_or(0) == 0
                    || self.members(t.team()).iter().all(|id| self.p(id).is_some_and(|p| p.forfeited == 1));
                if out {
                    self.team_win(other_team(t).team());
                    return;
                }
            }
            return;
        }
        let mut alive = self.alive_ids();
        if !self.s.cp.pending.is_empty() {
            if alive.len() <= 1 && self.pending_complete(&alive) {
                self.finish_with_places();
                return;
            }
            self.announce_eliminations();
            return;
        }
        match alive.len() {
            0 => self.draw(),
            1 => self.win(alive.remove(0)),
            _ => self.announce_eliminations(),
        }
    }

    /// Every pending death has heard from every other alive player.
    fn pending_complete(&self, alive: &[Id]) -> bool {
        self.s.cp.pending.iter().all(|d| {
            alive.iter().all(|id| *id == d.player_id || self.result_of(id, &d.blind_key).is_some())
        })
    }

    fn finish_with_places(&mut self) {
        let ids = self.order();
        let places = compute_places(&ids, &self.s.cp.pending, &Places(self));
        let firsts: Vec<&Id> = ids.iter().filter(|id| places.get(id) == Some(&1)).collect();
        let winner_id = match firsts.as_slice() {
            [only] => Some((*only).clone()),
            _ => None,
        };
        let draw = winner_id.is_none().then_some(true);
        self.finish(RefMsg::Win { winner_id, winner_team_id: None, draw, places: Some(places) });
    }

    /// `eliminated` once for each player who is out and not pending.
    fn announce_eliminations(&mut self) {
        if self.over() || self.two_p() || self.teams() || self.practice() {
            return;
        }
        let pending: Vec<Id> = self.s.cp.pending.iter().map(|d| d.player_id.clone()).collect();
        for id in self.order() {
            if self.alive(&id) || pending.contains(&id) || self.s.cp.eliminated.contains(&id) {
                continue;
            }
            if self.manhunt() && self.team_of(&id) == Some(Team::Runner) {
                continue;
            }
            self.s.cp.eliminated.push(id.clone());
            self.emit(RefMsg::Eliminated { player_id: id });
        }
    }

    /// A life lost to a normal blind or the ante timer took this player to 0.
    fn on_blind_death(&mut self, id: &str) {
        let Some(p) = self.p(id) else { return };
        let key = p.failed_blind.clone().unwrap_or_else(|| [&p.ante.to_string(), ":Small"].concat());
        let team = p.team;
        if self.two_p() {
            // The opponent of a pending death just died too: settle that one.
            if !self.s.cp.pending.is_empty() {
                self.reevaluate_pending();
                return;
            }
            let Some(opp) = self.order().into_iter().find(|o| o != id) else { return };
            if self.decide_2p(id, &opp, &key) {
                return;
            }
            self.s.cp.pending.push(PendingDeath {
                player_id: id.to_owned(),
                blind_key: key.clone(),
                out_before: Vec::new(),
                opponent_id: Some(opp.clone()),
            });
            self.emit(RefMsg::DeathPending {
                player_id: Some(id.to_owned()),
                opponent_id: Some(opp),
                team_id: None,
                blind_key: key,
            });
            return;
        }
        if self.manhunt() {
            if team == Some(Team::Runner) {
                self.start_team_pending(Team::Runner, key);
            } else if self.alive_hunters().is_empty() {
                self.start_team_pending(Team::Hunter, key);
            } else {
                self.check_end();
            }
            return;
        }
        if self.teams() {
            let pool = team.and_then(Team::ab).and_then(|t| pool_of(&self.s.cp.team_lives, t));
            if pool.unwrap_or(0) == 0 {
                match team {
                    Some(t) => self.start_team_pending(t, key),
                    None => self.failed = true,
                }
            }
            return;
        }
        let mut out_before = self.order();
        out_before.retain(|o| o != id && !self.alive(o));
        self.s.cp.pending.push(PendingDeath {
            player_id: id.to_owned(),
            blind_key: key.clone(),
            out_before,
            opponent_id: None,
        });
        self.emit(RefMsg::DeathPending {
            player_id: Some(id.to_owned()),
            opponent_id: None,
            team_id: None,
            blind_key: key,
        });
        self.check_end();
    }

    /// The 2-player table; true if the match ended.
    fn decide_2p(&mut self, dead: &str, opp: &str, key: &str) -> bool {
        let Some(o) = self.p(opp) else {
            self.failed = true;
            return false;
        };
        let d = decide_2p_death(&Death2p {
            dead,
            opponent: opp,
            opponent_result: self.result_of(opp, key),
            opponent_lives: o.lives,
            opponent_present: o.forfeited == 0,
        });
        match d {
            Decision::Win(winner) => self.win(winner),
            Decision::Draw => self.draw(),
            Decision::Pending => return false,
        }
        true
    }

    fn start_team_pending(&mut self, side: Team, key: String) {
        if self.s.cp.team_pending.is_some() {
            self.reevaluate_pending();
            return;
        }
        self.s.cp.team_pending = Some(TeamPending { team: side, blind_key: key.clone() });
        if self.decide_team() {
            return;
        }
        self.emit(RefMsg::DeathPending { player_id: None, opponent_id: None, team_id: Some(side), blind_key: key });
    }

    fn other_side(&self, side: Team) -> Vec<Id> {
        match side {
            Team::Runner => self.hunters(),
            Team::Hunter => self.runner_id().into_iter().collect(),
            Team::A => self.members(Team::B),
            Team::B => self.members(Team::A),
        }
    }

    /// Team pending; true if the match ended.
    fn decide_team(&mut self) -> bool {
        let Some(tp) = self.s.cp.team_pending.clone() else { return false };
        let other: Vec<OtherSide> = self
            .other_side(tp.team)
            .iter()
            .filter_map(|id| {
                let p = self.p(id)?;
                Some(OtherSide {
                    result: self.result_of(id, &tp.blind_key),
                    lives: p.lives,
                    left: p.forfeited == 1,
                })
            })
            .collect();
        match decide_team_pending(&other) {
            TeamDecision::Pending => return false,
            TeamDecision::Draw => self.draw(),
            TeamDecision::OtherWins => self.team_win(match tp.team {
                Team::Runner => Team::Hunter,
                Team::Hunter => Team::Runner,
                Team::A => Team::B,
                Team::B => Team::A,
            }),
        }
        true
    }

    fn reevaluate_pending(&mut self) {
        if self.over() {
            return;
        }
        if self.two_p() {
            if let Some(d) = self.s.cp.pending.first().cloned()
                && let Some(opp) = d.opponent_id.filter(|o| !o.is_empty())
            {
                self.decide_2p(&d.player_id, &opp, &d.blind_key);
            }
            return;
        }
        if (self.manhunt() || self.teams()) && self.s.cp.team_pending.is_some() {
            self.decide_team();
            return;
        }
        self.check_end();
    }

    // ── Votes ───────────────────────────────────────────────────────────────

    fn voters(&self) -> Vec<Id> {
        let mut ids = self.alive_ids();
        ids.retain(|id| !self.s.away.contains(id));
        ids
    }

    fn ballot(&self, kind: VoteKind) -> &Vec<Id> {
        match kind {
            VoteKind::Seed => &self.s.cp.votes.seed,
            VoteKind::Draw => &self.s.cp.votes.draw,
        }
    }

    fn vote(&mut self, kind: VoteKind, from: &Id) {
        if kind == VoteKind::Draw && self.practice() {
            return;
        }
        if kind == VoteKind::Seed && self.at - self.s.cp.started_at > SEED_VOTE_WINDOW_MS {
            return;
        }
        if !self.voters().contains(from) || self.ballot(kind).contains(from) {
            return;
        }
        match kind {
            VoteKind::Seed => self.s.cp.votes.seed.push(from.clone()),
            VoteKind::Draw => self.s.cp.votes.draw.push(from.clone()),
        }
        self.s.cp.votes.opened_at = Some(self.at);
        self.check_votes(true);
    }

    fn check_votes(&mut self, progress: bool) {
        if self.over() {
            return;
        }
        for kind in [VoteKind::Draw, VoteKind::Seed] {
            if self.ballot(kind).is_empty() {
                continue;
            }
            let voters = self.voters();
            let k = self.ballot(kind).iter().filter(|id| voters.contains(id)).count() as u64;
            let n = voters.len() as u64;
            if progress {
                self.emit(RefMsg::VoteProgress { kind, k, n });
            }
            if n > 0 && k >= n {
                match kind {
                    VoteKind::Draw => self.draw(),
                    VoteKind::Seed => self.reseed(),
                }
                return;
            }
        }
    }

    fn reseed(&mut self) {
        let seed = random_seed_string(&mut self.rng, 8);
        self.emit(RefMsg::Reseed { seed: seed.clone() });
        self.s.match_.seed = seed;
        let seq = self.s.cp.seq;
        self.s.cp = fresh_checkpoint(&self.s.match_, self.at, self.rng.state().into(), seq);
        self.rng = Rng::new(self.s.cp.rng_state);
        self.broadcast_reset();
    }

    // ── Forfeit ─────────────────────────────────────────────────────────────

    fn forfeit(&mut self, id: &str) {
        if !self.p(id).is_some_and(|p| p.forfeited != 1) || self.over() {
            return;
        }
        // A player covered by their own pending death leaving is no forfeit.
        if self.s.cp.pending.iter().any(|d| d.player_id == id) {
            self.edit(id, |p| p.forfeited = 1);
            self.reevaluate_pending();
            return;
        }
        if self.practice() {
            self.edit(id, |p| p.forfeited = 1);
            return;
        }
        let two_p = self.two_p();
        let team_pending = self.s.cp.team_pending.is_some();
        self.edit(id, |p| {
            p.forfeited = 1;
            p.hands = 0;
        });
        if two_p {
            if !self.s.cp.pending.is_empty() {
                self.reevaluate_pending();
                return;
            }
            if let Some(other) = self.order().into_iter().find(|o| o != id) {
                self.finish(RefMsg::PlayerWon { player_id: other });
            }
            return;
        }
        if team_pending {
            // While a side is pending the leaver counts towards the draw.
            self.reevaluate_pending();
            return;
        }
        self.edit(id, |p| p.ready = 0);
        if !self.teams() && self.lives(id) > 0 {
            self.edit(id, |p| p.lives = 0);
            self.player_lives(id, 0, false, ALL);
        }
        self.try_resolve();
        self.check_end();
        self.maybe_start_blind();
    }

    fn event(&mut self, from: &Id, e: &GameEvent) {
        let Some(forfeited) = self.p(from).map(|p| p.forfeited) else { return };
        if self.over() {
            if matches!(e, GameEvent::ResultRequest)
                && let Some(last) = self.s.cp.last_outcome.clone()
            {
                self.emit_to(last, from);
            }
            return;
        }
        if forfeited == 1 {
            return;
        }
        let alive = self.alive(from);
        match e {
            GameEvent::SetAnte { ante } => {
                let ante = *ante;
                self.edit(from, |p| p.ante = ante);
                if !alive {
                    return;
                }
                if ante > self.s.cp.pairing_ante && (self.pairing_shape() || self.teams()) {
                    self.compute_targets(ante, true);
                }
                if self.manhunt() && self.team_of(from) == Some(Team::Runner) && ante >= RUNNER_WIN_ANTE {
                    self.team_win(Team::Runner);
                    return;
                }
                if !self.pending_keys().is_empty() {
                    self.reevaluate_pending();
                }
            }
            GameEvent::NewRound => self.edit(from, |p| p.blocker = 0),
            GameEvent::ReadyBlind { starting_hands } => {
                if !alive || self.in_pvp() {
                    return;
                }
                let hands = *starting_hands;
                self.edit(from, |p| {
                    p.ready = 1;
                    p.starting_hands = hands;
                });
                if (self.two_p() || self.practice())
                    && !self.order().iter().any(|id| self.p(id).is_some_and(|p| p.first == 1))
                {
                    self.edit(from, |p| p.first = 1);
                }
                if self.p(from).is_some_and(|p| p.ready_at.is_none()) {
                    let at = self.at;
                    self.edit(from, |p| p.ready_at = Some(at));
                    self.speedrun(from);
                }
                let keys = self.pending_keys();
                if !keys.is_empty() {
                    for key in &keys {
                        let ante = self.p(from).map_or(0, |p| p.ante);
                        if blind_key_slot(key) == "Boss"
                            && blind_key_ante(key) == ante as f64
                            && self.result_of(from, key).is_none()
                        {
                            self.record(from, key, BlindResult::Beaten);
                        }
                    }
                    self.reevaluate_pending();
                }
                self.maybe_start_blind();
            }
            GameEvent::UnreadyBlind => {
                if !self.in_pvp() {
                    self.edit(from, |p| p.ready = 0);
                }
            }
            GameEvent::PlayHand { score, hands_left, skips, .. } => {
                if !alive {
                    return;
                }
                let in_pvp = self.in_pvp();
                self.edit(from, |p| {
                    p.score.clone_from(score);
                    p.hands = *hands_left;
                    p.skips = *skips;
                    p.highest = max_score(&p.highest, score).to_owned();
                    if in_pvp && *hands_left < p.starting_hands {
                        p.played = 1;
                    }
                });
                if in_pvp {
                    self.live_targets(ALL);
                    self.try_resolve();
                }
            }
            GameEvent::Skip { skips, .. } => self.edit(from, |p| p.skips = *skips),
            GameEvent::BlindResult { ante, blind, beaten } => {
                let slot = match blind {
                    BlindSlot::Small => ":Small",
                    BlindSlot::Big => ":Big",
                    BlindSlot::Boss => ":Boss",
                };
                let key = [ante.to_string().as_str(), slot].concat();
                let result = if *beaten { BlindResult::Beaten } else { BlindResult::Failed };
                self.record(from, &key, result);
                if !beaten {
                    self.edit(from, |p| p.failed_blind = Some(key));
                } else if self.pending_keys().contains(&key) {
                    self.reevaluate_pending();
                }
            }
            GameEvent::FailRound | GameEvent::FailTimer => {
                if self.practice() || !alive {
                    return;
                }
                let before = self.lives(from);
                let timer = matches!(e, GameEvent::FailTimer);
                let lost = (timer || self.s.match_.options.death_on_round_loss) && self.lose_life(from);
                if lost && before > 0 && self.lives(from) == 0 {
                    self.on_blind_death(from);
                    if self.over() {
                        return;
                    }
                } else if !self.two_p() && self.lives(from) > 0 {
                    // A fail with lives left forces 0 hands, so the PvP batch cannot stall.
                    self.edit(from, |p| p.hands = 0);
                    self.try_resolve();
                }
                self.reevaluate_pending();
            }
            GameEvent::FailPvpTimer => {
                if !alive || !self.in_pvp() || self.hands(from) < 1 {
                    return;
                }
                self.edit(from, |p| p.hands -= 1);
                self.emit(RefMsg::TimerHandLost { player_id: from.clone() });
                self.timer_loss_by = Some(from.clone());
                self.try_resolve();
            }
            GameEvent::FurthestBlind { value } => self.edit(from, |p| p.furthest = *value),
            GameEvent::RedeemAnteVoucher => {
                if !self.manhunt() || self.team_of(from) != Some(Team::Runner) || !alive {
                    return;
                }
                for id in self.alive_hunters() {
                    let lives = MAX_LIVES.min(self.lives(&id).saturating_add(1));
                    self.edit(&id, |h| h.lives = lives);
                    self.player_lives(&id, lives, false, ALL);
                }
            }
            GameEvent::Forfeit => {
                self.forfeit(from);
                self.check_votes(false);
            }
            GameEvent::SeedVote => self.vote(VoteKind::Seed, from),
            GameEvent::DrawVote => self.vote(VoteKind::Draw, from),
            GameEvent::ResultRequest => {}
        }
    }

    /// Both qualify when one readies within 30 s of their nemesis of the ante.
    fn speedrun(&mut self, from: &str) {
        let targets = if self.pairing_shape() {
            &self.s.cp.pairing
        } else if self.teams() {
            &self.s.cp.team_card_targets
        } else {
            return;
        };
        let Some(nem) = targets.get(from).filter(|n| !n.is_empty() && *n != from).cloned() else { return };
        let Some(ready_at) = self.p(&nem).and_then(|p| p.ready_at) else { return };
        if (self.at - ready_at).abs() > SPEEDRUN_WINDOW_MS {
            return;
        }
        self.emit_to(RefMsg::Speedrun { player_id: from.to_owned() }, from);
        self.emit_to(RefMsg::Speedrun { player_id: nem.clone() }, &nem);
    }

    fn presence(&mut self, id: &str, status: RefPresence) {
        if self.p(id).is_none() {
            return;
        }
        let mut away = self.s.away.clone();
        if status == RefPresence::Away {
            away.push(id.to_owned());
        } else {
            away.retain(|a| a != id);
        }
        if status == RefPresence::Rejoined && !self.in_pvp() && !self.over() {
            self.edit(id, |p| {
                if p.forfeited == 0 {
                    p.ready = 0;
                }
            });
        }
        let mut order = self.order();
        order.retain(|o| away.contains(o));
        self.s.away = order;
        if status == RefPresence::Rejoined && self.p(id).is_some_and(|p| p.forfeited == 0) {
            self.resync(id);
        }
        if matches!(status, RefPresence::Left | RefPresence::GraceExpired | RefPresence::CatchupExpired) {
            self.forfeit(id);
        }
        self.check_votes(false);
    }

    /// Re-sends of the result, and votes that ran out.
    fn tick(&mut self, at: f64) {
        if self.over()
            && let Some(last) = self.s.cp.last_outcome.clone()
        {
            while let Some(&first) = self.s.cp.win_sent_at.first() {
                let sent = self.s.cp.win_sent_at.len();
                let Some(wait) = WIN_RESEND_MS.get(sent - 1) else { break };
                if at < first + wait {
                    break;
                }
                self.s.cp.win_sent_at.push(at);
                self.emit(last.clone());
            }
        }
        let votes = &self.s.cp.votes;
        if (!votes.seed.is_empty() || !votes.draw.is_empty())
            && votes.opened_at.is_some_and(|opened| at >= opened + VOTE_EXPIRY_MS)
        {
            let n = self.voters().len() as u64;
            for kind in [VoteKind::Seed, VoteKind::Draw] {
                if !self.ballot(kind).is_empty() {
                    self.emit(RefMsg::VoteProgress { kind, k: 0, n });
                }
            }
            self.s.cp.votes = Votes::default();
        }
    }
}

/// The checkpoint without its number, as it is written: what says whether anything changed.
fn cp_body(cp: &mut RefCheckpoint) -> String {
    let seq = std::mem::take(&mut cp.seq);
    let body = json::write(cp).unwrap_or_default();
    cp.seq = seq;
    body
}

fn wake_at_of(s: &RefState) -> Option<f64> {
    let cp = &s.cp;
    let mut wake = None;
    if matches!(cp.last_outcome, Some(RefMsg::Win { .. } | RefMsg::PlayerWon { .. }))
        && let Some(first) = cp.win_sent_at.first()
    {
        wake = WIN_RESEND_MS.get(cp.win_sent_at.len() - 1).map(|wait| first + wait);
    }
    if (!cp.votes.seed.is_empty() || !cp.votes.draw.is_empty())
        && let Some(opened) = cp.votes.opened_at
    {
        let v = opened + VOTE_EXPIRY_MS;
        wake = Some(wake.map_or(v, |w: f64| w.min(v)));
    }
    wake
}

/// The away list: unforfeited players, in roster order.
fn normalize(s: &mut RefState) {
    let players = &s.cp.players;
    s.away = s
        .match_
        .roster
        .iter()
        .map(|r| &r.id)
        .filter(|id| s.away.contains(id) && players.get(id).is_some_and(|p| p.forfeited == 0))
        .cloned()
        .collect();
}

/// What a step has to say, taken out of its context.
struct Done {
    out: Vec<RefOutput>,
    rng_state: u32,
    failed: bool,
}

impl Ctx<'_> {
    fn done(self) -> Done {
        Done { out: self.out, rng_state: self.rng.state(), failed: self.failed }
    }
}

fn step_result(
    mut state: RefState,
    done: Done,
    before: Option<String>,
    prev_seq: u64,
    force: bool,
) -> Option<RefStep<RefState>> {
    if done.failed {
        return None;
    }
    let force = force || std::mem::take(&mut state.unordered);
    state.cp.rng_state = done.rng_state.into();
    normalize(&mut state);
    let changed = force || before.is_none_or(|before| cp_body(&mut state.cp) != before);
    if changed {
        state.cp.seq = prev_seq.saturating_add(1);
    }
    let over = matches!(state.cp.last_outcome, Some(RefMsg::Win { .. } | RefMsg::PlayerWon { .. }));
    Some(RefStep {
        out: done.out,
        checkpoint: changed.then(|| state.cp.clone()),
        wake_at: wake_at_of(&state),
        over: state.cp.last_outcome.clone().filter(|_| over),
        state,
    })
}

/// One step. The state given is never changed. None where TypeScript throws: an input other than `reset` with no state,
/// or a checkpoint no referee wrote.
pub fn ref_step(state: Option<&RefState>, input: &RefInput) -> Option<RefStep<RefState>> {
    if let RefInput::Reset { at, started, rng_seed } = input {
        let prev_seq = state.map_or(0, |s| s.cp.seq);
        let mut s = RefState {
            match_: (**started).clone(),
            cp: fresh_checkpoint(started, *at, *rng_seed, prev_seq),
            away: Vec::new(),
            unordered: false,
        };
        let mut ctx = Ctx::new(&mut s, *at);
        ctx.broadcast_reset();
        let done = ctx.done();
        return step_result(s, done, None, prev_seq, true);
    }
    let state = state?;

    if let RefInput::Restore { at, checkpoint, present } = input {
        if checkpoint.run_id != state.match_.run_id {
            // A previous match's checkpoint is never taken.
            let mut s = state.clone();
            let before = cp_body(&mut s.cp);
            let prev_seq = s.cp.seq;
            let done = Ctx::new(&mut s, *at).done();
            return step_result(s, done, Some(before), prev_seq, false);
        }
        let mut s = ref_from_checkpoint(&state.match_, checkpoint, present);
        let prev_seq = s.cp.seq.max(state.cp.seq);
        let mut ctx = Ctx::new(&mut s, *at);
        ctx.resync(ALL);
        if !ctx.over() {
            ctx.reevaluate_pending();
            ctx.maybe_start_blind();
            ctx.try_resolve();
            ctx.check_end();
        }
        let done = ctx.done();
        return step_result(s, done, None, prev_seq, true);
    }

    let mut s = state.clone();
    let before = cp_body(&mut s.cp);
    let prev_seq = s.cp.seq;
    let done = match input {
        RefInput::Event { at, from, e } => {
            let mut ctx = Ctx::new(&mut s, *at);
            ctx.event(from, e);
            ctx.done()
        }
        RefInput::Presence { at, id, status } => {
            let mut ctx = Ctx::new(&mut s, *at);
            ctx.presence(id, *status);
            ctx.done()
        }
        RefInput::Tick { at } => {
            let mut ctx = Ctx::new(&mut s, *at);
            ctx.tick(*at);
            ctx.done()
        }
        RefInput::Reset { .. } | RefInput::Restore { .. } => return None,
    };
    step_result(s, done, Some(before), prev_seq, false)
}
