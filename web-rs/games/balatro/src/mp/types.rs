//! The domain types (`mp/types.ts`). The checks of the zod schemas are [`super::schema`]'s; ids are account user ids.

use kit::json;
use serde::{Deserialize, Serialize};

use super::value::{Record, Value, present};
pub use crate::net::events::{LobbyKind, QueueMode, Role as PlayerRole};

pub type Id = String;
/// `%.17g` as Lua writes it, or `inf`/`-inf`.
pub type ScoreStr = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
    A,
    B,
    #[serde(rename = "HUNTER")]
    Hunter,
    #[serde(rename = "RUNNER")]
    Runner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeamAB {
    A,
    B,
}

pub const MP_STAKES: [MpStake; 10] = {
    use MpStake::*;
    [Planet, Spectral, Spectralplus, Plastic, Pebble, Ferrite, Pyrite, Jade, Crystal, Antimatter]
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MpStake {
    Planet,
    Spectral,
    Spectralplus,
    Plastic,
    Pebble,
    Ferrite,
    Pyrite,
    Jade,
    Crystal,
    Antimatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OptionalPack {
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlindSlot {
    Small,
    Big,
    Boss,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    pub nemesis_pairing: bool,
    pub manhunt: bool,
    pub team_based: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<bool>,
}

/// `LOBBY_OPTION_KEYS`, in schema order.
pub const LOBBY_OPTION_KEYS: [&str; 25] = [
    "ruleset",
    "gamemode",
    "trapCards",
    "manhuntHunterLives",
    "startingLives",
    "pvpStartRound",
    "timer",
    "timerBaseSeconds",
    "timerIncrementSeconds",
    "timerForgiveness",
    "pvpCountdownSeconds",
    "deathOnRoundLoss",
    "goldOnLifeLoss",
    "noGoldOnRoundLoss",
    "customSeed",
    "theOrder",
    "hideScoreUntilPlayed",
    "previewDisabled",
    "normalBosses",
    "differentSeeds",
    "differentDecks",
    "randomLoadout",
    "multiplayerJokers",
    "modifierLayers",
    "seatGraceMs",
];

pub const GAMEMODE: &str = "gamemode_mp_attrition";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyOptions {
    pub ruleset: String,
    /// Always [`GAMEMODE`].
    pub gamemode: String,
    pub trap_cards: bool,
    pub manhunt_hunter_lives: u32,
    pub starting_lives: u32,
    pub pvp_start_round: u32,
    pub timer: bool,
    pub timer_base_seconds: u32,
    pub timer_increment_seconds: u32,
    pub timer_forgiveness: u32,
    pub pvp_countdown_seconds: u32,
    pub death_on_round_loss: bool,
    pub gold_on_life_loss: bool,
    pub no_gold_on_round_loss: bool,
    /// `random` or a fixed seed.
    pub custom_seed: String,
    pub the_order: bool,
    pub hide_score_until_played: bool,
    pub preview_disabled: bool,
    pub normal_bosses: bool,
    pub different_seeds: bool,
    pub different_decks: bool,
    pub random_loadout: bool,
    pub multiplayer_jokers: bool,
    pub modifier_layers: Vec<String>,
    pub seat_grace_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Comeback {
    Default,
    Majorleague,
    Sandbox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RulesetTimerMode {
    Default,
    Pressure,
    NoAnimation,
    Speedlatro,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedFlags {
    pub the_order: bool,
    pub enemy_location_disabled: bool,
    pub timer_display_threshold: Option<f64>,
    pub comeback: Comeback,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedTimer {
    pub enabled: bool,
    pub base: f64,
    pub increment: f64,
    pub forgiveness: i64,
    pub pvp_base: Option<f64>,
    pub pvp_hand_increment: f64,
    pub mode: RulesetTimerMode,
    pub pressure_plus_hand: f64,
    pub countdown: f64,
    pub mult: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedRuleset {
    pub key: String,
    pub layers: Vec<String>,
    pub multiplayer_content: bool,
    pub banned: Vec<String>,
    pub banned_silent: Vec<String>,
    pub included: Vec<String>,
    pub reworked: Vec<String>,
    pub spectral_banned_enhancements: Vec<String>,
    pub stickers: Vec<String>,
    /// Numbers, flags and short strings.
    pub game_modifiers: Record<Value>,
    pub starting_params: Record<f64>,
    pub setup_hooks: Vec<String>,
    pub flags: ResolvedFlags,
    pub timer: ResolvedTimer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterEntry {
    pub id: Id,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Team>,
    pub blind_col: u32,
    pub avatar_joker: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PerPlayer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stake: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedMatch {
    pub run_id: String,
    pub seed: String,
    pub stake: u32,
    pub mp_stake: Option<MpStake>,
    pub deck: String,
    pub challenge: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_player: Option<Record<PerPlayer>>,
    pub queue_mode: QueueMode,
    pub shape: Shape,
    pub ruleset: String,
    pub layers: Vec<String>,
    pub options: LobbyOptions,
    pub resolved: ResolvedRuleset,
    pub roster: Vec<RosterEntry>,
    pub started_at: f64,
    pub host_id: Id,
    pub content_hash: String,
}

/* ─── Setup view ─────────────────────────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetupOption {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TileState {
    Open,
    Banned,
    Picked,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftTile {
    pub deck: String,
    pub stake: u32,
    pub state: TileState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupKind {
    RulesetVote,
    TrapVote,
    Draft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SetupPhase {
    Voting,
    Rolling,
    Reveal,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DraftAction {
    Ban,
    Pick,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftView {
    pub tiles: Vec<DraftTile>,
    pub actor: Option<Id>,
    pub action: DraftAction,
    pub remaining: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupView {
    pub step_id: String,
    pub kind: SetupKind,
    pub phase: SetupPhase,
    pub ms_left: u64,
    pub options: Vec<SetupOption>,
    pub voted: u64,
    pub voters: u64,
    pub result: Option<String>,
    pub draft: Option<DraftView>,
}

/* ─── Game events (Lua to referee) ───────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum GameEvent {
    SetAnte {
        ante: u64,
    },
    NewRound,
    ReadyBlind {
        starting_hands: u32,
    },
    UnreadyBlind,
    PlayHand {
        score: ScoreStr,
        hands_left: u32,
        skips: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lives: Option<u32>,
    },
    Skip {
        skips: u64,
        score: ScoreStr,
        hands_left: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lives: Option<u32>,
    },
    BlindResult {
        ante: u64,
        blind: BlindSlot,
        beaten: bool,
    },
    FailRound,
    FailTimer,
    FailPvpTimer,
    FurthestBlind {
        value: u64,
    },
    RedeemAnteVoucher,
    Forfeit,
    SeedVote,
    DrawVote,
    ResultRequest,
}

/* ─── Referee outputs ────────────────────────────────────────────────────── */

/// User id to user id, or `''` for nobody.
pub type Pairing = Record<String>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamScores {
    #[serde(rename = "A")]
    pub a: ScoreStr,
    #[serde(rename = "B")]
    pub b: ScoreStr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoteKind {
    Seed,
    Draw,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum RefMsg {
    PlayerLives {
        /// Or `*all*`.
        player_id: String,
        lives: u32,
        /// Only ever 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lost: Option<u8>,
    },
    TeamLives {
        team_id: TeamAB,
        lives: u32,
    },
    TeamRoster {
        roster: Record<Team>,
    },
    NemesisPairing {
        pairing: Pairing,
        ante: u64,
    },
    TeamCardTarget {
        pairing: Pairing,
    },
    RoyaleTarget {
        targets: Pairing,
    },
    ManhuntTarget {
        target_id: String,
    },
    TeamScoreBoard {
        team_scores: TeamScores,
    },
    StartBlind {
        first_player: String,
        starting_hands: Record<u32>,
    },
    TimerHandLost {
        player_id: Id,
    },
    EndPvp {
        loser_id: String,
        pvp_timer_lost: bool,
    },
    DeathPending {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        player_id: Option<Id>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opponent_id: Option<Id>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        team_id: Option<Team>,
        blind_key: String,
    },
    Eliminated {
        player_id: Id,
    },
    Win {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        winner_id: Option<Id>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        winner_team_id: Option<Team>,
        /// Only ever true.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        draw: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        places: Option<Record<u64>>,
    },
    PlayerWon {
        player_id: Id,
    },
    Reseed {
        seed: String,
    },
    Speedrun {
        player_id: Id,
    },
    VoteProgress {
        kind: VoteKind,
        k: u64,
        n: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RefOutput {
    /// A user id, or `*`.
    pub to: String,
    pub msg: RefMsg,
}

/* ─── Referee checkpoint and inputs ──────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDeath {
    pub player_id: Id,
    /// `<ante>:<Small|Big|Boss>`
    pub blind_key: String,
    pub out_before: Vec<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamPending {
    pub team: Team,
    pub blind_key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefPlayer {
    pub score: ScoreStr,
    pub highest: ScoreStr,
    pub hands: u32,
    pub lives: u32,
    pub skips: u64,
    pub ante: u64,
    pub furthest: u64,
    /// 0 or 1, like the three below and `forfeited`.
    pub played: u8,
    pub ready: u8,
    pub first: u8,
    pub blocker: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Team>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_blind: Option<String>,
    pub forfeited: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_at: Option<f64>,
    pub starting_hands: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamLives {
    #[serde(rename = "A", default, skip_serializing_if = "Option::is_none")]
    pub a: Option<u32>,
    #[serde(rename = "B", default, skip_serializing_if = "Option::is_none")]
    pub b: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlindOutcome {
    #[serde(rename = "B")]
    Beaten,
    #[serde(rename = "F")]
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Votes {
    pub seed: Vec<Id>,
    pub draw: Vec<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefCheckpoint {
    /// Always 1.
    pub v: u8,
    pub run_id: String,
    pub seq: u64,
    pub players: Record<RefPlayer>,
    pub pairing: Pairing,
    pub pairing_ante: u64,
    pub used_pairs: Vec<String>,
    pub last_bye: Option<Id>,
    pub team_lives: TeamLives,
    pub team_card_targets: Pairing,
    pub eliminated: Vec<Id>,
    pub pending: Vec<PendingDeath>,
    pub team_pending: Option<TeamPending>,
    /// `<ante>:<blind>` to each player's outcome.
    pub blind_results: Record<Record<BlindOutcome>>,
    pub votes: Votes,
    pub last_outcome: Option<RefMsg>,
    pub win_sent_at: Vec<f64>,
    /// Any safe integer: take it modulo 2^32 ([`super::rng::rng_state`]).
    pub rng_state: i64,
    pub started_at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefPresence {
    Away,
    Back,
    Left,
    Rejoined,
    GraceExpired,
    CatchupExpired,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum RefInput {
    Reset {
        at: f64,
        #[serde(rename = "match")]
        started: Box<StartedMatch>,
        #[serde(rename = "rngSeed")]
        rng_seed: i64,
    },
    Event {
        at: f64,
        from: Id,
        e: GameEvent,
    },
    Presence {
        at: f64,
        id: Id,
        status: RefPresence,
    },
    Tick {
        at: f64,
    },
    /// Takeover after host migration.
    Restore {
        at: f64,
        checkpoint: Box<RefCheckpoint>,
        present: Vec<Id>,
    },
}

/// One referee step.
#[derive(Clone, Debug)]
pub struct RefStep<S> {
    pub state: S,
    pub out: Vec<RefOutput>,
    /// Some iff the state changed.
    pub checkpoint: Option<RefCheckpoint>,
    /// The next tick needed: win re-sends, vote expiry.
    pub wake_at: Option<f64>,
    pub over: Option<RefMsg>,
}

/* ─── Lobby state ────────────────────────────────────────────────────────── */

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnKind {
    Direct,
    Turn,
    Relay,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyPlayer {
    pub id: Id,
    pub name: String,
    pub avatar_url: Option<String>,
    pub avatar_joker: String,
    pub blind_col: u32,
    pub joined_at: f64,
    pub ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Team>,
    pub connected: bool,
    pub away: bool,
    pub catching_up: bool,
    pub role: PlayerRole,
    pub conn: ConnKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packs: Option<Vec<OptionalPack>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyState {
    pub code: String,
    pub kind: LobbyKind,
    pub queue_mode: QueueMode,
    pub host_id: Id,
    pub successor_id: Option<Id>,
    pub version: u64,
    pub open: bool,
    pub players: Vec<LobbyPlayer>,
    pub options: LobbyOptions,
    pub deck: String,
    pub stake: u32,
    pub mp_stake: Option<MpStake>,
    pub challenge: Option<String>,
    pub started: Option<StartedMatch>,
    pub setup: Option<SetupView>,
    pub kicked: Vec<Id>,
    /// User id to the runId they forfeited.
    pub forfeited: Record<String>,
}

/* ─── Results, cards, replays ────────────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HandResult {
    pub ante: u64,
    pub score: ScoreStr,
    pub hands_left: u32,
    pub skips: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lives: Option<u32>,
    /// Host receive time, ms since the match started.
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JokerSummary {
    pub key: String,
    pub edition: Option<String>,
    pub eternal: bool,
    pub perishable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerResult {
    pub jokers: Vec<JokerSummary>,
    pub deck_back: String,
    pub highest_pvp_score: ScoreStr,
    pub interim: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    Foil,
    Holo,
    Polychrome,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seal {
    Red,
    Blue,
    Gold,
    Purple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Suit {
    Hearts,
    Diamonds,
    Clubs,
    Spades,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardFront {
    pub suit: Suit,
    /// `2`…`10`, `Jack`, `Queen`, `King`, `Ace`.
    pub rank: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SafeCard {
    pub key: String,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub edition: Option<Option<Edition>>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub seal: Option<Option<Seal>>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub enhancement: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<CardFront>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eternal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perishable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rental: Option<bool>,
    /// Numbers, short strings and flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Record<Value>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayOp {
    MatchManifest,
    LobbyInfo,
    RunInfo,
    Manifest,
    End,
    Chk,
    MoneyDelta,
    Sell,
    Cashout,
    Reroll,
    HandScored,
    Buy,
    OpenPack,
    Voucher,
    Use,
    PackPick,
    PackSkip,
    Reorder,
    Play,
    Discard,
    SelectBlind,
    SkipBlind,
    LeaveShop,
    ReadyBlind,
    SetAnteKey,
    HandResult,
    RoundDollars,
    NetPizza,
    NetMagnet,
    LifeLost,
    NetTrap,
    NetIn,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayEvent {
    /// Per-player monotonic index.
    pub i: u64,
    /// ms since the run started.
    pub t: f64,
    pub op: ReplayOp,
    pub d: Record<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayBatch {
    pub id: Id,
    pub run_id: String,
    pub events: Vec<ReplayEvent>,
}

/// A unit enum as its string: `QueueMode::PvpRoyale` is `pvp_royale`.
pub fn name_of<T: Serialize>(value: &T) -> String {
    json::write(value).unwrap_or_default().trim_matches('"').to_owned()
}
