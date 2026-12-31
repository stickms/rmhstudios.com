//! Tick-count candles: each bar is N consecutive trades (`engine/tick-bars.ts`).

use serde::{Deserialize, Serialize};

use super::decimal::{fixed, number, number_text};
use super::types::{Candle, Id, Trade};

pub const BACKFILL_PAGE: usize = 1_000;
const BACKFILL_MAX_PAGES: usize = 30;
const MAX_BARS: usize = 2_000;
const KEEP_AFTER_TRIM: usize = 1_500;

/// Trades to a bar, for `10T`, `100T` and `1000T`.
pub fn per_bar(interval: &str) -> Option<usize> {
    match interval {
        "10T" => Some(10),
        "100T" => Some(100),
        "1000T" => Some(1000),
        _ => None,
    }
}

/// How deep the backfill goes.
pub fn backfill(n: usize) -> usize {
    (n * 200).min(BACKFILL_PAGE * BACKFILL_MAX_PAGES)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TickBars {
    /// Oldest first; the last may hold fewer than N trades.
    pub bars: Vec<Candle>,
    pub in_last: usize,
    pub last_id: Option<Id>,
}

/// Trade ids are increasing integers as decimal strings: by length, then digits.
pub fn id_after(a: &str, b: Option<&str>) -> bool {
    match b {
        None => true,
        Some(b) => {
            if a.len() == b.len() {
                a > b
            } else {
                a.len() > b.len()
            }
        }
    }
}

fn add_qty(a: &str, b: &str) -> String {
    number_text(number(&fixed(number(a) + number(b), 8)))
}

/// Folds trades (oldest first) into the bars. True when something new arrived.
pub fn fold<'a>(into: &mut TickBars, trades: impl IntoIterator<Item = &'a Trade>, n: usize) -> bool {
    let mut any = false;
    for trade in trades {
        if !id_after(&trade.id.0, into.last_id.as_ref().map(|id| id.0.as_str())) {
            continue;
        }
        any = true;
        match into.bars.last_mut() {
            Some(last) if into.in_last < n => {
                if number(&trade.px) > number(&last.h) {
                    last.h.clone_from(&trade.px);
                }
                if number(&trade.px) < number(&last.l) {
                    last.l.clone_from(&trade.px);
                }
                last.c.clone_from(&trade.px);
                last.v = add_qty(&last.v, &trade.qty);
                into.in_last += 1;
            }
            _ => {
                let px = &trade.px;
                into.bars.push(Candle {
                    t: trade.ts,
                    o: px.clone(),
                    h: px.clone(),
                    l: px.clone(),
                    c: px.clone(),
                    v: trade.qty.clone(),
                });
                into.in_last = 1;
            }
        }
        into.last_id = Some(trade.id.clone());
    }
    if any && into.bars.len() > MAX_BARS {
        into.bars.drain(..into.bars.len() - KEEP_AFTER_TRIM);
    }
    any
}
