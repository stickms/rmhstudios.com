//! Host migration (`mp/migration.ts`): the hub alone promotes; the new host restores the referee from the newest
//! checkpoint it holds and numbers its outcomes above everything it has seen.

use super::referee::checkpoint::checkpoint_usable;
use super::referee::referee::{RebuildInfo, ref_rebuild};
use super::types::{Id, Pairing, RefCheckpoint, StartedMatch, TeamLives};
use super::value::Record;

/// Gap left between the old host's `hs` and the new host's first one.
pub const HS_MIGRATION_GAP: u64 = 10_000;

pub fn successor_hs(last_seen_hs: i64) -> u64 {
    last_seen_hs.max(0) as u64 + HS_MIGRATION_GAP
}

#[derive(Default)]
pub struct TakeoverCache {
    pub lives: Record<u32>,
    pub team_lives: Option<TeamLives>,
    /// The pairing and its ante.
    pub pairing: Option<(Pairing, u64)>,
    pub forfeited: Option<Vec<Id>>,
}

/// The checkpoint a new host restores from: the newest it holds, else a rebuild (then `true`).
pub fn takeover_checkpoint(
    match_: &StartedMatch,
    held: Option<&RefCheckpoint>,
    cache: TakeoverCache,
    at: f64,
    rng_seed: i64,
) -> (RefCheckpoint, bool) {
    if let Some(cp) = held.filter(|cp| checkpoint_usable(Some(cp), match_, 0)) {
        return (cp.clone(), false);
    }
    let info = RebuildInfo {
        at,
        rng_seed,
        lives: cache.lives,
        team_lives: cache.team_lives,
        pairing: cache.pairing,
        forfeited: cache.forfeited,
        ..Default::default()
    };
    (ref_rebuild(match_, info), true)
}
