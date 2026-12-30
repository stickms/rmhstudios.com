//! One host and member link speaking the wire (`transport/wire-link.ts`): envelopes as control frames on a
//! [`ReliableLink`], checked and rate limited on the way in. The channels can be swapped (direct to hub relay).

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::ratelimit::PeerLimiter;
use super::super::seams::{Cancel, ChannelPair, Scheduler};
use super::super::value::Value;
use super::super::wire::{Envelope, WireMsg, encode_envelope, is_local_only, limits};
use super::super::wire_codec::validate_envelope;
use crate::p2p::wire::{decode_control, encode_control};
use crate::p2p::{CloseReason, ReliableLink, ReliableLinkOptions};

pub use super::super::types::ConnKind;

/// The silence after which a link on the hub relay closes: longer than the hub's heartbeat, since a relay's silence is
/// a stalled page and a relay close never reaches the other end.
pub const RELAY_LINK_TIMEOUT_MS: f64 = 60_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireLinkStats {
    pub sent: u64,
    pub received: u64,
    pub dropped_decode: u64,
    pub dropped_rate: u64,
    pub dropped_local: u64,
}

pub struct WireLinkOptions {
    pub sched: Rc<dyn Scheduler>,
    pub on_envelope: Box<dyn Fn(Envelope)>,
    pub on_open: Box<dyn Fn()>,
    pub on_close: Box<dyn Fn(CloseReason)>,
    pub on_drop: Box<dyn Fn(&str, &str)>,
    pub timeout_ms: Option<f64>,
}

pub struct WireLink {
    me: Weak<WireLink>,
    opts: WireLinkOptions,
    link: RefCell<Option<Rc<ReliableLink>>>,
    /// Which attachment is the current one.
    generation: Cell<u32>,
    seq: Cell<u64>,
    limiter: RefCell<PeerLimiter>,
    stop_timer: RefCell<Option<Cancel>>,
    kind: Cell<Option<ConnKind>>,
    closed: Cell<bool>,
    stats: Cell<WireLinkStats>,
}

impl WireLink {
    pub fn new(opts: WireLinkOptions) -> Rc<Self> {
        let sched = opts.sched.clone();
        Rc::new_cyclic(|me| Self {
            me: me.clone(),
            opts,
            link: RefCell::default(),
            generation: Cell::new(0),
            seq: Cell::new(0),
            limiter: RefCell::new(PeerLimiter::new(Rc::new(move || sched.mono()))),
            stop_timer: RefCell::default(),
            kind: Cell::new(None),
            closed: Cell::new(false),
            stats: Cell::default(),
        })
    }

    fn current(&self) -> Option<Rc<ReliableLink>> {
        self.link.borrow().clone()
    }

    /// Puts the link on a channel pair (the first, or a replacement after a fallback).
    pub fn attach(&self, pair: ChannelPair, kind: ConnKind) {
        if self.closed.get() {
            return;
        }
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        if let Some(old) = self.link.take() {
            old.close(CloseReason::Local);
        }
        self.kind.set(Some(kind));
        let (message, open, close) = (self.me.clone(), self.me.clone(), self.me.clone());
        let link = ReliableLink::new(ReliableLinkOptions {
            unreliable: pair.unreliable,
            reliable: pair.reliable,
            sched: self.opts.sched.clone(),
            timeout_ms: if kind == ConnKind::Relay { Some(RELAY_LINK_TIMEOUT_MS) } else { self.opts.timeout_ms },
            max_message_bytes: Some(limits::MAX_MESSAGE_BYTES),
            on_message: Some(Box::new(move |bytes| {
                if let Some(me) = message.upgrade() {
                    me.on_bytes(bytes);
                }
            })),
            on_open: Some(Box::new(move || {
                if let Some(me) = open.upgrade().filter(|me| me.generation.get() == generation) {
                    (me.opts.on_open)();
                }
            })),
            on_close: Some(Box::new(move |reason| {
                let Some(me) = close.upgrade().filter(|me| me.generation.get() == generation) else { return };
                if me.link.take().is_some() {
                    (me.opts.on_close)(reason);
                }
            })),
        });
        self.link.replace(Some(link));
        if let Some(stop) = self.stop_timer.take() {
            stop();
        }
        let me = self.me.clone();
        let stop = self.opts.sched.every(
            250.0,
            Box::new(move || {
                if let Some(link) = me.upgrade().and_then(|me| me.current()) {
                    link.update();
                }
            }),
        );
        self.stop_timer.replace(Some(stop));
    }

    pub fn is_open(&self) -> bool {
        self.current().is_some_and(|l| l.is_open())
    }

    pub fn attached(&self) -> bool {
        self.link.borrow().is_some()
    }

    /// ms since anything arrived (infinite while detached).
    pub fn silent_for_ms(&self) -> f64 {
        self.current().map_or(f64::INFINITY, |l| l.silent_for_ms())
    }

    pub fn rtt_ms(&self) -> Option<f64> {
        self.current().and_then(|l| l.stats().rtt_ms)
    }

    pub fn kind(&self) -> Option<ConnKind> {
        self.kind.get()
    }

    pub fn closed(&self) -> bool {
        self.closed.get()
    }

    pub fn stats(&self) -> WireLinkStats {
        self.stats.get()
    }

    /// Sends one envelope (queued until the link opens).
    pub fn send(&self, msg: WireMsg, f: Option<&str>, to: Option<&str>) -> bool {
        if self.closed.get() {
            return false;
        }
        let Some(link) = self.current() else { return false };
        self.seq.set(self.seq.get() + 1);
        let env = Envelope { s: self.seq.get(), f: f.map(str::to_owned), to: to.map(str::to_owned), msg };
        let ok = link.send(&encode_control(&encode_envelope(&env)));
        if ok {
            let mut stats = self.stats.get();
            stats.sent += 1;
            self.stats.set(stats);
        }
        ok
    }

    fn on_bytes(&self, bytes: &[u8]) {
        let Some(raw) = decode_control(bytes).and_then(Value::parse) else {
            return self.drop_it("decode", "not control json");
        };
        if let Some(kind) = raw.get("k").and_then(Value::as_str) {
            let allowed = self.limiter.borrow_mut().allow(kind);
            if !allowed {
                return self.drop_it("rate", kind);
            }
        }
        match validate_envelope(&raw) {
            Err(e) => {
                let detail =
                    [e.error, e.kind.as_deref().unwrap_or_default(), e.detail.as_deref().unwrap_or_default()].join(" ");
                self.drop_it("decode", detail.trim());
            }
            Ok(env) if is_local_only(env.msg.kind()) => self.drop_it("local", env.msg.kind()),
            Ok(env) => {
                let mut stats = self.stats.get();
                stats.received += 1;
                self.stats.set(stats);
                (self.opts.on_envelope)(env);
            }
        }
    }

    fn drop_it(&self, why: &str, detail: &str) {
        let mut stats = self.stats.get();
        match why {
            "decode" => stats.dropped_decode += 1,
            "rate" => stats.dropped_rate += 1,
            _ => stats.dropped_local += 1,
        }
        self.stats.set(stats);
        (self.opts.on_drop)(why, detail);
    }

    pub fn close(&self) {
        if self.closed.replace(true) {
            return;
        }
        if let Some(stop) = self.stop_timer.take() {
            stop();
        }
        self.generation.set(self.generation.get() + 1);
        if let Some(link) = self.link.take() {
            link.close(CloseReason::Local);
        }
    }
}
