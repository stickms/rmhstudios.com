//! Background traders: the aggregate "RMH Retail Flow" noise account, value traders and momentum
//! traders. All take liquidity; none ever sees the exact value.

use std::collections::VecDeque;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use rmx_core::{AccountId, Engine, NewOrder, OrderType, Price, Qty, Side, SymbolId, TimeInForce, Ts, Venue};

use super::feed::{Noise, ValueFeed};
use super::{qty_for, LIQUIDITY};
use crate::instruments::{Kind, INSTRUMENTS};

/// Takes liquidity with a marketable limit IOC order: up to `TAKE_LIMIT` past the opposite best.
fn take(engine: &mut Engine, account: AccountId, sym: usize, side: Side, qty: Qty, ts: Ts) {
    if qty <= 0 {
        return;
    }
    let (bid, ask) = engine.top(SymbolId(sym as u16));
    let price = match side {
        Side::Buy => match ask {
            Some((a, _)) => (a as f64 * (1.0 + TAKE_LIMIT)).ceil() as Price,
            None => return,
        },
        Side::Sell => match bid {
            Some((b, _)) => ((b as f64 * (1.0 - TAKE_LIMIT)).floor() as Price).max(1),
            None => return,
        },
    };
    let o = NewOrder {
        account,
        symbol: SymbolId(sym as u16),
        side,
        ty: OrderType::Limit { price },
        qty,
        tif: TimeInForce::Ioc,
        post_only: false,
        client_order_id: None,
    };
    let _ = engine.submit(o, ts);
}

/// How far past the opposite best price a background taker will go.
const TAKE_LIMIT: f64 = 10e-4;

fn position(engine: &Engine, account: AccountId, sym: usize) -> Qty {
    engine
        .account(account)
        .map(|a| a.position(SymbolId(sym as u16)).qty)
        .unwrap_or(0)
}

/// Public mid, RMHUSD.
pub(crate) fn mid(engine: &Engine, sym: usize) -> Option<f64> {
    match engine.top(SymbolId(sym as u16)) {
        (Some((b, _)), Some((a, _))) => Some((a + b) as f64 / 200.0),
        _ => None,
    }
}

/// Retail cash after each daily top-up, cents (5,000,000,000 RMHUSD).
pub(crate) const RETAIL_CASH: i64 = 5_000_000_000 * 100;
/// Retail inventory per instrument after each daily top-up, RMHUSD.
pub(crate) const RETAIL_INVENTORY_USD: f64 = 100_000_000.0;

struct RetailSym {
    /// Baseline arrivals per step at flow multiplier 1 (before the intraday shape).
    mu: f64,
    /// Self-excited part of the intensity.
    excite: f64,
    side: Side,
    /// Net RMHUSD bought so far; new sides lean against it, so retail positions round-trip.
    net_usd: f64,
}

/// Hawkes-clustered noise flow from ~4-8 retail traders per instrument, as one account.
pub(crate) struct Retail {
    pub account: AccountId,
    syms: Vec<RetailSym>,
    decay: f64,
    alpha: f64,
    /// Flow level; 1 is the original calibration's. Arrivals, bursts and order sizes each scale with
    /// its square root (sizes also with the name's liquidity), so notional scales with it.
    mult: f64,
    /// Headline bursts waiting to start: (step due, symbol, side to lean, excitation).
    bursts: Vec<(u64, usize, Option<Side>, f64)>,
}

/// Retail order sizes: Pareto with this minimum (RMHUSD) and tail index, capped.
const RETAIL_MIN_USD: f64 = 1_500.0;
const RETAIL_TAIL: f64 = 1.5;
const RETAIL_CAP_USD: f64 = 50_000.0;
/// Net retail position (RMHUSD) at which new orders lean fully against it.
const RETAIL_NET_SCALE: f64 = 1_000_000.0;
/// Probability the next retail order keeps the previous side (short persistence).
const RETAIL_PERSIST: f64 = 0.65;
/// Headline bursts: added Hawkes excitation (each unit is ~40 expected extra orders over its 10 s
/// decay) for a jump headline and a minor one, at flow multiplier 1.
const BURST_JUMP: f64 = 0.25;
const BURST_MINOR: f64 = 0.08;
/// Retail reads the news late: a burst starts 5-30 s after its headline.
const BURST_DELAY_STEPS: (u64, u64) = (20, 120);
/// Flow multiplier bounds.
pub(crate) const FLOW_MULT_RANGE: (f64, f64) = (0.5, 10.0);

/// Stock intraday U-shape: busier at the open and the close, quieter at midday; averages 1 over the
/// session. Coins: flat.
fn intraday(kind: Kind, ts: Ts) -> f64 {
    if kind == Kind::Crypto {
        return 1.0;
    }
    let (close, open_after) = rmx_core::session::next_change(rmx_core::Kind::Stock, ts);
    if open_after {
        return 1.0; // closed; no stock orders go out anyway
    }
    let x = 1.0 - (close - ts) as f64 / (390.0 * 60_000.0);
    let d = 2.0 * x.clamp(0.0, 1.0) - 1.0;
    0.6 + 1.2 * d * d
}

impl Retail {
    pub(crate) fn new(account: AccountId, rng: &mut ChaCha8Rng) -> Self {
        // Hawkes: excitation decays with a 10 s time constant, branching ratio 0.6.
        let decay = (-0.25f64 / 10.0).exp();
        let branching = 0.6;
        let alpha = branching * (1.0 - decay);
        let syms = INSTRUMENTS
            .iter()
            .enumerate()
            .map(|(i, inst)| {
                let traders = rng.random_range(4..=8) as f64;
                // Mean arrivals per second at 6 traders: stocks 0.3, crypto 0.12.
                let per_s = match inst.kind {
                    Kind::Stock => 0.3,
                    Kind::Crypto => 0.12,
                } * traders
                    / 6.0;
                RetailSym {
                    // Busier with the name's liquidity (square root: the other half goes into size).
                    mu: per_s * 0.25 * (1.0 - branching) * LIQUIDITY[i].sqrt(),
                    excite: 0.0,
                    side: Side::Buy,
                    net_usd: 0.0,
                }
            })
            .collect();
        Retail {
            account,
            syms,
            decay,
            alpha,
            mult: 1.0,
            bursts: Vec::new(),
        }
    }

    /// Sets the flow multiplier (clamped to [`FLOW_MULT_RANGE`]).
    pub(crate) fn set_mult(&mut self, mult: f64) {
        self.mult = mult.clamp(FLOW_MULT_RANGE.0, FLOW_MULT_RANGE.1);
    }

    pub(crate) fn mult(&self) -> f64 {
        self.mult
    }

    /// A public headline on `sym` at step `n`: a burst of retail orders a few seconds later, leaning
    /// the headline's way after a jump headline (minor ones only stir activity).
    pub(crate) fn on_headline(&mut self, rng: &mut ChaCha8Rng, n: u64, sym: usize, up: bool, minor: bool) {
        let due = n + rng.random_range(BURST_DELAY_STEPS.0..=BURST_DELAY_STEPS.1);
        let (lean, size) = if minor {
            (None, BURST_MINOR)
        } else {
            (Some(if up { Side::Buy } else { Side::Sell }), BURST_JUMP)
        };
        self.bursts.push((due, sym, lean, size * self.mult.sqrt()));
    }

    pub(crate) fn step(&mut self, engine: &mut Engine, rng: &mut ChaCha8Rng, n: u64, ts: Ts) {
        let syms = &mut self.syms;
        self.bursts.retain(|&(due, sym, lean, size)| {
            if due > n {
                return true;
            }
            syms[sym].excite += size;
            if let Some(side) = lean {
                syms[sym].side = side;
            }
            false
        });
        let stock_shape = intraday(Kind::Stock, ts);
        for (sym, s) in self.syms.iter_mut().enumerate() {
            s.excite *= self.decay;
            if !engine.session_open(SymbolId(sym as u16)) {
                continue;
            }
            let shape = if INSTRUMENTS[sym].kind == Kind::Stock { stock_shape } else { 1.0 };
            // Expected arrivals this step: whole ones always, the fraction by a coin flip.
            let lam = s.mu * self.mult.sqrt() * shape + s.excite;
            let arrivals = lam.floor() as u32 + u32::from(rng.random::<f64>() < lam.fract());
            if arrivals == 0 {
                continue;
            }
            let Some(m) = mid(engine, sym) else { continue };
            for _ in 0..arrivals {
                s.excite += self.alpha;
                if !rng.random_bool(RETAIL_PERSIST) {
                    let p_buy = 0.5 - 0.4 * (s.net_usd / RETAIL_NET_SCALE).clamp(-1.0, 1.0);
                    s.side = if rng.random_bool(p_buy) { Side::Buy } else { Side::Sell };
                }
                let u: f64 = rng.random::<f64>().max(1e-12);
                let usd = self.mult.sqrt() * LIQUIDITY[sym].sqrt() * (RETAIL_MIN_USD * u.powf(-1.0 / RETAIL_TAIL)).min(RETAIL_CAP_USD);
                s.net_usd += if s.side == Side::Buy { usd } else { -usd };
                take(engine, self.account, sym, s.side, qty_for(usd, m, sym), ts);
            }
        }
    }

    /// Daily top-up: cash and every inventory back to their full levels.
    pub(crate) fn top_up(&self, engine: &mut Engine, marks: &[f64]) {
        let _ = engine.set_cash(self.account, RETAIL_CASH);
        for (sym, &m) in marks.iter().enumerate() {
            let q = qty_for(RETAIL_INVENTORY_USD, m, sym);
            let _ = engine.set_position(self.account, SymbolId(sym as u16), q);
        }
    }
}

/// Starting cash and per-instrument inventory of each value and momentum trader.
pub(crate) const SMALL_CASH: i64 = 2_000_000 * 100;
pub(crate) const SMALL_INVENTORY_USD: f64 = 1_000_000.0;

/// Trades when the price strays from its (very noisy, delayed) value estimate; anchors price.
pub(crate) struct ValueTrader {
    pub account: AccountId,
    pub sym: usize,
    start: Qty,
    lag: usize,
    noise: Noise,
    thr: f64,
    size_usd: f64,
    next_check: u64,
}

impl ValueTrader {
    pub(crate) fn new(account: AccountId, sym: usize, opening: f64, rng: &mut ChaCha8Rng) -> Self {
        ValueTrader {
            account,
            sym,
            start: qty_for(SMALL_INVENTORY_USD, opening, sym),
            lag: rng.random_range(40..=120),
            // ~0.6% noise, persistent over ~60 checks (about an hour).
            noise: Noise::new(rng, 0.006, 60.0),
            thr: rng.random_range(0.004..0.008),
            size_usd: rng.random_range(10_000.0..25_000.0),
            next_check: rng.random_range(0..160),
        }
    }

    pub(crate) fn step(&mut self, engine: &mut Engine, feed: &ValueFeed, rng: &mut ChaCha8Rng, n: u64, ts: Ts) {
        if n < self.next_check {
            return;
        }
        self.next_check = n + rng.random_range(40..=160);
        if !engine.session_open(SymbolId(self.sym as u16)) {
            return;
        }
        let Some(m) = mid(engine, self.sym) else { return };
        let est = feed.lagged(self.sym, self.lag).ln() + self.noise.step(rng);
        let dev = m.ln() - est;
        let q = qty_for(self.size_usd, m, self.sym);
        let pos = position(engine, self.account, self.sym);
        let band = 4 * q;
        if dev > self.thr && pos > self.start - band {
            take(engine, self.account, self.sym, Side::Sell, q.min(pos), ts);
        } else if dev < -self.thr && pos < self.start + band {
            take(engine, self.account, self.sym, Side::Buy, q, ts);
        }
    }
}

/// Chases recent public returns and holds for a few minutes.
pub(crate) struct Momentum {
    pub account: AccountId,
    pub sym: usize,
    start: Qty,
    lookback_s: usize,
    k: f64,
    size_usd: f64,
    hold_steps: (u64, u64),
    next_check: u64,
    exit_at: Option<u64>,
}

impl Momentum {
    pub(crate) fn new(account: AccountId, sym: usize, opening: f64, rng: &mut ChaCha8Rng) -> Self {
        Momentum {
            account,
            sym,
            start: qty_for(SMALL_INVENTORY_USD, opening, sym),
            lookback_s: rng.random_range(60..=300),
            k: rng.random_range(1.5..2.5),
            size_usd: rng.random_range(10_000.0..25_000.0),
            hold_steps: (480, 2_400),
            next_check: rng.random_range(0..80),
            exit_at: None,
        }
    }

    /// `hist`: public mid sampled once a second, newest last.
    pub(crate) fn step(&mut self, engine: &mut Engine, hist: &VecDeque<f64>, rng: &mut ChaCha8Rng, n: u64, ts: Ts) {
        if n < self.next_check {
            return;
        }
        self.next_check = n + rng.random_range(16..=80);
        if !engine.session_open(SymbolId(self.sym as u16)) {
            return;
        }
        let pos = position(engine, self.account, self.sym);
        if let Some(t) = self.exit_at {
            if n >= t {
                let d = pos - self.start;
                if d > 0 {
                    take(engine, self.account, self.sym, Side::Sell, d, ts);
                } else {
                    take(engine, self.account, self.sym, Side::Buy, -d, ts);
                }
                self.exit_at = None;
            }
            return;
        }
        if hist.len() <= self.lookback_s {
            return;
        }
        let now = hist[hist.len() - 1];
        let then = hist[hist.len() - 1 - self.lookback_s];
        // Realised sd of 10 s returns over the stored history.
        let r10: Vec<f64> = hist
            .iter()
            .step_by(10)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[1] / w[0]).ln())
            .collect();
        if r10.len() < 10 {
            return;
        }
        let var = r10.iter().map(|r| r * r).sum::<f64>() / r10.len() as f64;
        let thr = self.k * (var * self.lookback_s as f64 / 10.0).sqrt();
        let r = (now / then).ln();
        if r.abs() <= thr.max(1e-4) {
            return;
        }
        let q = qty_for(self.size_usd, now, self.sym);
        if r > 0.0 {
            take(engine, self.account, self.sym, Side::Buy, q, ts);
        } else {
            take(engine, self.account, self.sym, Side::Sell, q.min(pos), ts);
        }
        self.exit_at = Some(n + rng.random_range(self.hold_steps.0..=self.hold_steps.1));
    }
}
