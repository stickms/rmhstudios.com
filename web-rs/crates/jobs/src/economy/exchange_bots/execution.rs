//! `lib/exchange-bots/execution.ts`: intents into cancels and orders, by the bot's tier and inside the caps.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::evaluate::{Intent, Position, View, mid};
use super::strategy::{Kind, Strategy};

#[derive(Clone, Copy, PartialEq)]
pub enum Tier {
    Sloppy,
    Average,
    Skilled,
}

impl Tier {
    pub fn of(name: &str) -> Tier {
        match name {
            "sloppy" => Tier::Sloppy,
            "skilled" => Tier::Skilled,
            _ => Tier::Average,
        }
    }
}

pub struct Spec {
    pub tick: String,
    pub qty_decimals: u32,
}

pub struct Open {
    pub id: String,
    pub symbol: String,
    pub buy: bool,
    pub price: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct Caps {
    pub max_open: i64,
    pub max_position_pct: f64,
}

#[derive(Debug, PartialEq)]
pub struct Order {
    pub symbol: String,
    pub buy: bool,
    pub market: bool,
    pub qty: String,
    pub price: Option<String>,
    pub tif: &'static str,
    pub post_only: bool,
}

impl Order {
    pub fn body(&self) -> Value {
        let mut body = json!({
            "symbol": self.symbol,
            "side": if self.buy { "buy" } else { "sell" },
            "type": if self.market { "market" } else { "limit" },
            "qty": self.qty,
            "tif": self.tif,
        });
        if let Some(price) = &self.price {
            body["price"] = json!(price);
        }
        if self.post_only {
            body["postOnly"] = json!(true);
        }
        body
    }
}

/// `Number.prototype.toFixed`: the exact value of the double, a tie going away from zero.
pub fn to_fixed(value: f64, digits: usize) -> String {
    let exact = format!("{:.80}", value.abs());
    let (whole, part) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut kept: Vec<u8> = whole.bytes().chain(part.bytes().take(digits)).collect();
    if part.as_bytes().get(digits).is_some_and(|next| *next >= b'5') {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, b'1');
                break;
            }
            i -= 1;
            if kept[i] == b'9' {
                kept[i] = b'0';
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let mut text = String::from_utf8(kept).unwrap_or_default();
    if digits > 0 {
        text.insert(text.len() - digits, '.');
    }
    if value < 0.0 {
        text.insert(0, '-');
    }
    text
}

/// The strategy as this tier runs it.
pub fn tier_strategy(s: &Strategy, tier: Tier, must_rest: bool) -> Strategy {
    let mut t = s.clone();
    match tier {
        Tier::Sloppy => {
            t.order_pct_equity = (s.order_pct_equity * 2.0).min(20.0);
            t.stop_loss_pct = s.stop_loss_pct / 2.0;
            t.take_profit_pct = s.take_profit_pct / 2.0;
            t.marketable = !(must_rest || matches!(s.kind, Kind::PassiveLp { .. }));
            if let Kind::PassiveLp { half_spread_bps, .. } = &mut t.kind {
                *half_spread_bps = (*half_spread_bps * 0.6).max(1.0);
            }
        }
        Tier::Skilled => {
            t.order_pct_equity = s.order_pct_equity.min(5.0);
            t.marketable = false;
        }
        Tier::Average => t.marketable = !must_rest && s.marketable,
    }
    t
}

/// Seconds until the next look: sloppy bots react late and unevenly, skilled ones on time.
pub fn next_look_delay(s: &Strategy, tier: Tier, rnd: &mut impl FnMut() -> f64) -> f64 {
    let (lo, hi) = match tier {
        Tier::Sloppy => (1.0, 3.0),
        Tier::Average => (0.8, 1.4),
        Tier::Skilled => (0.9, 1.1),
    };
    s.act_every_sec * (lo + (hi - lo) * rnd())
}

/// A price on the tick: down for a bid, up for an ask, so a resting quote never crosses by rounding.
fn to_tick(px: f64, spec: &Spec, down: bool) -> Option<String> {
    let tick = site_api::js::number(&spec.tick);
    if !(tick > 0.0 && px > 0.0) {
        return None;
    }
    let n = if down { (px / tick + 1e-9).floor() } else { (px / tick - 1e-9).ceil() };
    let decimals = spec.tick.split_once('.').map_or(0, |(_, part)| part.len());
    (n > 0.0).then(|| to_fixed(n * tick, decimals))
}

/// A quantity floored to the instrument's decimals; None when nothing is left.
fn to_qty(qty: f64, spec: &Spec) -> Option<String> {
    let f = 10f64.powi(spec.qty_decimals as i32);
    let n = (qty.abs() * f + 1e-9).floor();
    (n > 0.0).then(|| to_fixed(n / f, spec.qty_decimals as usize))
}

pub struct Input<'a> {
    pub intents: &'a [Intent],
    pub strategy: &'a Strategy,
    pub tier: Tier,
    pub equity: f64,
    pub free_cash: f64,
    pub long_short: bool,
    pub views: &'a HashMap<&'a str, &'a View>,
    pub specs: &'a HashMap<String, Spec>,
    pub positions: &'a HashMap<String, Position>,
    pub open: &'a [Open],
    pub caps: Caps,
}

#[derive(Default)]
pub struct Plan {
    pub cancels: Vec<String>,
    pub orders: Vec<Order>,
}

struct Budget {
    open: i64,
    cash: f64,
    max_open: i64,
}

impl Budget {
    fn place(&mut self, plan: &mut Plan, order: Order, notional: f64) {
        if self.open >= self.max_open && order.tif == "gtc" {
            return;
        }
        if order.buy {
            if notional > self.cash {
                return;
            }
            self.cash -= notional;
        }
        if order.tif == "gtc" {
            self.open += 1;
        }
        plan.orders.push(order);
    }
}

fn number(text: &str) -> f64 {
    site_api::js::number(text)
}

/// Cancels first: they free order slots and reserved cash.
pub fn plan(input: &Input, rnd: &mut impl FnMut() -> f64) -> Plan {
    let s = input.strategy;
    let sloppy = input.tier == Tier::Sloppy;
    let mut plan = Plan::default();
    let mut budget = Budget { open: input.open.len() as i64, cash: input.free_cash, max_open: input.caps.max_open };
    // The largest |position| the caps allow in a symbol, in units.
    let max_qty = |mid: f64| {
        let own = if sloppy { 100.0 } else { s.max_position_pct };
        ((input.caps.max_position_pct.min(own) / 100.0) * input.equity) / mid
    };

    for intent in input.intents {
        let symbol = intent.symbol();
        let (Some(v), Some(spec)) = (input.views.get(symbol), input.specs.get(symbol)) else { continue };
        let Some(mid) = mid(v) else { continue };
        let held = input.positions.get(symbol).map_or(0.0, |p| p.qty);
        let mine: Vec<&Open> = input.open.iter().filter(|o| o.symbol == symbol).collect();
        let cap = max_qty(mid);
        let order = |buy, market, qty, price, tif, post_only| Order {
            symbol: symbol.to_owned(),
            buy,
            market,
            qty,
            price,
            tif,
            post_only,
        };

        if let Intent::Quote { bids, asks, .. } = intent {
            let want: Vec<(bool, String)> = (bids.iter().map(|p| (true, to_tick(*p, spec, true))))
                .chain(asks.iter().map(|p| (false, to_tick(*p, spec, false))))
                .filter_map(|(buy, price)| Some((buy, price?)))
                // A skilled maker never quotes inside the market it joins: at worst it joins the touch.
                .filter(|(buy, price)| {
                    input.tier != Tier::Skilled
                        || if *buy {
                            v.bid.is_none_or(|bid| number(price) <= bid)
                        } else {
                            v.ask.is_none_or(|ask| number(price) >= ask)
                        }
                })
                .collect();
            // A resting quote that is still on a wanted price stays.
            let mut kept: HashSet<(bool, &str)> = HashSet::new();
            for o in &mine {
                let found = want
                    .iter()
                    .find(|(buy, price)| *buy == o.buy && o.price.is_some_and(|at| (number(price) - at).abs() < 1e-9));
                if !found.is_some_and(|(buy, price)| kept.insert((*buy, price))) {
                    plan.cancels.push(o.id.clone());
                    budget.open -= 1;
                }
            }
            let size = ((s.order_pct_equity / 100.0) * input.equity).min(cap * mid) / mid;
            for (buy, price) in &want {
                if kept.contains(&(*buy, price.as_str())) {
                    continue;
                }
                let room = if *buy {
                    cap - held
                } else if input.long_short {
                    cap + held
                } else {
                    held
                };
                let Some(qty) = to_qty(size.min(room.max(0.0)), spec) else { continue };
                let notional = number(&qty) * number(price);
                budget.place(&mut plan, order(*buy, false, qty, Some(price.clone()), "gtc", true), notional);
            }
            continue;
        }

        // Every other intent replaces the bot's working orders in the symbol.
        for o in &mine {
            plan.cancels.push(o.id.clone());
            budget.open -= 1;
        }
        let (buy, qty, urgent) = match intent {
            Intent::Exit { stop, .. } => {
                if held == 0.0 {
                    continue;
                }
                // Stops and panics cross the spread; a planned exit may rest.
                (held <= 0.0, held.abs(), sloppy || *stop || s.marketable)
            }
            Intent::Target { qty, .. } => {
                let least = if input.long_short { -cap } else { 0.0 };
                let delta = least.max(cap.min(*qty)) - held;
                if delta == 0.0 {
                    continue;
                }
                let buy = delta > 0.0;
                let mut qty = delta.abs();
                if !buy && !input.long_short {
                    qty = qty.min(held.max(0.0));
                }
                (buy, qty, s.marketable)
            }
            Intent::Enter { buy, .. } => {
                let want = ((s.order_pct_equity / 100.0) * input.equity) / mid;
                let room = if *buy {
                    cap - held
                } else if input.long_short {
                    cap + held
                } else {
                    0.0
                };
                (*buy, want.min(room.max(0.0)), s.marketable)
            }
            Intent::Quote { .. } => continue,
        };
        let Some(qty) = to_qty(qty, spec) else { continue };
        let made = if urgent && sloppy {
            Some(order(buy, true, qty.clone(), None, "ioc", false))
        } else if urgent {
            // A marketable limit a little through the touch: it takes what is there without walking the book.
            let touch = if buy { v.ask } else { v.bid };
            touch
                .and_then(|touch| to_tick(touch * if buy { 1.002 } else { 0.998 }, spec, !buy))
                .map(|price| order(buy, false, qty.clone(), Some(price), "ioc", false))
        } else {
            // Join the touch (or the mid, when the book is one-sided), post-only so it only adds liquidity.
            let at = if buy { v.bid.unwrap_or(mid * 0.999) } else { v.ask.unwrap_or(mid * 1.001) };
            to_tick(at, spec, buy).map(|price| order(buy, false, qty.clone(), Some(price), "gtc", true))
        };
        let Some(made) = made else { continue };
        let px = match &made.price {
            Some(price) => number(price),
            None if buy => v.ask.unwrap_or(mid) * 1.01,
            None => mid,
        };
        let notional = number(&qty) * px;
        budget.place(&mut plan, made, notional);
    }

    // Overtrading: a sloppy bot now and then throws in an unplanned small trade.
    if sloppy && rnd() < 0.15 {
        let symbol = &s.symbols[((rnd() * s.symbols.len() as f64) as usize).min(s.symbols.len() - 1)];
        let v = input.views.get(symbol.as_str());
        let spec = input.specs.get(symbol);
        let at = v.and_then(|v| mid(v));
        let held = input.positions.get(symbol).map_or(0.0, |p| p.qty);
        if let (Some(v), Some(spec), Some(mid)) = (v, spec, at)
            && !plan.orders.iter().any(|o| o.symbol == *symbol)
        {
            let buy = !(held > 0.0 && rnd() < 0.4);
            let room = if buy { max_qty(mid) - held } else { held };
            if let Some(qty) = to_qty(((0.01 * input.equity) / mid).min(room.max(0.0)), spec) {
                let notional = number(&qty) * v.ask.unwrap_or(mid) * 1.01;
                let order =
                    Order { symbol: symbol.clone(), buy, market: true, qty, price: None, tif: "ioc", post_only: false };
                budget.place(&mut plan, order, notional);
            }
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_is_javascripts() {
        let cases = [(0.125, 2, "0.13"), (1.005, 2, "1.00"), (-0.5, 0, "-1"), (9.996, 2, "10.00"), (3.0, 4, "3.0000")];
        for (value, digits, text) in cases {
            assert_eq!(to_fixed(value, digits), text);
        }
    }
}
