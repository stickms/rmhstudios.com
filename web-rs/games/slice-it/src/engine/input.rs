//! Key bindings and ghosting (`input.ts`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keybinds {
    pub lane1: String,
    pub lane2: String,
}

impl Default for Keybinds {
    fn default() -> Self {
        Self { lane1: "ArrowLeft".into(), lane2: "ArrowRight".into() }
    }
}

/// Every key bound to a lane, the primary first.
pub fn binds_for_lane<'a>(keybinds: &'a Keybinds, extra: &'a [Vec<String>], lane: usize) -> Vec<&'a str> {
    let primary = if lane == 0 { &keybinds.lane1 } else { &keybinds.lane2 };
    let mut out: Vec<&str> = Vec::new();
    for key in std::iter::once(primary).chain(extra.get(lane).into_iter().flatten()) {
        if !key.is_empty() && !out.contains(&key.as_str()) {
            out.push(key);
        }
    }
    out
}

/// The lane of a key (`KeyboardEvent.code`); lane 0 wins a key bound to both.
pub fn lane_for_key(keybinds: &Keybinds, extra: &[Vec<String>], key: &str) -> Option<usize> {
    (0..2).find(|&lane| binds_for_lane(keybinds, extra, lane).contains(&key))
}

pub fn conflicting_binds<'a>(keybinds: &'a Keybinds, extra: &'a [Vec<String>]) -> Vec<&'a str> {
    let zero = binds_for_lane(keybinds, extra, 0);
    binds_for_lane(keybinds, extra, 1).into_iter().filter(|key| zero.contains(key)).collect()
}

/// The keys asked for that never arrived; none means all registered (`evaluateGhosting`).
pub fn missing_keys<'a>(requested: &[&'a str], seen: &[&str]) -> Vec<&'a str> {
    requested.iter().copied().filter(|key| !seen.contains(key)).collect()
}

pub const GHOST_SAFE_KEYS: [&str; 7] =
    ["ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "Space", "ArrowLeft", "ArrowRight"];

pub fn suggest_ghost_safe(taken: &[&str]) -> Vec<&'static str> {
    GHOST_SAFE_KEYS.into_iter().filter(|key| !taken.contains(key)).collect()
}
