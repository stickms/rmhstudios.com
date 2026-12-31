//! The pure half of a trade card (`lib/exchange/trade-share.ts`), and the card as the site serves it.

use serde::{Deserialize, Serialize};

use super::decimal::group;
use super::types::Ms;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chart {
    #[serde(default)]
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Author {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    #[serde(default)]
    pub id: String,
    pub symbol: String,
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub qty: Option<String>,
    pub entry_px: String,
    pub exit_px: String,
    pub entry_at: Ms,
    pub exit_at: Ms,
    pub pnl_bp: i64,
    #[serde(default)]
    pub pnl: Option<String>,
    #[serde(default)]
    pub season: String,
    #[serde(default)]
    pub chart: Chart,
    #[serde(default)]
    pub author: Author,
}

/// Cents as a decimal string ("12345" -> "123.45", "-5" -> "-0.05").
pub fn cents_to_dec(cents: i64) -> String {
    let mut s = cents.unsigned_abs().to_string();
    if s.len() < 3 {
        s = ["0".repeat(3 - s.len()), s].concat();
    }
    s.insert(s.len() - 2, '.');
    if cents < 0 { ["-", &s].concat() } else { s }
}

/// Basis points as a signed percent with two places.
pub fn bp_to_pct(bp: i64) -> String {
    let s = cents_to_dec(bp);
    if bp >= 0 { ["+", &s].concat() } else { s }
}

/// Holding time: "45m", "3h 20m", "2d 4h".
pub fn hold_label(ms: f64) -> String {
    let m = (ms / 60_000.0).floor().max(0.0) as i64;
    if m < 60 {
        return format!("{m}m");
    }
    let h = m / 60;
    if h < 48 {
        return if m % 60 != 0 { format!("{h}h {}m", m % 60) } else { format!("{h}h") };
    }
    let d = h / 24;
    if h % 24 != 0 { format!("{d}d {}h", h % 24) } else { format!("{d}d") }
}

/// Thousands separators on a decimal string.
pub fn grouped(dec: &str) -> String {
    let (negative, dec) = match dec.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, dec),
    };
    let (whole, fraction) = match dec.split_once('.') {
        Some((whole, fraction)) => (whole, [".", fraction].concat()),
        None => (dec, String::new()),
    };
    [if negative { "−" } else { "" }, &group(whole), &fraction].concat()
}

pub struct Spark {
    /// Where each close is.
    pub line: Vec<(f64, f64)>,
    pub entry: (f64, f64),
    pub exit: (f64, f64),
}

/// The mini chart in a `w` by `h` box, both markers always on it.
pub fn spark(points: &[(f64, f64)], entry: (f64, f64), exit: (f64, f64), w: f64, h: f64, pad: f64) -> Spark {
    let all = || points.iter().copied().chain([entry, exit]);
    let t0 = all().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let t1 = all().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let p0 = all().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let p1 = all().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let span = |d: f64| if d == 0.0 { 1.0 } else { d };
    let r = |n: f64| (n * 10.0 + 0.5).floor() / 10.0;
    let at = |(t, p): (f64, f64)| {
        (
            r(pad + ((t - t0) / span(t1 - t0)) * (w - 2.0 * pad)),
            r(h - pad - ((p - p0) / span(p1 - p0)) * (h - 2.0 * pad)),
        )
    };
    Spark { line: points.iter().map(|p| at(*p)).collect(), entry: at(entry), exit: at(exit) }
}
