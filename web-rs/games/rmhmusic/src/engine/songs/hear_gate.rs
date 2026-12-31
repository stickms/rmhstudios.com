//! `songs/hear-gate.ts`: which notes are taken while, and just after, "Hear it" plays.

use crate::engine::input::echo_window::ECHO_TAIL_MS;
use crate::engine::input::events::Source;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hearing {
    pub started_at: f64,
    pub ends_at: f64,
    pub cancelled_at: Option<f64>,
}

/// Until when notes from `source` are held back.
pub fn input_blocked_until(h: Option<&Hearing>, source: Source) -> f64 {
    let Some(h) = h else { return f64::NEG_INFINITY };
    let end = h.cancelled_at.map_or(h.ends_at, |c| c.min(h.ends_at));
    if source == Source::Mic { end + ECHO_TAIL_MS } else { end }
}

pub fn takes_note(h: Option<&Hearing>, time: f64, source: Source) -> bool {
    match h {
        Some(heard) if time >= heard.started_at => time >= input_blocked_until(h, source),
        _ => true,
    }
}
