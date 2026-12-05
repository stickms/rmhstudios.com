//! Server-side state derived from engine events: order records, average cost, candles, last prices,
//! per-symbol book sequence, the RMH20 index. Each journaled event becomes database writes ([`DbOp`])
//! and stream messages. The whole struct is part of the snapshot, so replay reproduces it.

use std::collections::HashMap;

use rmx_core::{
    AccountId, CancelReason, Cents, Event, Kind, OrderId, OrderType, Price, Qty, Seq, Side,
    SymbolId, TimeInForce, Ts, INSTRUMENTS,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::driver::{FirmStats, News, BOT_ACCOUNT_BASE};
use crate::exchange::JEvent;
use crate::fmt::{cents, dec};

pub const INTERVALS: [(&str, Ts); 5] = [
    ("1m", 60_000),
    ("5m", 300_000),
    ("15m", 900_000),
    ("1h", 3_600_000),
    ("1d", 86_400_000),
];
pub const INDEX_SYMBOL: &str = "RMH20";
/// Index base value, in hundredths (1000.00).
const INDEX_BASE: i64 = 100_000;
pub const DAY_MS: Ts = 86_400_000;

/// Bar length of a stored ([`INTERVALS`]) or sub-minute ([`crate::fine::FINE_INTERVALS`]) interval.
pub fn interval_ms(iv: &str) -> Option<Ts> {
    INTERVALS
        .iter()
        .find(|(n, _)| *n == iv)
        .map(|(_, ms)| *ms)
        .or_else(|| {
            crate::fine::FINE_INTERVALS
                .iter()
                .find(|f| f.0 == iv)
                .map(|f| f.1)
        })
}

pub fn side_str(s: Side) -> &'static str {
    match s {
        Side::Buy => "buy",
        Side::Sell => "sell",
    }
}

pub fn tif_str(t: TimeInForce) -> &'static str {
    match t {
        TimeInForce::Gtc => "gtc",
        TimeInForce::Ioc => "ioc",
        TimeInForce::Day => "day",
    }
}

pub fn sym_name(s: SymbolId) -> &'static str {
    INSTRUMENTS[s.0 as usize].symbol
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderMeta {
    pub id: OrderId,
    pub account: AccountId,
    pub symbol: String,
    pub side: Side,
    pub limit: Option<Price>,
    pub qty: Qty,
    pub filled: Qty,
    pub tif: TimeInForce,
    pub post_only: bool,
    pub client_order_id: Option<String>,
    /// open | filled | cancelled | expired
    pub status: String,
    pub created: Ts,
    pub updated: Ts,
}

impl OrderMeta {
    pub fn json(&self) -> Value {
        let d = qty_decimals(&self.symbol);
        json!({
            "id": self.id.to_string(),
            "clientOrderId": self.client_order_id,
            "symbol": self.symbol,
            "side": side_str(self.side),
            "type": if self.limit.is_some() { "limit" } else { "market" },
            "price": self.limit.map(cents),
            "qty": dec(self.qty as i128, d),
            "filledQty": dec(self.filled as i128, d),
            "tif": tif_str(self.tif),
            "postOnly": self.post_only,
            "status": self.status,
            "createdAt": self.created,
            "updatedAt": self.updated,
        })
    }
}

pub fn qty_decimals(symbol: &str) -> u32 {
    INSTRUMENTS
        .iter()
        .find(|i| i.symbol == symbol)
        .map_or(0, |i| i.qty_decimals)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candle {
    pub t: Ts,
    pub o: i64,
    pub h: i64,
    pub l: i64,
    pub c: i64,
    pub v: i64,
}

impl Candle {
    /// `price_decimals` is 2 for prices and the index.
    pub fn json(&self, qty_decimals: u32) -> Value {
        json!({
            "t": self.t,
            "o": cents(self.o), "h": cents(self.h), "l": cents(self.l), "c": cents(self.c),
            "v": dec(self.v as i128, qty_decimals),
        })
    }
}

/// Market makers and background agents. Their orders and fills get no rows: nothing reads them (member history and
/// the leaderboard read member accounts only), and at several hundred a second they were most of the write volume.
/// The engine still has them, and the journal replays them.
pub fn is_bot(account: AccountId) -> bool {
    account >= BOT_ACCOUNT_BASE
}

/// Writes for the persister. Upserts carry full rows, so later ones for the same key win.
#[derive(Debug, Clone)]
pub enum DbOp {
    Journal {
        seq: Seq,
        ts: Ts,
        event: String,
    },
    Order(OrderMeta),
    Trade {
        id: i64,
        seq: Seq,
        symbol: String,
        price: Price,
        qty: Qty,
        aggressor: Side,
        maker_order: OrderId,
        taker_order: OrderId,
        ts: Ts,
    },
    Fill {
        id: i64,
        order_id: OrderId,
        account: AccountId,
        trade_id: i64,
        symbol: String,
        side: Side,
        price: Price,
        qty: Qty,
        fee: Cents,
        maker: bool,
        ts: Ts,
    },
    Balance {
        account: AccountId,
        cash: Cents,
        reserved: Cents,
    },
    Position {
        account: AccountId,
        symbol: String,
        qty: Qty,
        reserved: Qty,
        avg_px: Price,
    },
    Volume {
        user_id: String,
        day: i64,
        notional: Cents,
    },
    Candle {
        symbol: String,
        interval: &'static str,
        candle: Candle,
    },
    News {
        id: i64,
        news: News,
    },
    Snapshot {
        seq: Seq,
        state: Vec<u8>,
    },
    FirmStats {
        ts: Ts,
        stats: Vec<FirmStats>,
    },
}

/// A stream message: channel key (private ones are `orders#<account>`), then the full JSON text.
pub type Msg = (String, Value);

#[derive(Default)]
pub struct Out {
    pub db: Vec<DbOp>,
    pub msgs: Vec<Msg>,
    /// Symbols whose ticker may have changed.
    pub tickers: Vec<SymbolId>,
    /// Book level changes (symbol, side, price, new level qty), conflated by the core before publishing.
    pub book: Vec<(SymbolId, Side, Price, Qty)>,
    /// Orders that left the book in this batch (for replies to the command that ended them).
    pub ended: Vec<OrderMeta>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct MarketState {
    pub last_seq: Seq,
    /// Per-symbol count of published book batches (the `book:` channel's `seq`).
    pub book_seq: Vec<u64>,
    pub last: Vec<Option<Price>>,
    /// Current bucket per `SYM|interval` (incl. RMH20).
    pub candles: HashMap<String, Candle>,
    /// Close of the previous 1d candle per symbol.
    pub prev_close: HashMap<String, i64>,
    /// Live orders.
    pub orders: HashMap<OrderId, OrderMeta>,
    /// (position qty, Σ price·qty cost) per account and symbol, for average price. Both negative for a short
    /// (the cost is what it was sold for).
    pub cost: HashMap<AccountId, HashMap<u16, (Qty, i128)>>,
    /// Season realized P&L (before fees), unscaled cents x 10^qty_decimals, per account and symbol.
    #[serde(default)]
    pub realized: HashMap<AccountId, HashMap<u16, i128>>,
    /// Season borrow fees paid per account, cents.
    #[serde(default)]
    pub borrow_fees: HashMap<AccountId, Cents>,
    /// The latest buy-in per account (symbol, qty, mark, ts), shown to the member.
    #[serde(default)]
    pub last_buy_in: HashMap<AccountId, (SymbolId, Qty, Price, Ts)>,
    /// First traded price of each stock this season (RMH20 base).
    pub index_base: Vec<Option<Price>>,
    pub next_news_id: i64,
    /// (taken at, stats), oldest first.
    pub firm_samples: Vec<(Ts, Vec<FirmStats>)>,
    /// Sub-minute bars: memory only, rebuilt from trades on start, so not part of the snapshot.
    #[serde(skip)]
    pub fine: crate::fine::FineCandles,
    /// Member accounts of the current season -> user id. Loaded from the database, not snapshotted.
    #[serde(skip)]
    pub users: HashMap<AccountId, String>,
}

/// Equal-weighted RMH20 over stocks with both a base and a last price, hundredths.
pub fn index_of(last: &[Option<Price>], base: &[Option<Price>]) -> Option<i64> {
    let mut sum = 0i128;
    let mut n = 0i128;
    for (i, inst) in INSTRUMENTS.iter().enumerate() {
        if inst.kind != Kind::Stock {
            continue;
        }
        if let (Some(b), Some(l)) = (base[i], last[i]) {
            sum += INDEX_BASE as i128 * l as i128 / b as i128;
            n += 1;
        }
    }
    (n > 0).then(|| (sum / n) as i64)
}

fn candle_key(sym: &str, iv: &str) -> String {
    format!("{sym}|{iv}")
}

pub fn private_key(ch: &str, account: AccountId) -> String {
    format!("{ch}#{account}")
}

fn update(ch: String, seq: u64, data: Value) -> Msg {
    // Private keys carry `#account`; clients see the plain channel name.
    let name = ch.split('#').next().unwrap_or(&ch);
    let m = json!({ "ch": name, "type": "update", "seq": seq, "data": data });
    (ch, m)
}

impl MarketState {
    pub fn new() -> Self {
        let n = INSTRUMENTS.len();
        MarketState {
            book_seq: vec![0; n],
            last: vec![None; n],
            index_base: vec![None; n],
            next_news_id: 1,
            ..Default::default()
        }
    }

    pub fn candle(&self, sym: &str, iv: &str) -> Option<&Candle> {
        if crate::fine::is_fine(iv) {
            return self.fine.last(sym, iv);
        }
        self.candles.get(&candle_key(sym, iv))
    }

    pub fn avg_px(&self, account: AccountId, sym: SymbolId) -> Price {
        match self.cost.get(&account).and_then(|m| m.get(&sym.0)) {
            Some(&(q, c)) if q != 0 => (c / q as i128) as Price,
            _ => 0,
        }
    }

    /// Season realized P&L (before fees) of one holding, cents.
    pub fn realized_pnl(&self, account: AccountId, sym: SymbolId) -> Cents {
        let r = self
            .realized
            .get(&account)
            .and_then(|m| m.get(&sym.0))
            .copied()
            .unwrap_or(0);
        (r / 10i128.pow(INSTRUMENTS[sym.0 as usize].qty_decimals)) as Cents
    }

    /// Season start: the index rebases.
    pub fn new_season(&mut self) {
        self.index_base = vec![None; INSTRUMENTS.len()];
        self.users.clear();
        self.realized.clear();
        self.borrow_fees.clear();
        self.last_buy_in.clear();
    }

    /// Applies one event to the derived state. The journal row is written per pump by `Core::pump`, not here.
    pub fn apply(&mut self, je: &JEvent, out: &mut Out) {
        self.last_seq = je.seq;
        let seq = je.seq;
        match &je.event {
            Event::OrderAccepted {
                order_id,
                account,
                symbol,
                side,
                ty,
                qty,
                tif,
                post_only,
                client_order_id,
                ts,
            } => {
                let meta = OrderMeta {
                    id: *order_id,
                    account: *account,
                    symbol: sym_name(*symbol).to_string(),
                    side: *side,
                    limit: match ty {
                        OrderType::Limit { price } => Some(*price),
                        OrderType::Market => None,
                    },
                    qty: *qty,
                    filled: 0,
                    tif: *tif,
                    post_only: *post_only,
                    client_order_id: client_order_id.clone(),
                    status: "open".into(),
                    created: *ts,
                    updated: *ts,
                };
                if !is_bot(*account) {
                    out.db.push(DbOp::Order(meta.clone()));
                }
                out.msgs
                    .push(update(private_key("orders", *account), seq, meta.json()));
                self.orders.insert(*order_id, meta);
            }
            Event::OrderRejected { .. } => {}
            Event::OrderCancelled {
                order_id,
                reason,
                ts,
                ..
            } => {
                if let Some(mut m) = self.orders.remove(order_id) {
                    m.status = if *reason == CancelReason::Expired {
                        "expired"
                    } else {
                        "cancelled"
                    }
                    .into();
                    m.updated = *ts;
                    self.order_changed(m, seq, out);
                }
            }
            Event::Trade {
                symbol,
                price,
                qty,
                aggressor,
                maker_order,
                maker_account,
                maker_fee,
                maker_remaining,
                taker_order,
                taker_account,
                taker_fee,
                taker_remaining,
                ts,
            } => {
                let sym = sym_name(*symbol);
                let inst = &INSTRUMENTS[symbol.0 as usize];
                let id = seq as i64;
                out.db.push(DbOp::Trade {
                    id,
                    seq,
                    symbol: sym.into(),
                    price: *price,
                    qty: *qty,
                    aggressor: *aggressor,
                    maker_order: *maker_order,
                    taker_order: *taker_order,
                    ts: *ts,
                });
                out.msgs.push(update(
                    format!("trades:{sym}"),
                    seq,
                    json!({ "id": id.to_string(), "px": cents(*price), "qty": dec(*qty as i128, inst.qty_decimals),
                            "aggressor": side_str(*aggressor), "ts": ts }),
                ));
                let notional =
                    (*price as i128 * *qty as i128 / 10i128.pow(inst.qty_decimals)) as Cents;
                for (maker, order, account, fee, remaining) in [
                    (
                        true,
                        *maker_order,
                        *maker_account,
                        *maker_fee,
                        *maker_remaining,
                    ),
                    (
                        false,
                        *taker_order,
                        *taker_account,
                        *taker_fee,
                        *taker_remaining,
                    ),
                ] {
                    let side = if maker {
                        aggressor.opposite()
                    } else {
                        *aggressor
                    };
                    let fill_id = id * 2 + i64::from(!maker);
                    if !is_bot(account) {
                        out.db.push(DbOp::Fill {
                            id: fill_id,
                            order_id: order,
                            account,
                            trade_id: id,
                            symbol: sym.into(),
                            side,
                            price: *price,
                            qty: *qty,
                            fee,
                            maker,
                            ts: *ts,
                        });
                    }
                    out.msgs.push(update(
                        private_key("fills", account),
                        seq,
                        json!({ "id": fill_id.to_string(), "orderId": order.to_string(), "symbol": sym,
                                "side": side_str(side), "px": cents(*price),
                                "qty": dec(*qty as i128, inst.qty_decimals), "fee": cents(fee),
                                "liquidity": if maker { "maker" } else { "taker" }, "ts": ts }),
                    ));
                    self.add_cost(account, *symbol, side, *price, *qty);
                    if let Some(user) = self.users.get(&account) {
                        out.db.push(DbOp::Volume {
                            user_id: user.clone(),
                            day: ts.div_euclid(DAY_MS),
                            notional,
                        });
                    }
                    if let Some(mut m) = self.orders.remove(&order) {
                        m.filled = m.qty - remaining;
                        m.updated = *ts;
                        if remaining == 0 {
                            m.status = "filled".into();
                        }
                        self.order_changed(m, seq, out);
                    }
                }
                self.last[symbol.0 as usize] = Some(*price);
                self.candle_trade(sym, inst.qty_decimals, *ts, *price, *qty, seq, out);
                if inst.kind == Kind::Stock {
                    if self.index_base[symbol.0 as usize].is_none() {
                        self.index_base[symbol.0 as usize] = Some(*price);
                    }
                    if let Some(ix) = self.index_value() {
                        self.candle_trade(INDEX_SYMBOL, 0, *ts, ix, 0, seq, out);
                    }
                }
                out.tickers.push(*symbol);
            }
            Event::BookDelta {
                symbol,
                side,
                price,
                new_level_qty,
            } => {
                out.book.push((*symbol, *side, *price, *new_level_qty));
                out.tickers.push(*symbol);
            }
            Event::SessionChanged { symbol, .. } => out.tickers.push(*symbol),
            Event::Balance {
                account,
                cash,
                reserved,
                margin,
            } => {
                out.db.push(DbOp::Balance {
                    account: *account,
                    cash: *cash,
                    reserved: *reserved,
                });
                out.msgs.push(update(
                    private_key("account", *account),
                    seq,
                    json!({ "cash": cents(*cash), "reserved": cents(*reserved), "margin": cents(*margin) }),
                ));
            }
            Event::Position {
                account,
                symbol,
                qty,
                reserved,
                locked,
            } => {
                let e = self
                    .cost
                    .entry(*account)
                    .or_default()
                    .entry(symbol.0)
                    .or_insert((0, 0));
                if e.0 != *qty {
                    // Set directly (season settle, bot endowment): value the change at the last price.
                    let px = self.last[symbol.0 as usize].unwrap_or(0) as i128;
                    *e = if *qty == 0 {
                        (0, 0)
                    } else {
                        (*qty, e.1 + (*qty - e.0) as i128 * px)
                    };
                }
                let avg_px = self.avg_px(*account, *symbol);
                let d = INSTRUMENTS[symbol.0 as usize].qty_decimals;
                out.db.push(DbOp::Position {
                    account: *account,
                    symbol: sym_name(*symbol).into(),
                    qty: *qty,
                    reserved: *reserved,
                    avg_px,
                });
                out.msgs.push(update(
                    private_key("account", *account),
                    seq,
                    json!({ "symbol": sym_name(*symbol), "qty": dec(*qty as i128, d),
                            "reserved": dec(*reserved as i128, d), "avgPx": cents(avg_px),
                            "locked": cents(*locked) }),
                ));
            }
            Event::BuyIn {
                account,
                symbol,
                qty,
                mark,
                ts,
                ..
            } => {
                self.last_buy_in
                    .insert(*account, (*symbol, *qty, *mark, *ts));
                let d = INSTRUMENTS[symbol.0 as usize].qty_decimals;
                out.msgs.push(update(
                    private_key("account", *account),
                    seq,
                    json!({ "buyIn": { "symbol": sym_name(*symbol), "qty": dec(*qty as i128, d),
                                       "mark": cents(*mark), "ts": ts } }),
                ));
            }
            Event::BorrowFee { account, fee, .. } => {
                *self.borrow_fees.entry(*account).or_default() += *fee;
            }
        }
    }

    fn order_changed(&mut self, m: OrderMeta, seq: Seq, out: &mut Out) {
        if !is_bot(m.account) {
            out.db.push(DbOp::Order(m.clone()));
        }
        out.msgs
            .push(update(private_key("orders", m.account), seq, m.json()));
        if m.status == "open" {
            self.orders.insert(m.id, m);
        } else {
            out.ended.push(m);
        }
    }

    fn add_cost(&mut self, account: AccountId, sym: SymbolId, side: Side, price: Price, qty: Qty) {
        let e = self
            .cost
            .entry(account)
            .or_default()
            .entry(sym.0)
            .or_insert((0, 0));
        let d = match side {
            Side::Buy => qty,
            Side::Sell => -qty,
        };
        // Closing (part of) the holding books realized P&L at its average price; any rest opens the
        // other way at this price (a flip).
        let close = if e.0 != 0 && (e.0 > 0) != (d > 0) {
            d.abs().min(e.0.abs())
        } else {
            0
        };
        if close > 0 {
            let basis = e.1 * close as i128 / e.0.abs() as i128; // signed like the holding
            let sign = e.0.signum() as i128;
            let pnl = price as i128 * close as i128 * sign - basis;
            *self
                .realized
                .entry(account)
                .or_default()
                .entry(sym.0)
                .or_default() += pnl;
            *e = (e.0 + d.signum() * close, e.1 - basis);
        }
        let open = d - d.signum() * close;
        if open != 0 {
            *e = (e.0 + open, e.1 + price as i128 * open as i128);
        }
        if e.0 == 0 {
            e.1 = 0;
        }
    }

    /// Equal-weighted RMH20 over stocks that have traded this season, hundredths.
    pub fn index_value(&self) -> Option<i64> {
        index_of(&self.last, &self.index_base)
    }

    #[allow(clippy::too_many_arguments)]
    fn candle_trade(
        &mut self,
        sym: &str,
        d: u32,
        ts: Ts,
        px: i64,
        qty: Qty,
        seq: Seq,
        out: &mut Out,
    ) {
        for (iv, ms) in INTERVALS {
            let t = ts - ts.rem_euclid(ms);
            let key = candle_key(sym, iv);
            let c = match self.candles.get_mut(&key) {
                Some(c) if c.t == t => {
                    c.h = c.h.max(px);
                    c.l = c.l.min(px);
                    c.c = px;
                    c.v += qty;
                    *c
                }
                prev => {
                    if iv == "1d" {
                        if let Some(p) = prev {
                            self.prev_close.insert(sym.to_string(), p.c);
                        }
                    }
                    let c = Candle {
                        t,
                        o: px,
                        h: px,
                        l: px,
                        c: px,
                        v: qty,
                    };
                    self.candles.insert(key, c);
                    c
                }
            };
            out.db.push(DbOp::Candle {
                symbol: sym.into(),
                interval: iv,
                candle: c,
            });
            out.msgs
                .push(update(format!("candles:{sym}:{iv}"), seq, c.json(d)));
        }
        for (iv, c) in self.fine.trade(sym, ts, px, qty) {
            out.msgs
                .push(update(format!("candles:{sym}:{iv}"), seq, c.json(d)));
        }
    }

    pub fn add_news(&mut self, n: News, out: &mut Out) {
        let id = self.next_news_id;
        self.next_news_id += 1;
        out.msgs.push(update(
            "news".into(),
            id as u64,
            json!({ "id": id.to_string(), "ts": n.ts, "symbols": n.symbols, "headline": n.headline }),
        ));
        out.db.push(DbOp::News { id, news: n });
    }
}
