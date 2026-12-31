//! When things happened, for what the game moves by its own clock: the flash of a point that was taken, the portraits
//! that drop, the seconds that a timer got. The state says what is; this watches it go by.

use std::collections::BTreeMap;

use source_formats::math::js;
use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};

use crate::hud::State;
use crate::hud::state::{Mode, RoundState, ScoreRow, Timer};

/// How long the seconds that a timer got float beside it (`delta_lifetime`).
pub const ADDED_SECONDS: f64 = 1.5;
/// The credits on the counter run after the real ones, a step each time.
const CREDIT_TICK: f64 = 0.05;
/// More than a mission gives, so that a number nobody meant cannot keep the counter busy.
const MOST_TICKS: usize = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerMoments {
    pub dead: bool,
    /// When he last died or came back. None before either was seen.
    pub changed_at: Option<f64>,
    /// The class he died as, which is what the portrait of a dead enemy shows. 0 when nobody saw it.
    pub died_as: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointMoments {
    pub capping_since: Option<f64>,
    pub captured_at: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Added {
    pub at: f64,
    pub seconds: f64,
}

/// To every HUD but his own a Spy who plays dead is dead.
pub fn looks_dead(row: &ScoreRow) -> bool {
    row.dead || row.feigning
}

/// What of a state the next one is compared with.
#[derive(Clone, Debug, Default)]
struct Before {
    now: f64,
    map: String,
    round_state: RoundState,
    /// The number of each point, who has it and who takes it.
    points: Vec<(i32, i32, i32)>,
    speeds: Vec<f64>,
    timer: Option<Timer>,
    koth: Option<(i32, f64, f64)>,
    has_mvm: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Moments {
    pub players: BTreeMap<i32, PlayerMoments>,
    pub points: BTreeMap<i32, PointMoments>,
    /// When each cart last began to move.
    pub carts: Vec<Option<f64>>,
    /// To the clock of the round, and to RED's and BLU's.
    pub added: [Vec<Added>; 3],
    /// When the words of what to do came up in this round.
    pub goal_at: Option<f64>,
    pub stalemate_at: Option<f64>,
    /// King of the Hill: when the other clock began to run.
    pub clock_changed_at: Option<f64>,
    pub credits: f64,
    credits_tick: f64,
    before: Option<Before>,
}

impl Moments {
    /// The next state, once each, before anything is drawn from it.
    pub fn observe(&mut self, state: &State) {
        let other = |before: &Before| state.now < before.now || state.round.map != before.map;
        if self.before.as_ref().is_some_and(other) {
            *self = Self { credits_tick: self.credits_tick, ..Self::default() };
        }
        let before = self.before.take();
        self.players(state);
        self.points(before.as_ref(), state);
        self.carts(before.as_ref(), state);
        self.clocks(before.as_ref(), state);
        self.round(before.as_ref(), state);
        self.credits(before.as_ref(), state);
        let round = &state.round;
        self.before = Some(Before {
            now: state.now,
            map: round.map.clone(),
            round_state: round.round_state,
            points: round.control_points.iter().map(|one| (one.index, one.owner, one.capping_team)).collect(),
            speeds: round.payloads.iter().map(|cart| cart.speed_level).collect(),
            timer: round.timer.clone(),
            koth: round.koth.as_ref().map(|koth| (koth.active, koth.red, koth.blue)),
            has_mvm: state.mvm.is_some(),
        });
    }

    fn players(&mut self, state: &State) {
        for row in &state.scoreboard {
            let dead = looks_dead(row);
            let first = PlayerMoments { dead, ..PlayerMoments::default() };
            let was = self.players.entry(row.id).or_insert(first);
            if was.dead != dead {
                was.dead = dead;
                was.changed_at = Some(state.now);
                if dead {
                    was.died_as = row.cls;
                }
            }
        }
        self.players.retain(|id, _| state.scoreboard.iter().any(|row| row.id == *id));
    }

    fn points(&mut self, before: Option<&Before>, state: &State) {
        for point in &state.round.control_points {
            let was = before.and_then(|before| before.points.iter().find(|was| was.0 == point.index));
            let own = self.points.entry(point.index).or_default();
            if point.capping_team == 0 {
                own.capping_since = None;
            } else if was.is_none_or(|was| was.2 != point.capping_team) {
                own.capping_since = Some(state.now);
            }
            if let Some((_, _, capping)) = was.filter(|was| was.1 != point.owner) {
                // A new round gives the points back. Only one that was being taken was taken.
                let taken =
                    point.owner != 0 && state.round.round_state != RoundState::Preround && *capping == point.owner;
                own.captured_at = taken.then_some(state.now);
            }
        }
    }

    fn carts(&mut self, before: Option<&Before>, state: &State) {
        self.carts.resize(state.round.payloads.len(), None);
        for (at, cart) in state.round.payloads.iter().enumerate() {
            let stood = before.and_then(|before| before.speeds.get(at)).is_some_and(|speed| *speed == 0.0);
            if stood && cart.speed_level > 0.0 {
                self.carts[at] = Some(state.now);
            }
        }
    }

    fn clocks(&mut self, before: Option<&Before>, state: &State) {
        let running = |state: RoundState| state == RoundState::Running;
        let runs = before.is_some_and(|before| running(before.round_state)) && running(state.round.round_state);
        let passed = before.map_or(0.0, |before| state.now - before.now);
        let koth = state.round.koth.as_ref();
        let was_koth = before.and_then(|before| before.koth);
        if let (Some((active, ..)), Some(koth)) = (was_koth, koth)
            && active != koth.active
        {
            self.clock_changed_at = Some(state.now);
        }
        let timer = state.round.timer.as_ref();
        let same = |was: &&Timer| timer.is_some_and(|timer| was.id == timer.id && was.setup == timer.setup);
        let was_timer = before.and_then(|before| before.timer.as_ref()).filter(same);
        let times = [
            (was_timer.map(|was| was.remaining), timer.map(|timer| timer.remaining)),
            (was_koth.map(|was| was.1), koth.map(|koth| koth.red)),
            (was_koth.map(|was| was.2), koth.map(|koth| koth.blue)),
        ];
        for (list, (from, to)) in self.added.iter_mut().zip(times) {
            let old = list.iter().take_while(|one| state.now - one.at > ADDED_SECONDS).count();
            list.drain(..old);
            let (Some(from), Some(to)) = (from.filter(|_| runs), to) else { continue };
            // Time runs down between two states, or stands still while the clock does.
            let jump = to - from;
            let seconds = js::round(if jump > 0.0 {
                jump + if from > 0.0 { passed } else { 0.0 }
            } else {
                (jump + passed).min(0.0)
            });
            if seconds >= 1.0 || seconds <= -2.0 {
                list.push(Added { at: state.now, seconds });
            }
        }
    }

    fn round(&mut self, before: Option<&Before>, state: &State) {
        let round = &state.round;
        if round.round_state == RoundState::Stalemate && round.mode != Mode::Arena {
            if before.is_some_and(|before| before.round_state != RoundState::Stalemate) {
                self.stalemate_at = Some(state.now);
            }
        } else {
            self.stalemate_at = None;
        }
        // `CHudTeamGoal`: once in a round, from when the player is in it.
        if !matches!(round.round_state, RoundState::Preround | RoundState::Running) {
            self.goal_at = None;
        } else if self.goal_at.is_none() && goal(state).is_some() && state.local.as_ref().is_some_and(|own| own.alive) {
            self.goal_at = Some(state.now);
        }
    }

    /// `CCurrencyStatusPanel::UpdateHUD`: every 50 ms a hundred, ten or one nearer.
    fn credits(&mut self, before: Option<&Before>, state: &State) {
        let goal = state.mvm.as_ref().map(|mvm| mvm.credits);
        if goal.is_none() || !before.is_some_and(|before| before.has_mvm) || state.freezecam.is_some() {
            self.credits_tick = state.now;
        }
        let Some(goal) = goal.filter(|_| state.freezecam.is_none()) else { return };
        for _ in 0..MOST_TICKS {
            if state.now - self.credits_tick < CREDIT_TICK || self.credits == goal {
                break;
            }
            let left = (goal - self.credits).abs();
            let step = if left > 100.0 {
                100.0
            } else if left > 10.0 {
                10.0
            } else {
                1.0
            };
            self.credits += js::sign(goal - self.credits) * step;
            self.credits_tick += CREDIT_TICK;
        }
        if self.credits == goal {
            self.credits_tick = state.now;
        }
    }
}

/// What the player's team is to do, and whether that is to defend or to attack.
pub fn goal(state: &State) -> Option<(&str, i32)> {
    let goals = state.round.goals.as_ref()?;
    let (goal, role) = match state.local.as_ref()?.team {
        TF_TEAM_RED => (&goals.red, goals.red_role),
        TF_TEAM_BLUE => (&goals.blue, goals.blue_role),
        _ => return None,
    };
    (!goal.is_empty()).then_some((goal, role))
}
