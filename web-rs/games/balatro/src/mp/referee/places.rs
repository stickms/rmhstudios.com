//! `referee/places.ts`: final places when deaths are pending.

use super::pending::BlindResult;
use crate::mp::types::{Id, PendingDeath};
use crate::mp::value::Record;

pub trait PlaceInfo {
    /// Has not left and has lives.
    fn alive_and_present(&self, id: &str) -> bool;
    fn left(&self, id: &str) -> bool;
    fn result(&self, id: &str, blind_key: &str) -> Option<BlindResult>;
}

pub fn place_keys(ids: &[Id], pending: &[PendingDeath], info: &impl PlaceInfo) -> Record<u64> {
    let mut keys = Record::new();
    for id in ids {
        let mut key = u64::from(!info.alive_and_present(id));
        let (mut involved, mut dropped) = (0, 0);
        for p in pending {
            let r = info.result(id, &p.blind_key);
            if *id == p.player_id || r == Some(BlindResult::Failed) {
                involved += 1;
            } else if r.is_none() && (p.out_before.contains(id) || info.left(id)) {
                dropped += 1;
            }
        }
        if involved > 0 {
            key = key.max(1 + involved);
        }
        keys.insert(id.clone(), key + 2 * dropped);
    }
    keys
}

/// Ties share a place; the next one skips.
pub fn compute_places(ids: &[Id], pending: &[PendingDeath], info: &impl PlaceInfo) -> Record<u64> {
    let keys = place_keys(ids, pending, info);
    let key = |id: &Id| keys.get(id).copied().unwrap_or(0);
    let mut places = Record::new();
    for id in ids {
        let k = key(id);
        places.insert(id.clone(), 1 + ids.iter().filter(|o| *o != id && key(o) < k).count() as u64);
    }
    places
}
