//! The wire shapes (`engine/types.ts`). Prices, cash and quantities are decimal strings.

use kit::json::{Raw, read};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// An id: the edge sends a string, the stream may send a number.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Id(pub String);

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?.0;
        if raw.starts_with('"') {
            read::<String>(&raw).map(Id).ok_or_else(|| D::Error::custom("id"))
        } else if raw.bytes().all(|b| b.is_ascii_digit()) && !raw.is_empty() {
            Ok(Id(raw))
        } else {
            Err(D::Error::custom("id"))
        }
    }
}

/// A moment in epoch milliseconds, or a sequence number: a number, or one written as text (or an ISO time).
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Ms(pub f64);

impl<'de> Deserialize<'de> for Ms {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?.0;
        if let Some(n) = read::<f64>(&raw) {
            return Ok(Ms(n));
        }
        let text = read::<String>(&raw).ok_or_else(|| D::Error::custom("time"))?;
        if let Some(n) = read::<f64>(&text) {
            return Ok(Ms(n));
        }
        #[cfg(target_arch = "wasm32")]
        return Ok(Ms(js_sys::Date::parse(&text)));
        #[cfg(not(target_arch = "wasm32"))]
        Err(D::Error::custom("time"))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderKind {
    #[default]
    Limit,
    Market,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tif {
    #[default]
    Gtc,
    Ioc,
    Day,
}

impl Tif {
    pub fn word(self) -> &'static str {
        match self {
            Tif::Gtc => "gtc",
            Tif::Ioc => "ioc",
            Tif::Day => "day",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    #[default]
    Open,
    Filled,
    Cancelled,
    Expired,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarginStatus {
    None,
    Ok,
    Warning,
    BuyIn,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Market {
    pub symbol: String,
    #[serde(default)]
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub sector: String,
    pub tick_size: String,
    pub qty_decimals: u32,
    pub status: String,
    #[serde(default)]
    pub next_change: Option<Ms>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ticker {
    pub symbol: String,
    #[serde(default)]
    pub last: Option<String>,
    #[serde(default)]
    pub bid: Option<String>,
    #[serde(default)]
    pub ask: Option<String>,
    #[serde(default)]
    pub high: Option<String>,
    #[serde(default)]
    pub low: Option<String>,
    #[serde(default)]
    pub volume: Option<String>,
    #[serde(default)]
    pub change: Option<String>,
    #[serde(default)]
    pub change_pct: Option<String>,
}

pub type Level = (String, String);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Levels {
    #[serde(default)]
    pub bids: Vec<Level>,
    #[serde(default)]
    pub asks: Vec<Level>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trade {
    pub id: Id,
    pub px: String,
    pub qty: String,
    pub aggressor: Side,
    pub ts: Ms,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Candle {
    pub t: Ms,
    pub o: String,
    pub h: String,
    pub l: String,
    pub c: String,
    pub v: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NewsItem {
    pub id: Id,
    pub ts: Ms,
    #[serde(default)]
    pub symbols: Vec<String>,
    pub headline: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: Id,
    pub starts_at: Ms,
    pub ends_at: Ms,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub symbol: String,
    /// Negative for a short.
    pub qty: String,
    #[serde(default)]
    pub side: Option<String>,
    pub avg_px: String,
    #[serde(default)]
    pub last: Option<String>,
    pub unrealized_pnl: String,
    #[serde(default)]
    pub buy_in_px: Option<String>,
}

impl Position {
    pub fn short(&self) -> bool {
        self.side.as_deref() == Some("short") || self.qty.starts_with('-')
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuyInNotice {
    pub symbol: String,
    pub qty: String,
    pub mark: String,
    pub ts: Ms,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub cash: String,
    pub reserved: String,
    pub equity: String,
    pub positions: Vec<Position>,
    pub season: Season,
    pub fee_tier: i64,
    #[serde(rename = "volume30d")]
    pub volume_30d: String,
    #[serde(default)]
    pub next_tier_at: Option<String>,
    #[serde(default)]
    pub margin_used: Option<String>,
    #[serde(default)]
    pub available: Option<String>,
    #[serde(default)]
    pub short_value: Option<String>,
    #[serde(default)]
    pub maintenance: Option<String>,
    #[serde(default)]
    pub margin_status: Option<MarginStatus>,
    #[serde(default)]
    pub realized_pnl: Option<String>,
    #[serde(default)]
    pub borrow_fees: Option<String>,
    #[serde(default)]
    pub borrow_rate_pct: Option<String>,
    #[serde(default)]
    pub last_buy_in: Option<BuyInNotice>,
}

/// `POST /orders`, its keys in the order the TypeScript writes them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewOrder {
    pub symbol: String,
    pub side: Side,
    #[serde(rename = "type")]
    pub kind: OrderKind,
    pub qty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<String>,
    pub tif: Tif,
    #[serde(default, rename = "postOnly", skip_serializing_if = "Option::is_none")]
    pub post_only: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: Id,
    pub symbol: String,
    pub side: Side,
    #[serde(rename = "type")]
    pub kind: OrderKind,
    #[serde(default)]
    pub price: Option<String>,
    pub qty: String,
    #[serde(default)]
    pub filled_qty: Option<String>,
    pub tif: Tif,
    pub status: OrderStatus,
    #[serde(default)]
    pub created_at: Option<Ms>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    pub id: Id,
    pub order_id: Id,
    pub symbol: String,
    pub side: Side,
    pub px: String,
    pub qty: String,
    pub fee: String,
    pub liquidity: String,
    pub ts: Ms,
}

/// A number or a string, kept as `String(x)`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Said(pub String);

impl<'de> Deserialize<'de> for Said {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?.0;
        if raw.starts_with('"') { read(&raw).map(Said).ok_or_else(|| D::Error::custom("text")) } else { Ok(Said(raw)) }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leader {
    pub rank: i64,
    pub return_pct: Said,
    pub equity: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Firm {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub instruments: Vec<String>,
    pub equity: String,
    pub pnl_day: String,
    pub pnl_season: String,
    pub volume: String,
    pub market_share_pct: Said,
    pub avg_spread_bp: Said,
    pub as_of: Ms,
}
