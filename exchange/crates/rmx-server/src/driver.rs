//! The boundary between the server and whatever moves the market (simulation + agents). The server
//! owns the engine (so every order, member or bot, is journaled through the engine's input log) and
//! lends it to the driver for each call.
//!
//! [`SimMarket`] is the real driver: `rmx-sim`'s [`Market`] (value model, firms, background traders)
//! with the server's engine swapped into it for the length of each call.

use rmx_core::{AccountId, Cents, Engine, Event, Seq, SymbolId, Ts, Venue, INSTRUMENTS};
use rmx_sim::Market;
use serde::{Deserialize, Serialize};

/// Bot account ids start here, far above the member ids `exchange_account.id` (BIGSERIAL) hands out.
pub use rmx_sim::BOT_ACCOUNT_BASE;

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

/// Engine events a driver call drained, in `Seq` order.
pub type Drained = Vec<(Seq, Event)>;

pub trait MarketDriver: Send {
    /// Steps the simulation and agents up to `now`; the agents trade on `engine`. Returns the news
    /// published in this step and the engine events it drained.
    fn advance(&mut self, engine: &mut Engine, now: Ts) -> (Vec<News>, Drained);

    /// Runs `f` (a member order) on the venue the agents trade on, so they see its fills. Returns the
    /// engine events it drained.
    fn with_venue(&mut self, engine: &mut Engine, f: &mut dyn FnMut(&mut dyn Venue)) -> Drained;

    /// Live stats; the server publishes them 15 minutes late.
    fn firm_stats(&mut self, engine: &mut Engine) -> Vec<FirmStats>;

    /// Bot accounts the driver trades with (each `>= BOT_ACCOUNT_BASE`) and the firm each belongs to, so
    /// the server can give them `exchange_account` rows (`is_bot`, `firm_id`).
    fn bot_accounts(&self) -> Vec<(AccountId, Option<String>)>;

    /// A new season: redraw every hidden parameter from `seed` and (re)endow bot accounts on `engine`.
    fn start_season(&mut self, engine: &mut Engine, seed: u64, now: Ts);

    /// Driver state for the server snapshot.
    fn snapshot(&self) -> serde_json::Value;

    /// Restore after a restart. `engine` is already recovered (snapshot + journal), so it may be newer
    /// than `state`: reconcile resting orders against it, and account for the `replayed` trades (the
    /// engine events the journal replay re-ran after `state` was taken). `season_start` lets the driver
    /// continue the season's value path (and its news) instead of starting it over.
    fn restore(
        &mut self,
        state: serde_json::Value,
        replayed: &[(Seq, Event)],
        engine: &mut Engine,
        seed: u64,
        season_start: Ts,
        now: Ts,
    );
}

/// `RMX_FLOW_MULT`: background (retail) flow level, 1 = the original calibration; default
/// [`rmx_sim::DEFAULT_FLOW_MULT`], clamped to 0.5-10 by the market.
fn flow_mult() -> f64 {
    match std::env::var("RMX_FLOW_MULT") {
        Ok(v) if !v.is_empty() => v.parse().unwrap_or_else(|_| {
            eprintln!("rmx-server: RMX_FLOW_MULT={v:?} is not a number; using the default");
            rmx_sim::DEFAULT_FLOW_MULT
        }),
        _ => rmx_sim::DEFAULT_FLOW_MULT,
    }
}

/// [`SimMarket`]'s part of the server snapshot.
#[derive(Serialize, Deserialize)]
struct SavedMarket {
    seed: u64,
    accounts: rmx_sim::FirmAccounts,
}

/// Longest stretch of simulated time one tick runs; a longer stall (a suspended host) catches up over
/// the following ticks instead of blocking the engine thread.
const MAX_STEP_MS: Ts = 60_000;

/// The real market: `rmx-sim`'s [`Market`] around the server's engine.
pub struct SimMarket {
    m: Market,
    /// The season's seed (random per season), so a snapshot from another season is not restored into it.
    seed: u64,
    /// Wall time the market has been advanced to.
    at: Ts,
    bots: Vec<AccountId>,
    firms: Vec<(AccountId, String)>,
}

impl SimMarket {
    pub fn new(seed: u64, now: Ts) -> Self {
        Self::wrap(Market::new(seed, now), seed, now)
    }

    /// The season's market after a restart: its value path continues from `season_start`, and the
    /// headlines already published are not published again.
    pub fn resume(seed: u64, season_start: Ts, now: Ts) -> Self {
        Self::wrap(Market::resume(seed, season_start, now), seed, now)
    }

    fn wrap(mut m: Market, seed: u64, now: Ts) -> Self {
        m.set_record_events(true);
        // Bot orders are journaled like members', so replay never re-runs the agents and the flow
        // level may change between runs without breaking it.
        m.set_flow_mult(flow_mult());
        // shortcut: rmx-sim exposes no list of its bot accounts; they sit in a small range above
        // BOT_ACCOUNT_BASE (firms, retail, value and momentum traders). Upgrade when Market lists them.
        let bots = (BOT_ACCOUNT_BASE..BOT_ACCOUNT_BASE + 10_000)
            .filter(|&id| m.engine().account(id).is_some())
            .collect();
        let firms = m
            .firm_stats()
            .into_iter()
            .map(|f| (f.account, f.firm.slug().to_string()))
            .collect();
        SimMarket {
            m,
            seed,
            at: now,
            bots,
            firms,
        }
    }

    /// Runs `f` on the market with `engine` inside it; the market's own engine waits outside meanwhile.
    fn lend<R>(&mut self, engine: &mut Engine, f: impl FnOnce(&mut Market) -> R) -> R {
        std::mem::swap(self.m.engine_mut(), engine);
        let r = f(&mut self.m);
        std::mem::swap(self.m.engine_mut(), engine);
        r
    }

    /// Puts the bots on `engine`: with `endow`, every bot account gets this market's starting cash and
    /// inventory (opened if missing); otherwise only their resting orders are pulled, since this
    /// market's agents do not know them (they requote on their next step).
    fn seat(&mut self, engine: &mut Engine, now: Ts, endow: bool) {
        let now = now.max(engine.clock());
        for &id in &self.bots {
            let exists = engine.account(id).is_some();
            if exists {
                engine.cancel_all(id, None, now);
            }
            if !endow {
                continue;
            }
            let a = self.m.engine().account(id).expect("bot account");
            if exists {
                engine
                    .set_cash(id, a.cash)
                    .expect("no reservations after cancel_all");
            } else {
                engine.open_account(id, a.cash, true);
            }
            for s in 0..INSTRUMENTS.len() {
                let sym = SymbolId(s as u16);
                let q = a.position(sym).qty;
                if q != 0 || engine.account(id).is_some_and(|b| b.position(sym).qty != 0) {
                    engine
                        .set_position(id, sym, q)
                        .expect("no reservations after cancel_all");
                }
            }
        }
    }
}

impl MarketDriver for SimMarket {
    fn advance(&mut self, engine: &mut Engine, now: Ts) -> (Vec<News>, Drained) {
        let dt = (now - self.at).clamp(0, MAX_STEP_MS);
        self.at += dt;
        let (news, events) = self.lend(engine, |m| {
            m.advance(dt);
            (m.drain_news(), m.drain_events())
        });
        let news = news
            .into_iter()
            .map(|n| News {
                ts: n.ts,
                symbols: n.symbols.iter().map(|s| s.to_string()).collect(),
                headline: n.headline,
            })
            .collect();
        (news, events)
    }

    fn with_venue(&mut self, engine: &mut Engine, f: &mut dyn FnMut(&mut dyn Venue)) -> Drained {
        self.lend(engine, |m| {
            f(m);
            m.drain_events()
        })
    }

    fn firm_stats(&mut self, engine: &mut Engine) -> Vec<FirmStats> {
        self.lend(engine, |m| m.firm_stats())
            .into_iter()
            .map(|f| FirmStats {
                id: f.firm.slug().to_string(),
                name: f.name.to_string(),
                instruments: f.instruments.iter().map(|s| s.to_string()).collect(),
                equity: f.equity,
                pnl_day: f.day_pnl,
                pnl_season: f.pnl,
                volume: f.volume,
                market_share_bp: (f.market_share * 10_000.0).round() as i64,
                avg_spread_bp: f.avg_spread_bp,
            })
            .collect()
    }

    fn bot_accounts(&self) -> Vec<(AccountId, Option<String>)> {
        self.bots
            .iter()
            .map(|id| {
                (
                    *id,
                    self.firms.iter().find(|f| f.0 == *id).map(|f| f.1.clone()),
                )
            })
            .collect()
    }

    fn start_season(&mut self, engine: &mut Engine, seed: u64, now: Ts) {
        *self = SimMarket::new(seed, now);
        self.seat(engine, now, true);
    }

    fn snapshot(&self) -> serde_json::Value {
        // The agents restart fresh from the season seed (their state is not serializable); the firm
        // accounting the Street publishes is saved, so season figures survive a restart.
        serde_json::to_value(SavedMarket {
            seed: self.seed,
            accounts: self.m.accounts(),
        })
        .expect("firm accounts serialize")
    }

    fn restore(
        &mut self,
        state: serde_json::Value,
        replayed: &[(Seq, Event)],
        engine: &mut Engine,
        seed: u64,
        season_start: Ts,
        now: Ts,
    ) {
        *self = SimMarket::resume(seed, season_start, now);
        let genesis = self.bots.iter().any(|id| engine.account(*id).is_none());
        // Snapshots written before the accounts were saved hold null: the books then start from the
        // firms' current equity, as they always did. So does a snapshot from another season (a rollover
        // in the journal tail) or one that does not fit.
        let saved = serde_json::from_value::<SavedMarket>(state)
            .ok()
            .filter(|s| !genesis && s.seed == seed);
        if let Some(s) = saved {
            if !self.lend(engine, |m| m.restore_accounts(s.accounts, replayed)) {
                eprintln!("rmx-server: saved firm accounts do not fit this market; season figures restart");
            }
        }
        self.seat(engine, now, genesis);
    }
}
