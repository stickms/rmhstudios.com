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
//!
//! Shorting (members only, once [`Engine::set_shorting`] is on; bots keep the old "sell what you hold"):
//! - A sell beyond the free long position sells the long part first and shorts the rest. The short part
//!   needs initial margin of 150% of its value: its proceeds (100%) plus 50% from free cash, which the
//!   order reserves up front at `max(limit, best bid)` (`margin_reserved`). As the short part fills, its
//!   proceeds and that 50% are locked as the position's collateral (`PositionState::locked`, summed in
//!   `Account::margin`). Free cash = cash - reserved - margin.
//! - A buy that covers a short may use the short's collateral: at submit it borrows the covered share's
//!   collateral (pro rata over the shares no other open buy has pledged) into its own hold (`lent`), and
//!   any of it left unspent goes back to the collateral if the position is still short when the order ends.
//! - Maintenance: account equity (cash + sum of qty x risk mark) must stay at or above 30% of its shorts'
//!   value at the risk marks. The risk mark ([`Engine::risk_mark`]) is the book mid (the last trade when
//!   the book is one-sided), clamped to 5% either side of the symbol's VWAP over the last 5 minutes, so
//!   an off-market print between colluding accounts does not move it. Margin is sampled on every
//!   [`Engine::advance`] (the server's 250 ms tick); an account below maintenance on 2 samples in a row
//!   has its open orders cancelled and every short bought back at market (`Event::BuyIn`).
//! - Borrow fee: once a day per short at its symbol's day boundary (stock close, crypto midnight New
//!   York), `FeeSchedule::borrow_rate` of its market value, from free cash, then its collateral.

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
/// Initial margin on a short, % of its value (the proceeds are 100 of it).
pub const INITIAL_MARGIN_PCT: i128 = 150;
/// Maintenance: equity must stay at or above this % of the shorts' market value.
pub const MAINTENANCE_PCT: i128 = 30;
/// The risk mark stays within this % of the symbol's recent VWAP.
pub const MARK_BAND_PCT: i128 = 5;
/// Window of trades behind that VWAP, ms.
pub const VWAP_WINDOW_MS: Ts = 5 * 60_000;
/// Margin samples in a row an account must be below maintenance before it is bought in.
pub const BREACH_SAMPLES: u8 = 2;
/// Client order id of the engine's forced cover.
pub const BUY_IN_CLIENT_ID: &str = "buy-in";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionState {
    /// Negative = short.
    pub qty: Qty,
    /// Long quantity held for open sell orders.
    pub reserved: Qty,
    /// Shorts: cash collateral (proceeds + extra initial margin), part of `Account::margin`.
    #[serde(default)]
    pub locked: Cents,
    /// Shorts: quantity open buy orders have pledged to cover (they borrowed its collateral).
    #[serde(default)]
    pub cover_pending: Qty,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub cash: Cents,
    /// Held for open orders: buys' notional and fees, shorts' extra initial margin.
    pub reserved: Cents,
    /// Collateral locked for open shorts (sum of `PositionState::locked`).
    #[serde(default)]
    pub margin: Cents,
    /// Indexed by `SymbolId`.
    pub positions: Vec<PositionState>,
    /// Bots always pay the last (cheapest) fee tier.
    pub is_bot: bool,
    pub volume: VolumeWindow,
    open_orders: BTreeSet<OrderId>,
}

impl Account {
    /// Free cash: what is neither held for open orders nor locked as short collateral.
    pub fn available_cash(&self) -> Cents {
        self.cash - self.reserved - self.margin
    }

    fn has_short(&self) -> bool {
        self.positions.iter().any(|p| p.qty < 0)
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
    /// Sells: unfilled quantity that opens a short (the rest is backed by the long position).
    #[serde(default)]
    pub short_left: Qty,
    /// Sells: free cash still held for the short part's extra initial margin.
    #[serde(default)]
    pub margin_reserved: Cents,
    /// Buys: unfilled quantity pledged to cover a short.
    #[serde(default)]
    pub cover_left: Qty,
    /// Buys: collateral borrowed from the short into this order's hold for the pledged shares not yet
    /// covered (the hold is at least this much).
    #[serde(default)]
    pub lent: Cents,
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

fn no_marks() -> Vec<Option<Price>> {
    vec![None; INSTRUMENTS.len()]
}

/// One symbol's trades within [`VWAP_WINDOW_MS`], with running sums for the VWAP.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Tape {
    trades: VecDeque<(Ts, Price, Qty)>,
    pq: i128,
    q: i128,
}

impl Tape {
    fn push(&mut self, ts: Ts, price: Price, qty: Qty) {
        self.trades.push_back((ts, price, qty));
        self.pq += i128::from(price) * i128::from(qty);
        self.q += i128::from(qty);
    }

    /// Drops trades older than `cutoff`.
    fn prune(&mut self, cutoff: Ts) {
        while let Some(&(ts, price, qty)) = self.trades.front() {
            if ts >= cutoff {
                break;
            }
            self.trades.pop_front();
            self.pq -= i128::from(price) * i128::from(qty);
            self.q -= i128::from(qty);
        }
    }
}

fn no_tape() -> Vec<Tape> {
    vec![Tape::default(); INSTRUMENTS.len()]
}

/// What `validate` sized for an order.
#[derive(Default)]
struct Plan {
    /// Buys: cash held for notional (market buys: the whole hold).
    notional: Cents,
    /// Buys: cash held for fees.
    fee: Cents,
    /// Market orders: the 5% collar price.
    collar: Option<Price>,
    /// Sells: quantity that opens a short.
    short: Qty,
    /// Sells: free cash held for the short part's extra initial margin.
    margin: Cents,
    /// Buys: quantity that covers a short (pledged).
    cover: Qty,
    /// Buys: collateral borrowed from the short into the hold.
    lend: Cents,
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
    /// Members may sell beyond their holdings (see the module docs). Off until the server turns it on, so
    /// journals written before shorting existed replay exactly as they ran.
    #[serde(default)]
    shorting: bool,
    /// Last trade price per symbol; `None` before the first trade.
    #[serde(default = "no_marks")]
    marks: Vec<Option<Price>>,
    /// Member accounts that may hold a short (pruned lazily); ordered, so checks run in a fixed order.
    #[serde(default)]
    short_accounts: BTreeSet<AccountId>,
    /// Trades (ts, price, qty) per symbol within [`VWAP_WINDOW_MS`], for the risk mark's reference VWAP.
    #[serde(default = "no_tape")]
    tape: Vec<Tape>,
    /// Accounts below maintenance at the last margin sample, with how many samples in a row.
    #[serde(default)]
    breaches: BTreeMap<AccountId, u8>,
    /// While a buy-in order is placed: the most it may pay (caps its market collar).
    #[serde(skip)]
    buy_in_cap: Option<Price>,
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
    SetShorting {
        on: bool,
    },
}

/// An account's margin picture at the current marks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarginInfo {
    /// cash + sum of qty x mark (unmarked holdings count 0).
    pub equity: Cents,
    /// Sum of |qty| x mark over shorts.
    pub short_value: Cents,
    /// Equity the shorts need to stay clear of a buy-in (30% of `short_value`).
    pub maintenance: Cents,
    /// Collateral locked for shorts.
    pub margin: Cents,
    /// Free cash.
    pub available: Cents,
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
            shorting: false,
            marks: vec![None; INSTRUMENTS.len()],
            short_accounts: BTreeSet::new(),
            tape: no_tape(),
            breaches: BTreeMap::new(),
            buy_in_cap: None,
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
            Input::SetShorting { on } => {
                self.set_shorting(on);
                Ok(None)
            }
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
                margin: 0,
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
        if cash < a.reserved + a.margin {
            return Err(Reject::InsufficientFunds);
        }
        a.cash = cash;
        self.emit_balance(id);
        Ok(())
    }

    /// Sets an account's holding (bot endowment, restore, season settle). Must stay at or above what is
    /// reserved; setting a short to flat or long releases its collateral.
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
        if qty < p.reserved || (qty < 0 && p.qty >= 0) {
            return Err(Reject::InsufficientPosition);
        }
        p.qty = qty;
        if qty >= 0 && p.locked > 0 {
            a.margin -= p.locked;
            p.locked = 0;
            self.emit_balance(id);
        }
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

    /// Turns member shorting on or off (journaled; see the `shorting` field).
    pub fn set_shorting(&mut self, on: bool) {
        self.log(|| Input::SetShorting { on });
        self.shorting = on;
    }

    pub fn shorting(&self) -> bool {
        self.shorting
    }

    /// The last trade price of a symbol.
    pub fn mark(&self, symbol: SymbolId) -> Option<Price> {
        self.marks.get(symbol.0 as usize).copied().flatten()
    }

    /// The price margin is measured at: the book mid (the last trade when the book is one-sided),
    /// clamped to [`MARK_BAND_PCT`] either side of the VWAP of the last [`VWAP_WINDOW_MS`] of trades (the
    /// last trade when there were none). `None` before the first trade.
    ///
    /// shortcut: an off-market print or a quote outside the book moves it by at most the band; wash volume
    /// big enough to outweigh 5 minutes of real volume can still drag the band. Upgrade (minimum window
    /// volume, per-trade weight caps or a longer reference) if that shows up.
    pub fn risk_mark(&self, symbol: SymbolId) -> Option<Price> {
        let i = symbol.0 as usize;
        let last = self.mark(symbol)?;
        let book = &self.books[i];
        let raw = match (book.best(Side::Buy), book.best(Side::Sell)) {
            (Some((b, _)), Some((a, _))) => (b + a) / 2,
            _ => last,
        };
        let t = &self.tape[i]; // pruned to the window as the clock moves
        let reference = if t.q > 0 { (t.pq / t.q) as Price } else { last };
        let band = (i128::from(reference) * MARK_BAND_PCT / 100) as Price;
        Some(raw.clamp(reference - band, reference + band))
    }

    /// Seeds marks from a snapshot written before the engine kept them (snapshot v1 -> v2).
    pub fn migrate_marks(&mut self, last: &[Option<Price>]) {
        self.marks = (0..INSTRUMENTS.len())
            .map(|i| last.get(i).copied().flatten())
            .collect();
    }

    /// Equity, shorts' value, maintenance requirement, collateral and free cash at the risk marks.
    pub fn margin(&self, id: AccountId) -> Option<MarginInfo> {
        let a = self.accounts.get(&id)?;
        let mut equity = i128::from(a.cash);
        let mut short_value = 0i128;
        for (i, p) in a.positions.iter().enumerate() {
            let Some(m) = self.risk_mark(SymbolId(i as u16)) else {
                continue;
            };
            let s = scale(&INSTRUMENTS[i]);
            let v = i128::from(m) * i128::from(p.qty);
            if p.qty > 0 {
                equity += v / s;
            } else if p.qty < 0 {
                let sv = ceil_div(-v, s);
                equity -= sv;
                short_value += sv;
            }
        }
        Some(MarginInfo {
            equity: to_cents(equity),
            short_value: to_cents(short_value),
            maintenance: to_cents(ceil_div(short_value * MAINTENANCE_PCT, 100)),
            margin: a.margin,
            available: a.available_cash(),
        })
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
        self.check_margins();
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
                self.charge_borrow(sym);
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
        let cutoff = self.clock - VWAP_WINDOW_MS;
        for t in &mut self.tape {
            t.prune(cutoff);
        }
    }

    /// The day's borrow fee on every short in `sym`: from free cash, then the short's collateral; any
    /// rest is waived (no account goes negative).
    fn charge_borrow(&mut self, sym: SymbolId) {
        let Some(mark) = self.risk_mark(sym) else {
            return;
        };
        let i = sym.0 as usize;
        let ids: Vec<AccountId> = self.short_accounts.iter().copied().collect();
        for id in ids {
            let qty = -self.accounts[&id].positions[i].qty;
            if qty <= 0 {
                continue;
            }
            let full = self.schedule.borrow_fee(sym.instrument(), mark, qty);
            let a = self.accounts.get_mut(&id).expect("account");
            let p = &mut a.positions[i];
            let from_free = full.min(a.cash - a.reserved - a.margin).max(0);
            let from_lock = (full - from_free).min(p.locked);
            p.locked -= from_lock;
            a.margin -= from_lock;
            let fee = from_free + from_lock;
            a.cash -= fee;
            self.fees_collected += fee;
            let ts = self.now;
            self.emit(Event::BorrowFee {
                account: id,
                symbol: sym,
                qty,
                mark,
                fee,
                ts,
            });
            self.emit_balance(id);
            if from_lock > 0 {
                self.emit_position(id, sym);
            }
        }
    }

    /// One margin sample: buys in every member account below maintenance on [`BREACH_SAMPLES`] samples
    /// in a row.
    fn check_margins(&mut self) {
        if !self.shorting {
            return;
        }
        let ids: Vec<AccountId> = self.short_accounts.iter().copied().collect();
        for id in ids {
            if !self.accounts[&id].has_short() {
                self.short_accounts.remove(&id);
                self.breaches.remove(&id);
                continue;
            }
            let m = self.margin(id).expect("account");
            if m.equity >= m.maintenance {
                self.breaches.remove(&id);
                continue;
            }
            let n = self.breaches.entry(id).or_default();
            *n += 1;
            if *n >= BREACH_SAMPLES {
                self.breaches.remove(&id);
                self.buy_in(id, m);
            }
        }
    }

    /// Cancels the account's open orders, then buys back every short whose market is open, at market but
    /// paying at most [`MARK_BAND_PCT`] over the risk mark.
    /// shortcut: covers the whole position, not just enough to restore margin; a short whose session is
    /// closed, or with no offer within the cap, waits for later samples.
    fn buy_in(&mut self, id: AccountId, m: MarginInfo) {
        let open: Vec<OrderId> = self.accounts[&id].open_orders.iter().copied().collect();
        for oid in open {
            self.cancel_order(oid, CancelReason::BuyIn);
        }
        for i in 0..INSTRUMENTS.len() {
            let sym = SymbolId(i as u16);
            let a = &self.accounts[&id];
            let (q, locked) = (a.positions[i].qty, a.positions[i].locked);
            let funds = a.available_cash() + locked;
            let book = &self.books[i];
            if q >= 0 || !book.open || funds <= 0 {
                continue;
            }
            let Some(mark) = self.risk_mark(sym) else {
                continue;
            };
            // Pay at most the band above the risk mark, so a lone offer far above it (say a colluder's, on an
            // empty ask side) is not taken; with no offer in reach the short waits for the next samples.
            let cap = to_cents(ceil_div(i128::from(mark) * (100 + MARK_BAND_PCT), 100));
            if book.best(Side::Sell).is_none_or(|(ask, _)| ask > cap) {
                continue;
            }
            let ts = self.now;
            self.emit(Event::BuyIn {
                account: id,
                symbol: sym,
                qty: -q,
                mark,
                equity: m.equity,
                short_value: m.short_value,
                ts,
            });
            self.buy_in_cap = Some(cap);
            let _ = self.submit_inner(NewOrder {
                account: id,
                symbol: sym,
                side: Side::Buy,
                ty: OrderType::Market,
                qty: -q,
                tif: TimeInForce::Ioc,
                post_only: false,
                client_order_id: Some(BUY_IN_CLIENT_ID.into()),
            });
            self.buy_in_cap = None;
        }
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

    /// Checks an order and sizes its reservations.
    fn validate(&mut self, o: &NewOrder) -> Result<Plan, Reject> {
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
                let cap = self.buy_in_cap.unwrap_or(Price::MAX);
                let collar = opp.map(|b| match o.side {
                    Side::Buy => to_cents(ceil_div(i128::from(b) * 105, 100)).min(cap),
                    Side::Sell => b * 95 / 100,
                });
                (None, collar)
            }
        };
        let tier = self.tier_of(o.account);
        let a = &self.accounts[&o.account];
        let p = a.position(o.symbol);
        match o.side {
            Side::Sell => {
                let short = (o.qty - (p.qty - p.reserved).max(0)).max(0);
                if short == 0 {
                    return Ok(Plan {
                        collar,
                        ..Plan::default()
                    });
                }
                if !self.shorting || a.is_bot {
                    return Err(Reject::InsufficientPosition);
                }
                // The short part can fill no higher than the better of its limit and today's best bid.
                let px = match limit {
                    Some(l) => opp.map_or(l, |b| b.max(l)),
                    None => opp.unwrap_or(0),
                };
                let margin = to_cents(ceil_div(
                    i128::from(px) * i128::from(short) * (INITIAL_MARGIN_PCT - 100),
                    100 * scale(inst),
                ));
                if margin > a.available_cash() {
                    return Err(Reject::InsufficientMargin);
                }
                Ok(Plan {
                    collar,
                    short,
                    margin,
                    ..Plan::default()
                })
            }
            Side::Buy => {
                // A cover may spend the collateral of the shares it covers (those no other buy pledged).
                let (cover, lendable) = if p.qty < 0 {
                    let open = (-p.qty - p.cover_pending).max(0);
                    let c = o.qty.min(open);
                    let lend = if open > 0 {
                        i128::from(p.locked) * i128::from(c) / i128::from(open)
                    } else {
                        0
                    };
                    (c, lend)
                } else {
                    (0, 0)
                };
                let avail = i128::from(a.available_cash()) + lendable;
                let q = i128::from(o.qty);
                let (notional, fee) = match (limit, collar) {
                    (Some(l), _) => {
                        let n = ceil_div(i128::from(l) * q, scale(inst));
                        let f = self.schedule.max_fee(tier, inst, l, o.qty);
                        if n + f > avail {
                            return Err(Reject::InsufficientFunds);
                        }
                        // Hold at least the borrowed collateral, so a cancel can give all of it back.
                        (to_cents(n.max(lendable - f)), to_cents(f))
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
                        (hold.max(to_cents(lendable)), 0)
                    }
                };
                Ok(Plan {
                    notional,
                    fee,
                    collar,
                    cover,
                    lend: to_cents(lendable),
                    ..Plan::default()
                })
            }
        }
    }

    fn do_submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject> {
        self.log(|| Input::Submit {
            order: o.clone(),
            now,
        });
        self.advance_to(now);
        self.submit_inner(o)
    }

    /// Validates, accepts and matches an order (no input logging: buy-ins come through here too).
    fn submit_inner(&mut self, o: NewOrder) -> Result<OrderId, Reject> {
        let plan = match self.validate(&o) {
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
        let p = &mut a.positions[o.symbol.0 as usize];
        match o.side {
            Side::Buy => {
                a.reserved += plan.notional + plan.fee;
                a.margin -= plan.lend;
                p.locked -= plan.lend;
                p.cover_pending += plan.cover;
                self.emit_balance(o.account);
                if plan.cover > 0 {
                    self.emit_position(o.account, o.symbol);
                }
            }
            Side::Sell => {
                p.reserved += o.qty - plan.short;
                a.reserved += plan.margin;
                if plan.margin > 0 {
                    self.emit_balance(o.account);
                }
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
                notional_reserved: plan.notional,
                fee_reserved: plan.fee,
                short_left: plan.short,
                margin_reserved: plan.margin,
                cover_left: plan.cover,
                lent: plan.lend,
                pq: 0,
                resting: false,
            },
        );
        if self.books[o.symbol.0 as usize].open {
            self.match_incoming(id, limit.or(plan.collar));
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
        let p = &mut a.positions[sym.0 as usize];
        let before = p.qty;
        p.qty += qty;
        if before < 0 {
            // Covering: shares this order pledged already took their collateral; others release theirs.
            let covered = qty.min(-before);
            let pledged = covered.min(o.cover_left);
            let unpledged = (-before - p.cover_pending).max(0);
            if pledged > 0 {
                // The collateral these shares lent is now plain hold, spendable or released at the end.
                let freed = i128::from(o.lent) * i128::from(pledged) / i128::from(o.cover_left);
                o.lent -= to_cents(freed);
            }
            o.cover_left -= pledged;
            p.cover_pending -= pledged;
            let other = (covered - pledged).min(unpledged);
            if other > 0 {
                let rel =
                    to_cents(i128::from(p.locked) * i128::from(other) / i128::from(unpledged));
                p.locked -= rel;
                a.margin -= rel;
            }
            if p.qty >= 0 {
                a.margin -= p.locked;
                p.locked = 0;
            }
        }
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
        // The order's long-backed part fills first. Collateral is locked for the short this fill actually
        // opens: its proceeds, plus 50% from the order's margin hold, then free cash. A short part that
        // sells shares another sell reserved moves that reservation (and its margin) over, see below.
        let long_part = qty.min(o.remaining - o.short_left);
        o.short_left -= qty - long_part;
        let p = &mut a.positions[sym.0 as usize];
        let short_part = (qty - p.qty.max(0)).clamp(0, qty);
        let short_credit = to_cents(i128::from(price) * i128::from(short_part) / s);
        let sell_fee = sell_fee_full.min(credit - short_credit + a.available_cash().max(0));
        a.cash += credit - sell_fee;
        let p = &mut a.positions[sym.0 as usize];
        p.qty -= qty;
        p.reserved -= long_part;
        if short_part > 0 {
            let extra = to_cents(ceil_div(
                i128::from(short_credit) * (INITIAL_MARGIN_PCT - 100),
                100,
            ));
            let from_hold = extra.min(o.margin_reserved);
            o.margin_reserved -= from_hold;
            a.reserved -= from_hold;
            p.locked += short_credit + from_hold;
            a.margin += short_credit + from_hold;
            // Filled above the price the hold was sized at (uncross): top up from free cash if any.
            let top_up = (extra - from_hold).min((a.cash - a.reserved - a.margin).max(0));
            a.positions[sym.0 as usize].locked += top_up;
            a.margin += top_up;
        }
        o.remaining -= qty;
        let sell_remaining = o.remaining;
        if short_part > 0 && !a.is_bot {
            self.short_accounts.insert(seller);
        }
        self.shift_reservation(seller, sell_id, sym);

        self.fees_collected += buy_fee + sell_fee;
        self.rounding_collected += notional - credit;
        self.marks[sym.0 as usize] = Some(price);
        let now = self.now;
        let tape = &mut self.tape[sym.0 as usize];
        tape.push(now, price, qty);
        tape.prune(self.clock - VWAP_WINDOW_MS);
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

    /// After `from`'s short part sold shares other open sells had reserved, those sells will open the short
    /// instead: their reserved shares become short shares, and `from`'s margin hold (then free cash) moves
    /// to them, so `reserved` never exceeds the long and no short opens without its margin held.
    fn shift_reservation(&mut self, acct: AccountId, from: OrderId, sym: SymbolId) {
        let i = sym.0 as usize;
        let p = self.accounts[&acct].positions[i];
        let mut excess = p.reserved - p.qty.max(0);
        if excess <= 0 {
            return;
        }
        let s = scale(sym.instrument());
        let ids: Vec<OrderId> = self.accounts[&acct]
            .open_orders
            .iter()
            .rev()
            .copied()
            .filter(|id| {
                *id != from && self.orders[id].symbol == sym && self.orders[id].side == Side::Sell
            })
            .collect();
        for id in ids {
            let x = &self.orders[&id];
            let k = (x.remaining - x.short_left).min(excess);
            if k == 0 {
                continue;
            }
            let px = x.limit.expect("resting orders have a limit");
            let need = to_cents(ceil_div(
                i128::from(px) * i128::from(k) * (INITIAL_MARGIN_PCT - 100),
                100 * s,
            ));
            let src = self.orders.get_mut(&from).expect("live");
            let moved = need.min(src.margin_reserved);
            src.margin_reserved -= moved;
            let a = self.accounts.get_mut(&acct).expect("account");
            let more = (need - moved).min(a.available_cash().max(0));
            a.reserved += more;
            a.positions[i].reserved -= k;
            let x = self.orders.get_mut(&id).expect("live");
            x.short_left += k;
            x.margin_reserved += moved + more;
            excess -= k;
            if excess == 0 {
                break;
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
        let p = &mut a.positions[o.symbol.0 as usize];
        match o.side {
            Side::Buy => {
                let held = o.notional_reserved + o.fee_reserved;
                p.cover_pending -= o.cover_left;
                // Unspent borrowed collateral goes back to a short that is still open.
                let back = if p.qty < 0 { o.lent.min(held) } else { 0 };
                p.locked += back;
                a.margin += back;
                if held > 0 {
                    a.reserved -= held;
                    self.emit_balance(o.account);
                }
                if o.cover_left > 0 || back > 0 {
                    self.emit_position(o.account, o.symbol);
                }
            }
            Side::Sell => {
                let long_left = o.remaining - o.short_left;
                p.reserved -= long_left;
                a.reserved -= o.margin_reserved;
                if long_left > 0 {
                    self.emit_position(o.account, o.symbol);
                }
                if o.margin_reserved > 0 {
                    self.emit_balance(o.account);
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
            margin: a.margin,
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
            locked: p.locked,
        });
    }

    // ---- invariants (tests, debug tooling) ----

    /// Verifies every engine invariant; returns the first violation found.
    pub fn check_invariants(&self) -> Result<(), String> {
        for (i, t) in self.tape.iter().enumerate() {
            let pq: i128 = t
                .trades
                .iter()
                .map(|&(_, p, q)| i128::from(p) * i128::from(q))
                .sum();
            let q: i128 = t.trades.iter().map(|&(_, _, q)| i128::from(q)).sum();
            if (pq, q) != (t.pq, t.q) {
                return Err(format!(
                    "sym {i} tape sums {:?} != {:?}",
                    (t.pq, t.q),
                    (pq, q)
                ));
            }
            if t.trades
                .front()
                .is_some_and(|f| f.0 < self.clock - VWAP_WINDOW_MS)
            {
                return Err(format!("sym {i} tape holds a trade older than the window"));
            }
        }
        let mut held: HashMap<AccountId, Cents> = HashMap::new();
        let mut pos_held: HashMap<(AccountId, u16), Qty> = HashMap::new();
        let mut pledged: HashMap<(AccountId, u16), Qty> = HashMap::new();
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
                Side::Sell => {
                    *pos_held.entry((o.account, o.symbol.0)).or_default() +=
                        o.remaining - o.short_left;
                    *held.entry(o.account).or_default() += o.margin_reserved;
                    if o.short_left < 0 || o.short_left > o.remaining || o.margin_reserved < 0 {
                        return Err(format!("sell {} short_left {}", o.id, o.short_left));
                    }
                }
            }
            if o.side == Side::Buy {
                *pledged.entry((o.account, o.symbol.0)).or_default() += o.cover_left;
            }
            if !self.accounts[&o.account].open_orders.contains(&o.id) {
                return Err(format!("order {} missing from account", o.id));
            }
        }
        for (id, a) in &self.accounts {
            if a.cash < 0 || a.reserved < 0 || a.margin < 0 || a.reserved + a.margin > a.cash {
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
            if a.positions.iter().map(|p| p.locked).sum::<Cents>() != a.margin {
                return Err(format!("account {id} margin {} != sum of locked", a.margin));
            }
            if a.is_bot && a.has_short() {
                return Err(format!("bot account {id} is short"));
            }
            for (s, p) in a.positions.iter().enumerate() {
                if p.reserved < 0
                    || p.reserved > p.qty.max(0)
                    || p.locked < 0
                    || (p.qty >= 0 && p.locked != 0)
                {
                    return Err(format!(
                        "account {id} sym {s} qty {} reserved {}",
                        p.qty, p.reserved
                    ));
                }
                if pos_held.get(&(*id, s as u16)).copied().unwrap_or(0) != p.reserved {
                    return Err(format!("account {id} sym {s} reserved != sell orders"));
                }
                if pledged.get(&(*id, s as u16)).copied().unwrap_or(0) != p.cover_pending {
                    return Err(format!("account {id} sym {s} cover_pending != buy pledges"));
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
