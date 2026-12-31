//! A member's single connection to its host (`transport/member.ts`): direct, or the hub relay when no direct path
//! forms. A host-only kind that carries `f` was relayed for someone else and is dropped.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::seams::{
    Cancel, HubLike, IceServerConfig, PeerAttempt, PeerConnectOptions, PeerConnector, Scheduler,
};
use super::super::wire::{Envelope, WireMsg, is_host_only};
use super::peer_admission::{hub_relay_pair, signal_in, signal_payload};
use super::wire_link::{ConnKind, WireLink, WireLinkOptions};
use crate::net::events::{C2S, S2C};
use crate::p2p::{PathKind, RelayPair, Role, decode_relay, relay_slot_of};

pub struct MemberLinkOptions {
    pub hub: Rc<dyn HubLike>,
    pub connector: Rc<dyn PeerConnector>,
    pub sched: Rc<dyn Scheduler>,
    pub ice: Vec<IceServerConfig>,
    pub my_peer_id: String,
    /// The second is the original sender when the host relayed it.
    pub on_envelope: Box<dyn Fn(Envelope)>,
    pub on_open: Box<dyn Fn()>,
    pub on_close: Box<dyn Fn()>,
    pub log: Rc<dyn Fn(&str)>,
}

struct Parts {
    on_envelope: Box<dyn Fn(Envelope)>,
    log: Rc<dyn Fn(&str)>,
    hub: Rc<dyn HubLike>,
    my_peer_id: String,
}

pub struct MemberLink {
    me: Weak<MemberLink>,
    parts: Parts,
    pub link: Rc<WireLink>,
    attempt: RefCell<Option<Rc<dyn PeerAttempt>>>,
    relay: RefCell<Option<Rc<RelayPair>>>,
    offs: RefCell<Vec<Cancel>>,
    pub dropped: Cell<u64>,
}

impl MemberLink {
    pub fn new(opts: MemberLinkOptions) -> Rc<Self> {
        let MemberLinkOptions { hub, connector, sched, ice, my_peer_id, on_envelope, on_open, on_close, log } = opts;
        let this = Rc::new_cyclic(|me: &Weak<Self>| {
            let envelope = me.clone();
            let (closed, dropped) = (log.clone(), log.clone());
            Self {
                me: me.clone(),
                link: WireLink::new(WireLinkOptions {
                    sched,
                    on_envelope: Box::new(move |env| {
                        if let Some(me) = envelope.upgrade() {
                            me.on_envelope(env);
                        }
                    }),
                    on_open,
                    on_close: Box::new(move |reason| {
                        closed(&format!("link to the host closed ({})", reason.as_str()));
                        on_close();
                    }),
                    on_drop: Box::new(move |why, detail| dropped(&format!("drop from host: {why} {detail}"))),
                    timeout_ms: None,
                }),
                parts: Parts { on_envelope, log, hub, my_peer_id },
                attempt: RefCell::default(),
                relay: RefCell::default(),
                offs: RefCell::default(),
                dropped: Cell::new(0),
            }
        });
        let weak = this.me.clone();
        let signal = this.parts.hub.on(
            "balatro:p2p:signal",
            Rc::new(move |msg| {
                let (Some(me), S2C::Signal(s)) = (weak.upgrade(), msg) else { return };
                if me.relay.borrow().is_some() {
                    return;
                }
                let attempt = me.attempt.borrow().clone();
                if let Some(a) = attempt {
                    a.handle(signal_in(s));
                }
            }),
        );
        let weak = this.me.clone();
        let relay = this.parts.hub.on(
            "balatro:p2p:relay",
            Rc::new(move |msg| {
                let (Some(me), S2C::Relay(bytes)) = (weak.upgrade(), msg) else { return };
                let Some(f) = decode_relay(bytes) else { return };
                if me.relay.borrow().is_none() {
                    me.to_relay();
                }
                let pair = me.relay.borrow().clone();
                if let Some(pair) = pair {
                    pair.deliver(f.reliable, f.payload);
                }
            }),
        );
        this.offs.borrow_mut().extend([signal, relay]);
        let hub = this.parts.hub.clone();
        let (channels, failed) = (this.me.clone(), this.me.clone());
        let attempt = connector.connect(PeerConnectOptions {
            role: Role::Member,
            ice,
            signal: Rc::new(move |s| {
                if let Some(p) = signal_payload(&s, None) {
                    hub.emit(C2S::Signal(p));
                }
            }),
            on_channels: Rc::new(move |pair, kind| {
                let Some(me) = channels.upgrade() else { return };
                if me.relay.borrow().is_none() {
                    let kind = if kind == PathKind::Turn { ConnKind::Turn } else { ConnKind::Direct };
                    me.link.attach(pair, kind);
                }
            }),
            on_failed: Rc::new(move |_| {
                if let Some(me) = failed.upgrade()
                    && me.relay.borrow().is_none()
                {
                    me.to_relay();
                }
            }),
        });
        this.attempt.replace(Some(attempt));
        this
    }

    fn close_attempt(&self) {
        if let Some(a) = self.attempt.take() {
            a.close();
        }
    }

    fn to_relay(&self) {
        self.close_attempt();
        self.parts.hub.emit(C2S::RelayStart);
        let slot = relay_slot_of(&self.parts.my_peer_id).unwrap_or(1);
        let pair = Rc::new(hub_relay_pair(&self.parts.hub, slot));
        self.relay.replace(Some(pair.clone()));
        self.link.attach(pair.channels(), ConnKind::Relay);
        pair.unreliable.open();
        pair.reliable.open();
        (self.parts.log)("on the hub relay");
    }

    fn on_envelope(&self, env: Envelope) {
        if is_host_only(env.msg.kind()) && env.f.is_some() {
            self.dropped.set(self.dropped.get() + 1);
            return;
        }
        (self.parts.on_envelope)(env);
    }

    pub fn kind(&self) -> Option<ConnKind> {
        self.link.kind()
    }

    pub fn send(&self, msg: WireMsg, to: Option<&str>) -> bool {
        self.link.send(msg, None, to)
    }

    pub fn close(&self) {
        for off in self.offs.take() {
            off();
        }
        self.link.close(); // first: a closing relay channel must not report a link loss
        self.close_attempt();
        let relay = self.relay.take();
        if let Some(relay) = relay {
            relay.close();
        }
    }
}
