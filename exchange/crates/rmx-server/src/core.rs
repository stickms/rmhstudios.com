//! The engine actor: one thread owns the exchange, the derived state, the driver and the stream
//! subscriptions. Everything else sends it closures ([`Actor::call`]) and awaits the reply, so all
//! engine access is serialized and every command's events are journaled, persisted and published in
//! order before the next command runs.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use rmx_core::{
    AccountId, Cents, Engine, Event, FeeSchedule, Kind, Seq, Side, SymbolId, Ts, Venue, INSTRUMENTS,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{mpsc as tmpsc, oneshot};

use crate::driver::{Drained, MarketDriver};
use crate::exchange::{Cmd, Exchange};
use crate::fmt::{cents, dec};
use crate::state::{DbOp, MarketState, OrderMeta, Out};

pub const START_CASH: Cents = 10_000_000; // 100,000.00 RMHUSD
pub const TICK_MS: u64 = 250;
/// Book batch window (spec "Feed pacing").
pub const PACE_MS: u64 = 50;
const TICKER_MS: u64 = 250;
const CANDLE_MS: u64 = 250;
/// Archive depth rows (spec "Research archive").
const DEPTH_MS: u64 = 1_000;
const SNAPSHOT_EVERY_MS: Ts = 60_000;
const FIRM_SAMPLE_EVERY_MS: Ts = 60_000;
pub const FIRM_DELAY_MS: Ts = 15 * 60_000;

pub fn now_ms() -> Ts {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after 1970")
        .as_millis() as Ts;
    #[cfg(feature = "clock-offset")]
    {
        static OFFSET: std::sync::OnceLock<Ts> = std::sync::OnceLock::new();
        t + *OFFSET.get_or_init(|| {
            std::env::var("RMX_CLOCK_OFFSET_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        })
    }
    #[cfg(not(feature = "clock-offset"))]
    t
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Season {
    pub id: i64,
    pub seed: u64,
    pub starts_at: Ts,
    pub ends_at: Ts,
}

impl Season {
    pub fn json(&self) -> Value {
        json!({ "id": self.id.to_string(), "startsAt": self.starts_at, "endsAt": self.ends_at })
    }
}

// ─── Stream fan-out ──────────────────────────────────────────────────────

pub type ConnId = u64;

/// One WebSocket connection's bounded outbox. When it is full the connection is dropped.
#[derive(Clone)]
pub struct ConnTx {
    pub tx: tmpsc::Sender<Arc<str>>,
    /// Set to true when the server drops the connection as a slow consumer (seen by reader and writer).
    pub kill: Arc<tokio::sync::watch::Sender<bool>>,
}

#[derive(Default)]
pub struct Hub {
    subs: HashMap<String, HashMap<ConnId, ConnTx>>,
    conns: HashMap<ConnId, HashSet<String>>,
}

impl Hub {
    pub fn has_subscribers(&self, ch: &str) -> bool {
        self.subs.get(ch).is_some_and(|s| !s.is_empty())
    }

    pub fn conn_count(&self) -> usize {
        self.conns.len()
    }

    /// Sends a message directly to one connection (snapshots, acks). False if it had to be dropped.
    pub fn send_to(&mut self, conn: ConnId, tx: &ConnTx, msg: &Value) -> bool {
        match tx.tx.try_send(Arc::from(msg.to_string())) {
            Ok(()) => true,
            Err(_) => {
                self.drop_conn(conn, Some(tx));
                false
            }
        }
    }

    pub fn subscribe(&mut self, conn: ConnId, ch: String, tx: ConnTx) {
        self.subs.entry(ch.clone()).or_default().insert(conn, tx);
        self.conns.entry(conn).or_default().insert(ch);
    }

    pub fn unsubscribe(&mut self, conn: ConnId, ch: &str) {
        if let Some(s) = self.subs.get_mut(ch) {
            s.remove(&conn);
            if s.is_empty() {
                self.subs.remove(ch);
            }
        }
        if let Some(c) = self.conns.get_mut(&conn) {
            c.remove(ch);
        }
    }

    /// Removes every subscription of `conn`; with `kill`, tells its writer to close it.
    pub fn drop_conn(&mut self, conn: ConnId, kill: Option<&ConnTx>) {
        for ch in self.conns.remove(&conn).unwrap_or_default() {
            if let Some(s) = self.subs.get_mut(&ch) {
                if let Some(tx) = s.remove(&conn) {
                    if kill.is_none() {
                        // Slow-consumer drop found through a channel: kill via the stored handle.
                        tx.kill.send_replace(true);
                    }
                }
                if s.is_empty() {
                    self.subs.remove(&ch);
                }
            }
        }
        if let Some(tx) = kill {
            tx.kill.send_replace(true);
        }
    }

    pub fn publish(&mut self, ch: &str, msg: &Value) {
        let Some(subs) = self.subs.get(ch) else {
            return;
        };
        let text: Arc<str> = Arc::from(msg.to_string());
        let mut dead = Vec::new();
        for (id, c) in subs {
            match c.tx.try_send(text.clone()) {
                Ok(()) => {}
                Err(tmpsc::error::TrySendError::Full(_)) => dead.push((*id, true)),
                Err(tmpsc::error::TrySendError::Closed(_)) => dead.push((*id, false)),
            }
        }
        for (id, slow) in dead {
            if slow {
                self.drop_conn(id, None);
            } else {
                // Closed by the client: forget it without signalling.
                for ch in self.conns.remove(&id).unwrap_or_default() {
                    if let Some(s) = self.subs.get_mut(&ch) {
                        s.remove(&id);
                    }
                }
            }
        }
    }
}

// ─── Core ────────────────────────────────────────────────────────────────

pub type PersistTx = tmpsc::UnboundedSender<crate::db::PersistMsg>;

pub struct Core {
    pub ex: Exchange,
    pub state: MarketState,
    pub driver: Box<dyn MarketDriver>,
    pub hub: Hub,
    pub season: Season,
    /// Set while a season is being settled: member orders are refused.
    pub season_closed: bool,
    persist: Option<PersistTx>,
    /// The persister's backlog (shared with it and the HTTP layer).
    pub lag: Arc<crate::db::PersistLag>,
    /// Orders that ended during the last command (replies need their final state).
    pub ended: HashMap<rmx_core::OrderId, OrderMeta>,
    last_snapshot: Ts,
    last_firm_sample: Ts,
    snapshot_seq: u64,
    /// Feed pacing (spec "Feed pacing"): book changes per symbol by (is ask, price) -> level qty.
    pending_book: BTreeMap<u16, BTreeMap<(bool, rmx_core::Price), rmx_core::Qty>>,
    pending_tickers: HashSet<SymbolId>,
    pending_candles: HashMap<String, Value>,
    /// Research-archive recorder (`RMX_ARCHIVE_DIR`); None when archiving is off.
    pub recorder: Option<crate::archive::Recorder>,
    /// Best bid/ask per symbol as last recorded.
    last_bbo: Vec<(Option<crate::archive::Level>, Option<crate::archive::Level>)>,
}

/// Snapshot format. v1 (no `version` key) predates shorting: its engine has no marks (seeded from the
/// state's last prices) and shorting off (turned on by [`Core::restore_driver`] after the replay).
pub const SNAPSHOT_VERSION: u32 = 2;

fn snapshot_v1() -> u32 {
    1
}

#[derive(Serialize)]
struct SnapshotRef<'a> {
    version: u32,
    engine: &'a Engine,
    state: &'a MarketState,
    driver: Value,
}

#[derive(Deserialize)]
struct SnapshotOwned {
    #[serde(default = "snapshot_v1")]
    version: u32,
    engine: Engine,
    state: MarketState,
    driver: Value,
}

impl Core {
    pub fn new(
        driver: Box<dyn MarketDriver>,
        season: Season,
        now: Ts,
        persist: Option<PersistTx>,
    ) -> Self {
        Core {
            ex: Exchange::new(Engine::new(FeeSchedule::default(), now)),
            state: MarketState::new(),
            driver,
            hub: Hub::default(),
            season,
            season_closed: false,
            persist,
            lag: Arc::default(),
            ended: HashMap::new(),
            last_snapshot: now,
            last_firm_sample: 0,
            snapshot_seq: 0,
            pending_book: BTreeMap::new(),
            pending_tickers: HashSet::new(),
            pending_candles: HashMap::new(),
            recorder: None,
            last_bbo: vec![(None, None); INSTRUMENTS.len()],
        }
    }

    /// Rebuilds from the latest snapshot (if any) plus the journal rows after it, re-running the
    /// journaled engine inputs. Fails if the replay does not reproduce the journal's sequence numbers.
    /// The driver is not seated yet: call [`Core::restore_driver`] with the returned driver state and the
    /// trades the replay re-ran (the driver's firm accounting has not seen them).
    pub fn recover(
        driver: Box<dyn MarketDriver>,
        season: Season,
        snapshot: Option<(u64, Vec<u8>)>,
        journal: Vec<(u64, Ts, Value)>,
        now: Ts,
        persist: Option<PersistTx>,
    ) -> Result<(Core, Value, Drained), String> {
        // Without a snapshot the engine must start no later than the first journaled event, or replayed
        // timestamps would be clamped to the restart time.
        let start = journal.first().map_or(now, |j| j.1.min(now));
        let mut core = Core::new(driver, season.clone(), start, persist);
        let mut driver_state = Value::Null;
        if let Some((seq, bytes)) = snapshot {
            let mut s: SnapshotOwned =
                serde_json::from_slice(&bytes).map_err(|e| format!("snapshot {seq}: {e}"))?;
            if s.version > SNAPSHOT_VERSION {
                return Err(format!(
                    "snapshot {seq}: version {} is newer than this server",
                    s.version
                ));
            }
            if s.version < 2 {
                s.engine.migrate_marks(&s.state.last);
            }
            core.ex = Exchange::new(s.engine);
            core.state = s.state;
            driver_state = s.driver;
            core.snapshot_seq = seq;
            if core.state.last_seq != seq {
                return Err(format!(
                    "snapshot row seq {seq} != state seq {}",
                    core.state.last_seq
                ));
            }
        }
        let mut trades = Vec::new();
        let mut expected: Vec<u64> = Vec::new();
        let mut produced: Vec<u64> = Vec::new();
        let from = core.state.last_seq;
        for (seq, _, row) in journal {
            if seq <= from {
                continue;
            }
            if let Some(cmds) = row.get("cmds") {
                let inputs: Vec<rmx_core::Input> = serde_json::from_value(cmds.clone())
                    .map_err(|e| format!("journal {seq}: {e}"))?;
                core.ex.replay(inputs);
                produced.extend(core.pump_discard(&mut trades));
            }
            // A row covers the events `from..=seq` (one row per pump); a row without `from` covers just its own.
            let from_seq = row.get("from").and_then(Value::as_u64).unwrap_or(seq);
            expected.extend(from_seq..=seq);
        }
        if produced != expected {
            let at = produced
                .iter()
                .zip(&expected)
                .position(|(a, b)| a != b)
                .unwrap_or(produced.len().min(expected.len()));
            return Err(format!(
                "journal replay diverged at position {at}: replay produced {} events, the journal has {} (from seq {:?})",
                produced.len(),
                expected.len(),
                expected.first()
            ));
        }
        Ok((core, driver_state, trades))
    }

    /// Seats the driver on the recovered engine (endowing bots on a fresh season) and journals that.
    pub fn restore_driver(&mut self, state: Value, replayed: &[(Seq, Event)], now: Ts) {
        let (seed, start) = (self.season.seed, self.season.starts_at);
        let driver = &mut self.driver;
        self.ex.lend(|e| {
            driver.restore(state, replayed, e, seed, start, now);
            ((), Vec::new())
        });
        if !self.ex.engine().shorting() {
            let _ = self.ex.apply(Cmd::SetShorting { on: true });
        }
        self.pump();
    }

    /// Replay: apply events to the derived state, write and publish nothing. Returns their seqs; the
    /// trades among them are added to `trades`.
    fn pump_discard(&mut self, trades: &mut Vec<(Seq, Event)>) -> Vec<u64> {
        let mut out = Out::default();
        self.ex
            .take_out()
            .into_iter()
            .map(|je| {
                self.state.apply(&je, &mut out);
                if matches!(je.event, Event::Trade { .. }) {
                    trades.push((je.seq, je.event));
                }
                je.seq
            })
            .collect()
    }

    /// Journals, persists and publishes everything the exchange produced since the last pump.
    pub fn pump(&mut self) {
        let evs = self.ex.take_out();
        let (Some(first), Some(last)) = (evs.first(), evs.last()) else {
            return;
        };
        // One journal row per pump, not per event (review S4): the inputs that produced events `from..=seq`.
        // Recovery replays the inputs and checks it gets exactly that range; the events themselves are derived.
        let cmds: Vec<&rmx_core::Input> = evs.iter().flat_map(|je| &je.cmds).collect();
        let mut out = Out::default();
        out.db.push(DbOp::Journal {
            seq: last.seq,
            ts: last.ts,
            event: json!({ "from": first.seq, "cmds": cmds }).to_string(),
        });
        for je in &evs {
            self.state.apply(je, &mut out);
        }
        self.emit(out);
    }

    fn emit(&mut self, out: Out) {
        for m in out.ended {
            self.ended.insert(m.id, m);
        }
        if let Some(p) = &self.persist {
            if !out.db.is_empty() && p.send(crate::db::PersistMsg::Ops(out.db)).is_ok() {
                self.lag.sent();
            }
        }
        for (ch, msg) in out.msgs {
            if ch.starts_with("candles:") {
                // Live candle: only the latest value per channel goes out, at most every 250 ms.
                self.pending_candles.insert(ch, msg);
            } else {
                self.hub.publish(&ch, &msg);
            }
        }
        for (s, side, px, qty) in out.book {
            self.pending_book
                .entry(s.0)
                .or_default()
                .insert((side == Side::Sell, px), qty);
        }
        self.pending_tickers.extend(out.tickers);
    }

    /// Publishes each symbol's book changes since the last call as one batch: levels merged (last quantity
    /// wins, 0 = gone), bids best first then asks best first, `seq` one higher than the previous batch.
    pub fn flush_book(&mut self) {
        for (s, levels) in std::mem::take(&mut self.pending_book) {
            let i = s as usize;
            self.state.book_seq[i] += 1;
            if let Some(r) = &self.recorder {
                let (bid, ask) = self.ex.engine().top(SymbolId(s));
                if self.last_bbo[i] != (bid, ask) {
                    self.last_bbo[i] = (bid, ask);
                    r.record(crate::archive::Rec::Bbo {
                        ts: self.ex.engine().clock(),
                        symbol: SymbolId(s),
                        bid,
                        ask,
                    });
                }
            }
            let ch = format!("book:{}", INSTRUMENTS[i].symbol);
            if !self.hub.has_subscribers(&ch) {
                continue;
            }
            let d = INSTRUMENTS[i].qty_decimals;
            let lv = |(px, q): (&i64, &i64)| json!([cents(*px), dec(*q as i128, d)]);
            let bids: Vec<Value> = levels
                .iter()
                .filter(|((sell, _), _)| !sell)
                .rev()
                .map(|((_, p), q)| lv((p, q)))
                .collect();
            let asks: Vec<Value> = levels
                .iter()
                .filter(|((sell, _), _)| *sell)
                .map(|((_, p), q)| lv((p, q)))
                .collect();
            let msg = json!({ "ch": ch, "type": "update", "seq": self.state.book_seq[i], "data": { "bids": bids, "asks": asks } });
            self.hub.publish(&ch, &msg);
        }
    }

    /// Records every symbol's top [`crate::archive::DEPTH_LEVELS`] levels (the archive's 1-second depth rows).
    pub fn record_depth(&self) {
        let Some(r) = &self.recorder else { return };
        let e = self.ex.engine();
        for i in 0..INSTRUMENTS.len() {
            let s = SymbolId(i as u16);
            let d = e.depth(s, crate::archive::DEPTH_LEVELS);
            r.record(crate::archive::Rec::Depth {
                ts: e.clock(),
                symbol: s,
                bids: d.bids,
                asks: d.asks,
            });
        }
    }

    pub fn flush_tickers(&mut self) {
        for s in std::mem::take(&mut self.pending_tickers) {
            let ch = format!("ticker:{}", INSTRUMENTS[s.0 as usize].symbol);
            if self.hub.has_subscribers(&ch) {
                let msg = json!({ "ch": ch, "type": "update", "seq": self.state.last_seq, "data": self.ticker_json(s) });
                self.hub.publish(&ch, &msg);
            }
        }
    }

    pub fn flush_candles(&mut self) {
        for (ch, msg) in std::mem::take(&mut self.pending_candles) {
            self.hub.publish(&ch, &msg);
        }
    }

    /// Runs a command and pumps its events. Clears `ended` first so it holds only this command's.
    pub fn run(&mut self, cmd: Cmd) -> Result<Option<rmx_core::OrderId>, rmx_core::Reject> {
        self.ended.clear();
        let r = if cmd.is_order() {
            let driver = &mut self.driver;
            self.ex.lend(|e| {
                let mut cmd = Some(cmd);
                let mut r = Ok(None);
                let events = driver.with_venue(e, &mut |v| {
                    if let Some(c) = cmd.take() {
                        r = crate::exchange::apply_venue(v, c);
                    }
                });
                (r, events)
            })
        } else {
            self.ex.apply(cmd)
        };
        self.pump();
        r
    }

    pub fn publish_news(&mut self, news: Vec<crate::driver::News>) {
        if news.is_empty() {
            return;
        }
        let mut out = Out::default();
        for n in news {
            self.state.add_news(n, &mut out);
        }
        self.emit(out);
    }

    /// The timer step: driver (simulation + agents), session clock, firm samples, snapshots.
    pub fn tick(&mut self, now: Ts) {
        // While Postgres is behind, the agents wait too: every tick of theirs is more for the queue to hold. The
        // catch-up after the pause is capped per tick by the driver.
        if self.lag.lagging(now) {
            return;
        }
        let driver = &mut self.driver;
        let news = self.ex.lend(|e| driver.advance(e, now));
        let _ = self.ex.apply(Cmd::Advance { now });
        self.pump();
        self.publish_news(news);
        if now - self.last_firm_sample >= FIRM_SAMPLE_EVERY_MS {
            self.last_firm_sample = now;
            let driver = &mut self.driver;
            let stats = self.ex.lend(|e| (driver.firm_stats(e), Vec::new()));
            let samples = &mut self.state.firm_samples;
            samples.push((now, stats.clone()));
            // Keep what the 15-minute delay needs plus a margin.
            let keep_from = now - FIRM_DELAY_MS - 5 * FIRM_SAMPLE_EVERY_MS;
            samples.retain(|(t, _)| *t >= keep_from);
            if let (Some(p), false) = (&self.persist, stats.is_empty()) {
                let _ = p.send(crate::db::PersistMsg::Ops(vec![DbOp::FirmStats {
                    ts: now,
                    stats,
                }]));
            }
        }
        if now - self.last_snapshot >= SNAPSHOT_EVERY_MS {
            self.snapshot();
        }
    }

    pub fn snapshot_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&SnapshotRef {
            version: SNAPSHOT_VERSION,
            engine: self.ex.engine(),
            state: &self.state,
            driver: self.driver.snapshot(),
        })
        .expect("snapshot serializes")
    }

    /// Queues a snapshot behind the journal rows it covers (same persister batch order).
    pub fn snapshot(&mut self) {
        self.last_snapshot = now_ms();
        if self.state.last_seq == self.snapshot_seq {
            return;
        }
        self.snapshot_seq = self.state.last_seq;
        let bytes = self.snapshot_bytes();
        if let Some(p) = &self.persist {
            let _ = p.send(crate::db::PersistMsg::Ops(vec![DbOp::Snapshot {
                seq: self.state.last_seq,
                state: bytes,
            }]));
        }
    }

    pub fn persist_flush(&self) -> Option<oneshot::Receiver<()>> {
        let p = self.persist.as_ref()?;
        let (tx, rx) = oneshot::channel();
        p.send(crate::db::PersistMsg::Flush(tx)).ok()?;
        Some(rx)
    }

    // ─── Views (JSON in the contract's shapes) ───────────────────────────

    pub fn ticker_json(&self, s: SymbolId) -> Value {
        let inst = &INSTRUMENTS[s.0 as usize];
        let d = inst.qty_decimals;
        let (bid, ask) = self.ex.engine().top(s);
        let last = self.state.last[s.0 as usize];
        let now = self.ex.engine().clock();
        let day = self
            .state
            .candle(inst.symbol, "1d")
            .filter(|c| c.t == now - now.rem_euclid(crate::state::DAY_MS))
            .copied();
        let reference = self
            .state
            .prev_close
            .get(inst.symbol)
            .copied()
            .or(day.map(|c| c.o));
        let change = last.zip(reference).map(|(l, r)| l - r);
        json!({
            "symbol": inst.symbol,
            "last": last.map(cents),
            "bid": bid.map(|b| cents(b.0)),
            "ask": ask.map(|a| cents(a.0)),
            "bidSize": bid.map(|b| dec(b.1 as i128, d)),
            "askSize": ask.map(|a| dec(a.1 as i128, d)),
            "sessionOpen": self.ex.engine().session_open(s),
            "high": day.map(|c| cents(c.h)),
            "low": day.map(|c| cents(c.l)),
            "volume": dec(day.map_or(0, |c| c.v) as i128, d),
            "change": change.map(cents),
            "changePct": change.zip(reference).filter(|(_, r)| *r > 0)
                .map(|(c, r)| dec(c as i128 * 10_000 / r as i128, 2)),
            "ts": now,
        })
    }

    pub fn book_json(&self, s: SymbolId, depth: usize) -> Value {
        let d = INSTRUMENTS[s.0 as usize].qty_decimals;
        let book = self.ex.engine().depth(s, depth);
        let lv = |v: &Vec<(i64, i64)>| {
            v.iter()
                .map(|(p, q)| json!([cents(*p), dec(*q as i128, d)]))
                .collect::<Vec<_>>()
        };
        json!({
            "seq": self.state.book_seq[s.0 as usize],
            "ts": self.ex.engine().clock(),
            "bids": lv(&book.bids),
            "asks": lv(&book.asks),
        })
    }

    /// Marked at the last trade; a never-traded holding at its average price.
    pub fn equity(&self, account: AccountId) -> Option<Cents> {
        let a = self.ex.engine().account(account)?;
        let mut eq = a.cash as i128;
        for (i, p) in a.positions.iter().enumerate() {
            if p.qty != 0 {
                let s = SymbolId(i as u16);
                let px = self.state.last[i].unwrap_or_else(|| self.state.avg_px(account, s));
                eq += px as i128 * p.qty as i128 / 10i128.pow(INSTRUMENTS[i].qty_decimals);
            }
        }
        Some(eq as Cents)
    }

    pub fn account_json(&self, account: AccountId) -> Option<Value> {
        let e = self.ex.engine();
        let a = e.account(account)?;
        let m = e.margin(account)?;
        let mut positions = Vec::new();
        for (i, p) in a.positions.iter().enumerate() {
            if p.qty == 0 {
                continue;
            }
            let inst = &INSTRUMENTS[i];
            let s = SymbolId(i as u16);
            let avg = self.state.avg_px(account, s);
            let last = self.state.last[i];
            let scale = 10i128.pow(inst.qty_decimals);
            let upnl = last.map_or(0, |l| ((l - avg) as i128 * p.qty as i128 / scale) as i64);
            // A short is bought in when equity falls under 30% of the shorts' value. With everything else
            // held still, that happens when this one's price rises by (equity - maintenance) / (1.3 x qty).
            let buy_in_px = e.risk_mark(s).filter(|_| p.qty < 0).map(|mark| {
                let room = (m.equity - m.maintenance) as i128 * scale * 100;
                let per_unit = (100 + rmx_core::MAINTENANCE_PCT) * -(p.qty as i128);
                cents((mark as i128 + room.div_euclid(per_unit)).max(0) as i64)
            });
            positions.push(json!({
                "symbol": inst.symbol,
                "qty": dec(p.qty as i128, inst.qty_decimals),
                "side": if p.qty < 0 { "short" } else { "long" },
                "avgPx": cents(avg),
                "last": last.map(cents),
                "unrealizedPnl": cents(upnl),
                "realizedPnl": cents(self.state.realized_pnl(account, s)),
                "locked": cents(p.locked),
                "buyInPx": buy_in_px,
            }));
        }
        let realized: Cents = (0..INSTRUMENTS.len())
            .map(|i| self.state.realized_pnl(account, SymbolId(i as u16)))
            .sum();
        let status = if m.short_value == 0 {
            "none"
        } else if m.equity < m.maintenance {
            "buy_in"
        } else if m.equity * 2 < m.maintenance * 3 {
            "warning"
        } else {
            "ok"
        };
        let last_buy_in = self.state.last_buy_in.get(&account).map(|(s, q, px, ts)| {
            json!({
                "symbol": INSTRUMENTS[s.0 as usize].symbol,
                "qty": dec(*q as i128, INSTRUMENTS[s.0 as usize].qty_decimals),
                "mark": cents(*px),
                "ts": ts,
            })
        });
        let (tier, vol) = e.fee_tier(account)?;
        Some(json!({
            "cash": cents(a.cash),
            "reserved": cents(a.reserved),
            "equity": cents(self.equity(account)?),
            "marginUsed": cents(a.margin),
            "available": cents(m.available),
            "shortValue": cents(m.short_value),
            "maintenance": cents(m.maintenance),
            "marginStatus": status,
            "realizedPnl": cents(realized),
            "borrowFees": cents(self.state.borrow_fees.get(&account).copied().unwrap_or(0)),
            "borrowRatePct": dec(e.schedule().borrow_rate as i128, 4),
            "lastBuyIn": last_buy_in,
            "positions": positions,
            "season": self.season.json(),
            "feeTier": tier,
            "volume30d": cents(vol),
            "nextTierAt": e.schedule().next_tier_at(tier).map(cents),
        }))
    }

    pub fn open_orders(&self, account: AccountId, symbol: Option<&str>) -> Vec<&OrderMeta> {
        let mut v: Vec<&OrderMeta> = self
            .state
            .orders
            .values()
            .filter(|o| o.account == account && symbol.is_none_or(|s| o.symbol == s))
            .collect();
        v.sort_by_key(|o| std::cmp::Reverse(o.id));
        v
    }

    /// Settles every member account of the season: cancel orders, convert holdings to cash at the last
    /// price (so the final equity stays in `exchange_account.cash`), and refuse member orders until the
    /// next season starts.
    pub fn settle_season(&mut self, now: Ts) -> Vec<(AccountId, Cents)> {
        self.season_closed = true;
        let members: Vec<AccountId> = self.state.users.keys().copied().collect();
        let mut out = Vec::new();
        for a in members {
            let _ = self.run(Cmd::CancelAll {
                account: a,
                symbol: None,
                now,
            });
            let Some(eq) = self.equity(a) else { continue };
            let held: Vec<SymbolId> = self.ex.engine().account(a).map_or(vec![], |acc| {
                acc.positions
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.qty != 0)
                    .map(|(i, _)| SymbolId(i as u16))
                    .collect()
            });
            for s in held {
                let _ = self.run(Cmd::SetPosition {
                    account: a,
                    symbol: s,
                    qty: 0,
                });
            }
            let _ = self.run(Cmd::SetCash {
                account: a,
                cash: eq.max(0),
            });
            out.push((a, eq));
        }
        out
    }

    pub fn start_season(&mut self, season: Season, now: Ts) {
        self.state.new_season();
        let driver = &mut self.driver;
        self.ex.lend(|e| {
            driver.start_season(e, season.seed, now);
            ((), Vec::new())
        });
        self.pump();
        self.season = season;
        self.season_closed = false;
    }

    pub fn is_stock(s: SymbolId) -> bool {
        INSTRUMENTS[s.0 as usize].kind == Kind::Stock
    }
}

// ─── The actor thread ────────────────────────────────────────────────────

type Job = Box<dyn FnOnce(&mut Core) + Send>;

enum ActorMsg {
    Job(Job),
    Stop {
        snapshot: bool,
        done: oneshot::Sender<()>,
    },
}

#[derive(Clone)]
pub struct Actor {
    tx: mpsc::Sender<ActorMsg>,
}

#[derive(Debug)]
pub struct ActorGone;

impl Actor {
    /// Starts the engine thread: feed pacing always; the driver tick every [`TICK_MS`] when `ticking`.
    pub fn spawn(mut core: Core, ticking: bool) -> (Actor, std::thread::JoinHandle<()>) {
        let (tx, rx) = mpsc::channel::<ActorMsg>();
        let handle = std::thread::Builder::new()
            .name("rmx-engine".into())
            .spawn(move || {
                // Pacing clock: book batches every 50 ms, tickers and live candles every 250 ms,
                // and the driver tick every 250 ms when `ticking`.
                let pace = Duration::from_millis(PACE_MS);
                let mut next = std::time::Instant::now() + pace;
                let mut n: u64 = 0;
                loop {
                    let wait = next.saturating_duration_since(std::time::Instant::now());
                    match rx.recv_timeout(wait) {
                        Ok(ActorMsg::Job(job)) => job(&mut core),
                        Ok(ActorMsg::Stop { snapshot, done }) => {
                            if snapshot {
                                core.snapshot();
                            }
                            if let Some(rx) = core.persist_flush() {
                                let _ = rx.blocking_recv();
                            }
                            let _ = done.send(());
                            return;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                    if std::time::Instant::now() < next {
                        continue;
                    }
                    n += 1;
                    if ticking && n.is_multiple_of(TICK_MS / PACE_MS) {
                        core.tick(now_ms());
                    }
                    core.flush_book();
                    if n.is_multiple_of(TICKER_MS / PACE_MS) {
                        core.flush_tickers();
                    }
                    if n.is_multiple_of(CANDLE_MS / PACE_MS) {
                        core.flush_candles();
                    }
                    if n.is_multiple_of(DEPTH_MS / PACE_MS) {
                        core.record_depth();
                    }
                    next += pace;
                    if next < std::time::Instant::now() {
                        next = std::time::Instant::now() + pace;
                    }
                }
            })
            .expect("spawn engine thread");
        (Actor { tx }, handle)
    }

    /// Runs `f` on the engine thread and returns its result.
    pub async fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Core) -> T + Send + 'static,
    ) -> Result<T, ActorGone> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(ActorMsg::Job(Box::new(move |c| {
                let _ = tx.send(f(c));
            })))
            .map_err(|_| ActorGone)?;
        rx.await.map_err(|_| ActorGone)
    }

    /// Fire and forget (stream unsubscribe on disconnect).
    pub fn cast(&self, f: impl FnOnce(&mut Core) + Send + 'static) {
        let _ = self.tx.send(ActorMsg::Job(Box::new(f)));
    }

    /// Stops the engine thread after flushing the persister; with `snapshot`, writes a final snapshot.
    pub async fn stop(&self, snapshot: bool) {
        let (done, rx) = oneshot::channel();
        if self.tx.send(ActorMsg::Stop { snapshot, done }).is_ok() {
            let _ = rx.await;
        }
    }
}
