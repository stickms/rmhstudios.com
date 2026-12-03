//! The engine: one order book per symbol, accounts with reservations, fees, sessions.
//!
//! Money rules:
//! - Buys reserve cash up front: the notional at the limit price, rounded up, plus the larger of the
//!   maker/taker fee for the whole quantity as one fill. A market buy reserves against the opposite
//!   best price plus a 5% collar, capped at the account's available cash. Sells reserve position.
//! - Notional is rounded per order, cumulatively: after each fill a buyer has paid
//!   `ceil(Σ price·qty / 10^d)` and a seller has received `floor(Σ price·qty / 10^d)`. The difference
//!   (never negative in total) goes to the house as rounding.
//! - Each fill's fee is rounded up to a whole cent (see [`FeeSchedule::fee`]). A fee is paid from the
//!   order's fee reservation, then the account's free cash, and is waived for whatever is still
//!   uncovered, so no account ever goes negative.
//!   shortcut: the waiver only bites when per-fill rounding exceeds the up-front fee reservation and the
//!   account has no free cash; reserve a per-fill rounding margin if that ever matters.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::fees::{ceil_div, to_cents, FeeSchedule, Liquidity, VolumeWindow};
use crate::instruments::{Instrument, Kind, INSTRUMENTS};
use crate::session;
use crate::{
    AccountId, CancelReason, Cents, Depth, Event, NewOrder, OrderId, OrderType, Price, Qty, Reject,
    Seq, Side, SymbolId, TimeInForce, Ts, Venue,
};
use serde::{Deserialize, Serialize};

/// Largest accepted limit price, cents (10,000,000.00 RMHUSD).
pub const MAX_PRICE: Price = 1_000_000_000;
/// Largest accepted order quantity, in instrument units.
pub const MAX_QTY: Qty = 1_000_000_000_000_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionState {
    pub qty: Qty,
    /// Held for open sell orders.
    pub reserved: Qty,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub cash: Cents,
    /// Held for open buy orders (notional and fees).
    pub reserved: Cents,
    /// Indexed by `SymbolId`.
    pub positions: Vec<PositionState>,
    /// Bots always pay the last (cheapest) fee tier.
    pub is_bot: bool,
    pub volume: VolumeWindow,
    open_orders: BTreeSet<OrderId>,
}

impl Account {
    pub fn available_cash(&self) -> Cents {
        self.cash - self.reserved
    }

    pub fn position(&self, symbol: SymbolId) -> PositionState {
        self.positions[symbol.0 as usize]
    }

    /// Resting order ids, oldest first.
    pub fn open_orders(&self) -> impl Iterator<Item = OrderId> + '_ {
        self.open_orders.iter().copied()
    }
}

/// A live (resting) order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: OrderId,
    pub account: AccountId,
    pub symbol: SymbolId,
    pub side: Side,
    /// `None` for market orders.
    pub limit: Option<Price>,
    pub qty: Qty,
    pub remaining: Qty,
    pub tif: TimeInForce,
    pub post_only: bool,
    pub client_order_id: Option<String>,
    /// Buys: cash still held for notional.
    pub notional_reserved: Cents,
    /// Buys: cash still held for fees.
    pub fee_reserved: Cents,
    /// Σ price·qty over this order's fills, unscaled.
    pq: i128,
    resting: bool,
}

impl Order {
    /// Market and IOC orders never rest.
    fn taker_only(&self) -> bool {
        self.limit.is_none() || self.tif == TimeInForce::Ioc
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Level {
    qty: Qty,
    /// Order ids in arrival order; ids of orders that left the level stay until skipped (lazy delete).
    queue: VecDeque<OrderId>,
    stale: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct Book {
    bids: BTreeMap<Price, Level>,
    asks: BTreeMap<Price, Level>,
    open: bool,
    next_change: Ts,
    next_open: bool,
    /// `Day` orders placed since the last session close (may include ones already gone).
    day_orders: Vec<OrderId>,
}

impl Book {
    fn levels(&mut self, side: Side) -> &mut BTreeMap<Price, Level> {
        match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        }
    }

    fn best(&self, side: Side) -> Option<(Price, Qty)> {
        let level = match side {
            Side::Buy => self.bids.last_key_value(),
            Side::Sell => self.asks.first_key_value(),
        };
        level.map(|(p, l)| (*p, l.qty))
    }
}

/// Whether an order on `side` with limit `limit` trades against an opposite best price `best`.
fn crosses(side: Side, limit: Price, best: Price) -> bool {
    match side {
        Side::Buy => best <= limit,
        Side::Sell => best >= limit,
    }
}

fn scale(inst: &Instrument) -> i128 {
    10i128.pow(inst.qty_decimals)
}

#[derive(Serialize, Deserialize)]
pub struct Engine {
    schedule: FeeSchedule,
    /// Latest time seen; never moves backwards.
    clock: Ts,
    /// Timestamp stamped on events being produced (a session boundary while catching up, else `clock`).
    now: Ts,
    seq: Seq,
    next_order_id: OrderId,
    events: Vec<(Seq, Event)>,
    books: Vec<Book>,
    orders: HashMap<OrderId, Order>,
    accounts: HashMap<AccountId, Account>,
    fees_collected: Cents,
    rounding_collected: Cents,
    next_boundary: Ts,
    /// Input log for journaling (see [`Engine::record_inputs`]); never part of a snapshot.
    #[serde(skip)]
    inputs: Option<Vec<(Seq, Input)>>,
}

/// One call that can change engine state, as recorded by [`Engine::record_inputs`]. Re-applying the
/// recorded inputs in order to the same starting engine reproduces the same events ([`Engine::apply`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)] // one input at a time; boxing buys nothing
pub enum Input {
    Submit {
        order: NewOrder,
        now: Ts,
    },
    Cancel {
        account: AccountId,
        order_id: OrderId,
        now: Ts,
    },
    CancelAll {
        account: AccountId,
        symbol: Option<SymbolId>,
        now: Ts,
    },
    Advance {
        now: Ts,
    },
    OpenAccount {
        account: AccountId,
        cash: Cents,
        is_bot: bool,
    },
    SetCash {
        account: AccountId,
        cash: Cents,
    },
    SetPosition {
        account: AccountId,
        symbol: SymbolId,
        qty: Qty,
    },
    SetVolume {
        account: AccountId,
        volume: VolumeWindow,
    },
}

impl Engine {
    /// A venue with empty books and no accounts, with session state as of `start`.
    pub fn new(schedule: FeeSchedule, start: Ts) -> Self {
        assert!(
            schedule.tiers.first().is_some_and(|t| t.min_volume == 0),
            "fee schedule needs a tier starting at volume 0"
        );
        let books: Vec<Book> = INSTRUMENTS
            .iter()
            .map(|inst| {
                let (next_change, next_open) = session::next_change(inst.kind, start);
                Book {
                    bids: BTreeMap::new(),
                    asks: BTreeMap::new(),
                    open: session::is_open(inst.kind, start),
                    next_change,
                    next_open,
                    day_orders: Vec::new(),
                }
            })
            .collect();
        let next_boundary = books.iter().map(|b| b.next_change).min().unwrap_or(Ts::MAX);
        Engine {
            schedule,
            clock: start,
            now: start,
            seq: 0,
            next_order_id: 1,
            events: Vec::new(),
            books,
            orders: HashMap::new(),
            accounts: HashMap::new(),
            fees_collected: 0,
            rounding_collected: 0,
            next_boundary,
            inputs: None,
        }
    }

    // ---- input log (journaling) ----

    /// Starts (or stops) recording every state-changing call, whoever makes it (server or agents).
    /// Each entry carries the last `Seq` before the call, so the events with a higher `Seq` up to the
    /// next entry's are the ones it produced.
    pub fn record_inputs(&mut self, on: bool) {
        self.inputs = on.then(Vec::new);
    }

    /// The inputs recorded since the last call, in call order.
    pub fn take_inputs(&mut self) -> Vec<(Seq, Input)> {
        self.inputs.as_mut().map(std::mem::take).unwrap_or_default()
    }

    fn log(&mut self, input: impl FnOnce() -> Input) {
        if let Some(l) = &mut self.inputs {
            l.push((self.seq, input()));
        }
    }

    /// Re-runs one recorded input. Returns the order id of an accepted submit.
    pub fn apply(&mut self, input: Input) -> Result<Option<OrderId>, Reject> {
        match input {
            Input::Submit { order, now } => self.submit(order, now).map(Some),
            Input::Cancel {
                account,
                order_id,
                now,
            } => self.cancel(account, order_id, now).map(|_| None),
            Input::CancelAll {
                account,
                symbol,
                now,
            } => {
                self.cancel_all(account, symbol, now);
                Ok(None)
            }
            Input::Advance { now } => {
                self.advance(now);
                Ok(None)
            }
            Input::OpenAccount {
                account,
                cash,
                is_bot,
            } => {
                self.open_account(account, cash, is_bot);
                Ok(None)
            }
            Input::SetCash { account, cash } => self.set_cash(account, cash).map(|_| None),
            Input::SetPosition {
                account,
                symbol,
                qty,
            } => self.set_position(account, symbol, qty).map(|_| None),
            Input::SetVolume { account, volume } => self.set_volume(account, volume).map(|_| None),
        }
    }

    // ---- account management (server / sim setup) ----

    /// Opens an account with `cash`. Returns false (and changes nothing) if it already exists.
    pub fn open_account(&mut self, id: AccountId, cash: Cents, is_bot: bool) -> bool {
        self.log(|| Input::OpenAccount {
            account: id,
            cash,
            is_bot,
        });
        if self.accounts.contains_key(&id) || cash < 0 {
            return false;
        }
        self.accounts.insert(
            id,
            Account {
                cash,
                reserved: 0,
                positions: vec![PositionState::default(); INSTRUMENTS.len()],
                is_bot,
                volume: VolumeWindow::default(),
                open_orders: BTreeSet::new(),
            },
        );
        self.emit_balance(id);
        true
    }

    /// Sets an account's cash (season reset, restore). Must stay at or above what is reserved.
    pub fn set_cash(&mut self, id: AccountId, cash: Cents) -> Result<(), Reject> {
        self.log(|| Input::SetCash { account: id, cash });
        let a = self.accounts.get_mut(&id).ok_or(Reject::UnknownAccount)?;
        if cash < a.reserved {
            return Err(Reject::InsufficientFunds);
        }
        a.cash = cash;
        self.emit_balance(id);
        Ok(())
    }

    /// Sets an account's holding (bot endowment, restore). Must stay at or above what is reserved.
    pub fn set_position(
        &mut self,
        id: AccountId,
        symbol: SymbolId,
        qty: Qty,
    ) -> Result<(), Reject> {
        self.log(|| Input::SetPosition {
            account: id,
            symbol,
            qty,
        });
        if symbol.0 as usize >= INSTRUMENTS.len() {
            return Err(Reject::UnknownSymbol);
        }
        let a = self.accounts.get_mut(&id).ok_or(Reject::UnknownAccount)?;
        let p = &mut a.positions[symbol.0 as usize];
        if qty < p.reserved {
            return Err(Reject::InsufficientPosition);
        }
        p.qty = qty;
        self.emit_position(id, symbol);
        Ok(())
    }

    /// Restores an account's 30-day volume (it carries across seasons; the server persists it).
    pub fn set_volume(&mut self, id: AccountId, volume: VolumeWindow) -> Result<(), Reject> {
        self.log(|| Input::SetVolume {
            account: id,
            volume: volume.clone(),
        });
        let a = self.accounts.get_mut(&id).ok_or(Reject::UnknownAccount)?;
        a.volume = volume;
        Ok(())
    }

    pub fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id)
    }

    /// The account's current fee tier and 30-day volume (cents) as of the engine clock.
    pub fn fee_tier(&self, id: AccountId) -> Option<(usize, Cents)> {
        let a = self.accounts.get(&id)?;
        let mut v = a.volume.clone();
        v.roll(self.clock);
        Some((self.tier(a.is_bot, v.total), v.total))
    }

    pub fn schedule(&self) -> &FeeSchedule {
        &self.schedule
    }

    /// Replaces the fee schedule (per season). Applies to fills from now on.
    pub fn set_schedule(&mut self, schedule: FeeSchedule) {
        assert!(schedule.tiers.first().is_some_and(|t| t.min_volume == 0));
        self.schedule = schedule;
    }

    /// A live (resting) order.
    pub fn order(&self, id: OrderId) -> Option<&Order> {
        self.orders.get(&id)
    }

    pub fn session_open(&self, symbol: SymbolId) -> bool {
        self.books[symbol.0 as usize].open
    }

    /// When the symbol's session next opens or closes (crypto: next session-day boundary).
    pub fn next_change(&self, symbol: SymbolId) -> Ts {
        self.books[symbol.0 as usize].next_change
    }

    pub fn clock(&self) -> Ts {
        self.clock
    }

    /// Total fees taken (they leave the system).
    pub fn fees_collected(&self) -> Cents {
        self.fees_collected
    }

    /// Total notional rounding taken by the house (buyers round up, sellers down).
    pub fn rounding_collected(&self) -> Cents {
        self.rounding_collected
    }

    // ---- time ----

    /// Moves the clock to `now` (never backwards), processing every session boundary on the way:
    /// stock opens (matching resumes; a book crossed while closed is uncrossed, older order = maker),
    /// stock closes (matching stops; `Day` orders expire), crypto midnights (`Day` orders expire).
    pub fn advance(&mut self, now: Ts) {
        self.log(|| Input::Advance { now });
        self.advance_to(now);
    }

    fn advance_to(&mut self, now: Ts) {
        if now > self.clock {
            self.clock = now;
        }
        while self.next_boundary <= self.clock {
            let (i, t) = self
                .books
                .iter()
                .enumerate()
                .map(|(i, b)| (i, b.next_change))
                .min_by_key(|&(i, t)| (t, i))
                .expect("23 books");
            let sym = SymbolId(i as u16);
            let kind = sym.instrument().kind;
            self.now = t;
            let open_after = self.books[i].next_open;
            if kind == Kind::Stock {
                self.books[i].open = open_after;
                self.emit(Event::SessionChanged {
                    symbol: sym,
                    open: open_after,
                    ts: t,
                });
            }
            if kind == Kind::Stock && open_after {
                self.uncross(sym);
            } else {
                self.expire_day_orders(sym);
            }
            let (nc, no) = session::next_change(kind, t);
            self.books[i].next_change = nc;
            self.books[i].next_open = no;
            self.next_boundary = self
                .books
                .iter()
                .map(|b| b.next_change)
                .min()
                .unwrap_or(Ts::MAX);
        }
        self.now = self.clock;
    }

    fn expire_day_orders(&mut self, sym: SymbolId) {
        let ids = std::mem::take(&mut self.books[sym.0 as usize].day_orders);
        for id in ids {
            if self.orders.contains_key(&id) {
                self.cancel_order(id, CancelReason::Expired);
            }
        }
    }

    /// Matches a book that crossed while its session was closed. The newer order of each crossing pair
    /// is the taker and trades at the older order's price.
    fn uncross(&mut self, sym: SymbolId) {
        loop {
            let book = &self.books[sym.0 as usize];
            let (Some((bp, _)), Some((ap, _))) = (book.best(Side::Buy), book.best(Side::Sell))
            else {
                break;
            };
            if bp < ap {
                break;
            }
            let b = self.level_front(sym, Side::Buy, bp);
            let a = self.level_front(sym, Side::Sell, ap);
            let (maker, taker) = if b < a { (b, a) } else { (a, b) };
            if self.orders[&maker].account == self.orders[&taker].account {
                self.cancel_order(maker, CancelReason::SelfTrade);
                continue;
            }
            let price = self.orders[&maker]
                .limit
                .expect("resting orders have a limit");
            let q = self.orders[&maker]
                .remaining
                .min(self.orders[&taker].remaining);
            self.fill(maker, taker, price, q);
        }
    }

    // ---- order flow ----

    fn tier(&self, is_bot: bool, volume: Cents) -> usize {
        if is_bot {
            self.schedule.tiers.len() - 1
        } else {
            self.schedule.tier_for(volume)
        }
    }

    /// Rolls the account's volume window to now and returns its tier.
    fn tier_of(&mut self, id: AccountId) -> usize {
        let a = self.accounts.get_mut(&id).expect("account exists");
        a.volume.roll(self.now);
        let (bot, vol) = (a.is_bot, a.volume.total);
        self.tier(bot, vol)
    }

    /// Checks an order and sizes its reservation: (notional, fee, collar price for market orders).
    fn validate(&mut self, o: &NewOrder) -> Result<(Cents, Cents, Option<Price>), Reject> {
        if o.symbol.0 as usize >= INSTRUMENTS.len() {
            return Err(Reject::UnknownSymbol);
        }
        if !self.accounts.contains_key(&o.account) {
            return Err(Reject::UnknownAccount);
        }
        if o.qty <= 0 || o.qty > MAX_QTY {
            return Err(Reject::InvalidQty);
        }
        let inst = o.symbol.instrument();
        let book = &self.books[o.symbol.0 as usize];
        let opp = book.best(o.side.opposite()).map(|(p, _)| p);
        let (limit, collar) = match o.ty {
            OrderType::Limit { price } => {
                if price <= 0 || price > MAX_PRICE || price % inst.tick_size != 0 {
                    return Err(Reject::InvalidPrice);
                }
                if o.post_only && opp.is_some_and(|b| crosses(o.side, price, b)) {
                    return Err(Reject::PostOnlyWouldCross);
                }
                (Some(price), None)
            }
            OrderType::Market => {
                if o.post_only {
                    return Err(Reject::PostOnlyWouldCross);
                }
                if !book.open {
                    return Err(Reject::MarketClosed);
                }
                let collar = opp.map(|b| match o.side {
                    Side::Buy => to_cents(ceil_div(i128::from(b) * 105, 100)),
                    Side::Sell => b * 95 / 100,
                });
                (None, collar)
            }
        };
        let tier = self.tier_of(o.account);
        let a = &self.accounts[&o.account];
        match o.side {
            Side::Sell => {
                let p = a.position(o.symbol);
                if p.qty - p.reserved < o.qty {
                    return Err(Reject::InsufficientPosition);
                }
                Ok((0, 0, collar))
            }
            Side::Buy => {
                let avail = i128::from(a.available_cash());
                let q = i128::from(o.qty);
                match (limit, collar) {
                    (Some(l), _) => {
                        let n = ceil_div(i128::from(l) * q, scale(inst));
                        let f = self.schedule.max_fee(tier, inst, l, o.qty);
                        if n + f > avail {
                            return Err(Reject::InsufficientFunds);
                        }
                        Ok((to_cents(n), to_cents(f), None))
                    }
                    (None, c) => {
                        if avail <= 0 {
                            return Err(Reject::InsufficientFunds);
                        }
                        // Market buys keep their whole hold in `notional_reserved`; fees may use it.
                        let hold = c.map_or(0, |c| {
                            let n = ceil_div(i128::from(c) * q, scale(inst));
                            let f = self.schedule.fee(tier, inst, Liquidity::Taker, c, o.qty);
                            to_cents((n + i128::from(f)).min(avail))
                        });
                        Ok((hold, 0, c))
                    }
                }
            }
        }
    }

    fn do_submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject> {
        self.log(|| Input::Submit {
            order: o.clone(),
            now,
        });
        self.advance_to(now);
        let (notional_reserved, fee_reserved, collar) = match self.validate(&o) {
            Ok(v) => v,
            Err(reason) => {
                self.emit(Event::OrderRejected {
                    account: o.account,
                    symbol: o.symbol,
                    side: o.side,
                    client_order_id: o.client_order_id,
                    reason,
                    ts: self.now,
                });
                return Err(reason);
            }
        };
        let id = self.next_order_id;
        self.next_order_id += 1;
        let limit = match o.ty {
            OrderType::Limit { price } => Some(price),
            OrderType::Market => None,
        };
        self.emit(Event::OrderAccepted {
            order_id: id,
            account: o.account,
            symbol: o.symbol,
            side: o.side,
            ty: o.ty,
            qty: o.qty,
            tif: o.tif,
            post_only: o.post_only,
            client_order_id: o.client_order_id.clone(),
            ts: self.now,
        });
        let a = self.accounts.get_mut(&o.account).expect("validated");
        match o.side {
            Side::Buy => {
                a.reserved += notional_reserved + fee_reserved;
                self.emit_balance(o.account);
            }
            Side::Sell => {
                a.positions[o.symbol.0 as usize].reserved += o.qty;
                self.emit_position(o.account, o.symbol);
            }
        }
        self.orders.insert(
            id,
            Order {
                id,
                account: o.account,
                symbol: o.symbol,
                side: o.side,
                limit,
                qty: o.qty,
                remaining: o.qty,
                tif: o.tif,
                post_only: o.post_only,
                client_order_id: o.client_order_id,
                notional_reserved,
                fee_reserved,
                pq: 0,
                resting: false,
            },
        );
        if self.books[o.symbol.0 as usize].open {
            self.match_incoming(id, limit.or(collar));
        }
        match self.orders.get(&id) {
            None => {} // fully filled
            Some(ord) if ord.taker_only() => self.cancel_order(id, CancelReason::Unfilled),
            Some(_) => self.rest(id),
        }
        Ok(id)
    }

    /// Sweeps the opposite side for an incoming order up to `price_limit` (limit or market collar).
    fn match_incoming(&mut self, taker: OrderId, price_limit: Option<Price>) {
        let Some(lim) = price_limit else { return };
        loop {
            let Some(t) = self.orders.get(&taker) else {
                return;
            };
            let (side, sym, acct, remaining) = (t.side, t.symbol, t.account, t.remaining);
            let Some((best, _)) = self.books[sym.0 as usize].best(side.opposite()) else {
                return;
            };
            if !crosses(side, lim, best) {
                return;
            }
            let maker = self.level_front(sym, side.opposite(), best);
            let m = &self.orders[&maker];
            if m.account == acct {
                self.cancel_order(maker, CancelReason::SelfTrade);
                continue;
            }
            let mut q = remaining.min(m.remaining);
            if side == Side::Buy {
                q = self.affordable(taker, best, q);
                if q == 0 {
                    return;
                }
            }
            self.fill(maker, taker, best, q);
        }
    }

    /// Largest quantity up to `q` a taker-only buy can pay for at `price`, fee included.
    /// Resting-capable limit buys always hold enough for their notional, so they get `q`.
    fn affordable(&mut self, id: OrderId, price: Price, q: Qty) -> Qty {
        if !self.orders[&id].taker_only() {
            return q;
        }
        let tier = self.tier_of(self.orders[&id].account);
        let o = &self.orders[&id];
        let inst = o.symbol.instrument();
        let s = scale(inst);
        let budget = i128::from(o.notional_reserved + o.fee_reserved)
            + i128::from(self.accounts[&o.account].available_cash());
        let paid = ceil_div(o.pq, s);
        let cost = |q: Qty| {
            ceil_div(o.pq + i128::from(price) * i128::from(q), s) - paid
                + i128::from(self.schedule.fee(tier, inst, Liquidity::Taker, price, q))
        };
        if cost(q) <= budget {
            return q;
        }
        let (mut lo, mut hi) = (0, q); // cost(lo) <= budget < cost(hi)
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if cost(mid) <= budget {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// Executes `qty` at `price` between a resting maker and a taker, moving cash, positions and fees.
    fn fill(&mut self, maker: OrderId, taker: OrderId, price: Price, qty: Qty) {
        let sym = self.orders[&maker].symbol;
        let inst = sym.instrument();
        let s = scale(inst);
        let pq = i128::from(price) * i128::from(qty);
        let maker_is_buy = self.orders[&maker].side == Side::Buy;
        let (buy_id, sell_id) = if maker_is_buy {
            (maker, taker)
        } else {
            (taker, maker)
        };
        let liq = |id: OrderId| {
            if id == maker {
                Liquidity::Maker
            } else {
                Liquidity::Taker
            }
        };
        let buyer = self.orders[&buy_id].account;
        let seller = self.orders[&sell_id].account;

        // Buyer pays notional (cumulative round-up) from its hold, and the fee from fee hold, then free
        // cash, then (taker-only orders) the rest of the hold; anything still uncovered is waived.
        let buy_tier = self.tier_of(buyer);
        let buy_fee_full = self.schedule.fee(buy_tier, inst, liq(buy_id), price, qty);
        let o = self.orders.get_mut(&buy_id).expect("live");
        let a = self.accounts.get_mut(&buyer).expect("account");
        let old = o.pq;
        o.pq += pq;
        let notional = to_cents(ceil_div(o.pq, s) - ceil_div(old, s));
        let from_n = notional.min(o.notional_reserved);
        o.notional_reserved -= from_n;
        let from_f = (notional - from_n).min(o.fee_reserved);
        o.fee_reserved -= from_f;
        let from_free = notional - from_n - from_f;
        debug_assert!(
            from_free <= a.available_cash(),
            "notional exceeds hold and free cash"
        );
        let mut res_used = from_n + from_f;
        let f1 = buy_fee_full.min(o.fee_reserved);
        o.fee_reserved -= f1;
        let f2 = (buy_fee_full - f1).min((a.available_cash() - from_free).max(0));
        let f3 = if o.taker_only() {
            (buy_fee_full - f1 - f2).min(o.notional_reserved)
        } else {
            0
        };
        o.notional_reserved -= f3;
        res_used += f1 + f3;
        let buy_fee = f1 + f2 + f3;
        a.cash -= notional + buy_fee;
        a.reserved -= res_used;
        a.positions[sym.0 as usize].qty += qty;
        o.remaining -= qty;
        let buy_remaining = o.remaining;

        // Seller receives notional (cumulative round-down); fee from proceeds, then free cash.
        let sell_tier = self.tier_of(seller);
        let sell_fee_full = self.schedule.fee(sell_tier, inst, liq(sell_id), price, qty);
        let o = self.orders.get_mut(&sell_id).expect("live");
        let a = self.accounts.get_mut(&seller).expect("account");
        let old = o.pq;
        o.pq += pq;
        let credit = to_cents(o.pq / s - old / s);
        let sell_fee = sell_fee_full.min(credit + a.available_cash().max(0));
        a.cash += credit - sell_fee;
        let p = &mut a.positions[sym.0 as usize];
        p.qty -= qty;
        p.reserved -= qty;
        o.remaining -= qty;
        let sell_remaining = o.remaining;

        self.fees_collected += buy_fee + sell_fee;
        self.rounding_collected += notional - credit;
        let volume = to_cents(pq / s);
        for acct in [buyer, seller] {
            let now = self.now;
            self.accounts
                .get_mut(&acct)
                .expect("account")
                .volume
                .add(now, volume);
        }

        let (maker_fee, taker_fee) = if maker_is_buy {
            (buy_fee, sell_fee)
        } else {
            (sell_fee, buy_fee)
        };
        let (maker_remaining, taker_remaining) = if maker_is_buy {
            (buy_remaining, sell_remaining)
        } else {
            (sell_remaining, buy_remaining)
        };
        let ts = self.now;
        self.emit(Event::Trade {
            symbol: sym,
            price,
            qty,
            aggressor: self.orders[&taker].side,
            maker_order: maker,
            maker_account: self.orders[&maker].account,
            maker_fee,
            maker_remaining,
            taker_order: taker,
            taker_account: self.orders[&taker].account,
            taker_fee,
            taker_remaining,
            ts,
        });
        for id in [maker, taker] {
            let o = &self.orders[&id];
            if o.resting {
                let (side, lp) = (o.side, o.limit.expect("resting orders have a limit"));
                self.change_level(sym, side, lp, -qty);
            }
        }
        self.emit_balance(buyer);
        self.emit_position(buyer, sym);
        self.emit_balance(seller);
        self.emit_position(seller, sym);
        for id in [maker, taker] {
            if self.orders[&id].remaining == 0 {
                self.remove_order(id);
            }
        }
    }

    /// Adds `delta` to a level's quantity, removing the level at zero, and emits the BookDelta.
    fn change_level(&mut self, sym: SymbolId, side: Side, price: Price, delta: Qty) {
        let levels = self.books[sym.0 as usize].levels(side);
        let level = levels.entry(price).or_default();
        level.qty += delta;
        let new_level_qty = level.qty;
        if new_level_qty == 0 {
            levels.remove(&price);
        }
        self.emit(Event::BookDelta {
            symbol: sym,
            side,
            price,
            new_level_qty,
        });
    }

    /// First live order at a level that must exist and be non-empty; drops stale ids on the way.
    fn level_front(&mut self, sym: SymbolId, side: Side, price: Price) -> OrderId {
        let level = self.books[sym.0 as usize]
            .levels(side)
            .get_mut(&price)
            .expect("level exists");
        while let Some(&id) = level.queue.front() {
            if self.orders.contains_key(&id) {
                return id;
            }
            level.queue.pop_front();
            level.stale -= 1;
        }
        unreachable!("a level with quantity has a live order")
    }

    fn rest(&mut self, id: OrderId) {
        let o = self.orders.get_mut(&id).expect("live");
        o.resting = true;
        let (sym, side, price, remaining, acct, tif) = (
            o.symbol,
            o.side,
            o.limit.expect("only limit orders rest"),
            o.remaining,
            o.account,
            o.tif,
        );
        let book = &mut self.books[sym.0 as usize];
        book.levels(side)
            .entry(price)
            .or_default()
            .queue
            .push_back(id);
        if tif == TimeInForce::Day {
            book.day_orders.push(id);
        }
        self.accounts
            .get_mut(&acct)
            .expect("account")
            .open_orders
            .insert(id);
        self.change_level(sym, side, price, remaining);
    }

    fn cancel_order(&mut self, id: OrderId, reason: CancelReason) {
        let o = &self.orders[&id];
        self.emit(Event::OrderCancelled {
            order_id: id,
            account: o.account,
            symbol: o.symbol,
            remaining: o.remaining,
            reason,
            ts: self.now,
        });
        self.remove_order(id);
    }

    /// Takes an order out of the book and the account, releasing whatever it still holds.
    fn remove_order(&mut self, id: OrderId) {
        let o = self.orders.remove(&id).expect("live");
        if o.resting {
            let price = o.limit.expect("resting orders have a limit");
            if o.remaining > 0 {
                self.change_level(o.symbol, o.side, price, -o.remaining);
            }
            if let Some(level) = self.books[o.symbol.0 as usize]
                .levels(o.side)
                .get_mut(&price)
            {
                level.stale += 1;
                if level.stale > 16 && level.stale * 2 > level.queue.len() {
                    let orders = &self.orders;
                    level.queue.retain(|i| orders.contains_key(i));
                    level.stale = 0;
                }
            }
        }
        let a = self.accounts.get_mut(&o.account).expect("account");
        a.open_orders.remove(&id);
        match o.side {
            Side::Buy => {
                let held = o.notional_reserved + o.fee_reserved;
                if held > 0 {
                    a.reserved -= held;
                    self.emit_balance(o.account);
                }
            }
            Side::Sell => {
                if o.remaining > 0 {
                    a.positions[o.symbol.0 as usize].reserved -= o.remaining;
                    self.emit_position(o.account, o.symbol);
                }
            }
        }
    }

    // ---- events ----

    fn emit(&mut self, e: Event) {
        self.seq += 1;
        self.events.push((self.seq, e));
    }

    fn emit_balance(&mut self, id: AccountId) {
        let a = &self.accounts[&id];
        let e = Event::Balance {
            account: id,
            cash: a.cash,
            reserved: a.reserved,
        };
        self.emit(e);
    }

    fn emit_position(&mut self, id: AccountId, symbol: SymbolId) {
        let p = self.accounts[&id].position(symbol);
        self.emit(Event::Position {
            account: id,
            symbol,
            qty: p.qty,
            reserved: p.reserved,
        });
    }

    // ---- invariants (tests, debug tooling) ----

    /// Verifies every engine invariant; returns the first violation found.
    pub fn check_invariants(&self) -> Result<(), String> {
        let mut held: HashMap<AccountId, Cents> = HashMap::new();
        let mut pos_held: HashMap<(AccountId, u16), Qty> = HashMap::new();
        for o in self.orders.values() {
            if !o.resting {
                return Err(format!("order {} live but not resting", o.id));
            }
            let Some(l) = o.limit else {
                return Err(format!("market order {} rests", o.id));
            };
            if o.remaining <= 0 || o.remaining > o.qty {
                return Err(format!("order {} remaining {}", o.id, o.remaining));
            }
            match o.side {
                Side::Buy => {
                    *held.entry(o.account).or_default() += o.notional_reserved + o.fee_reserved;
                    let s = scale(o.symbol.instrument());
                    let owed = ceil_div(o.pq + i128::from(l) * i128::from(o.remaining), s)
                        - ceil_div(o.pq, s);
                    if i128::from(o.notional_reserved) < owed || o.fee_reserved < 0 {
                        return Err(format!(
                            "buy {} holds {} for {} owed",
                            o.id, o.notional_reserved, owed
                        ));
                    }
                }
                Side::Sell => *pos_held.entry((o.account, o.symbol.0)).or_default() += o.remaining,
            }
            if !self.accounts[&o.account].open_orders.contains(&o.id) {
                return Err(format!("order {} missing from account", o.id));
            }
        }
        for (id, a) in &self.accounts {
            if a.cash < 0 || a.reserved < 0 || a.reserved > a.cash {
                return Err(format!(
                    "account {id} cash {} reserved {}",
                    a.cash, a.reserved
                ));
            }
            if held.get(id).copied().unwrap_or(0) != a.reserved {
                return Err(format!(
                    "account {id} reserved {} != order holds",
                    a.reserved
                ));
            }
            for (s, p) in a.positions.iter().enumerate() {
                if p.qty < 0 || p.reserved < 0 || p.reserved > p.qty {
                    return Err(format!(
                        "account {id} sym {s} qty {} reserved {}",
                        p.qty, p.reserved
                    ));
                }
                if pos_held.get(&(*id, s as u16)).copied().unwrap_or(0) != p.reserved {
                    return Err(format!("account {id} sym {s} reserved != sell orders"));
                }
            }
            if a.open_orders.iter().any(|o| !self.orders.contains_key(o)) {
                return Err(format!("account {id} lists a dead order"));
            }
        }
        for (i, b) in self.books.iter().enumerate() {
            for (side, levels) in [(Side::Buy, &b.bids), (Side::Sell, &b.asks)] {
                for (price, level) in levels {
                    let live: Vec<&Order> = level
                        .queue
                        .iter()
                        .filter_map(|id| self.orders.get(id))
                        .collect();
                    let sum: Qty = live.iter().map(|o| o.remaining).sum();
                    if level.qty <= 0 || sum != level.qty {
                        return Err(format!(
                            "sym {i} {side:?} {price}: qty {} != {sum}",
                            level.qty
                        ));
                    }
                    if live
                        .iter()
                        .any(|o| o.side != side || o.limit != Some(*price))
                    {
                        return Err(format!("sym {i} {side:?} {price}: foreign order in level"));
                    }
                    if live.windows(2).any(|w| w[0].id >= w[1].id) {
                        return Err(format!("sym {i} {side:?} {price}: queue not in time order"));
                    }
                }
            }
            if b.open {
                if let (Some((bp, _)), Some((ap, _))) = (b.best(Side::Buy), b.best(Side::Sell)) {
                    if bp >= ap {
                        return Err(format!("sym {i} crossed while open: {bp} >= {ap}"));
                    }
                }
            }
        }
        Ok(())
    }
}

impl Venue for Engine {
    fn submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject> {
        self.do_submit(o, now)
    }

    fn cancel(&mut self, account: AccountId, id: OrderId, now: Ts) -> Result<(), Reject> {
        self.log(|| Input::Cancel {
            account,
            order_id: id,
            now,
        });
        self.advance_to(now);
        match self.orders.get(&id) {
            Some(o) if o.account == account => {
                self.cancel_order(id, CancelReason::User);
                Ok(())
            }
            _ => Err(Reject::NotFound),
        }
    }

    fn cancel_all(&mut self, account: AccountId, symbol: Option<SymbolId>, now: Ts) {
        self.log(|| Input::CancelAll {
            account,
            symbol,
            now,
        });
        self.advance_to(now);
        let Some(a) = self.accounts.get(&account) else {
            return;
        };
        let ids: Vec<OrderId> = a
            .open_orders
            .iter()
            .copied()
            .filter(|id| symbol.is_none_or(|s| self.orders[id].symbol == s))
            .collect();
        for id in ids {
            self.cancel_order(id, CancelReason::User);
        }
    }

    fn top(&self, symbol: SymbolId) -> (Option<(Price, Qty)>, Option<(Price, Qty)>) {
        let b = &self.books[symbol.0 as usize];
        (b.best(Side::Buy), b.best(Side::Sell))
    }

    fn depth(&self, symbol: SymbolId, levels: usize) -> Depth {
        let b = &self.books[symbol.0 as usize];
        Depth {
            bids: b
                .bids
                .iter()
                .rev()
                .take(levels)
                .map(|(p, l)| (*p, l.qty))
                .collect(),
            asks: b
                .asks
                .iter()
                .take(levels)
                .map(|(p, l)| (*p, l.qty))
                .collect(),
        }
    }

    fn drain_events(&mut self) -> Vec<(Seq, Event)> {
        std::mem::take(&mut self.events)
    }
}
