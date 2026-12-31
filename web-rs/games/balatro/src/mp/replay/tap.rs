//! The seam between the runtime's lobby roles and replays and spectating (`tap.ts`). The runtime holds one
//! [`ReplayTap`] (set by [`super::attach`]); without it the roles behave as before.

use super::super::types::StartedMatch;
pub use super::super::wire::Log as LogBatch;

/// `send(from, batch)`: false when the link refused the frame.
pub type CatchUpSend = Box<dyn FnMut(&str, &LogBatch) -> bool>;

pub trait ReplayTap {
    /// A player's `log` batch arrived over P2P (the host stamped `from`). `from` may be this peer itself: a crash
    /// rejoiner's catch-up carries its own log so far.
    fn peer_log(&self, from: &str, d: &LogBatch);
    /// Host: send a mid-match joiner every log held for `run_id`, paced to the receiver's `log` rate limit.
    fn catch_up(&self, run_id: &str, send: CatchUpSend);
    /// Host: how many events of `id`'s log are held contiguously (a crash rejoiner's `welcome.logNext`).
    fn log_length(&self, run_id: &str, id: &str) -> Option<u32>;
    /// Spectator: the match being watched.
    fn spectate(&self, m: &StartedMatch);
}
