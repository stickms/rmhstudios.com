//! The five market-making firms. Each is one engine account quoting a set of instruments around
//! its own estimate of value: the delayed feed plus private noise, with jumps folded in over the
//! season's news time constant `tau` instead of at once.

use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rmx_core::{
    AccountId, Engine, NewOrder, OrderId, OrderType, Price, Qty, Side, SymbolId, TimeInForce, Ts,
    Venue,
};

use super::feed::{Noise, ValueFeed};
use super::qty_for;
use crate::instruments::{Kind, INSTRUMENTS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FirmId {
    RmhRiver,
    Citadull,
    JadeStreet,
    Optiverse,
    Bump,
}

impl FirmId {
    pub const ALL: [FirmId; 5] = [
        FirmId::RmhRiver,
        FirmId::Citadull,
        FirmId::JadeStreet,
        FirmId::Optiverse,
        FirmId::Bump,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FirmId::RmhRiver => "RMH River Trading",
            FirmId::Citadull => "Citadull Securities",
            FirmId::JadeStreet => "Jade Street",
            FirmId::Optiverse => "Optiverse",
            FirmId::Bump => "Bump Trading",
        }
    }

    /// Stable short id (`firm_id` for persistence).
    pub fn slug(self) -> &'static str {
        match self {
            FirmId::RmhRiver => "rmh_river",
            FirmId::Citadull => "citadull",
            FirmId::JadeStreet => "jade_street",
            FirmId::Optiverse => "optiverse",
            FirmId::Bump => "bump",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirmStatus {
    Active,
    /// Daily loss limit hit: double spread, half size until the next trading day.
    DailyLimited,
    /// Equity fell below 20% of start: no quotes until season end.
    Stopped,
}

/// Starting cash per firm, cents (25,000,000.00 RMHUSD).
pub const FIRM_START_CASH: i64 = 25_000_000 * 100;
/// Starting inventory per quoted instrument, RMHUSD at the opening value.
pub const FIRM_START_INVENTORY_USD: f64 = 1_000_000.0;
/// Daily loss (P&L versus holding the endowment) that triggers the daily limit, cents.
pub const DAILY_LOSS_LIMIT: i64 = 300_000 * 100;
/// A firm stops for the season below this share of its starting equity.
pub const STOP_EQUITY_FRACTION: f64 = 0.2;

/// A jump is a one-step feed move above `JUMP_Z` typical step sds and `JUMP_MIN` in log terms.
const JUMP_Z: f64 = 8.0;
const JUMP_MIN: f64 = 0.0015;
/// Share of a detected jump the firms price immediately, drawn per jump from this range (the same
/// for every firm, keyed on the jump itself); the remainder, which is negative on an overreaction,
/// decays in over `tau`. So post-news drift exists on average but is noisy.
const JUMP_IMMEDIATE: (f64, f64) = (0.4, 1.1);
/// Per-step decay of a headline's priced-in move when no jump shows up in the feed (~1 min).
const HEADLINE_DECAY: f64 = 0.995_85;

/// Deterministic U(lo, hi) keyed on a jump's size, identical for every firm that sees it.
fn jump_share(d: f64) -> f64 {
    let mut h = d.to_bits().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 31;
    let u = (h >> 11) as f64 / (1u64 << 53) as f64;
    JUMP_IMMEDIATE.0 + (JUMP_IMMEDIATE.1 - JUMP_IMMEDIATE.0) * u
}
/// Jade Street: weight of the sector leader's recent move in a follower's fair value, the window
/// over which it is measured (steps, ~the mean follower delay), and its cap.
const JADE_BETA: f64 = 0.4;
const JADE_WINDOW: usize = 20;
const JADE_CAP: f64 = 0.003;
/// Extra fair-value shift at full inventory deviation, on top of `skew` half-spreads: inventory
/// pressure moves prices so price-sensitive traders (value traders, members) take the other side.
const INVENTORY_SHIFT: f64 = 10e-4;
/// Competing back: in a calm market, when a member's order rests at the touch, a firm quotes one
/// tick inside it, but never closer to its own centre than this share of its half-spread, so a
/// queue-jumping war stops well short of a zero spread.
const COMPETE_FLOOR: f64 = 0.2;
/// Size multiple a competing firm shows at the touch, so a member behind it fills only on sweeps.
const COMPETE_SIZE: Qty = 3;
/// Firms compete back only against a member that has rested at the touch this many steps (10 s):
/// a standing passive quote, not a short entry or exit.
const COMPETE_AFTER: u64 = 40;

struct Cfg {
    lag: (usize, usize),
    noise_bp: f64,
    requote: (u64, u64),
    levels: usize,
    hs_bp: f64,
    level_bp: f64,
    size_usd: f64,
    size_growth: f64,
    /// Fair-value shift per unit of inventory deviation, in half-spreads.
    skew: f64,
    /// Largest inventory deviation from the endowment, as a fraction of it.
    max_dev: f64,
    /// Fraction of an unincorporated jump added to the half-spread.
    news_widen: f64,
}

fn cfg(id: FirmId) -> Cfg {
    match id {
        FirmId::RmhRiver => Cfg {
            lag: (1, 1),
            noise_bp: 0.5,
            requote: (1, 1),
            levels: 1,
            hs_bp: 1.2,
            level_bp: 0.0,
            size_usd: 8_000.0,
            size_growth: 1.0,
            skew: 1.0,
            max_dev: 0.15,
            news_widen: 0.5,
        },
        FirmId::Citadull => Cfg {
            lag: (11, 19),
            noise_bp: 3.0,
            requote: (4, 8),
            levels: 5,
            hs_bp: 12.0,
            level_bp: 4.0,
            size_usd: 60_000.0,
            size_growth: 1.4,
            skew: 0.5,
            max_dev: 0.9,
            news_widen: 1.5,
        },
        FirmId::JadeStreet => Cfg {
            lag: (3, 6),
            noise_bp: 1.5,
            requote: (2, 2),
            levels: 2,
            hs_bp: 5.0,
            level_bp: 4.0,
            size_usd: 30_000.0,
            size_growth: 1.5,
            skew: 0.6,
            max_dev: 0.3,
            news_widen: 0.5,
        },
        FirmId::Optiverse => Cfg {
            lag: (3, 4),
            noise_bp: 1.5,
            requote: (2, 2),
            levels: 2,
            hs_bp: 0.0, // from its volatility forecast
            level_bp: 4.0,
            size_usd: 30_000.0,
            size_growth: 1.5,
            skew: 0.6,
            max_dev: 0.3,
            news_widen: 1.0,
        },
        FirmId::Bump => Cfg {
            lag: (4, 7),
            noise_bp: 2.0,
            requote: (3, 3),
            levels: 2,
            hs_bp: 5.0,
            level_bp: 4.0,
            size_usd: 25_000.0,
            size_growth: 1.5,
            skew: 0.5,
            max_dev: 0.4,
            news_widen: 0.5,
        },
    }
}

/// One instrument a firm quotes.
pub(crate) struct Slot {
    pub sym: usize,
    /// Endowment quantity: the inventory the firm skews back toward.
    pub target: Qty,
    max_dev: Qty,
    lag: usize,
    noise: Noise,
    last_obs: f64,
    step_var: f64,
    /// Log jump seen in the feed but not yet in the estimate; decays with `tau`.
    pending: f64,
    next_requote: u64,
    pulled_until: u64,
    orders: Vec<(OrderId, Side, Price)>,
    /// Jade Street: the sector leader to read, if this name follows one.
    leader: Option<usize>,
    ema_fast: f64,
    ema_slow: f64,
    vol_var: f64,
    /// ~1 h variance of feed steps: the yardstick for "calm" (`vol_var` below it).
    calm_var: f64,
    /// Member order at the touch this step, (bid, ask): improve on that side.
    improve: [bool; 2],
    /// Step since which a member has rested at the touch, per side (`u64::MAX` when none).
    member_since: [u64; 2],
    /// Log move expected from public headlines not yet seen in the feed; decays over a minute.
    headline: f64,
    /// Citadull: extra spread multiplier from toxic 5 s markouts; decays back to 0.
    toxic: f64,
    open_steps: u64,
    /// Current quoted spread, bp, when two-sided.
    pub spread_bp: Option<f64>,
}

pub(crate) struct Firm {
    pub id: FirmId,
    pub account: AccountId,
    pub slots: Vec<Slot>,
    cfg: Cfg,
    pub status: FirmStatus,
    rng: ChaCha8Rng,
    /// Per-step decay of an unincorporated jump.
    jump_decay: f64,
}

/// Which instruments each firm quotes. Optiverse: the 3 cryptos and the 6 stocks with the highest
/// idiosyncratic volatility this season.
pub(crate) fn quoted(id: FirmId, idio_vol: &[f64]) -> Vec<usize> {
    let n = INSTRUMENTS.len();
    match id {
        FirmId::RmhRiver | FirmId::Citadull | FirmId::Bump => (0..n).collect(),
        FirmId::JadeStreet => (0..n)
            .filter(|&i| INSTRUMENTS[i].kind == Kind::Stock)
            .collect(),
        FirmId::Optiverse => {
            let mut stocks: Vec<usize> = (0..n)
                .filter(|&i| INSTRUMENTS[i].kind == Kind::Stock)
                .collect();
            stocks.sort_by(|&a, &b| idio_vol[b].total_cmp(&idio_vol[a]).then(a.cmp(&b)));
            let mut v: Vec<usize> = stocks.into_iter().take(6).collect();
            v.extend((0..n).filter(|&i| INSTRUMENTS[i].kind == Kind::Crypto));
            v.sort();
            v
        }
    }
}

impl Slot {
    pub(crate) fn orders(&self) -> &[(OrderId, Side, Price)] {
        &self.orders
    }
}

impl Firm {
    /// `tau_s`: the season's news incorporation time constant, seconds.
    pub(crate) fn new(
        id: FirmId,
        account: AccountId,
        syms: &[usize],
        opening: &[f64],
        leaders: &[Option<usize>],
        tau_s: f64,
        mut rng: ChaCha8Rng,
    ) -> Self {
        let c = cfg(id);
        let slots = syms
            .iter()
            .map(|&sym| {
                let target = qty_for(FIRM_START_INVENTORY_USD, opening[sym], sym);
                let x = opening[sym].ln();
                Slot {
                    sym,
                    target,
                    max_dev: ((target as f64) * c.max_dev) as Qty,
                    lag: rng.random_range(c.lag.0..=c.lag.1),
                    noise: Noise::new(&mut rng, c.noise_bp * 1e-4, 120.0),
                    last_obs: x,
                    step_var: 1e-9,
                    pending: 0.0,
                    next_requote: 0,
                    pulled_until: 0,
                    orders: Vec::new(),
                    leader: if id == FirmId::JadeStreet {
                        leaders[sym]
                    } else {
                        None
                    },
                    ema_fast: x,
                    ema_slow: x,
                    vol_var: 1e-9,
                    calm_var: 1e-9,
                    improve: [false; 2],
                    member_since: [u64::MAX; 2],
                    toxic: 0.0,
                    headline: 0.0,
                    open_steps: 0,
                    spread_bp: None,
                }
            })
            .collect();
        Firm {
            id,
            account,
            slots,
            cfg: c,
            status: FirmStatus::Active,
            rng,
            jump_decay: (-0.25 / tau_s).exp(),
        }
    }

    /// One 250 ms step: update every estimate, requote where due. `headlines`: public news from the
    /// previous step as (instrument, expected signed log move). `member_touch`: per instrument,
    /// member (non-bot) quantity resting at the best (bid, ask).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(
        &mut self,
        engine: &mut Engine,
        feed: &ValueFeed,
        headlines: &[(usize, f64)],
        member_touch: &[[Qty; 2]],
        n: u64,
        ts: Ts,
    ) {
        let stopped = self.status == FirmStatus::Stopped;
        let limited = self.status == FirmStatus::DailyLimited;
        for k in 0..self.slots.len() {
            let sym = self.slots[k].sym;
            let open = engine.session_open(SymbolId(sym as u16));
            let s = &mut self.slots[k];
            for &(_, e) in headlines.iter().filter(|h| h.0 == sym) {
                // Price the headline's expected size now; the feed corrects it when it arrives.
                s.headline += e;
                s.next_requote = n;
            }
            // Estimate: delayed feed, jumps held back and released over tau, private noise.
            let raw = feed.lagged(sym, s.lag).ln();
            let d = raw - s.last_obs;
            s.last_obs = raw;
            let thr = (JUMP_Z * JUMP_Z * s.step_var).max(JUMP_MIN * JUMP_MIN);
            let jumped = d * d > thr;
            if jumped {
                // Part of the jump beyond what the headline already priced goes in at once; the
                // rest is folded in over tau.
                s.pending += (1.0 - jump_share(d)) * (d - s.headline);
                s.headline = 0.0;
            } else {
                s.step_var = 0.998 * s.step_var + 0.002 * d * d;
            }
            s.pending *= self.jump_decay;
            s.headline *= HEADLINE_DECAY;
            s.vol_var = 0.999 * s.vol_var + 0.001 * d * d;
            s.calm_var += (d * d - s.calm_var) / 14_400.0;
            let calm = s.vol_var < s.calm_var && s.pending.abs() < 1e-5 && s.headline.abs() < 1e-5;
            for i in 0..2 {
                if member_touch[sym][i] == 0 {
                    s.member_since[i] = u64::MAX;
                } else if s.member_since[i] == u64::MAX {
                    s.member_since[i] = n;
                }
                s.improve[i] = calm
                    && !limited
                    && s.member_since[i] != u64::MAX
                    && n - s.member_since[i] >= COMPETE_AFTER;
            }
            if s.improve != [false; 2] {
                // Refresh first: answer a member at the touch this step.
                s.next_requote = n;
            }
            s.toxic *= 0.9995;
            let est = raw - s.pending + s.headline + s.noise.step(&mut self.rng);
            s.ema_fast += (est - s.ema_fast) / 1_200.0; // ~5 min
            s.ema_slow += (est - s.ema_slow) / 14_400.0; // ~1 h

            if self.id == FirmId::RmhRiver && (jumped || d * d > 25.0 * s.step_var.max(1e-12)) {
                // Sharp move: take member quotes the feed has left behind, then pull for 2 s.
                if !stopped && open {
                    if !s.orders.is_empty() {
                        engine.cancel_all(self.account, Some(SymbolId(sym as u16)), ts);
                        s.orders.clear();
                    }
                    let (tb, ta) = engine.top(SymbolId(sym as u16));
                    let hs = self.cfg.hs_bp * 1e-4;
                    let stale = [
                        tb.filter(|b| (b.0 as f64 / 100.0).ln() > raw + hs)
                            .map(|b| (Side::Sell, b.0)),
                        ta.filter(|a| (a.0 as f64 / 100.0).ln() < raw - hs)
                            .map(|a| (Side::Buy, a.0)),
                    ];
                    for (i, t) in stale.into_iter().enumerate() {
                        if let (Some((side, price)), q) = (t, member_touch[sym][i]) {
                            if q > 0 {
                                let _ = engine.submit(
                                    NewOrder {
                                        account: self.account,
                                        symbol: SymbolId(sym as u16),
                                        side,
                                        ty: OrderType::Limit { price },
                                        qty: q,
                                        tif: TimeInForce::Ioc,
                                        post_only: false,
                                        client_order_id: None,
                                    },
                                    ts,
                                );
                            }
                        }
                    }
                }
                s.pulled_until = n + 8;
            }
            if stopped || !open || n < s.pulled_until {
                if !s.orders.is_empty() {
                    engine.cancel_all(self.account, Some(SymbolId(sym as u16)), ts);
                    s.orders.clear();
                }
                s.spread_bp = None;
                if !open {
                    s.open_steps = 0;
                }
                continue;
            }
            s.open_steps += 1;
            if n < s.next_requote {
                continue;
            }
            s.next_requote = n + self
                .rng
                .random_range(self.cfg.requote.0..=self.cfg.requote.1);
            let fair = match s.leader {
                Some(l) => {
                    let lead =
                        feed.lagged(l, s.lag).ln() - feed.lagged(l, s.lag + JADE_WINDOW).ln();
                    est + JADE_BETA * lead.clamp(-JADE_CAP, JADE_CAP)
                }
                None => est,
            };
            self.requote(engine, k, fair, ts);
        }
    }

    fn requote(&mut self, engine: &mut Engine, k: usize, fair: f64, ts: Ts) {
        let c = &self.cfg;
        let s = &self.slots[k];
        let sym = s.sym;
        let limited = self.status == FirmStatus::DailyLimited;

        let mut hs = match self.id {
            FirmId::Optiverse => {
                // Spread from a GARCH-style forecast of 1-minute volatility; wider after the open.
                let sigma_min = (s.vol_var * 240.0).sqrt();
                let mut h = (0.8 * sigma_min).clamp(2e-4, 8e-3);
                if INSTRUMENTS[sym].kind == Kind::Stock && s.open_steps < 1_200 {
                    h *= 2.0;
                }
                h
            }
            _ => c.hs_bp * 1e-4,
        };
        if self.id == FirmId::Citadull {
            hs *= 1.0 + s.toxic;
        }
        hs += c.news_widen * (s.pending.abs() + s.headline.abs());
        let mut size = c.size_usd;
        if self.id == FirmId::Optiverse {
            size *= (8e-4 / hs).clamp(0.3, 2.0);
        }
        if limited {
            hs *= 2.0;
            size *= 0.5;
        }

        let pos = engine
            .account(self.account)
            .map(|a| a.position(SymbolId(sym as u16)).qty)
            .unwrap_or(0);
        let mut target = s.target as f64;
        let mut fair = fair;
        if self.id == FirmId::Bump {
            // Lean with the trend: shift fair value and hold inventory with it.
            let trend = ((s.ema_fast - s.ema_slow) / 0.003).clamp(-1.0, 1.0);
            fair += 0.5 * trend * hs;
            target += 0.5 * trend * s.max_dev as f64;
        }
        let dev = (pos as f64 - target) / (s.max_dev.max(1) as f64);
        let center = fair - (c.skew * hs + INVENTORY_SHIFT) * dev.clamp(-1.0, 1.0);
        let px = center.exp();

        let mut want: Vec<(Side, Price, Qty)> = Vec::with_capacity(2 * c.levels);
        for lvl in 0..c.levels {
            let off = hs + lvl as f64 * c.level_bp * 1e-4;
            let q = qty_for(size * c.size_growth.powi(lvl as i32), px, sym);
            let bid = ((center - off).exp() * 100.0).floor() as Price;
            let mut ask = ((center + off).exp() * 100.0).ceil() as Price;
            if ask <= bid {
                ask = bid + 1;
            }
            if dev < 1.0 && bid >= 1 {
                want.push((Side::Buy, bid, q));
            }
            if dev > -1.0 {
                want.push((Side::Sell, ask, q));
            }
        }
        // Compete back: one tick inside a member at the touch, down to the floor.
        let (top_bid, top_ask) = engine.top(SymbolId(sym as u16));
        if let (Some((b, _)), Some((a, _))) = (top_bid, top_ask) {
            let floor = COMPETE_FLOOR * hs;
            if s.improve[0] && b + 1 < a {
                let lim = ((center - floor).exp() * 100.0).floor() as Price;
                if let Some(w) = want.iter_mut().find(|w| w.0 == Side::Buy && w.1 <= b) {
                    if b < lim {
                        w.1 = b + 1;
                    }
                    w.2 *= COMPETE_SIZE;
                }
            }
            if s.improve[1] && a - 1 > b {
                let lim = ((center + floor).exp() * 100.0).ceil() as Price;
                if let Some(w) = want.iter_mut().find(|w| w.0 == Side::Sell && w.1 >= a) {
                    if a > lim {
                        w.1 = a - 1;
                    }
                    w.2 *= COMPETE_SIZE;
                }
            }
        }
        let best_bid = want.iter().filter(|w| w.0 == Side::Buy).map(|w| w.1).max();
        let best_ask = want.iter().filter(|w| w.0 == Side::Sell).map(|w| w.1).min();
        let spread_bp = match (best_bid, best_ask) {
            (Some(b), Some(a)) => Some((a - b) as f64 / px / 100.0 * 1e4),
            _ => None,
        };
        let account = self.account;
        let s = &mut self.slots[k];
        s.spread_bp = spread_bp;

        // Keep resting orders already at a wanted price; cancel the rest; place what is missing.
        let mut keep = Vec::with_capacity(s.orders.len());
        for &(id, side, price) in &s.orders {
            if engine.order(id).is_none() {
                continue;
            }
            if let Some(i) = want.iter().position(|w| w.0 == side && w.1 == price) {
                want.swap_remove(i);
                keep.push((id, side, price));
            } else {
                let _ = engine.cancel(account, id, ts);
            }
        }
        // A quote that would cross someone else's (stale) quote is moved to one tick inside it
        // rather than rejected, so a side never goes empty behind one mispriced order.
        for (side, mut price, qty) in want {
            match (side, top_bid, top_ask) {
                (Side::Buy, _, Some((a, _))) if price >= a => price = a - 1,
                (Side::Sell, Some((b, _)), _) if price <= b => price = b + 1,
                _ => {}
            }
            if price < 1
                || keep
                    .iter()
                    .any(|k: &(OrderId, Side, Price)| k.1 == side && k.2 == price)
            {
                continue;
            }
            let o = NewOrder {
                account,
                symbol: SymbolId(sym as u16),
                side,
                ty: OrderType::Limit { price },
                qty,
                tif: TimeInForce::Gtc,
                post_only: true,
                client_order_id: None,
            };
            if let Ok(id) = engine.submit(o, ts) {
                if engine.order(id).is_some() {
                    keep.push((id, side, price));
                }
            }
        }
        s.orders = keep;
    }

    /// Citadull: a fill's 5 s markout (fraction of price, signed so negative = adverse).
    pub(crate) fn on_markout(&mut self, sym: usize, markout: f64) {
        if self.id != FirmId::Citadull {
            return;
        }
        let hs = self.cfg.hs_bp * 1e-4;
        if let Some(s) = self.slots.iter_mut().find(|s| s.sym == sym) {
            if markout < 0.0 {
                s.toxic = (s.toxic + 0.5 * (-markout / hs)).min(3.0);
            }
        }
    }

    /// Stops the firm for the season and pulls every quote.
    pub(crate) fn stop(&mut self, engine: &mut Engine, ts: Ts) {
        self.status = FirmStatus::Stopped;
        engine.cancel_all(self.account, None, ts);
        for s in &mut self.slots {
            s.orders.clear();
            s.spread_bp = None;
        }
    }
}
