//! `events.ts`: Counter-Strike's events beside the shared ones. They cross the wire as they are.

use source_sim::Vec3;
use source_sim::events::SimEvent;
use source_sim::game::world::World;
use source_sim::net::event_codec::{Value, WireEvent};

/// A `cs_*` event being filled in; what is not set is left out, as on the wire.
pub struct CsEvent(WireEvent);

impl CsEvent {
    fn new(kind: &str) -> Self {
        Self(WireEvent::new(kind))
    }

    /// `match_start`, `freeze`, `live`, `halftime` or `end`.
    pub fn round(kind: &str, round: f64) -> Self {
        Self::new("cs_round").with("kind", kind).with("round", round)
    }

    /// `pickup`, `dropped`, `planted`, `defused`, `exploded`, `defuse_start` or `defuse_abort`.
    pub fn bomb(kind: &str, player: i32) -> Self {
        Self::new("cs_bomb").with("kind", kind).with("player", player)
    }

    /// To the player alone.
    pub fn money(player: i32, amount: f64, total: f64, reason: &str) -> Self {
        let e = Self::new("cs_money").with("to", player).with("player", player);
        e.with("amount", amount).with("total", total).with("reason", reason)
    }

    /// To the player alone.
    pub fn buy(player: i32, item: &str, ok: bool) -> Self {
        Self::new("cs_buy").with("to", player).with("player", player).with("item", item).with("ok", ok)
    }

    /// `entity`, `site`, `pos`, `team` (a bomb's is who is told), `winner`, `reason`, `price` …
    #[must_use]
    pub fn with(self, key: &str, value: impl Into<Value>) -> Self {
        Self(self.0.with(key, value))
    }

    pub fn at(self, pos: Vec3) -> Self {
        self.with("pos", pos)
    }

    pub fn emit(self, world: &mut World) {
        world.events.push(SimEvent::Other(Box::new(self.0)));
    }
}
