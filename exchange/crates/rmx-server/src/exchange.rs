//! The journaled venue. The engine records every state-changing call made on it (by the server or by
//! the driver's agents, which trade on the engine directly) as an [`Input`]; each journaled event row
//! carries the inputs that ran since the previous event, so the journal is the engine's sequenced input
//! log. Recovery = the latest snapshot plus re-applying the inputs journaled after it (the engine is
//! deterministic), which reproduces agents' orders too without re-running the agents.

use rmx_core::{
    AccountId, Cents, Engine, Event, Input, NewOrder, OrderId, Qty, Reject, Seq, SymbolId, Ts,
    Venue, VolumeWindow,
};
use serde::{Deserialize, Serialize};

/// What the server asks of the engine. Member orders go through the driver's venue
/// ([`crate::driver::MarketDriver::with_venue`]) so the agents see their fills.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)] // one command at a time; boxing buys nothing
pub enum Cmd {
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
    /// Moves the clock: session opens/closes, `Day` expiries.
    Advance {
        now: Ts,
    },
    /// Opens an account (no-op if it exists) and restores its 30-day volume.
    OpenAccount {
        account: AccountId,
        cash: Cents,
        is_bot: bool,
        volume: VolumeWindow,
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
    /// Members may short (see rmx-core's engine docs). Turned on after recovery, so journals written
    /// before shorting existed replay exactly as they ran.
    SetShorting {
        on: bool,
    },
}

impl Cmd {
    /// True for the order commands, which go through the driver's venue.
    pub fn is_order(&self) -> bool {
        matches!(
            self,
            Cmd::Submit { .. } | Cmd::Cancel { .. } | Cmd::CancelAll { .. }
        )
    }
}

/// Runs an order command on any venue (the engine itself, or the driver's market around it).
pub fn apply_venue(v: &mut dyn Venue, cmd: Cmd) -> Result<Option<OrderId>, Reject> {
    match cmd {
        Cmd::Submit { order, now } => v.submit(order, now).map(Some),
        Cmd::Cancel {
            account,
            order_id,
            now,
        } => v.cancel(account, order_id, now).map(|_| None),
        Cmd::CancelAll {
            account,
            symbol,
            now,
        } => {
            v.cancel_all(account, symbol, now);
            Ok(None)
        }
        _ => unreachable!("apply_venue takes order commands only"),
    }
}

/// One engine event as journaled.
#[derive(Debug, Clone)]
pub struct JEvent {
    pub seq: Seq,
    pub ts: Ts,
    pub event: Event,
    /// The engine inputs that ran since the previous event (this one is the first they produced).
    pub cmds: Vec<Input>,
}

pub struct Exchange {
    engine: Engine,
    out: Vec<JEvent>,
    /// Inputs that produced no event yet; they ride on the next event.
    pending: Vec<Input>,
}

fn event_ts(e: &Event) -> Option<Ts> {
    match e {
        Event::OrderAccepted { ts, .. }
        | Event::OrderRejected { ts, .. }
        | Event::OrderCancelled { ts, .. }
        | Event::Trade { ts, .. }
        | Event::SessionChanged { ts, .. }
        | Event::BuyIn { ts, .. }
        | Event::BorrowFee { ts, .. } => Some(*ts),
        Event::BookDelta { .. } | Event::Balance { .. } | Event::Position { .. } => None,
    }
}

impl Exchange {
    pub fn new(mut engine: Engine) -> Self {
        engine.record_inputs(true);
        Exchange {
            engine,
            out: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Runs a command directly on the engine and journals its events. Returns the order id for an
    /// accepted submit.
    pub fn apply(&mut self, cmd: Cmd) -> Result<Option<OrderId>, Reject> {
        let r = apply_engine(&mut self.engine, cmd);
        let events = self.engine.drain_events();
        self.collect(events);
        r
    }

    /// Re-applies journaled inputs (recovery) and journals the events they reproduce.
    pub fn replay(&mut self, inputs: Vec<Input>) {
        for i in inputs {
            let _ = self.engine.apply(i);
        }
        let events = self.engine.drain_events();
        self.collect(events);
    }

    /// Lends the engine out (to the driver's agents). `f` returns the engine events it drained; any it
    /// left in the engine are taken too. Everything that ran is journaled.
    pub fn lend<R>(&mut self, f: impl FnOnce(&mut Engine) -> (R, Vec<(Seq, Event)>)) -> R {
        let (r, mut events) = f(&mut self.engine);
        events.extend(self.engine.drain_events());
        events.sort_by_key(|e| e.0);
        self.collect(events);
        r
    }

    /// Pairs the recorded inputs with the events they produced (by `Seq`).
    fn collect(&mut self, events: Vec<(Seq, Event)>) {
        let clock = self.engine.clock();
        let mut inputs = self.engine.take_inputs().into_iter().peekable();
        for (seq, event) in events {
            while let Some((_, i)) = inputs.next_if(|(before, _)| *before < seq) {
                self.pending.push(i);
            }
            let ts = event_ts(&event).unwrap_or(clock);
            self.out.push(JEvent {
                seq,
                ts,
                event,
                cmds: std::mem::take(&mut self.pending),
            });
        }
        self.pending.extend(inputs.map(|(_, i)| i));
    }

    /// Journaled events since the last call, in seq order.
    pub fn take_out(&mut self) -> Vec<JEvent> {
        std::mem::take(&mut self.out)
    }
}

/// Runs an engine-level command (the non-order ones, or any of them during recovery and tests).
pub fn apply_engine(e: &mut Engine, cmd: Cmd) -> Result<Option<OrderId>, Reject> {
    match cmd {
        Cmd::Submit { .. } | Cmd::Cancel { .. } | Cmd::CancelAll { .. } => apply_venue(e, cmd),
        Cmd::Advance { now } => {
            e.advance(now);
            Ok(None)
        }
        Cmd::OpenAccount {
            account,
            cash,
            is_bot,
            volume,
        } => {
            if e.open_account(account, cash, is_bot) {
                e.set_volume(account, volume).expect("just opened");
            }
            Ok(None)
        }
        Cmd::SetCash { account, cash } => e.set_cash(account, cash).map(|_| None),
        Cmd::SetPosition {
            account,
            symbol,
            qty,
        } => e.set_position(account, symbol, qty).map(|_| None),
        Cmd::SetShorting { on } => {
            e.set_shorting(on);
            Ok(None)
        }
    }
}
