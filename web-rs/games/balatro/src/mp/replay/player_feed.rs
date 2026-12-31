//! Feeding a log to the Lua playback driver (`player-feed.ts`): `replay_view` opens a playback and `replay_feed`
//! carries one player's events in chunks under the mailbox's limits.

use super::super::bridge_protocol::{J2L, Playing, ReplayListItem};
use super::super::seams::BridgeLike;
use super::super::types::{QueueMode, ReplayEvent};
use super::super::value::{Value, from_value};
use super::log::chunk_events_to;
use super::store::ReplayListEntry;

pub mod feed_limits {
    /// `replay_feed.events` max.
    pub const EVENTS: usize = 1024;
    /// Event bytes per message (the line limit is 64 KB).
    pub const BYTES: usize = 48 * 1024;
}

/// Prefix of a playback id that is a live (spectated) match.
pub const LIVE_PREFIX: &str = "live:";

/// `s.slice(0, max)`, never splitting a pair.
pub(super) fn slice16(s: &str, max: usize) -> String {
    let mut units = 0;
    s.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

pub fn feed_chunks(events: &[ReplayEvent]) -> Vec<Vec<ReplayEvent>> {
    chunk_events_to(events, feed_limits::EVENTS, feed_limits::BYTES)
}

/// Send `events` of `pov` to Lua. Returns the number of messages.
pub fn send_feed(bridge: &dyn BridgeLike, pov: &str, events: &[ReplayEvent]) -> usize {
    let mut n = 0;
    for chunk in feed_chunks(events) {
        bridge.send(&J2L::ReplayFeed { pov: pov.to_owned(), events: chunk });
        n += 1;
    }
    n
}

/// Open a playback in Lua (`replay_view.playing`).
pub fn send_open(bridge: &dyn BridgeLike, id: &str, pov: &str, len: usize, speed: Option<f64>) {
    let playing = Playing { id: slice16(id, 64), pov: pov.to_owned(), pos: 0.0, len: len as f64 };
    bridge.send(&J2L::ReplayView { list: None, playing: Some(Some(playing)), speed });
}

/// The My Replays list for Lua (newest first, at most 30). A row with a queue mode this build does not know is left
/// out, where the TypeScript's mailbox would refuse the whole list.
pub fn send_list(bridge: &dyn BridgeLike, list: &[ReplayListEntry]) {
    let rows = list
        .iter()
        .take(30)
        .filter_map(|e| {
            Some(ReplayListItem {
                id: slice16(&e.id, 64),
                at: e.at,
                queue_mode: from_value::<QueueMode>(&Value::Str(e.queue_mode.clone()))?,
                ruleset: e.ruleset.clone(),
                players: e.players.iter().take(16).map(|p| slice16(p, 64)).collect(),
                result: e.result,
            })
        })
        .collect();
    bridge.send(&J2L::ReplayView { list: Some(rows), playing: None, speed: None });
}
