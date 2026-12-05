//! rmx-core: the RMexcHange matching engine. Pure library: no IO, no async, no floats in money or
//! quantity math. Deterministic: the same input sequence gives the same event sequence.
//!
//! Units: prices are cents (`Price`), quantities are `10^-qty_decimals` of the instrument (`Qty`),
//! cash is cents (`Cents`), timestamps are milliseconds since the Unix epoch, UTC (`Ts`).

pub mod engine;
pub mod fees;
pub mod instruments;
pub mod session;

use serde::{Deserialize, Serialize};

pub use engine::{
    Account, Engine, Input, MarginInfo, Order, PositionState, BREACH_SAMPLES, BUY_IN_CLIENT_ID,
    INITIAL_MARGIN_PCT, MAINTENANCE_PCT, MARK_BAND_PCT, VWAP_WINDOW_MS,
};
pub use fees::{FeeSchedule, FeeTier, Liquidity, VolumeWindow};
pub use instruments::{all_symbols, symbol_id, Instrument, Kind, Sector, INSTRUMENTS};

pub type Price = i64;
pub type Qty = i64;
pub type Cents = i64;
pub type AccountId = u64;
pub type OrderId = u64;
pub type Seq = u64;
pub type Ts = i64;

/// Index into [`INSTRUMENTS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SymbolId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn opposite(self) -> Side {
        match self {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum OrderType {
    Limit {
        price: Price,
    },
    /// Sweeps the book within a 5% collar of the opposite best price; never rests.
    Market,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeInForce {
    Gtc,
    Ioc,
    /// Expires at the next session close (stocks: 16:00 New York; crypto: midnight New York).
    Day,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewOrder {
    pub account: AccountId,
    pub symbol: SymbolId,
    pub side: Side,
    pub ty: OrderType,
    pub qty: Qty,
    pub tif: TimeInForce,
    pub post_only: bool,
    pub client_order_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reject {
    UnknownSymbol,
    UnknownAccount,
    InvalidQty,
    InvalidPrice,
    InsufficientFunds,
    InsufficientPosition,
    /// A sell beyond the long position (a short) without the free cash for its initial margin.
    InsufficientMargin,
    /// Market orders on a stock outside its session.
    MarketClosed,
    /// A post-only order that would cross, or a post-only market order.
    PostOnlyWouldCross,
    NotFound,
}

impl Reject {
    /// The API error code (`{error: {code}}`).
    pub fn code(self) -> &'static str {
        match self {
            Reject::UnknownSymbol => "unknown_symbol",
            Reject::UnknownAccount => "unknown_account",
            Reject::InvalidQty => "invalid_qty",
            Reject::InvalidPrice => "invalid_price",
            Reject::InsufficientFunds => "insufficient_funds",
            Reject::InsufficientPosition => "insufficient_position",
            Reject::InsufficientMargin => "insufficient_margin",
            Reject::MarketClosed => "market_closed",
            Reject::PostOnlyWouldCross => "post_only_would_cross",
            Reject::NotFound => "not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CancelReason {
    /// The account asked (`cancel` / `cancel_all`).
    User,
    /// The unfilled remainder of a market or IOC order.
    Unfilled,
    /// A `Day` order at session close.
    Expired,
    /// Self-trade prevention cancelled this resting order (cancel-oldest).
    SelfTrade,
    /// The account fell below maintenance margin: its open orders are cancelled before the buy-in.
    BuyIn,
}

/// Every state change, in order. `drain_events` pairs each with a global, gap-free `Seq`
/// (a trade's id is its `Seq`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "event")]
pub enum Event {
    OrderAccepted {
        order_id: OrderId,
        account: AccountId,
        symbol: SymbolId,
        side: Side,
        ty: OrderType,
        qty: Qty,
        tif: TimeInForce,
        post_only: bool,
        client_order_id: Option<String>,
        ts: Ts,
    },
    OrderRejected {
        account: AccountId,
        symbol: SymbolId,
        side: Side,
        client_order_id: Option<String>,
        reason: Reject,
        ts: Ts,
    },
    OrderCancelled {
        order_id: OrderId,
        account: AccountId,
        symbol: SymbolId,
        /// Unfilled quantity at cancel.
        remaining: Qty,
        reason: CancelReason,
        ts: Ts,
    },
    Trade {
        symbol: SymbolId,
        price: Price,
        qty: Qty,
        aggressor: Side,
        maker_order: OrderId,
        maker_account: AccountId,
        /// Fee charged to the maker for this fill, cents.
        maker_fee: Cents,
        /// Maker's unfilled quantity after this fill (0 = done).
        maker_remaining: Qty,
        taker_order: OrderId,
        taker_account: AccountId,
        taker_fee: Cents,
        taker_remaining: Qty,
        ts: Ts,
    },
    BookDelta {
        symbol: SymbolId,
        side: Side,
        price: Price,
        /// Total resting quantity now at this level (0 = level gone).
        new_level_qty: Qty,
    },
    SessionChanged {
        symbol: SymbolId,
        open: bool,
        ts: Ts,
    },
    /// An account's cash after a change. `reserved` is held for open orders (buys' notional and fees,
    /// shorts' extra initial margin); `margin` is locked as collateral for open short positions.
    Balance {
        account: AccountId,
        cash: Cents,
        reserved: Cents,
        margin: Cents,
    },
    /// An account's holding after a change (negative = short). `reserved` is held for open sell orders;
    /// `locked` is the cash collateral of a short (its proceeds plus the extra initial margin).
    Position {
        account: AccountId,
        symbol: SymbolId,
        qty: Qty,
        reserved: Qty,
        locked: Cents,
    },
    /// The account fell below maintenance margin (equity < 30% of its shorts' market value): the engine
    /// buys `qty` back at market. The buy itself follows as an ordinary order with client id `buy-in`.
    BuyIn {
        account: AccountId,
        symbol: SymbolId,
        qty: Qty,
        mark: Price,
        equity: Cents,
        short_value: Cents,
        ts: Ts,
    },
    /// The daily borrow fee on a short (charged at the stock close, or crypto's midnight New York).
    BorrowFee {
        account: AccountId,
        symbol: SymbolId,
        qty: Qty,
        mark: Price,
        fee: Cents,
        ts: Ts,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Depth {
    /// Best first: descending price.
    pub bids: Vec<(Price, Qty)>,
    /// Best first: ascending price.
    pub asks: Vec<(Price, Qty)>,
}

/// What bots and the server call.
pub trait Venue {
    fn submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject>;
    fn cancel(&mut self, account: AccountId, id: OrderId, now: Ts) -> Result<(), Reject>;
    fn cancel_all(&mut self, account: AccountId, symbol: Option<SymbolId>, now: Ts);
    #[allow(clippy::type_complexity)]
    fn top(&self, symbol: SymbolId) -> (Option<(Price, Qty)>, Option<(Price, Qty)>);
    fn depth(&self, symbol: SymbolId, levels: usize) -> Depth;
    fn drain_events(&mut self) -> Vec<(Seq, Event)>;
}
