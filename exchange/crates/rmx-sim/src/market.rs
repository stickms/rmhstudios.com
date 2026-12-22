//! The deterministic, IO-free market driver: one `rmx-core` engine, the hidden value
//! [`Simulator`], and every agent, stepped together on the simulator's 250 ms clock. Member orders
//! come in through the same [`Venue`]; firm stats come out for the server to persist and publish.

use std::collections::{HashMap, VecDeque};

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rmx_core::{
    AccountId, Cents, Depth, Engine, Event, FeeSchedule, NewOrder, OrderId, Price, Qty, Reject,
    Seq, Side, SymbolId, Ts, Venue,
};
use serde::{Deserialize, Serialize};

use crate::agents::background::{
    mid, Momentum, Retail, ValueTrader, SMALL_CASH, SMALL_INVENTORY_USD,
};
use crate::agents::feed::ValueFeed;
use crate::agents::firm::{
    quoted, Firm, FirmId, FirmStatus, DAILY_LOSS_LIMIT, FIRM_START_CASH, STOP_EQUITY_FRACTION,
};
use crate::agents::{notional, qty_for};
use crate::instruments::{Sector, INSTRUMENTS};
use crate::news::NewsItem;
use crate::sim::{Simulator, STEP_MS};

/// Default background flow level (see [`Market::set_flow_mult`]): about 3.6x the firm volume of level 1.
pub const DEFAULT_FLOW_MULT: f64 = 4.0;

/// Bot account ids live at and above this (members are below).
pub const BOT_ACCOUNT_BASE: AccountId = 9_000_000_000;
const RETAIL_ACCOUNT: AccountId = BOT_ACCOUNT_BASE + 100;
const VALUE_ACCOUNT_BASE: AccountId = BOT_ACCOUNT_BASE + 1_000;
const MOMENTUM_ACCOUNT_BASE: AccountId = BOT_ACCOUNT_BASE + 2_000;
/// Value and momentum traders per instrument.
const PER_INSTRUMENT: usize = 2;
/// Seconds of public mid history kept (1 sample/s).
const MID_HISTORY_S: usize = 600;
const MARKOUT_MS: Ts = 5_000;
const STEPS_PER_MIN: u64 = 240;
/// Firms price a headline at this share of the mean jump size for its scope (the rest drifts in).
const HEADLINE_PRIOR: f64 = 0.65;

/// Per-firm stats. Money in cents. P&L is marked at the public mid (else last trade).
#[derive(Clone, Debug, PartialEq)]
pub struct FirmStats {
    pub firm: FirmId,
    pub name: &'static str,
    pub account: AccountId,
    pub instruments: Vec<&'static str>,
    pub status: FirmStatus,
    pub cash: Cents,
    /// Never publish: it leaks the firm's view of value.
    pub positions: Vec<(&'static str, Qty)>,
    pub start_equity: Cents,
    pub equity: Cents,
    /// `equity - start_equity` = realised + unrealised (average cost; fees in realised).
    pub pnl: Cents,
    pub realised_pnl: Cents,
    pub unrealised_pnl: Cents,
    /// Equity minus what the untouched endowment would be worth now: the trading P&L, without the
    /// market's move on the starting inventory.
    pub pnl_vs_hold: Cents,
    /// `pnl` since the start of the current trading day (New York midnight).
    pub day_pnl: Cents,
    pub fees: Cents,
    /// Notional traded, both sides counted for the firm.
    pub volume: Cents,
    pub fills: u64,
    /// Share of all traded notional this firm was on one side of.
    pub market_share: f64,
    /// Time-average of the firm's own top-of-quote spread while two-sided, bp.
    pub avg_spread_bp: f64,
    /// Notional-weighted 5 s markout of the firm's fills, bp (positive = fills were good).
    pub markout_5s_bp: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Book {
    start_qty: Vec<Qty>,
    pos: Vec<Qty>,
    avg_cost: Vec<f64>,
    realised: f64,
    fees: Cents,
    volume: f64,
    fills: u64,
    markout: f64,
    markout_notional: f64,
    spread_sum: f64,
    spread_n: u64,
    start_equity: f64,
    day_start_equity: f64,
    day_start_vs_hold: f64,
}

/// The firm accounting a restart must not lose (the server snapshots it): every firm's books, all traded
/// notional and the public marks, all season-to-date. The agents themselves restart fresh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FirmAccounts {
    books: Vec<Book>,
    total_volume: f64,
    marks: Vec<f64>,
    day_end: Ts,
}

struct PendingMarkout {
    due: Ts,
    firm: usize,
    sym: usize,
    sign: f64,
    price: Price,
    qty: Qty,
}

pub struct Market {
    engine: Engine,
    sim: Simulator,
    feed: ValueFeed,
    rng: ChaCha8Rng,
    firms: Vec<Firm>,
    books: Vec<Book>,
    retail: Retail,
    value: Vec<ValueTrader>,
    momentum: Vec<Momentum>,
    ts: Ts,
    step: u64,
    carry: Ts,
    marks: Vec<f64>,
    last_trade: Vec<Option<Price>>,
    mid_hist: Vec<VecDeque<f64>>,
    markouts: VecDeque<PendingMarkout>,
    total_volume: f64,
    firm_of: HashMap<AccountId, usize>,
    fees_paid: HashMap<AccountId, Cents>,
    events: Vec<(Seq, Event)>,
    record_events: bool,
    news: Vec<NewsItem>,
    day_end: Ts,
    /// Last step's public headlines as (instrument, expected signed log move) for the firms.
    headlines: Vec<(usize, f64)>,
    /// Test probe: (newest feed value agents could read, the simulator's current value) per step.
    #[cfg(test)]
    pub(crate) probe: Vec<(f64, f64)>,
}

impl Market {
    /// A new season at `start_ts` (unix ms): engine, value model and every agent, all derived from
    /// `season_seed`.
    #[allow(clippy::needless_range_loop)]
    pub fn new(season_seed: u64, start_ts: Ts) -> Self {
        let sim = Simulator::new(season_seed, start_ts);
        let mut rng = ChaCha8Rng::seed_from_u64(season_seed ^ 0xA6E7_5EED_0000_0001);
        let opening = sim.opening_values();
        let idio: Vec<f64> = (0..INSTRUMENTS.len())
            .map(|i| sim.idio_daily_vol(i))
            .collect();
        let leaders: Vec<Option<usize>> = (0..INSTRUMENTS.len())
            .map(|i| {
                let sector = INSTRUMENTS[i].sector;
                if sector == Sector::Crypto || sim.is_leader(i) {
                    return None;
                }
                (0..INSTRUMENTS.len())
                    .find(|&j| INSTRUMENTS[j].sector == sector && sim.is_leader(j))
            })
            .collect();
        let mut engine = Engine::new(FeeSchedule::default(), start_ts);
        // News incorporation time constant for this season: seconds to a minute.
        let tau_s = rng.random_range(10.0..60.0);

        let mut firms = Vec::new();
        let mut books = Vec::new();
        let mut firm_of = HashMap::new();
        for (k, id) in FirmId::ALL.into_iter().enumerate() {
            let account = BOT_ACCOUNT_BASE + 1 + k as AccountId;
            let syms = quoted(id, &idio);
            engine.open_account(account, FIRM_START_CASH, true);
            let firm = Firm::new(
                id,
                account,
                &syms,
                &opening,
                &leaders,
                tau_s,
                ChaCha8Rng::seed_from_u64(rng.random()),
            );
            let mut book = Book {
                start_qty: vec![0; INSTRUMENTS.len()],
                pos: vec![0; INSTRUMENTS.len()],
                avg_cost: opening.iter().map(|v| v * 100.0).collect(),
                ..Book::default()
            };
            let mut equity = FIRM_START_CASH as f64;
            for s in &firm.slots {
                engine
                    .set_position(account, SymbolId(s.sym as u16), s.target)
                    .unwrap();
                book.start_qty[s.sym] = s.target;
                book.pos[s.sym] = s.target;
                equity += notional((opening[s.sym] * 100.0).round() as Price, s.target, s.sym);
            }
            book.start_equity = equity;
            book.day_start_equity = equity;
            firm_of.insert(account, k);
            firms.push(firm);
            books.push(book);
        }

        let marks: Vec<f64> = opening.iter().map(|v| v * 100.0).collect();
        let retail = Retail::new(RETAIL_ACCOUNT, &mut rng);
        engine.open_account(RETAIL_ACCOUNT, 0, true);
        retail.top_up(&mut engine, &opening);
        let mut value = Vec::new();
        let mut momentum = Vec::new();
        for sym in 0..INSTRUMENTS.len() {
            for j in 0..PER_INSTRUMENT {
                let n = (sym * PER_INSTRUMENT + j) as AccountId;
                let start = qty_for(SMALL_INVENTORY_USD, opening[sym], sym);
                let v = VALUE_ACCOUNT_BASE + n;
                engine.open_account(v, SMALL_CASH, true);
                engine.set_position(v, SymbolId(sym as u16), start).unwrap();
                value.push(ValueTrader::new(v, sym, opening[sym], &mut rng));
                let m = MOMENTUM_ACCOUNT_BASE + n;
                engine.open_account(m, SMALL_CASH, true);
                engine.set_position(m, SymbolId(sym as u16), start).unwrap();
                momentum.push(Momentum::new(m, sym, opening[sym], &mut rng));
            }
        }
        engine.drain_events();
        let day_end = engine.next_change(SymbolId((INSTRUMENTS.len() - 1) as u16));

        let mut m = Market {
            feed: ValueFeed::new(&opening),
            engine,
            sim,
            rng,
            firms,
            books,
            retail,
            value,
            momentum,
            ts: start_ts,
            step: 0,
            carry: 0,
            marks,
            last_trade: vec![None; INSTRUMENTS.len()],
            mid_hist: vec![VecDeque::with_capacity(MID_HISTORY_S + 1); INSTRUMENTS.len()],
            markouts: VecDeque::new(),
            total_volume: 0.0,
            firm_of,
            fees_paid: HashMap::new(),
            events: Vec::new(),
            record_events: false,
            news: Vec::new(),
            day_end,
            headlines: Vec::new(),
            #[cfg(test)]
            probe: Vec::new(),
        };
        m.set_flow_mult(DEFAULT_FLOW_MULT);
        m
    }

    /// The season's market after a restart at `now`: the value model is stepped silently from
    /// `season_start` to `now`, so it continues the season's path and never re-publishes headlines
    /// it already published. Agents start fresh, seeing the current values.
    pub fn resume(season_seed: u64, season_start: Ts, now: Ts) -> Self {
        let mut m = Market::new(season_seed, season_start);
        if let Some(out) = m.sim.fast_forward(now) {
            m.feed = ValueFeed::new(&out.values);
            m.ts = out.ts;
            m.day_end = rmx_core::session::next_change(rmx_core::Kind::Crypto, out.ts).0;
        }
        m
    }

    /// Background flow level, clamped to 0.5-10: retail arrivals and sizes and firm quote sizes scale
    /// with its square root.
    /// 1 is the original calibration's level; [`DEFAULT_FLOW_MULT`] is the tuned default.
    pub fn set_flow_mult(&mut self, mult: f64) {
        self.retail.set_mult(mult);
        let m = self.retail.mult();
        for f in &mut self.firms {
            // Notional scales with the flow level, half as arrivals and half as size.
            f.size_mult = m.sqrt();
        }
    }

    /// Keep engine events for [`Venue::drain_events`] (the server does; a headless run need not).
    pub fn set_record_events(&mut self, on: bool) {
        self.record_events = on;
    }

    /// Advances simulated time by `dt` ms, one 250 ms step at a time (a remainder carries over).
    pub fn advance(&mut self, dt: Ts) {
        self.carry += dt.max(0);
        while self.carry >= STEP_MS {
            self.carry -= STEP_MS;
            self.step_once();
        }
    }

    /// Unix ms of the last step.
    pub fn now(&self) -> Ts {
        self.ts
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// For account setup (members' accounts, restores). Orders should go through [`Venue`].
    pub fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// News published since the last call.
    pub fn drain_news(&mut self) -> Vec<NewsItem> {
        std::mem::take(&mut self.news)
    }

    /// Last traded price per symbol, cents.
    pub fn last_trade(&self, sym: SymbolId) -> Option<Price> {
        self.last_trade[sym.0 as usize]
    }

    /// Public mark per symbol, cents: mid if two-sided, else last trade, else the previous mark.
    pub fn mark(&self, sym: SymbolId) -> f64 {
        self.marks[sym.0 as usize]
    }

    /// Fees an account has paid on fills seen by this market, cents.
    pub fn fees_paid(&self, account: AccountId) -> Cents {
        self.fees_paid.get(&account).copied().unwrap_or(0)
    }

    pub fn is_bot(&self, account: AccountId) -> bool {
        account >= BOT_ACCOUNT_BASE
    }

    /// Each sector's hidden leader. Debug / calibration only: it is a hidden season parameter.
    #[cfg(feature = "debug-params")]
    pub fn debug_leaders(&self) -> Vec<usize> {
        (0..INSTRUMENTS.len())
            .filter(|&i| INSTRUMENTS[i].sector != Sector::Crypto && self.sim.is_leader(i))
            .collect()
    }

    /// The season's firm accounting, for [`Market::restore_accounts`] after a restart.
    pub fn accounts(&self) -> FirmAccounts {
        FirmAccounts {
            books: self.books.clone(),
            total_volume: self.total_volume,
            marks: self.marks.clone(),
            day_end: self.day_end,
        }
    }

    /// Puts back the accounting [`Market::accounts`] saved (same season), then books `replayed`: the engine
    /// events recovery re-ran after it was saved. If a trading day ended since, today starts from now.
    /// Returns false (and changes nothing) when `a` does not fit this market's firms and instruments.
    pub fn restore_accounts(&mut self, a: FirmAccounts, replayed: &[(Seq, Event)]) -> bool {
        let n = INSTRUMENTS.len();
        let fits = |b: &Book| b.start_qty.len() == n && b.pos.len() == n && b.avg_cost.len() == n;
        if a.books.len() != self.books.len() || a.marks.len() != n || !a.books.iter().all(fits) {
            return false;
        }
        self.books = a.books;
        self.total_volume = a.total_volume;
        self.marks = a.marks;
        // shortcut: markouts still pending at the save are dropped (they only feed the firms' toxicity
        // estimate and the unpublished 5 s markout); persist the queue if that ever gets published.
        self.account(replayed);
        if a.day_end <= self.ts {
            self.start_day();
        }
        true
    }

    pub fn firm_stats(&self) -> Vec<FirmStats> {
        self.firms
            .iter()
            .zip(&self.books)
            .map(|(f, b)| {
                let a = self.engine.account(f.account).expect("firm account");
                let mut equity = a.cash as f64;
                let mut hold = FIRM_START_CASH as f64;
                let mut unreal = 0.0;
                let mut positions = Vec::new();
                for s in &f.slots {
                    let q = a.position(SymbolId(s.sym as u16)).qty;
                    let m = self.marks[s.sym];
                    equity += notional(1, q, s.sym) * m;
                    hold += notional(1, b.start_qty[s.sym], s.sym) * m;
                    unreal += notional(1, b.pos[s.sym], s.sym) * (m - b.avg_cost[s.sym]);
                    positions.push((INSTRUMENTS[s.sym].symbol, q));
                }
                FirmStats {
                    firm: f.id,
                    name: f.id.name(),
                    account: f.account,
                    instruments: f.slots.iter().map(|s| INSTRUMENTS[s.sym].symbol).collect(),
                    status: f.status,
                    cash: a.cash,
                    positions,
                    start_equity: b.start_equity.round() as Cents,
                    equity: equity.round() as Cents,
                    pnl: (equity - b.start_equity).round() as Cents,
                    realised_pnl: b.realised.round() as Cents,
                    unrealised_pnl: unreal.round() as Cents,
                    pnl_vs_hold: (equity - hold).round() as Cents,
                    day_pnl: (equity - b.day_start_equity).round() as Cents,
                    fees: b.fees,
                    volume: b.volume.round() as Cents,
                    fills: b.fills,
                    market_share: if self.total_volume > 0.0 {
                        b.volume / self.total_volume
                    } else {
                        0.0
                    },
                    avg_spread_bp: if b.spread_n > 0 {
                        b.spread_sum / b.spread_n as f64
                    } else {
                        0.0
                    },
                    markout_5s_bp: if b.markout_notional > 0.0 {
                        b.markout / b.markout_notional * 1e4
                    } else {
                        0.0
                    },
                }
            })
            .collect()
    }

    fn step_once(&mut self) {
        let out = self.sim.step();
        self.step += 1;
        self.ts = out.ts;
        let (n, ts) = (self.step, self.ts);
        self.engine.advance(ts);
        self.pump();

        if ts >= self.day_end {
            self.new_day();
        }
        self.settle_markouts();

        #[cfg(test)]
        self.probe.push((self.feed.lagged(0, 0), out.values[0]));
        // Agents act on the feed as of the previous step; this step's values go in afterwards.
        let touch = self.member_touch();
        for f in &mut self.firms {
            f.step(&mut self.engine, &self.feed, &self.headlines, &touch, n, ts);
        }
        self.pump();
        self.retail.step(&mut self.engine, &mut self.rng, n, ts);
        for v in &mut self.value {
            v.step(&mut self.engine, &self.feed, &mut self.rng, n, ts);
        }
        for m in &mut self.momentum {
            m.step(
                &mut self.engine,
                &self.mid_hist[m.sym],
                &mut self.rng,
                n,
                ts,
            );
        }
        self.pump();
        self.feed.push(&out.values);
        self.headlines.clear();
        for item in &out.news {
            // Macro blurbs move nothing.
            if item.minor && item.symbols.len() > 1 {
                continue;
            }
            for sym in &item.symbols {
                let i = INSTRUMENTS
                    .iter()
                    .position(|x| x.symbol == *sym)
                    .expect("listed");
                let e = HEADLINE_PRIOR
                    * if item.minor {
                        self.sim.mean_minor(i, item.up)
                    } else {
                        self.sim.mean_jump(i, item.symbols.len(), item.up)
                    };
                self.headlines.push((i, e));
                self.retail
                    .on_headline(&mut self.rng, n, i, item.up, item.minor);
            }
        }
        self.news.extend(out.news);

        for sym in 0..INSTRUMENTS.len() {
            if let Some(m) = mid(&self.engine, sym) {
                self.marks[sym] = m * 100.0;
            }
        }
        if n % 4 == 0 {
            for (sym, h) in self.mid_hist.iter_mut().enumerate() {
                if h.len() == MID_HISTORY_S {
                    h.pop_front();
                }
                h.push_back(self.marks[sym] / 100.0);
            }
            for (f, b) in self.firms.iter().zip(&mut self.books) {
                for s in &f.slots {
                    if let Some(sp) = s.spread_bp {
                        b.spread_sum += sp;
                        b.spread_n += 1;
                    }
                }
            }
        }
        if n % STEPS_PER_MIN == 0 {
            self.risk_checks();
        }
    }

    /// Per instrument, member (non-bot) quantity resting at the best (bid, ask). Background agents
    /// never rest orders, so anything at the touch beyond the firms' own quantity is a member's.
    fn member_touch(&self) -> Vec<[Qty; 2]> {
        let mut firm_qty = vec![[0 as Qty; 2]; INSTRUMENTS.len()];
        let tops: Vec<_> = (0..INSTRUMENTS.len())
            .map(|sym| self.engine.top(SymbolId(sym as u16)))
            .collect();
        for f in &self.firms {
            for s in &f.slots {
                for &(id, side, price) in s.orders() {
                    let i = usize::from(side == Side::Sell);
                    let top = if i == 0 { tops[s.sym].0 } else { tops[s.sym].1 };
                    if top.is_some_and(|t| t.0 == price) {
                        if let Some(o) = self.engine.order(id) {
                            firm_qty[s.sym][i] += o.remaining;
                        }
                    }
                }
            }
        }
        tops.iter()
            .zip(&firm_qty)
            .map(|(&(b, a), fq)| [b.map_or(0, |b| b.1 - fq[0]), a.map_or(0, |a| a.1 - fq[1])])
            .collect()
    }

    /// Drains engine events: firm accounting, markouts, fees, last trades.
    fn pump(&mut self) {
        let events = self.engine.drain_events();
        self.account(&events);
        if self.record_events {
            self.events.extend(events);
        }
    }

    /// Books trades: firm accounting, markouts, fees, last trades.
    fn account(&mut self, events: &[(Seq, Event)]) {
        for (_, e) in events {
            let Event::Trade {
                symbol,
                price,
                qty,
                aggressor,
                maker_account,
                maker_fee,
                taker_account,
                taker_fee,
                ts,
                ..
            } = *e
            else {
                continue;
            };
            let sym = symbol.0 as usize;
            self.last_trade[sym] = Some(price);
            let value = notional(price, qty, sym);
            self.total_volume += value;
            *self.fees_paid.entry(maker_account).or_default() += maker_fee;
            *self.fees_paid.entry(taker_account).or_default() += taker_fee;
            for (account, side, fee) in [
                (maker_account, aggressor.opposite(), maker_fee),
                (taker_account, aggressor, taker_fee),
            ] {
                let Some(&k) = self.firm_of.get(&account) else {
                    continue;
                };
                let b = &mut self.books[k];
                b.volume += value;
                b.fills += 1;
                b.fees += fee;
                b.realised -= fee as f64;
                let units = notional(1, qty, sym);
                match side {
                    Side::Buy => {
                        let p0 = notional(1, b.pos[sym], sym);
                        b.avg_cost[sym] =
                            (b.avg_cost[sym] * p0 + price as f64 * units) / (p0 + units);
                        b.pos[sym] += qty;
                    }
                    Side::Sell => {
                        b.realised += (price as f64 - b.avg_cost[sym]) * units;
                        b.pos[sym] -= qty;
                    }
                }
                self.markouts.push_back(PendingMarkout {
                    due: ts + MARKOUT_MS,
                    firm: k,
                    sym,
                    sign: if side == Side::Buy { 1.0 } else { -1.0 },
                    price,
                    qty,
                });
            }
        }
    }

    fn settle_markouts(&mut self) {
        while self.markouts.front().is_some_and(|m| m.due <= self.ts) {
            let m = self.markouts.pop_front().unwrap();
            let mark = self.marks[m.sym];
            let units = notional(1, m.qty, m.sym);
            let b = &mut self.books[m.firm];
            b.markout += m.sign * (mark - m.price as f64) * units;
            b.markout_notional += m.price as f64 * units;
            self.firms[m.firm].on_markout(m.sym, m.sign * (mark / m.price as f64 - 1.0));
        }
    }

    fn equity_and_hold(&self, k: usize) -> (f64, f64) {
        let f = &self.firms[k];
        let b = &self.books[k];
        let a = self.engine.account(f.account).expect("firm account");
        let mut equity = a.cash as f64;
        let mut hold = FIRM_START_CASH as f64;
        for s in &f.slots {
            let m = self.marks[s.sym];
            equity += notional(1, a.position(SymbolId(s.sym as u16)).qty, s.sym) * m;
            hold += notional(1, b.start_qty[s.sym], s.sym) * m;
        }
        (equity, hold)
    }

    fn risk_checks(&mut self) {
        for k in 0..self.firms.len() {
            if self.firms[k].status == FirmStatus::Stopped {
                continue;
            }
            let (equity, hold) = self.equity_and_hold(k);
            let b = &self.books[k];
            if equity < STOP_EQUITY_FRACTION * b.start_equity {
                self.firms[k].stop(&mut self.engine, self.ts);
            } else if (equity - hold) - b.day_start_vs_hold < -(DAILY_LOSS_LIMIT as f64) {
                self.firms[k].status = FirmStatus::DailyLimited;
            }
        }
        self.pump();
    }

    fn new_day(&mut self) {
        self.day_end = self
            .engine
            .next_change(SymbolId((INSTRUMENTS.len() - 1) as u16));
        let marks: Vec<f64> = self.marks.iter().map(|m| m / 100.0).collect();
        self.retail.top_up(&mut self.engine, &marks);
        self.start_day();
        for f in &mut self.firms {
            if f.status == FirmStatus::DailyLimited {
                f.status = FirmStatus::Active;
            }
        }
        self.pump();
    }

    /// Today's P&L and loss limit count from the firms' equity now.
    fn start_day(&mut self) {
        for k in 0..self.firms.len() {
            let (equity, hold) = self.equity_and_hold(k);
            let b = &mut self.books[k];
            b.day_start_equity = equity;
            b.day_start_vs_hold = equity - hold;
        }
    }
}

/// Member orders go through the same engine the agents use.
impl Venue for Market {
    fn submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject> {
        let r = self.engine.submit(o, now.max(self.ts));
        self.pump();
        r
    }

    fn cancel(&mut self, account: AccountId, id: OrderId, now: Ts) -> Result<(), Reject> {
        let r = self.engine.cancel(account, id, now.max(self.ts));
        self.pump();
        r
    }

    fn cancel_all(&mut self, account: AccountId, symbol: Option<SymbolId>, now: Ts) {
        self.engine.cancel_all(account, symbol, now.max(self.ts));
        self.pump();
    }

    fn top(&self, symbol: SymbolId) -> (Option<(Price, Qty)>, Option<(Price, Qty)>) {
        self.engine.top(symbol)
    }

    fn depth(&self, symbol: SymbolId, levels: usize) -> Depth {
        self.engine.depth(symbol, levels)
    }

    /// Engine events since the last call (only while [`Market::set_record_events`] is on).
    fn drain_events(&mut self) -> Vec<(Seq, Event)> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod tests {
    use super::*;
    use crate::agents::firm::quoted;

    /// Monday 2026-12-07 09:30 New York.
    const OPEN: Ts = 1_796_619_600_000 + (9 * 60 + 30) * 60_000;

    fn bot_accounts(m: &Market) -> Vec<AccountId> {
        let mut v: Vec<AccountId> = m.firms.iter().map(|f| f.account).collect();
        v.push(RETAIL_ACCOUNT);
        v.extend(m.value.iter().map(|a| a.account));
        v.extend(m.momentum.iter().map(|a| a.account));
        v
    }

    #[test]
    fn agents_only_see_the_value_a_step_late() {
        let mut m = Market::new(7, OPEN);
        let mut prev = None;
        for _ in 0..400 {
            m.advance(STEP_MS);
            let &(seen, current) = m.probe.last().unwrap();
            assert_ne!(seen, current, "agents saw the current value");
            if let Some(p) = prev {
                assert_eq!(seen, p, "newest readable value is the previous step's");
            }
            prev = Some(current);
        }
    }

    #[test]
    fn every_instrument_is_quoted_by_three_firms_and_starts_above_one_dollar() {
        let m = Market::new(3, OPEN);
        let idio: Vec<f64> = (0..INSTRUMENTS.len())
            .map(|i| m.sim.idio_daily_vol(i))
            .collect();
        for sym in 0..INSTRUMENTS.len() {
            let n = FirmId::ALL
                .iter()
                .filter(|&&f| quoted(f, &idio).contains(&sym))
                .count();
            assert!(n >= 3, "{} quoted by {n}", INSTRUMENTS[sym].symbol);
        }
        assert_eq!(quoted(FirmId::Optiverse, &idio).len(), 9);
        for (i, v) in m.sim.opening_values().iter().enumerate() {
            assert!(*v >= 1.0, "{} opens at {v}", INSTRUMENTS[i].symbol);
            assert_eq!(INSTRUMENTS[i].symbol, rmx_core::INSTRUMENTS[i].symbol);
        }
    }

    #[test]
    fn bot_accounts_never_go_negative_and_books_stay_alive() {
        let mut m = Market::new(11, OPEN);
        let bots = bot_accounts(&m);
        for minute in 0..30 {
            m.advance(60_000);
            m.engine.check_invariants().unwrap();
            for &id in &bots {
                let a = m.engine.account(id).unwrap();
                assert!(
                    a.cash >= 0 && a.reserved >= 0 && a.reserved <= a.cash,
                    "cash of {id}"
                );
                assert!(
                    a.positions
                        .iter()
                        .all(|p| p.qty >= 0 && p.reserved <= p.qty),
                    "position of {id}"
                );
            }
            if minute > 0 {
                for sym in 0..INSTRUMENTS.len() {
                    let (b, a) = m.top(SymbolId(sym as u16));
                    assert!(
                        b.is_some() && a.is_some(),
                        "{} one-sided",
                        INSTRUMENTS[sym].symbol
                    );
                }
            }
        }
        let stats = m.firm_stats();
        assert!(
            stats.iter().all(|f| f.volume > 0 && f.fees == 0),
            "{stats:?}"
        );
    }

    #[test]
    fn a_firm_below_twenty_percent_equity_stops_quoting() {
        let mut m = Market::new(5, OPEN);
        m.advance(10_000);
        let k = 1;
        let acct = m.firms[k].account;
        m.engine.cancel_all(acct, None, m.ts);
        for s in 0..INSTRUMENTS.len() {
            m.engine.set_position(acct, SymbolId(s as u16), 0).unwrap();
        }
        m.engine.set_cash(acct, 1_000_000).unwrap();
        m.advance(70_000);
        assert_eq!(m.firms[k].status, FirmStatus::Stopped);
        assert_eq!(m.engine.account(acct).unwrap().open_orders().count(), 0);
        m.advance(60_000);
        assert_eq!(m.engine.account(acct).unwrap().open_orders().count(), 0);
    }

    #[test]
    fn daily_loss_limit_doubles_spread_until_the_next_day() {
        // Jade Street: fixed 5 bp half-spread, no volatility or toxicity scaling.
        let mut m = Market::new(5, OPEN);
        m.advance(60_000);
        let before = m.firms[2].slots[0].spread_bp.unwrap();
        // Pretend the day started far richer than now: today's loss is beyond the limit.
        m.books[2].day_start_vs_hold = 1e15;
        m.advance(60_000);
        assert_eq!(m.firms[2].status, FirmStatus::DailyLimited);
        m.advance(2_000); // its next requote
        let after = m.firms[2].slots[0].spread_bp.unwrap();
        assert!(after > 1.6 * before, "spread {before} -> {after}");
        m.new_day();
        assert_eq!(m.firms[2].status, FirmStatus::Active);
    }

    #[test]
    fn firms_step_inside_a_member_at_the_touch_but_keep_a_spread() {
        let mut m = Market::new(5, OPEN);
        m.advance(30 * 60_000);
        let member: AccountId = 9_000_001;
        m.engine.open_account(member, 1_000_000_000, false);
        let mut improved = 0;
        for sym in 0..20 {
            let id = SymbolId(sym as u16);
            let (Some((b, _)), Some(_)) = m.top(id) else {
                continue;
            };
            let o = NewOrder {
                account: member,
                symbol: id,
                side: Side::Buy,
                ty: rmx_core::OrderType::Limit { price: b },
                qty: 1,
                tif: rmx_core::TimeInForce::Gtc,
                post_only: true,
                client_order_id: None,
            };
            let ts = m.ts;
            m.engine.submit(o, ts).unwrap();
            m.advance(STEP_MS);
            let (Some((b2, _)), Some((a2, _))) = m.top(id) else {
                panic!("one-sided")
            };
            assert!(b2 < a2, "{} crossed or locked", INSTRUMENTS[sym].symbol);
            if b2 > b && m.top(id).0.unwrap().1 > 0 {
                improved += 1;
            }
            m.engine.cancel_all(member, Some(id), m.ts);
        }
        assert!(
            improved >= 3,
            "firms improved on only {improved} of 20 names"
        );
    }

    /// Member market buys on the first `n` instruments: trades against the firms.
    fn member_buys(m: &mut Market, n: usize) {
        let member: AccountId = 9_000_001;
        m.engine.open_account(member, 1_000_000_000, false);
        for sym in 0..n {
            let o = NewOrder {
                account: member,
                symbol: SymbolId(sym as u16),
                side: Side::Buy,
                ty: rmx_core::OrderType::Market,
                qty: 1,
                tif: rmx_core::TimeInForce::Ioc,
                post_only: false,
                client_order_id: None,
            };
            let ts = m.ts;
            let _ = m.submit(o, ts);
        }
    }

    /// A restart: the saved accounting (through a JSON round trip, as the server snapshots it) plus the
    /// trades replayed after the save give the same firm stats as the market that never stopped.
    #[test]
    fn restored_accounts_plus_replayed_trades_match_an_uninterrupted_run() {
        let mut live = Market::new(9, OPEN);
        live.set_record_events(true);
        live.advance(20 * 60_000);
        let _ = live.drain_events();
        let saved = serde_json::to_string(&live.accounts()).unwrap();
        // After the save only the journal sees these.
        member_buys(&mut live, 12);
        let replayed = live.drain_events();
        assert!(
            replayed
                .iter()
                .any(|(_, e)| matches!(e, Event::Trade { .. })),
            "the tail trades"
        );
        let want = live.firm_stats();

        let mut back = Market::resume(9, OPEN, live.ts);
        std::mem::swap(&mut back.engine, &mut live.engine);
        let fresh = back.firm_stats();
        assert_ne!(
            fresh.iter().map(|f| f.pnl).collect::<Vec<_>>(),
            want.iter().map(|f| f.pnl).collect::<Vec<_>>(),
            "without the saved books the season P&L restarts"
        );
        assert!(back.restore_accounts(serde_json::from_str(&saved).unwrap(), &replayed));
        let got = back.firm_stats();
        assert_eq!(got, want);
        assert!(got.iter().all(|f| f.volume > 0), "{got:?}");
        assert!(got.iter().any(|f| f.avg_spread_bp > 0.0));
    }

    #[test]
    fn saved_accounts_from_another_market_shape_are_refused() {
        let mut m = Market::new(9, OPEN);
        let mut a = m.accounts();
        a.marks.pop();
        assert!(!m.restore_accounts(a, &[]));
        let mut a = m.accounts();
        a.books.pop();
        assert!(!m.restore_accounts(a, &[]));
    }

    #[test]
    fn a_restore_after_the_day_ended_starts_today_from_now() {
        let mut live = Market::new(9, OPEN);
        live.advance(10 * 60_000);
        let saved = live.accounts();
        // Restart after the day's end: today's P&L counts from the restart.
        let later = saved.day_end + 60_000;
        let mut back = Market::resume(9, OPEN, later);
        std::mem::swap(&mut back.engine, &mut live.engine);
        assert!(back.restore_accounts(saved, &[]));
        assert!(back.firm_stats().iter().all(|f| f.day_pnl == 0));
        assert!(back.firm_stats().iter().any(|f| f.pnl != 0));
    }

    #[test]
    fn same_seed_same_market() {
        let run = || {
            let mut m = Market::new(42, OPEN);
            m.advance(120_000);
            m.firm_stats()
        };
        assert_eq!(run(), run());
    }
}
