//! The member's account at live prices (`engine/live-account.ts`): the same floats, truncating toward zero.

use std::collections::BTreeMap;

use super::decimal::{PRICE_DECIMALS, fixed, from_units, to_units};
use super::margin::MAINTENANCE_PCT;
use super::types::{Account, MarginStatus, Position, Ticker};

pub type Tickers = BTreeMap<String, Ticker>;

fn cents(d: Option<&str>) -> Option<f64> {
    to_units(d?, PRICE_DECIMALS).map(|n| n as f64)
}

/// `fromUnits` of a number of cents.
pub fn money(n: f64) -> String {
    from_units(n.trunc() as i64, PRICE_DECIMALS)
}

/// A position's quantity is in whole units of its own last decimal.
fn decimals_of(p: &Position) -> u32 {
    p.qty.split('.').nth(1).map_or(0, str::len) as u32
}
fn scale_of(p: &Position) -> f64 {
    10f64.powi(decimals_of(p) as i32)
}
fn units_of(p: &Position) -> f64 {
    to_units(&p.qty, decimals_of(p)).unwrap_or(0) as f64
}

fn last_cents(p: &Position, tickers: &Tickers) -> Option<f64> {
    cents(tickers.get(&p.symbol).and_then(|t| t.last.as_deref())).or_else(|| cents(p.last.as_deref()))
}

/// The risk mark: the live mid, else the last trade.
fn risk_cents(p: &Position, tickers: &Tickers) -> Option<f64> {
    let t = tickers.get(&p.symbol);
    let bid = cents(t.and_then(|t| t.bid.as_deref()));
    let ask = cents(t.and_then(|t| t.ask.as_deref()));
    match (bid, ask) {
        (Some(bid), Some(ask)) => Some(((bid + ask) / 2.0).trunc()),
        _ => last_cents(p, tickers),
    }
}

fn live(account: &Account, tickers: &Tickers) -> bool {
    account.positions.iter().any(|p| tickers.contains_key(&p.symbol))
}

pub fn position_last(p: &Position, tickers: &Tickers) -> Option<String> {
    last_cents(p, tickers).map(money)
}

pub fn position_pnl(p: &Position, tickers: &Tickers) -> String {
    let last = last_cents(p, tickers);
    let avg = cents(Some(&p.avg_px)).unwrap_or(0.0);
    match last {
        Some(last) if tickers.contains_key(&p.symbol) => money((((last - avg) * units_of(p)) / scale_of(p)).trunc()),
        _ => p.unrealized_pnl.clone(),
    }
}

pub fn position_pnl_pct(p: &Position, tickers: &Tickers) -> Option<String> {
    let avg = cents(Some(&p.avg_px)).unwrap_or(0.0);
    let last = last_cents(p, tickers)?;
    if avg == 0.0 {
        return None;
    }
    let units = units_of(p);
    let sign = if units > 0.0 {
        1.0
    } else if units < 0.0 {
        -1.0
    } else {
        0.0
    };
    Some(fixed(((last - avg) / avg) * 100.0 * sign, 2))
}

/// Market value at the last trade (negative for a short).
pub fn position_value(p: &Position, tickers: &Tickers) -> String {
    let px = last_cents(p, tickers).or_else(|| cents(Some(&p.avg_px))).unwrap_or(0.0);
    money(((px * units_of(p)) / scale_of(p)).trunc())
}

pub fn live_equity(account: &Account, tickers: &Tickers) -> String {
    if !live(account, tickers) {
        return account.equity.clone();
    }
    let mut equity = cents(Some(&account.cash)).unwrap_or(0.0);
    for p in &account.positions {
        let px = last_cents(p, tickers).or_else(|| cents(Some(&p.avg_px))).unwrap_or(0.0);
        equity += ((px * units_of(p)) / scale_of(p)).trunc();
    }
    money(equity)
}

struct Risk {
    equity: f64,
    short_value: f64,
    maintenance: f64,
    status: MarginStatus,
}

fn risk(account: &Account, tickers: &Tickers) -> Risk {
    let mut equity = cents(Some(&account.cash)).unwrap_or(0.0);
    let mut short_value = 0.0;
    for p in &account.positions {
        let Some(mark) = risk_cents(p, tickers) else { continue };
        let v = mark * units_of(p);
        let s = scale_of(p);
        if v > 0.0 {
            equity += (v / s).trunc();
        } else if v < 0.0 {
            let value = (-v / s).ceil();
            equity -= value;
            short_value += value;
        }
    }
    let maintenance = ((short_value * MAINTENANCE_PCT) / 100.0).ceil();
    let status = if short_value == 0.0 {
        MarginStatus::None
    } else if equity < maintenance {
        MarginStatus::BuyIn
    } else if equity * 2.0 < maintenance * 3.0 {
        MarginStatus::Warning
    } else {
        MarginStatus::Ok
    };
    Risk { equity, short_value, maintenance, status }
}

pub fn live_short_value(account: &Account, tickers: &Tickers) -> Option<String> {
    if live(account, tickers) { Some(money(risk(account, tickers).short_value)) } else { account.short_value.clone() }
}

pub fn live_maintenance(account: &Account, tickers: &Tickers) -> Option<String> {
    if live(account, tickers) { Some(money(risk(account, tickers).maintenance)) } else { account.maintenance.clone() }
}

/// None when the exchange says nothing of margin (`selectMarginStatus`).
pub fn margin_status(account: &Account, tickers: &Tickers) -> Option<MarginStatus> {
    let said = account.margin_status?;
    Some(if live(account, tickers) { risk(account, tickers).status } else { said })
}

/// A short's estimated buy-in price, others held still. None for a long.
pub fn position_buy_in(account: &Account, p: &Position, tickers: &Tickers) -> Option<String> {
    let q = units_of(p);
    if q >= 0.0 {
        return None;
    }
    let Some(mark) = risk_cents(p, tickers).filter(|_| live(account, tickers)) else { return p.buy_in_px.clone() };
    let r = risk(account, tickers);
    let room = (r.equity - r.maintenance) * scale_of(p) * 100.0;
    let per_unit = (100.0 + MAINTENANCE_PCT) * -q;
    Some(money(0f64.max(mark + (room / per_unit).floor())))
}
