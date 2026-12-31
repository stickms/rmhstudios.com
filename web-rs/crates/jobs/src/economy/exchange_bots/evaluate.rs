//! `lib/exchange-bots/evaluate.ts`: a strategy and public market data into intents.

use std::collections::{HashMap, HashSet};

use super::strategy::{Kind, Strategy};

pub struct Candle {
    pub t: f64,
    pub h: f64,
    pub l: f64,
    pub c: f64,
}

pub struct Headline {
    pub id: String,
    pub ts: f64,
    pub symbols: Vec<String>,
}

pub struct View {
    pub symbol: String,
    /// 1-minute candles, oldest first.
    pub candles: Vec<Candle>,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub last: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct Position {
    /// Signed: negative is a short.
    pub qty: f64,
    pub avg_px: f64,
    pub opened_at: Option<f64>,
}

pub struct Look<'a> {
    pub now: f64,
    pub equity: f64,
    pub long_short: bool,
    pub views: &'a HashMap<&'a str, &'a View>,
    pub positions: &'a HashMap<String, Position>,
    pub news: &'a [Headline],
    pub seen: &'a HashSet<&'a str>,
}

#[derive(Debug, PartialEq)]
pub enum Intent {
    Enter { symbol: String, buy: bool, news_id: Option<String> },
    Exit { symbol: String, stop: bool },
    Target { symbol: String, qty: f64 },
    Quote { symbol: String, bids: Vec<f64>, asks: Vec<f64> },
}

impl Intent {
    pub fn symbol(&self) -> &str {
        match self {
            Intent::Enter { symbol, .. }
            | Intent::Exit { symbol, .. }
            | Intent::Target { symbol, .. }
            | Intent::Quote { symbol, .. } => symbol,
        }
    }
}

pub fn mid(v: &View) -> Option<f64> {
    if let (Some(bid), Some(ask)) = (v.bid, v.ask)
        && bid > 0.0
        && ask >= bid
    {
        return Some((bid + ask) / 2.0);
    }
    v.last.or_else(|| v.candles.last().map(|c| c.c))
}

fn last(candles: &[Candle], n: usize) -> &[Candle] {
    &candles[candles.len().saturating_sub(n)..]
}

/// Stop-loss, take-profit and holding-period exits. `Some(true)` is a stop.
fn risk_exit(s: &Strategy, p: Option<&Position>, mid: f64, now: f64) -> Option<bool> {
    let p = p.filter(|p| p.qty != 0.0 && p.avg_px > 0.0)?;
    let moved = ((mid - p.avg_px) / p.avg_px) * 100.0 * p.qty.signum();
    if moved <= -s.stop_loss_pct {
        return Some(true);
    }
    let held = p.opened_at.is_some_and(|at| now - at >= s.holding_minutes * 60_000.0);
    (moved >= s.take_profit_pct || held).then_some(false)
}

/// The kind's own rule: buy or sell, with the headline it answers.
fn signal(
    s: &Strategy,
    v: &View,
    mid: f64,
    look: &Look,
    rnd: &mut impl FnMut() -> f64,
) -> Option<(bool, Option<String>)> {
    match &s.kind {
        Kind::Momentum { lookback, threshold_pct } => {
            let xs = last(&v.candles, lookback + 1);
            if xs.len() < lookback + 1 {
                return None;
            }
            let ret = (xs[xs.len() - 1].c / xs[0].c - 1.0) * 100.0;
            if ret >= *threshold_pct { Some((true, None)) } else { (ret <= -threshold_pct).then_some((false, None)) }
        }
        Kind::MeanReversion { lookback, z_entry } => {
            let xs = last(&v.candles, *lookback);
            if xs.len() < *lookback {
                return None;
            }
            let n = xs.len() as f64;
            let mean = xs.iter().fold(0.0, |a, c| a + c.c) / n;
            let std = (xs.iter().fold(0.0, |a, c| a + (c.c - mean) * (c.c - mean)) / n).sqrt();
            if std <= 0.0 {
                return None;
            }
            let z = (mid - mean) / std;
            if z <= -z_entry { Some((true, None)) } else { (z >= *z_entry).then_some((false, None)) }
        }
        Kind::Breakout { lookback, buffer_pct } => {
            let all = &v.candles[..v.candles.len().saturating_sub(1)];
            let prior = last(all, *lookback);
            if prior.len() < *lookback {
                return None;
            }
            let hi = prior.iter().fold(f64::NEG_INFINITY, |a, c| a.max(c.h));
            let lo = prior.iter().fold(f64::INFINITY, |a, c| a.min(c.l));
            if mid > hi * (1.0 + buffer_pct / 100.0) {
                Some((true, None))
            } else {
                (mid < lo * (1.0 - buffer_pct / 100.0)).then_some((false, None))
            }
        }
        Kind::DipBuyer { lookback, drop_pct } => {
            let prior = last(&v.candles, *lookback);
            if prior.len() < *lookback {
                return None;
            }
            let hi = prior.iter().fold(f64::NEG_INFINITY, |a, c| a.max(c.h));
            (((hi - mid) / hi) * 100.0 >= *drop_pct).then_some((true, None))
        }
        Kind::NewsReactive { react_within_min, fade, min_move_pct } => {
            // The newest unseen headline on this symbol inside the reaction window; of two at once, the first.
            let mut newest: Option<&Headline> = None;
            for h in look.news {
                let age = look.now - h.ts;
                let fits = h.symbols.contains(&v.symbol)
                    && !look.seen.contains(h.id.as_str())
                    && age >= 0.0
                    && age <= react_within_min * 60_000.0;
                if fits && newest.is_none_or(|n| h.ts > n.ts) {
                    newest = Some(h);
                }
            }
            let h = newest?;
            let before = v.candles.iter().rev().find(|c| c.t <= h.ts)?;
            let moved = (mid / before.c - 1.0) * 100.0;
            if moved.abs() < *min_move_pct {
                return None;
            }
            Some(((moved > 0.0) != *fade, Some(h.id.clone())))
        }
        Kind::Vibes { trade_prob } => (rnd() < *trade_prob).then(|| (rnd() < 0.55, None)),
        Kind::Rebalancer { .. } | Kind::PassiveLp { .. } => None,
    }
}

/// Every intent a strategy has this look, one per symbol at most.
pub fn evaluate(s: &Strategy, look: &Look, rnd: &mut impl FnMut() -> f64) -> Vec<Intent> {
    let mut out = Vec::new();
    for symbol in &s.symbols {
        let Some(v) = look.views.get(symbol.as_str()) else { continue };
        let Some(mid) = mid(v) else { continue };
        let p = look.positions.get(symbol);
        let symbol = symbol.clone();
        match &s.kind {
            Kind::PassiveLp { half_spread_bps, levels, inventory_limit_pct } => {
                let spread = half_spread_bps / 10_000.0;
                let held_pct = p.map_or(0.0, |p| ((p.qty * mid) / look.equity.max(1.0)) * 100.0);
                let (mut bids, mut asks) = (Vec::new(), Vec::new());
                for i in 0..*levels {
                    let k = 1.0 + f64::from(i) * 0.5;
                    if held_pct < *inventory_limit_pct {
                        bids.push(mid * (1.0 - spread * k));
                    }
                    let can_sell =
                        p.is_some_and(|p| p.qty > 0.0) || (look.long_short && held_pct > -inventory_limit_pct);
                    if can_sell {
                        asks.push(mid * (1.0 + spread * k));
                    }
                }
                out.push(Intent::Quote { symbol, bids, asks });
            }
            Kind::Rebalancer { weights, band_pct } => {
                let weight = weights.get(&symbol).copied().unwrap_or(0.0);
                let target = (weight * look.equity) / mid;
                let band = (band_pct / 100.0) * target.abs().max(1e-9);
                if (p.map_or(0.0, |p| p.qty) - target).abs() > band {
                    out.push(Intent::Target { symbol, qty: target });
                }
            }
            _ => {
                if let Some(stop) = risk_exit(s, p, mid, look.now) {
                    out.push(Intent::Exit { symbol, stop });
                    continue;
                }
                let Some((buy, news_id)) = signal(s, v, mid, look, rnd) else { continue };
                let held = p.map_or(0.0, |p| p.qty);
                // A signal against the position closes it; long-only never sells what it does not hold.
                if (!buy && held > 0.0) || (buy && held < 0.0) {
                    out.push(Intent::Exit { symbol, stop: false });
                } else if buy || look.long_short {
                    out.push(Intent::Enter { symbol, buy, news_id });
                }
            }
        }
    }
    out
}
