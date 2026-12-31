//! `lib/exchange-bots/strategy.ts`: a stored strategy is one of a fixed menu, and is refused otherwise.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};
use site_api::js;

/// `INSTRUMENTS` of features/rmexchange/engine/instruments.ts (a test holds the two equal).
const SYMBOLS: [&str; 23] = [
    "PEAR", "MHRD", "ABIT", "AMZM", "NVY", "BETA", "GSAX", "WCGO", "MSBY", "BOAM", "PFZL", "MDRN", "JNJS", "XMB",
    "SHLF", "KOKA", "WALL", "MCDG", "TSLO", "CHIL", "RMHC", "RMEME", "HODL",
];

#[derive(Clone, Debug)]
pub enum Kind {
    Momentum { lookback: usize, threshold_pct: f64 },
    MeanReversion { lookback: usize, z_entry: f64 },
    Breakout { lookback: usize, buffer_pct: f64 },
    NewsReactive { react_within_min: f64, fade: bool, min_move_pct: f64 },
    DipBuyer { lookback: usize, drop_pct: f64 },
    Rebalancer { weights: HashMap<String, f64>, band_pct: f64 },
    PassiveLp { half_spread_bps: f64, levels: u32, inventory_limit_pct: f64 },
    Vibes { trade_prob: f64 },
}

#[derive(Clone, Debug)]
pub struct Strategy {
    pub symbols: Vec<String>,
    pub long_short: bool,
    pub order_pct_equity: f64,
    pub max_position_pct: f64,
    pub holding_minutes: f64,
    pub stop_loss_pct: f64,
    pub take_profit_pct: f64,
    pub act_every_sec: f64,
    pub marketable: bool,
    pub kind: Kind,
}

/// The fields of an object, each read once, so that one nobody asked for is seen (`.strict()`).
struct Fields<'a> {
    all: &'a Map<String, Value>,
    read: HashSet<&'static str>,
}

impl<'a> Fields<'a> {
    fn get(&mut self, key: &'static str) -> Option<&'a Value> {
        self.read.insert(key);
        self.all.get(key)
    }

    fn number(&mut self, key: &'static str, least: f64, most: f64) -> Option<f64> {
        self.get(key)?.as_f64().filter(|n| n.is_finite() && *n >= least && *n <= most)
    }

    fn whole(&mut self, key: &'static str, least: f64, most: f64) -> Option<f64> {
        self.number(key, least, most).filter(|n| n.fract() == 0.0)
    }
}

impl Strategy {
    /// `parseStrategy`: the object, or a reply that holds it. None when it is refused.
    pub fn parse(raw: &Value) -> Option<Strategy> {
        let read;
        let value = match raw.as_str() {
            Some(text) => {
                let body = fenced(text).unwrap_or(text);
                let (start, end) = (body.find('{')?, body.rfind('}')?);
                read = serde_json::from_str::<Value>(body.get(start..=end)?).ok()?;
                &read
            }
            None => raw,
        };
        let mut f = Fields { all: value.as_object()?, read: HashSet::new() };
        let symbols: Vec<String> = f
            .get("symbols")?
            .as_array()?
            .iter()
            .map(|s| s.as_str().filter(|s| SYMBOLS.contains(s)).map(str::to_owned))
            .collect::<Option<_>>()?;
        if !(1..=5).contains(&symbols.len()) || symbols.iter().collect::<HashSet<_>>().len() != symbols.len() {
            return None;
        }
        let long_short = match f.get("direction") {
            None => false,
            Some(direction) => match direction.as_str()? {
                "long_only" => false,
                "long_short" => true,
                _ => return None,
            },
        };
        let order_pct_equity = f.number("orderPctEquity", 0.2, 20.0)?;
        let max_position_pct = f.number("maxPositionPct", 1.0, 60.0)?;
        let holding_minutes = f.whole("holdingMinutes", 1.0, 10_080.0)?;
        let stop_loss_pct = f.number("stopLossPct", 0.2, 50.0)?;
        let take_profit_pct = f.number("takeProfitPct", 0.2, 100.0)?;
        let act_every_sec = f.whole("actEverySec", 15.0, 3_600.0)?;
        let marketable = match f.get("orderStyle")?.as_str()? {
            "resting_limit" => false,
            "marketable" => true,
            _ => return None,
        };
        if let Some(note) = f.get("note")
            && js::len(note.as_str()?) > 200
        {
            return None;
        }
        let lookback = |f: &mut Fields| f.whole("lookbackMin", 2.0, 240.0).map(|n| n as usize);
        let kind = match f.get("kind")?.as_str()? {
            "momentum" => {
                Kind::Momentum { lookback: lookback(&mut f)?, threshold_pct: f.number("thresholdPct", 0.05, 10.0)? }
            }
            "mean_reversion" => {
                Kind::MeanReversion { lookback: lookback(&mut f)?, z_entry: f.number("zEntry", 0.5, 4.0)? }
            }
            "breakout" => Kind::Breakout { lookback: lookback(&mut f)?, buffer_pct: f.number("bufferPct", 0.0, 5.0)? },
            "news_reactive" => Kind::NewsReactive {
                react_within_min: f.whole("reactWithinMin", 1.0, 120.0)?,
                fade: f.get("fade")?.as_bool()?,
                min_move_pct: f.number("minMovePct", 0.05, 10.0)?,
            },
            "dip_buyer" => Kind::DipBuyer { lookback: lookback(&mut f)?, drop_pct: f.number("dropPct", 0.2, 30.0)? },
            "rebalancer" => {
                let weights: HashMap<String, f64> = f
                    .get("weights")?
                    .as_object()?
                    .iter()
                    .map(|(k, v)| {
                        let weight = v.as_f64().filter(|n| (0.0..=1.0).contains(n))?;
                        symbols.contains(k).then(|| (k.clone(), weight))
                    })
                    .collect::<Option<_>>()?;
                if weights.values().sum::<f64>() > 1.0001 {
                    return None;
                }
                Kind::Rebalancer { weights, band_pct: f.number("bandPct", 0.5, 20.0)? }
            }
            "passive_lp" => {
                if marketable {
                    return None;
                }
                Kind::PassiveLp {
                    half_spread_bps: f.number("halfSpreadBps", 1.0, 300.0)?,
                    levels: f.whole("levels", 1.0, 3.0)? as u32,
                    inventory_limit_pct: f.number("inventoryLimitPct", 1.0, 40.0)?,
                }
            }
            "vibes" => Kind::Vibes { trade_prob: f.number("tradeProb", 0.0, 1.0)? },
            _ => return None,
        };
        if !f.all.keys().all(|key| f.read.contains(key.as_str())) {
            return None;
        }
        Some(Strategy {
            symbols,
            long_short,
            order_pct_equity,
            max_position_pct,
            holding_minutes,
            stop_loss_pct,
            take_profit_pct,
            act_every_sec,
            marketable,
            kind,
        })
    }
}

/// What is between the first pair of three backticks.
fn fenced(text: &str) -> Option<&str> {
    let after = text.split_once("```")?.1;
    let after = match after.get(..4) {
        Some(word) if word.eq_ignore_ascii_case("json") => &after[4..],
        _ => after,
    };
    Some(after.split_once("```")?.0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_instruments_are_the_sites() {
        let site = include_str!("../../../../../../features/rmexchange/engine/instruments.ts");
        let found: Vec<&str> = site.split("symbol: '").skip(1).filter_map(|part| part.split('\'').next()).collect();
        assert_eq!(found, SYMBOLS);
    }

    #[test]
    fn what_is_not_on_the_menu_is_refused() {
        let good = json!({"kind": "vibes", "symbols": ["PEAR"], "orderPctEquity": 2, "maxPositionPct": 10,
            "holdingMinutes": 60, "stopLossPct": 4, "takeProfitPct": 6, "actEverySec": 120,
            "orderStyle": "marketable", "tradeProb": 0.5});
        assert!(Strategy::parse(&good).is_some());
        assert!(Strategy::parse(&json!(format!("```json\n{good}\n```"))).is_some());
        for (key, value) in [
            ("extra", json!(1)),
            ("symbols", json!(["NOPE"])),
            ("symbols", json!(["PEAR", "PEAR"])),
            ("orderPctEquity", json!(21)),
            ("actEverySec", json!(15.5)),
            ("kind", json!("passive_lp")),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(Strategy::parse(&bad).is_none(), "{key}");
        }
    }
}
