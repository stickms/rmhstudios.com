//! The player's side (lib/tf2-game/{client,audio,console}). See docs/rust-source.md.

pub mod audio;

use source_render::scene::Scene;
use source_sim::events::SimEvent;
use source_sim::types::UserCmd;

/// Where the client's frames come from: a predicted world over the network, or one run here (offline, one player).
pub trait GameFeed {
    /// The player's input for a tick.
    fn command(&mut self, cmd: UserCmd);
    /// Moves on by `dt` seconds of real time and fills the frame to draw.
    fn frame(&mut self, dt: f64, out: &mut Scene);
    /// What happened since the last call.
    fn drain_events(&mut self, into: &mut Vec<SimEvent>);
}
