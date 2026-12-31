//! The lobby state machine (`lobby/lobby-reducer.ts`). Each function changes the state in place, bumps `version` and
//! says whether anything changed, so the host broadcasts only real changes.

use super::super::rng::{Rng, hash_string};
use super::super::rulesets::{
    ResolveError, ResolveInput, default_options_for, required_packs, resolve_ruleset, sanitize_options, shape_for,
};
use super::super::setup::draft::{mp_decks, vanilla_decks};
use super::super::types::{
    ConnKind, Id, LobbyKind, LobbyOptions, LobbyPlayer, LobbyState, MpStake, OptionalPack, PerPlayer, PlayerRole,
    QueueMode, RosterEntry, SetupPhase, SetupView, StartedMatch, Team,
};
use super::super::value::{Record, Value, to_value};
use crate::net::limits::balatro;

pub const PRODUCTION_SEAT_GRACE_MS: u32 = balatro::SEAT_GRACE_MS;

#[derive(Clone, Debug)]
pub struct PlayerSeed {
    pub id: Id,
    pub name: String,
    pub avatar_url: Option<String>,
    pub avatar_joker: String,
    pub blind_col: u32,
    pub role: PlayerRole,
    pub joined_at: f64,
    pub conn: Option<ConnKind>,
}

fn to_player(p: PlayerSeed) -> LobbyPlayer {
    LobbyPlayer {
        id: p.id,
        name: p.name,
        avatar_url: p.avatar_url,
        avatar_joker: p.avatar_joker,
        blind_col: p.blind_col,
        joined_at: p.joined_at,
        ready: false,
        team: None,
        connected: true,
        away: false,
        catching_up: false,
        role: p.role,
        conn: p.conn.unwrap_or(ConnKind::Direct),
        packs: None,
    }
}

pub fn create_lobby(code: &str, kind: LobbyKind, queue_mode: QueueMode, host: PlayerSeed) -> LobbyState {
    LobbyState {
        code: code.to_owned(),
        kind,
        queue_mode,
        host_id: host.id.clone(),
        successor_id: None,
        version: 1,
        open: true,
        players: vec![to_player(host)],
        options: default_options_for(queue_mode),
        deck: "b_red".to_owned(),
        stake: 1,
        mp_stake: None,
        challenge: None,
        started: None,
        setup: None,
        kicked: Vec::new(),
        forfeited: Record::new(),
    }
}

pub fn player<'a>(s: &'a LobbyState, id: &str) -> Option<&'a LobbyPlayer> {
    s.players.iter().find(|p| p.id == id)
}

/// Seated players (not spectators).
pub fn seated(s: &LobbyState) -> Vec<&LobbyPlayer> {
    s.players.iter().filter(|p| p.role == PlayerRole::Player).collect()
}

/// Seated players in join order.
pub fn by_join_order(s: &LobbyState) -> Vec<&LobbyPlayer> {
    let mut out = seated(s);
    out.sort_by(|a, b| a.joined_at.total_cmp(&b.joined_at));
    out
}

/// Adds a player, or brings a known one back (join order kept, ready cleared before a match).
pub fn add_player(s: &mut LobbyState, seed: PlayerSeed) -> bool {
    if player(s, &seed.id).is_some() {
        let started = s.started.is_some();
        let id = seed.id.clone();
        return patch_player(s, &id, |p| {
            p.name = seed.name;
            p.avatar_url = seed.avatar_url;
            p.connected = true;
            p.away = false;
            p.conn = seed.conn.unwrap_or(p.conn);
            if !started {
                p.ready = false;
            }
        });
    }
    s.players.push(to_player(seed));
    s.version += 1;
    true
}

pub fn remove_player(s: &mut LobbyState, id: &str) -> bool {
    if player(s, id).is_none() || id == s.host_id {
        return false;
    }
    s.players.retain(|p| p.id != id);
    s.version += 1;
    true
}

/// The optional packs a peer reports: sorted, once each, absent when none.
pub fn packs_patch(packs: Option<&[OptionalPack]>) -> Option<Vec<OptionalPack>> {
    // One kind exists, so once each is sorted.
    let mut list = packs.unwrap_or_default().to_vec();
    list.dedup();
    (!list.is_empty()).then_some(list)
}

pub fn patch_player(s: &mut LobbyState, id: &str, patch: impl FnOnce(&mut LobbyPlayer)) -> bool {
    let Some(cur) = s.players.iter_mut().find(|p| p.id == id) else { return false };
    let mut next = cur.clone();
    patch(&mut next);
    next.id.clone_from(&cur.id);
    if *cur == next {
        return false;
    }
    *cur = next;
    s.version += 1;
    true
}

pub fn set_ready(s: &mut LobbyState, id: &str, ready: bool) -> bool {
    if s.started.is_some() || id == s.host_id || player(s, id).is_none_or(|p| p.role != PlayerRole::Player) {
        return false;
    }
    patch_player(s, id, |p| p.ready = ready)
}

/// My Team A/B (Teams), Role Hunter/Runner (Manhunt; the Runner is exclusive).
pub fn set_team(s: &mut LobbyState, id: &str, team: Team) -> bool {
    if s.started.is_some() || player(s, id).is_none_or(|p| p.role != PlayerRole::Player) {
        return false;
    }
    let fits = match s.queue_mode {
        QueueMode::PvpTeams => matches!(team, Team::A | Team::B),
        QueueMode::PvpManhunt => matches!(team, Team::Hunter | Team::Runner),
        _ => false,
    };
    if !fits {
        return false;
    }
    let mut changed = false;
    if team == Team::Runner {
        let others: Vec<Id> =
            s.players.iter().filter(|o| o.id != id && o.team == Some(Team::Runner)).map(|o| o.id.clone()).collect();
        for o in others {
            changed |= patch_player(s, &o, |p| p.team = Some(Team::Hunter));
        }
    }
    patch_player(s, id, |p| p.team = Some(team)) || changed
}

/// One option, host only (the caller checks).
pub fn set_option(s: &mut LobbyState, key: &str, value: &Value, test_build: bool) -> bool {
    if s.started.is_some() || (key == "seatGraceMs" && !test_build) || key == "gamemode" {
        return false;
    }
    let mut input = match to_value(&s.options) {
        Value::Obj(o) => o,
        _ => return false,
    };
    input.insert(key, value.clone());
    let mut options: LobbyOptions = sanitize_options(&Value::Obj(input), &s.options);
    if !test_build {
        options.seat_grace_ms = PRODUCTION_SEAT_GRACE_MS;
    }
    if options == s.options {
        return false;
    }
    s.options = options;
    s.version += 1;
    true
}

pub fn set_deck(
    s: &mut LobbyState,
    deck: &str,
    stake: u32,
    mp_stake: Option<MpStake>,
    challenge: Option<&str>,
) -> bool {
    if s.started.is_some()
        || (s.deck == deck && s.stake == stake && s.mp_stake == mp_stake && s.challenge.as_deref() == challenge)
    {
        return false;
    }
    s.deck = deck.to_owned();
    s.stake = stake;
    s.mp_stake = mp_stake;
    s.challenge = challenge.map(str::to_owned);
    s.version += 1;
    true
}

pub fn set_open(s: &mut LobbyState, open: bool) -> bool {
    if s.open == open {
        return false;
    }
    s.open = open;
    s.version += 1;
    true
}

pub fn set_setup(s: &mut LobbyState, setup: Option<SetupView>) -> bool {
    if s.setup == setup {
        return false;
    }
    s.setup = setup;
    s.version += 1;
    true
}

/// Gone from the roster and refused for this lobby's lifetime.
pub fn kick(s: &mut LobbyState, id: &str) -> bool {
    if id == s.host_id {
        return false;
    }
    if !s.kicked.iter().any(|k| k == id) {
        s.kicked.push(id.to_owned());
        let extra = s.kicked.len().saturating_sub(256);
        s.kicked.drain(..extra);
    }
    s.players.retain(|p| p.id != id);
    s.version += 1;
    true
}

pub fn mark_forfeited(s: &mut LobbyState, id: &str, run_id: &str) -> bool {
    if s.forfeited.get(id).is_some_and(|r| r == run_id) {
        return false;
    }
    s.forfeited.insert(id, run_id.to_owned());
    s.version += 1;
    true
}

/// Out of the match under way.
pub fn has_forfeited(s: &LobbyState, id: &str) -> bool {
    s.started.as_ref().is_some_and(|m| s.forfeited.get(id) == Some(&m.run_id))
}

/// The earliest-joined connected seated player other than the host.
pub fn successor_of(s: &LobbyState) -> Option<Id> {
    by_join_order(s)
        .into_iter()
        .find(|p| p.id != s.host_id && p.connected && !p.away && !has_forfeited(s, &p.id))
        .map(|p| p.id.clone())
}

pub fn with_successor(s: &mut LobbyState) -> bool {
    let id = successor_of(s);
    if s.successor_id == id {
        return false;
    }
    s.successor_id = id;
    s.version += 1;
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartBlock {
    Started,
    Setup,
    Players,
    Ready,
    Disconnected,
    Packs,
}

impl StartBlock {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Setup => "setup",
            Self::Players => "players",
            Self::Ready => "ready",
            Self::Disconnected => "disconnected",
            Self::Packs => "packs",
        }
    }
}

/// The seated players still missing an optional pack the lobby's ruleset needs.
pub fn missing_packs(s: &LobbyState) -> Vec<(Id, Vec<OptionalPack>)> {
    let need = required_packs(&s.options.ruleset);
    if need.is_empty() {
        return Vec::new();
    }
    seated(s)
        .into_iter()
        .filter_map(|p| {
            let have = p.packs.as_deref().unwrap_or_default();
            let missing: Vec<OptionalPack> = need.iter().copied().filter(|k| !have.contains(k)).collect();
            (!missing.is_empty()).then(|| (p.id.clone(), missing))
        })
        .collect()
}

/// START is enabled iff at least two seated players are here and every non-host one is ready.
pub fn start_block(s: &LobbyState) -> Option<StartBlock> {
    if s.started.is_some() {
        return Some(StartBlock::Started);
    }
    if s.setup.as_ref().is_some_and(|v| v.phase != SetupPhase::Done) {
        return Some(StartBlock::Setup);
    }
    let ps = seated(s);
    if ps.len() < 2 {
        return Some(StartBlock::Players);
    }
    if ps.iter().any(|p| !p.connected || p.away) {
        return Some(StartBlock::Disconnected);
    }
    if ps.iter().any(|p| p.id != s.host_id && !p.ready) {
        return Some(StartBlock::Ready);
    }
    (!missing_packs(s).is_empty()).then_some(StartBlock::Packs)
}

pub struct StartInputs {
    pub run_id: String,
    /// The host's CSPRNG seed, used when the options ask for a random one.
    pub seed: String,
    /// The host's CSPRNG state for per-player loadouts.
    pub rng_seed: i64,
    pub now: f64,
    pub content_hash: String,
}

/// The match every peer starts from (seed, loadout, resolved options, roster).
pub fn build_match(s: &LobbyState, inp: StartInputs) -> Result<StartedMatch, ResolveError> {
    let r = resolve_ruleset(&ResolveInput { options: s.options.clone(), practice: false })?;
    let (resolved, options) = (r.resolved, r.options);
    let mut rng = Rng::from_seed(inp.rng_seed);
    let seed = if options.custom_seed == "random" { inp.seed } else { options.custom_seed.clone() };
    let players = by_join_order(s);
    let roster: Vec<RosterEntry> = players
        .iter()
        .map(|p| RosterEntry {
            id: p.id.clone(),
            name: p.name.clone(),
            team: p.team,
            blind_col: p.blind_col,
            avatar_joker: p.avatar_joker.clone(),
        })
        .collect();
    // `differentDecks` off, everyone plays the host's deck; on, each guest plays its own pick. Only with it does
    // `randomLoadout` roll each player a deck and a stake, seeded by the run seed and the player.
    let loadout = options.different_decks && options.random_loadout;
    let pool: Vec<&str> = vanilla_decks()
        .iter()
        .chain(if resolved.multiplayer_content { mp_decks() } else { &[] })
        .map(|k| k.0)
        .filter(|k| !resolved.banned.iter().chain(&resolved.banned_silent).any(|b| b == k))
        .collect();
    let per_player = (options.different_seeds || loadout).then(|| {
        let mut out = Record::new();
        for p in &players {
            let mut entry = PerPlayer::default();
            if options.different_seeds {
                const ALPHABET: &[u8; 36] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
                entry.seed = Some((0..8).map(|_| char::from(ALPHABET[rng.int(36)])).collect());
            }
            if loadout {
                let key = [entry.seed.as_deref().unwrap_or(&seed), ":loadout:", &p.id].concat();
                let mut own = Rng::from_seed(i64::from(hash_string(&key)));
                entry.deck = Some(own.pick(&pool).copied().unwrap_or("b_red").to_owned());
                entry.stake = Some(u32::try_from(own.range(1, 8)).unwrap_or(1));
            }
            out.insert(p.id.clone(), entry);
        }
        out
    });
    Ok(StartedMatch {
        run_id: inp.run_id,
        seed,
        stake: s.stake,
        mp_stake: s.mp_stake,
        deck: s.deck.clone(),
        challenge: s.challenge.clone(),
        per_player,
        queue_mode: s.queue_mode,
        shape: shape_for(s.queue_mode, false),
        ruleset: options.ruleset.clone(),
        layers: resolved.layers.clone(),
        options,
        resolved,
        roster,
        started_at: inp.now,
        host_id: s.host_id.clone(),
        content_hash: inp.content_hash,
    })
}

/// The lobby with `m` running: closed to newcomers, ready flags cleared.
pub fn start_lobby(s: &mut LobbyState, m: StartedMatch) {
    s.started = Some(m);
    s.open = false;
    s.setup = None;
    for p in &mut s.players {
        p.ready = false;
    }
    s.version += 1;
}

/// Back to the waiting room after a match (private only); ready reset.
pub fn return_to_lobby(s: &mut LobbyState) -> bool {
    if s.started.is_none() {
        return false;
    }
    s.started = None;
    s.open = true;
    s.players.retain(|p| p.connected);
    for p in &mut s.players {
        p.ready = false;
        p.catching_up = false;
    }
    s.version += 1;
    true
}

/// The seed changed by a unanimous vote: same deck and stake, new seed.
pub fn reseed_lobby(s: &mut LobbyState, seed: &str) -> bool {
    let Some(m) = s.started.as_mut().filter(|m| m.seed != seed) else { return false };
    m.seed = seed.to_owned();
    s.version += 1;
    true
}
