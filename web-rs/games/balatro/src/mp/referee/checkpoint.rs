//! `referee/checkpoint.ts`: the referee's state written down, so that a new host can go on.

use kit::json;

use super::referee::{RefState, ref_from_checkpoint};
use crate::mp::types::{Id, RefCheckpoint, StartedMatch};
use crate::mp::value::Value;
use crate::mp::wire_codec::parse_ref_checkpoint;

pub fn serialize_checkpoint(cp: &RefCheckpoint) -> String {
    json::write(cp).unwrap_or_default()
}

/// An untrusted checkpoint, checked.
pub fn parse_checkpoint(raw: &Value) -> Option<RefCheckpoint> {
    parse_ref_checkpoint(raw)
}

pub fn deserialize_checkpoint(text: &str) -> Option<RefCheckpoint> {
    parse_ref_checkpoint(&Value::parse(text)?)
}

/// The same run, and no older than what is held.
pub fn checkpoint_usable(cp: Option<&RefCheckpoint>, started: &StartedMatch, min_seq: u64) -> bool {
    cp.is_some_and(|cp| cp.run_id == started.run_id && cp.seq >= min_seq)
}

/// The newer of two for one run.
pub fn newer_checkpoint<'a>(a: Option<&'a RefCheckpoint>, b: Option<&'a RefCheckpoint>) -> Option<&'a RefCheckpoint> {
    match (a, b) {
        (Some(a), Some(b)) if a.run_id == b.run_id => Some(if b.seq > a.seq { b } else { a }),
        (a, b) => b.or(a),
    }
}

/// What a takeover does.
pub fn round_trip_state(state: &RefState, present: &[Id]) -> Option<RefState> {
    let cp = deserialize_checkpoint(&serialize_checkpoint(&state.cp))?;
    Some(ref_from_checkpoint(&state.match_, &cp, present))
}
