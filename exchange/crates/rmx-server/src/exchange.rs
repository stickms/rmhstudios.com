//! The journaled venue. Every call that can change engine state goes through [`Exchange::apply`] as a
//! [`Cmd`]; the first event a command produces carries the command, so the journal is the engine's
//! sequenced input log. Recovery = the latest snapshot plus re-running the commands journaled after it
//! (the engine is deterministic), which reproduces agents' orders too without re-running the agents.

use rmx_core::{
    AccountId, Cents, Depth, Engine, Event, NewOrder, OrderId, Price, Qty, Reject, Seq, SymbolId, Ts,
    Venue, VolumeWindow,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)] // one command at a time; boxing buys nothing
pub enum Cmd {
    Submit { order: NewOrder, now: Ts },
    Cancel { account: AccountId, order_id: OrderId, now: Ts },
    CancelAll { account: AccountId, symbol: Option<SymbolId>, now: Ts },
    /// Moves the clock: session opens/closes, `Day` expiries.
    Advance { now: Ts },
    /// Opens an account (no-op if it exists) and restores its 30-day volume.
    OpenAccount { account: AccountId, cash: Cents, is_bot: bool, volume: VolumeWindow },
    SetCash { account: AccountId, cash: Cents },
    SetPosition { account: AccountId, symbol: SymbolId, qty: Qty },
}

/// One engine event as journaled.
#[derive(Debug, Clone)]
pub struct JEvent {
    pub seq: Seq,
    pub ts: Ts,
    pub event: Event,
    /// The command that produced this event, on the first event of each command only.
    pub cmd: Option<Cmd>,
}

pub struct Exchange {
    engine: Engine,
    out: Vec<JEvent>,
    /// Events for the driver's agents (`Venue::drain_events`); cleared after each driver step.
    agent_events: Vec<(Seq, Event)>,
}

fn event_ts(e: &Event) -> Option<Ts> {
    match e {
        Event::OrderAccepted { ts, .. }
        | Event::OrderRejected { ts, .. }
        | Event::OrderCancelled { ts, .. }
        | Event::Trade { ts, .. }
        | Event::SessionChanged { ts, .. } => Some(*ts),
        Event::BookDelta { .. } | Event::Balance { .. } | Event::Position { .. } => None,
    }
}

impl Exchange {
    pub fn new(engine: Engine) -> Self {
        Exchange { engine, out: Vec::new(), agent_events: Vec::new() }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Runs one command and journals its events. Returns the order id for an accepted submit.
    pub fn apply(&mut self, cmd: Cmd) -> Result<Option<OrderId>, Reject> {
        let e = &mut self.engine;
        let r = match &cmd {
            Cmd::Submit { order, now } => e.submit(order.clone(), *now).map(Some),
            Cmd::Cancel { account, order_id, now } => e.cancel(*account, *order_id, *now).map(|_| None),
            Cmd::CancelAll { account, symbol, now } => {
                e.cancel_all(*account, *symbol, *now);
                Ok(None)
            }
            Cmd::Advance { now } => {
                e.advance(*now);
                Ok(None)
            }
            Cmd::OpenAccount { account, cash, is_bot, volume } => {
                if e.open_account(*account, *cash, *is_bot) {
                    e.set_volume(*account, volume.clone()).expect("just opened");
                }
                Ok(None)
            }
            Cmd::SetCash { account, cash } => e.set_cash(*account, *cash).map(|_| None),
            Cmd::SetPosition { account, symbol, qty } => {
                e.set_position(*account, *symbol, *qty).map(|_| None)
            }
        };
        let clock = self.engine.clock();
        let mut cmd = Some(cmd);
        for (seq, event) in self.engine.drain_events() {
            self.agent_events.push((seq, event.clone()));
            let ts = event_ts(&event).unwrap_or(clock);
            self.out.push(JEvent { seq, ts, event, cmd: cmd.take() });
        }
        r
    }

    /// Journaled events since the last call, in seq order.
    pub fn take_out(&mut self) -> Vec<JEvent> {
        std::mem::take(&mut self.out)
    }

    pub fn clear_agent_events(&mut self) {
        self.agent_events.clear();
    }
}

impl Venue for Exchange {
    fn submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject> {
        self.apply(Cmd::Submit { order: o, now }).map(|id| id.expect("accepted orders have ids"))
    }

    fn cancel(&mut self, account: AccountId, id: OrderId, now: Ts) -> Result<(), Reject> {
        self.apply(Cmd::Cancel { account, order_id: id, now }).map(|_| ())
    }

    fn cancel_all(&mut self, account: AccountId, symbol: Option<SymbolId>, now: Ts) {
        let _ = self.apply(Cmd::CancelAll { account, symbol, now });
    }

    fn top(&self, symbol: SymbolId) -> (Option<(Price, Qty)>, Option<(Price, Qty)>) {
        self.engine.top(symbol)
    }

    fn depth(&self, symbol: SymbolId, levels: usize) -> Depth {
        self.engine.depth(symbol, levels)
    }

    /// Events since the last drain, including those caused by other accounts' orders.
    fn drain_events(&mut self) -> Vec<(Seq, Event)> {
        std::mem::take(&mut self.agent_events)
    }
}
