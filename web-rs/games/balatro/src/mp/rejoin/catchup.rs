//! The localStorage hint `rmh-balatro-mp-rejoin` (= runId), set while this player holds a seat in a running match
//! (`rejoin/catchup.ts`).

use super::super::history::{KeyValue, kv_get, kv_set};
use crate::net::limits::balatro;

pub use crate::engine::pack::MP_REJOIN_HINT_KEY as REJOIN_HINT_KEY;

pub const CATCH_UP_LIMIT_MS: f64 = balatro::CATCH_UP_LIMIT_MS as f64;

pub fn rejoin_hint(kv: Option<&dyn KeyValue>) -> Option<String> {
    let v = kv_get(kv, REJOIN_HINT_KEY)?;
    let good = (1..=32).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    good.then_some(v)
}

pub fn set_rejoin_hint(kv: Option<&dyn KeyValue>, run_id: Option<&str>) {
    kv_set(kv, REJOIN_HINT_KEY, run_id);
}
