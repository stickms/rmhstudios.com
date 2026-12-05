//! Sub-minute candles (1s, 5s, 15s): kept in memory only, never in `exchange_candle` (at 23 symbols that would be
//! millions of rows a day). One ring per symbol and interval holds the bars of the last [`FINE_INTERVALS`] window;
//! a second, interval or bucket without a trade has no bar. A restart rebuilds the rings from `exchange_trade`
//! ([`FineRebuild`]), so history is limited to the window and to the 7 days trades are kept.
//!
//! Memory: at most 7 200 + 4 320 + 2 880 bars of 48 bytes per symbol (VecDeque rounds capacity up to a power of
//! two: about 1 MB), so about 24 MB for 23 symbols and RMH20 when every second trades, well inside the
//! container's 512 MB.

use std::collections::{HashMap, VecDeque};

use rmx_core::{Price, Qty, Ts, INSTRUMENTS};

use crate::state::{index_of, Candle, INDEX_SYMBOL};

const HOUR: Ts = 3_600_000;

/// (name, bar length ms, history kept ms).
pub const FINE_INTERVALS: [(&str, Ts, Ts); 3] = [
    ("1s", 1_000, 2 * HOUR),
    ("5s", 5_000, 6 * HOUR),
    ("15s", 15_000, 12 * HOUR),
];

/// The longest window: how far back a restart reads trades.
pub const FINE_HISTORY_MS: Ts = 12 * HOUR;

pub fn is_fine(iv: &str) -> bool {
    FINE_INTERVALS.iter().any(|(n, _, _)| *n == iv)
}

#[derive(Debug, Default)]
pub struct FineCandles {
    /// Keyed by (symbol, interval); bars oldest first.
    rings: HashMap<(String, &'static str), VecDeque<Candle>>,
}

impl FineCandles {
    /// Adds a trade to every sub-minute interval of `sym` and returns each interval's updated bar.
    /// A trade older than the newest bar (never from the engine, whose clock only moves forward) is ignored.
    pub fn trade(&mut self, sym: &str, ts: Ts, px: Price, qty: Qty) -> Vec<(&'static str, Candle)> {
        let mut out = Vec::with_capacity(FINE_INTERVALS.len());
        for (iv, ms, keep) in FINE_INTERVALS {
            let t = ts - ts.rem_euclid(ms);
            let ring = self.rings.entry((sym.to_string(), iv)).or_default();
            match ring.back_mut() {
                Some(c) if c.t == t => {
                    c.h = c.h.max(px);
                    c.l = c.l.min(px);
                    c.c = px;
                    c.v += qty;
                }
                Some(c) if c.t > t => continue,
                _ => {
                    ring.push_back(Candle {
                        t,
                        o: px,
                        h: px,
                        l: px,
                        c: px,
                        v: qty,
                    });
                    while ring.front().is_some_and(|f| f.t <= t - keep) {
                        ring.pop_front();
                    }
                }
            }
            out.push((iv, *ring.back().expect("just pushed")));
        }
        out
    }

    /// The forming (newest) bar.
    pub fn last(&self, sym: &str, iv: &str) -> Option<&Candle> {
        self.ring(sym, iv)?.back()
    }

    /// Bars with `from <= t <= to`, the newest `limit` of them, oldest first (the REST shape).
    pub fn range(&self, sym: &str, iv: &str, from: Ts, to: Ts, limit: usize) -> Vec<Candle> {
        let Some(ring) = self.ring(sym, iv) else {
            return Vec::new();
        };
        let mut v: Vec<Candle> = ring
            .iter()
            .rev()
            .filter(|c| c.t >= from && c.t <= to)
            .take(limit)
            .copied()
            .collect();
        v.reverse();
        v
    }

    /// Appends `newer`'s bars after this one's (a bar in the same bucket is merged), then trims each ring to its
    /// window. Used once at start: the rebuilt history first, then what the journal replay produced.
    pub fn extend(&mut self, newer: FineCandles) {
        for (key, bars) in newer.rings {
            let keep = FINE_INTERVALS
                .iter()
                .find(|(n, _, _)| *n == key.1)
                .map_or(0, |f| f.2);
            let ring = self.rings.entry(key).or_default();
            for b in bars {
                match ring.back_mut() {
                    Some(c) if c.t == b.t => {
                        c.h = c.h.max(b.h);
                        c.l = c.l.min(b.l);
                        c.c = b.c;
                        c.v += b.v;
                    }
                    Some(c) if c.t > b.t => {}
                    _ => ring.push_back(b),
                }
            }
            if let Some(newest) = ring.back().map(|c| c.t) {
                while ring.front().is_some_and(|f| f.t <= newest - keep) {
                    ring.pop_front();
                }
            }
        }
    }

    fn ring(&self, sym: &str, iv: &str) -> Option<&VecDeque<Candle>> {
        let iv = FINE_INTERVALS.iter().find(|(n, _, _)| *n == iv)?.0;
        self.rings.get(&(sym.to_string(), iv))
    }
}

/// Rebuilds the rings from stored trades in sequence order, the index too: RMH20 is recomputed after every stock
/// trade from each stock's last price (seeded with its last trade before the window) and the season's base prices.
pub struct FineRebuild<'a> {
    base: &'a [Option<Price>],
    last: Vec<Option<Price>>,
    pub fine: FineCandles,
}

impl<'a> FineRebuild<'a> {
    /// `seed`: each instrument's last price before the first trade fed in; `base`: the season's index base prices.
    pub fn new(base: &'a [Option<Price>], seed: Vec<Option<Price>>) -> Self {
        FineRebuild {
            base,
            last: seed,
            fine: FineCandles::default(),
        }
    }

    pub fn trade(&mut self, symbol: usize, ts: Ts, px: Price, qty: Qty) {
        let inst = &INSTRUMENTS[symbol];
        self.fine.trade(inst.symbol, ts, px, qty);
        self.last[symbol] = Some(px);
        if inst.kind == rmx_core::Kind::Stock {
            if let Some(ix) = index_of(&self.last, self.base) {
                self.fine.trade(INDEX_SYMBOL, ts, ix, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(f: &FineCandles, iv: &str) -> Vec<(Ts, i64, i64, i64, i64, i64)> {
        f.range("PEAR", iv, 0, Ts::MAX, usize::MAX)
            .iter()
            .map(|c| (c.t, c.o, c.h, c.l, c.c, c.v))
            .collect()
    }

    #[test]
    fn buckets_at_boundaries_and_skips_empty_seconds() {
        let mut f = FineCandles::default();
        f.trade("PEAR", 10_000, 100, 1); // opens 10s, 10s(5s), 0s(15s)
        f.trade("PEAR", 10_999, 105, 2); // same second
        f.trade("PEAR", 11_000, 95, 1); // next second
        f.trade("PEAR", 14_999, 97, 1); // seconds 12-13 have no trade
        f.trade("PEAR", 15_000, 99, 1); // new 5s and 15s bucket
        assert_eq!(
            bars(&f, "1s"),
            vec![
                (10_000, 100, 105, 100, 105, 3),
                (11_000, 95, 95, 95, 95, 1),
                (14_000, 97, 97, 97, 97, 1),
                (15_000, 99, 99, 99, 99, 1)
            ]
        );
        assert_eq!(
            bars(&f, "5s"),
            vec![(10_000, 100, 105, 95, 97, 5), (15_000, 99, 99, 99, 99, 1)]
        );
        assert_eq!(
            bars(&f, "15s"),
            vec![(0, 100, 105, 95, 97, 5), (15_000, 99, 99, 99, 99, 1)]
        );
        assert_eq!(f.last("PEAR", "1s").unwrap().t, 15_000);
        assert!(f.last("PEAR", "1m").is_none());
        assert!(f.last("MHRD", "1s").is_none());
    }

    #[test]
    fn rings_evict_past_their_window() {
        let mut f = FineCandles::default();
        f.trade("PEAR", 0, 100, 1);
        f.trade("PEAR", 2 * HOUR - 1_000, 101, 1);
        assert_eq!(bars(&f, "1s").len(), 2, "still inside two hours");
        f.trade("PEAR", 2 * HOUR, 102, 1);
        assert_eq!(
            bars(&f, "1s").first().unwrap().0,
            2 * HOUR - 1_000,
            "the 0s bar is two hours old"
        );
        assert_eq!(bars(&f, "5s").len(), 3, "5s keeps six hours");
        f.trade("PEAR", 12 * HOUR, 103, 1);
        // 15s keeps twelve hours: the 0s bar goes, the bar holding 1:59:59 stays.
        assert_eq!(
            bars(&f, "15s").iter().map(|b| b.0).collect::<Vec<_>>(),
            vec![2 * HOUR - 15_000, 2 * HOUR, 12 * HOUR]
        );
        assert_eq!(bars(&f, "1s").len(), 1);
    }

    #[test]
    fn range_filters_and_limits_newest() {
        let mut f = FineCandles::default();
        for s in 0..10 {
            f.trade("PEAR", s * 1_000, 100 + s, 1);
        }
        let r = f.range("PEAR", "1s", 2_000, 7_000, 3);
        assert_eq!(
            r.iter().map(|c| c.t).collect::<Vec<_>>(),
            vec![5_000, 6_000, 7_000]
        );
    }

    #[test]
    fn extend_merges_the_shared_bucket() {
        let mut old = FineCandles::default();
        old.trade("PEAR", 1_000, 100, 1);
        old.trade("PEAR", 2_200, 110, 1);
        let mut new = FineCandles::default();
        new.trade("PEAR", 2_700, 90, 2);
        new.trade("PEAR", 3_000, 95, 1);
        old.extend(new);
        assert_eq!(
            bars(&old, "1s"),
            vec![
                (1_000, 100, 100, 100, 100, 1),
                (2_000, 110, 110, 90, 90, 3),
                (3_000, 95, 95, 95, 95, 1)
            ]
        );
    }

    #[test]
    fn rebuild_recomputes_the_index() {
        let stocks: Vec<usize> = INSTRUMENTS
            .iter()
            .enumerate()
            .filter(|(_, i)| i.kind == rmx_core::Kind::Stock)
            .map(|(n, _)| n)
            .collect();
        let mut base = vec![None; INSTRUMENTS.len()];
        base[stocks[0]] = Some(100);
        base[stocks[1]] = Some(200);
        let mut seed = vec![None; INSTRUMENTS.len()];
        seed[stocks[1]] = Some(200); // traded before the window, at its base
        let mut r = FineRebuild::new(&base, seed);
        r.trade(stocks[0], 1_000, 110, 1); // +10% and 0% -> 1050.00
        let sym0 = INSTRUMENTS[stocks[0]].symbol;
        assert_eq!(r.fine.last(sym0, "1s").unwrap().c, 110);
        let ix = r.fine.last(INDEX_SYMBOL, "1s").unwrap();
        assert_eq!((ix.t, ix.c, ix.v), (1_000, 105_000, 0));
    }
}
