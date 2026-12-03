//! The boundary between the server and whatever moves the market (simulation + agents). The server
//! owns the [`Exchange`] (so every order, member or bot, is journaled) and lends it to the driver.
//!
//! Round 3 plugs the real `rmx-sim` `Market` in behind [`MarketDriver`]; [`StandIn`] runs the value
//! simulator only (news, no agents) so the server runs and tests now.

use rmx_core::{AccountId, Cents, Ts};
use rmx_sim::{Simulator, STEP_MS};
use serde::{Deserialize, Serialize};

use crate::exchange::Exchange;

/// Bot account ids start here, far above the member ids `exchange_account.id` (BIGSERIAL) hands out.
pub const BOT_ACCOUNT_BASE: AccountId = 1 << 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct News {
    pub ts: Ts,
    pub symbols: Vec<String>,
    pub headline: String,
}

/// Public stats of one market-making firm (spec "Market-making firms"). Never positions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FirmStats {
    /// Stable slug, e.g. `rmh-river`.
    pub id: String,
    pub name: String,
    pub instruments: Vec<String>,
    pub equity: Cents,
    pub pnl_day: Cents,
    pub pnl_season: Cents,
    /// Notional traded this season, cents.
    pub volume: Cents,
    /// Share of all traded notional this season, basis points.
    pub market_share_bp: i64,
    /// Average quoted spread, basis points.
    pub avg_spread_bp: f64,
}

pub trait MarketDriver: Send {
    /// Steps the simulation and agents up to `now`. Agents trade only through `ex`; inside this call
    /// `Venue::drain_events` on `ex` returns every event since the previous call (undrained ones are
    /// dropped afterwards). Returns the news published in this step.
    fn advance(&mut self, ex: &mut Exchange, now: Ts) -> Vec<News>;

    /// Live stats; the server publishes them 15 minutes late.
    fn firm_stats(&self, ex: &Exchange) -> Vec<FirmStats>;

    /// Bot accounts the driver trades with (each `>= BOT_ACCOUNT_BASE`) and the firm each belongs to, so
    /// the server can give them `exchange_account` rows (`is_bot`, `firm_id`).
    fn bot_accounts(&self) -> Vec<(AccountId, Option<String>)>;

    /// A new season: redraw every hidden parameter from `seed` and (re)endow bot accounts through `ex`.
    fn start_season(&mut self, ex: &mut Exchange, seed: u64, now: Ts);

    /// Driver state for the server snapshot.
    fn snapshot(&self) -> serde_json::Value;

    /// Restore after a restart. `ex` is already recovered (snapshot + journal), so it may be newer than
    /// `state`: reconcile resting orders against it.
    fn restore(&mut self, state: serde_json::Value, ex: &Exchange, seed: u64, now: Ts);
}

/// Value simulator only: publishes its news, places no orders.
pub struct StandIn {
    sim: Simulator,
    seed: u64,
}

/// A stall longer than this restarts the value path instead of replaying it step by step.
const MAX_CATCH_UP_MS: Ts = 60_000;

impl StandIn {
    pub fn new(seed: u64, now: Ts) -> Self {
        StandIn { sim: Simulator::new(seed, now), seed }
    }
}

impl MarketDriver for StandIn {
    fn advance(&mut self, ex: &mut Exchange, now: Ts) -> Vec<News> {
        use rmx_core::Venue;
        ex.drain_events();
        if now - self.sim.ts() > MAX_CATCH_UP_MS {
            // shortcut: the stand-in restarts its value path after a stall; the real driver catches up.
            self.sim = Simulator::new(self.seed, now);
        }
        let mut news = Vec::new();
        while self.sim.ts() + STEP_MS <= now {
            for n in self.sim.step().news {
                news.push(News {
                    ts: n.ts,
                    symbols: n.symbols.iter().map(|s| s.to_string()).collect(),
                    headline: n.headline,
                });
            }
        }
        news
    }

    fn firm_stats(&self, _ex: &Exchange) -> Vec<FirmStats> {
        Vec::new()
    }

    fn bot_accounts(&self) -> Vec<(AccountId, Option<String>)> {
        Vec::new()
    }

    fn start_season(&mut self, _ex: &mut Exchange, seed: u64, now: Ts) {
        *self = StandIn::new(seed, now);
    }

    fn snapshot(&self) -> serde_json::Value {
        serde_json::Value::Null
    }

    fn restore(&mut self, _state: serde_json::Value, _ex: &Exchange, seed: u64, now: Ts) {
        *self = StandIn::new(seed, now);
    }
}
