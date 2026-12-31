//! One door to every sum, for the comparison with the TypeScript (`trace.ts`, `tests/traces.rs`). Each answer is said as
//! words, a float by its bits, so that "equal" means equal.

use kit::json::read;
use serde::{Deserialize, Serialize};

use super::decimal::{check_price, check_qty, fixed, format_compact, format_dec, from_units, number, to_units};
use super::margin::Funds;
use super::types::{Account, Candle, Levels, Market, OrderKind, Side, Tif, Trade};
use super::{book::Book, drawings, indicators, live, share, tick_bars, ticket};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Said {
    pub out: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Delta {
    pub seq: f64,
    #[serde(flatten)]
    pub levels: Levels,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormAct {
    pub side: Side,
    #[serde(rename = "type")]
    pub kind: OrderKind,
    pub tif: Tif,
    pub post_only: bool,
    pub price: String,
    pub qty: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AroundAct {
    pub symbol: String,
    pub market: Option<Market>,
    pub bid: Option<String>,
    pub ask: Option<String>,
    pub tier: i64,
    pub account: Option<FundsAct>,
    pub held: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FundsAct {
    pub equity: String,
    pub short_value: Option<String>,
    pub available: Option<String>,
    pub cash: String,
    pub reserved: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)] // one at a time, in a test
pub enum Act {
    Units(String, u32),
    Format(Option<String>, u32, bool),
    Compact(Option<String>),
    Fixed(f64, usize),
    Check(String, String, u32),
    Ticket(FormAct, AroundAct),
    /// The account and the tickers, and below the candles and the trades, as the wire has them: read by `kit::json`.
    Live(String, String),
    Indicators(String, usize),
    Book(f64, Levels, Vec<Delta>),
    TickBars(String, usize, usize),
    Drawings(String),
    Time(Vec<f64>, f64, f64),
    Hit(Vec<drawings::Projected>, drawings::Pt, f64, Option<String>),
    Share(Vec<(f64, f64)>, (f64, f64), (f64, f64), f64, i64, String),
}

fn bits(x: f64) -> String {
    // One NaN is as good as another.
    if x.is_nan() { "nan".into() } else { format!("{:016x}", x.to_bits()) }
}

fn opt<T: ToString>(x: Option<T>) -> String {
    x.map_or("null".into(), |x| x.to_string())
}

pub fn answer(act: &Act) -> Said {
    let mut out: Vec<String> = Vec::new();
    match act {
        Act::Units(s, d) => {
            let n = to_units(s, *d);
            out.push(opt(n));
            if let Some(n) = n {
                out.push(from_units(n, *d));
            }
        }
        Act::Format(s, d, signed) => out.push(format_dec(s.as_deref(), *d, *signed)),
        Act::Compact(s) => out.push(format_compact(s.as_deref())),
        Act::Fixed(x, d) => out.push(fixed(*x, *d)),
        Act::Check(price, qty, d) => {
            out.push(opt(check_price(price, qty)));
            out.push(opt(check_qty(price, *d)));
        }
        Act::Ticket(f, a) => {
            let form = ticket::Form {
                side: f.side,
                kind: f.kind,
                tif: f.tif,
                post_only: f.post_only,
                price: f.price.clone(),
                qty: f.qty.clone(),
            };
            let around = ticket::Around {
                symbol: &a.symbol,
                market: a.market.as_ref(),
                bid: a.bid.as_deref(),
                ask: a.ask.as_deref(),
                tier: a.tier,
                funds: a.account.as_ref().map(|f| Funds {
                    equity: &f.equity,
                    short_value: f.short_value.as_deref(),
                    available: f.available.as_deref(),
                    cash: &f.cash,
                    reserved: &f.reserved,
                }),
                held: &a.held,
            };
            let t = ticket::Ticket::of(&form, around);
            out.extend([
                opt(t.qty_ok),
                opt(t.price_ok),
                t.limit_px.to_owned(),
                t.crosses.to_string(),
                opt(t.fee.clone()),
                opt(t.rate.map(|(stock, micro)| super::fees::format_rate(stock, micro))),
                t.held_units.to_string(),
                t.opens_short.to_string(),
                t.no_margin.to_string(),
                t.covers.to_string(),
                t.valid.to_string(),
            ]);
            match t.short {
                Some(s) => out.extend([
                    s.short_units.to_string(),
                    bits(s.required),
                    bits(s.available),
                    bits(s.locked),
                    s.buy_in_px.map_or("null".into(), bits),
                    s.enough.to_string(),
                ]),
                None => out.push("null".into()),
            }
            match t.order(&form) {
                Some(o) => out.extend([
                    o.symbol,
                    format!("{:?} {:?}", o.side, o.kind).to_lowercase(),
                    o.qty,
                    opt(o.price),
                    o.tif.word().into(),
                    opt(o.post_only),
                ]),
                None => out.push("null".into()),
            }
        }
        Act::Live(account, tickers) => {
            let (Some(account), Some(tickers)) = (read::<Account>(account), read::<live::Tickers>(tickers)) else {
                return Said { out: vec!["unread".into()] };
            };
            let (account, tickers) = (&account, &tickers);
            out.push(live::live_equity(account, tickers));
            out.push(opt(live::live_short_value(account, tickers)));
            out.push(opt(live::live_maintenance(account, tickers)));
            out.push(opt(live::margin_status(account, tickers).map(|s| format!("{s:?}").to_lowercase())));
            for p in &account.positions {
                out.push(opt(live::position_last(p, tickers)));
                out.push(live::position_pnl(p, tickers));
                out.push(opt(live::position_pnl_pct(p, tickers)));
                out.push(live::position_value(p, tickers));
                out.push(opt(live::position_buy_in(account, p, tickers)));
            }
        }
        Act::Indicators(candles, period) => {
            let Some(candles) = read::<Vec<Candle>>(candles) else { return Said { out: vec!["unread".into()] } };
            let candles = &candles;
            let closes = indicators::closes(candles);
            for points in [
                indicators::sma(&closes, *period),
                indicators::ema(&closes, *period),
                indicators::vwap(candles),
                indicators::rsi(&closes, 14),
            ] {
                out.push("-".into());
                out.extend(points.iter().map(|p| [candles[p.at].t.0.to_string(), bits(p.value)].join(":")));
            }
            for b in indicators::bollinger(&closes, 20, 2.0) {
                out.extend([bits(b.upper), bits(b.middle), bits(b.lower)]);
            }
            out.push("-".into());
            for m in indicators::macd(&closes, 12, 26, 9) {
                out.extend([candles[m.at].t.0.to_string(), bits(m.macd), bits(m.signal), bits(m.hist)]);
            }
        }
        Act::Book(seq, snapshot, deltas) => {
            let mut book = Book::new(*seq, snapshot);
            for d in deltas {
                out.push(format!("{:?}", book.apply(d.seq, &d.levels)).to_lowercase());
                for bids in [true, false] {
                    for (px, q) in book.levels(bids, 12) {
                        out.push([px, q].join("x"));
                    }
                }
            }
        }
        Act::TickBars(trades, n, chunk) => {
            let Some(trades) = read::<Vec<Trade>>(trades) else { return Said { out: vec!["unread".into()] } };
            let mut bars = tick_bars::TickBars::default();
            for part in trades.chunks((*chunk).max(1)) {
                out.push(tick_bars::fold(&mut bars, part, *n).to_string());
            }
            out.push(bars.in_last.to_string());
            out.push(opt(bars.last_id.map(|id| id.0)));
            for c in bars.bars {
                out.push([c.t.0.to_string(), c.o, c.h, c.l, c.c, c.v].join(" "));
            }
        }
        Act::Drawings(raw) => {
            let list = drawings::parse(Some(raw));
            for d in &list {
                out.push(d.id.clone());
                out.push(format!("{:?}", d.kind).to_lowercase());
                out.extend(d.points.iter().flat_map(|a| [bits(a.t), bits(a.p)]));
                out.push(opt(d.text.clone()));
            }
        }
        Act::Time(times, x, step) => {
            let logical = drawings::time_to_logical(times, *x, *step);
            out.push(bits(logical));
            out.push(bits(drawings::logical_to_time(times, logical * 0.5 + 1.0, *step)));
        }
        Act::Hit(items, p, tol, selected) => {
            out.push(match drawings::hit_test(items, *p, *tol, selected.as_deref()) {
                Some((id, handle)) => [id, opt(handle)].join(":"),
                None => "null".into(),
            });
        }
        Act::Share(points, entry, exit, hold, bp, dec) => {
            let g = share::spark(points, *entry, *exit, 320.0, 88.0, 6.0);
            for (x, y) in g.line.iter().chain([&g.entry, &g.exit]) {
                out.extend([bits(*x), bits(*y)]);
            }
            out.push(share::hold_label(*hold));
            out.push(share::bp_to_pct(*bp));
            out.push(share::grouped(dec));
            out.push(number(dec).to_string());
        }
    }
    Said { out }
}
